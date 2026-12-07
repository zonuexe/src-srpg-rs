//! core の表示リスト (`src_core::render::RenderFrame`) を Canvas に描く。
//! 座標・色・文字の配置は core が決めるので、ここは図形を順に描くだけ。

use src_core::render::{Align, Baseline, FontFamily, Picture, Place, Prim, RenderFrame, Stroke};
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
        Prim::Polygon {
            points,
            fill,
            stroke,
        } => {
            let Some((&(x0, y0), rest)) = points.split_first() else {
                return;
            };
            ctx.begin_path();
            ctx.move_to(x0, y0);
            for &(x, y) in rest {
                ctx.line_to(x, y);
            }
            ctx.close_path();
            fill_and_stroke(ctx, fill.as_deref(), stroke.as_ref());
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
        Prim::Ellipse {
            cx,
            cy,
            rx,
            ry,
            fill,
            stroke,
        } => {
            // 半径 0 以下は Canvas が例外を投げる。
            if *rx <= 0.0 || *ry <= 0.0 {
                return;
            }
            ctx.begin_path();
            let _ = ctx.ellipse(*cx, *cy, *rx, *ry, 0.0, 0.0, std::f64::consts::TAU);
            fill_and_stroke(ctx, fill.as_deref(), stroke.as_ref());
        }
        Prim::Arc {
            cx,
            cy,
            r,
            start,
            end,
            pie_fill,
            stroke,
        } => {
            if let Some(color) = pie_fill {
                ctx.begin_path();
                ctx.move_to(*cx, *cy);
                let _ = ctx.arc_with_anticlockwise(*cx, *cy, *r, *start, *end, true);
                ctx.close_path();
                ctx.set_fill_style_str(color);
                ctx.fill();
            }
            ctx.begin_path();
            let _ = ctx.arc_with_anticlockwise(*cx, *cy, *r, *start, *end, true);
            fill_and_stroke(ctx, None, Some(stroke));
        }
        Prim::Picture(pic) => draw_picture(ctx, assets, pic),
        Prim::ClearRect { rect } => ctx.clear_rect(rect.x, rect.y, rect.w, rect.h),
        Prim::Offscreen { prims } => match offscreen(ctx) {
            Some((canvas, layer)) => {
                for p in prims {
                    draw(&layer, assets, p);
                }
                let _ = ctx.draw_image_with_html_canvas_element(&canvas, 0.0, 0.0);
            }
            None => {
                for p in prims {
                    draw(ctx, assets, p);
                }
            }
        },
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
            let family: std::borrow::Cow<str> = match &font.family {
                FontFamily::Ui => JP_SANS.into(),
                FontFamily::Serif => "'Times New Roman', serif".into(),
                FontFamily::Sans => "sans-serif".into(),
                FontFamily::Mono => "monospace".into(),
                // シナリオが名指しした書体。無ければ UI 書体で代える。
                FontFamily::Named(name) => format!("'{name}', {JP_SANS}").into(),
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

/// 直前に作ったパスを `fill` で塗ってから `stroke` で縁取る。
fn fill_and_stroke(ctx: &CanvasRenderingContext2d, fill: Option<&str>, stroke: Option<&Stroke>) {
    if let Some(color) = fill {
        ctx.set_fill_style_str(color);
        ctx.fill();
    }
    if let Some(s) = stroke {
        ctx.set_stroke_style_str(&s.color);
        ctx.set_line_width(s.width);
        ctx.stroke();
    }
}

/// `ctx` と同じ大きさの透明な画面。
fn offscreen(
    ctx: &CanvasRenderingContext2d,
) -> Option<(web_sys::HtmlCanvasElement, CanvasRenderingContext2d)> {
    use wasm_bindgen::JsCast;
    let main = ctx.canvas()?;
    let canvas: web_sys::HtmlCanvasElement = web_sys::window()?
        .document()?
        .create_element("canvas")
        .ok()?
        .dyn_into()
        .ok()?;
    canvas.set_width(main.width());
    canvas.set_height(main.height());
    let layer = canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    Some((canvas, layer))
}

/// スクリプトの `PaintPicture` の 1 枚。大きさを省いた向きは実寸で描き、`Place::Center`
/// はその大きさで位置を決める。`transparent` の色キー透過版がまだ作れていなければ元の
/// 画像で描き、次のフレームから透過版になる。
fn draw_picture(ctx: &CanvasRenderingContext2d, assets: &Assets, pic: &Picture) {
    let canvas = if pic.transparent {
        assets.transparent_image(&pic.key)
    } else {
        None
    };
    let image = if canvas.is_none() {
        assets.find_image(&pic.key)
    } else {
        None
    };
    let (natural_w, natural_h) = match (&canvas, image) {
        (Some(c), _) => (f64::from(c.width()), f64::from(c.height())),
        (None, Some(img)) => (
            f64::from(img.natural_width()),
            f64::from(img.natural_height()),
        ),
        (None, None) => return,
    };
    let w = pic.w.unwrap_or(natural_w);
    let h = pic.h.unwrap_or(natural_h);
    let start = |place: Place, size: f64| match place {
        Place::Start(v) => v,
        Place::Center(c) => c - size / 2.0,
    };
    let (x, y) = (start(pic.x, w), start(pic.y, h));
    let blit = |dx: f64, dy: f64| match (&canvas, image) {
        (Some(c), _) => ctx.draw_image_with_html_canvas_element_and_dw_and_dh(c, dx, dy, w, h),
        (None, Some(img)) => {
            ctx.draw_image_with_html_image_element_and_dw_and_dh(img, dx, dy, w, h)
        }
        (None, None) => Ok(()),
    };

    let filter = match (pic.monochrome, pic.sepia) {
        (false, false) => None,
        (true, false) => Some("grayscale(1)"),
        (false, true) => Some("sepia(1)"),
        (true, true) => Some("grayscale(1) sepia(1)"),
    };
    if let Some(f) = filter {
        ctx.set_filter(f);
    }
    if !pic.flip_x && !pic.flip_y && pic.rotation_deg == 0.0 {
        let _ = blit(x, y);
    } else {
        // 画像の中心を原点にして回転 → 反転 → 描く。
        ctx.save();
        ctx.translate(x + w / 2.0, y + h / 2.0).ok();
        if pic.rotation_deg != 0.0 {
            ctx.rotate(pic.rotation_deg.to_radians()).ok();
        }
        if pic.flip_x || pic.flip_y {
            let sx = if pic.flip_x { -1.0 } else { 1.0 };
            let sy = if pic.flip_y { -1.0 } else { 1.0 };
            ctx.scale(sx, sy).ok();
        }
        let _ = blit(-w / 2.0, -h / 2.0);
        ctx.restore();
    }
    if filter.is_some() {
        ctx.set_filter("none");
    }
}
