//! 戦闘 (命中・ダメージ・クリティカル・防御特性・援護・反撃・撃破報酬・戦闘アニメ) のテスト。
//! 話題ごとに子モジュールへ分けている。

use super::*;

mod animation;
mod combination;
mod defense;
mod hit_and_crit;
mod messages;
mod rewards;
mod sequence;
mod substitute;
mod support;
mod weapon_costs;
mod weapon_effects;

/// Hero (5,6) が Foe (6,6) を攻撃し、Sup (5,7) が援護攻撃できる盤面。全員 必中。
/// `foe_weapon` は Foe の反撃武器の攻撃力 (0 なら反撃しない)。戻り値は (app, hero, sup, foe)。
fn setup_support_attack(
    hero_hp: i64,
    foe_hp: i64,
    foe_weapon: i64,
) -> (App, String, String, String) {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    place_player_unit(&mut app, "Sup", 5, 7);
    add_weapon(&mut app, "Hero", 100, 1);
    add_weapon(&mut app, "Sup", 100, 2);
    register_enemy_data(&mut app, "Foe");
    if foe_weapon > 0 {
        add_weapon(&mut app, "Foe", foe_weapon, 1);
    }
    for (name, hp) in [("Hero", hero_hp), ("Foe", foe_hp)] {
        app.database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|u| u.name == name)
            .unwrap()
            .hp = hp;
    }
    let foe = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    let hero = first_player_uid(&app);
    let sup = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Sup")
        .unwrap()
        .uid
        .clone();
    for uid in [&hero, &sup, &foe] {
        app.database_mut()
            .unit_by_uid_mut(uid)
            .unwrap()
            .add_condition(crate::Condition::new("必中", -1));
    }
    app.database_mut()
        .unit_by_uid_mut(&sup)
        .unwrap()
        .add_condition(crate::Condition::new("援護攻撃", -1));
    app.set_stage_state(crate::stage::StageState::Battle);
    (app, hero, sup, foe)
}

/// みがわり と切り払いの組み立て: Hero が格闘武器 (必中) で Caster を攻撃し、Sub
/// (パイロット Guard) が Caster の身代わり。`parrier` に渡したユニットだけが
/// 切り払い + 見切り (必ず切り払う) を持つ。
fn setup_migawari_parry(parrier: &str) -> (App, String, String) {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 1);
    if let Some(w) = app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Hero")
        .and_then(|u| u.weapons.last_mut())
    {
        w.class = "武".into();
    }
    register_enemy_data(&mut app, "Caster");
    register_enemy_data(&mut app, "Sub");
    {
        let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
        p.name = "Guard".into();
        p.nickname = "Guard".into();
        p.features = vec![("切り払いLv1".into(), String::new())];
        app.database_mut().catalog.pilots.push(p);
        let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
        p.name = "Ward".into();
        p.nickname = "Ward".into();
        p.features = vec![("切り払いLv1".into(), String::new())];
        app.database_mut().catalog.pilots.push(p);
    }
    let (caster_pilot, sub_pilot) = if parrier == "Sub" {
        ("PILOT", "Guard")
    } else {
        ("Ward", "PILOT")
    };
    let caster = app.database_mut().register_unit(crate::UnitInstance::new(
        "Caster",
        caster_pilot,
        crate::Party::Enemy,
        3,
        6,
    ));
    let sub = app.database_mut().register_unit(crate::UnitInstance::new(
        "Sub",
        sub_pilot,
        crate::Party::Enemy,
        3,
        5,
    ));
    let parrier_uid = if parrier == "Sub" { &sub } else { &caster };
    app.database_mut()
        .unit_by_uid_mut(parrier_uid)
        .unwrap()
        .add_condition(crate::Condition::new("見切り", -1));
    let hero = first_player_uid(&app);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    app.set_stage_state(crate::stage::StageState::Battle);
    let script = crate::data::event::parse("SpecialPower Sub みがわり Caster\n").unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();
    assert!(
        app.database()
            .unit_by_uid(&caster)
            .unwrap()
            .has_condition("みがわり"),
        "前提: Caster に みがわり が掛かっている"
    );
    (app, caster, sub)
}

/// 合体技の試験用: Hero が射程 1 の合体技 `Combo` (消費 EN 10) を持ち、パートナーは Sup
/// (パイロット BUDDY)。Sup は目標 Foe (6,6) の斜め (5,7) にいる。
fn setup_combination(
    feature: &str,
) -> (App, String, String, String, crate::data::unit::WeaponData) {
    let (mut app, hero, sup, foe) = setup_support_attack(1_000_000, 1_000_000, 0);
    let combo = crate::data::unit::WeaponData {
        name: "Combo".to_string(),
        power: 500,
        min_range: 1,
        max_range: 1,
        precision: 100,
        bullet: -1,
        en_consumption: 10,
        necessary_morale: 0,
        adaption: String::new(),
        critical: 0,
        class: "合".to_string(),
        extras: Vec::new(),
    };
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Hero")
        .unwrap()
        .weapons
        .push(combo.clone());
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .active_features
        .push(crate::feature::ActiveFeature::new(feature, "Combo Sup"));
    push_pilot_with_features(&mut app, "BUDDY", Vec::new());
    app.database_mut().unit_by_uid_mut(&sup).unwrap().pilot_name = "BUDDY".into();
    (app, hero, sup, foe, combo)
}

/// `setup_support_attack` の敵のパイロットを `FOE` (愛称 FOE) に替え、`pilot_message.txt`
/// を取り込む。
fn setup_pilot_messages(text: &str) -> (App, String, String, String) {
    let (mut app, hero, sup, foe) = setup_support_attack(1_000_000, 1_000_000, 3000);
    push_pilot_with_features(&mut app, "FOE", Vec::new());
    app.database_mut().unit_by_uid_mut(&foe).unwrap().pilot_name = "FOE".into();
    let ingest = crate::scenario::ingest_data_file(&mut app, "Data/pilot_message.txt", text)
        .expect("pilot_message.txt はデータファイル");
    assert_eq!(ingest.count, 2);
    (app, hero, sup, foe)
}
