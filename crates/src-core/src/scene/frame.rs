//! 1 フレームの描画に要る読み取り専用の束 (`FrameView`)。
//!
//! src-web の `draw_scene` は `App` のアクセサを 1 つずつ受け取っていた (25 引数)。
//! ここで毎フレーム 1 回組み立て、描画側はこれだけを読む。ビューモデル
//! (ステータス詳細・反撃窓・武器選択窓・目標マスなど) もここで作るので、描画側は
//! ルールを持たない。`docs/RENDER_REDESIGN.md` の `RenderFrame` (表示リスト) へ
//! 進む前段。セーブしない。

use super::map_view::{MapAttackTiles, StatusPanelView, TargetTiles};
use super::reaction::ReactionWindowData;
use super::unit_detail::StatusDetail;
use super::weapon_select::WeaponSelectWindowData;
use super::Scene;
use crate::battle_anim::{BattleAnim, MoveAnim};
use crate::command_menu::{ActionMode, CommandMenu};
use crate::dialog::PendingDialog;
use crate::event_runtime::HotpointEntry;
use crate::script_overlay::ScriptOverlay;
use crate::settings::Settings;
use crate::turn::Turn;
use crate::{App, GameDatabase};

/// 1 フレームの描画入力。[`FrameView::build`] で `App` から組み立てる。
pub struct FrameView<'a> {
    pub scene: Scene,
    pub settings: &'a Settings,
    pub database: &'a GameDatabase,
    /// マップカーソル (タイル座標)。
    pub cursor: Option<(u32, u32)>,
    pub turn: Turn,
    /// マップ表示の左上タイル。
    pub scroll: (u32, u32),
    pub stage: &'a str,
    /// 最新のメッセージ (戦闘窓の結果行)。
    pub last_message: Option<&'a str>,
    pub selected_weapon_idx: usize,
    /// 表示中の対話窓 (エンジンのサブメニューを含む。[`App::pending_dialog`])。
    pub dialog: Option<&'a PendingDialog>,
    pub script_overlay: &'a ScriptOverlay,
    pub command_menu: Option<&'a CommandMenu>,
    pub action_mode: ActionMode,
    pub hotpoints: &'a [HotpointEntry],
    pub intermission_items: Vec<String>,
    pub intermission_cursor: usize,
    pub battle_anim: Option<&'a BattleAnim>,
    pub move_anim: Option<&'a MoveAnim>,
    /// 単機ステータス詳細 (`Scene::UnitDetail` のときだけ)。
    pub unit_detail: Option<StatusDetail>,
    /// 反撃手段の選択窓。
    pub reaction: Option<ReactionWindowData>,
    /// 武器選択窓。
    pub weapon_select: Option<WeaponSelectWindowData>,
    /// マップ下部のステータスパネル。
    pub status_panel: Option<StatusPanelView>,
    /// マップ攻撃の目標地点選択中の (選べるマス, 効果範囲)。
    pub map_attack_tiles: Option<MapAttackTiles>,
    /// 対象選択中に選べるマス (受付と同じ判定)。
    pub target_tiles: Option<TargetTiles>,
}

impl<'a> FrameView<'a> {
    pub fn build(app: &'a App) -> Self {
        let scene = app.scene();
        Self {
            scene,
            settings: app.settings(),
            database: app.database(),
            cursor: app.map_cursor(),
            turn: app.turn(),
            scroll: app.map_scroll(),
            stage: app.stage(),
            last_message: app.messages().last().map(String::as_str),
            selected_weapon_idx: app.selected_weapon_idx(),
            dialog: app.pending_dialog(),
            script_overlay: app.script_overlay(),
            command_menu: app.command_menu(),
            action_mode: app.action_mode(),
            hotpoints: app.hotpoints(),
            intermission_items: (0..app.intermission_item_count())
                .filter_map(|i| app.intermission_item_label(i))
                .collect(),
            intermission_cursor: app.intermission_cursor(),
            battle_anim: app.battle_anim(),
            move_anim: app.move_anim(),
            unit_detail: if scene == Scene::UnitDetail {
                super::unit_detail::build_status_detail(app, app.status_detail_index())
            } else {
                None
            },
            reaction: super::reaction::reaction_window_data(app),
            weapon_select: super::weapon_select::weapon_select_window_data(app),
            status_panel: super::map_view::status_panel_view(app),
            map_attack_tiles: app.map_attack_select_tiles(),
            target_tiles: app.target_select_tiles(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_view_mirrors_app_state() {
        let mut app = App::new();
        app.push_message("一行目".to_string());
        app.push_message("最新".to_string());
        let frame = FrameView::build(&app);
        assert_eq!(frame.scene, app.scene());
        assert_eq!(frame.last_message, Some("最新"));
        assert!(frame.dialog.is_none());
        // UnitDetail 以外ではステータス詳細を組み立てない。
        assert!(frame.unit_detail.is_none());
        assert!(frame.reaction.is_none() && frame.weapon_select.is_none());
    }
}
