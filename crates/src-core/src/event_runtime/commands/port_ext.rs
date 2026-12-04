//! `.eve` コマンド: 本移植独自の書式。
//!
//! - テスト・サンプル用の DSL: `Stage` / `Message` / `MapSize` / `SetTile` / `Weapon` /
//!   `Place` / `Turn` / `Briefing` / `Start`。
//! - 原典 `Pilot` / `Unit` のインスタンス化書式 (本移植の拡張引数を含む)。
//!
//! 原典のコマンドと違い、名前は大文字小文字を区別して照合する。カテゴリ別の
//! [`dispatch`](super::dispatch) で見つからなかったときだけ試す。

use super::*;

/// このモジュールが扱うコマンド名 (大文字小文字を区別する)。
pub(in crate::event_runtime) const NAMES: &[&str] = &[
    "Stage", "Message", "MapSize", "SetTile", "Pilot", "Unit", "Weapon", "Place", "Turn",
    "Briefing", "Start",
];

pub(in crate::event_runtime) fn exec(
    app: &mut App,
    c: &Cmd,
    name: &str,
) -> Option<Result<usize, ScriptError>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(run(app, c, name))
}

fn run(app: &mut App, c: &Cmd, name: &str) -> Result<usize, ScriptError> {
    let Cmd {
        xargs, line, pc, ..
    } = *c;
    match name {
        "Stage" => {
            let v = expect_arg(xargs, 0, line, "Stage <name>")?;
            app.set_stage(v.to_string());
        }
        "Message" => {
            let v = expect_arg(xargs, 0, line, "Message <text>")?;
            app.push_message(v.to_string());
        }
        "MapSize" => {
            let w = parse_u32(xargs, 0, line)?;
            let h = parse_u32(xargs, 1, line)?;
            app.database_mut().replace_map(MapData::new(w, h));
        }
        "SetTile" => {
            if xargs.len() < 3 {
                return Err(err(line, "SetTile 命令は 3 引数必要 (x y terrain_id)。"));
            }
            // 座標/地形 ID は式評価 (`For y .../For x ... SetTile x y t` のループ変数対応)。
            let x = eval_coord_u32(xargs, 0);
            let y = eval_coord_u32(xargs, 1);
            let tid = eval_coord_u32(xargs, 2);
            let Some(map) = app.database_mut().map.as_mut() else {
                return Err(err(line, "SetTile より前に MapSize が必要。"));
            };
            if x >= map.width || y >= map.height {
                return Err(err(line, "SetTile 座標がマップ外。"));
            }
            map.set_cell(
                x,
                y,
                MapCell {
                    terrain_id: tid,
                    bitmap_no: 0,
                },
            );
        }
        "Pilot" => {
            // SRC `Pilotコマンド.md` のイベント命令本来の書式は
            //   Pilot name level [ID]
            // ロード済みデータから name を level (味方) で作成する。`Unit name
            // [rank]` と対になる隊列構築イディオム (Unit / Pilot / Ride)。
            // 12 引数以上のときだけ旧来のデータ定義形式 (PilotData push) として
            // 後方互換で扱う (実シナリオではほぼ出現しない)。
            if xargs.len() >= 12 {
                let pilot = PilotData {
                    spirit_commands: Vec::new(),
                    name: xargs[0].clone(),
                    nickname: xargs[1].clone(),
                    kana_name: xargs[1].clone(),
                    sex: Sex::parse(&xargs[2]).unwrap_or(Sex::Unspecified),
                    class: xargs[3].clone(),
                    adaption: Adaption::parse(&xargs[4])
                        .ok_or_else(|| err(line, "Pilot.Adaption は 4 文字 ASCII。"))?,
                    exp_value: parse_i32_at(&xargs[5], line)?,
                    infight: parse_i32_at(&xargs[6], line)?,
                    shooting: parse_i32_at(&xargs[7], line)?,
                    hit: parse_i32_at(&xargs[8], line)?,
                    dodge: parse_i32_at(&xargs[9], line)?,
                    intuition: parse_i32_at(&xargs[10], line)?,
                    technique: parse_i32_at(&xargs[11], line)?,
                    personality: None,
                    sp: None,
                    bgm: None,
                    bitmap: None,
                    features: Vec::new(),
                };
                app.database_mut().catalog.pilots.push(pilot);
                return Ok(pc + 1);
            }
            // インスタンス書式: Pilot name level [ID]
            if xargs.is_empty() {
                return Err(err(line, "Pilot 命令は name level が必要。"));
            }
            let name = xargs[0].to_string();
            // レベルは原典どおり `GetArgAsLong`。
            let level = c.long(app, 1).map_or(1, |n| n as i32);
            // データ名 / 通称から PilotData を解決して runtime インスタンスを作成。
            let data_name = app
                .database()
                .catalog
                .pilots
                .iter()
                .find(|p| p.name == name || p.nickname == name)
                .map(|p| p.name.clone());
            if let Some(dn) = data_name {
                if !app
                    .database()
                    .pilot_instances
                    .iter()
                    .any(|p| p.pilot_data_name == dn)
                {
                    app.database_mut().create_pilot_instance(&dn, &dn);
                }
                if let Some(pi) = app
                    .database_mut()
                    .pilot_instances
                    .iter_mut()
                    .find(|p| p.pilot_data_name == dn)
                {
                    pi.level = level.clamp(1, 999);
                }
            }
        }
        "Unit" => {
            // `Unit` には 2 つの書式がある:
            //  1. データ定義形式 (14+ 引数):
            //     Unit Name Class PilotNum ItemNum Trans Speed Size Value Exp HP EN Armor Mob Adaption
            //  2. インスタンス化形式 (`Unit name [level]` — 1〜2 引数):
            //     既存ユニットデータをカレントユニットとして生成し、後続の
            //     `Pilot` / `Ride` で搭乗員を組み立てる SRC の隊列構築イディオム。
            //
            // 短い形式 (`Unit <name> [rank]`) は既存ユニットデータを 1 体
            // インスタンス化して **カレントユニット** に設定する。SRC の
            // `UList.Add(uname, rank, "味方")` + `Event.SelectedUnitForEvent = u`
            // に対応。生成ユニットは未配置 (off_map) の Player ユニットで、
            // 後続の `Ride <pilot>` (unit 省略形) がここに搭乗員を載せる。
            // スパロボ戦記 の `乗せ換え処理` 等が `Unit 仮ユニット 0` を使う。
            if xargs.len() < 14 {
                if let Some(name_arg) = xargs.first() {
                    let unit_data_name = name_arg.to_string();
                    let mut inst =
                        UnitInstance::new(unit_data_name, String::new(), Party::Player, 0, 0);
                    inst.off_map = true;
                    // ランク (改造段階) は原典どおり `GetArgAsLong`。特殊能力・アビリティの
                    // 実行時状態は他の生成経路と同じく初期化する。
                    inst.upgrade_level = c.long(app, 1).unwrap_or(0).max(0) as i32;
                    populate_active_features(&mut inst, app);
                    let uid = app.database_mut().register_unit(inst);
                    app.set_selected_unit_for_event(uid);
                }
                return Ok(pc + 1);
            }
            let size =
                Size::parse(&xargs[6]).ok_or_else(|| err(line, "Unit.Size は XL/LL/L/M/S/SS。"))?;
            let unit = UnitData {
                abilities: Vec::new(),
                name: xargs[0].clone(),
                kana_name: xargs[0].clone(),
                nickname: xargs[0].clone(),
                class: xargs[1].clone(),
                pilot_num: parse_i32_at(&xargs[2], line)?,
                item_num: parse_i32_at(&xargs[3], line)?,
                transportation: xargs[4].clone(),
                speed: parse_i32_at(&xargs[5], line)?,
                size,
                value: parse_i64_at(&xargs[7], line)?,
                exp_value: parse_i32_at(&xargs[8], line)?,
                hp: parse_i64_at(&xargs[9], line)?,
                en: parse_i32_at(&xargs[10], line)?,
                armor: parse_i64_at(&xargs[11], line)?,
                mobility: parse_i32_at(&xargs[12], line)?,
                adaption: Adaption::parse(&xargs[13])
                    .ok_or_else(|| err(line, "Unit.Adaption は 4 文字 ASCII。"))?,
                bitmap: String::new(),
                weapons: Vec::new(),
                features: Vec::new(),
            };
            app.database_mut().catalog.units.push(unit);
        }
        "Weapon" => {
            // Weapon UnitName WeaponName Power MinRange MaxRange Precision Bullet
            if xargs.len() < 7 {
                return Err(err(line, "Weapon 命令は 7 引数必要。"));
            }
            let wd = crate::data::unit::WeaponData {
                name: xargs[1].clone(),
                power: parse_i64_at(&xargs[2], line)?,
                min_range: parse_i32_at(&xargs[3], line)?,
                max_range: parse_i32_at(&xargs[4], line)?,
                precision: parse_i32_at(&xargs[5], line)?,
                bullet: parse_i32_at(&xargs[6], line)?,
                en_consumption: 0,
                necessary_morale: 0,
                adaption: String::new(),
                critical: 0,
                class: String::new(),
                extras: Vec::new(),
            };
            let unit_name = &xargs[0];
            let pos = app
                .database()
                .catalog
                .units
                .iter()
                .position(|u| u.name == *unit_name)
                .ok_or_else(|| err(line, "Weapon: 対象 Unit が未定義。"))?;
            app.database_mut().catalog.units[pos].weapons.push(wd);
        }
        "Place" => {
            // Place UnitName PilotName Party X Y
            if xargs.len() < 5 {
                return Err(err(line, "Place 命令は 5 引数必要。"));
            }
            let unit_data_name = xargs[0].clone();
            let party = parse_party(&xargs[2], line)?;
            // 座標は式評価 (ループ変数/算術式対応)。
            let x = eval_coord_u32(xargs, 3);
            let y = eval_coord_u32(xargs, 4);
            let mut inst = UnitInstance::new(unit_data_name.clone(), xargs[1].clone(), party, x, y);
            populate_active_features(&mut inst, app);
            app.database_mut().register_unit(inst);
        }
        "Turn" => {
            let n = parse_u32(xargs, 0, line)?;
            app.set_turn_number(n);
        }
        "Briefing" => {
            let v = expect_arg(xargs, 0, line, "Briefing <text>")?;
            app.set_briefing(v.to_string());
        }
        "Start" => {
            // Briefing/Sortie を飛ばして Battle に直行する .eve コマンド。
            // シナリオによってはブリーフィングを使わず即戦闘に入る場合用。
            app.set_stage_state(crate::stage::StageState::Battle);
        }
        _ => unreachable!("NAMES に無い名前: {name}"),
    }
    Ok(pc + 1)
}
