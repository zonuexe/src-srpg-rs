//! マップ表示画面 / Map view.
//!
//! SRC 互換の 480×480 マップウィンドウに合わせる:
//! ```text
//! ┌────────────────────────┬──────────┐
//! │                        │          │
//! │  Map (15 × 15 タイル)  │  Status  │
//! │  = 480 × 480 px        │  Panel   │
//! │                        │  160px幅 │
//! │                        ├──────────┤
//! │                        │ Message  │
//! │                        │ Box      │
//! └────────────────────────┴──────────┘
//! ```
//!
//! - タイルは 32 px 固定 (元 SRC の標準サイズ)
//! - 15 × 15 = 480 × 480 px のビューポート
//! - 右パネルにユニット詳細（HP/EN/能力値/武器一覧）+ メッセージボックスを縦並び
//! - PaintString / Hotpoint の y=420 等 SRC 標準 480x480 想定座標が
//!   マップ領域内に収まる

pub const TILE_SIZE: u32 = 32;

/// 陣営ごとのユニット枠・塗りの色 (CSS カラー)。
pub const fn party_color(party: crate::Party) -> &'static str {
    match party {
        crate::Party::Player => "#1e88e5",
        // ＮＰＣ はプレイヤー側陣営。緑系で味方と区別。
        crate::Party::Npc => "#43a047",
        crate::Party::Enemy => "#e53935",
        crate::Party::Neutral => "#fdd835",
    }
}

/// ステータスバーは廃止し、ターン/ステージ情報は右パネル先頭に表示する。
/// 後方互換のため定数だけ残し、0 を割り当てる（render 側でこの値を加算しても
/// 影響しない）。
pub const STATUS_BAR_HEIGHT: u32 = 0;

/// ビューポートに収めるタイル数 (SRC 互換 480×480)。
pub const VIEW_TILES_X: u32 = 15;
pub const VIEW_TILES_Y: u32 = 15;

/// 右側のステータスパネル幅 (768 - 480 = 288)。オリジナル SRC のステータス窓幅に
/// 寄せ、武器名・能力名を切り詰めずに表示できる幅を確保する。
pub const STATUS_PANEL_WIDTH: u32 = 288;

/// 下部メッセージボックスの高さ (右パネル下部分を割く)。
pub const MESSAGE_BOX_HEIGHT: u32 = 144;
/// メッセージボックス内の顔グラ枠（左側）。
pub const PORTRAIT_SIZE: u32 = 64;

pub const MAP_VIEW_WIDTH: u32 = TILE_SIZE * VIEW_TILES_X + STATUS_PANEL_WIDTH;
pub const MAP_VIEW_HEIGHT: u32 = TILE_SIZE * VIEW_TILES_Y;

// 下部互換: 旧 INFO_BAR は MessageBox に統合済み。
pub const INFO_BAR_HEIGHT: u32 = MESSAGE_BOX_HEIGHT;

/// マップビュー左上を基準にしたタイル領域の矩形（pixel）。
pub const MAP_AREA_X: u32 = 0;
pub const MAP_AREA_Y: u32 = STATUS_BAR_HEIGHT;
pub const MAP_AREA_W: u32 = TILE_SIZE * VIEW_TILES_X;
pub const MAP_AREA_H: u32 = TILE_SIZE * VIEW_TILES_Y;

/// ステータスパネル領域 (右側全高)。旧実装は下部にメッセージボックスを割いていたが、
/// サイドバーのメッセージ表示は廃止し、右パネルは全高をステータスに使う。
pub const STATUS_PANEL_X: u32 = MAP_AREA_W;
pub const STATUS_PANEL_Y: u32 = STATUS_BAR_HEIGHT;
pub const STATUS_PANEL_H: u32 = MAP_AREA_H;

/// メッセージボックス領域 (廃止済み・後方互換のため定数のみ残す)。
pub const MESSAGE_BOX_X: u32 = MAP_AREA_W;
pub const MESSAGE_BOX_Y: u32 = STATUS_PANEL_Y + STATUS_PANEL_H;

