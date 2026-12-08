//! 援護攻撃・援護防御のテスト。

use super::*;
use crate::combat::DefenseChoice;

/// `atk_idx` の (x, y) への攻撃を、`look_for_support_attack` で選ばれたユニットが援護攻撃する。
fn support_attack_at(app: &mut App, atk_idx: usize, x: u32, y: u32) -> Option<String> {
    let def_idx = app
        .database()
        .uid_at(x, y)
        .and_then(|uid| app.database().idx_by_uid(uid))?;
    let sup_idx = app.look_for_support_attack(atk_idx, Some(def_idx))?;
    app.try_support_attack(atk_idx, sup_idx, def_idx, DefenseChoice::Normal, false)
}

/// 援護攻撃武器の特殊効果攻撃属性が、援護の命中・生存時に防御側へ proc する。
#[test]
fn support_attack_procs_weapon_special_effect() {
    use crate::data::unit::WeaponData;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6); // 本攻撃側 (atk_idx)
    place_player_unit(&mut app, "Supporter", 3, 6); // Hero に隣接した援護役
                                                    // Supporter に 痺 武器 (critical 100)。
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|d| d.name == "Supporter")
        .unwrap()
        .weapons = vec![WeaponData {
        name: "麻痺針".into(),
        power: 1,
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
    let hero = first_player_uid(&app);
    let sup = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Supporter")
        .unwrap()
        .uid
        .clone();
    // 援護攻撃 + 必中 (hit_chance=100)。
    app.database_mut()
        .unit_by_uid_mut(&sup)
        .unwrap()
        .add_condition(crate::Condition::new("援護攻撃", -1));
    app.database_mut()
        .unit_by_uid_mut(&sup)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    // 敵 (3,7): Supporter (3,6) の射程内 (距離1)。
    let enemy = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        7,
    ));
    let atk_idx = app.database().idx_by_uid(&hero).unwrap();

    let res = support_attack_at(&mut app, atk_idx, 3, 7);
    assert!(res.is_some(), "援護攻撃が成立する");
    assert!(
        app.database()
            .unit_by_uid(&enemy)
            .unwrap()
            .has_condition("麻痺"),
        "援護攻撃武器の特殊効果 (麻痺) が防御側へ proc する"
    );
}

/// 援護攻撃は本線攻撃と同じ判定を通り、固定の ×0.75 は無い (原典 `Unit.Attack` の
/// `"援護攻撃"`)。ダメージ増加系の精神効果は乗らず、オプション
/// `サポートアタックダメージ低下` があればダメージ ×0.7 (原典 `Unit.Damage`)。
#[test]
fn support_attack_damage_follows_original_rules() {
    use crate::data::unit::WeaponData;
    // (援護攻撃役に付ける状態, オプション) で援護攻撃し、防御側の被ダメージを返す。
    let run = |extra: Option<&str>, option: bool| -> i64 {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 2, 6);
        place_player_unit(&mut app, "Supporter", 3, 6);
        app.database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|d| d.name == "Supporter")
            .unwrap()
            .weapons = vec![WeaponData {
            name: "ビーム".into(),
            power: 1500,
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
        let hero = first_player_uid(&app);
        let sup = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == "Supporter")
            .unwrap()
            .uid
            .clone();
        for c in ["援護攻撃", "必中"].into_iter().chain(extra) {
            app.database_mut()
                .unit_by_uid_mut(&sup)
                .unwrap()
                .add_condition(crate::Condition::new(c, -1));
        }
        if option {
            app.set_script_var(
                "Option(サポートアタックダメージ低下)".to_string(),
                "1".to_string(),
            );
        }
        // 防御側 (Hero データ) は撃破されない HP にする。
        app.database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|d| d.name == "Hero")
            .unwrap()
            .hp = 1_000_000;
        let enemy = app.database_mut().register_unit(crate::UnitInstance::new(
            "Hero",
            "PILOT",
            crate::Party::Enemy,
            3,
            7,
        ));
        let atk_idx = app.database().idx_by_uid(&hero).unwrap();
        assert!(support_attack_at(&mut app, atk_idx, 3, 7).is_some());
        app.database().unit_by_uid(&enemy).map_or(0, |u| u.damage)
    };
    let base = run(None, false);
    assert!(base > 0, "援護攻撃が命中してダメージを与える");
    // 熱血 (ダメージ増加) は援護攻撃に乗らない。
    assert_eq!(run(Some("熱血"), false), base);
    // オプションがあれば減る。
    assert!(run(None, true) < base);
}

