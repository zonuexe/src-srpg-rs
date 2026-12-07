//! 盤面の表示リスト (`scene::map_view::build_map_frame`)。

use super::*;
use crate::render::{Layer, Prim};

fn board(app: &App) -> crate::render::RenderFrame {
    crate::scene::map_view::build_map_frame(&crate::scene::frame::FrameView::build(app))
        .expect("マップがあれば盤面を組み立てる")
}

/// 地形 → 範囲 → ユニット → カーソルの順に重なり、範囲の塗りはユニットの下に来る。
/// 画像の無いユニットは勢力色のチップで描き、行動済みは上から暗くする。
#[test]
fn board_layers_ranges_under_units_and_cursor_on_top() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "テスト機", 3, 3);
    app.map_cursor = Some((3, 3));
    let uid = first_player_uid(&app);
    app.database_mut().unit_by_uid_mut(&uid).unwrap().has_acted = true;

    let frame = board(&app);
    let cmds = frame.sorted_cmds();
    let layers: Vec<Layer> = cmds.iter().map(|c| c.layer).collect();
    for layer in [Layer::MapLower, Layer::Ranges, Layer::Units, Layer::Cursor] {
        assert!(layers.contains(&layer), "{layer:?} が無い");
    }
    // 範囲の塗りはユニットより先 (ユニットに色がかからない)。
    let first = |l: Layer| layers.iter().position(|x| *x == l).unwrap();
    assert!(first(Layer::MapLower) < first(Layer::Ranges));
    assert!(first(Layer::Ranges) < first(Layer::Units));
    assert!(first(Layer::Units) < first(Layer::Cursor));
    // 盤面にはステータスパネル等を含めない (従来の描画関数が上に重ねる)。
    assert!(frame.clear.is_none());
    assert!(layers.iter().all(|l| *l <= Layer::Cursor));

    // 1 マス 32px、スクロール 0 なので (3,3) は (96,96)。
    let unit = cmds
        .iter()
        .find_map(|c| match &c.prim {
            Prim::Image {
                keys,
                rect,
                fallback,
                ..
            } if c.layer == Layer::Units => Some((keys.clone(), *rect, fallback.clone())),
            _ => None,
        })
        .expect("ユニットの画像");
    assert_eq!(unit.0, vec!["テスト機".to_string()]);
    assert_eq!((unit.1.x, unit.1.y, unit.1.w), (98.0, 98.0, 28.0));
    assert!(unit
        .2
        .iter()
        .any(|p| matches!(p, Prim::Text { text, .. } if text == "テスト機")));
    // 行動済みの暗転はユニットの直後。
    let pos = cmds
        .iter()
        .position(|c| matches!(c.prim, Prim::Image { .. }) && c.layer == Layer::Units)
        .unwrap();
    assert!(matches!(
        cmds[pos + 1].prim,
        Prim::FillRect { ref color, .. } if color == "rgba(0,0,0,0.45)"
    ));
    // カーソルは最後。
    assert!(matches!(
        cmds.last().unwrap().prim,
        Prim::StrokeRect { ref color, .. } if color == "#ffeb3b"
    ));
}

#[test]
fn board_needs_a_map() {
    let app = App::new();
    assert!(
        crate::scene::map_view::build_map_frame(&crate::scene::frame::FrameView::build(&app))
            .is_none()
    );
}

fn panel_texts(app: &App) -> Vec<String> {
    let view = crate::scene::frame::FrameView::build(app);
    let frame = crate::scene::status_panel::build_status_panel_frame(&view)
        .expect("マップがあればパネルを出す");
    assert!(frame.clear.is_none());
    frame
        .sorted_cmds()
        .iter()
        .inspect(|c| assert_eq!(c.layer, Layer::StatusWindow))
        .filter_map(|c| match &c.prim {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// ステータスパネル: カーソルが無ければ案内、ユニットの上なら機体名と HP を出し、
/// パネルはすべてステータス窓の層に積む。
#[test]
fn status_panel_follows_the_cursor() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    place_player_unit(&mut app, "テスト機", 3, 3);
    app.map_cursor = None;
    assert!(panel_texts(&app).iter().any(|t| t == "カーソルなし"));

    app.map_cursor = Some((3, 3));
    let texts = panel_texts(&app);
    assert!(texts.iter().any(|t| t == "ＨＰ"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "カーソルなし"));
}

#[test]
fn status_panel_needs_a_map() {
    let app = App::new();
    let view = crate::scene::frame::FrameView::build(&app);
    assert!(crate::scene::status_panel::build_status_panel_frame(&view).is_none());
}

fn screen_layers(app: &App) -> Vec<Layer> {
    let frame = crate::render::build_frame(&crate::scene::frame::FrameView::build(app));
    assert!(
        frame.clear.is_some(),
        "画面全体のフレームはレターボックスを塗る"
    );
    let mut layers: Vec<Layer> = frame.sorted_cmds().iter().map(|c| c.layer).collect();
    layers.dedup();
    layers
}

fn paint_line(app: &mut App) {
    app.script_overlay
        .push(crate::script_overlay::DrawCmd::Line {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 10.0,
        });
}

/// マップ画面は盤面 → ステータスパネル → スクリプト描画の順に重なる。
#[test]
fn map_screen_stacks_board_panel_then_script() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    paint_line(&mut app);
    let layers = screen_layers(&app);
    let pos = |l: Layer| layers.iter().position(|x| *x == l).unwrap();
    assert!(pos(Layer::MapLower) < pos(Layer::StatusWindow));
    assert!(pos(Layer::StatusWindow) < pos(Layer::ScriptOverlay));
}

/// Hotpoint 付きの独自画面を描いている間は、スクリプト描画だけを出す。
#[test]
fn custom_script_screen_hides_the_board() {
    let mut app = App::new();
    enter_mapview_with_demo_map(&mut app);
    paint_line(&mut app);
    app.hotpoints.push(crate::event_runtime::HotpointEntry {
        name: "a".into(),
        x: 0,
        y: 0,
        w: 10,
        h: 10,
        invisible: false,
    });
    assert_eq!(screen_layers(&app), vec![Layer::ScriptOverlay]);
}

/// マップが無ければ黒地に案内を出すが、スクリプトが描いている間は案内を出さない。
#[test]
fn missing_map_notice_yields_to_script() {
    let notice = |app: &App| {
        crate::render::build_frame(&crate::scene::frame::FrameView::build(app))
            .sorted_cmds()
            .iter()
            .any(|c| matches!(&c.prim, Prim::Text { text, .. } if text.contains("マップが読み込まれていません")))
    };
    let mut app = App::new();
    app.set_scene(crate::Scene::MapView);
    assert!(notice(&app));
    paint_line(&mut app);
    assert!(!notice(&app));
}
