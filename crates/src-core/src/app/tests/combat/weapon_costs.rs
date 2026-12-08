//! 武器の消費と使用可否 (弾数・EN・自爆・充填・クラス)のテスト。

use super::*;
use crate::combat::DefenseChoice;

/// 武器を発射すると EN と残弾を消費する (命中の有無に依らない)。
/// 実戦で生成したユニット (残弾の実行時状態を持たない) でも、有限弾の武器は撃つたびに
/// 減り、弾切れで使えなくなる。旧実装は実行時状態を作らず、弾数が減らなかった。
#[test]
fn limited_ammo_runs_out_without_preseeded_state() {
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
    let mut gunner = app.database().unit_by_name("Hero").cloned().unwrap();
    gunner.name = "Gunner".into();
    gunner.weapons = vec![WeaponData {
        name: "ミサイル".into(),
        power: 1,
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: 2,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: String::new(),
        extras: Vec::new(),
    }];
    app.database_mut().catalog.units.push(gunner);
    let shooter = app.database_mut().register_unit(crate::UnitInstance::new(
        "Gunner",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    for shot in 1..=2 {
        assert!(
            app.try_counterattack(3, 6, (2, 6)).is_some(),
            "{shot} 発目は撃てる"
        );
    }
    let idx = app.database().idx_by_uid(&shooter).unwrap();
    let w = app.database().unit_by_name("Gunner").unwrap().weapons[0].clone();
    assert!(!app.weapon_firable(idx, &w), "2 発で弾切れ");
    assert!(
        app.try_counterattack(3, 6, (2, 6)).is_none(),
        "弾切れで反撃できない"
    );
}

/// `Disable <武器名>` / `Disable <ユニット名> <武器名>` で封印した武器は使えない
/// (原典 `IsWeaponAvailable` の `IsDisabled`)。旧実装は誰も読まないフラグを立てるだけだった。
#[test]
fn disabled_weapon_is_not_firable() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 300, 1);
    let w = app.database().unit_by_name("Hero").unwrap().weapons[0].clone();
    let run = |app: &mut App, src: &str| {
        crate::event_runtime::execute(app, &crate::data::event::parse(src).unwrap()).unwrap();
    };
    assert!(app.weapon_firable(0, &w));
    run(&mut app, &format!("Disable {}\n", w.name));
    assert!(!app.weapon_firable(0, &w), "全ユニット共通の封印");
    run(&mut app, &format!("Enable {}\n", w.name));
    assert!(app.weapon_firable(0, &w));
    run(&mut app, &format!("Disable Hero {}\n", w.name));
    assert!(!app.weapon_firable(0, &w), "ユニット名指定の封印");
}

