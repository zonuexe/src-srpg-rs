//! 防御: 盾・バリア・フィールド・回避特性・防御属性・切り払いのテスト。

use super::*;

/// `push_combat_feature_statuses` で特徴由来の `ステルス` が予測の hit% 低下 status に
/// 合流すること。`分身`/`超回避` は (B) で実行段の回避ロールへ移行したため**合流しない**
/// (check_dodge_feature が active_features を直接読む)。
#[test]
fn combat_feature_statuses_merges_stealth_only() {
    use crate::feature::ActiveFeature;
    let mut u = crate::UnitInstance::new("X", "P", crate::Party::Enemy, 0, 0);
    u.active_features = vec![
        ActiveFeature::new("ステルス", ""),  // → status
        ActiveFeature::new("分身", ""),      // (B) 回避ロール → 合流しない
        ActiveFeature::new("超回避Lv4", ""), // (B) 回避ロール → 合流しない
        ActiveFeature::new("水上移動", ""),  // 非戦闘 → 合流しない
    ];
    let mut s = vec!["集中".to_string()]; // 既存の condition 由来 status
    push_combat_feature_statuses(&u, &mut s);
    assert!(
        s.contains(&"ステルス".to_string()),
        "有効な ステルス 特徴は status に合流するはず"
    );
    assert!(
        !s.iter().any(|x| x == "分身" || x.contains("超回避")),
        "分身/超回避 は (B) 回避ロールへ移行し status には合流しない: {s:?}"
    );
    assert!(
        !s.contains(&"水上移動".to_string()),
        "非戦闘特徴は合流しない"
    );
    assert!(s.contains(&"集中".to_string()), "既存 status は保持");
}

/// バリア / バリアLv* は (B) の実行段吸収 (apply_barrier_absorb) へ移行したため、
/// 予測の ÷2 合流 (`バリア` status push) には **乗らない**。`バリア中和` (攻撃属性) も
/// 当然除外。`バリアシールド`/フィールド系の合流は別テストで検証。
#[test]
fn barrier_feature_is_not_merged_into_predict_halving() {
    use crate::feature::ActiveFeature;
    let mut u = crate::UnitInstance::new("X", "P", crate::Party::Enemy, 0, 0);
    u.active_features = vec![
        ActiveFeature::new("バリアLv2", ""), // → (B) 吸収・(A) push しない
        ActiveFeature::new("バリア", ""),    // → (B) 吸収・(A) push しない
        ActiveFeature::new("バリア中和", ""), // 攻撃属性 → 除外
    ];
    let mut s = Vec::new();
    push_combat_feature_statuses(&u, &mut s);
    assert!(
        !s.iter().any(|x| x == "バリア"),
        "バリア/バリアLv* は (B) 吸収へ移行し予測の ÷2 には合流しない: {s:?}"
    );
}

/// (A) ÷2 合流に残るのは バリアシールド(非標準名)/盾 のみ。シールド系・超回避・分身は
/// (B) ロール、バリア/フィールド/アクティブフィールド は (B) 吸収、単独プロテクト・
/// フィールド(解説)は非機能、バリア中和は攻撃属性 なので (A) には乗らない。
#[test]
fn combat_feature_statuses_merges_shield_field_and_chougaihi() {
    use crate::feature::ActiveFeature;
    let mut u = crate::UnitInstance::new("X", "P", crate::Party::Enemy, 0, 0);
    u.active_features = vec![
        ActiveFeature::new("バリアシールドLv3", ""), // → バリア (非標準名・(A) 残置)
        ActiveFeature::new("アクティブフィールドLv3", ""), // (B) 確率吸収 → (A) 除外
        ActiveFeature::new("アクティブシールド", ""), // シールド系 → (B)・(A) 除外
        ActiveFeature::new("フィールドLv1", ""),     // (B) 確定吸収 → (A) 除外
        ActiveFeature::new("超回避Lv4", ""),         // (B) 回避ロール → (A) 除外
        ActiveFeature::new("プロテクト・フィールド", "解説 これはヘルプ文"), // 非機能 → 除外
        ActiveFeature::new("バリア中和", ""),        // 攻撃属性 → 除外
    ];
    let mut s = Vec::new();
    push_combat_feature_statuses(&u, &mut s);
    assert_eq!(
        s.iter().filter(|x| x.as_str() == "バリア").count(),
        1,
        "バリアシールド の 1 つのみ (A) ÷2 に合流: {s:?}"
    );
}

