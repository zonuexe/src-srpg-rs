//! Canvas 2D 描画レイヤ / Canvas 2D drawing layer.
//!
//! `src-core` の論理シーン定義を受け取り、Canvas に描画する。原典 VB5 の
//! `Form` 描画と等価な役割。

use web_sys::CanvasRenderingContext2d;

use src_core::scene::frame::FrameView;
use src_core::scene::map_view::{MAP_VIEW_HEIGHT, MAP_VIEW_WIDTH};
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
            let script = src_core::scene::script_view::build_script_frame(script_overlay);
            if custom_screen {
                crate::render_frame::execute(ctx, assets, &script);
            } else {
                // 盤面 (地形・範囲・ユニット・カーソル) は core の表示リスト。
                if let Some(board) = src_core::scene::map_view::build_map_frame(frame) {
                    crate::render_frame::execute(ctx, assets, &board);
                }
                draw_map_view(ctx, frame, assets, script_active);
                // .eve スクリプトの蓄積描画コマンドは MapView のみで表示。
                // 設定画面 / タイトルへの透過を防ぐ。
                crate::render_frame::execute(ctx, assets, &script);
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