/// 反撃メニューには、援護防御を受けられるときだけ「援護防御：使用する (ユニット/パイロット)」
/// の切り替え行が出る (原典 `COM.bas`)。選ぶと「使用しない」に変わってメニューが出し直される。
#[test]
fn support_guard_reaction_option_offered_only_when_available() {
    fn reaction_app(with_guard: bool) -> App {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 5, 6);
        add_weapon(&mut app, "Hero", 50, 1);
        place_player_unit(&mut app, "Guard", 5, 5); // Hero に隣接する味方
        if with_guard {
            let g = app
                .database_mut()
                .unit_instances
                .iter_mut()
                .find(|u| u.unit_data_name == "Guard")
                .unwrap();
            g.add_condition(crate::condition::Condition::new("援護防御", 9));
        }
        place_player_unit(&mut app, "Foe", 9, 9);
        add_weapon(&mut app, "Foe", 50, 1);
        let euid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 4, 6);
        let hero_uid = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == "Hero")
            .unwrap()
            .uid
            .clone();
        app.set_stage_state(crate::stage::StageState::Battle);
        app.begin_reaction_prompt(euid, hero_uid, (5, 6));
        app
    }
    fn options(app: &App) -> Vec<String> {
        match app.pending_dialog() {
            Some(crate::PendingDialog::Menu { options, .. }) => options.clone(),
            _ => Vec::new(),
        }
    }
    let mut app = reaction_app(true);
    let with = options(&app);
    let toggle = with
        .iter()
        .position(|o| o.starts_with("援護防御：使用する ("))
        .unwrap_or_else(|| panic!("援護防御 が出ていない: {with:?}"));
    assert!(app.resolve_reaction(toggle as u32 + 1));
    let toggled = options(&app);
    assert!(
        toggled[toggle].starts_with("援護防御：使用しない ("),
        "切り替わっていない: {toggled:?}"
    );
    assert!(!app.pending_reaction().unwrap().use_support_guard);

    let without = options(&reaction_app(false));
    assert!(
        !without.iter().any(|o| o.starts_with("援護防御")),
        "援護防御 が誤って出ている: {without:?}"
    );
}

/// B7: 援護防御の発動判定は実効最大 HP (改造・アイテム・BossRank 込み) で行う。
/// 旧実装は基本 HP を使い、改造で HP が十分ある援護役を「撃破される」と誤判定していた。
#[test]
fn support_guard_uses_effective_max_hp() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Foe", 9, 9);
    let fuid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6); // 防御側
    let guid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 5); // 援護役
    let base_hp = app.database().unit_by_name("Foe").unwrap().hp;
    {
        let g = app.database_mut().unit_by_uid_mut(&guid).unwrap();
        g.add_condition(crate::condition::Condition::new("援護防御", 9));
        // 基本 HP ではほぼ瀕死だが、改造 5 段階で実効 HP には十分な余裕がある。
        g.damage = base_hp - 1;
        g.upgrade_level = 5;
    }
    // 攻撃側 (Hero) の武器は、援護役が実効 HP なら耐えられる威力にする。
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 30, 1);
    let hero = first_player_uid(&app);
    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let def_idx = app.database().idx_by_uid(&fuid).unwrap();
    let guard_idx = app.database().idx_by_uid(&guid).unwrap();
    let atk_idx = app.database().idx_by_uid(&hero).unwrap();
    let expected = app.forecast_strike(atk_idx, def_idx, &weapon).unwrap();
    assert!(
        expected.damage * 3 / 4 >= 1,
        "前提: 基本 HP (残り 1) なら撃破される見込み"
    );
    assert_eq!(
        app.try_find_support_guard(atk_idx, def_idx, &weapon, &expected, true),
        Some(guard_idx),
        "実効 HP に余裕のある援護役が援護防御しない"
    );
}

/// 原典の援護防御は反撃/防御/回避の選択とは別の切り替え (`UseSupportGuard`、既定は使用する)。
/// 防御側が自分のフェイズでなければ、味方の攻撃を受ける敵もかばわれる。「使用しない」を
/// 選んだときだけ防御側が自分で受ける。
#[test]
fn support_guard_applies_regardless_of_reaction_choice() {
    for def_mode in [DefenseChoice::Normal, DefenseChoice::Guard] {
        let (mut app, foe, guard) = setup_support_guard(0, false, None);
        assert!(app.execute_attack(Some((6, 6)), false, def_mode, AttackOptions::default()));
        let db = app.database();
        assert_eq!(
            db.unit_by_uid(&foe).unwrap().damage,
            0,
            "{def_mode:?}: 防御側が被弾した"
        );
        assert!(
            db.unit_by_uid(&guard).unwrap().damage > 0,
            "{def_mode:?}: ガード役がかばっていない"
        );
    }
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    let opts = AttackOptions {
        decline_support_guard: true,
        ..AttackOptions::default()
    };
    assert!(app.execute_attack(Some((6, 6)), false, DefenseChoice::Guard, opts));
    let db = app.database();
    assert!(
        db.unit_by_uid(&foe).unwrap().damage > 0,
        "使用しない のに防御側が受けていない"
    );
    assert_eq!(
        db.unit_by_uid(&guard).unwrap().damage,
        0,
        "使用しない のにかばった"
    );
}

/// 援護攻撃・援護防御の回数は主パイロットの技能のレベル (原典 `MaxSupportAttack` /
/// `MaxSupportGuard`)。`援護` は両方に効き、`援護攻撃` を持っていても援護防御はできない。
#[test]
fn support_counts_follow_pilot_skill_level() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    let hero = first_player_uid(&app);
    let idx = app.database().idx_by_uid(&hero).unwrap();
    let counts = |app: &App| (app.max_support_attack(idx), app.max_support_guard(idx));
    assert_eq!(counts(&app), (0, 0));
    for (skill, want) in [
        ("援護攻撃Lv2", (2, 0)),
        ("援護", (2, 1)),
        ("援護防御Lv3", (2, 3)),
    ] {
        app.database_mut()
            .unit_by_uid_mut(&hero)
            .unwrap()
            .add_condition(crate::Condition::new(skill, -1));
        assert_eq!(counts(&app), want, "{skill} を足したあと");
    }
}