/// (B) シールド防御: Ｓ防御技能 + シールド系特殊能力で被ダメージ半減。Ｓ防御Lv16 なら
/// prob 16 >= Dice(16) で必ず発動。精/殺/浸 属性は不可。
#[test]
fn shield_defense_halves_damage_with_high_sdefense() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    // PILOT に Ｓ防御Lv16 を付与 (必ず発動)。
    if let Some(pd) = app
        .database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
    {
        pd.features.push(("Ｓ防御Lv16".into(), String::new()));
    }
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("シールド", ""));

    // 通常武器 (実) 800 ダメージ → シールド発動で ÷2 = 400。
    assert_eq!(
        app.apply_shield_defense(def_idx, "実", 800),
        400,
        "Ｓ防御Lv16+シールド で被ダメージ半減"
    );
    // 精 属性にはシールド防御不可。
    assert_eq!(
        app.apply_shield_defense(def_idx, "精", 800),
        800,
        "精 属性にはシールド防御不可"
    );
    // Ｓ防御技能が無ければ発動しない。
    let target2 = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "NOSKILL",
        crate::Party::Enemy,
        4,
        6,
    ));
    let def2 = app.database().idx_by_uid(&target2).unwrap();
    app.database_mut().unit_instances[def2]
        .active_features
        .push(crate::feature::ActiveFeature::new("シールド", ""));
    assert_eq!(
        app.apply_shield_defense(def2, "実", 800),
        800,
        "Ｓ防御技能が無ければシールド防御は発動しない"
    );
}

/// (B) 小型シールド は 2/3 に軽減 (通常武器)。
#[test]
fn small_shield_reduces_damage_to_two_thirds() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    if let Some(pd) = app
        .database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
    {
        pd.features.push(("Ｓ防御Lv16".into(), String::new()));
    }
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Hero",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("小型シールド", ""));
    // 900 → 2/3 = 600。
    assert_eq!(
        app.apply_shield_defense(def_idx, "実", 900),
        600,
        "小型シールド は 2/3 に軽減"
    );
}

/// (B) バリア吸収: バリアLv* が 1000×Lv ダメージを吸収する。完全吸収は 0。
/// 直撃 (攻撃側) / バリア中和 (防御側) で無効。対象属性が不一致なら吸収しない。
#[test]
fn barrier_absorb_blocks_up_to_thousand_times_level() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 2, 6);
    let atk_idx = first_player_uid(&app);
    let atk_idx = app.database().idx_by_uid(&atk_idx).unwrap();
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("バリアLv2", "")); // 2000 吸収・全属性

    // 1500 < 2000 → 完全吸収 0。
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "実", 1500),
        0,
        "バリアLv2 は 2000 までを完全吸収"
    );
    // 2500 > 2000 → 残 500。
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "実", 2500),
        500,
        "2000 を超えた分のみ通る"
    );
    // 直撃 (攻撃側) でバリア無効。
    app.database_mut().unit_instances[atk_idx].add_condition(crate::Condition::new("直撃", -1));
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "実", 1500),
        1500,
        "直撃 でバリアは無効"
    );
    app.database_mut().unit_instances[atk_idx].remove_condition("直撃");

    // 対象属性つきバリア (火) は不一致武器を吸収しない。
    app.database_mut().unit_instances[def_idx]
        .active_features
        .clear();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new(
            "バリアLv2",
            "炎バリア 火",
        ));
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "実", 1500),
        1500,
        "対象属性 火 のバリアは 実 武器を吸収しない"
    );
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "火", 1500),
        0,
        "対象属性 火 のバリアは 火 武器を吸収する"
    );
}

