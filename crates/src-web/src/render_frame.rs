//! core の表示リスト (`src_core::render::RenderFrame`) を Canvas に描く。
//! 座標・色・文字の配置は core が決めるので、ここは図形を順に描くだけ。

use src_core::render::{Align, Baseline, Prim, RenderFrame};
use src_core::{CANVAS_HEIGHT, CANVAS_WIDTH};
use web_sys::CanvasRenderingContext2d;

use crate::render::JP_SANS;

pub fn execute(ctx: &CanvasRenderingContext2d, frame: &RenderFrame) {
    if let Some(color) = frame.clear {
        ctx.set_fill_style_str(color);
        ctx.fill_rect(0.0, 0.0, f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
    }
    for cmd in frame.sorted_cmds() {
        match &cmd.prim {
            Prim::FillRect { rect, color } => {
                ctx.set_fill_style_str(color);
                ctx.fill_rect(
                    f64::from(rect.x),
                    f64::from(rect.y),
                    f64::from(rect.w),
                    f64::from(rect.h),
                );
            }
            Prim::StrokeRect { rect, color, width } => {
                ctx.set_stroke_style_str(color);
                ctx.set_line_width(*width);
                ctx.stroke_rect(
                    f64::from(rect.x),
                    f64::from(rect.y),
                    f64::from(rect.w),
                    f64::from(rect.h),
                );
            }
            Prim::Text {
                x,
                y,
                text,
                font,
                color,
                align,
                baseline,
            } => {
                ctx.set_fill_style_str(color);
                let weight = if font.bold { "bold " } else { "" };
                ctx.set_font(&format!("{weight}{}px {JP_SANS}", font.size_px));
                ctx.set_text_align(match align {
                    Align::Left => "left",
                    Align::Center => "center",
                });
                ctx.set_text_baseline(match baseline {
                    Baseline::Top => "top",
                    Baseline::Middle => "middle",
                });
                let _ = ctx.fill_text(text, f64::from(*x), f64::from(*y));
            }
        }
    }
}
