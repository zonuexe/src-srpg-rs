//! Canvas 2D 描画レイヤ / Canvas 2D drawing layer.
//!
//! `src-core` の論理シーン定義を受け取り、Canvas に描画する。原典 VB5 の
//! `Form` 描画と等価な役割。

use web_sys::CanvasRenderingContext2d;

use src_core::scene::frame::FrameView;
use src_core::scene::map_view::{
    MAP_AREA_H, MAP_AREA_W, MAP_AREA_X, MAP_AREA_Y, MAP_VIEW_HEIGHT, MAP_VIEW_WIDTH,
};
use src_core::{Scene, CANVAS_HEIGHT, CANVAS_WIDTH};

use crate::assets::Assets;

pub(crate) const JP_SANS: &str =
    "'ＭＳ Ｐゴシック', 'Hiragino Kaku Gothic ProN', 'Yu Gothic UI', sans-serif";

/// 1 フレームを描く。入力は core が組み立てた [`FrameView`] だけ。
pub fn draw_scene(ctx: &CanvasRenderingContext2d, assets: &Assets, frame: &FrameView) {
    let FrameView {
        scene,
        database,
        scroll,
        last_message,
        dialog: pending_dialog,
        script_overlay,
        command_menu,
        hotpoints,
        battle_anim,
        ..
    } = *frame;
    let reaction_data = frame.reaction.as_ref();
    let weapon_select_data = frame.weapon_select.as_ref();
    // 表示リストへ移したシーンは core のフレームを描く (`docs/RENDER_REDESIGN.md`)。
    let listed = src_core::render::build_frame(frame);
    if let Some(rf) = &listed {
        crate::render_frame::execute(ctx, assets, rf);
    } else {
        clear(ctx, src_core::scene::LETTERBOX_COLOR);
    }
    match scene {
        _ if listed.is_some() => {}
        // 表示リスト (`src_core::render::build_frame`) で描く。
        Scene::Title
        | Scene::Configuration
        | Scene::Intermission
        | Scene::PilotList
        | Scene::UnitList
        | Scene::UnitDetail => {}
        Scene::MapView => {
            // .eve が Hotpoint 付きの独自画面（タイトル / OP / 難易度設定 /
            // キャラメイキング等）を script_overlay で描いている間は、その画面が
            // 完結した UI なのでマップ・行動オーバーレイ・ステージ状態オーバーレイ
            // を描かず .eve の描画のみを表示する。エンジン既定の UI（ステータス
            // パネル / メッセージボックス / Briefing 暗幕）が独自画面に重なる
            // 不具合を防ぐ。
            let custom_screen = !hotpoints.is_empty() && !script_overlay.cmds.is_empty();
            // `.eve` が opening 等を描画中なら、エンジンのフォールバック表示
            // (no-map 警告 / Briefing 全画面暗幕) は抑制する。Talk dialog 中も
            // 同様: ストーリー演出を engine UI が遮ってはならない。
            let script_active = !script_overlay.cmds.is_empty() || pending_dialog.is_some();
            if custom_screen {
                draw_script_overlay(ctx, script_overlay, assets);
            } else {
                // 盤面 (地形・範囲・ユニット・カーソル) は core の表示リスト。
                if let Some(board) = src_core::scene::map_view::build_map_frame(frame) {
                    crate::render_frame::execute(ctx, assets, &board);
                }
                draw_map_view(ctx, frame, assets, script_active);
                // .eve スクリプトの蓄積描画コマンドは MapView のみで表示。
                // 設定画面 / タイトルへの透過を防ぐ。
                draw_script_overlay(ctx, script_overlay, assets);
                // ネイティブ戦闘演出 (命中フラッシュ・着弾・ダメージ数字)。
                // ユニットチップの上、コマンドメニュー/暗幕の下に重ねる。
                if let Some(anim) = battle_anim {
                    use src_core::scene::combat_view;
                    let fx = combat_view::build_battle_effects_frame(anim, scroll);
                    crate::render_frame::execute(ctx, assets, &fx);
                    // 戦闘会話窓 (攻防 2 機の HP/EN + 攻撃側のメッセージ)。
                    if let Some(win) =
                        combat_view::build_combat_window_frame(database, anim, last_message)
                    {
                        crate::render_frame::execute(ctx, assets, &win);
                    }
                }
                // コマンドメニュー（ユニット / マップ）
                if let Some(m) = command_menu {
                    let rf = src_core::scene::command_menu::build_command_menu_frame(m);
                    crate::render_frame::execute(ctx, assets, &rf);
                }
            }
        }
    }
    // 反撃手段選択中はオリジナル風の戦闘窓を最優先で描画 (素の Menu より上)。
    if let Some(rd) = reaction_data {
        let rf = src_core::scene::reaction::build_reaction_frame(rd, database);
        crate::render_frame::execute(ctx, assets, &rf);
        return;
    }
    // 武器選択中も同様に専用窓を描画。
    if let Some(wd) = weapon_select_data {
        let rf = src_core::scene::weapon_select::build_weapon_select_frame(wd, database);
        crate::render_frame::execute(ctx, assets, &rf);
        return;
    }
    // 対話ウィンドウは全シーンより上に描く (`scene::dialog::build_dialog_frame`)。
    if let Some(rf) = pending_dialog
        .and_then(|d| src_core::scene::dialog::build_dialog_frame(d, hotpoints, database))
    {
        crate::render_frame::execute(ctx, assets, &rf);
    }
}

