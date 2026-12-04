//! スクリプトが中断して待つ対話 (Talk / Confirm / Input / Menu) への応答。

use super::*;

impl App {
    /// 表示中の対話 UI（`Talk` / `Confirm`）。
    pub fn pending_dialog(&self) -> Option<&crate::dialog::PendingDialog> {
        self.pending_dialog.as_ref()
    }

    pub fn set_pending_dialog(&mut self, d: crate::dialog::PendingDialog) {
        self.pending_dialog = Some(d);
    }

    /// Talk の段階表示 (`:`) の残りページを設定する。`speaker` は継続ページ共通の
    /// 話者名。先頭ページは別途 `set_pending_dialog` で出す想定。
    pub fn set_talk_pages(&mut self, speaker: String, pages: Vec<String>) {
        self.talk_pages_speaker = speaker;
        self.talk_pages = pages;
    }

    /// 現在の pending dialog を捨てる (応答せず取り消す)。
    /// SRC `Cancel` コマンドや、シナリオ強制中断時に使う。`respond_dialog` と
    /// 違い script_var への結果代入は行わない。戻り値はキャンセル対象が
    /// 存在したか。
    pub fn cancel_pending_dialog(&mut self) -> bool {
        self.pending_dialog.take().is_some()
    }

    /// 開いているエンジン側のサブメニュー。メニュー窓は `pending_dialog` の
    /// `Menu` を流用して出すので、応答をどこへ回すかはここで決める。同時に
    /// 立つことは無い想定だが、立った場合はこの並びが優先順位になる。
    pub(crate) fn engine_modal_kind(&self) -> Option<EngineModalKind> {
        if self.pending_spirit.is_some() {
            Some(EngineModalKind::Spirit)
        } else if self.pending_transform.is_some() {
            Some(EngineModalKind::Transform)
        } else if self.pending_ability.is_some() {
            Some(EngineModalKind::Ability)
        } else if self.pending_launch.is_some() {
            Some(EngineModalKind::Launch)
        } else if self.pending_map_weapon.is_some() {
            Some(EngineModalKind::MapWeapon)
        } else if self.pending_reaction.is_some() {
            Some(EngineModalKind::Reaction)
        } else if self.pending_weapon_select.is_some() {
            Some(EngineModalKind::WeaponSelect)
        } else {
            None
        }
    }

    /// 対話 UI に応答してスクリプトを再開する。
    ///
    /// - `Talk` の場合: `choice` は無視。任意キーで進行。
    /// - `Confirm` の場合: 0=Yes / 1=No を `var_name` に代入。
    ///
    /// 戻り値: 応答した dialog がある場合 true。
    pub fn respond_dialog(&mut self, choice: u32) -> bool {
        // エンジン自身のサブメニューは、それぞれの処理へ委譲する
        // (script_var への代入ではなく SP 消費・攻撃解決などを行う)。
        if let Some(kind) = self.engine_modal_kind() {
            return match kind {
                EngineModalKind::Spirit => self.resolve_spirit(choice),
                EngineModalKind::Transform => self.resolve_transform(choice),
                EngineModalKind::Ability => self.resolve_ability(choice),
                EngineModalKind::Launch => self.resolve_launch(choice),
                EngineModalKind::MapWeapon => self.resolve_map_weapon(choice),
                EngineModalKind::Reaction => self.resolve_reaction(choice),
                EngineModalKind::WeaponSelect => self.resolve_weapon_select(choice),
            };
        }
        let Some(d) = self.pending_dialog.take() else {
            return false;
        };
        // キャンセル不可の Menu (キャンセル可 のない `Ask`) は choice 0 (Esc / 右クリック
        // / 任意進行) を受け付けず、ダイアログを維持して選択を強制する。
        // (キャンセルで 選択=0 になりキャラ未選択 → 味方0体 → 即敗北 を防ぐ。)
        if let crate::dialog::PendingDialog::Menu {
            non_cancellable: true,
            ..
        } = &d
        {
            if choice == 0 {
                self.pending_dialog = Some(d);
                return false;
            }
        }
        // Talk の段階表示 (`:`): 残りページがあれば次ページを出し、スクリプトは
        // 再開しない。最終ページまで送り切ってから通常の resume に進む。
        if matches!(d, crate::dialog::PendingDialog::Talk { .. }) && !self.talk_pages.is_empty() {
            let next = self.talk_pages.remove(0);
            let speaker = self.talk_pages_speaker.clone();
            self.pending_dialog = Some(crate::dialog::PendingDialog::Talk {
                speaker,
                body: next,
            });
            return true;
        }
        match &d {
            crate::dialog::PendingDialog::Confirm { var_name, .. } => {
                // SRC `Confirm` 仕様: `選択 = 1` で「はい」、`選択 = 0` で「いいえ」。
                // 本実装は内部で DialogYes → choice=0、DialogNo → choice=1 を
                // 取るので、SRC 流儀に合わせて反転する。`DialogChoice(n)` で
                // n>=2 が来た場合 (Talk から流用された誤入力など) は 0 として扱う。
                let v = match choice {
                    0 => "1", // Yes
                    1 => "0", // No
                    _ => "0",
                };
                self.set_script_var(var_name.clone(), v.to_string());
            }
            crate::dialog::PendingDialog::Menu {
                var_name,
                options,
                store_value,
                option_keys,
                ..
            } => {
                let picked = choice as usize;
                let val = if !option_keys.is_empty() && choice > 0 && picked <= option_keys.len() {
                    // SRC `Ask` Format 2: 選んだ要素の配列添字を格納する。
                    option_keys[picked - 1].clone()
                } else if *store_value && choice > 0 && picked <= options.len() {
                    options[picked - 1].clone()
                } else {
                    choice.to_string()
                };
                self.set_script_var(var_name.clone(), val);
            }
            crate::dialog::PendingDialog::Talk { .. } => {}
            crate::dialog::PendingDialog::WaitClick => {}
            crate::dialog::PendingDialog::Input {
                var_name, default, ..
            } => {
                // 数値応答だけが来た場合は default を残す
                self.set_script_var(var_name.clone(), default.clone());
            }
        }
        // スクリプト再開（失敗しても無視: シナリオ次第）。完了していれば
        // run_loop が `on_script_completed` で flow 継続を消化する。
        self.resume_after_modal();
        true
    }

