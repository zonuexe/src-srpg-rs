//! 攻撃の流れ: 目標・反応・反撃・再攻撃・撃破イベントのテスト。

use super::*;
use crate::combat::DefenseChoice;

#[test]
fn combat_kill_fires_destruction_and_annihilation() {
    use crate::Condition;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    // `破壊 <name>` / `全滅 敵` を定義したステージファイル。
    let stage = crate::data::event::parse(
        "破壊 Foe:\nSet 破壊発火 1\nExit\n全滅 敵:\nSet 全滅発火 1\nExit\n",
    )
    .unwrap();
    app.script_library_mut()
        .append_with_name(&stage, "stage.eve");
    app.current_stage_file = "stage.eve".to_string();
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 500, 1);
    place_player_unit(&mut app, "Foe", 9, 9); // Foe の UnitData を登録
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6); // 唯一の敵 (隣接)
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_map_cursor(5, 6);
    // 必中で確実に命中させ撃破する。
    let hero = first_player_uid(&app);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(Condition::new("必中", 1));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    // 戦闘での撃破が 破壊 <name> と (敵全滅で) 全滅 敵 を発火する (回帰)。
    assert_eq!(
        app.script_var("破壊発火"),
        "1",
        "破壊 <name> イベントが発火する"
    );
    assert_eq!(
        app.script_var("全滅発火"),
        "1",
        "全滅 敵 イベントが発火する (撃破でシナリオが進行)"
    );
}

#[test]
fn repro_move_then_attack_keeps_moved_position() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    // enemy を先に push して idx 0 にする (remove による index 失効を誘発)
    app.database_mut().register_unit(crate::UnitInstance::new(
        "Foe",
        "PILOT",
        crate::Party::Enemy,
        4,
        6,
    ));
    place_player_unit(&mut app, "Foe", 4, 6); // Foe の UnitData/PilotData を用意
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 999, 1);
    app.set_stage_state(crate::stage::StageState::Battle);

    // 1) Hero を選択
    click_tile(&mut app, 2, 6);
    // 2) Move (先頭項目)
    click_menu_item(&mut app, 0);
    assert_eq!(
        move_select_pos(&app),
        Some((2, 6)),
        "Move 選択後は MoveSelect(Hero) になるはず: {:?}",
        app.action_mode()
    );
    // 3) (3,6) へ移動
    click_tile(&mut app, 3, 6);
    assert_eq!(
        unit_xy(&app, "Hero"),
        Some((3, 6)),
        "移動が反映されていない"
    );
    // 4) PostMoveMenu の Attack を選ぶ
    let attack_idx = match app.command_menu() {
        Some(crate::CommandMenu::Unit { items, .. }) => items
            .iter()
            .position(|i| {
                matches!(
                    i,
                    crate::command_menu::UnitMenuItem::Builtin(
                        crate::command_menu::UnitAction::Attack
                    )
                )
            })
            .expect("PostMoveMenu に Attack が無い"),
        _ => panic!("PostMoveMenu が開いていない: {:?}", app.command_menu()),
    };
    click_menu_item(&mut app, attack_idx as i32);
    assert!(
        matches!(app.action_mode(), crate::ActionMode::AttackSelect { .. }),
        "Attack 選択後は AttackSelect になるはず: {:?}",
        app.action_mode()
    );
    // 5) 敵 (4,6) をクリックして攻撃
    click_tile(&mut app, 4, 6);

    // 攻撃後、Hero は移動先 (3,6) に留まっていること（初期 (2,6) に戻らない）
    assert_eq!(
        unit_xy(&app, "Hero"),
        Some((3, 6)),
        "攻撃後に Hero が初期出撃位置へ revert している"
    );
    // 位置索引が実体と整合していること (撃破による remove 後も)
    assert!(
        app.database().pos_index_is_consistent(),
        "pos_index が unit_instances と乖離している"
    );
}

