//! 撃破報酬と気力の増減のテスト。

use super::*;

#[test]
fn award_kill_rewards_grants_money_exp_and_consumes_kouun() {
    use crate::Condition;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let idx = {
        let uid = first_player_uid(&app);
        app.database().idx_by_uid(&uid).unwrap()
    };
    let money0 = app.money();
    let exp0 = app.database().unit_instances[idx].total_exp;
    // 撃破: 経験値 50 / 敵価値 200 → 資金 100。
    let gained = app.award_kill_rewards(idx, 50, 200, crate::Party::Enemy);
    assert_eq!(gained, 100, "資金 = 敵価値/2");
    assert_eq!(app.money(), money0 + 100);
    assert_eq!(app.database().unit_instances[idx].total_exp, exp0 + 50);
    // 幸運: 資金 2 倍 かつ消費。
    app.database_mut().unit_instances[idx].add_condition(Condition::new("幸運", 1));
    let money1 = app.money();
    let gained2 = app.award_kill_rewards(idx, 0, 200, crate::Party::Enemy);
    assert_eq!(gained2, 200, "幸運 で資金 2 倍");
    assert_eq!(app.money(), money1 + 200);
    assert!(
        !app.database().unit_instances[idx].has_condition("幸運"),
        "幸運 は撃破時に消費される"
    );
}

/// 撃破でメインパイロットの撃墜数が +1 され、必要技能ゲートが読む値が上がる。
#[test]
fn kill_increments_pilot_kill_count() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let idx = {
        let uid = first_player_uid(&app);
        app.database().idx_by_uid(&uid).unwrap()
    };
    // place_player_unit は pilot_ids を張らないので実体を作って紐付ける。
    app.database_mut().create_pilot_instance("PILOT", "p1");
    app.database_mut().unit_instances[idx].pilot_ids = vec!["p1".to_string()];
    assert_eq!(app.unit_pilot_skill_level(idx, "撃墜数"), 0);
    app.award_kill_rewards(idx, 0, 0, crate::Party::Enemy);
    assert_eq!(
        app.unit_pilot_skill_level(idx, "撃墜数"),
        1,
        "1 撃破で撃墜数 1"
    );
    app.award_kill_rewards(idx, 0, 0, crate::Party::Enemy);
    app.award_kill_rewards(idx, 0, 0, crate::Party::Enemy);
    assert_eq!(
        app.unit_pilot_skill_level(idx, "撃墜数"),
        3,
        "3 撃破で撃墜数 3"
    );
}

/// 撃墜による気力上昇: 撃破者 +4 / 同陣営の他ユニット +1 (`Unit.cs` 準拠)。
#[test]
fn kill_raises_morale_killer_plus4_faction_plus1() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // [0] 撃破者
    place_player_unit(&mut app, "Ally", 4, 6); // [1] 同陣営
    app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        10,
        10,
    )); // [2] 敵 (別陣営、対象外)
    let k0 = app.database().unit_instances[0].morale;
    let a0 = app.database().unit_instances[1].morale;
    let e0 = app.database().unit_instances[2].morale;
    app.award_kill_rewards(0, 0, 0, crate::Party::Enemy);
    assert_eq!(
        app.database().unit_instances[0].morale,
        k0 + 4,
        "撃破者は気力 +4"
    );
    assert_eq!(
        app.database().unit_instances[1].morale,
        a0 + 1,
        "同陣営の他ユニットは気力 +1"
    );
    assert_eq!(
        app.database().unit_instances[2].morale,
        e0,
        "別陣営は変動しない"
    );
}

/// 性格「機械」のパイロットは撃墜による気力上昇の対象外 (撃破者は +3 のみ)。
#[test]
fn kill_morale_skips_mecha_pilots() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    place_player_unit(&mut app, "Ally", 4, 6);
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
        .unwrap()
        .personality = Some("機械".into());
    let k0 = app.database().unit_instances[0].morale;
    let a0 = app.database().unit_instances[1].morale;
    app.award_kill_rewards(0, 0, 0, crate::Party::Enemy);
    assert_eq!(
        app.database().unit_instances[0].morale,
        k0 + 3,
        "機械の撃破者は陣営加算を受けず +3 のみ"
    );
    assert_eq!(
        app.database().unit_instances[1].morale,
        a0,
        "機械の同陣営は気力が動かない"
    );
}

/// 被撃破陣営は性格に応じて気力が変動する (超強気 +2 / 弱気 -1)。
#[test]
fn kill_morale_victim_faction_changes_by_personality() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // [0] 撃破者 (Player)
    push_pilot_with_features(&mut app, "BRAVE", Vec::new());
    push_pilot_with_features(&mut app, "TIMID", Vec::new());
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "BRAVE")
        .unwrap()
        .personality = Some("超強気".into());
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "TIMID")
        .unwrap()
        .personality = Some("弱気".into());
    let brave = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "BRAVE",
        crate::Party::Enemy,
        8,
        8,
    ));
    let timid = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "TIMID",
        crate::Party::Enemy,
        9,
        9,
    ));
    let b0 = app.database().unit_by_uid(&brave).unwrap().morale;
    let t0 = app.database().unit_by_uid(&timid).unwrap().morale;
    // Player[0] が Enemy を撃破 (victim_party = Enemy)。
    app.award_kill_rewards(0, 0, 0, crate::Party::Enemy);
    assert_eq!(
        app.database().unit_by_uid(&brave).unwrap().morale,
        b0 + 2,
        "超強気は味方撃破で気力 +2"
    );
    assert_eq!(
        app.database().unit_by_uid(&timid).unwrap().morale,
        t0 - 1,
        "弱気は味方撃破で気力 -1"
    );
}

/// 攻撃を受けて生存したユニットは気力 +1 (SRC: 損傷による気力上昇)。
#[test]
fn taking_a_hit_and_surviving_raises_morale() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 反撃を受けて生存する側
    let mut ebot = app.database().unit_by_name("Hero").cloned().unwrap();
    ebot.name = "EnemyBot".into();
    ebot.weapons = vec![WeaponData {
        name: "パンチ".into(),
        power: 1, // Hero を撃破しない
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
    let m0 = app.database().unit_by_uid(&hero).unwrap().morale;
    let res = app.try_counterattack(3, 6, (2, 6));
    assert!(res.is_some(), "反撃が成立する");
    assert_eq!(
        app.database().unit_by_uid(&hero).unwrap().morale,
        m0 + 1,
        "攻撃を受けて生存したユニットは気力 +1"
    );
}

/// 損傷時気力増加スキルは、被弾時の基本 +1 に加えてスキルLv分の気力を上乗せする。
#[test]
fn damage_morale_skill_adds_on_top_of_base_hit_gain() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 被弾側 (生存)
    app.database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
        .unwrap()
        .features
        .push(("損傷時気力増加L2".into(), String::new()));
    let mut ebot = app.database().unit_by_name("Hero").cloned().unwrap();
    ebot.name = "EnemyBot".into();
    ebot.weapons = vec![WeaponData {
        name: "パンチ".into(),
        power: 1,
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
    let m0 = app.database().unit_by_uid(&hero).unwrap().morale;
    app.try_counterattack(3, 6, (2, 6));
    assert_eq!(
        app.database().unit_by_uid(&hero).unwrap().morale,
        m0 + 3,
        "被弾 +1 ＋ 損傷時気力増加L2 +2 = +3"
    );
}
