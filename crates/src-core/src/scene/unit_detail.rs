//! 単機ステータス詳細画面 / Single-unit status detail screen.
//!
//! インターミッション「ステータス」から開く、味方ロスター 1 機ぶんの
//! 詳細ステータス画面。元 SRC の `パイロットステータス` / `ユニットステータス`
//! コマンド (`パイロットステータス.md` / `ユニットステータス.md`) に相当する。
//!
//! 従来の `PilotList` / `UnitList` は **静的データ** (`GameDatabase::pilots`/`units`)
//! を一覧する MVP だったが、本画面は **実体** (`UnitInstance` + 搭乗パイロット) の
//! 実効値 (改造段階・装備・レベル成長・状態異常込み) を 1 機単位で表示し、
//! `◀ / ▶` でロスターを巡回する。
//!
//! ロジック層 (本モジュール) はレイアウト定数と表示用ビューモデル
//! [`StatusDetail`] のみを持ち、ビューモデルの構築は [`build_status_detail`]
//! (app.rs、`GameDatabase` の実効値ヘルパを使うため) が担う。描画は
//! [`build_frame`] の表示リスト。

use super::title::Rect;
use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};
use crate::scene::widgets::{font, text_at};

// 全画面モーダル。キャンバス幅に合わせ ox=0 を保つ (描画とクリック判定の中央寄せ
// オフセットずれを避ける)。内容レイアウトは 640 幅基準で右側に余白が出るが破綻しない。
pub const UNIT_DETAIL_WIDTH: u32 = crate::CANVAS_WIDTH;
pub const UNIT_DETAIL_HEIGHT: u32 = crate::CANVAS_HEIGHT;

/// フッタのナビゲーションボタン。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailButton {
    /// 前の機体へ (◀)。
    Prev,
    /// 次の機体へ (▶)。
    Next,
    /// インターミッションへ戻る。
    Close,
}

/// 「前へ」ボタンの矩形。
pub const fn prev_button() -> Rect {
    Rect::new(16, 444, 96, 24)
}

/// 「次へ」ボタンの矩形。
pub const fn next_button() -> Rect {
    Rect::new(120, 444, 96, 24)
}

/// 「閉じる」ボタンの矩形。
pub const fn close_button() -> Rect {
    Rect::new(528, 444, 96, 24)
}

fn rect_contains(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.x + r.w as i32 && y >= r.y && y < r.y + r.h as i32
}

/// シーンローカル座標 `(x, y)` がどのボタンに当たるか。
pub fn hit_button(x: i32, y: i32) -> Option<DetailButton> {
    if rect_contains(prev_button(), x, y) {
        Some(DetailButton::Prev)
    } else if rect_contains(next_button(), x, y) {
        Some(DetailButton::Next)
    } else if rect_contains(close_button(), x, y) {
        Some(DetailButton::Close)
    } else {
        None
    }
}

// ===== 表示リスト =====

const LABEL: &str = "#54616c";
const VALUE: &str = "#102030";
/// 武器表で 1 画面に並べる行数。
const MAX_WEAPON_ROWS: usize = 5;
/// 折り返しの桁幅 (12px の文字で半角 1 桁 = 6px)。
const COLUMN_PX: f64 = 6.0;

/// 左寄せ・上下中央の文字。
fn label(x: f64, y: f64, text: impl Into<String>, font: Font, color: &'static str) -> Prim {
    text_at(x, y, text, font, color, Align::Left, Baseline::Middle)
}

/// 「見出し 値」の 1 行。
fn stat(out: &mut Vec<Prim>, x: f64, y: f64, name: &str, value: impl Into<String>) {
    out.push(label(x, y, name, font(12, false), LABEL));
    out.push(label(x + 64.0, y, value, font(12, false), VALUE));
}