/// (B knobs) 相殺/中和: 隣接する同名 (別名一致) バリアを持つ攻撃側に対し、相殺=完全無効 /
/// 中和=攻撃側 Lv 分だけ効果減少。
#[test]
fn barrier_sousai_and_chuwa_with_adjacent_same_named() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 3, 6);
    let atk = first_player_uid(&app);
    let atk = app.database().idx_by_uid(&atk).unwrap();
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        4,
        6, // (3,6) と隣接
    ));
    let def = app.database().idx_by_uid(&target).unwrap();

    // --- 相殺 --- defender: バリアLv3=魔法障壁 … 相殺 (3000 吸収・相殺オプション)。
    app.database_mut().unit_instances[def].active_features.push(
        crate::feature::ActiveFeature::new("バリアLv3", "魔法障壁 全 0 0 相殺"),
    );
    // 攻撃側が同名 (魔法障壁) バリアを隣接所持 → 相殺で防御側バリア無効。
    app.database_mut().unit_instances[atk].active_features.push(
        crate::feature::ActiveFeature::new("バリアLv1", "魔法障壁 全 0 0"),
    );
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 2000),
        2000,
        "相殺: 隣接同名バリアで防御側バリアが無効化"
    );
    // 攻撃側が同名バリアを持たなければ通常どおり吸収 (3000>2000 → 0)。
    app.database_mut().unit_instances[atk]
        .active_features
        .clear();
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 2000),
        0,
        "攻撃側に同名バリアが無ければ通常吸収"
    );

    // --- 中和 --- defender: バリアLv3=魔法障壁 … 中和。攻撃側 バリアLv1=魔法障壁 隣接
    // → eff_lv = 3-1 = 2 → 2000 吸収。
    app.database_mut().unit_instances[def]
        .active_features
        .clear();
    app.database_mut().unit_instances[def].active_features.push(
        crate::feature::ActiveFeature::new("バリアLv3", "魔法障壁 全 0 0 中和"),
    );
    app.database_mut().unit_instances[atk].active_features.push(
        crate::feature::ActiveFeature::new("バリアLv1", "魔法障壁 全 0 0"),
    );
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 2500),
        500,
        "中和: Lv3-1=2 → 2000 吸収、残 500"
    );
}

/// (B knobs) バリア/フィールド吸収は 必要気力 と ＥＮ消費 のゲートを尊重する (忠実性)。
#[test]
fn barrier_absorb_respects_morale_and_en_gates() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 2, 6);
    let atk = first_player_uid(&app);
    let atk = app.database().idx_by_uid(&atk).unwrap();
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def = app.database().idx_by_uid(&target).unwrap();

    // フィールドLv2 (1000 吸収) だが 必要気力 130 (値の 4 番目)。
    app.database_mut().unit_instances[def].active_features.push(
        crate::feature::ActiveFeature::new("フィールドLv2", "魔法障壁 全 0 130"),
    );
    app.database_mut().unit_instances[def].morale = 100;
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 800),
        800,
        "気力 100 < 必要気力 130 で不発"
    );
    app.database_mut().unit_instances[def].morale = 130;
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 800),
        0,
        "気力 130 到達で発動 (800<1000 完全吸収)"
    );

    // ＥＮ消費 9999 (3 番目) は max EN 0 のユニットでは EN 不足で不発。
    app.database_mut().unit_instances[def]
        .active_features
        .clear();
    app.database_mut().unit_instances[def].active_features.push(
        crate::feature::ActiveFeature::new("バリアLv2", "x 全 9999 0"),
    );
    assert_eq!(
        app.apply_barrier_absorb(def, atk, "実", 800),
        800,
        "ＥＮ不足でバリア不発"
    );
}

/// (B) フィールド吸収: フィールドLv* は 500×Lv を確定吸収 (バリアの半分)。
/// 解説エントリ (値が「解説…」) は防御能力として扱わない。バリアとスタックする。
#[test]
fn field_absorbs_five_hundred_times_level_and_ignores_kaisetsu() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 2, 6);
    let atk_idx = first_player_uid(&app);
    let atk_idx = app.database().idx_by_uid(&atk_idx).unwrap();
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("フィールドLv2", "")); // 1000 吸収
                                                                        // 解説エントリは無視されること。
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new(
            "プロテクト・フィールド",
            "解説 これはヘルプ文",
        ));
    // 800 < 1000 → 完全吸収 0。
    assert_eq!(app.apply_barrier_absorb(def_idx, atk_idx, "実", 800), 0);
    // 1200 > 1000 → 残 200。
    assert_eq!(app.apply_barrier_absorb(def_idx, atk_idx, "実", 1200), 200);

    // バリアLv1 (1000) を追加するとスタックして 1000+1000=2000 吸収。
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new("バリアLv1", ""));
    assert_eq!(
        app.apply_barrier_absorb(def_idx, atk_idx, "実", 1900),
        0,
        "フィールド 1000 + バリア 1000 = 2000 吸収"
    );
}

