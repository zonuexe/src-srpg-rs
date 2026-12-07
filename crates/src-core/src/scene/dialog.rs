//! 対話ウィンドウ (`PendingDialog` の Talk / Confirm / Input / Menu) の配置・表示リスト・
//! クリック判定。
//!
//! 描画 ([`build_dialog_frame`]) とクリック判定 ([`menu_choice_at`]) は同じレイアウト
//! ([`window_area`] / [`menu_layout`]) から作るので、両者がずれることはない。
//! 戦闘中の HUD (src-web `draw_battle_hud`) も同じ窓の位置を使う。

use crate::db::GameDatabase;
use crate::dialog::PendingDialog;
use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};
use crate::util::text::wrap_columns;

/// 窓の左右の余白 (px)。
const MARGIN: f64 = 6.0;
/// 窓の内側の余白 (px)。
pub const PAD: f64 = 12.0;
/// 窓の上端は画面の高さのこの割合 (画面下 45% を覆う)。
const TOP_RATIO: f64 = 0.55;

/// 窓の背後に敷く半透明の暗幕。
pub const BACKDROP_COLOR: &str = "rgba(0,0,0,0.30)";
/// 窓の地の色と枠の色。
pub const WINDOW_FILL: &str = "rgba(20,24,40,0.92)";
pub const WINDOW_BORDER: &str = "#f0e68c";

/// Menu の質問文: 1 行の桁数と最大行数・行の高さ。
const MENU_PROMPT_COLUMNS: usize = 36;
const MENU_PROMPT_MAX_LINES: usize = 2;
const MENU_PROMPT_LINE_H: f64 = 24.0;
/// Menu の選択肢: 行の高さと最大件数 (1-9 キーに対応)。
const MENU_ROW_H: f64 = 20.0;
const MENU_MAX_ROWS: usize = 9;

/// 対話ウィンドウの矩形 (論理画面の座標)。
pub fn window_area() -> Area {
    let cw = f64::from(crate::CANVAS_WIDTH);
    let ch = f64::from(crate::CANVAS_HEIGHT);
    let top = ch * TOP_RATIO;
    Area::new(MARGIN, top, cw - MARGIN * 2.0, ch - top - MARGIN)
}

/// 画面全体 (暗幕を敷く範囲)。
pub fn screen_area() -> Area {
    Area::new(
        0.0,
        0.0,
        f64::from(crate::CANVAS_WIDTH),
        f64::from(crate::CANVAS_HEIGHT),
    )
}

/// Menu の配置: 表示する質問文の行 (文字列, 上端 y) と、選択肢行の上端 y。
/// 選択肢は窓の下端に収まる分だけ (`rows.len()` 件) 表示する。
#[derive(Debug, Clone, PartialEq)]
pub struct MenuLayout {
    pub prompt_lines: Vec<(String, f64)>,
    pub rows: Vec<f64>,
}

/// `Menu` の質問文と選択肢の位置。描画とクリック判定が共有する。
pub fn menu_layout(prompt: &str, num_options: usize) -> MenuLayout {
    let win = window_area();
    let mut y = win.y + PAD;
    let mut prompt_lines = Vec::new();
    for line in wrap_columns(prompt, MENU_PROMPT_COLUMNS)
        .into_iter()
        .take(MENU_PROMPT_MAX_LINES)
    {
        prompt_lines.push((line, y));
        y += MENU_PROMPT_LINE_H;
    }
    y += 4.0;
    let bottom = win.y + win.h - 24.0;
    let mut rows = Vec::new();
    for _ in 0..num_options.min(MENU_MAX_ROWS) {
        rows.push(y);
        y += MENU_ROW_H;
        if y > bottom {
            break;
        }
    }
    MenuLayout { prompt_lines, rows }
}

/// プレーンな `Menu`(Ask) 選択肢のクリック当たり判定。論理画面の `(x, y)` が
/// どの選択肢行に当たるかを **1 始まり** で返す (窓の外・選択肢の外は `None`)。
///
/// プレーン Ask は元来「クリック = Advance(0) = キャンセル」で、選択肢を
/// クリックしても `選択 = 0` になり選べなかった (東方夢想伝: キャラ選択が 0 →
/// 味方 0 体で即敗北)。本判定で行クリック確定を可能にする。
pub fn menu_choice_at(prompt: &str, num_options: usize, x: i32, y: i32) -> Option<u32> {
    let win = window_area();
    let (fx, fy) = (f64::from(x), f64::from(y));
    if fx < win.x || fx > win.x + win.w || fy < win.y || fy > win.y + win.h {
        return None;
    }
    menu_layout(prompt, num_options)
        .rows
        .iter()
        .position(|&top| fy >= top && fy < top + MENU_ROW_H)
        .map(|i| (i + 1) as u32)
}