/// `items` を ` / ` で繋ぎ `max_w` px で折り返す (最大 `max_lines` 行。捨てた分は
/// 最後の行の右端に「…」)。
fn wrapped(
    out: &mut Vec<Prim>,
    items: &[String],
    (x, y): (f64, f64),
    max_w: f64,
    max_lines: usize,
    color: &'static str,
) {
    const LINE_H: f64 = 18.0;
    let (lines, truncated) =
        crate::util::text::wrap_items(items, (max_w / COLUMN_PX) as usize, max_lines);
    let mut last_y = y;
    for (i, line) in lines.into_iter().enumerate() {
        last_y = y + LINE_H * i as f64;
        out.push(label(x, last_y, line, font(12, false), color));
    }
    if truncated {
        out.push(label(x + max_w - 8.0, last_y, "…", font(12, false), color));
    }
}

fn section_header(x: f64, y: f64, text: &str) -> Prim {
    label(x, y, text, font(13, true), "#2b6080")
}

/// フッタのボタン (`rect` はシーン左上から)。
fn button(out: &mut Vec<Prim>, (ox, oy): (f64, f64), rect: Rect, text: &str) {
    let (x, y) = (ox + f64::from(rect.x), oy + f64::from(rect.y));
    let (w, h) = (f64::from(rect.w), f64::from(rect.h));
    out.push(Prim::FillRect {
        rect: Area::new(x, y, w, h),
        color: "#d4dde4".into(),
    });
    out.push(Prim::StrokeRect {
        rect: Area::new(x + 0.5, y + 0.5, w - 1.0, h - 1.0),
        color: "#6b7a86".into(),
        width: 1.0,
    });
    out.push(text_at(
        x + w / 2.0,
        y + h / 2.0,
        text,
        font(12, true),
        "#1a2730",
        Align::Center,
        Baseline::Middle,
    ));
}

/// 名前と愛称 (違うときだけ括弧で添える)。
fn name_with_nickname(name: &str, nickname: &str) -> String {
    if nickname.is_empty() || nickname == name {
        name.to_string()
    } else {
        format!("{name}（{nickname}）")
    }
}

/// 単機ステータス詳細画面の表示リスト。`detail` が `None` (ロスターが空) なら
/// 案内文と「閉じる」だけ。
pub fn build_frame(detail: Option<&StatusDetail>) -> RenderFrame {
    let (ox, oy) = super::Scene::UnitDetail.origin();
    let (ox, oy) = (f64::from(ox), f64::from(oy));
    let w = f64::from(UNIT_DETAIL_WIDTH);
    let h = f64::from(UNIT_DETAIL_HEIGHT);
    let mut p = vec![
        Prim::FillRect {
            rect: Area::new(ox, oy, w, h),
            color: "#eef2f6".into(),
        },
        Prim::StrokeRect {
            rect: Area::new(ox + 0.5, oy + 0.5, w - 1.0, h - 1.0),
            color: "#44525e".into(),
            width: 1.0,
        },
    ];
    match detail {
        Some(d) => detail_body(&mut p, (ox, oy), d),
        None => {
            // ロスターが空 (本来 ステータス 項目自体が出ないが防御的に)。
            p.push(text_at(
                ox + w / 2.0,
                oy + h / 2.0,
                "表示できるユニットがいません",
                font(14, false),
                "#445",
                Align::Center,
                Baseline::Middle,
            ));
            button(&mut p, (ox, oy), close_button(), "閉じる");
        }
    }
    let mut f = RenderFrame::new(super::LETTERBOX_COLOR);
    f.extend(Layer::Background, p);
    f
}

