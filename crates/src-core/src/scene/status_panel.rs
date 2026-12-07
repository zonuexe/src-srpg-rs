//! マップ画面右側のステータスパネル (カーソル位置のユニット / 地形の詳細) の表示リスト。
//!
//! 上段にターン・ステージ、中段にパイロットと機体の値、下段に武器一覧と戦闘予測を並べる。
//! 配色は原典 `Status.cs` に合わせる (地 = 明るい灰、見出し = シアン、値 = 黒、
//! 能力名 = 青、使えない武器 = 暗い赤)。

use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};
use crate::scene::frame::FrameView;
use crate::scene::map_view::{STATUS_PANEL_H, STATUS_PANEL_WIDTH, STATUS_PANEL_X, STATUS_PANEL_Y};
use crate::scene::widgets::{font, text_at, truncate_chars};
use crate::scene::Scene;
use crate::util::text::wrap_columns;

const BG: &str = "#ece9d8";
const LABEL: &str = "#0a7e8c";
const VALUE: &str = "#101010";
/// 特殊能力名 (原典 `StatusFontColorAbilityName`)。
const ABILITY: &str = "#000096";
/// 使えない武器 (原典 `StatusFontColorAbilityDisable`)。
const DISABLED: &str = "#960000";
const HEADER: &str = "#13409a";
const MUTED: &str = "#76736a";
const FRAME_DARK: &str = "#82806f";
const DIVIDER: &str = "#b9b6a3";

/// 図形を上から順に積みながら、行の位置を進める書き手。
struct Panel {
    out: Vec<Prim>,
    /// 左端・右端の文字位置と、パネルの幅。
    left: f64,
    right: f64,
    w: f64,
}

impl Panel {
    fn text(&mut self, x: f64, y: f64, s: impl Into<String>, f: &Font, color: &'static str) {
        self.out.push(text_at(
            x,
            y,
            s,
            f.clone(),
            color,
            Align::Left,
            Baseline::Top,
        ));
    }

    fn text_right(&mut self, x: f64, y: f64, s: impl Into<String>, f: &Font, color: &'static str) {
        self.out.push(text_at(
            x,
            y,
            s,
            f.clone(),
            color,
            Align::Right,
            Baseline::Top,
        ));
    }

    /// 見出し (シアン) と値 (黒) を `gap` 離して 1 行に並べる。
    fn label_value(
        &mut self,
        x: f64,
        y: f64,
        label: &str,
        gap: f64,
        value: impl Into<String>,
        f: &Font,
    ) {
        self.text(x, y, label, f, LABEL);
        self.text(x + gap, y, value, f, VALUE);
    }

    fn divider(&mut self, y: f64) {
        self.out.push(Prim::Polyline {
            points: vec![(self.left, y + 0.5), (self.right, y + 0.5)],
            color: DIVIDER.into(),
            width: 1.0,
        });
    }

    /// 2 列目の左端。
    fn col2(&self) -> f64 {
        self.left + (self.w - 12.0) / 2.0
    }
}

/// ステータスパネルの表示リスト (`clear: None`、`Layer::StatusWindow`)。
/// マップが無いときは `None` (パネル自体を出さない)。
pub fn build_status_panel_frame(view: &FrameView) -> Option<RenderFrame> {
    view.database.map.as_ref()?;
    let (ox, oy) = Scene::MapView.origin();
    let x0 = f64::from(ox) + f64::from(STATUS_PANEL_X);
    let y0 = f64::from(oy) + f64::from(STATUS_PANEL_Y);
    let w = f64::from(STATUS_PANEL_WIDTH);
    let h = f64::from(STATUS_PANEL_H);
    let mut p = Panel {
        out: Vec::new(),
        left: x0 + 6.0,
        right: x0 + w - 6.0,
        w,
    };
    // 地と、VB5 風の凹んだ枠 (外 = 暗い影、内 = 明るい縁)。
    p.out.push(Prim::FillRect {
        rect: Area::new(x0, y0, w, h),
        color: BG.into(),
    });
    p.out.push(Prim::StrokeRect {
        rect: Area::new(x0 + 1.5, y0 + 1.5, w - 3.0, h - 3.0),
        color: "#ffffff".into(),
        width: 1.0,
    });
    p.out.push(Prim::StrokeRect {
        rect: Area::new(x0 + 0.5, y0 + 0.5, w - 1.0, h - 1.0),
        color: FRAME_DARK.into(),
        width: 1.0,
    });
    body(&mut p, view, y0 + 4.0, y0 + h);
    let mut f = RenderFrame::default();
    f.extend(Layer::StatusWindow, p.out);
    Some(f)
}