/// (B) アクティブフィールド: Ｓ防御/16 の確率発動で 500×Lv 吸収。Ｓ防御Lv16 なら必発。
/// Ｓ防御技能が無ければ発動しない。
#[test]
fn active_field_absorbs_when_sdefense_high() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 2, 6);
    let atk_idx = first_player_uid(&app);
    let atk_idx = app.database().idx_by_uid(&atk_idx).unwrap();
    // PILOT に Ｓ防御Lv16 (必発)。
    if let Some(pd) = app
        .database_mut()
        .catalog
        .pilots
        .iter_mut()
        .find(|p| p.name == "PILOT")
    {
        pd.features.push(("Ｓ防御Lv16".into(), String::new()));
    }
    let target = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "PILOT",
        crate::Party::Enemy,
        3,
        6,
    ));
    let def_idx = app.database().idx_by_uid(&target).unwrap();
    app.database_mut().unit_instances[def_idx]
        .active_features
        .push(crate::feature::ActiveFeature::new(
            "アクティブフィールドLv3",
            "",
        )); // 1500 吸収
            // 1200 < 1500 → 完全吸収 0 (Ｓ防御Lv16 で必発)。
    assert_eq!(
        app.apply_active_field_absorb(def_idx, atk_idx, "実", 1200),
        0
    );

    // Ｓ防御技能が無い防御側では発動しない。
    let t2 = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def2",
        "NOSKILL",
        crate::Party::Enemy,
        4,
        6,
    ));
    let d2 = app.database().idx_by_uid(&t2).unwrap();
    app.database_mut().unit_instances[d2]
        .active_features
        .push(crate::feature::ActiveFeature::new(
            "アクティブフィールドLv3",
            "",
        ));
    assert_eq!(
        app.apply_active_field_absorb(d2, atk_idx, "実", 1200),
        1200,
        "Ｓ防御技能なしではアクティブフィールド不発"
    );
}

/// (B) 回避系特殊能力 (分身/超回避) の完全回避ロール check_dodge_feature。
/// 超回避Lv10 は `Lv>=Dice(10)` で必発。直撃/行動不能/気力130未満で不発。
#[test]
fn check_dodge_feature_chougaihi_and_bunshin() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Atk", 2, 6);
    let atk = first_player_uid(&app);
    let atk = app.database().idx_by_uid(&atk).unwrap();
    let t = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        3,
        6,
    ));
    let d = app.database().idx_by_uid(&t).unwrap();

    // 超回避Lv10 → Lv>=Dice(10) で必ず回避。
    app.database_mut().unit_instances[d]
        .active_features
        .push(crate::feature::ActiveFeature::new("超回避Lv10", ""));
    assert!(
        app.check_dodge_feature(d, atk, "実"),
        "超回避Lv10 は必ず回避するはず"
    );
    // 直撃 (攻撃側) で回避無効。
    app.database_mut().unit_instances[atk].add_condition(crate::Condition::new("直撃", -1));
    assert!(!app.check_dodge_feature(d, atk, "実"), "直撃 で回避は無効");
    app.database_mut().unit_instances[atk].remove_condition("直撃");
    // 行動不能系 (麻痺) で能動回避不可。
    app.database_mut().unit_instances[d].add_condition(crate::Condition::new("麻痺", 3));
    assert!(
        !app.check_dodge_feature(d, atk, "実"),
        "麻痺 (行動不能) で回避不可"
    );
    app.database_mut().unit_instances[d].remove_condition("麻痺");

    // 分身は気力130未満では発動しない (既定気力100)。
    app.database_mut().unit_instances[d].active_features.clear();
    app.database_mut().unit_instances[d]
        .active_features
        .push(crate::feature::ActiveFeature::new("分身", ""));
    assert_eq!(app.database().unit_instances[d].morale, 100);
    assert!(
        !app.check_dodge_feature(d, atk, "実"),
        "分身は気力130未満で不発"
    );
}

