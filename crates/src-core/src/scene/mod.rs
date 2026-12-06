//! シーン（画面状態）モジュール / Scene (screen state) module.
//!
//! VB5 原典は Form を切り替えてシーン遷移していた（`frmTitle` → `frmMain`）。
//! 移植先では Form を持たず、シーンを enum で表現し、フロントエンドはその enum
//! を見て描画を切り替える。
//!
//! Original VB5 switches `Form`s for scene transitions
//! (`frmTitle` → `frmMain`). Here we model scenes as an enum so the
//! frontend can render based on the current variant.

pub mod combat_view;
pub mod command_menu;
pub mod configuration;
pub mod data_list;
pub mod dialog;
pub mod frame;
pub mod intermission;
pub mod title;

pub mod map_view;
pub mod pilot_list;
pub mod reaction;
pub mod screen;
pub mod script_view;
pub mod status_panel;
pub mod unit_detail;
pub mod unit_list;
pub mod weapon_select;
pub mod widgets;

/// シーンの外側 (レターボックス) の塗り色。
pub const LETTERBOX_COLOR: &str = "#2a2a30";

/// 現在表示中のシーン / Currently rendered scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Scene {
    /// 元: `frmTitle`
    #[default]
    Title,
    /// 元: `frmConfiguration` — 設定変更ダイアログ
    Configuration,
    /// SRC.Sharp `Intermission` 相当: 戦闘外メニュー画面。
    /// シナリオが `IntermissionCommand` で登録した項目 + 「次のステージへ」を
    /// リスト表示し、Up/Down/Enter またはクリックで選択する。
    Intermission,
    /// 元 `frmMain` の主領域: マップタイル描画。
    MapView,
    /// 移植版独自: GameDatabase の pilot 一覧（元 SRC には対応シーンなし、
    /// 移植中のデータ確認用）。
    PilotList,
    /// 移植版独自: GameDatabase の unit 一覧（同上）。
    UnitList,
    /// インターミッション「ステータス」から開く単機ステータス詳細画面。
    /// 味方ロスター 1 機ぶんの実効ステータス (機体 + 搭乗パイロット + 武器) を
    /// 表示し、`◀ / ▶` で巡回する。`App::status_detail_index` が表示中の機体を指す。
    UnitDetail,
}

impl Scene {
    /// このシーン本体の論理サイズ（pixel）。
    /// Logical size of this scene in pixels (without surrounding letterbox).
    pub const fn size(self) -> (u32, u32) {
        match self {
            Scene::Title => (title::TITLE_WIDTH, title::TITLE_HEIGHT),
            Scene::Configuration => (configuration::CONFIG_WIDTH, configuration::CONFIG_HEIGHT),
            Scene::Intermission => (
                intermission::INTERMISSION_WIDTH,
                intermission::INTERMISSION_HEIGHT,
            ),
            Scene::PilotList => (pilot_list::PILOT_LIST_WIDTH, pilot_list::PILOT_LIST_HEIGHT),
            Scene::UnitList => (unit_list::UNIT_LIST_WIDTH, unit_list::UNIT_LIST_HEIGHT),
            Scene::UnitDetail => (
                unit_detail::UNIT_DETAIL_WIDTH,
                unit_detail::UNIT_DETAIL_HEIGHT,
            ),
            Scene::MapView => (map_view::MAP_VIEW_WIDTH, map_view::MAP_VIEW_HEIGHT),
        }
    }

    /// シーン左上の論理画面上の位置。シーンは論理画面の中央に置き、外側は
    /// レターボックス ([`LETTERBOX_COLOR`])。シーン座標 = 論理画面座標 − これ。
    pub const fn origin(self) -> (i32, i32) {
        let (w, h) = self.size();
        (
            (crate::CANVAS_WIDTH as i32 - w as i32) / 2,
            (crate::CANVAS_HEIGHT as i32 - h as i32) / 2,
        )
    }
}
