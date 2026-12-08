//! 戦闘演出のテスト。

use super::*;
use crate::combat::DefenseChoice;

#[test]
fn battle_anim_queued_on_attack_and_cleared_by_tick() {
    // animate_battle 有効時、攻撃解決で命中演出が積まれ、tick で総時間ぶん
    // 進めると破棄される。攻撃側/防御側タイルが正しく記録される。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 200, 1);
    place_player_unit(&mut app, "Foe", 9, 9); // Foe の UnitData を用意
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6); // 隣接する攻撃対象
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_animate_battle(true);
    app.set_map_cursor(5, 6);

    assert!(
        app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default()
        ),
        "攻撃が解決しなかった"
    );
    let anim = app.battle_anim().expect("戦闘演出が積まれていない");
    assert_eq!(anim.attacker, (5, 6));
    assert_eq!(anim.defender, (6, 6));
    assert_eq!(anim.elapsed, 0.0);
    let total = anim.total;
    // 途中までの tick では残る。
    app.tick(total * 0.5);
    assert!(app.battle_anim().is_some(), "途中で演出が消えている");
    // 総時間を超えたら破棄。
    app.tick(total);
    assert!(app.battle_anim().is_none(), "tick 後も演出が残っている");
}

#[test]
fn battle_anim_not_queued_when_disabled() {
    // animate_battle 無効 (既定/ヘッドレス) では演出を積まない (既存テスト互換)。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 200, 1);
    place_player_unit(&mut app, "Foe", 9, 9);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_map_cursor(5, 6);

    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    assert!(
        app.battle_anim().is_none(),
        "animate_battle 無効でも演出が積まれている"
    );
}

#[test]
fn battle_animation_subroutine_plays_via_script_when_resolved() {
    // animation.txt で武器(状況)→サブルーチンが解決でき、それが script_library に
    // 実在すれば、戦闘解決後にスクリプト再生が起動する (ネイティブ演出より優先)。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 200, 1); // 武器名 = "テスト砲"
    place_player_unit(&mut app, "Foe", 9, 9);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    app.set_stage_state(crate::stage::StageState::Battle);

    // 戦闘アニメサブルーチンを script_library に登録 (PaintPicture + Wait)。
    let sub = "\
戦闘アニメ_斬撃攻撃:
PaintPicture slash.bmp 100 100
Wait 5
Return
";
    let stmts = crate::data::event::parse(sub).unwrap();
    crate::event_runtime::library_append(&mut app, &stmts);
    // animation.txt: 汎用の テスト砲(攻撃) → 斬撃 (→ 戦闘アニメ_斬撃攻撃)。
    app.database_mut()
        .merge_animation_data("汎用\nテスト砲(攻撃), 斬撃\n");

    app.set_animate_battle(true);
    app.set_map_cursor(5, 6);
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));

    // スクリプト再生が起動し Wait で中断している。
    assert!(
        app.has_script_context(),
        "戦闘アニメスクリプトが起動・中断していない"
    );
    assert!(
        app.pending_timer().is_some(),
        "Wait による中断タイマが立っていない"
    );
    // PaintPicture が overlay に積まれている。
    assert!(
        !app.script_overlay().cmds.is_empty(),
        "PaintPicture が描画コマンドに積まれていない"
    );
    // スクリプト再生を優先したのでネイティブ演出は積まれない。
    assert!(
        app.battle_anim().is_none(),
        "スクリプト再生中にネイティブ演出も積まれている"
    );

    // tick でタイマを満了させるとスクリプトが再開・完了する。
    app.tick(1.0);
    assert!(
        !app.has_script_context(),
        "Wait 満了後もスクリプトが再開・完了していない"
    );
}

#[test]
fn battle_animation_frame_loop_keeps_frame_visible_through_combat() {
    // GBA クローズアップ実機相当: 戦闘解決から起動した戦闘アニメが
    // `PaintPicture; Refresh; ClearPicture; Wait` のフレームループのとき、
    // ClearPicture 遅延クリアにより各フレームが Wait 中も overlay に残ること
    // (毎フレーム空表示にならないこと) を、実際の combat 経路で検証する。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 200, 1); // 武器名 = "テスト砲"
    place_player_unit(&mut app, "Foe", 9, 9);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    app.set_stage_state(crate::stage::StageState::Battle);

    // 2 フレームのループ。各フレームで 1 枚描いて Refresh→ClearPicture→Wait。
    let sub = "\
戦闘アニメ_斬撃攻撃:
For i = 1 To 2
  PaintPicture frame.bmp 10 20 透過
  Refresh
  ClearPicture
  Wait 5
Next
Return
";
    let stmts = crate::data::event::parse(sub).unwrap();
    crate::event_runtime::library_append(&mut app, &stmts);
    app.database_mut()
        .merge_animation_data("汎用\nテスト砲(攻撃), 斬撃\n");

    app.set_animate_battle(true);
    app.set_map_cursor(5, 6);
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));

    // 1 フレーム目の Wait で中断。フレームの PaintPicture が overlay に残っている。
    assert!(
        app.pending_timer().is_some(),
        "1 フレーム目 Wait で中断のはず"
    );
    let pics = |app: &App| {
        app.script_overlay()
            .cmds
            .iter()
            .filter(|c| matches!(c, crate::DrawCmd::Picture { .. }))
            .count()
    };
    assert_eq!(
        pics(&app),
        1,
        "Wait 中はフレームが見える (ClearPicture 即時クリアなら 0 になる)"
    );

    // tick で次フレームへ。毎フレーム ClearPicture されるので累積せず常に 1 枚。
    app.tick(1.0);
    assert!(
        app.pending_timer().is_some(),
        "2 フレーム目 Wait で再度中断"
    );
    assert_eq!(pics(&app), 1, "2 フレーム目も 1 枚 (累積しない)");
}

#[test]
fn battle_animation_falls_back_to_native_without_data() {
    // animation.txt が無ければ従来どおりネイティブ演出 (battle_anim) が積まれる。
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 5, 6);
    add_weapon(&mut app, "Hero", 200, 1);
    place_player_unit(&mut app, "Foe", 9, 9);
    spawn_party(&mut app, "Foe", crate::Party::Enemy, 6, 6);
    app.set_stage_state(crate::stage::StageState::Battle);
    app.set_animate_battle(true);
    app.set_map_cursor(5, 6);
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    assert!(
        !app.has_script_context(),
        "戦闘アニメデータ無しで script 起動"
    );
    assert!(
        app.battle_anim().is_some(),
        "フォールバックのネイティブ演出が積まれていない"
    );
}
