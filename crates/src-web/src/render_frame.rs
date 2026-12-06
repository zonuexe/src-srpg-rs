//! core の表示リスト (`src_core::render::RenderFrame`) を Canvas に描く。
//! 座標・色・文字の配置は core が決めるので、ここは図形を順に描くだけ。

use src_core::render::{Align, Baseline, FontFamily, Prim, RenderFrame};
use src_core::{CANVAS_HEIGHT, CANVAS_WIDTH};
use web_sys::CanvasRenderingContext2d;

use crate::assets::Assets;
use crate::render::JP_SANS;

pub fn execute(ctx: &CanvasRenderingContext2d, assets: &Assets, frame: &RenderFrame) {
    if let Some(color) = frame.clear {
        ctx.set_fill_style_str(color);
        ctx.fill_rect(0.0, 0.0, f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
    }
    for cmd in frame.sorted_cmds() {
        draw(ctx, assets, &cmd.prim);
    }
}

fn draw(ctx: &CanvasRenderingContext2d, assets: &Assets, prim: &Prim) {
    match prim {
        Prim::FillRect { rect, color } => {
            ctx.set_fill_style_str(color);
            ctx.fill_rect(rect.x, rect.y, rect.w, rect.h);
        }
        Prim::StrokeRect { rect, color, width } => {
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*width);
            ctx.stroke_rect(rect.x, rect.y, rect.w, rect.h);
        }
        Prim::FillPolygon { points, color } => {
            let Some((&(x0, y0), rest)) = points.split_first() else {
                return;
            };
            ctx.set_fill_style_str(color);
            ctx.begin_path();
            ctx.move_to(x0, y0);
            for &(x, y) in rest {
                ctx.line_to(x, y);
            }
            ctx.close_path();
            ctx.fill();
        }
        Prim::StrokeDashedRect {
            rect,
            color,
            width,
            dash,
        } => {
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*width);
            let pattern = js_sys::Array::of2(&dash.0.into(), &dash.1.into());
            ctx.set_line_dash(&pattern.into()).ok();
            ctx.stroke_rect(rect.x, rect.y, rect.w, rect.h);
            ctx.set_line_dash(&js_sys::Array::new().into()).ok();
        }
        Prim::Polyline {
            points,
            color,
            width,
        } => {
            let Some((&(x0, y0), rest)) = points.split_first() else {
                return;
            };
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(*width);
            ctx.begin_path();
            ctx.move_to(x0, y0);
            for &(x, y) in rest {
                ctx.line_to(x, y);
            }
            ctx.stroke();
        }
        Prim::Alpha { alpha, prims } => {
            ctx.save();
            ctx.set_global_alpha((ctx.global_alpha() * alpha).clamp(0.0, 1.0));
            for p in prims {
                draw(ctx, assets, p);
            }
            ctx.restore();
        }
        Prim::FillCircle { cx, cy, r, color } => {
            ctx.set_fill_style_str(color);
            ctx.begin_path();
            let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
        Prim::Sprite {
            key,
            rect,
            alpha,
            fallback,
        } => match assets.transparent_image(key) {
            Some(canvas) => {
                let prev = ctx.global_alpha();
                ctx.set_global_alpha((prev * alpha).clamp(0.0, 1.0));
                let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    &canvas, rect.x, rect.y, rect.w, rect.h,
                );
                ctx.set_global_alpha(prev);
            }
            None => {
                for p in fallback {
                    draw(ctx, assets, p);
                }
            }
        },
        Prim::Clip { rect, prims } => {
            ctx.save();
            ctx.begin_path();
            ctx.rect(rect.x, rect.y, rect.w, rect.h);
            ctx.clip();
            for p in prims {
                draw(ctx, assets, p);
            }
            ctx.restore();
        }
        Prim::Image {
            keys,
            rect,
            overlay,
            fallback,
        } => match keys.iter().find_map(|k| assets.find_image(k)) {
            Some(img) => {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                    img, rect.x, rect.y, rect.w, rect.h,
                );
                for p in overlay {
                    draw(ctx, assets, p);
                }
            }
            None => {
                for p in fallback {
                    draw(ctx, assets, p);
                }
            }
        },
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
            let style = if font.italic { "italic " } else { "" };
            let weight = if font.bold { "bold " } else { "" };
            let family = match font.family {
                FontFamily::Ui => JP_SANS,
                FontFamily::Serif => "'Times New Roman', serif",
                FontFamily::Sans => "sans-serif",
                FontFamily::Mono => "monospace",
            };
            ctx.set_font(&format!("{style}{weight}{}px {family}", font.size_px));
            ctx.set_text_align(match align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            });
            ctx.set_text_baseline(match baseline {
                Baseline::Top => "top",
                Baseline::Middle => "middle",
                Baseline::Bottom => "bottom",
                Baseline::Alphabetic => "alphabetic",
            });
            let _ = ctx.fill_text(text, *x, *y);
        }
    }
}