#[test]
fn attack_targets_clicked_tile_not_nearest() {
    // 射程内に敵が 2 体いるとき、クリックしたタイルの敵を攻撃する
    // (旧実装は最寄り敵を攻撃していた)。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 3); // 射程3・低威力 (撃破せず damage を見る)
    place_player_unit(&mut app, "FoeData", 9, 9); // FoeData の UnitData/PilotData を用意
    let near = spawn_enemy(&mut app, "FoeData", 3, 6); // 最寄り (dist1)
    let far = spawn_enemy(&mut app, "FoeData", 4, 6); // 遠い (dist2) — これをクリック
    app.set_stage_state(crate::stage::StageState::Battle);

    click_tile(&mut app, 2, 6); // Hero 選択
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai); // 攻撃
    click_tile(&mut app, 4, 6); // 遠い敵を対象に

    let far_dmg = app.database().unit_by_uid(&far).map(|u| u.damage).unwrap();
    let near_dmg = app.database().unit_by_uid(&near).map(|u| u.damage).unwrap();
    assert!(far_dmg > 0, "クリックした敵 (4,6) が攻撃されていない");
    assert_eq!(near_dmg, 0, "最寄り敵 (3,6) を誤って攻撃している");
}

#[test]
fn combat_fires_damage_threshold_event_on_main_attack() {
    // 回帰: 通常攻撃で防御側の HP が閾値を割ったら `損傷率` イベントが発火する。
    // (旧実装は `Damage` コマンド経由でしか発火せず、実戦闘では沈黙していた。)
    // 閾値 10% + 最低ダメージ 10 / HP 100 なので、命中すれば必ず跨ぎ、かつ撃破しない。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 3);
    place_player_unit(&mut app, "FoeData", 9, 9); // FoeData の UnitData/PilotData を用意
    let foe = spawn_enemy(&mut app, "FoeData", 3, 6);
    register_damage_threshold_label(&mut app, "FoeData", 10, "損傷率主");
    app.set_stage_state(crate::stage::StageState::Battle);

    click_tile(&mut app, 2, 6); // Hero 選択
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai); // 攻撃
    click_tile(&mut app, 3, 6); // 敵を攻撃

    let foe_dmg = app.database().unit_by_uid(&foe).map(|u| u.damage).unwrap();
    assert!(foe_dmg >= 10, "敵が被弾していない (dmg={foe_dmg})");
    assert!(foe_dmg < 100, "敵が撃破されてしまった (損傷率は生存時のみ)");
    assert_eq!(
        app.script_var("損傷率主"),
        "1",
        "通常攻撃で損傷率イベントが発火していない"
    );
}

#[test]
fn combat_fires_damage_threshold_event_on_counterattack() {
    // 回帰: 反撃で攻撃側 (Hero) の HP が閾値を割ったら `損傷率 Hero` が発火する。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 3); // Hero の攻撃 (敵を撃破しない低威力)
    place_player_unit(&mut app, "FoeData", 9, 9);
    let _foe = spawn_enemy(&mut app, "FoeData", 3, 6);
    add_weapon(&mut app, "FoeData", 30, 3); // 敵の反撃武器 (射程内に Hero)
    register_damage_threshold_label(&mut app, "Hero", 10, "損傷率反撃");
    app.set_stage_state(crate::stage::StageState::Battle);

    let hero_uid = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Hero")
        .map(|u| u.uid.clone())
        .unwrap();

    click_tile(&mut app, 2, 6); // Hero 選択
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai); // 攻撃
    click_tile(&mut app, 3, 6); // 敵を攻撃 → 敵が反撃

    let hero_dmg = app
        .database()
        .unit_by_uid(&hero_uid)
        .map(|u| u.damage)
        .unwrap();
    assert!(
        hero_dmg >= 10,
        "Hero が反撃で被弾していない (dmg={hero_dmg})"
    );
    assert!(hero_dmg < 100, "Hero が反撃で撃破されてしまった");
    assert_eq!(
        app.script_var("損傷率反撃"),
        "1",
        "反撃で損傷率イベントが発火していない"
    );
}

