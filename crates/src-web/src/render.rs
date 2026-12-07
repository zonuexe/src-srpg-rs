//! Canvas 2D 描画レイヤ / Canvas 2D drawing layer.
//!
//! 画面の中身 (何をどこに描くか) は core の表示リスト (`src_core::render::build_frame`)
//! が決め、ここはそれを Canvas に描くだけ。原典 VB5 の `Form` 描画にあたる。

use web_sys::CanvasRenderingContext2d;

use src_core::scene::frame::FrameView;

use crate::assets::Assets;

pub(crate) const JP_SANS: &str =
    "'ＭＳ Ｐゴシック', 'Hiragino Kaku Gothic ProN', 'Yu Gothic UI', sans-serif";

/// 1 フレームを描く。入力は core が組み立てた [`FrameView`] だけ。
pub fn draw_scene(ctx: &CanvasRenderingContext2d, assets: &Assets, frame: &FrameView) {
    crate::render_frame::execute(ctx, assets, &src_core::render::build_frame(frame));
}
