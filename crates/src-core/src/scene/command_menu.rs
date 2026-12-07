//! ユニット / マップコマンドメニューの配置・表示リスト・クリック当たり判定。
//! 描画 ([`build_command_menu_frame`]) と判定 ([`hit_test_menu_item`]) は同じ
//! [`menu_area`] / [`item_top`] から作る。

use crate::command_menu::{CommandMenu, MenuActionId};
use crate::render::{Align, Area, Baseline, Layer, Prim, RenderFrame};
use crate::scene::widgets::{font, text_at};

/// メニュー枠の左上・幅・項目の高さ・上下の余白 (論理画面の px)。
pub const MENU_X: i32 = 200;
pub const MENU_Y: i32 = 12;
pub const MENU_WIDTH: i32 = 180;
pub const MENU_ITEM_HEIGHT: i32 = 26;
pub const MENU_PADDING: i32 = 6;

/// 項目の表示名と、枠の右上に出す種別名。
fn labels(menu: &CommandMenu) -> (Vec<String>, &'static str) {
    match menu {
        CommandMenu::Unit { items, .. } => (
            items.iter().map(|a| a.label().to_string()).collect(),
            "ユニット",
        ),
        CommandMenu::Map { items, .. } => (
            items.iter().map(|a| a.label().to_string()).collect(),
            "マップ",
        ),
    }
}

/// `count` 項目のメニュー枠。
pub fn menu_area(count: usize) -> Area {
    let h = MENU_ITEM_HEIGHT * count as i32 + MENU_PADDING * 2;
    Area::new(
        f64::from(MENU_X),
        f64::from(MENU_Y),
        f64::from(MENU_WIDTH),
        f64::from(h),
    )
}

/// `i` 番目 (0 始まり) の項目行の上端。
pub fn item_top(i: usize) -> i32 {
    MENU_Y + MENU_PADDING + MENU_ITEM_HEIGHT * i as i32
}

/// 論理画面の `(x, y)` が現在のメニューのどの項目に当たるか。当たらなければ `None`。
pub fn hit_test_menu_item(menu: Option<&CommandMenu>, x: i32, y: i32) -> Option<MenuActionId> {
    let menu = menu?;
    let count = labels(menu).0.len();
    let area = menu_area(count);
    let (fx, fy) = (f64::from(x), f64::from(y));
    if count == 0 || fx < area.x || fx >= area.x + area.w || fy < area.y || fy >= area.y + area.h {
        return None;
    }
    let idx = (0..count).find(|&i| (item_top(i)..item_top(i) + MENU_ITEM_HEIGHT).contains(&y))?;
    match menu {
        CommandMenu::Unit { items, .. } => Some(MenuActionId::Unit(items.get(idx)?.clone())),
        CommandMenu::Map { items, .. } => Some(MenuActionId::Map(*items.get(idx)?)),
    }
}

/// コマンドメニューの表示リスト (`clear: None`、`Layer::Menu`)。
pub fn build_command_menu_frame(menu: &CommandMenu) -> RenderFrame {
    let (items, title) = labels(menu);
    let area = menu_area(items.len());
    let mut f = RenderFrame::default();
    f.push(
        Layer::Menu,
        Prim::FillRect {
            rect: area,
            color: "rgba(20,24,40,0.95)".into(),
        },
    );
    f.push(
        Layer::Menu,
        Prim::StrokeRect {
            rect: area,
            color: "#f0e68c".into(),
            width: 2.0,
        },
    );
    f.push(
        Layer::Menu,
        text_at(
            area.x + area.w - 6.0,
            area.y + 2.0,
            title,
            font(11, false),
            "#9aa0b4",
            Align::Right,
            Baseline::Top,
        ),
    );
    for (i, label) in items.into_iter().enumerate() {
        f.push(
            Layer::Menu,
            text_at(
                area.x + 12.0,
                f64::from(item_top(i)) + 4.0,
                label,
                font(14, true),
                "#e6e6f0",
                Align::Left,
                Baseline::Top,
            ),
        );
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_menu::MapAction;

    fn map_menu() -> CommandMenu {
        CommandMenu::Map {
            items: vec![MapAction::EndTurn, MapAction::UnitList],
            cursor: 0,
        }
    }

    /// 描いた項目の行と、クリックで選ばれる項目が一致する。
    #[test]
    fn drawn_items_are_the_clicked_items() {
        let menu = map_menu();
        let f = build_command_menu_frame(&menu);
        let rows: Vec<(String, f64)> = f
            .sorted_cmds()
            .iter()
            .filter_map(|c| match &c.prim {
                Prim::Text {
                    text,
                    y,
                    align: Align::Left,
                    ..
                } => Some((text.clone(), *y)),
                _ => None,
            })
            .collect();
        let CommandMenu::Map { items, .. } = &menu else {
            unreachable!()
        };
        assert_eq!(rows.len(), items.len());
        for ((label, y), item) in rows.iter().zip(items) {
            assert_eq!(label, item.label());
            assert_eq!(
                hit_test_menu_item(Some(&menu), MENU_X + 20, *y as i32),
                Some(MenuActionId::Map(*item))
            );
        }
        // 枠の外は当たらない。
        assert_eq!(hit_test_menu_item(Some(&menu), MENU_X - 1, 30), None);
        let bottom = MENU_Y + MENU_PADDING * 2 + MENU_ITEM_HEIGHT * 2;
        assert_eq!(hit_test_menu_item(Some(&menu), MENU_X + 20, bottom), None);
    }
}
