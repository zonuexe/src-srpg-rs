//! インターミッション画面のロジック層 / Intermission screen logic layer.
//!
//! 元実装: `SRC.Sharp/SRCCore/Intermissions/Intermission.cs` の
//! `InterMissionCommand()`。VB5 原典では `frmIntermission` フォームに相当。
//!
//! 戦闘外で表示され、シナリオが `IntermissionCommand <name> <file>` で
//! 登録したメニュー項目 (キャラクターメイキング / 改造 / ショップ / ...) と、
//! 「次のステージへ」(`次ステージ` システム変数経由) を一覧表示する。
//!
//! 移植版は SRC.Sharp の組み込みコマンド (機体改造 / 乗り換え / 乗り換え / ...)
//! は未実装で、ユーザ定義の `IntermissionCommand` 項目と「次のステージへ」のみ。

use super::title::Rect;

// 全画面シーン。キャンバス幅に合わせ ox=0 を保つ (中央寄せオフセットずれ回避)。
pub const INTERMISSION_WIDTH: u32 = crate::CANVAS_WIDTH;
pub const INTERMISSION_HEIGHT: u32 = crate::CANVAS_HEIGHT;

/// 各メニュー項目の表示矩形の縦サイズ。
pub const ITEM_HEIGHT: u32 = 32;
/// メニュー項目間のギャップ。
pub const ITEM_GAP: u32 = 4;
/// メニューリスト左マージン。
pub const LIST_LEFT: i32 = 80;
/// メニュー先頭の Y。
pub const LIST_TOP: i32 = 84;
/// メニュー幅。
pub const LIST_WIDTH: u32 = 480;

/// シーン全体のレイアウト定数を返す。
pub fn item_rect(index: usize) -> Rect {
    let y = LIST_TOP + (ITEM_HEIGHT + ITEM_GAP) as i32 * index as i32;
    Rect::new(LIST_LEFT, y, LIST_WIDTH, ITEM_HEIGHT)
}

/// 画面に収まる項目の行数。これを超える分はカーソルに合わせてスクロールする
/// (スパロボ戦記はユーザ定義 8 + 組み込み 4 + 「次のステージへ」の 13 項目)。
pub const VISIBLE_ROWS: usize =
    (INTERMISSION_HEIGHT as usize - LIST_TOP as usize) / (ITEM_HEIGHT + ITEM_GAP) as usize;

/// 先頭に表示する項目の番号。カーソルが常に見えるよう、カーソルが下端を越えた分だけ
/// ずらす (状態を持たない。描画とクリック判定が同じ値を使う)。
pub fn first_visible(item_count: usize, cursor: usize) -> usize {
    let max_first = item_count.saturating_sub(VISIBLE_ROWS);
    (cursor + 1).saturating_sub(VISIBLE_ROWS).min(max_first)
}

/// クリック座標に当たる項目の番号を返す。`item_count` は表示中の合計項目数
/// (ユーザ定義 + 末尾の「次のステージへ」)、`cursor` は選択中の項目 (スクロール位置を決める)。
pub fn hit_item(x: i32, y: i32, item_count: usize, cursor: usize) -> Option<usize> {
    let first = first_visible(item_count, cursor);
    let shown = item_count.saturating_sub(first).min(VISIBLE_ROWS);
    (0..shown)
        .find(|&slot| {
            let r = item_rect(slot);
            x >= r.x && x < r.x + r.w as i32 && y >= r.y && y < r.y + r.h as i32
        })
        .map(|slot| first + slot)
}

/// 「次のステージへ」項目のラベル。SRC.Sharp と同じ。
pub const NEXT_STAGE_LABEL: &str = "次のステージへ";

/// タイトル文字列。SRC.Sharp で `SRC.Stage = "インターミッション"` に相当。
pub const TITLE_LABEL: &str = "インターミッション";