    /// `Wait Click` 系を **右クリック** で解除する（SRC の「右ボタン = キャンセル」）。
    /// Menu (Hotpoint) なら選択変数を空 (`選択 = ""`) にし、`KeyState(2)` が `1` を
    /// 返すフラグを立ててスクリプトを再開する。これによりステータス画面の
    /// `Wait Click` → `Case "" → If KeyState(2) Then Break` 等で画面を抜けられる。
    /// 対象は `Menu(store_value)` / `WaitClick` のみ。Talk / Confirm / Input は
    /// 右クリックを無視 (誤って進めない)。
    pub fn respond_dialog_right_click(&mut self) -> bool {
        // 武器選択窓は右クリックで取り消し (目標を選び直せる AttackSelect へ戻る)。
        if self.cancel_weapon_select() {
            return true;
        }
        // 対象は Hotpoint 付き `Wait Click` (store_value Menu + hotpoints) と、
        // 描画なしの `WaitClick` のみ。Talk / Confirm / Ask / Input は右クリックを
        // 無視する (左クリック判定 `is_hotpoint_menu` と同じ条件で線引き)。
        let is_hotpoint_menu = self.awaits_hotpoint_click();
        let is_wait_click = matches!(
            self.pending_dialog,
            Some(crate::dialog::PendingDialog::WaitClick)
        );
        if !is_hotpoint_menu && !is_wait_click {
            return false;
        }
        let Some(d) = self.pending_dialog.take() else {
            return false;
        };
        if let crate::dialog::PendingDialog::Menu { var_name, .. } = &d {
            // 選択 = "" (どの Hotpoint も選んでいない = キャンセル)
            self.set_script_var(var_name.clone(), String::new());
        }
        // KeyState(2) (右ボタン) を立てる。スクリプト再開後に評価される。
        self.set_wait_click_right(true);
        self.resume_after_modal();
        true
    }

    /// `Input` モーダルへのテキスト応答。`var_name` に `text` を格納し再開。
    /// 他種の dialog だった場合は無視して `false`。
    pub fn respond_dialog_text(&mut self, text: String) -> bool {
        let Some(d) = self.pending_dialog.take() else {
            return false;
        };
        match &d {
            crate::dialog::PendingDialog::Input { var_name, .. } => {
                self.set_script_var(var_name.clone(), text);
            }
            // Input 以外の場合は元に戻して取り下げ
            other => {
                self.pending_dialog = Some(other.clone());
                return false;
            }
        }
        self.resume_after_modal();
        true
    }
}

/// エンジン自身が出すサブメニューの種類 ([`App::engine_modal_kind`])。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineModalKind {
    /// 精神コマンド
    Spirit,
    /// 変形先
    Transform,
    /// アビリティ一覧
    Ability,
    /// 発進
    Launch,
    /// マップ兵器一覧
    MapWeapon,
    /// 反撃手段 (反撃 / 回避 / 防御)
    Reaction,
    /// 武器選択窓
    WeaponSelect,
}
