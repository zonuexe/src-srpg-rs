//! 能力値・命中・クリティカルのテスト。

use super::*;
use crate::combat::DefenseChoice;

#[test]
fn effective_combat_data_reflects_growth_and_debuff() {
    use crate::Condition;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let idx = {
        let uid = first_player_uid(&app);
        app.database().idx_by_uid(&uid).unwrap()
    };
    // 基準 (level 1 / 装備なし / 状態異常なし)。VB5 `Pilot.cls:582-593` 準拠で
    // レベル 1 でも成長が乗る (格闘 = base 100 + lv 1 = 101)。装甲は unit 由来で不変。
    let (p0, u0) = app.database().effective_combat_data(idx).unwrap();
    assert_eq!(p0.infight, 101);
    assert_eq!(u0.armor, 10);
    // 育成: total_exp 500 → level 2 → 格闘がさらに成長する (戦闘予測へ反映)。
    app.database_mut().unit_instances[idx].total_exp = 500;
    let (p1, _) = app.database().effective_combat_data(idx).unwrap();
    assert!(
        p1.infight > p0.infight,
        "レベル成長で格闘が上がる: {} > {}",
        p1.infight,
        p0.infight
    );
    // 状態異常「装甲低下」で実効装甲が下がる (被ダメージ増加に直結)。
    app.database_mut().unit_instances[idx].add_condition(Condition::new("装甲低下", 1));
    let (_, u2) = app.database().effective_combat_data(idx).unwrap();
    assert!(
        u2.armor < u0.armor,
        "装甲低下で実効装甲が下がる: {} < {}",
        u2.armor,
        u0.armor
    );
}

/// 底力 (パイロット技能) は HP が最大の 1/4 以下のとき命中・回避を +30 する。
/// 全 HP 時はボーナス無し。`combat_bonuses` 経由で戦闘に反映される。
#[test]
fn guts_skill_boosts_hit_and_dodge_at_low_hp() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Guts", 2, 6);
    // PILOT に 底力 技能を付与。
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
        .unwrap()
        .features
        .push(("底力".into(), String::new()));
    let uid = first_player_uid(&app);
    // 全 HP 時はボーナス無し。
    let full = {
        let u = app.database().unit_by_uid(&uid).unwrap();
        app.database().combat_bonuses(u)
    };
    assert_eq!(full.hit, 0, "全 HP では 底力 は発動しない (命中)");
    assert_eq!(full.dodge, 0, "全 HP では 底力 は発動しない (回避)");
    // HP を 1/4 以下まで減らす。
    let max_hp = {
        let u = app.database().unit_by_uid(&uid).unwrap();
        app.database().effective_max_hp(u)
    };
    app.database_mut().unit_by_uid_mut(&uid).unwrap().damage = max_hp * 3 / 4 + 1;
    let low = {
        let u = app.database().unit_by_uid(&uid).unwrap();
        app.database().combat_bonuses(u)
    };
    assert_eq!(low.hit, 30, "底力: HP 1/4 以下で命中 +30");
    assert_eq!(low.dodge, 30, "底力: HP 1/4 以下で回避 +30");
}

/// 超底力 は 底力 より大きい命中・回避ボーナス (+50) を与える。
/// 「超底力」は「底力」を部分文字列に含むが超底力が優先される。
#[test]
fn super_guts_gives_larger_bonus_than_guts() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "SuperGuts", 2, 6);
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
        .unwrap()
        .features
        .push(("超底力".into(), String::new()));
    let uid = first_player_uid(&app);
    let max_hp = {
        let u = app.database().unit_by_uid(&uid).unwrap();
        app.database().effective_max_hp(u)
    };
    app.database_mut().unit_by_uid_mut(&uid).unwrap().damage = max_hp * 3 / 4 + 1;
    let low = {
        let u = app.database().unit_by_uid(&uid).unwrap();
        app.database().combat_bonuses(u)
    };
    assert_eq!(low.hit, 50, "超底力: HP 1/4 以下で命中 +50");
    assert_eq!(low.dodge, 50, "超底力: HP 1/4 以下で回避 +50");
}

