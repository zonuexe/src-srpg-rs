//! `.eve` の描画命令 (`PaintString` / `Line` / `Circle` / `PaintPicture` / `ClearPicture` 等)
//! で積んだ [`ScriptOverlay`] の表示リスト。
//!
//! 命令は順に描き、`Font` / `Color` / `FillStyle` / `FillColor` / `DrawWidth` は後続の
//! 描画のペンを変える。ペンの初期値は overlay が覚えている現在値で、原典の
//! `ObjColor` 等と同じく `ClearPicture` を跨いで残る (毎フレーム `ClearPicture` する
//! 戦闘アニメで命令列から `Color` が消えても色が保たれる)。
//!
//! 既知のずれ: 覚えている現在値は命令列の「最後の」値なので、同じ命令列で最初の
//! `Color` より前にある描画も最後の色になる (原典は描いた時点の色)。

use crate::render::{
    Align, Area, Baseline, Color, Font, FontFamily, Layer, Picture, Place, Prim, RenderFrame,
    Stroke,
};
use crate::scene::map_view::{MAP_AREA_H, MAP_AREA_W, MAP_AREA_X, MAP_AREA_Y};
use crate::script_overlay::{DrawCmd, ScriptOverlay};

/// 座標 `-` (中央寄せ) の画像の中心。原典のマップウィンドウ (480×480) の中央。
const PICTURE_CENTER: f64 = 240.0;
/// 大きさを指定しない画像の半分マスクに使う大きさ (実寸は描画側しか知らない)。
const HALF_MASK_DEFAULT_SIZE: f64 = 32.0;
/// 半分マスクの色 (原典は背景色。ここでは黒で覆う)。
const HALF_MASK_COLOR: &str = "#000000";

/// 後続の描画に効くペンの状態。
struct Pen {
    font: Font,
    text_color: Color,
    line_color: Color,
    line_width: f64,
    fill_solid: bool,
    fill_color: Color,
}

impl Pen {
    fn from_overlay(o: &ScriptOverlay) -> Self {
        let (font, text_color) = match &o.current_font {
            Some((family, size_pt, color)) => (script_font(family, *size_pt), color.clone()),
            None => (Font::new(14, false), "#ffffff".to_string()),
        };
        let line_width = if o.current_line_width > 0.0 {
            o.current_line_width
        } else {
            1.0
        };
        Self {
            font,
            text_color: text_color.into(),
            line_color: non_empty_or(&o.current_color, "#ffffff"),
            line_width,
            fill_solid: o.current_fill_solid,
            fill_color: non_empty_or(&o.current_fill_color, "#000000"),
        }
    }

    /// 図形の中の塗り (`FillStyle` が塗りつぶしのときだけ)。
    fn fill(&self) -> Option<Color> {
        self.fill_solid.then(|| self.fill_color.clone())
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.line_color.clone(), self.line_width)
    }
}

fn non_empty_or(s: &str, default: &'static str) -> Color {
    if s.is_empty() {
        default.into()
    } else {
        s.to_string().into()
    }
}

/// `Font` 命令の書体と大きさ。描画側は pt をそのまま px として使う。
fn script_font(family: &str, size_pt: u32) -> Font {
    let font = Font::new(size_pt, false);
    if family.is_empty() {
        font
    } else {
        font.with_family(FontFamily::Named(family.to_string()))
    }
}

/// スクリプト描画の表示リスト (`clear: None`、`Layer::ScriptOverlay`)。描画先は原典
/// どおりマップウィンドウで、はみ出した分 (画面外から滑り込む文字列など) は右の
/// ステータス欄に描かない。`ClearPicture x1 y1 x2 y2` があるときは別の画面に描いてから
/// 重ねる (直接描くと消去で下の盤面まで消えてしまう)。
pub fn build_script_frame(overlay: &ScriptOverlay) -> RenderFrame {
    let mut f = RenderFrame::default();
    if overlay.cmds.is_empty() {
        return f;
    }
    let clip = Prim::Clip {
        rect: Area::new(
            f64::from(MAP_AREA_X),
            f64::from(MAP_AREA_Y),
            f64::from(MAP_AREA_W),
            f64::from(MAP_AREA_H),
        ),
        prims: script_prims(overlay),
    };
    let erases = overlay
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::ClearRect { .. }));
    f.push(
        Layer::ScriptOverlay,
        if erases {
            Prim::Offscreen { prims: vec![clip] }
        } else {
            clip
        },
    );
    f
}

