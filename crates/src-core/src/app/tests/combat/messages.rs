//! 戦闘中の台詞のテスト。

use super::*;
use crate::combat::DefenseChoice;

/// パイロットの台詞 (`pilot_message.txt`) が原典 `Unit.Attack` の順に出る: 攻撃の台詞 →
/// 目標の被弾の台詞 → 反撃の台詞 → 援護攻撃の台詞。
#[test]
fn pilot_messages_follow_battle_flow() {
    let (mut app, ..) = setup_pilot_messages(
        "PILOT\n攻撃, 撃つぞ！\nサポートアタック, 援護する！;続け:！\n\n\
         FOE\nダメージ小, 効かんな！\n攻撃(反撃), 返すぞ！\n回避, 遅い！\n",
    );
    app.map_cursor = Some((5, 6));
    assert!(app.execute_attack(
        Some((6, 6)),
        false,
        DefenseChoice::Normal,
        AttackOptions::default()
    ));
    let msgs = app.messages().to_vec();
    let pos = |pat: &str| {
        msgs.iter()
            .position(|m| m == pat)
            .unwrap_or_else(|| panic!("{pat} が無い: {msgs:?}"))
    };
    let attack = pos("P「撃つぞ！」");
    let damaged = pos("FOE「効かんな！」");
    let counter = pos("FOE「返すぞ！」");
    let support = pos("P「援護する！」");
    // `;` はページ送り、`:` は消える。
    let support2 = pos("P「続け！」");
    assert!(
        attack < damaged && damaged < counter && counter < support && support < support2,
        "{msgs:?}"
    );
    // 援護役の攻撃の台詞は援護の台詞の後。
    assert!(
        msgs[support2..].iter().any(|m| m == "P「撃つぞ！」"),
        "{msgs:?}"
    );
    assert!(!msgs.iter().any(|m| m == "FOE「遅い！」"), "{msgs:?}");
}

/// 沈黙中のパイロットは台詞の代わりに「…………」と言い、麻痺していれば何も言わない。
#[test]
fn silenced_pilot_says_nothing_but_dots() {
    let run = |condition: &str| {
        let (mut app, hero, sup, _) =
            setup_pilot_messages("PILOT\n攻撃, 撃つぞ！\n\nFOE\n回避, 遅い！\n");
        // 援護役も同じパイロットなので援護攻撃させない。
        app.database_mut()
            .unit_by_uid_mut(&sup)
            .unwrap()
            .conditions
            .retain(|c| c.name != "援護攻撃");
        app.database_mut()
            .unit_by_uid_mut(&hero)
            .unwrap()
            .add_condition(crate::Condition::new(condition, -1));
        app.map_cursor = Some((5, 6));
        app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default(),
        );
        app.messages()
            .iter()
            .filter(|m| m.starts_with("P「"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(run("沈黙")[0], "P「…………」");
    assert!(!run("麻痺").iter().any(|m| m == "P「撃つぞ！」"));
}

/// ダイアログデータ (`pilot_dialog.txt`) はメッセージデータより先に使い、複数の話者が
/// 順に話す。非戦闘員は常に話せるが、作成されていないパイロットが話すダイアログは
/// 使わない (原典 `Dialog.IsAvailable`)。
#[test]
fn pilot_dialog_comes_before_messages() {
    let run = |dialog: &str| {
        let (mut app, _, sup, _) =
            setup_pilot_messages("PILOT\n攻撃, 撃つぞ！\n\nFOE\n回避, 遅い！\n");
        app.database_mut()
            .unit_by_uid_mut(&sup)
            .unwrap()
            .conditions
            .retain(|c| c.name != "援護攻撃");
        push_pilot_with_features(&mut app, "ロイ", Vec::new());
        for (name, text) in [
            ("Data/non_pilot.txt", "相棒\n相棒くん,aibo.bmp\n"),
            ("Data/pilot_dialog.txt", dialog),
        ] {
            crate::scenario::ingest_data_file(&mut app, name, text).expect("データファイル");
        }
        app.map_cursor = Some((5, 6));
        app.execute_attack(
            Some((6, 6)),
            false,
            DefenseChoice::Normal,
            AttackOptions::default(),
        );
        app.messages().to_vec()
    };
    let msgs =
        run("PILOT\n攻撃\nPILOT, いくぞ、相棒！\n相棒, 了解！\nシステム, -\nPILOT, 出ない台詞\n");
    let pos = |pat: &str| msgs.iter().position(|m| m == pat);
    let (a, b) = (pos("P「いくぞ、相棒！」"), pos("相棒くん「了解！」"));
    assert!(a.is_some() && a < b, "{msgs:?}");
    assert!(pos("P「撃つぞ！」").is_none(), "{msgs:?}");
    // メッセージ `-` の行でダイアログを打ち切る。
    assert!(!msgs.iter().any(|m| m.contains("出ない台詞")), "{msgs:?}");
    // 作成されていないパイロット (ロイ) が話すダイアログは使わず、メッセージデータへ。
    let msgs = run("PILOT\n攻撃\nロイ, 援護する！\n");
    assert!(msgs.iter().any(|m| m == "P「撃つぞ！」"), "{msgs:?}");
    assert!(!msgs.iter().any(|m| m.contains("援護する")), "{msgs:?}");
}