/// 超反応 はクリティカル率を 攻撃側 +2×Lv / 防御側 −2×Lv で増減する (非対称)。
#[test]
fn crit_skill_bonus_super_reaction_is_asymmetric() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // Hero unit_data を用意
    push_pilot_with_features(&mut app, "ATKP", vec![("超反応L3".into(), String::new())]);
    push_pilot_with_features(&mut app, "DEFP", vec![("超反応L1".into(), String::new())]);
    let atk = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "ATKP",
        crate::Party::Player,
        3,
        6,
    ));
    let def = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "DEFP",
        crate::Party::Enemy,
        4,
        6,
    ));
    let ai = app.database().idx_by_uid(&atk).unwrap();
    let di = app.database().idx_by_uid(&def).unwrap();
    assert_eq!(
        app.crit_skill_bonus(ai, di),
        4,
        "超反応: 2×3(攻) − 2×1(防) = 4"
    );
}

/// 超能力 (攻撃側 +5) と 底力 (攻撃側 HP1/4以下で +50) のクリティカル率補正。
#[test]
fn crit_skill_bonus_psychic_and_guts() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    push_pilot_with_features(
        &mut app,
        "ESP",
        vec![
            ("超能力".into(), String::new()),
            ("底力".into(), String::new()),
        ],
    );
    push_pilot_with_features(&mut app, "PLAIN", Vec::new());
    let atk = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "ESP",
        crate::Party::Player,
        3,
        6,
    ));
    let def = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PLAIN",
        crate::Party::Enemy,
        4,
        6,
    ));
    let ai = app.database().idx_by_uid(&atk).unwrap();
    let di = app.database().idx_by_uid(&def).unwrap();
    // 全 HP: 超能力 +5 のみ (底力 非発動)。
    assert_eq!(
        app.crit_skill_bonus(ai, di),
        5,
        "超能力 +5 / 底力 は全 HP で非発動"
    );
    // HP を 1/4 以下に減らす。
    let max_hp = {
        let u = app.database().unit_by_uid(&atk).unwrap();
        app.database().effective_max_hp(u)
    };
    app.database_mut().unit_by_uid_mut(&atk).unwrap().damage = max_hp * 3 / 4 + 1;
    assert_eq!(
        app.crit_skill_bonus(ai, di),
        55,
        "超能力 +5 + 底力 +50 = 55"
    );
}

/// 反撃も本線攻撃と同じ判定を通る (原典の反撃は `Attack w, target, "", ""`)。
/// 旧実装は命中ロールだけで、クリティカルが出なかった。
#[test]
fn counterattack_can_be_critical() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|d| d.name == "Hero")
        .unwrap()
        .hp = 1_000_000;
    let mut ebot = app.database().unit_by_name("Hero").cloned().unwrap();
    ebot.name = "EnemyBot".into();
    ebot.weapons = vec![WeaponData {
        name: "ビーム".into(),
        power: 1500,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 1000,
        class: String::new(),
        extras: Vec::new(),
    }];
    app.database_mut().catalog.units.push(ebot);
    let enemy = app.database_mut().register_unit(crate::UnitInstance::new(
        "EnemyBot",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    app.database_mut()
        .unit_by_uid_mut(&enemy)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    assert!(app.try_counterattack(3, 6, (2, 6)).is_some());
    assert!(
        app.messages()
            .iter()
            .any(|m| m.contains("反撃") && m.contains("クリティカル")),
        "反撃でもクリティカルが出る: {:?}",
        app.messages()
    );
}

#[test]
fn critical_hit_multiplies_damage_by_one_point_five() {
    // クリティカル率 100% (weapon.critical=100, 技量差0) で必ずクリティカル → ×1.5。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    give_crit_weapon(&mut app, "Hero", 20, 100);
    place_player_unit(&mut app, "Foe", 9, 9);
    let euid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_map_cursor(5, 6);

    // 非クリの基本ダメージを combat で算出。
    let base = {
        let hero = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == "Hero")
            .unwrap();
        let foe = app.database().unit_by_uid(&euid).unwrap();
        let atk_unit = app.database().unit_by_name("Hero").unwrap();
        let weapon = atk_unit
            .weapons
            .iter()
            .find(|w| w.name == "クリ砲")
            .unwrap();
        let atk_pilot = app.database().pilot_by_name(&hero.pilot_name).unwrap();
        let def_unit = app.database().unit_by_name("Foe").unwrap();
        let def_pilot = app.database().pilot_by_name(&foe.pilot_name).unwrap();
        let t = app.database().map.as_ref().unwrap().cell(6, 6).terrain_id;
        // 解決経路と同じ地形適応を適用して base を算出 (crit 比 1.5× を保つ)。
        let atk_env = app.terrain_env_at(hero.x, hero.y);
        let def_env = app.terrain_env_at(6, 6);
        crate::combat::predict_strike(&crate::combat::StrikeInput {
            atk: crate::combat::Combatant {
                pilot: atk_pilot,
                unit: atk_unit,
                morale: hero.morale,
                statuses: &["必中".to_string()],
                env: atk_env,
            },
            def: crate::combat::Combatant {
                pilot: def_pilot,
                unit: def_unit,
                morale: foe.morale,
                statuses: &[],
                env: def_env,
            },
            weapon,
            def_terrain_hit_mod: app.database().terrain_hit_mod(t),
            def_terrain_damage_mod: app.database().terrain_damage_mod(t),
            // 必中 / 防御側無印 ＝ 与・被ダメージ修正なし。
            dmg_levels: crate::combat::DamageSpiritLevels::default(),
            // ＥＣＭ 補正なし
            ecm_hit_mult: 1.0,
        })
        .damage
    };

    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let dealt = app.database().unit_by_uid(&euid).map(|u| u.damage).unwrap();
    assert_eq!(
        dealt,
        base * 3 / 2,
        "クリティカルが ×1.5 になっていない (base={base}, dealt={dealt})"
    );
    assert!(
        app.messages().iter().any(|m| m.contains("クリティカル")),
        "クリティカル表示が無い"
    );
}