/// `.eve` の `PaintString` / `Line` / `Font` 等で蓄積された
/// `ScriptOverlay` を Canvas に流し込む。
fn draw_script_overlay(
    out: &CanvasRenderingContext2d,
    overlay: &src_core::ScriptOverlay,
    assets: &Assets,
) {
    use src_core::DrawCmd as D;
    // 矩形消去 (`ClearPicture x1 y1 x2 y2`) があるときは、オーバーレイを別レイヤに描いて
    // から合成する (直接描くと消去で下のマップまで消えてしまう)。
    let layer = overlay
        .cmds
        .iter()
        .any(|c| matches!(c, D::ClearRect { .. }))
        .then(|| overlay_layer(out))
        .flatten();
    let ctx: &CanvasRenderingContext2d = layer.as_ref().map_or(out, |(_, c)| c);
    // 原典の描画先はマップウィンドウ (480×480)。はみ出した分 (画面外から滑り込む
    // 文字列など) は右のステータス欄に描かない。
    ctx.save();
    ctx.begin_path();
    ctx.rect(
        f64::from(MAP_AREA_X),
        f64::from(MAP_AREA_Y),
        f64::from(MAP_AREA_W),
        f64::from(MAP_AREA_H),
    );
    ctx.clip();
    // ペン状態は overlay の永続フィールドから seed する。SRC の ObjColor/ObjFillStyle/
    // ObjFillColor/ObjDrawWidth は ClearPicture を跨いで保持されるため、毎フレーム
    // ClearPicture される戦闘アニメで cmds から SetColor 等が消えても色/塗りが残る
    // (seed しないと既定の白/無塗りに戻ってしまう)。cmds 内の SetXxx は順次上書きする。
    let (mut font_str, mut text_color) = match &overlay.current_font {
        Some((family, size_pt, color)) => {
            let family = if family.is_empty() {
                JP_SANS.to_string()
            } else {
                format!("'{family}', {JP_SANS}")
            };
            (format!("{size_pt}px {family}"), color.clone())
        }
        None => (format!("14px {JP_SANS}"), "#ffffff".to_string()),
    };
    let mut stroke_color = if overlay.current_color.is_empty() {
        "#ffffff".to_string()
    } else {
        overlay.current_color.clone()
    };
    // 図形 (Circle/Oval/Polygon/Arc) の塗り状態。FillStyle / FillColor で更新。
    let mut line_width = if overlay.current_line_width > 0.0 {
        overlay.current_line_width
    } else {
        1.0
    };
    let mut fill_solid = overlay.current_fill_solid;
    let mut fill_color = if overlay.current_fill_color.is_empty() {
        "#000000".to_string()
    } else {
        overlay.current_fill_color.clone()
    };
    for cmd in &overlay.cmds {
        match cmd {
            D::SetFont {
                family,
                size_pt,
                color,
            } => {
                let family = if family.is_empty() {
                    JP_SANS.to_string()
                } else {
                    format!("'{family}', {JP_SANS}")
                };
                font_str = format!("{size_pt}px {family}");
                text_color = color.clone();
            }
            D::SetColor { color } => {
                stroke_color = color.clone();
            }
            D::PaintString {
                x,
                y,
                text,
                center_x,
                center_y,
            } => {
                ctx.set_font(&font_str);
                // 座標 `-` は文字列の中心をマップウィンドウの中央に合わせる。
                ctx.set_text_align(if *center_x { "center" } else { "left" });
                ctx.set_text_baseline(if *center_y { "middle" } else { "top" });
                ctx.set_fill_style_str(&text_color);
                let _ = ctx.fill_text(text, *x, *y);
            }
            D::Line { x1, y1, x2, y2 } => {
                ctx.set_stroke_style_str(&stroke_color);
                ctx.set_line_width(1.0);
                ctx.begin_path();
                ctx.move_to(*x1, *y1);
                ctx.line_to(*x2, *y2);
                ctx.stroke();
            }
            D::PSet { x, y } => {
                ctx.set_fill_style_str(&stroke_color);
                ctx.fill_rect(*x, *y, 1.0, 1.0);
            }
            D::FillRect { x, y, w, h } => {
                ctx.set_fill_style_str(&stroke_color);
                ctx.fill_rect(*x, *y, *w, *h);
            }
            D::Fade { color, alpha } => {
                let prev_alpha = ctx.global_alpha();
                ctx.set_global_alpha(*alpha);
                ctx.set_fill_style_str(color);
                ctx.fill_rect(0.0, 0.0, f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
                ctx.set_global_alpha(prev_alpha);
            }
            D::SetLineWidth(n) => {
                line_width = *n;
                ctx.set_line_width(*n);
            }
            D::SetFillSolid(solid) => {
                fill_solid = *solid;
            }
            D::SetFillColor { color } => {
                fill_color = color.clone();
            }
            D::Circle { cx, cy, r } => {
                draw_ellipse_overlay(
                    ctx,
                    *cx,
                    *cy,
                    *r,
                    *r,
                    &stroke_color,
                    line_width,
                    fill_solid,
                    &fill_color,
                );
            }
            D::Oval { cx, cy, r, ratio } => {
                draw_ellipse_overlay(
                    ctx,
                    *cx,
                    *cy,
                    *r,
                    *r * *ratio,
                    &stroke_color,
                    line_width,
                    fill_solid,
                    &fill_color,
                );
            }
            D::ClearRect { x1, y1, x2, y2 } => {
                let (x, y) = (x1.min(*x2), y1.min(*y2));
                ctx.clear_rect(x, y, (x2 - x1).abs() + 1.0, (y2 - y1).abs() + 1.0);
            }
            D::Arc {
                cx,
                cy,
                r,
                start_deg,
                end_deg,
            } => {
                // SRC: 右向き=0・反時計回り増加 (数学座標系、上向き=90)。
                // Canvas は y 軸が下向きなので、SRC 角 θ の点は canvas 角 -θ に来る。
                // SRC は start→end を CCW(数学) 方向に描くため、canvas 上では角度が
                // 減少する向き = anticlockwise=true で描く (C# DrawArc の負 sweep と同等)。
                let start = -*start_deg * core::f64::consts::PI / 180.0;
                let end = -*end_deg * core::f64::consts::PI / 180.0;
                if fill_solid {
                    ctx.begin_path();
                    ctx.move_to(*cx, *cy);
                    let _ = ctx.arc_with_anticlockwise(*cx, *cy, *r, start, end, true);
                    ctx.close_path();
                    ctx.set_fill_style_str(&fill_color);
                    ctx.fill();
                }
                ctx.begin_path();
                let _ = ctx.arc_with_anticlockwise(*cx, *cy, *r, start, end, true);
                ctx.set_stroke_style_str(&stroke_color);
                ctx.set_line_width(line_width);
                ctx.stroke();
            }
            D::Polygon { points } => {
                if points.len() >= 2 {
                    ctx.begin_path();
                    ctx.move_to(points[0].0, points[0].1);
                    for p in &points[1..] {
                        ctx.line_to(p.0, p.1);
                    }
                    ctx.close_path();
                    if fill_solid {
                        ctx.set_fill_style_str(&fill_color);
                        ctx.fill();
                    }
                    ctx.set_stroke_style_str(&stroke_color);
                    ctx.set_line_width(line_width);
                    ctx.stroke();
                }
            }
            D::Picture {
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
                // 座標 `-`（中央寄せ）は画像の実寸が必要なため、ここで確定する。
                // src-core 側は実寸を知らないため center フラグだけ立てて委譲される。
                // 中心は SRC レイアウト基準の 240（幅明示時も `240 - 実寸/2` で一致）。
                const OVERLAY_CENTER: f64 = 240.0;
                let centered = |coord: f64, size: f64, center: bool| -> f64 {
                    if center {
                        OVERLAY_CENTER - size / 2.0
                    } else {
                        coord
                    }
                };
                // assets.find_image は basename / stem いずれでもヒットする。
                // basename を取り出して試す。
                let key = image_lookup_key(path);
                // `透過` 指定時はカラーキー透明化した canvas を優先して描く。
                // 画像が非同期デコード未完了のうちは None が返るので通常画像に
                // フォールバックし、次フレーム以降で透明版へ切り替わる。
                let transparent_canvas = if *transparent {
                    assets.transparent_image(&key)
                } else {
                    None
                };
                // CSS filter (`monochrome` / `sepia`) を Canvas2D の filter プロパティで適用。
                // 描画完了後に "none" に戻す。
                let filter = build_css_filter(*monochrome, *sepia);
                if let Some(f) = &filter {
                    ctx.set_filter(f);
                }
                if let Some(canvas) = transparent_canvas {
                    let iw = w.unwrap_or(f64::from(canvas.width()));
                    let ih = h.unwrap_or(f64::from(canvas.height()));
                    let px = centered(*x, iw, *center_x);
                    let py = centered(*y, ih, *center_y);
                    draw_overlay_picture(
                        ctx,
                        px,
                        py,
                        iw,
                        ih,
                        *flip_x,
                        *flip_y,
                        *rotation_deg,
                        |dx, dy, dw, dh| {
                            ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                                &canvas, dx, dy, dw, dh,
                            )
                        },
                    );
                } else if let Some(img) = assets.find_image(&key) {
                    let iw = w.unwrap_or(f64::from(img.natural_width()));
                    let ih = h.unwrap_or(f64::from(img.natural_height()));
                    let px = centered(*x, iw, *center_x);
                    let py = centered(*y, ih, *center_y);
                    draw_overlay_picture(
                        ctx,
                        px,
                        py,
                        iw,
                        ih,
                        *flip_x,
                        *flip_y,
                        *rotation_deg,
                        |dx, dy, dw, dh| {
                            ctx.draw_image_with_html_image_element_and_dw_and_dh(
                                img, dx, dy, dw, dh,
                            )
                        },
                    );
                }
                if filter.is_some() {
                    ctx.set_filter("none");
                }
                // 半分マスク: 反対側の半分を背景色で塗りつぶす (SRC `上半分`/`下半分`/...)
                if !half_mode.is_empty() {
                    let iw = w.unwrap_or(32.0);
                    let ih = h.unwrap_or(32.0);
                    let px = centered(*x, iw, *center_x);
                    let py = centered(*y, ih, *center_y);
                    apply_half_mask(ctx, px, py, iw, ih, half_mode);
                }
            }
        }
    }
    ctx.restore();
    if let Some((canvas, _)) = layer {
        let _ = out.draw_image_with_html_canvas_element(&canvas, 0.0, 0.0);
    }
}

