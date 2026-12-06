//! 複数の画面が使う描画部品 / Shared widgets.
//!
//! どれも図形列 (`Vec<Prim>`) を返すだけで、層には積まない。呼び出し側が自分の層に
//! [`RenderFrame::extend`](crate::render::RenderFrame::extend) で積む
//! (まだ表示リストに移していない src-web の画面は `render_frame::draw_prims` で描く)。

use crate::db::GameDatabase;
use crate::render::{Align, Area, Baseline, Font, Prim};
use crate::scene::configuration::LabelledControl;
use crate::scene::title::Rect;

/// 左上揃えの文字 1 つ。
pub fn text_at(
    x: f64,
    y: f64,
    text: impl Into<String>,
    font: Font,
    color: &'static str,
    align: Align,
    baseline: Baseline,
) -> Prim {
    Prim::Text {
        x,
        y,
        text: text.into(),
        font,
        color: color.into(),
        align,
        baseline,
    }
}

pub const fn font(size_px: u32, bold: bool) -> Font {
    Font::new(size_px, bold)
}

/// 先頭 `max_chars` 文字だけを残す (表の列に収めるための切り詰め)。
pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

/// VB5 のモーダルダイアログ枠 (灰色の地・浮き出し枠・青いタイトルバー)。
pub fn vb_dialog(rect: Area, caption: &str) -> Vec<Prim> {
    let Area { x, y, w, h } = rect;
    let bar_h = 16.0;
    vec![
        Prim::FillRect {
            rect,
            color: "#c0c0c0".into(),
        },
        // 浮き出し枠: 上・左は明るく、下・右は暗く。
        Prim::Polyline {
            points: vec![(x, y + h), (x, y), (x + w, y)],
            color: "#ffffff".into(),
            width: 1.0,
        },
        Prim::Polyline {
            points: vec![(x + w, y), (x + w, y + h), (x, y + h)],
            color: "#404040".into(),
            width: 1.0,
        },
        // タイトルバー (Windows 9x 風の青)。
        Prim::FillRect {
            rect: Area::new(x + 2.0, y + 2.0, w - 4.0, bar_h),
            color: "#000080".into(),
        },
        text_at(
            x + 6.0,
            y + 2.0 + bar_h / 2.0,
            caption,
            font(11, true),
            "#ffffff",
            Align::Left,
            Baseline::Middle,
        ),
    ]
}

/// 戦闘窓に出す 1 機ぶんの値 (顔・機体画像の素材名、Lv・気力・HP/EN・名前)。
#[derive(Debug, Clone, PartialEq)]
pub struct CombatantHud {
    /// パイロット顔の素材名 (bitmap → 愛称)。
    pub face: String,
    /// 機体画像の素材名 (UnitData.bitmap → unit_data_name。マップ描画と同じ順)。
    pub sprite: String,
    /// パイロット愛称 (反撃窓の「機体 パイロット」行)。
    pub name: String,
    /// 機体名 (同上)。
    pub unit: String,
    pub level: i32,
    pub morale: i32,
    pub hp_cur: f64,
    pub hp_max: f64,
    pub en_cur: f64,
    pub en_max: f64,
}

/// マスに居るユニットの戦闘 HUD の値。ユニットが居なければ `None` (撃破され除去された側など)。
pub fn resolve_combatant_hud(db: &GameDatabase, pos: (u32, u32)) -> Option<CombatantHud> {
    let u = db.units_at(pos.0, pos.1).next()?;
    let hp_max = db.effective_max_hp(u) as f64;
    let hp_cur = (hp_max - u.displayed_damage).max(0.0);
    let en_max = db.effective_max_en(u);
    let en_cur = (en_max - u.en_consumed).max(0);
    let mp = u.main_pilot_name();
    let pilot = if mp.is_empty() {
        None
    } else {
        db.effective_pilot_data(mp)
    };
    let level = u
        .pilot_ids
        .first()
        .and_then(|id| db.pilot_instance_by_id(id))
        .map_or(1, |p| p.level);
    let name = pilot
        .as_ref()
        .map(|p| p.nickname.clone())
        .unwrap_or_default();
    let face = pilot
        .as_ref()
        .and_then(|p| p.bitmap.clone())
        .or_else(|| pilot.as_ref().map(|p| p.nickname.clone()))
        .unwrap_or_default();
    let unit_data = db.unit_by_name(&u.unit_data_name);
    let sprite = unit_data
        .map(|d| d.bitmap.clone())
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| u.unit_data_name.clone());
    Some(CombatantHud {
        face,
        sprite,
        name,
        unit: unit_data.map(|d| d.name.clone()).unwrap_or_default(),
        level,
        morale: u.morale,
        hp_cur,
        hp_max,
        en_cur: f64::from(en_cur),
        en_max: f64::from(en_max),
    })
}