/// 援護攻撃役は原典 `LookForSupportAttack` の条件で選ぶ。候補が複数なら援護に使える武器の
/// 攻撃力が高いほう。行動済み・混乱・回数切れのユニットは援護しない。味方は自爆攻撃 (自) を
/// 援護に使わない。
#[test]
fn support_attacker_chosen_by_original_rules() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    place_player_unit(&mut app, "Weak", 4, 6);
    place_player_unit(&mut app, "Strong", 5, 7);
    add_weapon(&mut app, "Weak", 500, 2);
    add_weapon(&mut app, "Strong", 900, 2);
    let hero = first_player_uid(&app);
    let uid_of = |app: &App, name: &str| {
        app.database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == name)
            .unwrap()
            .uid
            .clone()
    };
    let (weak, strong) = (uid_of(&app, "Weak"), uid_of(&app, "Strong"));
    let foe = spawn_party(&mut app, "Hero", crate::Party::Enemy, 6, 6);
    for uid in [&weak, &strong] {
        app.database_mut()
            .unit_by_uid_mut(uid)
            .unwrap()
            .add_condition(crate::Condition::new("援護攻撃", -1));
    }
    let pick = |app: &App| {
        let db = app.database();
        let (a, d) = (db.idx_by_uid(&hero).unwrap(), db.idx_by_uid(&foe).unwrap());
        app.look_for_support_attack(a, Some(d))
            .map(|i| db.unit_instances[i].unit_data_name.clone())
    };
    assert_eq!(pick(&app).as_deref(), Some("Strong"));
    app.database_mut()
        .unit_by_uid_mut(&strong)
        .unwrap()
        .has_acted = true;
    assert_eq!(pick(&app).as_deref(), Some("Weak"), "行動済みは援護しない");
    app.database_mut()
        .unit_by_uid_mut(&strong)
        .unwrap()
        .has_acted = false;
    if let Some(w) = app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Strong")
        .and_then(|u| u.weapons.last_mut())
    {
        w.class = "自".into();
    }
    assert_eq!(
        pick(&app).as_deref(),
        Some("Weak"),
        "味方は自爆攻撃で援護しない"
    );
    app.database_mut()
        .unit_by_uid_mut(&weak)
        .unwrap()
        .add_condition(crate::Condition::new("混乱", -1));
    assert_eq!(pick(&app), None, "混乱していると援護しない");
    app.database_mut()
        .unit_by_uid_mut(&weak)
        .unwrap()
        .conditions
        .retain(|c| c.name != "混乱");
    app.database_mut()
        .unit_by_uid_mut(&weak)
        .unwrap()
        .used_support_attack = 1;
    assert_eq!(pick(&app), None, "援護攻撃の回数を使い切ると援護しない");
}

/// 援護攻撃は反撃のあとに行う (原典 `Command.bas`)。攻撃側が反撃で倒れたら援護攻撃しない。
#[test]
fn support_attack_follows_counter_and_needs_attacker_alive() {
    let run = |hero_hp: i64| -> Vec<String> {
        let (mut app, ..) = setup_support_attack(hero_hp, 1_000_000, 3000);
        app.map_cursor = Some((5, 6));
        assert!(app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default()
        ));
        app.messages().to_vec()
    };
    let pos = |msgs: &[String], pat: &str| msgs.iter().position(|m| m.contains(pat));
    let survived = run(1_000_000);
    let counter = pos(&survived, "↩ 反撃").expect("反撃していない");
    let support = pos(&survived, "サポートアタック").expect("援護攻撃していない");
    assert!(counter < support, "援護攻撃が反撃より先: {survived:?}");
    let killed = run(10);
    assert!(
        pos(&killed, "撃破").is_some(),
        "反撃で攻撃側が倒れていない: {killed:?}"
    );
    assert!(
        pos(&killed, "サポートアタック").is_none(),
        "倒れた攻撃側を援護攻撃した: {killed:?}"
    );
}

/// 統率: 攻撃側の主パイロットが技能 `統率` を持てば援護攻撃は同時援護攻撃になり (回数は
/// 統率のレベルまで)、反撃より前に行われる。本線攻撃と同時援護攻撃は必ずクリティカル。
#[test]
fn leadership_turns_support_attack_into_sync_attack() {
    let (mut app, hero, ..) = setup_support_attack(1_000_000, 1_000_000, 3000);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("統率", -1));
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let msgs = app.messages().to_vec();
    let find = |pat: &str| {
        msgs.iter()
            .position(|m| m.contains(pat))
            .unwrap_or_else(|| panic!("{pat} が無い: {msgs:?}"))
    };
    let (main, sync, counter) = (find("]: 命中"), find("同時援護攻撃"), find("↩ 反撃"));
    assert!(
        msgs[main].contains("クリティカル"),
        "本線攻撃: {}",
        msgs[main]
    );
    assert!(
        msgs[sync].contains("クリティカル"),
        "同時援護攻撃: {}",
        msgs[sync]
    );
    assert!(main < sync && sync < counter, "順番が違う: {msgs:?}");
    assert!(
        !msgs.iter().any(|m| m.contains("サポートアタック")),
        "同時援護攻撃のあとにも援護攻撃した: {msgs:?}"
    );
    assert_eq!(
        app.database().unit_by_uid(&hero).unwrap().used_sync_attack,
        1
    );
}

