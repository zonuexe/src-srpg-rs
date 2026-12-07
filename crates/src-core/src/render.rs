//! 画面の表示リスト (`RenderFrame`)。`docs/RENDER_REDESIGN.md` の R0。
//!
//! core が 1 フレーム分の描画を「層付きの基本図形の列」として組み立て、src-web は
//! それを Canvas に順に描くだけにする。座標・色・文字の配置を core に置くので、
//! ネイティブテストで画面の中身を確かめられる。
//!
//! [`build_frame`] が 1 フレーム全体 (シーンの画面と、その上の窓) を組み立てる。
//! 重ねる順は [`Layer`] だけで決まる。

use std::borrow::Cow;

use crate::scene::frame::FrameView;
use crate::scene::title::Rect;
use crate::scene::Scene;

/// 描画の層。値の小さい層から描く (原典の描画順。同じ層の中は積んだ順)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// シーン全体の背景。
    Background,
    MapLower,
    MapUpper,
    /// 移動範囲・対象マスの塗り。原典どおり地形の上、ユニットの下。
    Ranges,
    Units,
    Cursor,
    /// マップ画面右のステータスパネル (盤面の外なので盤面上の描画とは重ならない)。
    StatusWindow,
    ScriptOverlay,
    BattleAnim,
    /// 戦闘会話窓。
    Message,
    /// メニュー・一覧の項目 (コマンドメニューは戦闘会話窓より上)。
    Menu,
    /// 対話・反撃・武器選択の窓。どのシーンでも最前面。
    Dialog,
    Fade,
}

/// 文字の水平方向の基準。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// 文字の垂直方向の基準。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline {
    Top,
    Middle,
    Bottom,
    /// 欧文のベースライン (Canvas の既定)。
    Alphabetic,
}

/// CSS の色文字列。エンジンの配色は `&'static str`、スクリプトが指定した色は `String`。
pub type Color = Cow<'static, str>;

/// 書体。既定 (`Ui`) は描画側の日本語 UI 書体 (MS P ゴシック系)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FontFamily {
    #[default]
    Ui,
    /// タイトル画面の版数・作者名 (原典 Times New Roman)。
    Serif,
    /// 欧文の汎用ゴシック (`sans-serif`)。
    Sans,
    /// 等幅 (`monospace`)。
    Mono,
    /// シナリオが `Font` 命令で名指しした書体。無ければ `Ui` で代える。
    Named(String),
}

/// タイトル画面の 2 枚の画像 (原典 `Title.frx` に埋め込み) を指す素材名。シナリオの
/// 画像と衝突しないよう `:` で始める。描画側は Assets の専用欄から引く。
pub const TITLE_ICON_KEY: &str = ":title_icon";
pub const TITLE_LOGO_KEY: &str = ":title_logo";

/// 文字のフォント。書体は描画側の既定 (MS P ゴシック系) を使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Font {
    pub size_px: u32,
    pub bold: bool,
    pub italic: bool,
    pub family: FontFamily,
}

impl Font {
    pub const fn new(size_px: u32, bold: bool) -> Self {
        Self {
            size_px,
            bold,
            italic: false,
            family: FontFamily::Ui,
        }
    }

    /// 斜体 (太字なし)。案内文など控えめな文字に使う。
    pub const fn italic(size_px: u32) -> Self {
        Self {
            size_px,
            bold: false,
            italic: true,
            family: FontFamily::Ui,
        }
    }

    /// 書体を変えたもの。
    pub fn with_family(self, family: FontFamily) -> Self {
        Self { family, ..self }
    }
}

/// 図形の矩形 (Canvas の座標。線を画素の中央に置く `+0.5` などのため小数)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
}

impl From<Rect> for Area {
    fn from(r: Rect) -> Self {
        Self::new(
            f64::from(r.x),
            f64::from(r.y),
            f64::from(r.w),
            f64::from(r.h),
        )
    }
}