/// ゲージの見出し (「ＨＰ」「ＥＮ」= 全角 2 文字を 10px で描いた幅) と値の間隔を足した幅。
/// 全角文字は 1em 幅なので実測しなくてよい。
const BAR_LABEL_W: f64 = 20.0 + 4.0;

/// HP/EN の値と、その直下のゲージ (原典 `Status.bas`: 赤地に緑の現在値 +
/// 沈み込みの枠。減った分が赤く見え、色は緑→黄→赤に変わらない)。
/// `dark` は暗い地の窓 (戦闘会話窓) 用の明るい文字色。
#[allow(clippy::too_many_arguments)]
pub fn combat_bar(
    x: f64,
    y: f64,
    w: f64,
    label: &str,
    cur: f64,
    max: f64,
    dark: bool,
) -> Vec<Prim> {
    // 見出し = 青、値 = 黒 (原典 rgb(0,0,150) / rgb(0,0,0))。暗い地では明るい色。
    let (label_col, value_col) = if dark {
        ("#8fd6e6", "#f2f2f2")
    } else {
        ("#000096", "#101010")
    };
    let gy = y + 11.0;
    let gh = 6.0;
    let frac = if max <= 0.0 {
        0.0
    } else {
        (cur / max).clamp(0.0, 1.0)
    };
    vec![
        text_at(
            x,
            y,
            label,
            font(10, false),
            label_col,
            Align::Left,
            Baseline::Top,
        ),
        text_at(
            x + BAR_LABEL_W,
            y,
            format!("{}/{}", cur.round() as i64, max.round() as i64),
            font(10, false),
            value_col,
            Align::Left,
            Baseline::Top,
        ),
        // 赤地 → 緑の現在値。
        Prim::FillRect {
            rect: Area::new(x + 1.0, gy + 1.0, w - 1.0, gh - 1.0),
            color: "#c80000".into(),
        },
        Prim::FillRect {
            rect: Area::new(x + 1.0, gy + 1.0, (w - 1.0) * frac, gh - 1.0),
            color: "#00d200".into(),
        },
        // 沈み込みの枠: 上・左 = 暗い灰、下・右 = 明るい灰。
        Prim::Polyline {
            points: vec![
                (x + 0.5, gy + gh - 0.5),
                (x + 0.5, gy + 0.5),
                (x + w - 0.5, gy + 0.5),
            ],
            color: "#646464".into(),
            width: 1.0,
        },
        Prim::Polyline {
            points: vec![
                (x + w - 0.5, gy + 0.5),
                (x + w - 0.5, gy + gh - 0.5),
                (x + 0.5, gy + gh - 0.5),
            ],
            color: "#dcdcdc".into(),
            width: 1.0,
        },
    ]
}

/// 戦闘窓の見出しの 1 機分。
/// - `with_pilot = true` (武器選択・反撃窓): `[顔] [Lv / 気力] [機体] [HP / EN]`
/// - `false` (戦闘会話窓): `[機体] [HP / EN]` だけ (発話者の顔は窓の下段に出る)。
///
/// 画像が無い枠は灰で塗らず、薄い枠だけ描く (素材が無いときに文字で代用しない)。
pub fn combatant_hud(
    x: f64,
    top: f64,
    block_w: f64,
    hud: &CombatantHud,
    with_pilot: bool,
    dark: bool,
) -> Vec<Prim> {
    let fs = 32.0;
    let gap = 5.0;
    let frame_col = if dark { "#6b7a92" } else { "#b9b6a3" };
    let image_frame_col = if dark { "#20242c" } else { "#404040" };
    let lv_col = if dark { "#cfe0ff" } else { "#000080" };
    let slot = |key: &str, ix: f64| {
        let frame = |color| Prim::StrokeRect {
            rect: Area::new(ix + 0.5, top + 0.5, fs, fs),
            color,
            width: 1.0,
        };
        Prim::Image {
            keys: if key.is_empty() {
                Vec::new()
            } else {
                vec![key.to_string()]
            },
            rect: Area::new(ix, top, fs, fs),
            overlay: vec![frame(image_frame_col.into())],
            fallback: vec![frame(frame_col.into())],
        }
    };

    let mut out = Vec::new();
    let mut cur_x = x;
    if with_pilot {
        out.push(slot(&hud.face, cur_x));
        cur_x += fs + gap;
        for (dy, s) in [
            (3.0, format!("Lv{}", hud.level)),
            (18.0, format!("M{}", hud.morale)),
        ] {
            out.push(text_at(
                cur_x,
                top + dy,
                s,
                font(11, true),
                lv_col,
                Align::Left,
                Baseline::Top,
            ));
        }
        cur_x += 32.0; // Lv / 気力の列幅
    }
    out.push(slot(&hud.sprite, cur_x));
    cur_x += fs + gap;
    let bw = (x + block_w) - cur_x;
    out.extend(combat_bar(
        cur_x,
        top + 2.0,
        bw,
        "ＨＰ",
        hud.hp_cur,
        hud.hp_max,
        dark,
    ));
    out.extend(combat_bar(
        cur_x,
        top + 20.0,
        bw,
        "ＥＮ",
        hud.en_cur,
        hud.en_max,
        dark,
    ));
    out
}