/// (B) ＥＣＭ エリア補正: 防御側周囲の味方 ＥＣＭ で命中低下、攻撃側の味方 ＥＣＭ で相殺。
/// ホーミング `Ｈ` 武器は影響 2 倍。
#[test]
fn ecm_aura_reduces_hit_from_nearby_allies() {
    use crate::feature::ActiveFeature;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    // 防御側 (敵) を (5,5)、攻撃側 (味方) を遠方 (5,9) に配置。
    let d = app.database_mut().register_unit(crate::UnitInstance::new(
        "Def",
        "DP",
        crate::Party::Enemy,
        5,
        5,
    ));
    let d = app.database().idx_by_uid(&d).unwrap();
    let a = app.database_mut().register_unit(crate::UnitInstance::new(
        "Atk",
        "AP",
        crate::Party::Player,
        5,
        9,
    ));
    let a = app.database().idx_by_uid(&a).unwrap();

    // ＥＣＭ 機が居なければ補正なし。
    assert_eq!(app.ecm_hit_mult(d, a, "実"), 1.0);

    // 防御側の味方 (敵) が ＥＣＭLv4 を持って隣接 (6,5)。
    let mut jam = crate::UnitInstance::new("Jam", "JP", crate::Party::Enemy, 6, 5);
    jam.active_features
        .push(ActiveFeature::new("ＥＣＭLv4", ""));
    app.database_mut().register_unit(jam);
    // 通常武器: (100-5×4)/100 = 0.8。
    assert!((app.ecm_hit_mult(d, a, "実") - 0.8).abs() < 1e-9);
    // ホーミング Ｈ: (100-10×4)/100 = 0.6。
    assert!((app.ecm_hit_mult(d, a, "Ｈ") - 0.6).abs() < 1e-9);

    // 攻撃側の味方 (味方) が同 Lv の ＥＣＭ を防御側付近 (4,5) に持つと相殺 → 1.0。
    let mut jammer = crate::UnitInstance::new("CJam", "CP", crate::Party::Player, 4, 5);
    jammer
        .active_features
        .push(ActiveFeature::new("ＥＣＭLv4", ""));
    app.database_mut().register_unit(jammer);
    assert_eq!(app.ecm_hit_mult(d, a, "実"), 1.0, "攻撃側 ＥＣＭ で相殺");
}

/// 切り払い: 高レベルの防御側は格闘攻撃を切り払う (確率 prob=2×防御Lv−攻撃Lv、Dice 1..32)。
/// 射撃 (近接でない) は切り払い対象外。
#[test]
fn parry_nullifies_melee_for_skilled_defender() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Swordsman", 2, 6);
    // 攻撃側用に 切り払いなしの別パイロット Brute を作る。
    {
        let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
        p.name = "Brute".into();
        p.nickname = "Brute".into();
        p.features = vec![];
        app.database_mut().catalog.pilots.push(p);
    }
    let attacker = app.database_mut().register_unit(crate::UnitInstance::new(
        "Swordsman",
        "Brute",
        crate::Party::Enemy,
        3,
        6,
    ));
    // Swordsman の搭乗者 PILOT に 切り払いLv16 (prob 2×16=32 → 必ず発動)。
    {
        let p = app
            .database_mut()
            .catalog
            .pilots
            .iter_mut()
            .find(|p| p.name == "PILOT")
            .unwrap();
        p.features.push(("切り払いLv16".into(), String::new()));
    }
    let def_uid = first_player_uid(&app);
    let def_idx = app.database().idx_by_uid(&def_uid).unwrap();
    let atk_idx = app.database().idx_by_uid(&attacker).unwrap();
    assert_eq!(app.unit_parry_level(def_idx), 16, "防御側 切り払いLv16");
    assert_eq!(app.unit_parry_level(atk_idx), 0, "攻撃側 切り払いなし");
    assert!(
        app.roll_parry(atk_idx, def_idx, "武"),
        "格闘攻撃 (武) を切り払う"
    );
    assert!(
        !app.roll_parry(atk_idx, def_idx, "射"),
        "射撃は切り払い対象外"
    );
}

