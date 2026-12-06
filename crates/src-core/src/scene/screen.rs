//! 画面の座標系と、その間の変換 / Screen coordinate systems.
//!
//! 座標系は外側から順に 4 つある。変換はそれぞれ 1 か所に置き、ほかで計算し直さない。
//!
//! | 座標系 | 原点・単位 | 変換 |
//! |--------|-----------|------|
//! | クライアント (ブラウザの CSS px) | ページ左上 | [`client_to_logical`] で論理画面へ |
//! | 論理画面 (`CANVAS_WIDTH`×`CANVAS_HEIGHT` = 768×480) | キャンバス左上・1 px | [`super::Scene::origin`] を引くとシーン座標 |
//! | シーン座標 | シーン左上 (論理画面の中央に寄せる) | マップ画面では [`super::map_view::pixel_to_map`] で盤面へ |
//! | 盤面 (0 始まりのマス) | マップ左上のマス | [`super::map_view::map_to_pixel`] でマップウィンドウ上の px へ (原典 `MapToPixelX/Y`) |
//!
//! スクリプトのマップ座標 (1 始まり) と盤面 (0 始まり) の境界は
//! `event_runtime::coord` が受け持つ。

/// クライアント座標 (CSS px) を論理画面の画素座標にする。
///
/// キャンバスは CSS で拡大表示されるので、表示矩形 `rect` (= `getBoundingClientRect`
/// の left / top / width / height) と論理解像度の比で割り戻す。結果はその点を含む
/// 論理画素 (切り捨て)。四捨五入すると画素の右半分がとなりの画素 (タイル境界では
/// となりのマス) に入ってしまう。
pub fn client_to_logical(client: (f64, f64), rect: (f64, f64, f64, f64)) -> (i32, i32) {
    let (left, top, width, height) = rect;
    let sx = f64::from(crate::CANVAS_WIDTH) / width.max(1.0);
    let sy = f64::from(crate::CANVAS_HEIGHT) / height.max(1.0);
    (
        ((client.0 - left) * sx).floor() as i32,
        ((client.1 - top) * sy).floor() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_to_logical_scales_and_floors() {
        // 1.5 倍表示 (1152×720) をページの (10, 20) に置いた場合。
        let rect = (10.0, 20.0, 1152.0, 720.0);
        assert_eq!(client_to_logical((10.0, 20.0), rect), (0, 0));
        // 論理 31.67 px はまだ 31 画素目 (マス 0)。四捨五入だとマス 1 に入る。
        assert_eq!(client_to_logical((10.0 + 47.5, 20.0), rect), (31, 0));
        assert_eq!(client_to_logical((10.0 + 48.0, 20.0), rect), (32, 0));
        assert_eq!(
            client_to_logical((10.0 + 1151.9, 20.0 + 719.9), rect),
            (767, 479)
        );
        // 左上より外は負。
        assert_eq!(client_to_logical((9.0, 19.0), rect), (-1, -1));
    }

    #[test]
    fn client_to_logical_survives_a_zero_sized_rect() {
        // 非表示中 (幅 0) でも 0 除算しない。
        let (x, y) = client_to_logical((5.0, 5.0), (0.0, 0.0, 0.0, 0.0));
        assert!(x >= 0 && y >= 0);
    }
}