/// 特殊効果攻撃属性 (痺) を持つ武器は critical=100 でもクリティカルしない
/// (特殊効果がクリの代わり)。ダメージは ×1.5 されず、状態異常が proc する。
#[test]
fn special_effect_weapon_does_not_crit_but_procs() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    // 痺 + critical 100 の武器を Hero に持たせ、必中で命中を確定。
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Hero")
        .unwrap()
        .weapons
        .push(WeaponData {
            name: "麻痺砲".into(),
            power: 20,
            min_range: 1,
            max_range: 1,
            precision: 100,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: String::new(),
            critical: 100,
            class: "痺".into(),
            extras: Vec::new(),
        });
    app.database_mut()
        .unit_instances
        .iter_mut()
        .find(|u| u.unit_data_name == "Hero")
        .unwrap()
        .add_condition(crate::Condition::new("必中", 9));
    place_player_unit(&mut app, "Foe", 9, 9);
    let euid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    // Foe は高 HP で生存させる (撃破時は proc しないため)。
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Foe")
        .unwrap()
        .hp = 100_000;
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_map_cursor(5, 6);

    // 非クリの基本ダメージを combat で算出 (crit 抑止後はこれと一致するはず)。
    let base = {
        let hero = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == "Hero")
            .unwrap();
        let foe = app.database().unit_by_uid(&euid).unwrap();
        let atk_unit = app.database().unit_by_name("Hero").unwrap();
        let weapon = atk_unit
            .weapons
            .iter()
            .find(|w| w.name == "麻痺砲")
            .unwrap();
        let atk_pilot = app.database().pilot_by_name(&hero.pilot_name).unwrap();
        let def_unit = app.database().unit_by_name("Foe").unwrap();
        let def_pilot = app.database().pilot_by_name(&foe.pilot_name).unwrap();
        let t = app.database().map.as_ref().unwrap().cell(6, 6).terrain_id;
        let atk_env = app.terrain_env_at(hero.x, hero.y);
        let def_env = app.terrain_env_at(6, 6);
        crate::combat::predict_strike(&crate::combat::StrikeInput {
            atk: crate::combat::Combatant {
                pilot: atk_pilot,
                unit: atk_unit,
                morale: hero.morale,
                statuses: &["必中".to_string()],
                env: atk_env,
            },
            def: crate::combat::Combatant {
                pilot: def_pilot,
                unit: def_unit,
                morale: foe.morale,
                statuses: &[],
                env: def_env,
            },
            weapon,
            def_terrain_hit_mod: app.database().terrain_hit_mod(t),
            def_terrain_damage_mod: app.database().terrain_damage_mod(t),
            // 必中 / 防御側無印 ＝ 与・被ダメージ修正なし。
            dmg_levels: crate::combat::DamageSpiritLevels::default(),
            // ＥＣＭ 補正なし
            ecm_hit_mult: 1.0,
        })
        .damage
    };

    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let dealt = app.database().unit_by_uid(&euid).map(|u| u.damage).unwrap();
    assert_eq!(
        dealt, base,
        "特殊効果武器はクリティカルしない (×1.5 されない: base={base}, dealt={dealt})"
    );
    assert!(
        !app.messages().iter().any(|m| m.contains("クリティカル")),
        "特殊効果武器でクリティカル表示は出ない"
    );
    assert!(
        app.database()
            .unit_by_uid(&euid)
            .unwrap()
            .has_condition("麻痺"),
        "特殊効果 (麻痺) が proc する"
    );
}

