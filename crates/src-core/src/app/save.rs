//! セーブ / ロード。ロードの手順 (デシリアライズ → 索引の再構築 → 実行時設定の
//! 引き継ぎ → `再開` イベント) はここで定義し、フロントエンドは [`App::load_save`]
//! を呼ぶだけにする。
//!
//! 戦闘開始時のスナップショット (`__restart_save`) とクイックセーブ (`__quicksave`) は
//! スクリプト変数に JSON で持つ。スナップショットは [`App::snapshot_json`] で取り、
//! 既存のスナップショット変数を含めない (含めると次のスナップショットが前のものを
//! 入れ子で抱え、ステージを重ねるたびにセーブが指数的に肥大する)。

use super::*;

/// スナップショットを入れるスクリプト変数。
pub(crate) const RESTART_SNAPSHOT_VAR: &str = "__restart_save";
pub(crate) const QUICK_SNAPSHOT_VAR: &str = "__quicksave";
/// `SaveData` コマンドがセーブを記録する変数の接頭辞。
pub(crate) const SLOT_SNAPSHOT_PREFIX: &str = "__save_slot_";

fn is_snapshot_var(name: &str) -> bool {
    name == RESTART_SNAPSHOT_VAR
        || name == QUICK_SNAPSHOT_VAR
        || name.starts_with(SLOT_SNAPSHOT_PREFIX)
}

/// フロントエンドが決める実行時設定。セーブデータには含めず、ロードしても
/// ロード前の値を引き継ぐ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePrefs {
    pub animate_ai: bool,
    pub animate_battle: bool,
    pub weapon_window: bool,
    pub auto_counter: bool,
}

/// どこから読んだセーブか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadSource {
    /// プレイヤーのセーブデータ (スロット / localStorage のクイックセーブ)。
    /// 中断データ (戦闘中のセーブ) なら `再開` イベントを発火する。
    SaveData,
    /// スクリプトが要求した再ロード (`Restart` / `QuickLoad` / コンティニュー)。
    /// スナップショット変数はロード前のものを引き継ぎ、`再開` イベントを発火する。
    Snapshot,
}

impl App {
    /// 現状を JSON にシリアライズ（セーブデータ）。
    pub fn to_save_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }

    /// JSON からデシリアライズして App を復元する。
    ///
    /// 実行時設定は既定値になり、`再開` イベントも発火しない (副作用の無い
    /// シリアライザとして使う)。ゲームとしてロードするときは [`App::load_save`]。
    pub fn from_save_json(s: &str) -> Result<Self, String> {
        let mut app: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        // pos_index は `#[serde(skip)]` のためロード後に再構築する。
        app.database.rebuild_pos_index();
        app.script.migrate_legacy_call_stack();
        Ok(app)
    }

    /// スナップショット用の JSON。既存のスナップショット変数を除いて保存する。
    pub(crate) fn snapshot_json(&mut self) -> Result<String, String> {
        let saved = self.take_snapshot_vars();
        let json = self.to_save_json();
        self.script.script_vars.extend(saved);
        json
    }

    fn take_snapshot_vars(&mut self) -> Vec<(String, String)> {
        let keys: Vec<String> = self
            .script
            .script_vars
            .keys()
            .filter(|k| is_snapshot_var(k))
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|k| self.script.script_vars.remove(&k).map(|v| (k, v)))
            .collect()
    }

    pub(crate) fn runtime_prefs(&self) -> RuntimePrefs {
        RuntimePrefs {
            animate_ai: self.animate_ai,
            animate_battle: self.animate_battle,
            weapon_window: self.weapon_window_enabled,
            auto_counter: self.auto_counter,
        }
    }

    pub(crate) fn apply_runtime_prefs(&mut self, p: RuntimePrefs) {
        self.set_animate_ai(p.animate_ai);
        self.set_animate_battle(p.animate_battle);
        self.weapon_window_enabled = p.weapon_window;
        self.auto_counter = p.auto_counter;
    }

    /// ゲームとしてのロード。`self` をセーブの状態に置き換え、実行時設定を
    /// 引き継ぎ、必要なら `再開` イベント (`再開イベント.md`) を発火する。
    /// 失敗したら `self` は変わらない。
    pub fn load_save(&mut self, json: &str, source: LoadSource) -> Result<(), String> {
        let mut loaded = Self::from_save_json(json)?;
        loaded.apply_runtime_prefs(self.runtime_prefs());
        let fire_resume = match source {
            LoadSource::Snapshot => {
                loaded.take_snapshot_vars();
                loaded.script.script_vars.extend(self.take_snapshot_vars());
                true
            }
            // 原典の `再開` は中断データ (マップ上のセーブ) から再開したときだけ。
            LoadSource::SaveData => loaded.stage_state == crate::stage::StageState::Battle,
        };
        *self = loaded;
        if fire_resume {
            self.fire_resume_event();
        }
        Ok(())
    }

    /// SRC `再開:` ラベル (`再開イベント.md`) を auto-fire する。
    /// 既に script_ctx / pending_dialog が立っているなら何もせず `false`。
    pub(crate) fn fire_resume_event(&mut self) -> bool {
        crate::event_runtime::trigger_label(self, "再開")
    }
}