// ===== VB5 風のコントロール (タイトル・設定画面) =====
// 位置は `origin` (シーン左上の論理画面座標) + レイアウトの `Rect`。縦の中央は原典の
// 整数座標どおり `h / 2` を整数で求める。

/// レイアウトの矩形を論理画面の `Area` にする。
pub fn area_at(origin: (i32, i32), r: Rect) -> Area {
    Area::new(
        f64::from(origin.0 + r.x),
        f64::from(origin.1 + r.y),
        f64::from(r.w),
        f64::from(r.h),
    )
}

/// 矩形の縦の中央 (整数)。
fn mid_y(origin: (i32, i32), r: Rect) -> f64 {
    f64::from(origin.1 + r.y + (r.h / 2) as i32)
}

/// 凸 (上・左が明るい) または凹 (上・左が暗い) の 2 色の縁。
fn bevel(a: Area, top_left: &'static str, bottom_right: &'static str) -> [Prim; 2] {
    let Area { x, y, w, h } = a;
    [
        Prim::Polyline {
            points: vec![(x, y + h), (x, y), (x + w, y)],
            color: top_left.into(),
            width: 1.0,
        },
        Prim::Polyline {
            points: vec![(x + w, y), (x + w, y + h), (x, y + h)],
            color: bottom_right.into(),
            width: 1.0,
        },
    ]
}

/// 彫り込みの枠 (原典 `Frame`)。
pub fn etched_frame(a: Area) -> Vec<Prim> {
    bevel(a, "#808080", "#ffffff").into()
}

/// 左揃え・縦中央の見出し。
pub fn vb_label(origin: (i32, i32), c: LabelledControl) -> Prim {
    text_at(
        f64::from(origin.0 + c.bounds.x),
        mid_y(origin, c.bounds),
        c.caption,
        font(12, false),
        "#000",
        Align::Left,
        Baseline::Middle,
    )
}

/// チェックボックス (凹んだ白い箱、チェック印、右に見出し)。
pub fn vb_checkbox(origin: (i32, i32), c: LabelledControl, checked: bool) -> Vec<Prim> {
    let x = f64::from(origin.0 + c.bounds.x);
    let y = mid_y(origin, c.bounds) - 6.0;
    let size = 12.0;
    let boxa = Area::new(x, y, size, size);
    let mut out = vec![Prim::FillRect {
        rect: boxa,
        color: "#ffffff".into(),
    }];
    out.extend(bevel(boxa, "#808080", "#404040"));
    if checked {
        out.push(Prim::Polyline {
            points: vec![(x + 2.0, y + 6.0), (x + 5.0, y + 9.0), (x + 10.0, y + 3.0)],
            color: "#000".into(),
            width: 1.5,
        });
    }
    out.push(text_at(
        x + size + 4.0,
        y + size / 2.0,
        c.caption,
        font(12, false),
        "#000",
        Align::Left,
        Baseline::Middle,
    ));
    out
}

/// 白地に灰の縁の入力枠。
fn input_box(a: Area) -> [Prim; 2] {
    [
        Prim::FillRect {
            rect: a,
            color: "#ffffff".into(),
        },
        Prim::StrokeRect {
            rect: Area::new(a.x + 0.5, a.y + 0.5, a.w - 1.0, a.h - 1.0),
            color: "#808080".into(),
            width: 1.0,
        },
    ]
}

/// コンボボックス (値と、右端の ▼ ボタン)。
pub fn vb_combo(origin: (i32, i32), r: Rect, value: &str) -> Vec<Prim> {
    let a = area_at(origin, r);
    let Area { x, y, w, h } = a;
    let arrow_x = x + w - h;
    let mut out: Vec<Prim> = input_box(a).into();
    out.push(Prim::FillRect {
        rect: Area::new(arrow_x, y + 1.0, h - 1.0, h - 2.0),
        color: "#c0c0c0".into(),
    });
    out.push(Prim::Polygon {
        points: vec![
            (arrow_x + h * 0.3, y + h * 0.4),
            (arrow_x + h * 0.7, y + h * 0.4),
            (arrow_x + h * 0.5, y + h * 0.7),
        ],
        fill: Some("#000".into()),
        stroke: None,
    });
    out.push(text_at(
        x + 4.0,
        y + h / 2.0,
        value,
        font(12, false),
        "#000",
        Align::Left,
        Baseline::Middle,
    ));
    out
}

