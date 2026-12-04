//! 被攻撃時の反撃/回避/防御の選択 (リアクション) と武器選択ウィンドウ。

use super::*;

impl App {
    /// 反撃モードのプロンプトを出すべき防御側か (味方ユニットのみ)。
    pub(super) fn reaction_applies(&self, def_uid: &str) -> bool {
        self.database
            .unit_by_uid(def_uid)
            .map(|u| u.party == crate::Party::Player)
            .unwrap_or(false)
    }

    /// 防御側が攻撃側まで射程内の武器を持ち反撃できるか (read-only)。
    pub(super) fn defender_can_counter(&self, def_uid: &str, atk_uid: &str) -> bool {
        let (Some(def), Some(atk)) = (
            self.database.unit_by_uid(def_uid),
            self.database.unit_by_uid(atk_uid),
        ) else {
            return false;
        };
        // 行動不能のユニットは反撃できない。
        if def.attack_disabled() {
            return false;
        }
        let dist = combat::manhattan((def.x, def.y), (atk.x, atk.y));
        self.database
            .unit_by_name(&def.unit_data_name)
            .map(|du| du.weapons.iter().any(|w| combat::weapon_in_range(w, dist)))
            .unwrap_or(false)
    }

    /// 反撃手段の選択メニュー (反撃/回避/防御) を提示する。チャージ中の防御側は
    /// 強制「防御」で即解決 (SRC 準拠)。`PendingDialog::Menu` を流用して UI を出す。
    pub(super) fn begin_reaction_prompt(
        &mut self,
        atk_uid: String,
        def_uid: String,
        tile: (u32, u32),
    ) {
        // 行動不能 (麻痺/混乱/睡眠/捕縛 等) は反撃も能動的な回避/防御も選べない
        // (SRC `MaxAction()==0`: 反撃不可・選択不可)。プロンプト無しで素通り解決する
        // (def_mode 空 = 命中率/ダメージ補正なし、反撃は try_counterattack 側で抑止)。
        let disabled = self
            .database
            .unit_by_uid(&def_uid)
            .map(|u| u.attack_disabled())
            .unwrap_or(false);
        if disabled {
            self.set_cursor_to_uid(&atk_uid);
            self.execute_attack(Some(tile), false, "", AttackOptions::default());
            return;
        }
        // チャージ中は強制防御 (プロンプト無し)。
        let charging = self
            .database
            .unit_by_uid(&def_uid)
            .map(|u| u.charged)
            .unwrap_or(false);
        if charging {
            self.set_cursor_to_uid(&atk_uid);
            self.execute_attack(Some(tile), false, "防御", AttackOptions::default());
            return;
        }
        self.show_reaction_prompt(atk_uid, def_uid, tile, true);
    }

    /// 反撃手段の選択メニューを出す。援護防御を受けられるなら、原典 `COM.bas` と同じく
    /// 反撃/回避/防御とは別に「援護防御：使用する (ガード役)」の切り替え行を置く
    /// (選ぶと使用する/しないが入れ替わってメニューが出し直される)。
    fn show_reaction_prompt(
        &mut self,
        atk_uid: String,
        def_uid: String,
        tile: (u32, u32),
        use_support_guard: bool,
    ) {
        let can_counter = self.defender_can_counter(&def_uid, &atk_uid);
        let mut options: Vec<String> = Vec::new();
        let mut modes: Vec<String> = Vec::new();
        if can_counter {
            options.push("反撃".to_string());
            modes.push("反撃".to_string());
        }
        options.push("回避".to_string());
        modes.push("回避".to_string());
        options.push("防御".to_string());
        modes.push("防御".to_string());
        if let Some(g) = self.reaction_support_guard_unit(&atk_uid, &def_uid) {
            let g = &self.database.unit_instances[g];
            let unit = self
                .database
                .unit_by_name(&g.unit_data_name)
                .map_or_else(|| g.unit_data_name.clone(), |d| d.nickname.clone());
            let pilot = self
                .database
                .pilot_by_name(&g.pilot_name)
                .map_or_else(|| g.pilot_name.clone(), |p| p.nickname.clone());
            let state = if use_support_guard {
                "使用する"
            } else {
                "使用しない"
            };
            options.push(format!("援護防御：{state} ({unit}/{pilot})"));
            modes.push(REACTION_TOGGLE_SUPPORT_GUARD.to_string());
        }
        let nick = self
            .database
            .unit_by_uid(&def_uid)
            .map(|u| u.pilot_name.clone())
            .unwrap_or_default();
        self.engine_modal = Some(EngineModal::Reaction(PendingReaction {
            atk_uid,
            target_tile: tile,
            modes,
            labels: options.clone(),
            use_support_guard,
        }));
        self.set_pending_dialog(crate::dialog::PendingDialog::Menu {
            prompt: format!("{nick} 反撃手段を選択"),
            options,
            var_name: String::new(),
            store_value: false,
            option_keys: Vec::new(),
            // 反撃メニューは engine_modal が別途処理する (キャンセルは右クリック)。
            non_cancellable: false,
        });
    }