/// 見切り (特殊防御発動 SpecialPower): 切り払いを必ず成功させる。攻撃側 Lv が高く
/// 通常なら発動率が負 (絶対に切り払えない) でも、見切りがあれば必ず切り払う。
#[test]
fn foresight_guarantees_parry() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Swordsman", 2, 6);
    // 攻撃側: 切り払いLv16 の別パイロット (防御側 Lv1 では prob=2-16=-14 → 通常は不発)。
    {
        let mut p = app.database().pilot_by_name("PILOT").unwrap().clone();
        p.name = "Master".into();
        p.nickname = "Master".into();
        p.features = vec![("切り払いLv16".into(), String::new())];
        app.database_mut().catalog.pilots.push(p);
    }
    let attacker = app.database_mut().register_unit(crate::UnitInstance::new(
        "Swordsman",
        "Master",
        crate::Party::Enemy,
        3,
        6,
    ));
    // 防御側 PILOT に 切り払いLv1 (低レベル)。
    {
        let p = app
            .database_mut()
            .catalog
            .pilots
            .iter_mut()
            .find(|p| p.name == "PILOT")
            .unwrap();
        p.features.push(("切り払いLv1".into(), String::new()));
    }
    let def_uid = first_player_uid(&app);
    let def_idx = app.database().idx_by_uid(&def_uid).unwrap();
    let atk_idx = app.database().idx_by_uid(&attacker).unwrap();

    // 見切り無し: prob = 2×1 − 16 = −14 → 乱数 (1..32) 未満で必ず不発。
    assert!(
        !app.roll_parry(atk_idx, def_idx, "武"),
        "見切り無し・高 Lv 攻撃には切り払えない"
    );
    // 見切り付与: prob=32 で必ず切り払う。
    app.database_mut().unit_instances[def_idx].add_condition(crate::Condition::new("見切り", 1));
    assert!(
        app.roll_parry(atk_idx, def_idx, "武"),
        "見切りがあれば必ず切り払う"
    );
    // 見切りでも切り払い不可武器 (射撃) は無効。
    assert!(
        !app.roll_parry(atk_idx, def_idx, "射"),
        "見切りでも射撃は切り払い対象外"
    );
}

/// 防御特性 (耐性 ÷2 / 無効化 0 / 吸収 -1/2) を与ダメージへ適用。弱点/有効が一致すると不適用。
#[test]
fn defense_attributes_modify_damage() {
    use crate::feature::ActiveFeature;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Tank", 2, 6);
    let idx = app.database().idx_by_uid(&first_player_uid(&app)).unwrap();
    let set = |app: &mut App, feats: Vec<ActiveFeature>| {
        app.database_mut().unit_instances[idx].active_features = feats;
    };
    // 属性なし → 変化なし。
    assert_eq!(app.defense_attribute_damage(idx, "火 実", 100), 100);
    // 耐性=火 → ÷2。非一致 (氷) は変化なし。
    set(&mut app, vec![ActiveFeature::new("耐性", "火")]);
    assert_eq!(app.defense_attribute_damage(idx, "火 実", 100), 50);
    assert_eq!(app.defense_attribute_damage(idx, "氷 実", 100), 100);
    // 無効化=火 → 0。
    set(&mut app, vec![ActiveFeature::new("無効化", "火")]);
    assert_eq!(app.defense_attribute_damage(idx, "火 実", 100), 0);
    // 吸収=火 → -50 (回復)。
    set(&mut app, vec![ActiveFeature::new("吸収", "火")]);
    assert_eq!(app.defense_attribute_damage(idx, "火 実", 100), -50);
    // 弱点優先: 弱点=火 があれば耐性は適用しない (与ダメ変化なし)。
    set(
        &mut app,
        vec![
            ActiveFeature::new("弱点", "火"),
            ActiveFeature::new("耐性", "火"),
        ],
    );
    assert_eq!(app.defense_attribute_damage(idx, "火 実", 100), 100);
}