fn script_prims(overlay: &ScriptOverlay) -> Vec<Prim> {
    let mut pen = Pen::from_overlay(overlay);
    let mut out = Vec::new();
    for cmd in &overlay.cmds {
        match cmd {
            DrawCmd::SetFont {
                family,
                size_pt,
                color,
            } => {
                pen.font = script_font(family, *size_pt);
                pen.text_color = color.clone().into();
            }
            DrawCmd::SetColor { color } => pen.line_color = color.clone().into(),
            DrawCmd::SetLineWidth(n) => pen.line_width = *n,
            DrawCmd::SetFillSolid(solid) => pen.fill_solid = *solid,
            DrawCmd::SetFillColor { color } => pen.fill_color = color.clone().into(),
            DrawCmd::PaintString {
                x,
                y,
                text,
                center_x,
                center_y,
            } => out.push(Prim::Text {
                x: *x,
                y: *y,
                text: text.clone(),
                font: pen.font.clone(),
                color: pen.text_color.clone(),
                // 座標 `-` は文字列の中心をマップウィンドウの中央に合わせる。
                align: if *center_x {
                    Align::Center
                } else {
                    Align::Left
                },
                baseline: if *center_y {
                    Baseline::Middle
                } else {
                    Baseline::Top
                },
            }),
            DrawCmd::Line { x1, y1, x2, y2 } => out.push(Prim::Polyline {
                points: vec![(*x1, *y1), (*x2, *y2)],
                color: pen.line_color.clone(),
                width: 1.0,
            }),
            DrawCmd::PSet { x, y } => out.push(Prim::FillRect {
                rect: Area::new(*x, *y, 1.0, 1.0),
                color: pen.line_color.clone(),
            }),
            DrawCmd::FillRect { x, y, w, h } => out.push(Prim::FillRect {
                rect: Area::new(*x, *y, *w, *h),
                color: pen.line_color.clone(),
            }),
            DrawCmd::Fade { color, alpha } => out.push(Prim::Alpha {
                alpha: *alpha,
                prims: vec![Prim::FillRect {
                    rect: Area::new(
                        0.0,
                        0.0,
                        f64::from(crate::CANVAS_WIDTH),
                        f64::from(crate::CANVAS_HEIGHT),
                    ),
                    color: color.clone().into(),
                }],
            }),
            DrawCmd::Circle { cx, cy, r } => out.push(ellipse(&pen, *cx, *cy, *r, *r)),
            DrawCmd::Oval { cx, cy, r, ratio } => {
                out.push(ellipse(&pen, *cx, *cy, *r, *r * *ratio));
            }
            DrawCmd::Arc {
                cx,
                cy,
                r,
                start_deg,
                end_deg,
            } => {
                // SRC は右 = 0・反時計回りに増える (上 = 90)。Canvas は y 軸が下向きなので
                // SRC の角 θ は Canvas の角 -θ になり、start→end は Canvas 上で角度の減る
                // 向き (反時計回り) に描く。
                out.push(Prim::Arc {
                    cx: *cx,
                    cy: *cy,
                    r: *r,
                    start: -start_deg.to_radians(),
                    end: -end_deg.to_radians(),
                    pie_fill: pen.fill(),
                    stroke: pen.stroke(),
                });
            }
            DrawCmd::Polygon { points } => {
                if points.len() >= 2 {
                    out.push(Prim::Polygon {
                        points: points.clone(),
                        fill: pen.fill(),
                        stroke: Some(pen.stroke()),
                    });
                }
            }
            DrawCmd::ClearRect { x1, y1, x2, y2 } => out.push(Prim::ClearRect {
                rect: Area::new(
                    x1.min(*x2),
                    y1.min(*y2),
                    (x2 - x1).abs() + 1.0,
                    (y2 - y1).abs() + 1.0,
                ),
            }),
            DrawCmd::Picture {
                path,
                x,
                y,
                w,
                h,
                transparent,
                flip_x,
                flip_y,
                monochrome,
                sepia,
                half_mode,
                rotation_deg,
                as_background: _,
                persist: _,
                center_x,
                center_y,
            } => {
                let place = |v: f64, center: bool| {
                    if center {
                        Place::Center(PICTURE_CENTER)
                    } else {
                        Place::Start(v)
                    }
                };
                out.push(Prim::Picture(Box::new(Picture {
                    key: image_key(path),
                    x: place(*x, *center_x),
                    y: place(*y, *center_y),
                    w: *w,
                    h: *h,
                    transparent: *transparent,
                    flip_x: *flip_x,
                    flip_y: *flip_y,
                    rotation_deg: *rotation_deg,
                    monochrome: *monochrome,
                    sepia: *sepia,
                })));
                if !half_mode.is_empty() {
                    let iw = w.unwrap_or(HALF_MASK_DEFAULT_SIZE);
                    let ih = h.unwrap_or(HALF_MASK_DEFAULT_SIZE);
                    let start = |v: f64, size: f64, center: bool| {
                        if center {
                            PICTURE_CENTER - size / 2.0
                        } else {
                            v
                        }
                    };
                    let rect =
                        Area::new(start(*x, iw, *center_x), start(*y, ih, *center_y), iw, ih);
                    out.extend(half_mask(rect, half_mode));
                }
            }
        }
    }
    out
}

