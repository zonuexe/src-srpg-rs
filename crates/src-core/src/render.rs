//! 画面の表示リスト (`RenderFrame`)。`docs/RENDER_REDESIGN.md` の R0。
//!
//! core が 1 フレーム分の描画を「層付きの基本図形の列」として組み立て、src-web は
//! それを Canvas に順に描くだけにする。座標・色・文字の配置を core に置くので、
//! ネイティブテストで画面の中身を確かめられる。
//!
//! 移行中は [`build_frame`] が対応済みのシーンだけ `Some` を返し、src-web は `None`
//! のシーンを従来の描画関数で描く (新旧の切り替えはこの 1 か所)。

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
    ScriptOverlay,
    BattleAnim,
    StatusWindow,
    /// メニュー・一覧の項目。
    Menu,
    Message,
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

/// 書体。既定 (`Ui`) は描画側の日本語 UI 書体 (MS P ゴシック系)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontFamily {
    #[default]
    Ui,
    /// タイトル画面の版数・作者名 (原典 Times New Roman)。
    Serif,
    /// 欧文の汎用ゴシック (`sans-serif`)。
    Sans,
    /// 等幅 (`monospace`)。
    Mono,
}

/// タイトル画面の 2 枚の画像 (原典 `Title.frx` に埋め込み) を指す素材名。シナリオの
/// 画像と衝突しないよう `:` で始める。描画側は Assets の専用欄から引く。
pub const TITLE_ICON_KEY: &str = ":title_icon";
pub const TITLE_LOGO_KEY: &str = ":title_logo";

/// 文字のフォント。書体は描画側の既定 (MS P ゴシック系) を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub const fn with_family(self, family: FontFamily) -> Self {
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
        color: &'static str,
    },
    /// 矩形の縁を線で描く。線は `rect` の縁を中心に `width` の太さで引く。
    StrokeRect {
        rect: Area,
        color: &'static str,
        width: f64,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        font: Font,
        color: &'static str,
        align: Align,
        baseline: Baseline,
    },
    /// 点を順に結んで閉じた多角形を塗る (コンボボックスの三角など)。
    FillPolygon {
        points: Vec<(f64, f64)>,
        color: &'static str,
    },
    /// 破線で矩形の縁を描く (`dash` = 線の長さと間隔)。
    StrokeDashedRect {
        rect: Area,
        color: &'static str,
        width: f64,
        dash: (f64, f64),
    },
    /// 点を順に結ぶ折れ線 (閉じない)。ベベル枠の 2 辺や区切り線に使う。
    Polyline {
        points: Vec<(f64, f64)>,
        color: &'static str,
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
    /// 中心 `(cx, cy)`・半径 `r` の円を塗る。
    FillCircle {
        cx: f64,
        cy: f64,
        r: f64,
        color: &'static str,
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

    /// 描く順に並べた図形。層の順に並べ、同じ層の中は積んだ順を保つ。
    pub fn sorted_cmds(&self) -> Vec<&FrameCmd> {
        let mut v: Vec<&FrameCmd> = self.cmds.iter().collect();
        v.sort_by_key(|c| c.layer); // 安定ソート
        v
    }
}

/// 表示リストで描けるシーンならそのフレームを返す。まだ移していないシーンは
/// `None` (src-web が従来の描画関数で描く)。
pub fn build_frame(view: &FrameView) -> Option<RenderFrame> {
    match view.scene {
        Scene::Title => Some(crate::scene::title::build_frame()),
        Scene::Configuration => Some(crate::scene::configuration::build_frame(view.settings)),
        Scene::PilotList => Some(crate::scene::pilot_list::build_frame(view.database)),
        Scene::UnitList => Some(crate::scene::unit_list::build_frame(view.database)),
        Scene::UnitDetail => Some(crate::scene::unit_detail::build_frame(
            view.unit_detail.as_ref(),
        )),
        Scene::Intermission => Some(crate::scene::intermission::build_frame(
            &view.intermission_items,
            view.intermission_cursor,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(color: &'static str) -> Prim {
        Prim::FillRect {
            rect: Area::new(0.0, 0.0, 1.0, 1.0),
            color,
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
                Prim::FillRect { color, .. } => *color,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(colors, ["b", "a", "c"]);
    }
}