    /// カーソルを uid のユニット位置へ移す内部ヘルパ。
    pub(super) fn set_cursor_to_uid(&mut self, uid: &str) {
        if let Some(u) = self.database.unit_by_uid(uid) {
            self.map_cursor = Some((u.x, u.y));
        }
    }

    /// 反撃メニューに出す援護防御のガード役 (原典 `COM.bas` の
    /// `SupportGuardUnit = SelectedTarget.LookForSupportGuard(SelectedUnit, w)`)。
    /// 攻撃側の武器は `attack_resolve_and_run` と同じ選定。
    fn reaction_support_guard_unit(&self, atk_uid: &str, def_uid: &str) -> Option<usize> {
        let atk_idx = self.database.idx_by_uid(atk_uid)?;
        let def_idx = self.database.idx_by_uid(def_uid)?;
        let (_, atk_unit) = self.database.effective_combat_data(atk_idx)?;
        let a = &self.database.unit_instances[atk_idx];
        let d = &self.database.unit_instances[def_idx];
        let dist = combat::manhattan((a.x, a.y), (d.x, d.y));
        let weapon = Self::pick_attack_weapon(
            &atk_unit,
            dist,
            None,
            a.charged,
            false,
            a.has_condition("突撃"),
            |w| self.weapon_firable(atk_idx, w) && self.combination_ok_vs(atk_idx, w, (d.x, d.y)),
            |w| self.weapon_skill_ok(atk_idx, w) && self.combination_ok_vs(atk_idx, w, (d.x, d.y)),
        )?;
        let expected = self.forecast_strike(atk_idx, def_idx, &weapon)?;
        self.try_find_support_guard(atk_idx, def_idx, &weapon, &expected, true)
    }

    /// 反撃モードのメニュー応答を処理する。`respond_dialog` から委譲される。
    /// `choice` は 1-based のメニュー選択 (0/範囲外は先頭=反撃/回避にフォールバック)。
    pub(super) fn resolve_reaction(&mut self, choice: u32) -> bool {
        let Some(pr) = take_engine_modal!(self, Reaction) else {
            return false;
        };
        self.pending_dialog = None; // 反撃メニューを閉じる
        let idx = choice as usize;
        let mode = if idx >= 1 && idx <= pr.modes.len() {
            pr.modes[idx - 1].clone()
        } else {
            pr.modes.first().cloned().unwrap_or_default()
        };
        if mode == REACTION_TOGGLE_SUPPORT_GUARD {
            if let Some(def_uid) = self
                .database
                .unit_instances
                .iter()
                .find(|u| !u.off_map && (u.x, u.y) == pr.target_tile)
                .map(|u| u.uid.clone())
            {
                self.show_reaction_prompt(
                    pr.atk_uid,
                    def_uid,
                    pr.target_tile,
                    !pr.use_support_guard,
                );
                return true;
            }
        }
        self.set_cursor_to_uid(&pr.atk_uid);
        // 「反撃」選択時、反撃武器が複数あり武器選択ウィンドウが有効なら、どの反撃
        // 武器で反撃するかを選ばせる (使用可能が 1 本以下なら自動選定のまま解決)。
        if mode == "反撃" && self.weapon_window_enabled {
            if let (Some(atk_idx), Some(def_idx)) = (
                self.database.idx_by_uid(&pr.atk_uid),
                self.database
                    .unit_instances
                    .iter()
                    .position(|u| !u.off_map && (u.x, u.y) == pr.target_tile),
            ) {
                let usable_cnt = self
                    .build_weapon_rows(def_idx, atk_idx, false, true)
                    .iter()
                    .filter(|r| r.usable)
                    .count();
                if usable_cnt >= 2 {
                    let def_uid = self.database.unit_instances[def_idx].uid.clone();
                    let atk_tile = {
                        let a = &self.database.unit_instances[atk_idx];
                        (a.x, a.y)
                    };
                    self.begin_counter_weapon_select(
                        def_uid,
                        atk_tile,
                        pr.atk_uid.clone(),
                        pr.target_tile,
                        pr.use_support_guard,
                    );
                    return true;
                }
            }
        }
        self.execute_attack(
            Some(pr.target_tile),
            false,
            &mode,
            AttackOptions {
                decline_support_guard: !pr.use_support_guard,
                ..AttackOptions::default()
            },
        );
        // ランナーは pending_dialog が消えたので次 tick で継続する。
        true
    }

