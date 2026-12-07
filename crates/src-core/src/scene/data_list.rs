//! パイロット一覧・ユニット一覧に共通の表 (列の定義と表示リスト)。
//!
//! 列の見出しとセルの値は同じ [`Column`] から作る。以前は見出しを core の列定義、
//! 値を src-web の描画関数が別々に並べていて、列がずれていた (パイロット一覧は
//! 見出しの数だけ値を引いて範囲外アクセスで止まっていた)。

use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};
use crate::scene::widgets::{font, text_at};

/// 表の 1 列: 見出し・幅 (px)・セルの中身。
pub struct Column<T> {
    pub title: &'static str,
    pub width: u32,
    pub cell: Cell<T>,
}

/// セルの中身。
pub enum Cell<T> {
    /// 画像。素材名を先頭から引き、どれも無ければ「—」の枠を描く。
    Image(fn(&T) -> Vec<String>),
    /// 文字。
    Text(fn(&T) -> String),
}

/// 表の外形と配色。
pub struct ListStyle {
    pub width: u32,
    pub height: u32,
    /// 見出し行の上端 (シーン左上から)。
    pub header_top: u32,
    pub row_height: u32,
    pub background: &'static str,
    pub border: &'static str,
    pub header_fill: &'static str,
    pub header_rule: &'static str,
    pub stripe: &'static str,
    pub placeholder: &'static str,
    pub prompt: &'static str,
}

impl ListStyle {
    /// 表示できる最大行数 (見出し行と下の案内文の余白を除く)。
    pub const fn max_rows(&self) -> usize {
        let avail = (self.height - self.header_top - self.row_height - 24) as usize;
        avail / self.row_height as usize
    }
}

/// 表の左端 (シーン左上から)。
const TABLE_LEFT: f64 = 4.0;
/// セル内の文字・画像の余白。
const CELL_PAD: f64 = 2.0;

/// 一覧画面の表示リスト。`origin` はシーン左上の論理画面上の位置。
pub fn build_list_frame<T>(
    origin: (i32, i32),
    style: &ListStyle,
    title: &str,
    columns: &[Column<T>],
    rows: &[T],
) -> RenderFrame {
    let (ox, oy) = (f64::from(origin.0), f64::from(origin.1));
    let (w, h) = (f64::from(style.width), f64::from(style.height));
    let row_h = f64::from(style.row_height);
    let l = Layer::Background;
    let mut f = RenderFrame::new(super::LETTERBOX_COLOR);

    f.push(
        l,
        Prim::FillRect {
            rect: Area::new(ox, oy, w, h),
            color: style.background.into(),
        },
    );
    f.push(
        l,
        Prim::StrokeRect {
            rect: Area::new(ox + 0.5, oy + 0.5, w - 1.0, h - 1.0),
            color: style.border.into(),
            width: 1.0,
        },
    );
    f.push(
        l,
        text_at(
            ox + 8.0,
            oy + 12.0,
            title,
            font(13, true),
            "#000",
            Align::Left,
            Baseline::Middle,
        ),
    );

    // 見出し行
    let header_y = oy + f64::from(style.header_top);
    f.push(
        l,
        Prim::FillRect {
            rect: Area::new(ox + 1.0, header_y, w - 2.0, row_h),
            color: style.header_fill.into(),
        },
    );
    let mut x = ox + TABLE_LEFT;
    for col in columns {
        f.push(
            l,
            text_at(
                x + CELL_PAD,
                header_y + row_h / 2.0,
                col.title,
                font(11, true),
                "#000",
                Align::Left,
                Baseline::Middle,
            ),
        );
        x += f64::from(col.width);
    }
    let rule_y = header_y + row_h + 0.5;
    f.push(
        l,
        Prim::Polyline {
            points: vec![(ox + TABLE_LEFT, rule_y), (ox + w - TABLE_LEFT, rule_y)],
            color: style.header_rule.into(),
            width: 1.0,
        },
    );

    // 行
    for (i, row) in rows.iter().take(style.max_rows()).enumerate() {
        let row_y = header_y + row_h * (i as f64 + 1.0);
        if i % 2 == 1 {
            f.push(
                l,
                Prim::FillRect {
                    rect: Area::new(ox + 1.0, row_y, w - 2.0, row_h),
                    color: style.stripe.into(),
                },
            );
        }
        let mut x = ox + TABLE_LEFT;
        for col in columns {
            let col_w = f64::from(col.width);
            let rect = Area::new(x, row_y, col_w, row_h);
            f.push(
                l,
                Prim::Clip {
                    rect,
                    prims: vec![cell_prim(&col.cell, row, rect, style.placeholder)],
                },
            );
            x += col_w;
        }
    }

    f.push(
        l,
        text_at(
            ox + w / 2.0,
            oy + h - 10.0,
            "click or press any key to return to Title",
            Font::italic(10),
            style.prompt,
            Align::Center,
            Baseline::Middle,
        ),
    );
    f
}