/// 基本図形。色は CSS の色文字列。
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    FillRect {
        rect: Area,
        color: Color,
    },
    /// 矩形の縁を線で描く。線は `rect` の縁を中心に `width` の太さで引く。
    StrokeRect {
        rect: Area,
        color: Color,
        width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        font: Font,
        color: Color,
        align: Align,
        baseline: Baseline,
    },
    /// 点を順に結んで閉じた多角形。`fill` で中を塗ってから `stroke` で縁を描く
    /// (コンボボックスの三角、スクリプトの `Polygon`)。
    Polygon {
        points: Vec<(f64, f64)>,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    },
    /// 破線で矩形の縁を描く (`dash` = 線の長さと間隔)。
    StrokeDashedRect {
        rect: Area,
        color: Color,
        width: f64,
        dash: (f64, f64),
    },
    /// 点を順に結ぶ折れ線 (閉じない)。ベベル枠の 2 辺や区切り線に使う。
    Polyline {
        points: Vec<(f64, f64)>,
        color: Color,
        width: f64,
    },
    /// 画像を `rect` に引き伸ばして描く。`keys` を先頭から素材名として引き、最初に
    /// 見つかった画像を使う。見つかれば続けて `overlay` を、どれも無ければ代わりに
    /// `fallback` を描く (どの画像が読めたかは描画側しか知らないため)。
    Image {
        keys: Vec<String>,
        rect: Area,
        overlay: Vec<Prim>,
        fallback: Vec<Prim>,
    },
    /// `prims` を `rect` の内側だけに描く (表のセルからはみ出す文字を切る)。
    Clip {
        rect: Area,
        prims: Vec<Prim>,
    },
    /// `prims` を不透明度 `alpha` (0〜1、外側の不透明度に掛ける) で描く (フェードする演出)。
    Alpha {
        alpha: f64,
        prims: Vec<Prim>,
    },
    /// 中心 `(cx, cy)`・横半径 `rx`・縦半径 `ry` の楕円。`fill` で中を塗ってから
    /// `stroke` で縁を描く。半径が 0 以下なら何も描かない。
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    },
    /// 中心 `(cx, cy)`・半径 `r` の円弧。角度は Canvas の向き (ラジアン、右 = 0、
    /// 時計回りに増える) で、`start` から `end` へ反時計回りに描く。`pie_fill` が
    /// あれば中心と結んだ扇形を塗ってから弧を `stroke` で描く。
    Arc {
        cx: f64,
        cy: f64,
        r: f64,
        start: f64,
        end: f64,
        pie_fill: Option<Color>,
        stroke: Stroke,
    },
    /// スクリプトの `PaintPicture` の 1 枚。
    Picture(Box<Picture>),
    /// 矩形の内側を透明に消す。下の描画まで消えるので [`Prim::Offscreen`] の中で使う。
    ClearRect {
        rect: Area,
    },
    /// `prims` を別の透明な画面に描いてから重ねる (中の `ClearRect` が下を消さない)。
    Offscreen {
        prims: Vec<Prim>,
    },
    /// 戦闘演出の効果画像 (SRC_BA のフレーム) を、色キー (左上の色) を透過して
    /// 不透明度 `alpha` で描く。画像が無ければ `fallback`。
    Sprite {
        key: String,
        rect: Area,
        alpha: f64,
        fallback: Vec<Prim>,
    },
}

/// 線の色と太さ。
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f64,
}

impl Stroke {
    pub fn new(color: impl Into<Color>, width: f64) -> Self {
        Self {
            color: color.into(),
            width,
        }
    }
}

/// 画像の位置の 1 軸分。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// 画像の左端 (上端) をここに置く。
    Start(f64),
    /// 画像の中心をここに合わせる。大きさを指定しない画像は実寸が描画側にしか
    /// わからないので、位置もそこで決まる。
    Center(f64),
}

/// [`Prim::Picture`] の中身。`key` の素材を `w`×`h` (省略は実寸) で描く。
/// `transparent` は色キー (左上の色) を透過した画像を使う (まだ作れていなければ元の画像)。
/// 回転と反転は画像の中心を軸にかける。
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub key: String,
    pub x: Place,
    pub y: Place,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub transparent: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    /// 度数法、+ が右回り。
    pub rotation_deg: f64,
    pub monochrome: bool,
    pub sepia: bool,
}