/// 1 行の入力欄 (値は中央揃え)。
pub fn vb_text_input(origin: (i32, i32), r: Rect, value: &str) -> Vec<Prim> {
    let a = area_at(origin, r);
    let mut out: Vec<Prim> = input_box(a).into();
    out.push(text_at(
        a.x + a.w / 2.0,
        a.y + a.h / 2.0,
        value,
        font(12, false),
        "#000",
        Align::Center,
        Baseline::Middle,
    ));
    out
}

/// 横スクロールバー (`value` = 0..=100 でつまみの位置)。
pub fn vb_scrollbar(origin: (i32, i32), r: Rect, value: u8) -> Vec<Prim> {
    let Area { x, y, w, h } = area_at(origin, r);
    let btn = h;
    let frame = |fx: f64, fw: f64| Prim::StrokeRect {
        rect: Area::new(fx + 0.5, y + 0.5, fw - 1.0, h - 1.0),
        color: "#404040".into(),
        width: 1.0,
    };
    let fill = |fx: f64, fw: f64, color| Prim::FillRect {
        rect: Area::new(fx, y, fw, h),
        color,
    };
    let track_x = x + btn;
    let track_w = w - 2.0 * btn;
    let thumb_w = (track_w * 0.2).max(8.0);
    let thumb_x = track_x + (track_w - thumb_w) * f64::from(value) / 100.0;
    vec![
        fill(x, w, "#a0a0a0".into()),
        fill(x, btn, "#c0c0c0".into()),
        fill(x + w - btn, btn, "#c0c0c0".into()),
        frame(x, btn),
        frame(x + w - btn, btn),
        fill(thumb_x, thumb_w, "#c0c0c0".into()),
        frame(thumb_x, thumb_w),
    ]
}

/// 浮き出しのボタン (見出しは中央)。
pub fn vb_button(origin: (i32, i32), c: LabelledControl) -> Vec<Prim> {
    let a = area_at(origin, c.bounds);
    let mut out = vec![Prim::FillRect {
        rect: a,
        color: "#c0c0c0".into(),
    }];
    out.extend(bevel(a, "#ffffff", "#404040"));
    out.push(text_at(
        a.x + a.w / 2.0,
        a.y + a.h / 2.0,
        c.caption,
        font(12, false),
        "#000",
        Align::Center,
        Baseline::Middle,
    ));
    out
}

/// 画像が無いときの代わり (薄い灰の地、破線の縁、中央に名前)。
pub fn image_placeholder(a: Area, label: &str) -> Vec<Prim> {
    vec![
        Prim::FillRect {
            rect: a,
            color: "#e8e8e8".into(),
        },
        Prim::StrokeDashedRect {
            rect: Area::new(a.x + 0.5, a.y + 0.5, a.w - 1.0, a.h - 1.0),
            color: "#888".into(),
            width: 1.0,
            dash: (4.0, 3.0),
        },
        text_at(
            a.x + a.w / 2.0,
            a.y + a.h / 2.0,
            label,
            font(10, false).with_family(crate::render::FontFamily::Mono),
            "#666",
            Align::Center,
            Baseline::Middle,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_images_fall_back_to_a_plain_frame() {
        let hud = CombatantHud {
            face: String::new(),
            sprite: "機体".into(),
            name: String::new(),
            unit: String::new(),
            level: 3,
            morale: 110,
            hp_cur: 500.0,
            hp_max: 1000.0,
            en_cur: 0.0,
            en_max: 0.0,
        };
        let prims = combatant_hud(10.0, 20.0, 200.0, &hud, true, false);
        let Prim::Image { keys, fallback, .. } = &prims[0] else {
            panic!("face slot first");
        };
        assert!(keys.is_empty());
        assert!(matches!(
            fallback[0],
            Prim::StrokeRect { ref color, .. } if color == "#b9b6a3"
        ));
        // HP ゲージの緑は半分の長さ。
        let greens: Vec<f64> = prims
            .iter()
            .filter_map(|p| match p {
                Prim::FillRect { rect, color } if color == "#00d200" => Some(rect.w),
                _ => None,
            })
            .collect();
        let hp_w = greens[0];
        let full = prims
            .iter()
            .find_map(|p| match p {
                Prim::FillRect { rect, color } if color == "#c80000" => Some(rect.w),
                _ => None,
            })
            .unwrap();
        assert!((hp_w - full / 2.0).abs() < 1e-9);
        // EN の最大が 0 なら緑は描かない (幅 0)。
        assert!(greens[1].abs() < 1e-9);
    }
}
