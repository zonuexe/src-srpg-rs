//! 武器の特殊効果 (脱・Ｄ・コピー・ラーニング・盗・減・即・吹・引)のテスト。

use super::*;

/// 脱属性武器は命中・proc 時に対象の気力を低下させる (吸収は無し)。
#[test]
fn weapon_datsu_reduces_target_morale() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let pilot = app.database().pilot_by_name("PILOT").unwrap().clone();
    let m0 = app.database().unit_instances[def_idx].morale;
    // 脱 + critical 100 → 必ず proc。
    let weapon = WeaponData {
        name: "脱力弾".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 100,
        class: "脱".into(),
        extras: Vec::new(),
    };
    let applied = app.apply_weapon_special_effects(def_idx, def_idx, &weapon, &pilot, &pilot);
    assert!(applied.iter().any(|s| s.contains("気力")), "気力減少ラベル");
    assert_eq!(
        app.database().unit_instances[def_idx].morale,
        m0 - 10,
        "脱 で気力 -10"
    );
}

/// Ｄ属性 (気力吸収) は対象の気力を低下させ、低下分の半分を攻撃側へ移す。
#[test]
fn weapon_d_absorbs_half_morale_to_firer() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Drainer", 2, 6); // 攻撃側 (firer)
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Drainer",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let firer = first_player_uid(&app);
    let firer_idx = app.database().idx_by_uid(&firer).unwrap();
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let pilot = app.database().pilot_by_name("PILOT").unwrap().clone();
    app.database_mut().unit_instances[firer_idx].morale = 100;
    app.database_mut().unit_instances[def_idx].morale = 130;
    // Ｄ + critical 100 → 必ず proc。低下 10 → 対象 -10 / 攻撃側 +5。
    let weapon = WeaponData {
        name: "吸収弾".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 100,
        class: "Ｄ".into(),
        extras: Vec::new(),
    };
    let applied = app.apply_weapon_special_effects(def_idx, firer_idx, &weapon, &pilot, &pilot);
    assert!(
        applied.iter().any(|s| s == "気力吸収 +5"),
        "攻撃側へ +5 吸収: {applied:?}"
    );
    assert_eq!(
        app.database().unit_instances[def_idx].morale,
        120,
        "対象 130→120"
    );
    assert_eq!(
        app.database().unit_instances[firer_idx].morale,
        105,
        "攻撃側 100→105 (吸収)"
    );
}

/// 写/化 (能力コピー) はクリティカル時に発動者を対象の形態へ変える。写はサイズ制限あり。
#[test]
fn weapon_copy_transforms_attacker_with_size_limit() {
    use crate::data::unit::{Size, WeaponData};
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Mimic", 2, 6);
    place_player_unit(&mut app, "Model", 4, 6); // 同サイズ M
    let atk = first_player_uid(&app);
    let model = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.x == 4 && u.y == 6)
        .unwrap()
        .uid
        .clone();
    let atk_idx = app.database().idx_by_uid(&atk).unwrap();
    let def_idx = app.database().idx_by_uid(&model).unwrap();
    let mk = |class: &str| WeaponData {
        name: "コピー光線".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: class.into(),
        extras: Vec::new(),
    };
    // 写 同サイズ → 変化。
    let applied = app.apply_weapon_crit_copy(atk_idx, def_idx, &mk("写"));
    assert_eq!(applied, vec!["能力コピー → Model".to_string()]);
    assert_eq!(
        app.database().unit_by_uid(&atk).unwrap().unit_data_name,
        "Model"
    );
    // Model を XL に変え、Mimic(M) へ戻して再試行: 写 はサイズ差2以上で無効、化 は可。
    app.database_mut()
        .unit_by_uid_mut(&atk)
        .unwrap()
        .unit_data_name = "Mimic".into();
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|d| d.name == "Model")
        .unwrap()
        .size = Size::XL;
    assert!(
        app.apply_weapon_crit_copy(atk_idx, def_idx, &mk("写"))
            .is_empty(),
        "写 はサイズ 2 段階以上差で無効"
    );
    assert_eq!(
        app.database().unit_by_uid(&atk).unwrap().unit_data_name,
        "Mimic",
        "写 失敗で形態は変わらない"
    );
    assert!(
        !app.apply_weapon_crit_copy(atk_idx, def_idx, &mk("化"))
            .is_empty(),
        "化 はサイズ制限なしで変化"
    );
}