/// マップカーソル上のユニットについて、ステータスパネルが表示する判定結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusPanelView {
    /// 武器ごとの現在使用可否 (ユニットデータの武装順)。必要技能・気力・EN・残弾。
    pub weapon_firable: Vec<bool>,
    /// 末尾の戦闘予測行。攻撃できる敵対ユニットが居なければ `None`。
    pub forecast: Option<PanelForecast>,
}

/// ステータスパネル末尾の戦闘予測行 (`▶相手 命中x% 与y`) の表示データ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelForecast {
    /// 予測相手の愛称。
    pub target: String,
    /// 命中率 (%)。
    pub hit_pct: i32,
    /// 与ダメージ。
    pub damage: i64,
}

/// マップカーソル上のユニットのステータスパネル用判定 (武器の使用可否と戦闘予測)。
/// カーソル上にユニットが居なければ `None`。
pub fn status_panel_view(app: &crate::App) -> Option<StatusPanelView> {
    let (cx, cy) = app.map_cursor()?;
    let db = app.database();
    let idx = db
        .unit_instances
        .iter()
        .position(|u| !u.off_map && (u.x, u.y) == (cx, cy))?;
    let weapon_firable = db
        .unit_by_name(&db.unit_instances[idx].unit_data_name)
        .map(|d| {
            d.weapons
                .iter()
                .map(|w| app.weapon_firable(idx, w))
                .collect()
        })
        .unwrap_or_default();
    Some(StatusPanelView {
        weapon_firable,
        forecast: panel_forecast(app, idx),
    })
}