/// カウンター (VB5 `COM.bas:1040-1058`): カウンター 技能を持つ防御側は主攻撃の前に
/// 先制反撃する。先制反撃で攻撃側を撃破すれば攻撃側の主攻撃は不発 (防御側は無傷)。
#[test]
fn counter_skill_strikes_pre_emptively() {
    fn run(with_counter: bool) -> (bool, i64) {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 2, 6); // 攻撃側 (HP100)
        add_weapon(&mut app, "Hero", 20, 3);
        place_player_unit(&mut app, "FoeData", 9, 9);
        let foe = spawn_enemy(&mut app, "FoeData", 3, 6); // 防御側
        add_weapon(&mut app, "FoeData", 500, 3); // 強力な反撃武器 (Hero を一撃)
        app.set_stage_state(crate::stage::StageState::Battle);
        if with_counter {
            if let Some(pd) = app
                .database_mut()
                .catalog
                .pilots
                .iter_mut()
                .find(|p| p.name == "PILOT")
            {
                pd.features.push(("カウンターLv1".into(), String::new()));
            }
        }
        click_tile(&mut app, 2, 6);
        let ai = attack_item_index(&app);
        click_menu_item(&mut app, ai);
        click_tile(&mut app, 3, 6);
        let hero_alive = app
            .database()
            .unit_instances
            .iter()
            .any(|u| u.unit_data_name == "Hero" && !u.off_map);
        let foe_dmg = app
            .database()
            .unit_by_uid(&foe)
            .map(|u| u.damage)
            .unwrap_or(-1);
        (hero_alive, foe_dmg)
    }
    // カウンター無し: Hero が先に攻撃 (Foe 被弾) → Foe が通常反撃で Hero 撃破。
    let (_, foe_dmg_base) = run(false);
    assert!(
        foe_dmg_base > 0,
        "通常: Hero の主攻撃で Foe が被弾するはず (dmg={foe_dmg_base})"
    );
    // カウンター有り: Foe が先制反撃で Hero 撃破 → Hero の主攻撃は不発 (Foe 無傷)。
    let (hero_alive_cnt, foe_dmg_cnt) = run(true);
    assert!(
        !hero_alive_cnt,
        "カウンター: Hero は Foe の先制反撃で撃破されるはず"
    );
    assert_eq!(
        foe_dmg_cnt, 0,
        "カウンター: 先制反撃で Hero 撃破→主攻撃不発で Foe 無傷のはず (dmg={foe_dmg_cnt})"
    );
}

/// 再攻撃 (VB5 `Unit.cls:10239`): 再攻撃 技能を持つ攻撃側は確率で2回攻撃する。高Lv＋
/// 直感同値で `slevel=2*Lv` が `Dice(32)` を必ず上回り、防御側は 2 ヒット分被弾する。
#[test]
fn reattack_skill_strikes_twice() {
    fn run(with_reattack: bool) -> i64 {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 2, 6);
        add_weapon(&mut app, "Hero", 20, 3); // 低威力 (2ヒットでも防御側生存)
        place_player_unit(&mut app, "FoeData", 9, 9);
        let foe = spawn_enemy(&mut app, "FoeData", 3, 6); // 武器無し=反撃しない
        app.set_stage_state(crate::stage::StageState::Battle);
        if with_reattack {
            // 攻撃側パイロット "PILOT" (pilot_by_name は先頭を返す) に 再攻撃Lv50 を付与。
            if let Some(pd) = app
                .database_mut()
                .catalog
                .pilots
                .iter_mut()
                .find(|p| p.name == "PILOT")
            {
                pd.features.push(("再攻撃Lv50".into(), String::new()));
            }
        }
        click_tile(&mut app, 2, 6);
        let ai = attack_item_index(&app);
        click_menu_item(&mut app, ai);
        click_tile(&mut app, 3, 6);
        app.database()
            .unit_by_uid(&foe)
            .map(|u| u.damage)
            .unwrap_or(0)
    }
    let base = run(false);
    let twice = run(true);
    assert!(base > 0, "baseline 単発攻撃が当たっていない (dmg={base})");
    assert!(
        twice >= base * 2,
        "再攻撃で2ヒット分にならない: 単発 {base} vs 再攻撃 {twice}"
    );
}

