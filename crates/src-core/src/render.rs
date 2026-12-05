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
    Units,
    Ranges,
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
}

/// 文字の垂直方向の基準。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline {
    Top,
    Middle,
}

/// 文字のフォント。書体は描画側の既定 (MS P ゴシック系) を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Font {
    pub size_px: u32,
    pub bold: bool,
}

/// 基本図形。色は CSS の色文字列。
#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    FillRect {
        rect: Rect,
        color: &'static str,
    },
    StrokeRect {
        rect: Rect,
        color: &'static str,
        width: f64,
    },
    Text {
        x: i32,
        y: i32,
        text: String,
        font: Font,
        color: &'static str,
        align: Align,
        baseline: Baseline,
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
            rect: Rect::new(0, 0, 1, 1),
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