/// マップ攻撃も通常戦闘と同じく防御特性 (無効化/耐性/吸収) を反映する
/// (`event_runtime::map_attack`)。火属性マップ攻撃に対し 無効化=火 の敵は 0 ダメージで
/// 生存し、特性なしの敵は被弾する (以前はマップ攻撃だけ防御特性が抜けていた)。
#[test]
fn mapattack_applies_defense_attributes() {
    use crate::feature::ActiveFeature;
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Attacker", 5, 5);
    // 攻撃側に火属性の高威力武器を付与。
    {
        let ud = app
            .database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|d| d.name == "Attacker")
            .unwrap();
        ud.weapons.push(crate::data::unit::WeaponData {
            name: "FireCannon".into(),
            power: 8000,
            min_range: 1,
            max_range: 3,
            precision: 0,
            bullet: -1,
            en_consumption: 0,
            necessary_morale: 0,
            adaption: "AAAA".into(),
            critical: 0,
            class: "火".into(),
            extras: Vec::new(),
        });
    }
    // 無効化=火 の敵 (生存するはず) と 特性なしの敵 (被弾するはず) を area 内に配置。
    let nullify_uid = app.database_mut().register_unit(crate::UnitInstance::new(
        "Attacker",
        "PILOT",
        crate::Party::Enemy,
        6,
        5,
    ));
    app.database_mut()
        .unit_by_uid_mut(&nullify_uid)
        .unwrap()
        .active_features = vec![ActiveFeature::new("無効化", "火")];
    let plain_uid = app.database_mut().register_unit(crate::UnitInstance::new(
        "Attacker",
        "PILOT",
        crate::Party::Enemy,
        6,
        4,
    ));
    // スクリプト経路 (is_event=true) でマップ攻撃を実行。
    let shooter = app
        .database()
        .unit_instances
        .iter()
        .find(|u| u.party == crate::Party::Player)
        .map(|u| u.uid.clone())
        .unwrap();
    app.execute_map_attack(&shooter, "FireCannon", 6, 5, true);
    // 無効化=火 の敵は 0 ダメージで生存。
    let nullified = app.database().unit_by_uid(&nullify_uid);
    assert!(
        nullified.is_some(),
        "無効化=火 の敵はマップ火属性攻撃で撃破されない"
    );
    assert_eq!(
        nullified.unwrap().damage,
        0,
        "無効化=火 でマップ火属性攻撃は 0 ダメージ"
    );
    // 対照: 特性なしの敵は被弾する (撃破で除去 or ダメージ > 0)。
    let plain_hit = app
        .database()
        .unit_by_uid(&plain_uid)
        .map(|u| u.damage > 0)
        .unwrap_or(true);
    assert!(plain_hit, "特性なしの敵はマップ攻撃で被弾する (対照)");
}

/// 防御特性の属性照合は字単位の**部分一致** (VB5 `InStrNotNest`)。無空白複合 class
/// ("格実火") も弱点/耐性 "火" に一致する (旧 `split_whitespace` 完全一致では非一致で
/// 防御特性が事実上機能していなかった)。併せて弱点検出 (装甲半減トリガ) を確認。
#[test]
fn defense_attr_substring_matching_and_weakness_detection() {
    use crate::feature::ActiveFeature;
    // 純関数 defense_attr_matches の字単位照合。
    assert!(
        App::defense_attr_matches("格実火", "火"),
        "複合 class が弱点 火 に部分一致"
    );
    assert!(!App::defense_attr_matches("格実水", "火"));
    assert!(
        App::defense_attr_matches("格実火", "火地獣"),
        "弱点リストのいずれかに一致"
    );
    assert!(App::defense_attr_matches("射", "全"), "全=常に一致");
    assert!(
        App::defense_attr_matches("格実火", "物"),
        "物=魔/精 でなければ一致"
    );
    assert!(
        !App::defense_attr_matches("魔術火", "物"),
        "物 は 魔 武器に不一致"
    );
    assert!(!App::defense_attr_matches("射", ""), "空リストは不一致");
    // 魔 属性例外: 魔武/魔突/魔接/魔銃/魔実 武器には「魔」防御特性が効かない。
    assert!(
        !App::defense_attr_matches("魔武", "魔"),
        "魔武 武器は 魔 防御特性に不一致 (免除)"
    );
    assert!(
        App::defense_attr_matches("魔術火", "魔"),
        "魔術 (非 魔X) は 魔 防御特性に一致"
    );
    assert!(
        App::defense_attr_matches("武魔", "魔"),
        "逆順 武魔 は免除されず一致"
    );

    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Tank", 2, 6);
    let idx = app.database().idx_by_uid(&first_player_uid(&app)).unwrap();
    // 耐性=火 → 無空白複合武器 "格実火" のダメージ半減 (旧実装は非一致で素通りだった)。
    app.database_mut().unit_instances[idx].active_features = vec![ActiveFeature::new("耐性", "火")];
    assert_eq!(app.defense_attribute_damage(idx, "格実火", 1000), 500);
    // 弱点=火 検出 (装甲半減のトリガ)。
    app.database_mut().unit_instances[idx].active_features = vec![ActiveFeature::new("弱点", "火")];
    assert!(
        app.weapon_hits_weakness(idx, "格実火"),
        "弱点 火 が複合 火武器に該当"
    );
    assert!(!app.weapon_hits_weakness(idx, "格実水"));
    // 一時付加 condition `弱点:火` も検出。
    app.database_mut().unit_instances[idx].active_features = vec![];
    app.database_mut().unit_instances[idx]
        .conditions
        .push(crate::condition::Condition::new("弱点:火", 3));
    assert!(
        app.weapon_hits_weakness(idx, "格実火"),
        "一時付加 弱点:火 も該当"
    );
    // 吸収検出 (装甲無視のトリガ): 吸収=水 は 水武器に該当、有効=水 で打ち消される。
    app.database_mut().unit_instances[idx].conditions.clear();
    app.database_mut().unit_instances[idx].active_features = vec![ActiveFeature::new("吸収", "水")];
    assert!(
        app.weapon_hits_absorb(idx, "魔術水"),
        "吸収 水 が 水武器に該当"
    );
    assert!(
        !app.weapon_hits_absorb(idx, "魔術火"),
        "非一致 (火) は不該当"
    );
    app.database_mut().unit_instances[idx].active_features = vec![
        ActiveFeature::new("吸収", "水"),
        ActiveFeature::new("有効", "水"),
    ];
    assert!(
        !app.weapon_hits_absorb(idx, "魔術水"),
        "有効=水 が吸収を打ち消す"
    );
}