/// `out` と同じ大きさの透明なオフスクリーンキャンバスを作る。
fn overlay_layer(
    out: &CanvasRenderingContext2d,
) -> Option<(web_sys::HtmlCanvasElement, CanvasRenderingContext2d)> {
    use wasm_bindgen::JsCast;
    let main = out.canvas()?;
    let canvas: web_sys::HtmlCanvasElement = web_sys::window()?
        .document()?
        .create_element("canvas")
        .ok()?
        .dyn_into()
        .ok()?;
    canvas.set_width(main.width());
    canvas.set_height(main.height());
    let ctx = canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    Some((canvas, ctx))
}

/// `Circle` / `Oval` の楕円描画。中心 (cx,cy)・横半径 rx・縦半径 ry。
/// 塗り (`fill_solid`) のときは内部を `fill_color` で塗ってから輪郭を `stroke_color` で描く。
#[allow(clippy::too_many_arguments)]
fn draw_ellipse_overlay(
    ctx: &CanvasRenderingContext2d,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    stroke_color: &str,
    line_width: f64,
    fill_solid: bool,
    fill_color: &str,
) {
    // 半径が 0 以下 (縦横比 0 の Oval 等) は描画しない (Canvas が例外を投げる)。
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    ctx.begin_path();
    let _ = ctx.ellipse(cx, cy, rx, ry, 0.0, 0.0, core::f64::consts::TAU);
    if fill_solid {
        ctx.set_fill_style_str(fill_color);
        ctx.fill();
    }
    ctx.set_stroke_style_str(stroke_color);
    ctx.set_line_width(line_width);
    ctx.stroke();
}