/// 層付きの基本図形 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCmd {
    pub layer: Layer,
    pub prim: Prim,
}

/// 1 フレーム分の表示リスト。毎フレーム作り直し、セーブしない。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderFrame {
    /// レターボックス (シーンの外側) の塗り色。`None` なら塗らない。
    pub clear: Option<&'static str>,
    cmds: Vec<FrameCmd>,
}

impl RenderFrame {
    pub fn new(clear: &'static str) -> Self {
        Self {
            clear: Some(clear),
            cmds: Vec::new(),
        }
    }

    pub fn push(&mut self, layer: Layer, prim: Prim) {
        self.cmds.push(FrameCmd { layer, prim });
    }

    /// 同じ層に図形をまとめて積む (部品が返す図形列用)。
    pub fn extend(&mut self, layer: Layer, prims: impl IntoIterator<Item = Prim>) {
        for prim in prims {
            self.push(layer, prim);
        }
    }

    /// `other` の図形を層を保ったまま足す (画面の部品ごとに作ったフレームをまとめる)。
    /// `other` のレターボックスは使わない (塗るのは画面全体のフレームだけ)。
    pub fn append(&mut self, other: RenderFrame) {
        debug_assert!(other.clear.is_none(), "部品のフレームは画面を塗らない");
        self.cmds.extend(other.cmds);
    }

    /// 描く順に並べた図形。層の順に並べ、同じ層の中は積んだ順を保つ。
    pub fn sorted_cmds(&self) -> Vec<&FrameCmd> {
        let mut v: Vec<&FrameCmd> = self.cmds.iter().collect();
        v.sort_by_key(|c| c.layer); // 安定ソート
        v
    }
}

/// 1 フレーム分の表示リスト。シーンの画面の上に、開いていれば反撃手段・武器選択・
/// 対話のどれか 1 つの窓を重ねる (反撃と武器選択の窓は対話より優先する)。
pub fn build_frame(view: &FrameView) -> RenderFrame {
    use crate::scene;
    let mut f = match view.scene {
        Scene::Title => scene::title::build_frame(),
        Scene::Configuration => scene::configuration::build_frame(view.settings),
        Scene::PilotList => scene::pilot_list::build_frame(view.database),
        Scene::UnitList => scene::unit_list::build_frame(view.database),
        Scene::UnitDetail => scene::unit_detail::build_frame(view.unit_detail.as_ref()),
        Scene::Intermission => {
            scene::intermission::build_frame(&view.intermission_items, view.intermission_cursor)
        }
        Scene::MapView => scene::map_view::build_map_screen_frame(view),
    };
    if let Some(rd) = &view.reaction {
        f.append(scene::reaction::build_reaction_frame(rd, view.database));
    } else if let Some(wd) = &view.weapon_select {
        f.append(scene::weapon_select::build_weapon_select_frame(
            wd,
            view.database,
        ));
    } else if let Some(d) = view
        .dialog
        .and_then(|d| scene::dialog::build_dialog_frame(d, view.hotpoints, view.database))
    {
        f.append(d);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(color: &'static str) -> Prim {
        Prim::FillRect {
            rect: Area::new(0.0, 0.0, 1.0, 1.0),
            color: color.into(),
        }
    }

    #[test]
    fn sorted_cmds_orders_by_layer_and_keeps_push_order_within_a_layer() {
        let mut f = RenderFrame::new("#000");
        f.push(Layer::Menu, fill("a"));
        f.push(Layer::Background, fill("b"));
        f.push(Layer::Menu, fill("c"));
        let colors: Vec<_> = f
            .sorted_cmds()
            .iter()
            .map(|c| match &c.prim {
                Prim::FillRect { color, .. } => color.as_ref(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(colors, ["b", "a", "c"]);
    }
}