/// `防御` を選んでもダメージが半減しない例外 (原典 `Unit.Attack`「防御＆かばう時は
/// ダメージを半減」の条件): 殺 属性の武器、`防御不可` を持つ防御側、無防備 (捨て身)
/// の防御側。乱数列は同じなので、半減する場合のちょうど 2 倍 (端数 1 まで) になる。
#[test]
fn defense_does_not_halve_against_exceptions() {
    fn defended_damage(tweak: impl FnOnce(&mut App, &str)) -> i64 {
        let mut app = App::new();
        enter_mapview_with_demo_map(&mut app);
        place_player_unit(&mut app, "Hero", 2, 6);
        add_weapon(&mut app, "Hero", 1500, 3);
        register_enemy_data(&mut app, "Foe");
        app.database_mut()
            .catalog
            .units
            .iter_mut()
            .find(|u| u.name == "Foe")
            .unwrap()
            .hp = 100_000;
        let foe = spawn_enemy(&mut app, "Foe", 3, 6);
        let hero = first_player_uid(&app);
        app.database_mut()
            .unit_by_uid_mut(&hero)
            .unwrap()
            .add_condition(crate::Condition::new("必中", -1));
        tweak(&mut app, &foe);
        app.script_attack(&hero, "テスト砲", &foe, "防御");
        app.database().unit_by_uid(&foe).unwrap().damage
    }
    let halved = defended_damage(|_, _| {});
    assert!(halved > 0);
    let assert_full = |label: &str, full: i64| {
        assert!(
            full == halved * 2 || full == halved * 2 + 1,
            "{label}: 防御でも半減しないはず (半減 {halved} / 実際 {full})"
        );
    };
    assert_full(
        "殺 属性",
        defended_damage(|app, _| {
            app.database_mut()
                .catalog
                .units
                .iter_mut()
                .find(|u| u.name == "Hero")
                .unwrap()
                .weapons
                .last_mut()
                .unwrap()
                .class = "殺".into();
        }),
    );
    assert_full(
        "防御不可",
        defended_damage(|app, foe| {
            app.database_mut()
                .unit_by_uid_mut(foe)
                .unwrap()
                .active_features
                .push(crate::feature::ActiveFeature::new("防御不可", ""));
        }),
    );
    assert_full(
        "捨て身",
        defended_damage(|app, foe| {
            app.database_mut()
                .unit_by_uid_mut(foe)
                .unwrap()
                .add_condition(crate::Condition::new("捨て身", -1));
        }),
    );
}

/// 回帰: 吸収 (負のダメージ) で損傷が 0 未満 (HP が最大値超え) にならない
/// (原典 `Unit.HP` は 0..=MaxHP に丸める)。
#[test]
fn apply_damage_never_goes_below_zero() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "Hero", 2, 6);
    let idx = 0;
    app.database_mut().unit_instances[idx].damage = 10;
    let out = app.apply_damage(idx, 100, -50);
    assert_eq!(app.database().unit_instances[idx].damage, 0);
    assert!(matches!(
        out,
        super::super::battle::DamageOutcome::Survived { .. }
    ));
}