/// `PaintPicture` の 1 枚を描く。
/// `flip_x` / `flip_y` で左右 / 上下反転、`rotation_deg` で度数法回転を適用。
/// 反転と回転の組み合わせは: 画像中心を原点として回転 → flip → draw の順。
#[allow(clippy::too_many_arguments)]
fn draw_overlay_picture(
    ctx: &CanvasRenderingContext2d,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    flip_x: bool,
    flip_y: bool,
    rotation_deg: f64,
    draw: impl Fn(f64, f64, f64, f64) -> Result<(), wasm_bindgen::JsValue>,
) {
    if !flip_x && !flip_y && rotation_deg == 0.0 {
        let _ = draw(x, y, w, h);
        return;
    }
    ctx.save();
    // 画像中央に原点を移動 → 回転 → flip → 中央オフセットを戻す
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    ctx.translate(cx, cy).ok();
    if rotation_deg != 0.0 {
        ctx.rotate(rotation_deg.to_radians()).ok();
    }
    if flip_x || flip_y {
        let sx = if flip_x { -1.0 } else { 1.0 };
        let sy = if flip_y { -1.0 } else { 1.0 };
        ctx.scale(sx, sy).ok();
    }
    let _ = draw(-w / 2.0, -h / 2.0, w, h);
    ctx.restore();
}