#[test]
fn destruction_event_fires_with_pilot_function_label() {
    // 回帰: ラベル名に関数 `Pilot(<unit名>)` を含む破壊イベントが、当該ユニットの
    // 撃破で発火する (例: 決戦！宇宙怪獣1話 の `破壊 Pilot(補給艦リームズ):`)。
    // マッチャは実ユニットの unit名から `Pilot(<unit名>)` 候補を再構成して照合する。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 9999, 3); // 一撃必殺 (HP100 を撃破)
    place_player_unit(&mut app, "FoeData", 9, 9); // FoeData の UnitData/PilotData を用意
    let foe = spawn_enemy(&mut app, "FoeData", 3, 6);
    let stmts = crate::data::event::parse("破壊 Pilot(FoeData):\nSet 破壊発火 1\nExit\n")
        .expect("parse 破壊 label");
    app.script_library_mut()
        .append_with_name(&stmts, "test_destroy.eve");
    app.set_stage_state(crate::stage::StageState::Battle);

    click_tile(&mut app, 2, 6); // Hero 選択
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai); // 攻撃
    click_tile(&mut app, 3, 6); // 敵を攻撃 (撃破)

    assert!(
        app.database().unit_by_uid(&foe).is_none(),
        "敵が撃破されていない"
    );
    assert_eq!(
        app.script_var("破壊発火"),
        "1",
        "`破壊 Pilot(FoeData)` 関数形ラベルが発火していない"
    );
}

#[test]
fn player_cannot_attack_npc_ally_but_can_attack_enemy_and_neutral() {
    // 味方 ↔ ＮＰＣ は同盟。Hero(味方) は隣の ＮＰＣ を攻撃できず、
    // 敵 / 中立 は攻撃できる（SRC 敵味方関係）。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 3);
    place_player_unit(&mut app, "Data", 9, 9); // UnitData/PilotData を用意
    let ally = spawn_party(&mut app, "Data", crate::Party::Npc, 3, 6); // 同盟 (dist1)
    let enemy = spawn_party(&mut app, "Data", crate::Party::Enemy, 4, 6); // 敵 (dist2)
    let neutral = spawn_party(&mut app, "Data", crate::Party::Neutral, 5, 6); // 中立 (dist3)
    app.set_stage_state(crate::stage::StageState::Battle);

    click_tile(&mut app, 2, 6); // Hero 選択
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai); // 攻撃

    // ＮＰＣ 同盟タイルをクリック → 攻撃不成立 (ダメージ無し、AttackSelect 継続)。
    click_tile(&mut app, 3, 6);
    assert_eq!(
        app.database().unit_by_uid(&ally).map(|u| u.damage),
        Some(0),
        "ＮＰＣ 同盟を攻撃できてしまっている"
    );
    assert!(
        matches!(app.action_mode(), crate::ActionMode::AttackSelect { .. }),
        "同盟クリックは no-op で AttackSelect 継続のはず"
    );

    // 敵タイルをクリック → 攻撃成立 (ダメージ)。
    click_tile(&mut app, 4, 6);
    assert!(
        app.database()
            .unit_by_uid(&enemy)
            .map(|u| u.damage)
            .unwrap()
            > 0,
        "敵を攻撃できていない"
    );
    let _ = neutral; // 中立への攻撃可否は行列テスト (is_hostile_to) で担保。
}

#[test]
fn cancel_after_post_move_attack_reverts_to_sortie() {
    // 「移動→攻撃選択→キャンセル」で出撃地点へ正しく巻き戻る (報告された症状の検証)。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    add_weapon(&mut app, "Hero", 30, 1); // 射程1 → 移動後攻撃可
    place_player_unit(&mut app, "FoeData", 9, 9);
    spawn_enemy(&mut app, "FoeData", 4, 6);
    app.set_stage_state(crate::stage::StageState::Battle);

    // Hero 選択 → Move → (3,6)
    click_tile(&mut app, 2, 6);
    click_menu_item(&mut app, 0); // Move (先頭)
    click_tile(&mut app, 3, 6);
    assert_eq!(unit_xy(&app, "Hero"), Some((3, 6)));

    // PostMoveMenu で攻撃選択 → AttackSelect (snapshot あり)
    let ai = attack_item_index(&app);
    click_menu_item(&mut app, ai);
    assert!(matches!(
        app.action_mode(),
        crate::ActionMode::AttackSelect {
            snapshot: Some(_),
            ..
        }
    ));

    // 1回目キャンセル: PostMoveMenu に戻るだけ (移動はまだ巻き戻さない)
    app.handle_input(Input::Cancel);
    assert_eq!(
        unit_xy(&app, "Hero"),
        Some((3, 6)),
        "攻撃キャンセルで移動先に留まるべき"
    );

    // 2回目キャンセル: 移動前 (2,6) に巻き戻る
    app.handle_input(Input::Cancel);
    assert_eq!(
        unit_xy(&app, "Hero"),
        Some((2, 6)),
        "PostMoveMenu キャンセルで出撃地点へ戻る"
    );
    assert!(app.database().pos_index_is_consistent());
}