#[allow(clippy::too_many_lines)]
fn body(p: &mut Panel, view: &FrameView, mut y: f64, bottom: f64) {
    let db = view.database;
    let small = font(10, false);
    let (left, right, w) = (p.left, p.right, p.w);

    // ターン / フェーズとステージ名 (控えめな見出し行)。
    p.text(
        left,
        y,
        format!("T{} {}", view.turn.number, view.turn.phase.label()),
        &small,
        MUTED,
    );
    if !view.stage.is_empty() {
        p.text_right(right, y, truncate_chars(view.stage, 9), &small, MUTED);
    }
    y += 14.0;

    let Some((cx, cy)) = view.cursor else {
        p.text(left, y + 4.0, "カーソルなし", &Font::italic(11), MUTED);
        return;
    };
    let terrain = db
        .map
        .as_ref()
        .filter(|m| cx < m.width && cy < m.height)
        .map(|m| m.cell(cx, cy).terrain_id);

    let Some(u) = db.units_at(cx, cy).next() else {
        // ユニットの居ないマス: 地形だけ (シナリオの terrain.txt = 命中・移動の判定と同じ値)。
        if let Some((tid, name)) = terrain.and_then(|t| Some((t, db.terrain_name(t)?))) {
            let f = font(11, false);
            p.label_value(left, y, "地形", 34.0, format!("{name} ({cx},{cy})"), &f);
            y += 16.0;
            let mv = format!(
                "{}  回避 {:+}%",
                db.terrain_move_cost(tid),
                db.terrain_hit_mod(tid)
            );
            p.label_value(left, y, "移動", 34.0, mv, &f);
        }
        return;
    };

    let unit_def = db.unit_by_name(&u.unit_data_name);
    let main_pilot = u.main_pilot_name();
    let pilot_data = if main_pilot.is_empty() {
        None
    } else {
        db.effective_pilot_data(main_pilot)
    };
    let pilot_inst = u
        .pilot_ids
        .first()
        .and_then(|id| db.pilot_instance_by_id(id));

    // ===== パイロット =====
    let face = 42.0;
    let face_top = y;
    if let Some(pd) = pilot_data.as_ref() {
        let hint = pd.bitmap.clone().unwrap_or_else(|| pd.nickname.clone());
        let rect = Area::new(left, face_top, face, face);
        p.out.push(Prim::Image {
            keys: vec![hint],
            rect,
            overlay: Vec::new(),
            fallback: vec![Prim::FillRect {
                rect,
                color: "#c9c6b5".into(),
            }],
        });
        p.out.push(Prim::StrokeRect {
            rect: Area::new(left + 0.5, face_top + 0.5, face, face),
            color: FRAME_DARK.into(),
            width: 1.0,
        });
    }
    // 顔の右: 名前 / レベル (撃墜数) / 気力 (性格) / SP。
    let tx = left + face + 5.0;
    let mut py = face_top;
    let pname = pilot_data
        .as_ref()
        .map_or_else(|| "(無人)".to_string(), |p| p.nickname.clone());
    p.text(tx, py, truncate_chars(&pname, 10), &font(12, true), VALUE);
    py += 13.0;
    // 撃墜数は `PilotInstance.skills` の「撃墜数 N」(`increment_kill_count` が書き戻す)。
    let level = pilot_inst.map_or(1, |pi| pi.level);
    let kills = pilot_inst.map_or(0, |pi| pi.skill_level("撃墜数"));
    p.label_value(tx, py, "Lv", 22.0, format!("{level} ({kills})"), &small);
    py += 12.0;
    let morale = match pilot_data.as_ref().and_then(|pd| pd.personality.as_deref()) {
        Some(per) if !per.is_empty() => format!("{} ({per})", u.morale),
        _ => u.morale.to_string(),
    };
    p.label_value(tx, py, "気力", 24.0, morale, &small);
    py += 12.0;
    if let Some(sp_max) = pilot_data.as_ref().and_then(|pd| pd.sp).filter(|&s| s > 0) {
        let sp_cur = pilot_inst.map_or(sp_max, |pi| pi.sp_remaining);
        p.label_value(tx, py, "SP", 22.0, format!("{sp_cur}/{sp_max}"), &small);
        py += 12.0;
    }
    y = (face_top + face).max(py) + 4.0;

    // パイロットの能力値 (2 列)・特殊能力 (青)・霊力。
    if let Some(pd) = pilot_data.as_ref() {
        let col2 = p.col2();
        for (a, av, b, bv, dy) in [
            ("格闘", pd.infight, "射撃", pd.shooting, 12.0),
            ("命中", pd.hit, "回避", pd.dodge, 12.0),
            ("技量", pd.technique, "反応", pd.intuition, 13.0),
        ] {
            p.label_value(left, y, a, 28.0, av.to_string(), &small);
            p.label_value(col2, y, b, 28.0, bv.to_string(), &small);
            y += dy;
        }
        let mut abilities: Vec<String> = pd.features.iter().map(|(n, _)| n.clone()).collect();
        if let Some(pi) = pilot_inst {
            for s in &pi.skills {
                if !abilities.iter().any(|a| a == s) {
                    abilities.push(s.clone());
                }
            }
        }
        for line in wrap_columns(&abilities.join(" "), 50).into_iter().take(2) {
            p.text(left, y, line, &small, ABILITY);
            y += 12.0;
        }
        if let Some(plana) = pilot_inst.map(|pi| pi.plana).filter(|&v| v > 0) {
            p.label_value(left, y, "霊力", 28.0, plana.to_string(), &small);
            y += 12.0;
        }
    }
    y += 2.0;
    p.divider(y);
    y += 5.0;

    // ===== 機体 =====
    if let Some(d) = unit_def {
        p.text(left, y, truncate_chars(&d.name, 20), &font(11, true), VALUE);
        y += 13.0;
        // いる地形と回避補正。
        if let Some((tid, name)) = terrain.and_then(|t| Some((t, db.terrain_name(t)?))) {
            let hit = db.terrain_hit_mod(tid);
            let eff = if hit != 0 {
                format!("  回避{hit:+}%")
            } else {
                String::new()
            };
            p.text(left, y, format!("{name}{eff}"), &small, LABEL);
            y += 13.0;
        }
        // HP / EN (値と緑のゲージ)。
        let hp_max = db.effective_max_hp(u) as f64;
        let hp_cur = (hp_max - u.displayed_damage).max(0.0);
        let en_max = db.effective_max_en(u);
        let en_cur = (en_max - u.en_consumed).max(0);
        for (label, cur, max) in [
            ("ＨＰ", hp_cur, hp_max),
            ("ＥＮ", f64::from(en_cur), f64::from(en_max)),
        ] {
            status_bar(p, y, label, cur, max);
            y += 17.0;
        }
        // 装甲 (改造・強化パーツ・ボス補正の上乗せは「基本+上乗せ」) / 運動性。
        let col2 = p.col2();
        let armor_eff = db.effective_armor(u);
        let armor_bonus = armor_eff - d.armor;
        let armor = if armor_bonus > 0 {
            format!("{}+{}", d.armor, armor_bonus)
        } else {
            armor_eff.to_string()
        };
        p.label_value(left, y, "装甲", 28.0, armor, &small);
        let mobility = db.effective_mobility(u).to_string();
        p.label_value(col2, y, "運動", 28.0, mobility, &small);
        y += 12.0;
        // タイプ (移動形態 = 基本の移動形態 + 移動系の特殊能力) / 移動力。
        let move_type = crate::data::unit::move_type_label(&d.transportation, |n| {
            d.features.iter().any(|(f, _)| f == n) || pilot_inst.is_some_and(|pi| pi.has_skill(n))
        });
        p.label_value(left, y, "ﾀｲﾌﾟ", 28.0, move_type, &small);
        p.label_value(
            col2,
            y,
            "移動",
            28.0,
            db.effective_speed(u).to_string(),
            &small,
        );
        y += 12.0;
        p.label_value(left, y, "適応", 28.0, d.adaption.as_str(), &small);
        p.label_value(col2, y, "ｻｲｽﾞ", 28.0, d.size.label(), &small);
        y += 13.0;
        let ufeatures: Vec<String> = d.features.iter().map(|(n, _)| n.clone()).collect();
        for line in wrap_columns(&ufeatures.join(" "), 50).into_iter().take(2) {
            p.text(left, y, line, &small, ABILITY);
            y += 12.0;
        }
    }

    // ===== 武器 (攻撃・射程は右揃え) と戦闘予測 =====
    // 戦闘予測は core が実際の攻撃と同じ組み立てで求めたもの (`status_panel_view`)。
    let preview = view
        .status_panel
        .as_ref()
        .and_then(|v| v.forecast.as_ref())
        .map(|f| {
            format!(
                "▶{} 命中{}% 与{}",
                truncate_chars(&f.target, 5),
                f.hit_pct,
                f.damage
            )
        });
    if let Some(d) = unit_def.filter(|d| !d.weapons.is_empty()) {
        y += 1.0;
        p.divider(y);
        y += 4.0;
        let col_pow = right - 46.0;
        let col_rng = right;
        p.text_right(col_pow, y, "攻撃", &font(10, true), HEADER);
        p.text_right(col_rng, y, "射程", &font(10, true), HEADER);
        y += 12.0;
        // 戦闘予測の行を出すときは 1 行ぶん空けておく。
        let reserve = if preview.is_some() { 13.0 } else { 3.0 };
        let panel_bottom = bottom - reserve;
        for (i, wd) in d.weapons.iter().enumerate() {
            if y + 11.0 > panel_bottom {
                p.text(left, y, "…", &small, MUTED);
                break;
            }
            let active = view.selected_weapon_idx == i + 1;
            // いま使えない (必要技能・気力・EN・残弾。判定は core) → 暗い赤。
            let disabled = view
                .status_panel
                .as_ref()
                .and_then(|v| v.weapon_firable.get(i))
                .is_some_and(|ok| !ok);
            if active {
                p.out.push(Prim::FillRect {
                    rect: Area::new(left - 2.0, y - 1.0, w - 8.0, 12.0),
                    color: "rgba(40,90,200,0.14)".into(),
                });
            }
            let color = if disabled { DISABLED } else { VALUE };
            let prefix = if active { "▶" } else { "" };
            p.text(
                left,
                y,
                format!("{prefix}{}", truncate_chars(&wd.name, 16)),
                &small,
                color,
            );
            p.text_right(col_pow, y, wd.power.to_string(), &small, color);
            let mut rng = if wd.min_range == wd.max_range {
                wd.max_range.to_string()
            } else {
                format!("{}-{}", wd.min_range, wd.max_range)
            };
            // マップ兵器 (分類に全角 Ｍ) は射程の末尾に M (原典の「1-3M」表記)。
            if wd.class.contains('Ｍ') {
                rng.push('M');
            }
            p.text_right(col_rng, y, rng, &small, color);
            y += 11.0;
        }
    }
    if let Some(line) = preview {
        p.out.push(text_at(
            left,
            bottom - 3.0,
            line,
            font(9, false),
            "#0a6a78",
            Align::Left,
            Baseline::Bottom,
        ));
    }
}

/// HP / EN の値と、その下の緑のゲージ。
fn status_bar(p: &mut Panel, y: f64, label: &str, cur: f64, max: f64) {
    let left = p.left;
    let value = format!("{}/{}", cur.round() as i64, max.round() as i64);
    p.label_value(left, y, label, 26.0, value, &font(10, false));
    let by = y + 11.0;
    let bw = p.w - 12.0;
    let bh = 4.0;
    let frac = if max <= 0.0 {
        0.0
    } else {
        (cur / max).clamp(0.0, 1.0)
    };
    p.out.push(Prim::FillRect {
        rect: Area::new(left, by, bw, bh),
        color: "#cfccba".into(),
    });
    p.out.push(Prim::FillRect {
        rect: Area::new(left, by, bw * frac, bh),
        color: "#1c9e3a".into(),
    });
    p.out.push(Prim::StrokeRect {
        rect: Area::new(left + 0.5, by + 0.5, bw - 1.0, bh - 1.0),
        color: FRAME_DARK.into(),
        width: 1.0,
    });
}