fn detail_body(p: &mut Vec<Prim>, (ox, oy): (f64, f64), d: &StatusDetail) {
    let w = f64::from(UNIT_DETAIL_WIDTH);
    let h = f64::from(UNIT_DETAIL_HEIGHT);

    // タイトルバー
    p.push(Prim::FillRect {
        rect: Area::new(ox + 1.0, oy + 1.0, w - 2.0, 27.0),
        color: "#2b3a4a".into(),
    });
    let title = name_with_nickname(&d.unit_name, &d.unit_nickname);
    p.push(label(
        ox + 12.0,
        oy + 15.0,
        format!("ステータス  ◆ {title}  [{}]", d.party_label),
        font(14, true),
        "#fff",
    ));
    p.push(text_at(
        ox + w - 12.0,
        oy + 15.0,
        format!("{} / {}", d.index + 1, d.total),
        font(14, true),
        "#fff",
        Align::Right,
        Baseline::Middle,
    ));

    // ===== 機体 (左) =====
    let lx = ox + 16.0;
    p.push(section_header(lx, oy + 44.0, "■ 機体"));
    p.push(Prim::Image {
        keys: vec![d.unit_name.clone()],
        rect: Area::new(ox + 250.0, oy + 36.0, 48.0, 48.0),
        overlay: Vec::new(),
        fallback: Vec::new(),
    });
    let class = if d.class.is_empty() { "—" } else { &d.class };
    let lines = [
        ("クラス", class.to_string()),
        ("サイズ", format!("{}   適応 {}", d.size, d.unit_adaption)),
        ("HP", format!("{} / {}", d.hp_cur, d.hp_max)),
        ("EN", format!("{} / {}", d.en_cur, d.en_max)),
        ("装甲", format!("{}    運動性 {}", d.armor, d.mobility)),
        (
            "移動力",
            format!("{}    改造 +{}", d.speed, d.upgrade_level),
        ),
        ("士気", d.unit_morale.to_string()),
    ];
    let mut ly = oy + 68.0;
    for (name, value) in lines {
        stat(p, lx, ly, name, value);
        ly += 20.0;
    }
    p.push(label(lx, ly, "状態", font(12, false), LABEL));
    let (cond, color) = if d.conditions.is_empty() {
        ("—".to_string(), VALUE)
    } else {
        (d.conditions.join(" / "), "#b5483a")
    };
    wrapped(p, &[cond], (lx + 64.0, ly), 232.0, 2, color);

    // ===== パイロット (右) =====
    let rx = ox + 330.0;
    p.push(section_header(rx, oy + 44.0, "■ パイロット"));
    p.push(Prim::Image {
        keys: vec![d.pilot_name.clone()],
        rect: Area::new(ox + 568.0, oy + 36.0, 48.0, 48.0),
        overlay: Vec::new(),
        fallback: Vec::new(),
    });
    let mut ry = oy + 68.0;
    if d.has_pilot {
        p.push(label(
            rx,
            ry,
            name_with_nickname(&d.pilot_name, &d.pilot_nickname),
            font(12, true),
            VALUE,
        ));
        let lines = [
            ("Lv", format!("{}    Exp {}", d.level, d.exp)),
            ("SP", format!("{} / {}", d.sp_cur, d.sp_max)),
            ("格闘", format!("{}    射撃 {}", d.infight, d.shooting)),
            ("命中", format!("{}    回避 {}", d.hit, d.dodge)),
            ("技量", format!("{}    反応 {}", d.technique, d.intuition)),
            ("適応", d.pilot_adaption.clone()),
        ];
        for (name, value) in lines {
            ry += 20.0;
            stat(p, rx, ry, name, value);
        }
        ry += 22.0;
        list_row(p, (rx, ry), "精神", &d.spirit_commands, 3);
        ry += if d.spirit_commands.len() > 4 {
            56.0
        } else {
            38.0
        };
        list_row(p, (rx, ry), "技能", &d.skills, 2);
    } else {
        p.push(label(rx, ry, "（パイロット不在）", font(12, false), "#8a6"));
    }

    // ===== 武器 (下) =====
    let wy0 = oy + 308.0;
    p.push(section_header(lx, wy0, "■ 武器"));
    let rule_y = wy0 + 14.0 + 0.5;
    p.push(Prim::Polyline {
        points: vec![(lx, rule_y), (ox + w - 16.0, rule_y)],
        color: "#aab4bc".into(),
        width: 1.0,
    });
    let cols = [lx, ox + 280.0, ox + 380.0, ox + 470.0];
    let hy = wy0 + 28.0;
    for (x, title) in cols.iter().zip(["名称", "攻撃力", "射程", "弾/EN"]) {
        p.push(label(*x, hy, title, font(11, true), LABEL));
    }
    for (i, wrow) in d.weapons.iter().take(MAX_WEAPON_ROWS).enumerate() {
        let y = hy + 20.0 + 20.0 * i as f64;
        // 必要技能未達の武器はグレー表示し、名称に「技能不足」を併記する。
        let (name, color) = if wrow.usable {
            (wrow.name.clone(), VALUE)
        } else {
            (format!("{} (技能不足)", wrow.name), "#9aa0a8")
        };
        let cells = [
            name,
            wrow.power.to_string(),
            wrow.range.clone(),
            wrow.ammo.clone(),
        ];
        for (x, text) in cols.iter().zip(cells) {
            p.push(label(*x, y, text, font(12, false), color));
        }
    }
    if d.weapons.is_empty() {
        p.push(label(
            lx,
            hy + 20.0,
            "（武器なし）",
            font(12, false),
            "#8a929a",
        ));
    } else if d.weapons.len() > MAX_WEAPON_ROWS {
        p.push(label(
            lx,
            hy + 20.0 + 20.0 * MAX_WEAPON_ROWS as f64,
            format!("… 他 {} 件", d.weapons.len() - MAX_WEAPON_ROWS),
            font(12, false),
            "#8a929a",
        ));
    }

    // ===== フッタ =====
    button(p, (ox, oy), prev_button(), "◀ 前");
    button(p, (ox, oy), next_button(), "次 ▶");
    button(p, (ox, oy), close_button(), "閉じる");
    p.push(text_at(
        ox + w / 2.0,
        oy + h - 8.0,
        "◀ / ▶ で他の機体  ·  Enter / 右クリックで戻る",
        Font::italic(10),
        "#5a6b78",
        Align::Center,
        Baseline::Middle,
    ));
}