#[test]
fn defend_halves_critical_rate() {
    // 防御選択でクリティカル率が半減する (SRC)。多数試行で発生率を比較
    // (固定シードなので件数は決定的)。
    fn crit_count(def_mode: DefenseChoice, trials: usize) -> usize {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 5, 6);
        give_crit_weapon(&mut app, "Hero", 20, 50); // クリ率 50% (防御で 25%)
        place_player_unit(&mut app, "Foe", 9, 9);
        let euid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
        app.set_stage_state(crate::stage::StageState::Battle);
        app.set_map_cursor(5, 6);
        let mut crits = 0;
        for _ in 0..trials {
            // 撃破されないよう毎回ダメージをリセット (同じタイルを攻撃し続ける)。
            app.database_mut().unit_by_uid_mut(&euid).unwrap().damage = 0;
            let before = app.messages().len();
            app.execute_attack(Some((6, 6)), false, def_mode, AttackOptions::default());
            if app.messages()[before..]
                .iter()
                .any(|m| m.contains("クリティカル"))
            {
                crits += 1;
            }
        }
        crits
    }
    let normal = crit_count(DefenseChoice::Normal, 400);
    let defend = crit_count(DefenseChoice::Guard, 400);
    assert!(
        normal > defend,
        "防御でクリ率が下がっていない (normal={normal}, defend={defend})"
    );
    assert!(
        defend < normal * 3 / 4,
        "防御のクリ率半減が不十分 (normal={normal}, defend={defend})"
    );
}

/// 捨て身 は反撃では無効 (自分から攻撃したときのみ ×3、反撃では適用しない)。
#[test]
fn sutemi_does_not_apply_on_counterattack() {
    use crate::data::unit::WeaponData;
    fn counter_dmg(with_sutemi: bool) -> i64 {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 2, 6); // 反撃を受ける側
        let mut ebot = app.database().unit_by_name("Hero").cloned().unwrap();
        ebot.name = "Counter".into();
        ebot.weapons = vec![WeaponData {
            name: "反撃砲".into(),
            power: 20,
            min_range: 1,
            max_range: 1,
            precision: 0,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: "AAAA".into(),
            critical: 0,
            class: String::new(),
            extras: Vec::new(),
        }];
        app.database_mut().catalog.units.push(ebot);
        let hero = first_player_uid(&app);
        let enemy = app.database_mut().register_unit(crate::UnitInstance::new(
            "Counter",
            "PILOT",
            crate::Party::Enemy,
            3,
            6,
        ));
        app.database_mut()
            .unit_by_uid_mut(&enemy)
            .unwrap()
            .add_condition(crate::Condition::new("必中", -1));
        if with_sutemi {
            app.database_mut()
                .unit_by_uid_mut(&enemy)
                .unwrap()
                .add_condition(crate::Condition::new("捨て身", -1));
        }
        app.try_counterattack(3, 6, (2, 6));
        app.database().unit_by_uid(&hero).unwrap().damage
    }
    let normal = counter_dmg(false);
    let with_sutemi = counter_dmg(true);
    assert!(normal > 0, "反撃が命中している");
    assert_eq!(with_sutemi, normal, "捨て身 は反撃では ×3 されない");
}
