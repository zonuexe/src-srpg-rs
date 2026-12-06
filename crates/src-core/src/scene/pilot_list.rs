//! パイロット一覧画面 / Pilot list overview.
//!
//! シナリオのパイロットデータ (`catalog.pilots`) を表で見せる。表の組み立ては
//! [`super::data_list`]。

use crate::data::pilot::{PilotData, Sex};
use crate::db::GameDatabase;
use crate::render::RenderFrame;
use crate::scene::data_list::{build_list_frame, Cell, Column, ListStyle};
use crate::scene::Scene;

/// 画面サイズ (pixel)。Main.frm の幅に合わせつつ、高さは表項目数に応じて広めに。
pub const PILOT_LIST_WIDTH: u32 = 568;
pub const PILOT_LIST_HEIGHT: u32 = 432;

/// 表の外形と配色。行の高さは顔グラ 32×32 + 余白 4 を収める。
pub const STYLE: ListStyle = ListStyle {
    width: PILOT_LIST_WIDTH,
    height: PILOT_LIST_HEIGHT,
    header_top: 24,
    row_height: 36,
    background: "#f4f4ec",
    border: "#444",
    header_fill: "#dadad0",
    header_rule: "#999",
    stripe: "#eae8d8",
    placeholder: "#a8a89a",
    prompt: "#666",
};

const fn text(
    title: &'static str,
    width: u32,
    value: fn(&PilotData) -> String,
) -> Column<PilotData> {
    Column {
        title,
        width,
        cell: Cell::Text(value),
    }
}

/// 列の定義 (表示順)。先頭の "顔" はサムネイル。
pub const COLUMNS: &[Column<PilotData>] = &[
    Column {
        title: "顔",
        width: 40,
        cell: Cell::Image(face_keys),
    },
    text("名前", 80, |p| p.name.clone()),
    text("愛称", 64, |p| p.nickname.clone()),
    text("性別", 28, |p| {
        match p.sex {
            Sex::Male => "男",
            Sex::Female => "女",
            Sex::Unspecified => "-",
        }
        .to_string()
    }),
    text("クラス", 68, |p| p.class.clone()),
    text("地形", 48, |p| p.adaption.as_str().to_string()),
    text("SP", 28, |p| {
        p.sp.map_or_else(|| "-".to_string(), |v| v.to_string())
    }),
    text("Exp", 36, |p| p.exp_value.to_string()),
    text("格", 28, |p| p.infight.to_string()),
    text("射", 28, |p| p.shooting.to_string()),
    text("命", 28, |p| p.hit.to_string()),
    text("回", 28, |p| p.dodge.to_string()),
    text("反", 28, |p| p.intuition.to_string()),
    text("技", 28, |p| p.technique.to_string()),
];

/// 顔グラの素材名: `bitmap` (空なら愛称) → 名前の順に引く。
fn face_keys(p: &PilotData) -> Vec<String> {
    let hint = p
        .bitmap
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(p.nickname.as_str());
    vec![hint.to_string(), p.name.clone()]
}

/// パイロット一覧の表示リスト。
pub fn build_frame(db: &GameDatabase) -> RenderFrame {
    let pilots = &db.catalog.pilots;
    build_list_frame(
        Scene::PilotList.origin(),
        &STYLE,
        &format!("パイロット一覧 ({} 件)", pilots.len()),
        COLUMNS,
        pilots,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_total_width_fits() {
        let sum: u32 = COLUMNS.iter().map(|c| c.width).sum();
        assert!(sum + 8 <= PILOT_LIST_WIDTH);
    }

    #[test]
    fn at_least_a_few_rows_visible() {
        assert!(STYLE.max_rows() >= 5);
    }
}