/// 「精神」「技能」の行: 見出しと、` / ` で繋いだ項目 (空なら「—」)。
fn list_row(p: &mut Vec<Prim>, (x, y): (f64, f64), name: &str, items: &[String], max_lines: usize) {
    p.push(label(x, y, name, font(12, false), LABEL));
    if items.is_empty() {
        p.push(label(x + 40.0, y, "—", font(12, false), "#234"));
    } else {
        wrapped(p, items, (x + 40.0, y), 240.0, max_lines, "#234");
    }
}

/// 1 武器ぶんの表示行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponRow {
    /// 武器名。
    pub name: String,
    /// 攻撃力 (`WeaponData.power`)。
    pub power: i64,
    /// 射程表記 (`"1"` / `"1-4"`)。
    pub range: String,
    /// 弾数 / EN 表記 (`"残3/5"` / `"EN10"` / `"-"`)。
    pub ammo: String,
    /// 必要技能 / 必要条件を満たし使用可能か。`false` なら技能不足でグレー表示する。
    pub usable: bool,
}

/// 単機詳細画面の表示用ビューモデル。表示文字列と数値のみを持つ純データで、
/// `GameDatabase` への参照は持たない (構築は [`build_status_detail`])。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDetail {
    /// ロスター内の 0 始まり位置。
    pub index: usize,
    /// ロスター総数。
    pub total: usize,

    // --- 機体 ---
    pub unit_name: String,
    pub unit_nickname: String,
    pub party_label: String,
    pub class: String,
    pub size: String,
    pub unit_adaption: String,
    pub hp_cur: i64,
    pub hp_max: i64,
    pub en_cur: i32,
    pub en_max: i32,
    pub armor: i64,
    pub mobility: i32,
    pub speed: i32,
    pub upgrade_level: i32,
    pub unit_morale: i32,
    /// 状態異常 / バフ名。空ならクリーン。
    pub conditions: Vec<String>,

    // --- パイロット ---
    /// 搭乗パイロットが居るか (無人なら以降のパイロット項目は表示しない)。
    pub has_pilot: bool,
    pub pilot_name: String,
    pub pilot_nickname: String,
    pub level: i32,
    pub exp: i32,
    pub sp_cur: i32,
    pub sp_max: i32,
    pub infight: i32,
    pub shooting: i32,
    pub hit: i32,
    pub dodge: i32,
    pub intuition: i32,
    pub technique: i32,
    pub pilot_adaption: String,
    /// 精神コマンド表記 (`"ひらめき Lv1"` 等)。
    pub spirit_commands: Vec<String>,
    /// 特殊技能 / 特殊能力名。
    pub skills: Vec<String>,

    // --- 武器 ---
    pub weapons: Vec<WeaponRow>,
}