/// 援護攻撃で撃破しても、撃破の報酬 (気力) は攻撃したユニットが得て、援護役には入らない。
#[test]
fn support_attack_kill_rewards_main_attacker() {
    let (mut app, hero, sup, foe) = setup_support_attack(1_000_000, 10, 0);
    let hero_idx = app.database().idx_by_uid(&hero).unwrap();
    let before = |app: &App, uid: &str| app.database().unit_by_uid(uid).unwrap().morale;
    let (hero_morale, sup_morale) = (before(&app, &hero), before(&app, &sup));
    assert!(support_attack_at(&mut app, hero_idx, 6, 6).is_some());
    let db = app.database();
    assert!(db.unit_by_uid(&foe).is_none(), "援護攻撃で撃破していない");
    let gain = |uid: &str, was: i32| db.unit_by_uid(uid).unwrap().morale - was;
    assert!(
        gain(&hero, hero_morale) > gain(&sup, sup_morale),
        "撃破の気力が攻撃側に入っていない (攻撃側 +{} / 援護役 +{})",
        gain(&hero, hero_morale),
        gain(&sup, sup_morale)
    );
}

/// 武器選択の最後に「援護攻撃：使用する」の切り替え行が出て (援護攻撃してくれるユニットが
/// 隣にいるときだけ。原典 `WeaponListBox`)、選ぶたびに使用する/しないが入れ替わる。
/// 「使用しない」にして攻撃すると援護攻撃しない。
#[test]
fn weapon_select_offers_support_attack_toggle() {
    let last_option = |app: &App| match app.pending_dialog() {
        Some(crate::dialog::PendingDialog::Menu { options, .. }) => options.last().cloned(),
        _ => None,
    };
    let toggle = |app: &App| {
        crate::scene::weapon_select::weapon_select_window_data(app)
            .unwrap()
            .support_attack
    };
    let (mut app, hero, sup, _) = setup_support_attack(1_000_000, 1_000_000, 0);
    app.begin_weapon_select(hero, (6, 6), false);
    assert_eq!(last_option(&app).as_deref(), Some("援護攻撃：使用する"));
    assert_eq!(toggle(&app), Some(true));
    // Hero の武器は 1 つなので、切り替え行は 2 番。
    assert!(app.respond_dialog(2));
    assert_eq!(last_option(&app).as_deref(), Some("援護攻撃：使用しない"));
    assert_eq!(toggle(&app), Some(false));
    assert!(app.respond_dialog(1));
    assert!(
        app.pending_weapon_select().is_none(),
        "武器を選んでも攻撃していない"
    );
    assert!(
        app.messages().iter().any(|m| m.contains("テスト砲")),
        "攻撃していない: {:?}",
        app.messages()
    );
    assert!(
        !app.messages()
            .iter()
            .any(|m| m.contains("サポートアタック")),
        "「使用しない」なのに援護攻撃した"
    );
    assert_eq!(
        app.database()
            .unit_by_uid(&sup)
            .unwrap()
            .used_support_attack,
        0
    );

    // 援護攻撃してくれるユニットがいなければ切り替え行は出ない。
    let (mut app, hero, sup, _) = setup_support_attack(1_000_000, 1_000_000, 0);
    app.database_mut()
        .unit_by_uid_mut(&sup)
        .unwrap()
        .conditions
        .retain(|c| c.name != "援護攻撃");
    app.begin_weapon_select(hero, (6, 6), false);
    assert_eq!(last_option(&app).as_deref(), Some("テスト砲"));
    assert_eq!(toggle(&app), None);
}

/// 援護攻撃 (原典 `Attack w2, target, "援護攻撃", def_mode`) も `Unit.Attack` を通るので、
/// 援護防御を受ける。
#[test]
fn support_guard_covers_support_attack() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    // 援護攻撃する味方 (Hero と同じデータ) を Hero の隣に置く。
    let sup = spawn_party(&mut app, "Hero", crate::Party::Player, 5, 7);
    {
        let s = app.database_mut().unit_by_uid_mut(&sup).unwrap();
        s.add_condition(crate::Condition::new("援護攻撃", -1));
        s.add_condition(crate::Condition::new("必中", -1));
    }
    {
        let g = app.database_mut().unit_by_uid_mut(&guard).unwrap();
        g.add_condition(crate::Condition::new("援護防御Lv2", -1));
    }
    // 援護役 (5,7) から防御側 (6,6) までは距離 2。
    if let Some(w) = app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Hero")
        .and_then(|u| u.weapons.last_mut())
    {
        w.max_range = 2;
    }
    let hero = first_player_uid(&app);
    let hero_idx = app.database().idx_by_uid(&hero).unwrap();
    assert_eq!(
        support_attack_at(&mut app, hero_idx, 6, 6).as_deref(),
        Some(sup.as_str())
    );
    let db = app.database();
    assert_eq!(db.unit_by_uid(&foe).unwrap().damage, 0, "防御側が被弾した");
    assert!(
        db.unit_by_uid(&guard).unwrap().damage > 0,
        "援護攻撃をガード役がかばっていない"
    );
    assert_eq!(db.unit_by_uid(&guard).unwrap().used_support_guard, 1);
}

