//! かばう (身代わり)のテスト。

use super::*;
use crate::combat::DefenseChoice;

/// みがわり (身代わり, SRC `Unit.cls:14855`): みがわり を持つ防御側が攻撃されると、
/// 指定された身代わりユニットが 1 回だけダメージを肩代わりする (防御側は無傷)。
/// サンプルの自作 SP 生贄→みがわり (`data/include.eve` の 生贄ルーチンが
/// `SpecialPower 相手ユニットＩＤ みがわり 対象ユニットＩＤ` を発行) を検証する。
#[test]
fn migawari_redirects_attack_damage_to_substitute_once() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 3); // 撃破しない低威力 (HP100/装甲10 → dmg<100)
    register_enemy_data(&mut app, "Caster");
    register_enemy_data(&mut app, "Sub");
    let caster = spawn_enemy(&mut app, "Caster", 3, 6); // 保護対象
    let sub = spawn_enemy(&mut app, "Sub", 3, 5); // 身代わり
    app.set_stage_state(crate::stage::StageState::Battle);

    // Sub を Caster の身代わりに (生贄ルーチン相当)。
    let script = crate::data::event::parse("SpecialPower Sub みがわり Caster\n").unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();
    assert!(
        app.database()
            .unit_by_uid(&caster)
            .unwrap()
            .has_condition("みがわり"),
        "Caster に みがわり condition が付与されていない"
    );

    let sub_before = app.database().unit_by_uid(&sub).unwrap().damage;
    let caster_before = app.database().unit_by_uid(&caster).unwrap().damage;

    // Hero が Caster を攻撃 → みがわり が Sub へ肩代わり。
    click_tile(&mut app, 2, 6);
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai);
    click_tile(&mut app, 3, 6);

    let sub_after = app.database().unit_by_uid(&sub).unwrap().damage;
    let caster_after = app.database().unit_by_uid(&caster).unwrap().damage;
    assert!(
        sub_after > sub_before,
        "身代わり Sub がダメージを肩代わりしていない (dmg {sub_before}->{sub_after})"
    );
    assert_eq!(
        caster_after, caster_before,
        "保護対象 Caster が被弾している (身代わりのはず: dmg {caster_before}->{caster_after})"
    );
    assert!(
        !app.database()
            .unit_by_uid(&caster)
            .unwrap()
            .has_condition("みがわり"),
        "みがわり が消費されていない (1 回限りのはず)"
    );
}

/// みがわり は反撃経路でも機能する: みがわり を持つ味方が攻撃して敵に反撃された
/// とき、反撃ダメージは身代わりが肩代わりする (通常攻撃のみの実装からの拡張)。
#[test]
fn migawari_redirects_counterattack_damage_to_substitute() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 保護対象 (反撃を受ける側)
    add_weapon(&mut app, "Hero", 30, 3); // Hero の攻撃 (敵を撃破しない)
    place_player_unit(&mut app, "Sub", 2, 5); // 身代わり
    register_enemy_data(&mut app, "EnemyU");
    let foe = spawn_enemy(&mut app, "EnemyU", 3, 6);
    add_weapon(&mut app, "EnemyU", 30, 3); // 敵の反撃武器 (Hero を撃破しない)
    app.set_stage_state(crate::stage::StageState::Battle);

    let hero = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Hero")
        .map(|u| u.uid.clone())
        .unwrap();
    let sub = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Sub")
        .map(|u| u.uid.clone())
        .unwrap();

    // Sub を Hero の身代わりに。
    let script = crate::data::event::parse("SpecialPower Sub みがわり Hero\n").unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();

    let sub_before = app.database().unit_by_uid(&sub).unwrap().damage;
    let hero_before = app.database().unit_by_uid(&hero).unwrap().damage;
    let _ = foe;

    // Hero が敵を攻撃 → 敵が Hero に反撃 → みがわり が反撃ダメージを Sub へ。
    click_tile(&mut app, 2, 6);
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai);
    click_tile(&mut app, 3, 6);

    let sub_after = app.database().unit_by_uid(&sub).unwrap().damage;
    let hero_after = app.database().unit_by_uid(&hero).unwrap().damage;
    assert!(
        sub_after > sub_before,
        "身代わり Sub が反撃ダメージを肩代わりしていない (dmg {sub_before}->{sub_after})"
    );
    assert_eq!(
        hero_after, hero_before,
        "Hero が反撃で被弾している (みがわりのはず: dmg {hero_before}->{hero_after})"
    );
    assert!(
        !app.database()
            .unit_by_uid(&hero)
            .unwrap()
            .has_condition("みがわり"),
        "みがわり が消費されていない (反撃でも 1 回限り)"
    );
}