    /// `atk_idx` が `def_idx` を攻撃するときの使用武器・攻撃力・基準命中率 (%) を
    /// 予測する。`attack_resolve_and_run` と同じ武器選定 (`pick_attack_weapon`) と
    /// 予測 (`forecast_strike`) を使い、反撃ウィンドウの
    /// 命中率表示に用いる (読み取り専用、盤面は変更しない)。射程内に使用可能武器が
    /// 無ければ `None`。
    pub(crate) fn attack_hit_forecast(
        &self,
        atk_idx: usize,
        def_idx: usize,
    ) -> Option<(String, i64, i32)> {
        let (_, atk_unit) = self.database.effective_combat_data(atk_idx)?;
        let a = &self.database.unit_instances[atk_idx];
        let d = &self.database.unit_instances[def_idx];
        let dist = combat::manhattan((a.x, a.y), (d.x, d.y));
        let weapon = Self::pick_attack_weapon(
            &atk_unit,
            dist,
            None,
            a.charged,
            false,
            a.has_condition("突撃"),
            |w| self.weapon_firable(atk_idx, w) && self.combination_ok_vs(atk_idx, w, (d.x, d.y)),
            |w| self.weapon_skill_ok(atk_idx, w) && self.combination_ok_vs(atk_idx, w, (d.x, d.y)),
        )?;
        let preview = self.forecast_strike(atk_idx, def_idx, &weapon)?;
        Some((
            weapon.name.clone(),
            weapon.power,
            preview.hit_chance.clamp(0, 100),
        ))
    }

    /// `weapon` をタイル `target` の目標へ `post_move` 状況で使用可能か (射程 / チャージ /
    /// 移動後 / 突撃 / 資源 / 必要技能 / 合体技のパートナー)。`counter` は反撃 (合体技は
    /// 使えない)。武器選択窓の行表示・選択可否に使う。
    pub(super) fn weapon_usable_vs(
        &self,
        atk_idx: usize,
        weapon: &crate::data::unit::WeaponData,
        target: (u32, u32),
        post_move: bool,
        counter: bool,
    ) -> bool {
        let u = &self.database.unit_instances[atk_idx];
        let totsugeki = u.has_condition("突撃");
        let dist = combat::manhattan((u.x, u.y), target);
        !(counter && weapon.class.contains('合'))
            && self.combination_ok_vs(atk_idx, weapon, target)
            && !combat::is_map_weapon(weapon)
            && combat::weapon_in_range(weapon, dist)
            && (u.charged || !combat::is_charge_weapon(weapon))
            && Self::weapon_usable_post_move(weapon, post_move, totsugeki)
            && self.weapon_firable(atk_idx, weapon)
            && self.weapon_skill_ok(atk_idx, weapon)
    }

    /// `atk_uid` がタイル `target` の敵対ユニットを `post_move` 状況で攻撃可能か
    /// (射程内に使用可能な武器が 1 つでもあるか)。武器選択窓を出すか即解決するかの判定。
    pub(super) fn can_attack_target(
        &self,
        atk_uid: &str,
        target: (u32, u32),
        post_move: bool,
    ) -> bool {
        let Some(atk_idx) = self.database.idx_by_uid(atk_uid) else {
            return false;
        };
        let atk = &self.database.unit_instances[atk_idx];
        let atk_party = atk.party;
        let hostile = self
            .database
            .unit_instances
            .iter()
            .any(|u| !u.off_map && (u.x, u.y) == target && u.party.is_hostile_to(atk_party));
        if !hostile {
            return false;
        }
        let Some((_, atk_unit)) = self.database.effective_combat_data(atk_idx) else {
            return false;
        };
        atk_unit
            .weapons
            .iter()
            .any(|w| self.weapon_usable_vs(atk_idx, w, target, post_move, false))
    }