/// SRC `白黒` / `セピア` オプションを Canvas2D filter CSS 文字列に変換。
/// いずれも未指定なら `None`。両方指定された場合は両方をスペース連結。
fn build_css_filter(monochrome: bool, sepia: bool) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if monochrome {
        parts.push("grayscale(1)");
    }
    if sepia {
        parts.push("sepia(1)");
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

/// SRC `上半分`/`下半分`/`左半分`/`右半分`/`右上`/`左上`/`右下`/`左下` の
/// 「反対側半分を背景色で塗りつぶす」マスクを後付けで描画する。
/// 元 SRC は画像処理段階で行うが、本実装は Canvas2D の rect/fillStyle で
/// オーバーペイントして近似 (ダーク背景色で覆い隠す)。
fn apply_half_mask(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, mode: &str) {
    // 背景色: 黒 (フィルタ的扱い)。シナリオ側で背景色を指定する仕様も
    // 存在するが、フロントエンド設定は別途で簡略化。
    ctx.set_fill_style_str("#000000");
    let half_w = w / 2.0;
    let half_h = h / 2.0;
    match mode {
        "上半分" => {
            // 下半分を塗りつぶす
            ctx.fill_rect(x, y + half_h, w, half_h);
        }
        "下半分" => {
            ctx.fill_rect(x, y, w, half_h);
        }
        "左半分" => {
            ctx.fill_rect(x + half_w, y, half_w, h);
        }
        "右半分" => {
            ctx.fill_rect(x, y, half_w, h);
        }
        // 対角線塗りつぶし: 三角形ポリゴンで近似
        "右上" => {
            ctx.begin_path();
            ctx.move_to(x, y + h);
            ctx.line_to(x + w, y + h);
            ctx.line_to(x, y);
            ctx.close_path();
            ctx.fill();
        }
        "左上" => {
            ctx.begin_path();
            ctx.move_to(x + w, y);
            ctx.line_to(x + w, y + h);
            ctx.line_to(x, y + h);
            ctx.close_path();
            ctx.fill();
        }
        "右下" => {
            ctx.begin_path();
            ctx.move_to(x, y);
            ctx.line_to(x + w, y);
            ctx.line_to(x, y + h);
            ctx.close_path();
            ctx.fill();
        }
        "左下" => {
            ctx.begin_path();
            ctx.move_to(x, y);
            ctx.line_to(x + w, y);
            ctx.line_to(x + w, y + h);
            ctx.close_path();
            ctx.fill();
        }
        _ => {}
    }
}

/// `Bitmap\Unit\foo.bmp` 等の Windows パスから basename `foo.bmp` を抽出。
fn image_lookup_key(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .rsplit('/')
        .next()
        .unwrap_or(&normalized)
        .to_string()
}

fn clear(ctx: &CanvasRenderingContext2d, color: &str) {
    ctx.set_fill_style_str(color);
    ctx.fill_rect(0.0, 0.0, f64::from(CANVAS_WIDTH), f64::from(CANVAS_HEIGHT));
}

// ===== Map view scene =====

/// ネイティブ戦闘演出を 1 フレーム描画する。攻撃側→防御側タイルへの弾道/斬撃、
/// 着弾フラッシュ、ダメージ数字（またはミス表示）を `anim.progress()` に従って
/// 重ねる。SRC_BA の `.eve` は使わずエンジン側のみで完結する最小演出。
#[allow(clippy::too_many_arguments)]
/// マップ画面の盤面以外の地: マップがあれば右のステータスパネル
/// (`scene::status_panel::build_status_panel_frame`)、無ければ黒地。
fn draw_map_view(
    ctx: &CanvasRenderingContext2d,
    frame: &FrameView,
    assets: &Assets,
    script_active: bool,
) {
    if let Some(rf) = src_core::scene::status_panel::build_status_panel_frame(frame) {
        crate::render_frame::execute(ctx, assets, &rf);
        return;
    }
    // マップ未ロード時は黒で塗っておく (後段の script_overlay の PaintPicture /
    // PaintString が黒地に乗る前提)。`script_active = false` のときだけ
    // 「マップが読み込まれていません」案内を中央に出す: 開発時の問題切り分け
    // に必要だが、`.eve` の opening 中はそのストーリー演出を遮るので抑制する。
    let (ox, oy) = scene_origin(Scene::MapView);
    ctx.set_fill_style_str("#000");
    ctx.fill_rect(
        ox as f64,
        oy as f64,
        f64::from(MAP_VIEW_WIDTH),
        f64::from(MAP_VIEW_HEIGHT),
    );
    if !script_active {
        ctx.set_fill_style_str("#666");
        ctx.set_font(&format!("italic 12px {JP_SANS}"));
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        let _ = ctx.fill_text(
            "マップが読み込まれていません",
            ox as f64 + f64::from(MAP_VIEW_WIDTH) / 2.0,
            oy as f64 + f64::from(MAP_VIEW_HEIGHT) / 2.0,
        );
    }
}

/// シーン左上の論理画面上の位置 (`Scene::origin` の i64 版)。
fn scene_origin(scene: Scene) -> (i64, i64) {
    let (x, y) = scene.origin();
    (i64::from(x), i64::from(y))
}