#[test]
fn next_stage_starts_battle_without_double_firing_start() {
    // スパロボ戦記: 「次のステージへ」でステージファイルが `スタート` をインライン
    // 実行 (配置まで完了) して中断せず終わった場合、Briefing で固まらず味方フェイズが
    // 始まり、かつ `スタート` が二重発火しない (= 敵の二重配置が起きない) こと。
    let mut app = App::new();
    // ステージファイル: `スタート` で Incr (= 配置の代用)。中断しない。
    let stage = crate::data::event::parse("スタート:\nIncr スタート回数\nExit\n").unwrap();
    app.script_library_mut()
        .append_with_name(&stage, "main.eve");
    // インターミッション設定: 1 ユーザ項目 + 組込み(機体改造/データセーブ) + 「次のステージへ」。
    // 表示順: [User(0), 機体改造, データセーブ, 次のステージへ] → 次のステージは index 3。
    app.push_intermission_command("改造".to_string(), "lib/x.eve".to_string());
    app.set_script_var("次ステージ".to_string(), "main.eve".to_string());
    app.set_intermission_cursor(3); // 「次のステージへ」

    assert!(app.confirm_intermission_selection());
    assert_eq!(
        app.stage_state(),
        crate::stage::StageState::Battle,
        "次のステージへ後に Briefing で固まらず Battle へ進むべき"
    );
    assert_eq!(app.turn().phase, crate::Phase::Player);
    assert_eq!(
        app.script_var("スタート回数"),
        "1",
        "スタートが二重発火している (敵の二重配置になる)"
    );
}

#[test]
fn reaction_prompt_shown_manual_and_skipped_when_auto() {
    // 手動 (既定): 敵が味方を攻撃 → 反撃メニューが出る。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    place_player_unit(&mut app, "Foe", 9, 9);
    add_weapon(&mut app, "Foe", 60, 1);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 4, 6);
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_animate_ai(true);
    app.handle_input(Input::EndPhase);
    let mut prompted = false;
    for _ in 0..100 {
        app.tick(0.1);
        if app.pending_dialog().is_some() {
            prompted = true;
            break;
        }
        if !app.ai_running() {
            break;
        }
    }
    assert!(prompted, "手動反撃モードで反撃メニューが出ていない");

    // 自動反撃モード: プロンプト無しで攻撃が解決され Hero が被弾する。
    let (_app, auto_dmg) = run_enemy_attacks_hero(None, false);
    assert!(auto_dmg > 0, "自動反撃モードで攻撃が成立していない");
}

#[test]
fn defend_reaction_halves_damage() {
    // options=[回避, 防御] (Hero 武器なし→反撃不可)。防御=choice 2。
    let (_a, defend_dmg) = run_enemy_attacks_hero(Some(2), false);
    let (_b, auto_dmg) = run_enemy_attacks_hero(None, false);
    assert!(auto_dmg > 0, "基準 (自動) で被弾していない");
    assert_eq!(
        defend_dmg,
        auto_dmg / 2,
        "防御でダメージが半減していない (defend={defend_dmg}, auto={auto_dmg})"
    );
}

#[test]
fn counter_reaction_hits_attacker_but_defend_does_not() {
    // Hero に武器 → options=[反撃, 回避, 防御]。反撃=1 / 防御=3。
    let (app_counter, _) = run_enemy_attacks_hero(Some(1), true);
    let enemy_dmg_counter = app_counter
        .database()
        .unit_instances
        .iter()
        .find(|u| u.party == crate::Party::Enemy)
        .map(|u| u.damage)
        .unwrap_or(0);
    assert!(
        enemy_dmg_counter > 0,
        "反撃で攻撃側にダメージが入っていない"
    );

    let (app_defend, _) = run_enemy_attacks_hero(Some(3), true);
    let enemy_dmg_defend = app_defend
        .database()
        .unit_instances
        .iter()
        .find(|u| u.party == crate::Party::Enemy)
        .map(|u| u.damage)
        .unwrap_or(0);
    assert_eq!(enemy_dmg_defend, 0, "防御では反撃しないはず");
}