/// みがわり の肩代わりダメージは、原典どおり身代わりを対象に計算し直す
/// (`Unit.Attack` の「ダメージを再計算」: `Damage(w, su)`、常に防御扱いで半減)。
/// 装甲の厚い保護対象に向かっていた小さな値ではなく、装甲の薄い身代わりへの値になる。
#[test]
fn migawari_recomputes_damage_against_substitute() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 1500, 3);
    register_enemy_data(&mut app, "Caster");
    register_enemy_data(&mut app, "Sub");
    for (name, armor, hp) in [("Caster", 5000, 100_000), ("Sub", 0, 100_000)] {
        let u = app
            .database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|u| u.name == name)
            .unwrap();
        u.armor = armor;
        u.hp = hp;
    }
    let caster = spawn_enemy(&mut app, "Caster", 3, 6); // 保護対象 (装甲が厚い)
    let sub = spawn_enemy(&mut app, "Sub", 3, 5); // 身代わり (装甲 0)
    let hero = first_player_uid(&app);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    app.set_stage_state(crate::stage::StageState::Battle);
    let script = crate::data::event::parse("SpecialPower Sub みがわり Caster\n").unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();

    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let idx = |app: &App, uid: &str| app.database().idx_by_uid(uid).unwrap();
    let hero_idx = idx(&app, &hero);
    let vs_caster = app
        .forecast_strike(hero_idx, idx(&app, &caster), &weapon)
        .unwrap()
        .damage;
    let vs_sub = app
        .forecast_strike(hero_idx, idx(&app, &sub), &weapon)
        .unwrap()
        .damage;
    assert!(
        vs_sub > vs_caster * 3,
        "前提: 身代わりへの予測 {vs_sub} が保護対象への予測 {vs_caster} より十分大きい"
    );

    click_tile(&mut app, 2, 6);
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai);
    click_tile(&mut app, 3, 6);

    let taken = app.database().unit_by_uid(&sub).unwrap().damage;
    // 防御扱いで半減 (クリティカルなら 1.5 倍してから半減)。
    assert!(
        taken == vs_sub / 2 || taken == vs_sub * 3 / 2 / 2,
        "身代わりの被ダメージ {taken} が身代わり基準の再計算 ({vs_sub} の半分) になっていない"
    );
    assert_eq!(app.database().unit_by_uid(&caster).unwrap().damage, 0);
}

fn hero_attacks_caster(app: &mut App) {
    click_tile(app, 2, 6);
    let ai = attack_item_index(app);
    click_menu_item(app, ai);
    click_tile(app, 3, 6);
}

/// 原典 `Unit.Attack` は みがわり の身代わりを攻撃対象に差し替えてから
/// `CheckParryFeature` を呼ぶ: 切り払うのは身代わりのほうで、切り払えば誰も被弾しない
/// (みがわり は消費される)。
#[test]
fn migawari_substitute_parries_the_attack() {
    let (mut app, caster, sub) = setup_migawari_parry("Sub");
    hero_attacks_caster(&mut app);
    let db = app.database();
    assert_eq!(
        db.unit_by_uid(&sub).unwrap().damage,
        0,
        "身代わりが切り払えていない"
    );
    assert_eq!(
        db.unit_by_uid(&caster).unwrap().damage,
        0,
        "保護対象が被弾した"
    );
    assert!(
        !db.unit_by_uid(&caster).unwrap().has_condition("みがわり"),
        "切り払っても みがわり は消費される"
    );
    assert!(
        app.messages()
            .iter()
            .any(|m| m.contains("Guard は") && m.contains("切り払った")),
        "切り払いの主語が身代わりでない: {:?}",
        app.messages()
    );
}

/// 保護対象が切り払いを持っていても、身代わりが攻撃を受ける以上は保護対象の切り払いは
/// 判定されない (身代わりが被弾する)。
#[test]
fn migawari_protected_unit_does_not_parry() {
    let (mut app, caster, sub) = setup_migawari_parry("Caster");
    hero_attacks_caster(&mut app);
    let db = app.database();
    assert!(
        db.unit_by_uid(&sub).unwrap().damage > 0,
        "身代わりが被弾していない"
    );
    assert_eq!(
        db.unit_by_uid(&caster).unwrap().damage,
        0,
        "保護対象が被弾した"
    );
}

/// `Attack` コマンドの戦闘でも みがわり が働く (原典は `is_event` の判定より前に調べる)。
#[test]
fn migawari_applies_to_attack_command() {
    let (mut app, caster, sub) = setup_migawari_parry("Caster");
    let hero = first_player_uid(&app);
    let script =
        crate::data::event::parse(&format!("Attack {hero} テスト砲 {caster} 無抵抗\n")).unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();
    let db = app.database();
    assert!(
        db.unit_by_uid(&sub).unwrap().damage > 0,
        "身代わりが被弾していない"
    );
    assert_eq!(
        db.unit_by_uid(&caster).unwrap().damage,
        0,
        "保護対象が被弾した"
    );
}

/// かばう (原典 `LookForGuardHelp`): 防御側の隣の味方が、信頼度が `Dice(10)` 以上で、
/// 「かばう(防御側)」の台詞を持ち、受けても倒されなければ代わりに攻撃を受ける。
#[test]
fn ally_with_relation_and_line_protects_defender() {
    let run = |relation: &str| {
        let (mut app, _, sup, foe) =
            setup_pilot_messages("PILOT\nかばう(FOE), 危ない！\n\nFOE\n回避, 遅い！\n");
        app.database_mut()
            .unit_by_uid_mut(&sup)
            .unwrap()
            .conditions
            .retain(|c| c.name != "援護攻撃");
        let buddy = spawn_party(&mut app, "Foe", crate::Party::Enemy, 7, 6);
        app.set_script_var("__rel_PILOT_FOE".to_string(), relation.to_string());
        app.map_cursor = Some((5, 6));
        app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default(),
        );
        let dmg = |uid: &str| app.database().unit_by_uid(uid).unwrap().damage;
        (dmg(&foe), dmg(&buddy), app.messages().to_vec())
    };
    let (foe, buddy, msgs) = run("10");
    assert_eq!(foe, 0, "{msgs:?}");
    assert!(buddy > 0, "{msgs:?}");
    assert!(msgs.iter().any(|m| m == "P「危ない！」"), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.starts_with("かばう: ")), "{msgs:?}");
    // 信頼度が 0 なら Dice(10) を超えられず、かばわない。
    let (foe, buddy, msgs) = run("0");
    assert!(foe > 0 && buddy == 0, "{msgs:?}");
}