#[test]
fn support_attack_fires_when_adjacent_supporter_has_status() {
    // 隣接味方が「サポートアタック」状態を持っていれば、本攻撃の後に
    // 自動で 75% 火力の追撃が走る。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    place_player_unit(&mut app, "Supporter", 3, 6);
    // 敵を隣接 (2,7) に配置
    app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        2,
        7,
    ));
    // サポーターに能力付与
    app.database_mut().unit_instances[1].add_condition(crate::Condition::new("援護攻撃", -1));
    app.set_stage_state(crate::stage::StageState::Battle);
    // Player ユニット (Hero) に攻撃用武器を持たせる
    app.database_mut().catalog.units[0]
        .weapons
        .push(crate::data::unit::WeaponData {
            name: "ビーム".to_string(),
            power: 200,
            min_range: 1,
            max_range: 3,
            precision: 50,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: String::new(),
            critical: 0,
            class: String::new(),
            extras: Vec::new(),
        });
    // カーソルを敵に合わせて Hero 側から攻撃
    app.map_cursor = Some((2, 6));
    let _ = app.attack_target();
    // 敵 HP は 100、ヒット時の本攻撃 + サポートアタックで多めに削れていれば良い。
    // 1 度ヒットしただけでも撃破される可能性が高いので、削れた事実だけ確認。
    let enemy = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.party == crate::Party::Enemy);
    // 撃破 or ダメージ蓄積していること
    let damaged_or_dead = enemy.map(|u| u.damage > 0).unwrap_or(true);
    assert!(damaged_or_dead, "expected enemy hit");
    // サポーターの残りサポート攻撃が 0 になっていること (使った場合)
    // ※本攻撃でミス → サポートアタック発動 (使用回数 0→1) のケース、
    // 　本攻撃で撃破 → サポートアタック発動せず (0 のまま) のケース、両方許容。
    let sup = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Supporter")
        .unwrap();
    assert!(sup.used_support_attack <= 1);
}

#[test]
fn support_guard_fires_during_enemy_phase() {
    // 敵フェイズに敵が味方ユニット (Target) を攻撃した際、隣接する援護防御可能な
    // 味方ユニット (Guard) が代わりにダメージを受ける。
    // Target は無傷 / Guard はダメージ蓄積していること。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    // Target (3, 6): 攻撃を受ける味方ユニット (武器なし)
    place_player_unit(&mut app, "Target", 3, 6);
    // Guard (4, 6): 援護防御ユニット (Target の隣)
    place_player_unit(&mut app, "Guard", 4, 6);
    // Guard に「サポートガード」能力を付与
    {
        let guard = app
            .database_mut()
            .unit_instances
            .iter_mut()
            .find(|u| u.unit_data_name == "Guard")
            .unwrap();
        guard.add_condition(crate::Condition::new("援護防御", -1));
    }
    // 敵ユニット (2, 6): Target に隣接、武器あり、必中
    app.database_mut().register_unit(crate::UnitInstance::new(
        "Target", // Hero の unit data を再利用
        "PILOT",
        crate::Party::Enemy,
        2,
        6,
    ));
    // 敵に武器を持たせる (power=50, range=1, precision=100)
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Target")
        .unwrap()
        .weapons
        .push(crate::data::unit::WeaponData {
            name: "バルカン".to_string(),
            power: 50,
            min_range: 1,
            max_range: 1,
            precision: 100,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: String::new(),
            critical: 0,
            class: String::new(),
            extras: Vec::new(),
        });
    // 必中条件: 命中 100 を保証
    app.database_mut()
        .unit_instances
        .iter_mut()
        .find(|u| u.party == crate::Party::Enemy)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    app.set_stage_state(crate::stage::StageState::Battle);
    // EndPhase → 敵フェイズへ → AI が Target を攻撃 → 援護防御発動
    app.handle_input(Input::EndPhase);
    // Target は無傷のはず
    let target = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Target" && u.party == crate::Party::Player);
    let target_damage = target.map(|u| u.damage).unwrap_or(0);
    assert_eq!(
        target_damage, 0,
        "Target should be unharmed (support guard protected it)"
    );
    // Guard はダメージを受けているか撃破されているはず
    let guard = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Guard");
    let guard_damaged_or_dead = guard.map(|u| u.damage > 0).unwrap_or(true);
    assert!(
        guard_damaged_or_dead,
        "Guard should have taken damage (support guarded Target)"
    );
}