/// `atk_idx` が、いまの位置から攻撃できる最も近い敵対ユニットへの戦闘予測 (同距離なら
/// 威力の高い武器)。武器の選び方と予測は実際の攻撃と同じ
/// (`pick_attack_weapon` / `forecast_strike`)。
fn panel_forecast(app: &crate::App, atk_idx: usize) -> Option<PanelForecast> {
    let db = app.database();
    let (_, atk_unit) = db.effective_combat_data(atk_idx)?;
    let a = &db.unit_instances[atk_idx];
    let mut best: Option<(u32, usize, crate::data::unit::WeaponData)> = None;
    for (def_idx, d) in db.unit_instances.iter().enumerate() {
        if d.off_map || !d.party.is_hostile_to(a.party) {
            continue;
        }
        let dist = crate::combat::manhattan((a.x, a.y), (d.x, d.y));
        let Some(w) = crate::App::pick_attack_weapon(
            &atk_unit,
            dist,
            None,
            a.charged,
            false,
            a.has_condition("突撃"),
            |w| app.weapon_firable(atk_idx, w) && app.combination_ok_vs(atk_idx, w, (d.x, d.y)),
            |w| app.weapon_skill_ok(atk_idx, w) && app.combination_ok_vs(atk_idx, w, (d.x, d.y)),
        ) else {
            continue;
        };
        let take = match &best {
            None => true,
            Some((bd, _, bw)) => dist < *bd || (dist == *bd && w.power > bw.power),
        };
        if take {
            best = Some((dist, def_idx, w));
        }
    }
    let (_, def_idx, weapon) = best?;
    let p = app.forecast_strike(atk_idx, def_idx, &weapon)?;
    let d = &db.unit_instances[def_idx];
    let target = db
        .pilot_by_name(&d.pilot_name)
        .map_or_else(|| d.pilot_name.clone(), |p| p.nickname.clone());
    Some(PanelForecast {
        target,
        hit_pct: p.hit_chance.clamp(0, 100),
        damage: p.damage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_color_is_distinct_per_party() {
        let colors = [
            party_color(crate::Party::Player),
            party_color(crate::Party::Npc),
            party_color(crate::Party::Enemy),
            party_color(crate::Party::Neutral),
        ];
        for (i, a) in colors.iter().enumerate() {
            for (j, b) in colors.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn dimensions_match_constants() {
        assert_eq!(MAP_VIEW_WIDTH, 15 * 32 + 288);
        assert_eq!(MAP_VIEW_HEIGHT, 15 * 32);
        assert_eq!(MAP_VIEW_WIDTH, 768);
        assert_eq!(MAP_VIEW_HEIGHT, 480);
        assert_eq!(MAP_AREA_W, 480);
        assert_eq!(MAP_AREA_H, 480);
        // キャンバス幅とマップビュー幅は一致 (ox=0 で中央寄せ)。
        assert_eq!(MAP_VIEW_WIDTH, crate::CANVAS_WIDTH);
    }
}

/// 盤面座標 (0 始まり) のタイル左上が、マップウィンドウ上で何ピクセル目にあるか。
/// 原典 `GUI.MapToPixelX/Y` (原典はウィンドウ中央のマス `MapX/MapY` を基準にするが、
/// 本実装はビュー左上のマス `scroll` を基準にする)。
///
/// マップウィンドウの左上はキャンバスの左上と一致する (`MAP_AREA_X/Y` = 0) ので、
/// 戻り値はそのままキャンバス座標でもある。ビュー外のマスは負や 480 以上を返す。
/// 引数が符号付きなのは、スクリプトが盤外の座標 (`WX(0)` 等) を渡せるため。
pub fn map_to_pixel(tx: i64, ty: i64, scroll: (u32, u32)) -> (i64, i64) {
    let ts = i64::from(TILE_SIZE);
    (
        i64::from(MAP_AREA_X) + (tx - i64::from(scroll.0)) * ts,
        i64::from(MAP_AREA_Y) + (ty - i64::from(scroll.1)) * ts,
    )
}

/// [`map_to_pixel`] の小数版。移動スライド中の補間位置 (マスの途中) に使う。
pub fn map_to_pixel_f(fx: f64, fy: f64, scroll: (u32, u32)) -> (f64, f64) {
    let ts = f64::from(TILE_SIZE);
    (
        f64::from(MAP_AREA_X) + (fx - f64::from(scroll.0)) * ts,
        f64::from(MAP_AREA_Y) + (fy - f64::from(scroll.1)) * ts,
    )
}

/// 盤面座標のタイル中心のピクセル位置 (演出の中心点)。
pub fn map_to_pixel_center(tx: i64, ty: i64, scroll: (u32, u32)) -> (f64, f64) {
    let half = f64::from(TILE_SIZE) / 2.0;
    let (px, py) = map_to_pixel_f(tx as f64, ty as f64, scroll);
    (px + half, py + half)
}

/// マップウィンドウ上のピクセル位置にある盤面座標 (0 始まり)。原典 `GUI.PixelToMapX/Y`。
/// 原典はウィンドウ外の値を端に丸めるが、クリック判定ではウィンドウ外 (右の
/// ステータス欄など) を盤面と区別したいので `None` を返す。盤面サイズは見ない。
pub fn pixel_to_map(px: i32, py: i32, scroll: (u32, u32)) -> Option<(u32, u32)> {
    let lx = i64::from(px) - i64::from(MAP_AREA_X);
    let ly = i64::from(py) - i64::from(MAP_AREA_Y);
    if lx < 0 || ly < 0 || lx >= i64::from(MAP_AREA_W) || ly >= i64::from(MAP_AREA_H) {
        return None;
    }
    let ts = i64::from(TILE_SIZE);
    let tx = u32::try_from(lx / ts).ok()?;
    let ty = u32::try_from(ly / ts).ok()?;
    Some((tx + scroll.0, ty + scroll.1))
}

/// 盤面座標のマスがマップウィンドウに映っているか。
pub const fn tile_in_view(tx: u32, ty: u32, scroll: (u32, u32)) -> bool {
    tx >= scroll.0 && tx < scroll.0 + VIEW_TILES_X && ty >= scroll.1 && ty < scroll.1 + VIEW_TILES_Y
}

#[cfg(test)]
mod px_tests {
    use super::*;

    #[test]
    fn pixel_to_map_corners() {
        assert_eq!(pixel_to_map(0, 0, (0, 0)), Some((0, 0)));
        let last = (TILE_SIZE * VIEW_TILES_X - 1) as i32;
        assert_eq!(
            pixel_to_map(last, last, (0, 0)),
            Some((VIEW_TILES_X - 1, VIEW_TILES_Y - 1))
        );
        // スクロール分だけ盤面座標がずれる。
        assert_eq!(pixel_to_map(0, 0, (3, 5)), Some((3, 5)));
    }

    #[test]
    fn pixel_to_map_outside_returns_none() {
        // 右パネル領域
        assert_eq!(pixel_to_map((MAP_AREA_W + 1) as i32, 10, (0, 0)), None);
        // 下端の外
        assert_eq!(pixel_to_map(10, (MAP_AREA_H + 1) as i32, (0, 0)), None);
        // マイナス
        assert_eq!(pixel_to_map(-1, -1, (0, 0)), None);
    }

    #[test]
    fn map_to_pixel_round_trips_through_pixel_to_map() {
        let scroll = (4, 7);
        for ty in scroll.1..scroll.1 + VIEW_TILES_Y {
            for tx in scroll.0..scroll.0 + VIEW_TILES_X {
                assert!(tile_in_view(tx, ty, scroll));
                let (px, py) = map_to_pixel(i64::from(tx), i64::from(ty), scroll);
                let (cx, cy) = map_to_pixel_center(i64::from(tx), i64::from(ty), scroll);
                assert_eq!((cx, cy), (px as f64 + 16.0, py as f64 + 16.0));
                // タイル内のどの画素もそのマスへ戻る。
                for (dx, dy) in [(0, 0), (31, 0), (0, 31), (31, 31)] {
                    assert_eq!(
                        pixel_to_map(px as i32 + dx, py as i32 + dy, scroll),
                        Some((tx, ty))
                    );
                }
            }
        }
        // ビュー外のマスはウィンドウ外のピクセルになる。
        assert!(!tile_in_view(3, 7, scroll));
        assert_eq!(map_to_pixel(3, 7, scroll), (-32, 0));
    }
}

/// マップ攻撃の目標地点選択中に塗るマス (`App::map_attack_select_tiles`)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapAttackTiles {
    /// 目標地点に選べるマス。
    pub targets: Vec<(u32, u32)>,
    /// 仮決めした目標地点 (無ければカーソル位置が選べるマスならそこ) を狙ったときの効果範囲。
    pub area: Vec<(u32, u32)>,
}

/// 対象選択中 (攻撃 / 精神 / 修理・補給 / アビリティ) に光らせるマス
/// (`App::target_select_tiles`)。クリックを受け付けるマスと一致する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetTiles {
    pub tiles: Vec<(u32, u32)>,
    pub tint: TargetTint,
}

/// 対象マスの色分け。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetTint {
    /// 敵を対象に取る (攻撃 / 敵対象の精神・アビリティ)。
    Hostile,
    /// 味方を対象に取る。
    Friendly,
}

// ===== 表示リスト (`docs/RENDER_REDESIGN.md` R1a) =====

/// マップ画面全体の表示リスト。盤面・右のステータスパネル・スクリプト描画・戦闘演出・
/// 戦闘会話窓・コマンドメニューを重ねる。
///
/// `.eve` が Hotpoint 付きの独自画面 (タイトル・OP・難易度設定など) を描いている間は、
/// それが完結した UI なのでスクリプト描画だけを出す (エンジンのステータスパネルや
/// 暗幕を重ねない)。マップが無ければ盤面の代わりに黒地を敷き、スクリプトも対話も
/// 無いときだけ「マップが読み込まれていません」と出す (ストーリー演出を遮らない)。
pub fn build_map_screen_frame(view: &crate::scene::frame::FrameView) -> crate::render::RenderFrame {
    use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};
    use crate::scene::{combat_view, command_menu, script_view, status_panel};

    let mut f = RenderFrame::new(super::LETTERBOX_COLOR);
    let script = script_view::build_script_frame(view.script_overlay);
    let scripting = !view.script_overlay.cmds.is_empty();
    if scripting && !view.hotpoints.is_empty() {
        f.append(script);
        return f;
    }
    if let Some(board) = build_map_frame(view) {
        f.append(board);
    }
    match status_panel::build_status_panel_frame(view) {
        Some(panel) => f.append(panel),
        None => {
            let (ox, oy) = crate::Scene::MapView.origin();
            let area = Area::new(
                f64::from(ox),
                f64::from(oy),
                f64::from(MAP_VIEW_WIDTH),
                f64::from(MAP_VIEW_HEIGHT),
            );
            f.push(
                Layer::Background,
                Prim::FillRect {
                    rect: area,
                    color: "#000".into(),
                },
            );
            if !scripting && view.dialog.is_none() {
                f.push(
                    Layer::Background,
                    Prim::Text {
                        x: area.x + area.w / 2.0,
                        y: area.y + area.h / 2.0,
                        text: "マップが読み込まれていません".to_string(),
                        font: Font::italic(12),
                        color: "#666".into(),
                        align: Align::Center,
                        baseline: Baseline::Middle,
                    },
                );
            }
        }
    }
    f.append(script);
    if let Some(anim) = view.battle_anim {
        f.append(combat_view::build_battle_effects_frame(anim, view.scroll));
        if let Some(win) =
            combat_view::build_combat_window_frame(view.database, anim, view.last_message)
        {
            f.append(win);
        }
    }
    if let Some(m) = view.command_menu {
        f.append(command_menu::build_command_menu_frame(m));
    }
    f
}