#[test]
fn counterattack_suppressed_when_defender_action_disabled() {
    // 行動不能 (麻痺) の防御側は反撃武器を持っていても反撃できない (SRC
    // MaxAction()==0 ゲート)。必中で命中を確定させ RNG 非依存にする。
    fn run(disable: bool) -> (i64, i64) {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 5, 6);
        add_weapon(&mut app, "Hero", 50, 1);
        place_player_unit(&mut app, "Foe", 9, 9);
        add_weapon(&mut app, "Foe", 50, 1);
        // Hero に必中 (攻撃確定命中)。
        app.database_mut()
            .unit_instances
            .iter_mut()
            .find(|u| u.unit_data_name == "Hero")
            .unwrap()
            .add_condition(crate::condition::Condition::new("必中", 3));
        let euid = spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
        {
            let e = app.database_mut().unit_by_uid_mut(&euid).unwrap();
            e.add_condition(crate::condition::Condition::new("必中", 3));
            if disable {
                e.add_condition(crate::condition::Condition::new("麻痺", 3));
            }
        }
        app.set_stage_state(crate::stage::StageState::Battle);
        app.set_map_cursor(5, 6);
        assert!(app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default()
        ));
        let hero_dmg = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.unit_data_name == "Hero" && u.party == crate::Party::Player)
            .map(|u| u.damage)
            .unwrap();
        let enemy_dmg = app
            .database()
            .unit_instances
            .iter()
            .find(|u| u.party == crate::Party::Enemy)
            .map(|u| u.damage)
            .unwrap_or(-1);
        (hero_dmg, enemy_dmg)
    }
    let (hero_disabled, enemy_disabled) = run(true);
    let (hero_normal, _enemy_normal) = run(false);
    assert!(hero_normal > 0, "前提: 通常は敵が反撃して Hero が被弾する");
    assert_eq!(hero_disabled, 0, "行動不能の敵が反撃してしまっている");
    assert!(enemy_disabled > 0, "行動不能でも敵自身は攻撃を受ける");
}

#[test]
fn reaction_prompt_skipped_when_defender_action_disabled() {
    // 行動不能 (麻痺) の味方が攻撃されても反撃メニューは出ない (選択不可)。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    app.database_mut()
        .unit_instances
        .iter_mut()
        .find(|u| u.unit_data_name == "Hero")
        .unwrap()
        .add_condition(crate::condition::Condition::new("麻痺", 3));
    place_player_unit(&mut app, "Foe", 9, 9);
    add_weapon(&mut app, "Foe", 60, 1);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 4, 6);
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_animate_ai(true);
    app.handle_input(Input::EndPhase);
    let mut prompted = false;
    for _ in 0..200 {
        app.tick(0.1);
        if app.pending_dialog().is_some() {
            prompted = true;
            break;
        }
        if !app.ai_running() {
            break;
        }
    }
    assert!(!prompted, "行動不能の防御側に反撃メニューが出てしまった");
}

/// 再攻撃は原典 `Unit.Attack` の中の繰り返しなので、本線攻撃の直後、反撃と援護攻撃より
/// 前に行う。反撃・援護攻撃は 1 回だけ。
#[test]
fn reattack_comes_before_counter_and_support_attack() {
    let (mut app, hero, _, _) = setup_support_attack(1_000_000, 1_000_000, 3000);
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("再攻撃", -1));
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let msgs = app.messages().to_vec();
    let pos = |pat: &str| msgs.iter().position(|m| m.contains(pat));
    let reattack = pos("の再攻撃！").expect("再攻撃していない");
    let counter = pos("↩ 反撃").expect("反撃していない");
    let support = pos("サポートアタック").expect("援護攻撃していない");
    assert!(reattack < counter && counter < support, "{msgs:?}");
    let count = |pat: &str| msgs.iter().filter(|m| m.contains(pat)).count();
    assert_eq!(count("↩ 反撃"), 1, "{msgs:?}");
    assert_eq!(count("サポートアタック"), 1, "{msgs:?}");
}

