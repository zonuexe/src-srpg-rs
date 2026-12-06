//! ユニット一覧画面 / Unit list overview.
//!
//! シナリオのユニットデータ (`catalog.units`) を表で見せる。表の組み立ては
//! [`super::data_list`]。

use crate::data::unit::UnitData;
use crate::db::GameDatabase;
use crate::render::RenderFrame;
use crate::scene::data_list::{build_list_frame, Cell, Column, ListStyle};
use crate::scene::Scene;

pub const UNIT_LIST_WIDTH: u32 = 568;
pub const UNIT_LIST_HEIGHT: u32 = 432;

/// 表の外形と配色。
pub const STYLE: ListStyle = ListStyle {
    width: UNIT_LIST_WIDTH,
    height: UNIT_LIST_HEIGHT,
    header_top: 24,
    row_height: 36,
    background: "#eef4f8",
    border: "#445566",
    header_fill: "#cfd9e0",
    header_rule: "#778899",
    stripe: "#dfe7ec",
    placeholder: "#9aa0a8",
    prompt: "#5a6b78",
};

const fn text(title: &'static str, width: u32, value: fn(&UnitData) -> String) -> Column<UnitData> {
    Column {
        title,
        width,
        cell: Cell::Text(value),
    }
}

/// 列の定義 (表示順)。先頭の "画像" はサムネイル。
pub const COLUMNS: &[Column<UnitData>] = &[
    Column {
        title: "画像",
        width: 40,
        cell: Cell::Image(image_keys),
    },
    text("ユニット名", 80, |u| u.name.clone()),
    text("愛称", 72, |u| u.nickname.clone()),
    text("クラス", 56, |u| u.class.clone()),
    text("サイズ", 36, |u| u.size.label().to_string()),
    text("HP", 48, |u| u.hp.to_string()),
    text("EN", 40, |u| u.en.to_string()),
    text("装甲", 40, |u| u.armor.to_string()),
    text("運動性", 44, |u| u.mobility.to_string()),
    text("地形", 48, |u| u.adaption.as_str().to_string()),
    text("移動", 48, |u| {
        format!("{}/{}", u.transportation, u.speed)
    }),
];

/// ユニット画像の素材名: `bitmap` (空なら名前)。
fn image_keys(u: &UnitData) -> Vec<String> {
    let hint = if u.bitmap.is_empty() {
        &u.name
    } else {
        &u.bitmap
    };
    vec![hint.clone()]
}

/// ユニット一覧の表示リスト。
pub fn build_frame(db: &GameDatabase) -> RenderFrame {
    let units = &db.catalog.units;
    build_list_frame(
        Scene::UnitList.origin(),
        &STYLE,
        &format!("ユニット一覧 ({} 件)", units.len()),
        COLUMNS,
        units,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_total_width_fits() {
        let sum: u32 = COLUMNS.iter().map(|c| c.width).sum();
        assert!(sum + 8 <= UNIT_LIST_WIDTH);
    }

    #[test]
    fn at_least_a_few_rows_visible() {
        assert!(STYLE.max_rows() >= 5);
    }
}
