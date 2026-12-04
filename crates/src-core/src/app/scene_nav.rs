//! シーンの切り替え。`App::scene` を書き換えられるのはこのファイルの 2 関数だけで、
//! マップ画面の一時状態をどう扱うかを呼び出し側が名前で選ぶ。
//!
//! - [`App::set_scene`] は普通の遷移。マップ画面を出るなら、マップ画面にだけ意味の
//!   ある一時状態 (スクリプトの描画・コマンドメニュー) を片付ける。
//! - [`App::detour_to`] は寄り道。一覧画面や設定画面を開いてからマップ画面へ戻る
//!   前提なので、マップ画面の状態をそのまま残す。

use super::*;

/// 表示中のシーン。フィールドを非公開にして、`App` の他のファイルから直接
/// 書き換えられないようにする (セーブ上は `Scene` そのもの)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub(super) struct CurrentScene(Scene);

impl App {
    pub const fn scene(&self) -> Scene {
        self.scene.0
    }

    /// シーンを移る。マップ画面を出るときは、スクリプトの描画
    /// (`script_overlay`) とコマンドメニューを片付ける (別のシーンへの描画漏れや、
    /// 次にマップ画面へ来たときの古いメニューの残留を防ぐ)。
    pub fn set_scene(&mut self, scene: Scene) {
        if self.scene.0 == Scene::MapView && scene != Scene::MapView {
            self.script_overlay.clear();
            self.command_menu = None;
            self.action_mode = crate::command_menu::ActionMode::default();
        }
        self.scene.0 = scene;
    }

    /// マップ画面の状態を残したまま、一覧・設定などへ寄り道する。
    /// 戻るときは [`Self::set_scene`] で `Scene::MapView` へ移る。
    pub(super) fn detour_to(&mut self, scene: Scene) {
        self.scene.0 = scene;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map_view_with_overlay() -> App {
        let mut app = App::new();
        app.set_scene(Scene::MapView);
        app.script_overlay_mut()
            .push(crate::script_overlay::DrawCmd::SetFont {
                family: "x".into(),
                size_pt: 9,
                color: "#fff".into(),
            });
        app
    }

    #[test]
    fn leaving_map_view_clears_its_transient_state() {
        let mut app = map_view_with_overlay();
        app.set_scene(Scene::Title);
        assert!(app.script_overlay().cmds.is_empty());
    }

    #[test]
    fn detour_keeps_map_view_state_for_the_return() {
        let mut app = map_view_with_overlay();
        app.detour_to(Scene::PilotList);
        app.set_scene(Scene::MapView);
        assert_eq!(app.script_overlay().cmds.len(), 1);
    }
}