fn cell_prim<T>(cell: &Cell<T>, row: &T, rect: Area, placeholder: &'static str) -> Prim {
    let mid_y = rect.y + rect.h / 2.0;
    match cell {
        Cell::Text(value) => text_at(
            rect.x + CELL_PAD,
            mid_y,
            value(row),
            font(11, false),
            "#000",
            Align::Left,
            Baseline::Middle,
        ),
        Cell::Image(keys) => {
            let inner = Area::new(
                rect.x + CELL_PAD,
                rect.y + CELL_PAD,
                rect.w - CELL_PAD * 2.0,
                rect.h - CELL_PAD * 2.0,
            );
            Prim::Image {
                keys: keys(row),
                rect: inner,
                overlay: Vec::new(),
                fallback: vec![
                    Prim::StrokeRect {
                        rect: inner,
                        color: placeholder.into(),
                        width: 1.0,
                    },
                    text_at(
                        rect.x + rect.w / 2.0,
                        mid_y,
                        "—",
                        font(11, false),
                        placeholder,
                        Align::Center,
                        Baseline::Middle,
                    ),
                ],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Row(&'static str);

    const STYLE: ListStyle = ListStyle {
        width: 200,
        height: 200,
        header_top: 24,
        row_height: 36,
        background: "#fff",
        border: "#000",
        header_fill: "#ccc",
        header_rule: "#999",
        stripe: "#eee",
        placeholder: "#aaa",
        prompt: "#666",
    };

    fn texts(f: &RenderFrame) -> Vec<(String, f64)> {
        fn walk(p: &Prim, out: &mut Vec<(String, f64)>) {
            match p {
                Prim::Text { text, x, .. } => out.push((text.clone(), *x)),
                Prim::Clip { prims, .. } => prims.iter().for_each(|p| walk(p, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for c in f.sorted_cmds() {
            walk(&c.prim, &mut out);
        }
        out
    }

    /// セルの値は自分の列の見出しと同じ x に並ぶ。
    #[test]
    fn cells_line_up_with_their_headers() {
        let columns = [
            Column {
                title: "A",
                width: 50,
                cell: Cell::Text(|r: &Row| r.0.to_string()),
            },
            Column {
                title: "B",
                width: 70,
                cell: Cell::Text(|r: &Row| format!("{}!", r.0)),
            },
        ];
        let f = build_list_frame((10, 0), &STYLE, "t", &columns, &[Row("x"), Row("y")]);
        let t = texts(&f);
        let x_of = |s: &str| t.iter().find(|(text, _)| text == s).unwrap().1;
        assert_eq!(x_of("A"), x_of("x"));
        assert_eq!(x_of("A"), x_of("y"));
        assert_eq!(x_of("B"), x_of("x!"));
        assert_eq!(x_of("B"), x_of("y!"));
    }

    /// 行数は表示できる分で切る。
    #[test]
    fn rows_are_capped() {
        let columns = [Column {
            title: "A",
            width: 50,
            cell: Cell::Text(|r: &Row| r.0.to_string()),
        }];
        let rows: Vec<Row> = (0..20).map(|_| Row("r")).collect();
        let f = build_list_frame((0, 0), &STYLE, "t", &columns, &rows);
        let n = texts(&f).iter().filter(|(s, _)| s == "r").count();
        assert_eq!(n, STYLE.max_rows());
    }
}
