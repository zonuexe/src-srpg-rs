//! 武器を使えるかどうかの判定と、攻撃に使う武器の選定。プレイヤーの入力・
//! 反撃・援護・AI のどの経路も同じ判定を使う。

use super::*;

impl App {
    /// 武器の必要技能 / 必要条件 ((念力Lv3) 形式の括弧条件) を満たすか。資源 (EN/弾/
    /// 気力) は判定しない使用「資格」のみのゲート。強制武器選択時にも必須。
    pub(crate) fn weapon_skill_ok(
        &self,
        unit_idx: usize,
        wd: &crate::data::unit::WeaponData,
    ) -> bool {
        let u = &self.database.unit_instances[unit_idx];
        crate::necessary_skill::weapon_usable_by(wd, u, &self.database)
    }

    /// `unit_idx` が `wd` (武器データ) を今発射できるか (残弾・EN・必要気力)。実行時資源を見る。
    /// 該当 UnitWeapon が無い (未 populate) 場合は弾無制限とみなす (= 既存テストへ無影響)。
    pub(crate) fn weapon_firable(
        &self,
        unit_idx: usize,
        wd: &crate::data::unit::WeaponData,
    ) -> bool {
        // 合体技はパートナーの揃う地点が要る (原典 `IsWeaponAvailable` の「合体技の処理」)。
        self.weapon_firable_base(unit_idx, wd)
            && (!wd.class.contains('合') || self.combination_attack_available(unit_idx, wd))
    }

    /// `weapon_firable` から合体技のパートナー判定を除いたもの (パートナー側の判定用)。
    pub(crate) fn weapon_firable_base(
        &self,
        unit_idx: usize,
        wd: &crate::data::unit::WeaponData,
    ) -> bool {
        // イベントコマンド `Disable` で封印されている。
        if self.is_disabled(&self.database.unit_instances[unit_idx], &wd.name) {
            return false;
        }
        // 必要技能 / 必要条件 (使用資格)。
        if !self.weapon_skill_ok(unit_idx, wd) {
            return false;
        }
        let u = &self.database.unit_instances[unit_idx];
        // 必要気力。
        if wd.necessary_morale > 0 && u.morale < wd.necessary_morale {
            return false;
        }
        // EN (術・技・ＥＮ消費減少 で減った消費量)。
        let max_en = self.database.effective_max_en(u);
        if max_en - u.en_consumed < self.weapon_en_cost(unit_idx, wd) {
            return false;
        }
        // 霊力消費攻撃は霊力が 5×レベル 以上必要。
        let plana_need = combat::class_level(&wd.class, "霊")
            .filter(|_| combat::class_has(&wd.class, "霊"))
            .or_else(|| combat::class_level(&wd.class, "プ"))
            .unwrap_or(0.0);
        if f64::from(u.plana) < plana_need * 5.0 {
            return false;
        }
        // 属性使用不能 (剋 属性・沈黙)・攻撃不能・瀕死時限定・使用禁止・自動チャージ中。
        if !self.weapon_unsealed(unit_idx, wd) {
            return false;
        }
        // 資金消費攻撃は資金が足りなければ使えない (味方のみ)。
        if u.party == crate::Party::Player
            && combat::class_has(&wd.class, "銭")
            && self.money < self.weapon_money_cost(unit_idx, wd)
        {
            return false;
        }
        // 残弾 (有限弾のみ)。武器を名前で unit_data → index 解決し、該当 UnitWeapon を見る。
        if let Some(di) = self
            .database
            .unit_by_name(&u.unit_data_name)
            .and_then(|d| d.weapons.iter().position(|w| w.name == wd.name))
        {
            if let Some(uw) = u.weapons.iter().find(|w| w.weapon_index == di) {
                if !uw.has_ammo() {
                    return false;
                }
            }
        }
        true
    }

    /// 武器が「移動後攻撃」で使用可能か。`post_move=false` なら常に true。
    /// SRC: 移動後は近距離武器のみデフォルト可、遠距離 (max_range>1) は Ｐ 属性、
    /// Ｑ 属性 (移動後使用不可) は除外。メニュー可否判定と攻撃実行で共有し、
    /// 「攻撃を選べるが押しても無反応」の齟齬を防ぐ。
    pub(super) fn weapon_usable_post_move(
        w: &crate::data::unit::WeaponData,
        post_move: bool,
        totsugeki: bool,
    ) -> bool {
        if !post_move {
            return true;
        }
        if w.max_range > 1 {
            // 通常、長射程武器は移動後使用不可 (Ｐ 属性を除く)。精神「突撃」発動中は
            // マップ攻撃 (Ｍ) 以外の長射程武器も移動後使用可能 (スペシャルパワー.md)。
            w.class.contains('Ｐ') || (totsugeki && !w.class.contains('Ｍ'))
        } else {
            !w.class.contains('Ｑ')
        }
    }

    /// 距離 `dist` の敵に対し使用する武器を選ぶ。`forced` 指定時はその武器が
    /// 合法 (射程内・チャージ・移動後制限) なら採用、不可なら `None`。自動選択時は
    /// 合法武器のうち威力最大 (移動後制限なしは従来の `best_weapon_in_range_with_charge`)。
    #[allow(clippy::too_many_arguments)] // 武器選択の制約 (射程/チャージ/移動後/突撃/資源/必要技能) を素直に列挙。
    pub(crate) fn pick_attack_weapon(
        atk_unit: &crate::data::unit::UnitData,
        dist: u32,
        forced: Option<&crate::data::unit::WeaponData>,
        charged: bool,
        post_move: bool,
        totsugeki: bool,
        firable: impl Fn(&crate::data::unit::WeaponData) -> bool,
        skill_ok: impl Fn(&crate::data::unit::WeaponData) -> bool,
    ) -> Option<crate::data::unit::WeaponData> {
        let legal = |w: &crate::data::unit::WeaponData| {
            !combat::is_map_weapon(w)
                && combat::weapon_in_range(w, dist)
                && (charged || !combat::is_charge_weapon(w))
                && Self::weapon_usable_post_move(w, post_move, totsugeki)
                && firable(w)
        };
        match forced {
            // 強制武器 (プレイヤーが武器選択した場合) は資源 (EN/弾/気力) を満たさなくても
            // 発射を許す (UI 側で選択可否を制御する想定)。ただし必要技能/条件は資源ではなく
            // 使用資格そのものなので強制でも必須 (満たさない武器は撃てない)。
            Some(w) => (combat::weapon_in_range(w, dist)
                && (charged || !combat::is_charge_weapon(w))
                && Self::weapon_usable_post_move(w, post_move, totsugeki)
                && skill_ok(w))
            .then(|| w.clone()),
            None => atk_unit
                .weapons
                .iter()
                .filter(|w| legal(w))
                .max_by_key(|w| w.power)
                .cloned(),
        }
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
}