/// インターミッション画面の表示リスト (`crate::render`)。`items` は表示する全項目
/// (ユーザ定義 + 末尾の「次のステージへ」)、`cursor` は選択中の項目。
pub fn build_frame(items: &[String], cursor: usize) -> crate::render::RenderFrame {
    use crate::render::{Align, Baseline, Font, Layer, Prim, RenderFrame};
    let mut f = RenderFrame::new(super::LETTERBOX_COLOR);
    let (w, h) = (INTERMISSION_WIDTH, INTERMISSION_HEIGHT);
    let cx = (w / 2) as i32;
    f.push(
        Layer::Background,
        Prim::FillRect {
            rect: Rect::new(0, 0, w, h).into(),
            color: "#16213a".into(),
        },
    );
    let text = |x: i32, y: i32, s: &str, font: Font, color, align, baseline| Prim::Text {
        x: f64::from(x),
        y: f64::from(y),
        text: s.to_string(),
        font,
        color,
        align,
        baseline,
    };
    let item_font = Font::new(18, false);
    f.push(
        Layer::Menu,
        text(
            cx,
            24,
            TITLE_LABEL,
            Font::new(28, true),
            "#fff176".into(),
            Align::Center,
            Baseline::Top,
        ),
    );
    f.push(
        Layer::Menu,
        text(
            cx,
            60,
            "矢印キー / クリックで選択、Enter で決定",
            Font::new(14, false),
            "#aab".into(),
            Align::Center,
            Baseline::Top,
        ),
    );
    if items.is_empty() {
        f.push(
            Layer::Menu,
            text(
                cx,
                (h / 2) as i32,
                "(項目が登録されていません)",
                item_font.clone(),
                "#777".into(),
                Align::Center,
                Baseline::Middle,
            ),
        );
        return f;
    }
    let first = first_visible(items.len(), cursor);
    for (slot, (i, label)) in items
        .iter()
        .enumerate()
        .skip(first)
        .take(VISIBLE_ROWS)
        .enumerate()
    {
        let r = item_rect(slot);
        let selected = i == cursor;
        f.push(
            Layer::Menu,
            Prim::FillRect {
                rect: r.into(),
                color: if selected {
                    "#3b4a78".into()
                } else {
                    "#22304d".into()
                },
            },
        );
        f.push(
            Layer::Menu,
            Prim::StrokeRect {
                rect: r.into(),
                color: if selected {
                    "#fff176".into()
                } else {
                    "#4a5b8a".into()
                },
                width: if selected { 2.0 } else { 1.0 },
            },
        );
        f.push(
            Layer::Menu,
            text(
                r.x + 16,
                r.y + (r.h / 2) as i32,
                label,
                item_font.clone(),
                if selected {
                    "#fff".into()
                } else {
                    "#cfd6e6".into()
                },
                Align::Left,
                Baseline::Middle,
            ),
        );
    }
    // 上下に隠れた項目があることを示す矢印 (リストの右)。
    let arrow_x = LIST_LEFT + LIST_WIDTH as i32 + 16;
    let last_slot = VISIBLE_ROWS.min(items.len()) - 1;
    for (hidden, slot, mark) in [
        (first > 0, 0, "▲"),
        (first + VISIBLE_ROWS < items.len(), last_slot, "▼"),
    ] {
        if hidden {
            let r = item_rect(slot);
            f.push(
                Layer::Menu,
                text(
                    arrow_x,
                    r.y + (r.h / 2) as i32,
                    mark,
                    item_font.clone(),
                    "#fff176".into(),
                    Align::Left,
                    Baseline::Middle,
                ),
            );
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_highlights_only_the_selected_item() {
        use crate::render::Prim;
        let items = ["改造".to_string(), NEXT_STAGE_LABEL.to_string()];
        let frame = build_frame(&items, 1);
        let fills: Vec<(crate::render::Area, &str)> = frame
            .sorted_cmds()
            .iter()
            .filter_map(|c| match &c.prim {
                Prim::FillRect { rect, color } => Some((*rect, color.as_ref())),
                _ => None,
            })
            .collect();
        // 背景 + 項目 2 つ。選択中 (1 番) だけ明るい色。
        assert_eq!(fills.len(), 3);
        assert_eq!(fills[1], (item_rect(0).into(), "#22304d"));
        assert_eq!(fills[2], (item_rect(1).into(), "#3b4a78"));
        // 項目のラベルは枠の左から 16px、縦中央。
        assert!(frame.sorted_cmds().iter().any(|c| matches!(
            &c.prim,
            Prim::Text { text, x, y, .. }
                if text == NEXT_STAGE_LABEL
                    && *x == f64::from(item_rect(1).x + 16)
                    && *y == f64::from(item_rect(1).y + (ITEM_HEIGHT / 2) as i32)
        )));
    }

    #[test]
    fn frame_without_items_says_so() {
        use crate::render::Prim;
        let frame = build_frame(&[], 0);
        assert!(frame.sorted_cmds().iter().any(|c| matches!(
            &c.prim,
            Prim::Text { text, .. } if text == "(項目が登録されていません)"
        )));
    }

    #[test]
    fn item_rects_dont_overlap() {
        let r0 = item_rect(0);
        let r1 = item_rect(1);
        assert!(r1.y >= r0.y + r0.h as i32, "items should not overlap");
    }

    #[test]
    fn hit_item_returns_correct_index() {
        // 0 番目の項目の中心 (LIST_LEFT + 1, LIST_TOP + 1) は 0 を返す。
        assert_eq!(hit_item(LIST_LEFT + 1, LIST_TOP + 1, 3, 0), Some(0));
        // 1 番目項目の中央
        let r1 = item_rect(1);
        assert_eq!(hit_item(r1.x + 5, r1.y + 5, 3, 0), Some(1));
        // リスト範囲外
        assert_eq!(hit_item(0, 0, 3, 0), None);
        // 領域外 (count を超える index)
        assert_eq!(hit_item(LIST_LEFT + 1, LIST_TOP + 1, 0, 0), None);
        let r2 = item_rect(2);
        assert_eq!(hit_item(r2.x + 5, r2.y + 5, 2, 0), None);
    }

    /// 画面に収まらない項目数でも、カーソル位置の項目は必ず画面内に描かれ、
    /// クリックで同じ項目に当たる (スパロボ戦記の 13 項目で「次のステージへ」が
    /// 画面外に切れていた)。
    #[test]
    fn long_lists_scroll_to_keep_the_cursor_visible() {
        use crate::render::Prim;
        let items: Vec<String> = (0..13).map(|i| format!("項目{i}")).collect();
        assert!(items.len() > VISIBLE_ROWS);
        for cursor in 0..items.len() {
            let frame = build_frame(&items, cursor);
            let label = &items[cursor];
            let (x, y) = frame
                .sorted_cmds()
                .iter()
                .find_map(|c| match &c.prim {
                    Prim::Text { text, x, y, .. } if text == label => Some((*x, *y)),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("cursor {cursor} の項目が描かれていない"));
            assert!(
                y < f64::from(INTERMISSION_HEIGHT),
                "cursor {cursor} が画面外 (y={y})"
            );
            assert_eq!(
                hit_item(x as i32, y as i32, items.len(), cursor),
                Some(cursor)
            );
        }
        // 先頭では下に、末尾では上に隠れた項目の矢印が出る。
        let has = |cursor: usize, mark: &str| {
            build_frame(&items, cursor)
                .sorted_cmds()
                .iter()
                .any(|c| matches!(&c.prim, Prim::Text { text, .. } if text == mark))
        };
        assert!(has(0, "▼") && !has(0, "▲"));
        assert!(has(12, "▲") && !has(12, "▼"));
        // 収まる件数ならスクロールしない。
        assert_eq!(first_visible(VISIBLE_ROWS, VISIBLE_ROWS - 1), 0);
    }

    #[test]
    fn layout_fits_in_form_bounds() {
        let r = item_rect(0);
        assert!(r.x >= 0);
        assert!(r.y >= 0);
        assert!((r.x as u32) + r.w <= INTERMISSION_WIDTH);
        // 表示する最後の行まで画面に収まる。
        let last = item_rect(VISIBLE_ROWS - 1);
        assert!((last.y as u32) + last.h <= INTERMISSION_HEIGHT);
    }
}