/// ステータス詳細画面のビューモデル組み立て (盤面の実効値を表示用に整形する)。
/// `Scene::UnitDetail` で表示する単機ステータスのビューモデルを構築する。
/// `roster_pos` は味方ロスター (`status_roster`) 内の 0 始まり位置。範囲外 /
/// ロスター空なら `None`。改造段階・装備・レベル成長・状態異常込みの実効値を
/// 反映する (`GameDatabase::effective_*` / `effective_pilot_data`)。
pub fn build_status_detail(
    app: &crate::App,
    roster_pos: usize,
) -> Option<crate::scene::unit_detail::StatusDetail> {
    let roster = app.status_roster();
    let total = roster.len();
    let &unit_idx = roster.get(roster_pos)?;
    let u = app.database().unit_instances.get(unit_idx)?;
    let unit_data = app.database().unit_by_name(&u.unit_data_name)?;

    let hp_max = app.database().effective_max_hp(u);
    let hp_cur = (hp_max - u.damage).max(0);
    let en_max = app.database().effective_max_en(u);
    let en_cur = (en_max - u.en_consumed).max(0);

    // 搭乗パイロット (メイン)。無人なら has_pilot=false。
    let main_pilot = u.main_pilot_name();
    let pilot_data = if main_pilot.is_empty() {
        None
    } else {
        app.database().effective_pilot_data(main_pilot)
    };
    let pilot_inst = u
        .pilot_ids
        .first()
        .and_then(|id| app.database().pilot_instance_by_id(id));

    // 武器一覧はデータの全武器。残弾は実行時状態から読む (撃つまで状態が無いので、
    // 旧実装のように実行時状態を回すと、一度も撃っていないユニットの武器が空になる)。
    let weapons: Vec<WeaponRow> = unit_data
        .weapons
        .iter()
        .enumerate()
        .map(|(wi, wd)| {
            let range = if wd.min_range == wd.max_range {
                wd.max_range.to_string()
            } else {
                format!("{}-{}", wd.min_range, wd.max_range)
            };
            let ammo = if wd.bullet > 0 {
                format!("残{}/{}", u.bullets_left(wi, wd.bullet).max(0), wd.bullet)
            } else if wd.en_consumption > 0 {
                format!("EN{}", wd.en_consumption)
            } else {
                "-".to_string()
            };
            // 必要技能 / 必要条件のゲートのみで使用可否を判定する (has_acted / EN / 残弾
            // 等の一時的状態は閲覧画面では除外し、技能による恒久的な解禁状況のみ示す)。
            let ns = wd.necessary_skill();
            let nc = wd.necessary_condition();
            let usable = (ns.is_empty()
                || crate::necessary_skill::is_satisfied(ns, u, app.database()))
                && (nc.is_empty() || crate::necessary_skill::is_satisfied(nc, u, app.database()));
            WeaponRow {
                name: wd.name.clone(),
                power: wd.power,
                range,
                ammo,
                usable,
            }
        })
        .collect();

    let conditions: Vec<String> = u.conditions.iter().map(|c| c.name.clone()).collect();

    // パイロット項目。
    let (
        has_pilot,
        pilot_name,
        pilot_nickname,
        level,
        exp,
        sp_cur,
        sp_max,
        infight,
        shooting,
        hit,
        dodge,
        intuition,
        technique,
        pilot_adaption,
        spirit_commands,
        skills,
    ) = if let Some(pd) = pilot_data.as_ref() {
        let level = pilot_inst.map(|p| p.level).unwrap_or(1);
        let exp = pilot_inst.map(|p| p.total_exp).unwrap_or(u.total_exp);
        let sp_max = pd.sp.unwrap_or(0);
        let sp_cur = pilot_inst.map(|p| p.sp_remaining).unwrap_or(sp_max);
        let spirit_commands: Vec<String> = pd
            .spirit_commands
            .iter()
            .map(|sc| format!("{} Lv{}", sc.name, sc.level))
            .collect();
        // 特殊技能: runtime crate::PilotInstance.skills を優先し、無ければ静的特殊能力名。
        let skills: Vec<String> = if let Some(pi) = pilot_inst {
            if !pi.skills.is_empty() {
                pi.skills.clone()
            } else {
                pd.features.iter().map(|(n, _)| n.clone()).collect()
            }
        } else {
            pd.features.iter().map(|(n, _)| n.clone()).collect()
        };
        (
            true,
            pd.name.clone(),
            pd.nickname.clone(),
            level,
            exp,
            sp_cur,
            sp_max,
            pd.infight,
            pd.shooting,
            pd.hit,
            pd.dodge,
            pd.intuition,
            pd.technique,
            pd.adaption.as_str().to_string(),
            spirit_commands,
            skills,
        )
    } else {
        (
            false,
            String::new(),
            String::new(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            String::new(),
            Vec::new(),
            Vec::new(),
        )
    };

    Some(StatusDetail {
        index: roster_pos,
        total,
        unit_name: unit_data.name.clone(),
        unit_nickname: unit_data.nickname.clone(),
        party_label: u.party.short_label().to_string(),
        class: u
            .class_override
            .clone()
            .unwrap_or_else(|| unit_data.class.clone()),
        size: unit_data.size.label().to_string(),
        unit_adaption: unit_data.adaption.as_str().to_string(),
        hp_cur,
        hp_max,
        en_cur,
        en_max,
        armor: app.database().effective_armor(u),
        mobility: app.database().effective_mobility(u),
        speed: app.database().effective_speed(u),
        upgrade_level: u.upgrade_level,
        unit_morale: u.morale,
        conditions,
        has_pilot,
        pilot_name,
        pilot_nickname,
        level,
        exp,
        sp_cur,
        sp_max,
        infight,
        shooting,
        hit,
        dodge,
        intuition,
        technique,
        pilot_adaption,
        spirit_commands,
        skills,
        weapons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_inside_form() {
        for r in [prev_button(), next_button(), close_button()] {
            assert!(r.x >= 0);
            assert!(r.y >= 0);
            assert!((r.x as u32) + r.w <= UNIT_DETAIL_WIDTH);
            assert!((r.y as u32) + r.h <= UNIT_DETAIL_HEIGHT);
        }
    }

    #[test]
    fn buttons_do_not_overlap() {
        let p = prev_button();
        let n = next_button();
        let c = close_button();
        // prev と next は横並びで重ならない。
        assert!(n.x >= p.x + p.w as i32);
        // close は next より右。
        assert!(c.x >= n.x + n.w as i32);
    }

    #[test]
    fn hit_button_resolves_each_button() {
        let p = prev_button();
        assert_eq!(hit_button(p.x + 2, p.y + 2), Some(DetailButton::Prev));
        let n = next_button();
        assert_eq!(hit_button(n.x + 2, n.y + 2), Some(DetailButton::Next));
        let c = close_button();
        assert_eq!(hit_button(c.x + 2, c.y + 2), Some(DetailButton::Close));
        // ボタン外。
        assert_eq!(hit_button(0, 0), None);
        assert_eq!(hit_button(300, 100), None);
    }

    /// 描いた「閉じる」の文字の位置をクリックすると「閉じる」が選ばれる。
    #[test]
    fn drawn_close_button_is_the_clicked_one() {
        let f = build_frame(None);
        let (ox, oy) = crate::scene::Scene::UnitDetail.origin();
        let (x, y) = f
            .sorted_cmds()
            .iter()
            .find_map(|c| match &c.prim {
                Prim::Text { text, x, y, .. } if text == "閉じる" => Some((*x, *y)),
                _ => None,
            })
            .expect("閉じる が描かれる");
        assert_eq!(
            hit_button(x as i32 - ox, y as i32 - oy),
            Some(DetailButton::Close)
        );
    }
}