/// 原典の反撃も `Unit.Attack` なので、反撃側も再攻撃する。
#[test]
fn counter_attack_can_reattack() {
    let (mut app, _, _, foe) = setup_support_attack(1_000_000, 1_000_000, 3000);
    app.database_mut()
        .unit_by_uid_mut(&foe)
        .unwrap()
        .add_condition(crate::Condition::new("再攻撃", -1));
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let msgs = app.messages().to_vec();
    let counters: Vec<usize> = msgs
        .iter()
        .enumerate()
        .filter(|(_, m)| m.contains("↩ 反撃"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(counters.len(), 2, "{msgs:?}");
    assert!(
        msgs[counters[0]..counters[1]]
            .iter()
            .any(|m| m.contains("の再攻撃！")),
        "{msgs:?}"
    );
}

/// `合体技Lv2` はパイロット間の信頼度が双方 2 以上のときだけ使える。
#[test]
fn leveled_combination_needs_mutual_relation() {
    let (mut app, hero, sup, _, combo) = setup_combination("合体技Lv2");
    assert!(app.database_mut().move_unit(&sup, 6, 7));
    let hero_idx = app.database().idx_by_uid(&hero).unwrap();
    assert!(!app.weapon_firable(hero_idx, &combo));
    app.set_script_var("__rel_PILOT_BUDDY".to_string(), "2".to_string());
    assert!(
        !app.weapon_firable(hero_idx, &combo),
        "片方向だけでは足りない"
    );
    app.set_script_var("__rel_BUDDY_PILOT".to_string(), "2".to_string());
    assert!(app.weapon_firable(hero_idx, &combo));
}

/// 回帰: `.eve Attack` で撃破しても、精神「復活」は効く (原典は `Unit.Attack` の中で
/// `is_event` に関係なく判定する)。
#[test]
fn attack_command_respects_revive() {
    // 切り払いは身代わり (Sub) 側に持たせ、Caster は持たない。
    let (mut app, caster, _sub) = setup_migawari_parry("Sub");
    let hero = first_player_uid(&app);
    {
        let db = app.database_mut();
        let idx = db.idx_by_uid(&hero).unwrap();
        db.unit_instances[idx].add_condition(crate::Condition::new("必中", -1));
        // みがわり を外し、Caster が直接受けるようにする。
        let ci = db.idx_by_uid(&caster).unwrap();
        db.unit_instances[ci].remove_condition("みがわり");
        db.unit_instances[ci].add_condition(crate::Condition::new("復活", -1));
    }
    let max_hp = {
        let db = app.database();
        db.effective_max_hp(db.unit_by_uid(&caster).unwrap())
    };
    let ci = app.database().idx_by_uid(&caster).unwrap();
    app.database_mut().unit_instances[ci].damage = max_hp - 1;
    let script =
        crate::data::event::parse(&format!("Attack {hero} テスト砲 {caster} 無抵抗\n")).unwrap();
    crate::event_runtime::execute(&mut app, &script).unwrap();
    let u = app
        .database()
        .unit_by_uid(&caster)
        .expect("復活したユニットが盤面から消えた");
    assert_eq!(u.damage, 0, "復活で全快していない: {:?}", app.messages());
    assert!(!u.has_condition("復活"), "復活は 1 回で消費される");
}

/// 回帰: 同じ座標に盤外 (格納中など) のユニットがいても、攻撃するのは盤上のユニット
/// (原典 `MapDataForUnit` は盤上だけを見る)。
#[test]
fn attacker_lookup_ignores_off_map_unit_on_same_tile() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    // 盤外のユニットを先に登録しておく (武器なし)。
    place_player_unit(&mut app, "Stored", 5, 6);
    let stored = first_player_uid(&app);
    app.database_mut().set_off_map(&stored, true);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 3000, 1);
    let hero = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.unit_data_name == "Hero")
        .unwrap()
        .uid
        .clone();
    app.database_mut()
        .unit_by_uid_mut(&hero)
        .unwrap()
        .add_condition(crate::Condition::new("必中", -1));
    register_enemy_data(&mut app, "Foe");
    let foe = app.database_mut().register_unit(crate::UnitInstance::new(
        "Foe",
        "PILOT",
        crate::Party::Enemy,
        6,
        6,
    ));
    app.set_stage_state(crate::stage::StageState::Battle);
    let ok = app.attack_unit_at(&hero, (6, 6), false, AttackOptions::default());
    assert!(ok, "攻撃できなかった: {:?}", app.messages());
    assert!(
        app.database()
            .unit_by_uid(&foe)
            .is_none_or(|u| u.damage > 0),
        "盤上の Hero で攻撃していない: {:?}",
        app.messages()
    );
}