/// 習 (ラーニング): クリティカル時に対象の「ラーニング可能技」を攻撃側メイン
/// パイロットが習得し、(技名称) 必要技能ゲートが解禁される。再習得はしない。
#[test]
fn learning_weapon_teaches_skill_on_crit() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Learner", 2, 6);
    place_player_unit(&mut app, "Master", 4, 6);
    // Master の UnitData に「ラーニング可能技」を付与。
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|d| d.name == "Master")
        .unwrap()
        .features
        .push(("ラーニング可能技".into(), "はりせんぼん".into()));
    // 攻撃側にパイロット実体を紐付ける (習得先)。
    app.database_mut()
        .create_pilot_instance("PILOT", "learner_p");
    let atk = first_player_uid(&app);
    let atk_idx = app.database().idx_by_uid(&atk).unwrap();
    app.database_mut().unit_instances[atk_idx].pilot_ids = vec!["learner_p".into()];
    let def_idx = app
        .database()
        .unit_instances
        .iter()
        .position(|u| u.x == 4 && u.y == 6)
        .unwrap();
    let mk = |class: &str| WeaponData {
        name: "ラーニング".into(),
        power: 0,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: class.into(),
        extras: Vec::new(),
    };
    // 習なし → 習得しない。
    assert!(app
        .apply_weapon_learning(atk_idx, def_idx, &mk("無"))
        .is_empty());
    assert_eq!(app.unit_pilot_skill_level(atk_idx, "はりせんぼん"), 0);
    // 習あり (無習 で連結検出) → 習得。
    let msgs = app.apply_weapon_learning(atk_idx, def_idx, &mk("無習"));
    assert_eq!(msgs.len(), 1, "ラーニングメッセージが 1 件");
    assert!(
        app.unit_pilot_skill_level(atk_idx, "はりせんぼん") > 0,
        "はりせんぼん を習得"
    );
    // 既習得は再習得しない。
    assert!(
        app.apply_weapon_learning(atk_idx, def_idx, &mk("無習"))
            .is_empty(),
        "既習得は再習得しない"
    );
}

/// 盗属性武器のクリティカル時資金奪取: 味方が敵を盗むと修理費の1/4が入り、再取得は不可。
#[test]
fn weapon_steal_grants_money_once() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let weapon = WeaponData {
        name: "盗賊剣".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: "盗".into(),
        extras: Vec::new(),
    };
    let money0 = app.money();
    // 修理費 800 → 1/4 = 200。
    let applied = app.apply_weapon_crit_steal(def_idx, crate::Party::Player, 800, &weapon);
    assert_eq!(applied, vec!["資金奪取 +200".to_string()]);
    assert_eq!(app.money(), money0 + 200, "資金 +200");
    // 再取得は不可 (被盗)。
    let applied2 = app.apply_weapon_crit_steal(def_idx, crate::Party::Player, 800, &weapon);
    assert!(applied2.is_empty(), "同じ相手から再取得しない");
    assert_eq!(app.money(), money0 + 200, "資金は変わらない");
}

/// 盗: 相手が「アイテム所有」を持つときは資金でなくアイテムを攻撃側へ奪う。
#[test]
fn weapon_steal_takes_item_when_target_owns_one() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 攻撃側 = idx 0
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    // 対象に「アイテム所有=賢者の石」を付与 (active_features)。
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new(
            "アイテム所有",
            "賢者の石",
        ));
    let weapon = WeaponData {
        name: "盗賊剣".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: "盗".into(),
        extras: Vec::new(),
    };
    let money0 = app.money();
    let applied = app.apply_weapon_crit_steal(def_idx, crate::Party::Player, 800, &weapon);
    assert_eq!(applied, vec!["アイテム奪取: 賢者の石".to_string()]);
    assert!(
        app.database().spare_items.contains(&"賢者の石".to_string()),
        "盗んだアイテムは味方の未装備アイテムに入る (原典 IList.Add)"
    );
    assert_eq!(app.money(), money0, "アイテム盗み時は資金を奪わない");
    // 再取得不可 (被盗)。
    let applied2 = app.apply_weapon_crit_steal(def_idx, crate::Party::Player, 800, &weapon);
    assert!(applied2.is_empty(), "同じ相手から再取得しない");
}

/// 衰L2 武器のクリティカル時減衰: 対象の現在 HP が半分になる (撃破はしない)。
#[test]
fn weapon_crit_decay_halves_current_hp() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    // 最大HP=100、ダメージ20 → 現在HP 80。衰L2 で 80→40。
    app.database_mut().unit_instances[def_idx].damage = 20;
    let weapon = WeaponData {
        name: "減衰砲".into(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: "衰L2".into(),
        extras: Vec::new(),
    };
    let applied = app.apply_weapon_crit_decay(def_idx, &weapon);
    assert!(!applied.is_empty(), "衰 でラベルが返る");
    // 現在HP 80 → 40 → damage = 100 - 40 = 60。
    assert_eq!(
        app.database().unit_instances[def_idx].damage,
        60,
        "衰L2 で現在HP が半分 (80→40)"
    );
}