fn ellipse(pen: &Pen, cx: f64, cy: f64, rx: f64, ry: f64) -> Prim {
    Prim::Ellipse {
        cx,
        cy,
        rx,
        ry,
        fill: pen.fill(),
        stroke: Some(pen.stroke()),
    }
}

/// `Bitmap\Unit\foo.bmp` 等の Windows パスから素材名 (`foo.bmp`) を取り出す。
fn image_key(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

/// `PaintPicture` の `上半分` / `下半分` / `左半分` / `右半分` / `右上` / `左上` / `右下` /
/// `左下`: 残さない側を覆う図形。原典は画像処理で切り落とすが、ここでは上から黒で塗る。
fn half_mask(r: Area, mode: &str) -> Option<Prim> {
    let Area { x, y, w, h } = r;
    let (hw, hh) = (w / 2.0, h / 2.0);
    let rect = |x, y, w, h| {
        Some(Prim::FillRect {
            rect: Area::new(x, y, w, h),
            color: HALF_MASK_COLOR.into(),
        })
    };
    let tri = |points: [(f64, f64); 3]| {
        Some(Prim::Polygon {
            points: points.to_vec(),
            fill: Some(HALF_MASK_COLOR.into()),
            stroke: None,
        })
    };
    match mode {
        "上半分" => rect(x, y + hh, w, hh),
        "下半分" => rect(x, y, w, hh),
        "左半分" => rect(x + hw, y, hw, h),
        "右半分" => rect(x, y, hw, h),
        "右上" => tri([(x, y + h), (x + w, y + h), (x, y)]),
        "左上" => tri([(x + w, y), (x + w, y + h), (x, y + h)]),
        "右下" => tri([(x, y), (x + w, y), (x, y + h)]),
        "左下" => tri([(x, y), (x + w, y), (x + w, y + h)]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay(cmds: Vec<DrawCmd>) -> ScriptOverlay {
        let mut o = ScriptOverlay::default();
        for c in cmds {
            o.push(c);
        }
        o
    }

    fn inner(f: &RenderFrame) -> Vec<Prim> {
        let cmds = f.sorted_cmds();
        assert_eq!(cmds.len(), 1);
        match &cmds[0].prim {
            Prim::Clip { prims, .. } => prims.clone(),
            Prim::Offscreen { prims } => match &prims[0] {
                Prim::Clip { prims, .. } => prims.clone(),
                p => panic!("{p:?}"),
            },
            p => panic!("{p:?}"),
        }
    }

    /// ペンの変更は後続の描画にだけ効く。
    #[test]
    fn pen_changes_apply_to_later_commands() {
        let o = overlay(vec![
            DrawCmd::SetColor {
                color: "#ff0000".into(),
            },
            DrawCmd::Line {
                x1: 0.0,
                y1: 0.0,
                x2: 1.0,
                y2: 1.0,
            },
            DrawCmd::SetColor {
                color: "#00ff00".into(),
            },
            DrawCmd::PSet { x: 2.0, y: 3.0 },
            DrawCmd::SetFillSolid(true),
            DrawCmd::Circle {
                cx: 5.0,
                cy: 5.0,
                r: 2.0,
            },
        ]);
        let p = inner(&build_script_frame(&o));
        assert!(matches!(&p[0], Prim::Polyline { color, .. } if color == "#ff0000"));
        assert!(matches!(&p[1], Prim::FillRect { color, .. } if color == "#00ff00"));
        let Prim::Ellipse { fill, stroke, .. } = &p[2] else {
            panic!("{:?}", p[2]);
        };
        assert_eq!(fill.as_deref(), Some("#000000"));
        assert_eq!(stroke.as_ref().unwrap().color, "#00ff00");
    }

    /// 命令列に `Color` が無ければ、前のフレームから残った色で描く。
    #[test]
    fn pen_starts_from_the_remembered_state() {
        let mut o = overlay(vec![DrawCmd::SetColor {
            color: "#123456".into(),
        }]);
        o.defer_clear();
        o.push(DrawCmd::PSet { x: 0.0, y: 0.0 });
        let p = inner(&build_script_frame(&o));
        assert!(matches!(&p[0], Prim::FillRect { color, .. } if color == "#123456"));
    }

    /// `ClearPicture` で消したときだけ別画面に描く。
    #[test]
    fn erasing_draws_offscreen() {
        let line = DrawCmd::Line {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        let plain = build_script_frame(&overlay(vec![line.clone()]));
        assert!(matches!(plain.sorted_cmds()[0].prim, Prim::Clip { .. }));
        let erased = build_script_frame(&overlay(vec![
            line,
            DrawCmd::ClearRect {
                x1: 10.0,
                y1: 10.0,
                x2: 0.0,
                y2: 0.0,
            },
        ]));
        assert!(matches!(
            erased.sorted_cmds()[0].prim,
            Prim::Offscreen { .. }
        ));
        let p = inner(&erased);
        assert_eq!(
            p[1],
            Prim::ClearRect {
                rect: Area::new(0.0, 0.0, 11.0, 11.0)
            }
        );
    }

    /// 中央寄せの画像は中心だけ決め、半分マスクは指定の大きさ (無ければ 32) で覆う。
    #[test]
    fn centered_picture_with_half_mask() {
        let o = overlay(vec![DrawCmd::Picture {
            path: "Bitmap\\Event\\a.bmp".into(),
            x: 0.0,
            y: 100.0,
            w: None,
            h: None,
            transparent: false,
            flip_x: false,
            flip_y: false,
            monochrome: false,
            sepia: false,
            half_mode: "上半分".into(),
            rotation_deg: 0.0,
            as_background: false,
            persist: false,
            center_x: true,
            center_y: false,
        }]);
        let p = inner(&build_script_frame(&o));
        let Prim::Picture(pic) = &p[0] else {
            panic!("{:?}", p[0]);
        };
        assert_eq!(pic.key, "a.bmp");
        assert_eq!(pic.x, Place::Center(PICTURE_CENTER));
        assert_eq!(pic.y, Place::Start(100.0));
        assert!(
            matches!(&p[1], Prim::FillRect { rect, .. } if *rect == Area::new(224.0, 116.0, 32.0, 16.0))
        );
    }

    #[test]
    fn empty_overlay_draws_nothing() {
        assert!(build_script_frame(&ScriptOverlay::default())
            .sorted_cmds()
            .is_empty());
    }
}