/// 画面を暗くする幕と、対話ウィンドウの枠 (戦闘会話窓も同じ窓を使う)。
pub fn window_prims() -> Vec<Prim> {
    let win = window_area();
    vec![
        Prim::FillRect {
            rect: screen_area(),
            color: BACKDROP_COLOR.into(),
        },
        Prim::FillRect {
            rect: win,
            color: WINDOW_FILL.into(),
        },
        Prim::StrokeRect {
            rect: win,
            color: WINDOW_BORDER.into(),
            width: 2.0,
        },
    ]
}

/// 対話ウィンドウの表示リスト (`clear: None`。シーンの上に重ねる)。
/// 描かないもの (`Wait Click` の無音待ち、Hotpoint を直接クリックして選ぶ `Menu`) は `None`。
pub fn build_dialog_frame(
    dialog: &PendingDialog,
    hotpoints: &[crate::event_runtime::HotpointEntry],
    db: &GameDatabase,
) -> Option<RenderFrame> {
    // `Wait Click`: 原典は何も描かず、直前の PaintString / PaintPicture をそのまま見せる。
    // Wait Click + Hotpoint で作った Menu (`store_value`) は Hotpoint を直接クリックして選ぶ。
    if matches!(dialog, PendingDialog::WaitClick) || dialog.awaits_hotpoint(hotpoints) {
        return None;
    }
    let mut f = RenderFrame::default();
    let win = window_area();
    let cw = f64::from(crate::CANVAS_WIDTH);
    let text = |x: f64, y: f64, text: &str, size_px, bold, color, align, baseline| Prim::Text {
        x,
        y,
        text: text.to_string(),
        font: Font::new(size_px, bold),
        color,
        align,
        baseline,
    };
    f.extend(Layer::Dialog, window_prims());
    let mut push = |p| f.push(Layer::Dialog, p);

    match dialog {
        PendingDialog::Talk { speaker, body } => {
            // 顔グラ枠と、話者のパイロット画像 (あれば)。
            let face = Area::new(PAD + MARGIN, win.y + PAD, 96.0, 96.0);
            push(Prim::StrokeRect {
                rect: face,
                color: "#a8b8d0".into(),
                width: 1.0,
            });
            if let Some(b) = db.pilot_by_name(speaker).and_then(|p| p.bitmap.as_deref()) {
                push(Prim::Image {
                    keys: vec![b.to_string()],
                    rect: face,
                    overlay: Vec::new(),
                    fallback: Vec::new(),
                });
            }
            let text_x = face.x + face.w + PAD;
            if !speaker.is_empty() {
                push(text(
                    text_x,
                    face.y,
                    speaker,
                    16,
                    true,
                    "#fff".into(),
                    Align::Left,
                    Baseline::Top,
                ));
            }
            // 本文 (1 行 32 桁で折り返し、窓に収まる行まで)。原典 SRC.NET の Talk 窓には
            // 「Enter で進む」等の案内は無いので出さない。
            let mut y = face.y + 24.0;
            for line in body.lines().flat_map(|l| wrap_columns(l, 32)) {
                push(text(
                    text_x,
                    y,
                    &line,
                    15,
                    false,
                    "#e6e6f0".into(),
                    Align::Left,
                    Baseline::Top,
                ));
                y += 20.0;
                if y > win.y + win.h - 28.0 {
                    break;
                }
            }
        }
        PendingDialog::Confirm { question, .. } => {
            let mut y = win.y + PAD + 6.0;
            for line in wrap_columns(question, 28).into_iter().take(3) {
                push(text(
                    cw / 2.0,
                    y,
                    &line,
                    18,
                    true,
                    "#e0e0ff".into(),
                    Align::Center,
                    Baseline::Top,
                ));
                y += 26.0;
            }
            let y = win.y + win.h - 40.0;
            for (dx, label, color) in [
                (-80.0, "[ Y ] はい", "#a5d6a7"),
                (80.0, "[ N ] いいえ", "#ef9a9a"),
            ] {
                push(text(
                    cw / 2.0 + dx,
                    y,
                    label,
                    16,
                    true,
                    color.into(),
                    Align::Center,
                    Baseline::Top,
                ));
            }
        }
        PendingDialog::Input { prompt, .. } => {
            // 入力欄は HTML 側に出すので、Canvas には案内だけ描く。
            push(text(
                cw / 2.0,
                win.y + 32.0,
                prompt,
                18,
                true,
                "#e0e0ff".into(),
                Align::Center,
                Baseline::Middle,
            ));
            push(text(
                cw / 2.0,
                win.y + 60.0,
                "▶ 上のフォームに入力して Enter / Esc でキャンセル",
                13,
                false,
                "#9aa0b4".into(),
                Align::Center,
                Baseline::Middle,
            ));
        }
        PendingDialog::Menu {
            prompt,
            options,
            non_cancellable,
            ..
        } => {
            let layout = menu_layout(prompt, options.len());
            let left = PAD + 8.0;
            for (line, y) in &layout.prompt_lines {
                push(text(
                    left,
                    *y,
                    line,
                    17,
                    true,
                    "#e0e0ff".into(),
                    Align::Left,
                    Baseline::Top,
                ));
            }
            for (i, (opt, &y)) in options.iter().zip(&layout.rows).enumerate() {
                push(text(
                    left,
                    y,
                    &format!("[{}]", i + 1),
                    15,
                    false,
                    "#fff176".into(),
                    Align::Left,
                    Baseline::Top,
                ));
                push(text(
                    PAD + 36.0,
                    y,
                    opt,
                    15,
                    false,
                    "#e6e6f0".into(),
                    Align::Left,
                    Baseline::Top,
                ));
            }
            let hint = if *non_cancellable {
                "番号キー / クリックで選択"
            } else {
                "Esc キャンセル"
            };
            push(text(
                cw - 16.0,
                win.y + win.h - 18.0,
                hint,
                12,
                true,
                "#9aa0b4".into(),
                Align::Right,
                Baseline::Top,
            ));
        }
        PendingDialog::WaitClick => {}
    }
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    // CANVAS 480 高: win_top=264, win_h=210, pad=12。1 行 prompt → 選択肢開始
    // oy = 264 + 12 + 24 + 4 = 304。各 20px: [304,324) [324,344) [344,364)。
    #[test]
    fn menu_choice_at_maps_rows_to_1indexed_choices() {
        let opts = 3;
        assert_eq!(menu_choice_at("どの難易度？", opts, 100, 310), Some(1));
        assert_eq!(menu_choice_at("どの難易度？", opts, 100, 330), Some(2));
        assert_eq!(menu_choice_at("どの難易度？", opts, 100, 350), Some(3));
    }

    #[test]
    fn menu_choice_at_misses_return_none() {
        // prompt 行や選択肢の上 (y < 304)。
        assert_eq!(menu_choice_at("どの難易度？", 3, 100, 270), None);
        // 選択肢 3 件の下 (y >= 364)。
        assert_eq!(menu_choice_at("どの難易度？", 3, 100, 400), None);
        // ウィンドウ枠外 (上端 264 より上)。
        assert_eq!(menu_choice_at("どの難易度？", 3, 100, 100), None);
        // 横枠外。
        assert_eq!(menu_choice_at("どの難易度？", 3, 2, 310), None);
    }

    #[test]
    fn window_geometry_matches_the_original_layout() {
        assert_eq!(window_area(), Area::new(6.0, 264.0, 756.0, 210.0));
    }

    #[test]
    fn menu_rows_stop_at_the_window_bottom() {
        // 2 行の質問文 → 選択肢は 264+12+48+4 = 328 から。下端 264+210-24 = 450 を
        // 越えた行の後で打ち切るので 7 行 (328..448)。
        let long = "あ".repeat(40);
        let l = menu_layout(&long, 9);
        assert_eq!(l.prompt_lines.len(), 2);
        assert_eq!(l.rows.first(), Some(&328.0));
        assert_eq!(l.rows.len(), 7);
        // 表示していない 8 行目はクリックできない。
        assert_eq!(menu_choice_at(&long, 9, 100, 470), None);
    }

    /// 描いた選択肢の番号の位置と、クリック判定が同じ行を指す。
    #[test]
    fn drawn_menu_rows_are_the_clickable_rows() {
        let d = PendingDialog::Menu {
            prompt: "どれにする？".into(),
            options: vec!["甲".into(), "乙".into(), "丙".into()],
            var_name: String::new(),
            store_value: false,
            option_keys: Vec::new(),
            non_cancellable: false,
        };
        let db = GameDatabase::default();
        let f = build_dialog_frame(&d, &[], &db).expect("frame");
        let numbers: Vec<(String, f64)> = f
            .sorted_cmds()
            .iter()
            .filter_map(|c| match &c.prim {
                Prim::Text { text, y, .. } if text.starts_with('[') => Some((text.clone(), *y)),
                _ => None,
            })
            .collect();
        assert_eq!(numbers.len(), 3);
        for (i, (label, y)) in numbers.iter().enumerate() {
            assert_eq!(label, &format!("[{}]", i + 1));
            assert_eq!(
                menu_choice_at("どれにする？", 3, 100, *y as i32 + 1),
                Some(i as u32 + 1)
            );
        }
    }

    #[test]
    fn wait_click_draws_nothing() {
        let db = GameDatabase::default();
        assert!(build_dialog_frame(&PendingDialog::WaitClick, &[], &db).is_none());
    }
}