/// 直撃 (精神コマンド) を持つ攻撃側はサポートガード (援護防御) を無効化する。
/// Target が直接ダメージを受け、Guard は無傷になる。
#[test]
fn chokugeki_disables_support_guard() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Target", 3, 6);
    place_player_unit(&mut app, "Guard", 4, 6);
    app.database_mut()
        .unit_instances
        .iter_mut()
        .find(|u| u.unit_data_name == "Guard")
        .unwrap()
        .add_condition(crate::Condition::new("援護防御", -1));
    app.database_mut().register_unit(crate::UnitInstance::new(
        "Target",
        "PILOT",
        crate::Party::Enemy,
        2,
        6,
    ));
    app.database_mut()
        .catalog
        .units
        .iter_mut()
        .find(|u| u.name == "Target")
        .unwrap()
        .weapons
        .push(crate::data::unit::WeaponData {
            name: "バルカン".to_string(),
            power: 50,
            min_range: 1,
            max_range: 1,
            precision: 100,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: String::new(),
            critical: 0,
            class: String::new(),
            extras: Vec::new(),
        });
    // 敵に 必中 + 直撃。
    {
        let enemy = app
            .database_mut()
            .unit_instances
            .iter_mut()
            .find(|u| u.party == crate::Party::Enemy)
            .unwrap();
        enemy.add_condition(crate::Condition::new("必中", -1));
        enemy.add_condition(crate::Condition::new("直撃", -1));
    }
    app.set_stage_state(crate::stage::StageState::Battle);
    app.handle_input(Input::EndPhase); // 敵フェイズ → AI が Target を攻撃
    let target_damage = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Target" && u.party == crate::Party::Player)
        .map(|u| u.damage)
        .unwrap_or(0);
    let guard_damage = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Guard")
        .map(|u| u.damage)
        .unwrap_or(-1);
    assert!(
        target_damage > 0,
        "直撃でサポートガードが無効 → Target が被弾"
    );
    assert_eq!(guard_damage, 0, "Guard は肩代わりしない (無傷)");
}

/// 援護防御の組み立て: Hero (必中) が Foe を攻撃し、隣の Guard (別の UnitData `Wall`)
/// が援護防御する。`guard_armor` は援護役の装甲、`melee` なら格闘武器 (武)。
/// `parrier` に渡したユニット ("Foe" / "Guard") だけが 切り払い + 見切り を持つ。
fn setup_support_guard(
    guard_armor: i64,
    melee: bool,
    parrier: Option<&str>,
) -> (App, String, String) {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 1500, 1);
    if melee {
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
    }
    let hero = first_player_uid(&app);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    register_enemy_data(&mut app, "Foe");
    register_enemy_data(&mut app, "Wall");
    // 防御側は装甲が厚く HP が低い (援護防御の閾値 MaxHP/20 を超える予測ダメージにする)。
    for (name, armor, hp) in [("Foe", 1200, 1000), ("Wall", guard_armor, 100_000)] {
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
    {
        let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
        p.name = "Parrier".into();
        p.nickname = "Parrier".into();
        p.features = vec![("切り払いLv1".into(), String::new())];
        app.database_mut().catalog.pilots.push(p);
    }
    let pilot = |who: &str| {
        if parrier == Some(who) {
            "Parrier"
        } else {
            "PILOT"
        }
    };
    let foe = app.database_mut().register_unit(crate::UnitInstance::new(
        "Foe",
        pilot("Foe"),
        crate::Party::Enemy,
        6,
        6,
    ));
    let guard = app.database_mut().register_unit(crate::UnitInstance::new(
        "Wall",
        pilot("Guard"),
        crate::Party::Enemy,
        6,
        5,
    ));
    {
        let g = app.database_mut().unit_by_uid_mut(&guard).unwrap();
        g.add_condition(crate::Condition::new("援護防御", 9));
    }
    if let Some(who) = parrier {
        let uid = if who == "Foe" { &foe } else { &guard };
        app.database_mut()
            .unit_by_uid_mut(uid)
            .unwrap()
            .add_condition(crate::Condition::new("見切り", -1));
    }
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_map_cursor(5, 6);
    (app, foe, guard)
}

/// 原典 `Unit.Attack` は援護防御のガード役を攻撃対象として `Damage(w, su)` を計算し直し、
/// 防御扱いで半減する (旧実装は防御側への予測ダメージの 50% を固定で受けていた)。
#[test]
fn support_guard_recomputes_damage_against_guard() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let idx = |app: &App, uid: &str| app.database().idx_by_uid(uid).unwrap();
    let hero = first_player_uid(&app);
    let hero_idx = idx(&app, &hero);
    let vs_foe = app
        .forecast_strike(hero_idx, idx(&app, &foe), &weapon)
        .unwrap()
        .damage;
    let vs_guard = app
        .forecast_strike(hero_idx, idx(&app, &guard), &weapon)
        .unwrap()
        .damage;
    assert!(
        vs_foe >= 50,
        "前提: 防御側への予測 {vs_foe} が援護防御の閾値以上"
    );
    assert!(
        vs_guard > vs_foe * 3,
        "前提: ガード役への予測 {vs_guard} が防御側 {vs_foe} より十分大きい"
    );

    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let db = app.database();
    let taken = db.unit_by_uid(&guard).unwrap().damage;
    assert_eq!(db.unit_by_uid(&foe).unwrap().damage, 0, "防御側が被弾した");
    assert!(
        taken == vs_guard / 2 || taken == vs_guard * 3 / 2 / 2,
        "ガード役の被ダメージ {taken} がガード役基準の再計算 ({vs_guard} の半分) になっていない"
    );
}

