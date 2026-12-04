//! 対象選択中 (攻撃 / 精神 / 修理・補給 / アビリティ) に光らせるマス。クリックを
//! 受け付けるかの判定 (`input.rs` の各 `ActionMode` 分岐) と同じ述語で求め、src-web は
//! これを塗るだけにする (表示と受付がずれないように)。

use super::*;
use crate::command_menu::ActionMode;
use crate::scene::map_view::{TargetTiles, TargetTint};

impl App {
    /// 対象選択中なら、選べるマスと色分け。対象選択中でなければ `None`。
    pub fn target_select_tiles(&self) -> Option<TargetTiles> {
        let (tiles, tint) = match &self.action_mode {
            ActionMode::AttackSelect { uid, snapshot } => (
                self.attack_range_tiles(uid, snapshot.is_some()),
                TargetTint::Hostile,
            ),
            ActionMode::SpiritTarget {
                caster,
                target_enemy,
                ..
            } => {
                let tiles = self.unit_tiles(|t| self.spirit_target_ok(caster, t, *target_enemy));
                let tint = if *target_enemy {
                    TargetTint::Hostile
                } else {
                    TargetTint::Friendly
                };
                (tiles, tint)
            }
            ActionMode::SupportTarget { caster, kind } => {
                let uids = self.support_target_uids(caster, *kind);
                (
                    self.unit_tiles(|t| uids.contains(&t.uid)),
                    TargetTint::Friendly,
                )
            }
            ActionMode::AbilityTarget {
                caster,
                ability_idx,
            } => {
                let tiles =
                    self.unit_tiles(|t| self.ability_target_valid(caster, *ability_idx, &t.uid));
                let enemy = self
                    .ability_at(caster, *ability_idx)
                    .is_some_and(|a| a.targets_enemy());
                let tint = if enemy {
                    TargetTint::Hostile
                } else {
                    TargetTint::Friendly
                };
                (tiles, tint)
            }
            _ => return None,
        };
        Some(TargetTiles { tiles, tint })
    }

    /// 盤上のユニットのうち `pick` を満たすもののマス。
    fn unit_tiles(&self, pick: impl Fn(&crate::UnitInstance) -> bool) -> Vec<(u32, u32)> {
        self.database
            .unit_instances
            .iter()
            .filter(|u| !u.off_map && pick(u))
            .map(|u| (u.x, u.y))
            .collect()
    }

    /// 攻撃対象の選択中に光らせる射程。攻撃本体と同じ武器選択 (`pick_attack_weapon`:
    /// 射程・チャージ・移動後制限・弾数 / EN・必要技能・武器固定) で、使える武器が
    /// 1 つでも届く距離のマス。対象ごとに決まる条件 (合体技の相方) は見ない。
    fn attack_range_tiles(&self, uid: &str, post_move: bool) -> Vec<(u32, u32)> {
        let (Some(idx), Some(map)) = (self.database.idx_by_uid(uid), self.database.map.as_ref())
        else {
            return Vec::new();
        };
        let Some((_, atk_unit)) = self.database.effective_combat_data(idx) else {
            return Vec::new();
        };
        let u = &self.database.unit_instances[idx];
        let (pos, charged, totsugeki) = ((u.x, u.y), u.charged, u.has_condition("突撃"));
        let weapon_num = self.attack_opts.weapon.unwrap_or(self.selected_weapon_idx);
        let forced = weapon_num
            .checked_sub(1)
            .and_then(|i| atk_unit.weapons.get(i));
        let max = atk_unit
            .weapons
            .iter()
            .map(|w| w.max_range)
            .max()
            .unwrap_or(0)
            .max(0) as u32;
        let reach: Vec<bool> = (0..=max)
            .map(|d| {
                d > 0
                    && Self::pick_attack_weapon(
                        &atk_unit,
                        d,
                        forced,
                        charged,
                        post_move,
                        totsugeki,
                        |w| self.weapon_firable(idx, w),
                        |w| self.weapon_skill_ok(idx, w),
                    )
                    .is_some()
            })
            .collect();
        let mut tiles = Vec::new();
        for y in pos.1.saturating_sub(max)..=(pos.1 + max).min(map.height.saturating_sub(1)) {
            for x in pos.0.saturating_sub(max)..=(pos.0 + max).min(map.width.saturating_sub(1)) {
                let d = combat::manhattan(pos, (x, y));
                if reach.get(d as usize).copied().unwrap_or(false) {
                    tiles.push((x, y));
                }
            }
        }
        tiles
    }
}
