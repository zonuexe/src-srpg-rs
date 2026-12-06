//! 複数の画面が使う描画部品 / Shared widgets.
//!
//! どれも図形列 (`Vec<Prim>`) を返すだけで、層には積まない。呼び出し側が自分の層に
//! [`RenderFrame::extend`](crate::render::RenderFrame::extend) で積む
//! (まだ表示リストに移していない src-web の画面は `render_frame::draw_prims` で描く)。

use crate::db::GameDatabase;
use crate::render::{Align, Area, Baseline, Font, Prim};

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
        color,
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
            color: "#c0c0c0",
        },
        // 浮き出し枠: 上・左は明るく、下・右は暗く。
        Prim::Polyline {
            points: vec![(x, y + h), (x, y), (x + w, y)],
            color: "#ffffff",
            width: 1.0,
        },
        Prim::Polyline {
            points: vec![(x + w, y), (x + w, y + h), (x, y + h)],
            color: "#404040",
            width: 1.0,
        },
        // タイトルバー (Windows 9x 風の青)。
        Prim::FillRect {
            rect: Area::new(x + 2.0, y + 2.0, w - 4.0, bar_h),
            color: "#000080",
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
            color: "#c80000",
        },
        Prim::FillRect {
            rect: Area::new(x + 1.0, gy + 1.0, (w - 1.0) * frac, gh - 1.0),
            color: "#00d200",
        },
        // 沈み込みの枠: 上・左 = 暗い灰、下・右 = 明るい灰。
        Prim::Polyline {
            points: vec![
                (x + 0.5, gy + gh - 0.5),
                (x + 0.5, gy + 0.5),
                (x + w - 0.5, gy + 0.5),
            ],
            color: "#646464",
            width: 1.0,
        },
        Prim::Polyline {
            points: vec![
                (x + w - 0.5, gy + 0.5),
                (x + w - 0.5, gy + gh - 0.5),
                (x + 0.5, gy + gh - 0.5),
            ],
            color: "#dcdcdc",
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
            overlay: vec![frame(image_frame_col)],
            fallback: vec![frame(frame_col)],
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
            Prim::StrokeRect {
                color: "#b9b6a3",
                ..
            }
        ));
        // HP ゲージの緑は半分の長さ。
        let greens: Vec<f64> = prims
            .iter()
            .filter_map(|p| match p {
                Prim::FillRect {
                    rect,
                    color: "#00d200",
                } => Some(rect.w),
                _ => None,
            })
            .collect();
        let hp_w = greens[0];
        let full = prims
            .iter()
            .find_map(|p| match p {
                Prim::FillRect {
                    rect,
                    color: "#c80000",
                } => Some(rect.w),
                _ => None,
            })
            .unwrap();
        assert!((hp_w - full / 2.0).abs() < 1e-9);
        // EN の最大が 0 なら緑は描かない (幅 0)。
        assert!(greens[1].abs() < 1e-9);
    }
}