#[test]
fn firing_a_weapon_consumes_en_and_ammo() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 反撃を受けて生存する側
    let mut gunner = app.database().unit_by_name("Hero").cloned().unwrap();
    gunner.name = "Gunner".into();
    gunner.en = 1000; // EN 切れにならないよう十分に
    gunner.weapons = vec![WeaponData {
        name: "実弾砲".into(),
        power: 1, // Hero を撃破しない
        min_range: 1,
        max_range: 1,
        precision: 0,
        bullet: 3,
        en_consumption: 10,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: String::new(),
        extras: Vec::new(),
    }];
    app.database_mut().catalog.units.push(gunner);
    let shooter = app.database_mut().register_unit(crate::UnitInstance::new(
        "Gunner",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    {
        let u = app.database_mut().unit_by_uid_mut(&shooter).unwrap();
        u.weapons = vec![crate::unit_weapon::UnitWeapon::from_data("実弾砲", 0, 3)];
        u.add_condition(crate::Condition::new("必中", -1));
    }
    // shooter (3,6) が Hero (2,6) を反撃 → 実弾砲を発射。
    app.try_counterattack(3, 6, (2, 6));
    let u = app.database().unit_by_uid(&shooter).unwrap();
    assert_eq!(u.en_consumed, 10, "発射で EN を 10 消費");
    assert_eq!(u.weapons[0].bullet_remaining, 2, "発射で残弾 3→2");
}

/// 残弾 0 の武器は自動選択 (反撃 / 援護 / AI) で選ばれず、発射されない。
#[test]
fn empty_weapon_is_not_auto_selected() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let mut gunner = app.database().unit_by_name("Hero").cloned().unwrap();
    gunner.name = "Gunner".into();
    gunner.weapons = vec![WeaponData {
        name: "空砲".into(),
        power: 50,
        min_range: 1,
        max_range: 1,
        precision: 100,
        bullet: 1,
        en_consumption: 0,
        necessary_morale: 0,
        adaption: "AAAA".into(),
        critical: 0,
        class: String::new(),
        extras: Vec::new(),
    }];
    app.database_mut().catalog.units.push(gunner);
    let shooter = app.database_mut().register_unit(crate::UnitInstance::new(
        "Gunner",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    // 残弾 0 の UnitWeapon を attach (空)。
    {
        let u = app.database_mut().unit_by_uid_mut(&shooter).unwrap();
        u.weapons = vec![crate::unit_weapon::UnitWeapon::from_data("空砲", 0, 0)];
    }
    // 唯一の武器が残弾 0 → 反撃不成立。
    let res = app.try_counterattack(3, 6, (2, 6));
    assert!(res.is_none(), "残弾 0 の武器は自動選択されず反撃しない");
}

/// Hero に属性 `class` の武器 Burst (武器番号 2) を足す。
fn hero_weapon(app: &mut App, class: &str, en: i32) -> crate::data::unit::WeaponData {
    let w = weapon_with_class(class, en);
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Hero")
        .unwrap()
        .weapons
        .push(w.clone());
    w
}

fn weapon_with_class(class: &str, en: i32) -> crate::data::unit::WeaponData {
    crate::data::unit::WeaponData {
        name: "Burst".to_string(),
        power: 100,
        min_range: 1,
        max_range: 1,
        precision: 100,
        bullet: -1,
        en_consumption: en,
        necessary_morale: 0,
        adaption: String::new(),
        critical: 0,
        class: class.to_string(),
        extras: Vec::new(),
    }
}

/// 原典 `UseWeapon`: 消 (消耗)・気 (気力)・失 (ＨＰ)・尽 (EN を使い切る) は撃った本人に効く。
/// 属性は区切りなしで並ぶ。消耗したユニットは次のターンまで行動できない。
#[test]
fn weapon_use_pays_self_costs() {
    let (mut app, hero, _, _) = setup_support_attack(1000, 1_000_000, 0);
    hero_weapon(&mut app, "格消気L2失L1尽", 10);
    let idx = app.database().idx_by_uid(&hero).unwrap();
    let max_en = app
        .database()
        .effective_max_en(&app.database().unit_instances[idx]);
    let morale = app.database().unit_instances[idx].morale;
    app.selected_weapon_idx = 2;
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let u = app.database().unit_by_uid(&hero).unwrap();
    assert!(u.has_condition("消耗"));
    assert!(u.attack_disabled());
    assert_eq!(u.morale, morale - 10);
    assert_eq!(u.damage, 100, "最大ＨＰの 10%");
    assert_eq!(u.en_consumed, max_en);
}

/// 自爆攻撃 (自) を使ったユニットは攻撃の後で壊れ、反撃を受けない。
#[test]
fn self_destruct_weapon_destroys_attacker() {
    let (mut app, hero, _, foe) = setup_support_attack(1000, 1_000_000, 50);
    hero_weapon(&mut app, "格自", 0);
    app.selected_weapon_idx = 2;
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    assert!(app.database().unit_by_uid(&hero).is_none());
    assert!(app.database().unit_by_uid(&foe).unwrap().damage > 0);
    let msgs = app.messages().to_vec();
    assert!(!msgs.iter().any(|m| m.contains("反撃")), "{msgs:?}");
}

/// 自動チャージ (ＡL2) の武器は使うと 2 ターン「<武器名>充填中」になって使えない。
#[test]
fn auto_charge_weapon_waits_turns() {
    let (mut app, hero, _, _) = setup_support_attack(1000, 1_000_000, 0);
    let burst = hero_weapon(&mut app, "格ＡL2", 0);
    let idx = app.database().idx_by_uid(&hero).unwrap();
    assert!(app.weapon_firable(idx, &burst));
    app.selected_weapon_idx = 2;
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let idx = app.database().idx_by_uid(&hero).unwrap();
    let u = &app.database().unit_instances[idx];
    assert!(u
        .conditions
        .iter()
        .any(|c| c.name == "Burst充填中" && c.lifetime == 2));
    assert!(!app.weapon_firable(idx, &burst));
}

/// 原典 `IsWeaponAvailable`: 霊力・属性使用不能・使用禁止・瀕死時限定・沈黙。
#[test]
fn weapon_availability_follows_class_and_state() {
    let (mut app, hero, _, _) = setup_support_attack(1000, 1_000_000, 0);
    let idx = app.database().idx_by_uid(&hero).unwrap();
    let ok = |app: &App, class: &str| app.weapon_firable(idx, &weapon_with_class(class, 0));
    // 霊力消費攻撃は霊力が 5×レベル 要る。
    app.database_mut().unit_instances[idx].plana = 9;
    assert!(!ok(&app, "射霊L2"));
    app.database_mut().unit_instances[idx].plana = 10;
    assert!(ok(&app, "射霊L2"));
    let add = |app: &mut App, name: &str| {
        app.database_mut().unit_instances[idx].add_condition(crate::Condition::new(name, 3));
    };
    add(&mut app, "霊力使用不能");
    assert!(!ok(&app, "射霊L2"));
    // 剋 で封じられた属性。
    add(&mut app, "火属性使用不能");
    assert!(!ok(&app, "射火"));
    assert!(ok(&app, "射"));
    // 使用禁止。
    assert!(!ok(&app, "射禁"));
    // 瀕死 (ＨＰが最大の 1/4 以下) のときだけ。
    assert!(!ok(&app, "格瀕"));
    app.database_mut().unit_instances[idx].damage = 750;
    assert!(ok(&app, "格瀕"));
    // 沈黙すると 術・音 が使えない。
    add(&mut app, "沈黙");
    assert!(!ok(&app, "術"));
    assert!(!ok(&app, "射音"));
    assert!(ok(&app, "射"));
}

/// 原典 `WeaponENConsumption`: 特殊能力「ＥＮ消費減少Lv*」で 10%/Lv 減る。
#[test]
fn en_saving_feature_reduces_weapon_cost() {
    let (mut app, hero, _, _) = setup_support_attack(1000, 1_000_000, 0);
    let idx = app.database().idx_by_uid(&hero).unwrap();
    let w = weapon_with_class("射", 10);
    assert_eq!(app.weapon_en_cost(idx, &w), 10);
    app.database_mut().unit_instances[idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("ＥＮ消費減少Lv2", ""));
    assert_eq!(app.weapon_en_cost(idx, &w), 8);
}