    /// プレイヤー攻撃の後始末 (行動終了 / 行動終了・接触イベント / Browse 復帰)。
    /// 即解決経路と武器選択経路の両方から呼ぶ。
    pub(super) fn finish_player_attack(&mut self, uid: &str) {
        if let Some(u) = self.database.unit_by_uid_mut(uid) {
            u.has_acted = true;
        }
        if let Some(i) = self.database.idx_by_uid(uid) {
            crate::event_runtime::fire_action_end_labels(self, i);
            crate::event_runtime::fire_contact_event_labels(self, i);
        }
        self.action_mode = crate::command_menu::ActionMode::Browse;
        self.command_menu = None;
    }

    /// 武器選択ウィンドウを開始する。武器名一覧を `PendingDialog::Menu` に積み
    /// (番号キー / クリックのルーティング用)、`engine_modal` に保持する。
    /// 武装が無ければ即解決へフォールバック。
    pub(super) fn begin_weapon_select(
        &mut self,
        atk_uid: String,
        target: (u32, u32),
        post_move: bool,
    ) {
        let atk_idx = self.database.idx_by_uid(&atk_uid);
        let mut names: Vec<String> = atk_idx
            .and_then(|i| self.database.unit_instances.get(i))
            .and_then(|u| self.database.unit_by_name(&u.unit_data_name))
            .map(|d| d.weapons.iter().map(|w| w.name.clone()).collect())
            .unwrap_or_default();
        if names.is_empty() {
            if self.attack_unit_at(&atk_uid, target, post_move, AttackOptions::default()) {
                self.finish_player_attack(&atk_uid);
            }
            return;
        }
        // 援護攻撃してくれるユニットが隣にいれば、武器の下に切り替え行を足す (原典
        // `WeaponListBox` の `LookForSupportAttack(Nothing)`)。既定は「使用する」。
        let use_support_attack = atk_idx
            .and_then(|i| self.look_for_support_attack(i, None))
            .map(|_| true);
        if let Some(on) = use_support_attack {
            names.push(PendingWeaponSelect::support_attack_label(on));
        }
        self.engine_modal = Some(EngineModal::WeaponSelect(PendingWeaponSelect {
            atk_uid,
            target,
            post_move,
            counter: None,
            use_support_attack,
        }));
        self.set_pending_dialog(crate::dialog::PendingDialog::Menu {
            prompt: "武器選択".to_string(),
            options: names,
            var_name: String::new(),
            store_value: false,
            option_keys: Vec::new(),
            non_cancellable: false,
        });
    }

    /// 反撃武器選択を開始する。`def_uid` (反撃する側) の反撃武器一覧を Menu に積み、
    /// 解決時に選んだ武器を `forced_counter_weapon` に設定して主攻撃を `反撃` で解決する。
    /// `main_atk_uid` / `main_target` は主攻撃 (元の攻撃) の文脈。
    pub(super) fn begin_counter_weapon_select(
        &mut self,
        def_uid: String,
        atk_tile: (u32, u32),
        main_atk_uid: String,
        main_target: (u32, u32),
        use_support_guard: bool,
    ) {
        let names: Vec<String> = self
            .database
            .unit_by_uid(&def_uid)
            .and_then(|u| self.database.unit_by_name(&u.unit_data_name))
            .map(|d| d.weapons.iter().map(|w| w.name.clone()).collect())
            .unwrap_or_default();
        self.engine_modal = Some(EngineModal::WeaponSelect(PendingWeaponSelect {
            atk_uid: def_uid,
            target: atk_tile,
            post_move: false,
            counter: Some(CounterCtx {
                main_atk_uid,
                main_target,
                use_support_guard,
            }),
            use_support_attack: None,
        }));
        self.set_pending_dialog(crate::dialog::PendingDialog::Menu {
            prompt: "反撃武器選択".to_string(),
            options: names,
            var_name: String::new(),
            store_value: false,
            option_keys: Vec::new(),
            non_cancellable: false,
        });
    }