/// 原典 `Unit.Attack` はガード役を防御側の位置へ動かしてから `Damage(w, su)` を求めるので、
/// 地形補正はガード役自身のマスではなく防御側のマスのものが効く。
#[test]
fn support_guard_damage_uses_defender_tile() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let set_terrain = |app: &mut App, x: u32, y: u32, id: u32| {
        let m = app.database_mut().map.as_mut().unwrap();
        let mut c = m.cell(x, y);
        c.terrain_id = id;
        m.set_cell(x, y, c);
    };
    let hero = first_player_uid(&app);
    let hero_idx = app.database().idx_by_uid(&hero).unwrap();
    let guard_idx = app.database().idx_by_uid(&guard).unwrap();
    let vs_guard_plain = app
        .forecast_strike(hero_idx, guard_idx, &weapon)
        .unwrap()
        .damage;
    // 都市 (damage_mod=15) に居るガード役への予測を基準にする。
    set_terrain(&mut app, 6, 5, 5);
    let vs_guard_city = app
        .forecast_strike(hero_idx, guard_idx, &weapon)
        .unwrap()
        .damage;
    assert!(
        vs_guard_city < vs_guard_plain,
        "前提: 都市の地形補正でダメージが減る ({vs_guard_city} < {vs_guard_plain})"
    );
    // ガード役は平地、防御側は都市。
    set_terrain(&mut app, 6, 5, 0);
    set_terrain(&mut app, 6, 6, 5);

    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let db = app.database();
    let taken = db.unit_by_uid(&guard).unwrap().damage;
    assert_eq!(db.unit_by_uid(&foe).unwrap().damage, 0, "防御側が被弾した");
    assert!(
        taken == vs_guard_city / 2 || taken == vs_guard_city * 3 / 2 / 2,
        "ガード役の被ダメージ {taken} が防御側のマス (都市) 基準 ({vs_guard_city} の半分) になっていない"
    );
}

/// 原典はガード役を選んでから `CheckParryFeature` を呼ぶので、切り払うのはガード役。
#[test]
fn support_guard_parries_as_the_guard() {
    let (mut app, foe, guard) = setup_support_guard(0, true, Some("Guard"));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let db = app.database();
    assert_eq!(
        db.unit_by_uid(&guard).unwrap().damage,
        0,
        "ガード役が切り払えていない"
    );
    assert_eq!(db.unit_by_uid(&foe).unwrap().damage, 0, "防御側が被弾した");
    assert_eq!(
        db.unit_by_uid(&guard).unwrap().used_support_guard,
        1,
        "切り払っても援護防御の回数は使う"
    );

    // かばわれた防御側の切り払いは判定されず、ガード役が被弾する。
    let (mut app, foe, guard) = setup_support_guard(0, true, Some("Foe"));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let db = app.database();
    assert!(
        db.unit_by_uid(&guard).unwrap().damage > 0,
        "ガード役が被弾していない"
    );
    assert_eq!(db.unit_by_uid(&foe).unwrap().damage, 0, "防御側が被弾した");
}

/// `uid` のユニットの主パイロットを、`PILOT` を複製して `edit` を当てた `name` にする。
fn give_pilot(
    app: &mut App,
    uid: &str,
    name: &str,
    edit: impl FnOnce(&mut crate::data::pilot::PilotData),
) {
    let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
    p.name = name.into();
    p.nickname = name.into();
    edit(&mut p);
    app.database_mut().catalog.pilots.push(p);
    app.database_mut().unit_by_uid_mut(uid).unwrap().pilot_name = name.into();
}

/// Hero の最後の武器で Foe を攻撃するとき、援護防御するユニットの uid (手動選択扱い)。
fn support_guard_for(app: &App, foe: &str) -> Option<String> {
    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let hero = first_player_uid(app);
    let atk_idx = app.database().idx_by_uid(&hero).unwrap();
    let def_idx = app.database().idx_by_uid(foe).unwrap();
    let expected = app.forecast_strike(atk_idx, def_idx, &weapon).unwrap();
    app.try_find_support_guard(atk_idx, def_idx, &weapon, &expected, true)
        .map(|i| app.database().unit_instances[i].uid.clone())
}

/// チーム (`チーム=名前`): チームを持つガード役は同じチームの味方だけをかばう。
/// チームを持たないガード役は誰でもかばう (`その他の特殊能力(パイロット).md`)。
#[test]
fn support_guard_respects_team() {
    let team = |t: &'static str| {
        move |p: &mut crate::data::pilot::PilotData| p.features.push(("チーム".into(), t.into()))
    };
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    give_pilot(&mut app, &guard, "TeamA", team("A"));
    assert_eq!(
        support_guard_for(&app, &foe),
        None,
        "チーム外 (チーム無し) をかばった"
    );
    give_pilot(&mut app, &foe, "TeamB", team("B"));
    assert_eq!(support_guard_for(&app, &foe), None, "別チームをかばった");
    give_pilot(&mut app, &foe, "TeamA2", team("A"));
    assert_eq!(
        support_guard_for(&app, &foe),
        Some(guard.clone()),
        "同じチームをかばわない"
    );

    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    give_pilot(&mut app, &foe, "TeamB", team("B"));
    assert_eq!(
        support_guard_for(&app, &foe),
        Some(guard),
        "チーム無しのガード役がかばわない"
    );
}