/// マップ画面の盤面部分 (地形・移動範囲・行動範囲・ユニット・カーソル) の表示リスト
/// (`clear` は `None`)。マップが読み込まれていなければ `None`。
pub fn build_map_frame(
    view: &crate::scene::frame::FrameView,
) -> Option<crate::render::RenderFrame> {
    use crate::command_menu::ActionMode;
    use crate::render::{Align, Area, Baseline, Font, Layer, Prim, RenderFrame};

    let map = view.database.map.as_ref()?;
    let db = view.database;
    let tile = f64::from(TILE_SIZE);
    let scroll = view.scroll;
    let to_screen =
        |tx: u32, ty: u32| -> (i64, i64) { map_to_pixel(i64::from(tx), i64::from(ty), scroll) };
    let in_view = |tx: u32, ty: u32| -> bool { tile_in_view(tx, ty, scroll) };
    let cell_area = |(px, py): (i64, i64)| Area::new(px as f64, py as f64, tile, tile);
    let centered = |x: f64, y: f64, text: &str, size_px: u32, color| Prim::Text {
        x,
        y,
        text: text.to_string(),
        font: Font::new(size_px, true),
        color,
        align: Align::Center,
        baseline: Baseline::Middle,
    };

    let mut f = RenderFrame::default();

    // 地形。素材の画像が無ければ地形クラスの色と記号で塗る。
    for y in scroll.1..(scroll.1 + VIEW_TILES_Y).min(map.height) {
        for x in scroll.0..(scroll.0 + VIEW_TILES_X).min(map.width) {
            let (_, hints, color, glyph) = db.terrain_display(map.cell(x, y).terrain_id);
            let (px, py) = to_screen(x, y);
            let rect = cell_area((px, py));
            let mut fallback = vec![
                Prim::FillRect {
                    rect,
                    color: color.into(),
                },
                Prim::StrokeRect {
                    rect: Area::new(rect.x + 0.5, rect.y + 0.5, tile - 1.0, tile - 1.0),
                    color: "rgba(0,0,0,0.15)".into(),
                    width: 1.0,
                },
            ];
            if !glyph.is_empty() {
                fallback.push(centered(
                    rect.x + tile / 2.0,
                    rect.y + tile / 2.0,
                    glyph,
                    14,
                    "rgba(0,0,0,0.55)".into(),
                ));
            }
            f.push(
                Layer::MapLower,
                Prim::Image {
                    keys: hints,
                    rect,
                    overlay: Vec::new(),
                    fallback,
                },
            );
        }
    }

    // 範囲の塗り (ユニットの下)。
    let mut tint = |tiles: &mut dyn Iterator<Item = (u32, u32)>, color: &'static str| {
        for (rx, ry) in tiles {
            if in_view(rx, ry) {
                f.push(
                    Layer::Ranges,
                    Prim::FillRect {
                        rect: cell_area(to_screen(rx, ry)),
                        color: color.into(),
                    },
                );
            }
        }
    };
    match &view.action_mode {
        // カーソル位置のユニットの移動範囲。移動判定と同じ `unit_move_range` を使う。
        ActionMode::Browse => {
            if let Some((cx, cy)) = view.cursor {
                if let Some(u) = db.units_at(cx, cy).next() {
                    let color = match u.party {
                        crate::Party::Player => "rgba(33,150,243,0.35)",
                        crate::Party::Npc => "rgba(76,175,80,0.35)",
                        crate::Party::Enemy => "rgba(229,57,53,0.35)",
                        crate::Party::Neutral => "rgba(253,216,53,0.35)",
                    };
                    let mut range = db
                        .unit_move_range(&u.uid)
                        .into_keys()
                        .filter(|&p| p != (cx, cy));
                    tint(&mut range, color);
                }
            }
        }
        ActionMode::PostMoveMenu { .. } => {}
        ActionMode::MoveSelect { uid } => {
            tint(
                &mut db.unit_move_range(uid).into_keys(),
                "rgba(33,150,243,0.40)",
            );
        }
        ActionMode::AttackSelect { .. }
        | ActionMode::SpiritTarget { .. }
        | ActionMode::SupportTarget { .. }
        | ActionMode::AbilityTarget { .. } => {
            // core が受付と同じ判定で求めた対象マス (敵対象=赤 / 味方対象=緑)。
            if let Some(t) = &view.target_tiles {
                let color = match t.tint {
                    TargetTint::Hostile => "rgba(229,57,53,0.40)",
                    TargetTint::Friendly => "rgba(76,175,80,0.45)",
                };
                tint(&mut t.tiles.iter().copied(), color);
            }
        }
        ActionMode::MapAttackSelect { .. } | ActionMode::MapAbilitySelect { .. } => {
            // 目標地点に選べるマスを橙、狙った効果範囲を赤。
            if let Some(t) = &view.map_attack_tiles {
                tint(&mut t.targets.iter().copied(), "rgba(255,152,0,0.30)");
                tint(&mut t.area.iter().copied(), "rgba(229,57,53,0.50)");
            }
        }
        ActionMode::LandingSelect { candidates, .. } => {
            tint(&mut candidates.iter().copied(), "rgba(253,216,53,0.45)");
        }
    }

    // ユニット。退避中 (off_map) は描かない。素材の画像があれば画像に勢力色の枠と
    // 勢力ラベル、無ければ勢力色のチップ。行動済みは上から暗くする。
    for u in db.unit_instances.iter() {
        if u.off_map || u.x >= map.width || u.y >= map.height || !in_view(u.x, u.y) {
            continue;
        }
        let (mut px, mut py) = to_screen(u.x, u.y);
        // 移動スライド中は経路上の補間位置。
        let sliding = view.move_anim.filter(|m| m.uid == u.uid);
        if let Some(m) = sliding {
            let (fx, fy) = m.position();
            let (sx, sy) = map_to_pixel_f(fx, fy, scroll);
            px = sx.round() as i64;
            py = sy.round() as i64;
        }
        // 戦闘演出の前半 (進捗 0..0.4) は攻撃側を対象へ突き出す。格闘は前方、
        // 射撃・ビームはわずかに後方 (反動)。
        if let Some(anim) = view.battle_anim.filter(|_| sliding.is_none()) {
            if (u.x, u.y) == anim.attacker && anim.attacker != anim.defender {
                let window = (anim.progress() / 0.4).clamp(0.0, 1.0);
                if window < 1.0 {
                    let amt = (window * std::f64::consts::PI).sin();
                    let dx = f64::from(anim.defender.0) - f64::from(anim.attacker.0);
                    let dy = f64::from(anim.defender.1) - f64::from(anim.attacker.1);
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    let mag = match anim.kind {
                        crate::AttackKind::Melee => 0.38 * tile,
                        _ => -0.16 * tile,
                    };
                    px += (dx / len * amt * mag).round() as i64;
                    py += (dy / len * amt * mag).round() as i64;
                }
            }
        }
        let (x, y) = (px as f64, py as f64);
        let party = u.party.short_label();
        let mut keys = Vec::new();
        if let Some(d) = db.unit_by_name(&u.unit_data_name) {
            if !d.bitmap.is_empty() {
                keys.push(d.bitmap.clone());
            }
        }
        keys.push(u.unit_data_name.clone());
        let pad = 2.0;
        let cell = tile - pad * 2.0;
        let image_rect = Area::new(x + pad, y + pad, cell, cell);
        let overlay = vec![
            Prim::StrokeRect {
                rect: image_rect,
                color: party_color(u.party).into(),
                width: 2.0,
            },
            Prim::FillRect {
                rect: Area::new(x + cell - 8.0, y + cell - 8.0, 12.0, 12.0),
                color: "rgba(0,0,0,0.7)".into(),
            },
            centered(x + cell - 2.0, y + cell - 2.0, party, 9, "#fff".into()),
        ];
        // 画像が無いときのチップ。
        let (cx, cy, size) = (x + 3.0, y + 3.0, tile - 6.0);
        let label: String = u.unit_data_name.chars().take(4).collect();
        let fallback = vec![
            Prim::FillRect {
                rect: Area::new(cx, cy, size, size),
                color: party_color(u.party).into(),
            },
            Prim::StrokeRect {
                rect: Area::new(cx + 0.5, cy + 0.5, size - 1.0, size - 1.0),
                color: "rgba(0,0,0,0.55)".into(),
                width: 1.0,
            },
            Prim::FillRect {
                rect: Area::new(cx + 1.0, cy + 1.0, size - 2.0, size * 0.4),
                color: "rgba(255,255,255,0.85)".into(),
            },
            centered(cx + size / 2.0, cy + size * 0.25, &label, 9, "#111".into()),
            centered(cx + size / 2.0, cy + size * 0.72, party, 11, "#fff".into()),
        ];
        f.push(
            Layer::Units,
            Prim::Image {
                keys,
                rect: image_rect,
                overlay,
                fallback,
            },
        );
        if u.has_acted {
            f.push(
                Layer::Units,
                Prim::FillRect {
                    rect: cell_area(to_screen(u.x, u.y)),
                    color: "rgba(0,0,0,0.45)".into(),
                },
            );
        }
    }

    if let Some((cx, cy)) = view.cursor {
        if cx < map.width && cy < map.height && in_view(cx, cy) {
            let (px, py) = to_screen(cx, cy);
            f.push(
                Layer::Cursor,
                Prim::StrokeRect {
                    rect: Area::new(px as f64 + 1.5, py as f64 + 1.5, tile - 3.0, tile - 3.0),
                    color: "#ffeb3b".into(),
                    width: 3.0,
                },
            );
        }
    }
    Some(f)
}