    /// 武器選択窓の行データを構築する (機体の武装順)。命中率は `forecast_strike`。
    /// `counter` は反撃武器の選択。
    pub(crate) fn build_weapon_rows(
        &self,
        atk_idx: usize,
        def_idx: usize,
        post_move: bool,
        counter: bool,
    ) -> Vec<crate::scene::weapon_select::WeaponSelectRow> {
        use crate::scene::weapon_select::WeaponSelectRow;
        let Some((_, atk_unit)) = self.database.effective_combat_data(atk_idx) else {
            return Vec::new();
        };
        let d = &self.database.unit_instances[def_idx];
        let target = (d.x, d.y);
        let atk_inst = &self.database.unit_instances[atk_idx];
        atk_unit
            .weapons
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let usable = self.weapon_usable_vs(atk_idx, w, target, post_move, counter);
                let hit_pct = if usable {
                    self.forecast_strike(atk_idx, def_idx, w)
                        .map_or(0, |p| p.hit_chance.clamp(0, 100))
                } else {
                    0
                };
                let uw = atk_inst.weapons.iter().find(|uw| uw.weapon_index == i);
                let ammo = if w.bullet > 0 {
                    let rem = uw.map_or(w.bullet, |x| x.bullet_remaining.max(0));
                    format!("残{}/{}", rem, w.bullet)
                } else if w.en_consumption > 0 {
                    format!("EN{}", w.en_consumption)
                } else {
                    "-".to_string()
                };
                WeaponSelectRow {
                    name: w.name.clone(),
                    power: w.power,
                    hit_pct,
                    critical: w.critical,
                    ammo,
                    adaption: w.adaption.clone(),
                    class: w.class.clone(),
                    usable,
                }
            })
            .collect()
    }

    /// 武器選択メニュー応答を処理する (`respond_dialog` から委譲)。`choice` は
    /// 1-based。選んだ武器が使用不可なら無視 (窓継続)。使用可能なら固定して攻撃・解決。
    pub(super) fn resolve_weapon_select(&mut self, choice: u32) -> bool {
        let Some(pws) = self.pending_weapon_select().cloned() else {
            return false;
        };
        let Some(atk_idx) = self.database.idx_by_uid(&pws.atk_uid) else {
            self.engine_modal = None;
            self.pending_dialog = None;
            return false;
        };
        let widx = choice as usize; // 1-based 武器番号
        let weapon_count = self
            .database
            .effective_combat_data(atk_idx)
            .map_or(0, |(_, u)| u.weapons.len());
        if let Some(on) = pws.use_support_attack.filter(|_| widx == weapon_count + 1) {
            // 援護攻撃の切り替え行: 使用する/しない を入れ替えて窓を継続する。
            let label = PendingWeaponSelect::support_attack_label(!on);
            if let Some(crate::dialog::PendingDialog::Menu { options, .. }) =
                &mut self.pending_dialog
            {
                if let Some(last) = options.last_mut() {
                    *last = label;
                }
            }
            if let Some(EngineModal::WeaponSelect(p)) = self.engine_modal.as_mut() {
                p.use_support_attack = Some(!on);
            }
            return true;
        }
        // 選んだ武器の使用可否を検証 (× 行は無視)。
        let usable = self
            .database
            .effective_combat_data(atk_idx)
            .and_then(|(_, u)| u.weapons.get(widx.wrapping_sub(1)).cloned())
            .map(|w| {
                self.weapon_usable_vs(atk_idx, &w, pws.target, pws.post_move, pws.is_counter())
            })
            .unwrap_or(false);
        if widx == 0 || !usable {
            return true; // 無効選択 → 窓を継続
        }
        self.engine_modal = None;
        self.pending_dialog = None;
        if let Some(cc) = pws.counter {
            // 反撃武器選択: 選んだ武器を反撃武器に固定し、主攻撃を「反撃」で解決する
            self.set_cursor_to_uid(&cc.main_atk_uid);
            self.execute_attack(
                Some(cc.main_target),
                false,
                "反撃",
                AttackOptions {
                    counter_weapon: Some(widx - 1),
                    decline_support_guard: !cc.use_support_guard,
                    ..AttackOptions::default()
                },
            );
            return true;
        }
        // 通常攻撃: 選んだ武器を固定して攻撃 (1回限り; 終了後に W キー設定へ戻す)。
        let attacked = self.attack_unit_at(
            &pws.atk_uid,
            pws.target,
            pws.post_move,
            AttackOptions {
                weapon: Some(widx),
                decline_support_attack: pws.use_support_attack == Some(false),
                ..AttackOptions::default()
            },
        );
        if attacked {
            self.finish_player_attack(&pws.atk_uid);
        }
        true
    }

    /// 武器選択をキャンセルする (右クリック / Esc)。AttackSelect 状態は維持し、
    /// 目標を選び直せるようにする。
    pub(super) fn cancel_weapon_select(&mut self) -> bool {
        if take_engine_modal!(self, WeaponSelect).is_some() {
            self.pending_dialog = None;
            true
        } else {
            false
        }
    }
}