/// 即死 (即) は非ボスを致死化し、ボスには無効。
#[test]
fn instakill_attribute_kills_non_boss_not_boss() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let pilot = app.database().pilot_by_name("PILOT").unwrap().clone();
    let w = WeaponData {
        name: "即死針".into(),
        power: 1,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 100, // proc 率 100
        class: "即".into(),
        extras: Vec::new(),
    };
    assert!(
        app.roll_weapon_instakill(def_idx, &w, &pilot, &pilot),
        "非ボスは即死 proc"
    );
    app.database_mut().unit_instances[def_idx].boss_rank = 1;
    assert!(
        !app.roll_weapon_instakill(def_idx, &w, &pilot, &pilot),
        "ボスは即死無効"
    );
}

/// 吹L2 武器は対象を攻撃側から遠ざかる方向へ 2 マス押し出す。占有マスで停止する。
#[test]
fn weapon_knockback_pushes_and_stops_at_obstacle() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 5);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        6,
        5,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let mk = |class: &str| WeaponData {
        name: "衝撃砲".into(),
        power: 100,
        min_range: 1,
        max_range: 3,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: class.into(),
        extras: Vec::new(),
    };
    // 攻撃側 (5,5) → 対象 (6,5) → +x 方向へ 2 マス → (8,5)。
    let moved = app.apply_weapon_knockback(def_idx, (5, 5), "Hero", &mk("吹L2"), false);
    assert!(moved, "吹L2 で押し出される");
    assert_eq!(
        (
            app.database().unit_by_uid(&target).unwrap().x,
            app.database().unit_by_uid(&target).unwrap().y
        ),
        (8, 5),
        "(6,5) から +x に 2 マス → (8,5)"
    );
    // (10,5) に障害ユニットを置き、(8,5) の対象を 吹L3 → (9,5) で停止 (10,5 不可)。
    place_player_unit(&mut app, "Blocker", 10, 5);
    let moved2 = app.apply_weapon_knockback(def_idx, (7, 5), "Hero", &mk("吹L3"), false);
    assert!(moved2);
    assert_eq!(
        app.database().unit_by_uid(&target).unwrap().x,
        9,
        "障害ユニット (10,5) の手前 (9,5) で停止"
    );
}

/// 引(引き寄せ)武器は対象を攻撃側に隣接する空きマスへ移す。
#[test]
fn weapon_pull_moves_target_adjacent_to_attacker() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 5);
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        8,
        5,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    let weapon = WeaponData {
        name: "引力砲".into(),
        power: 100,
        min_range: 1,
        max_range: 5,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: "引".into(),
        extras: Vec::new(),
    };
    let applied = app.apply_weapon_crit_reposition(def_idx, (5, 5), &weapon);
    assert_eq!(applied, vec!["引き寄せ".to_string()]);
    let t = app.database().unit_by_uid(&target).unwrap();
    let dist = (t.x as i32 - 5).abs() + (t.y as i32 - 5).abs();
    assert_eq!(dist, 1, "攻撃側 (5,5) に隣接する位置へ移動");
}

/// 反撃武器の特殊効果攻撃属性 (状態異常) が、反撃の命中・生存時に被弾側へ proc する。
#[test]
fn counterattack_procs_weapon_special_effect() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 反撃を受ける側
                                               // 敵 unit_data: 痺 反撃武器 (critical 100 → 必ず proc)。
    let mut ebot = app.database().unit_by_name("Hero").cloned().unwrap();
    ebot.name = "EnemyBot".into();
    ebot.weapons = vec![WeaponData {
        name: "麻痺針".into(),
        power: 1, // Hero を撃破しない
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: -1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 100,
        class: "痺".into(),
        extras: Vec::new(),
    }];
    app.database_mut().catalog.units.push(ebot);
    let hero = first_player_uid(&app);
    let enemy = app.database_mut().register_unit(crate::UnitInstance::new(
        "EnemyBot",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    // 反撃を必中させ RNG 非依存にする (hit_chance=100)。
    app.database_mut()
        .unit_by_uid_mut(&enemy)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));

    let res = app.try_counterattack(3, 6, (2, 6));
    assert!(res.is_some(), "反撃が成立する");
    assert!(
        app.database()
            .unit_by_uid(&hero)
            .unwrap()
            .has_condition("麻痺"),
        "反撃武器の特殊効果 (麻痺) が被弾側へ proc する"
    );
}