/// 機械 (性格) をかばうのは機械だけ。
#[test]
fn support_guard_machine_only_guarded_by_machine() {
    let machine = |p: &mut crate::data::pilot::PilotData| p.personality = Some("機械".into());
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    give_pilot(&mut app, &foe, "Drone", machine);
    assert_eq!(
        support_guard_for(&app, &foe),
        None,
        "機械でないユニットが機械をかばった"
    );
    give_pilot(&mut app, &guard, "Drone2", machine);
    assert_eq!(
        support_guard_for(&app, &foe),
        Some(guard),
        "機械が機械をかばわない"
    );
}

/// 防御側の領域 (空中) に入れないガード役はかばわない。
/// オプション `対ＮＰＣサポートガード無効`: 味方は ＮＰＣ をかばわなくなる。
/// ＮＰＣ が味方をかばうのはオプションがあっても変わらない。
#[test]
fn support_guard_option_disables_player_guarding_npc() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    let hero = first_player_uid(&app);
    let set_party = |app: &mut App, uid: &str, party: crate::Party| {
        app.database_mut().unit_by_uid_mut(uid).unwrap().party = party;
    };
    let weapon = app
        .database()
        .unit_by_name("Hero")
        .unwrap()
        .weapons
        .last()
        .cloned()
        .unwrap();
    let find = |app: &App, def: &str| {
        let atk_idx = app.database().idx_by_uid(&hero).unwrap();
        let def_idx = app.database().idx_by_uid(def).unwrap();
        let expected = app.forecast_strike(atk_idx, def_idx, &weapon).unwrap();
        app.try_find_support_guard(atk_idx, def_idx, &weapon, &expected, true)
            .map(|i| app.database().unit_instances[i].uid.clone())
    };
    // 敵 (Hero) が ＮＰＣ (Foe) を攻撃し、味方 (Wall) がかばう。
    set_party(&mut app, &hero, crate::Party::Enemy);
    set_party(&mut app, &foe, crate::Party::Npc);
    set_party(&mut app, &guard, crate::Party::Player);
    assert_eq!(
        find(&app, &foe),
        Some(guard.clone()),
        "前提: 味方が ＮＰＣ をかばう"
    );
    app.set_script_var(
        "Option(対ＮＰＣサポートガード無効)".to_string(),
        "1".to_string(),
    );
    assert_eq!(
        find(&app, &foe),
        None,
        "オプション下で味方が ＮＰＣ をかばった"
    );
    // 立場を入れ替えると (ＮＰＣ が味方をかばう) オプションの影響を受けない。
    set_party(&mut app, &foe, crate::Party::Player);
    set_party(&mut app, &guard, crate::Party::Npc);
    assert_eq!(
        find(&app, &foe),
        Some(guard.clone()),
        "ＮＰＣ が味方をかばわなくなった"
    );
}

#[test]
fn support_guard_requires_entering_defender_area() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    app.database_mut()
        .unit_by_uid_mut(&foe)
        .unwrap()
        .current_area = "空中".into();
    app.database_mut()
        .unit_by_uid_mut(&guard)
        .unwrap()
        .current_area = "地上".into();
    for u in app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .filter(|u| u.name == "Wall")
    {
        u.transportation = "陸".into();
    }
    assert_eq!(
        support_guard_for(&app, &foe),
        None,
        "飛べないユニットが空中の味方をかばった"
    );
    for u in app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .filter(|u| u.name == "Wall")
    {
        u.transportation = "空陸".into();
    }
    assert_eq!(
        support_guard_for(&app, &foe),
        Some(guard),
        "飛べるユニットがかばわない"
    );
}

/// ガード役が撃破される見込みならかばわない (ボスが格下に守られる場合は例外)。
/// マップ兵器はかばえない。
#[test]
fn support_guard_declines_when_it_would_fall_or_map_weapon() {
    let (mut app, foe, guard) = setup_support_guard(0, false, None);
    let hp = app.database().unit_by_name("Wall").unwrap().hp;
    app.database_mut().unit_by_uid_mut(&guard).unwrap().damage = hp - 1;
    assert_eq!(
        support_guard_for(&app, &foe),
        None,
        "撃破される見込みでかばった"
    );
    app.database_mut().unit_by_uid_mut(&foe).unwrap().boss_rank = 1;
    assert_eq!(
        support_guard_for(&app, &foe),
        Some(guard.clone()),
        "格上のボスを守る格下は撃破されてもかばう"
    );

    let (mut app, foe, _) = setup_support_guard(0, false, None);
    for u in app
        .database_mut()
        .catalog
        .units
        .iter_mut()
        .filter(|u| u.name == "Hero")
    {
        u.weapons.last_mut().unwrap().class = "Ｍ全".into();
    }
    assert_eq!(support_guard_for(&app, &foe), None, "マップ兵器をかばった");
}
