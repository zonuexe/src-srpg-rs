# 描画アーキテクチャ抜本再設計案 — 「アドホック座標」から「原典準拠表示リスト」へ

状態: **方針承認済み / R0 の前段まで実装**（2026-06-10 承認、2026-12 更新）。
対象: `crates/src-web/src/render.rs` の描画ロジック全体と、その src-core 側への移設。

### 現状（2026-12）

- `render.rs` は約 3,650 行（承認時 2,566 行）。表示リスト (`RenderFrame`) はまだ無い。
- **描画入力の一本化（済）**: `draw_scene(ctx, assets, &FrameView)`。`FrameView`
  (`src-core/src/scene/frame.rs`) は `App` から毎フレーム 1 回組み立てる読み取り専用の
  束で、ステータス詳細・反撃窓・武器選択窓・ステータスパネル・マップ攻撃/対象選択の
  マスもここで作る。以前は `lib.rs` が `App` のアクセサを 25 個渡していた。
- **ルールの core 側への移設（済）**: 対象選択のハイライトは core の `target_select_tiles`
  (受付と同じ判定)、地形名は `db.terrain_name`、Hotpoint 待ちの判定は
  `PendingDialog::awaits_hotpoint` を使う。src-web はこれらを塗るだけ。
- **R0（済、2026-12）**: `src-core/src/render.rs` に表示リスト (`RenderFrame` = 層 `Layer` 付きの
  基本図形 `Prim` の列。層の順に安定ソート) と `build_frame(&FrameView)` を置いた。
  src-web は `render_frame.rs` で図形を描くだけ。`draw_scene` の冒頭で
  `build_frame` が `Some` を返したシーンは表示リストで、`None` のシーンは従来の描画関数で
  描く（新旧の切り替えはこの 1 か所）。
  - 移行済み: **インターミッション** (`scene::intermission::build_frame`)。旧描画と
    Canvas のピクセルが一致することをブラウザで確認した。
  - まだ入れていないもの: `TextMetrics`（折り返しが要る画面を移すとき＝R3）、
    640×480 論理画面への切り替え（見送り。R1b を参照）。
- **R1a（済、2026-12）**: マップ画面の盤面 (地形・移動範囲・行動範囲・ユニット・カーソル) を
  `scene::map_view::build_map_frame` の表示リストに移した。ステータスパネル・スクリプト描画・
  戦闘演出・メニューは従来の描画関数が上に重ねる (盤面のフレームは `clear: None`)。
  - 図形の座標は小数 (`render::Area`)。線を画素の中央に置く `+0.5` やチップの帯の高さ
    (10.4px) を旧描画と同じに描くため。
  - `Prim::Image { keys, rect, overlay, fallback }`: 素材名を先頭から引き、見つかれば画像と
    `overlay`、どれも無ければ `fallback` を描く (読めた画像を知っているのは描画側だけなので、
    地形の色塗り・ユニットのチップへの切り替えを 1 つの図形で表す)。
  - 層の順は `MapLower → Ranges → Units → Cursor`。範囲の塗りはユニットの下 (原典も
    範囲は地形側に塗る)。旧描画は対象選択・マップ攻撃などの範囲と行動済みの暗転を
    カーソルの上に重ねていたが、範囲はユニットの下、暗転はそのユニットの直後に変えた。
  - TukabarkSampleScenario01 の味方フェイズ (ブラウズ中、移動範囲表示あり) で、旧描画と
    Canvas のピクセルが一致することをブラウザで確認した。
- **R1b（済、2026-12）**: 座標変換を core の 1 か所ずつにまとめた。論理画面は
  **768×480 のまま** (右 288px のステータス欄を残す。640×480 とステータスのオーバーレイ窓
  への切り替えは見た目が大きく変わるので見送った。以下の §2 以降の 640 前提の記述は
  当初案)。座標系の一覧は `scene::screen` のモジュール文書にある。
  - クライアント → 論理画面: `scene::screen::client_to_logical` (src-web の `canvas_local`
    はこれを呼ぶだけ)。四捨五入をやめて切り捨てにした (画素の右半分が隣のマスに入っていた)。
  - 論理画面 → シーン座標: `Scene::origin` (入力・各シーンの描画が個別に計算していた
    中央寄せのオフセット)。
  - 盤面 ⇄ マップウィンドウの px: `scene::map_view::{map_to_pixel, map_to_pixel_f,
    map_to_pixel_center, pixel_to_map, tile_in_view}` (原典 `GUI.MapToPixelX/Y` /
    `PixelToMapX/Y`)。盤面の表示リスト・戦闘演出・クリック判定・`WX`/`WY`・`Explode` が
    使う。`WX`/`WY`/`Explode` はスクロールを無視していたので、原典どおりずれるようになった。
  - TukabarkSampleScenario01 の味方フェイズで旧描画とピクセルが一致すること、タイル境界の
    クリック (論理 95.7px → マス 2、96.2px → マス 3) をブラウザで確認した。
- **対話ウィンドウ（済、2026-12）**: Talk / Confirm / Input / Menu の窓を
  `scene::dialog::build_dialog_frame` の表示リスト (`Layer::Dialog`) に移した。描画と
  Menu のクリック判定 (`menu_choice_at`) は同じ `menu_layout` から作り、折り返しは
  `util::text::wrap_columns` の 1 つだけにした (以前は src-web の `wrap_text` と、core に
  その写しの行数計算があり、コメントで「一致させること」と頼っていた)。戦闘 HUD も
  `window_area` を使う。旧描画とのピクセル一致を 3 画面で確認した。
  - 比較の注意: Chrome はキャンバスの `getImageData` が続くとソフトウェア描画に切り替え、
    文字の縁が 1〜2 階調変わる。新旧を比べるときは、読み出しの回数と順序を揃えること。
- **コマンドメニュー・反撃窓・武器選択窓（済、2026-12）**: それぞれ
  `scene::command_menu::build_command_menu_frame` / `scene::reaction::build_reaction_frame` /
  `scene::weapon_select::build_weapon_select_frame` で組み立てる。項目行の位置
  (`item_top` / `option_top` / `row_top`) はクリック判定と同じ関数から取る。
  - 複数の画面が使う部品は `scene::widgets` (`vb_dialog`・`combatant_hud`・`combat_bar`・
    `resolve_combatant_hud`) に置き、図形列 (`Vec<Prim>`) を返す。まだ表示リストに移して
    いない画面は一時 src-web の `render_frame::draw_prims` でその図形列を描いていた
    (戦闘会話窓を移して不要になり、削除した)。
  - 図形に `Prim::Polyline` (ベベル枠の 2 辺・区切り線) と `Baseline::Bottom`・`Align::Right`
    を足した。ゲージ見出し「ＨＰ」「ＥＮ」の幅は全角 2 文字 = 20px として固定した
    (旧描画は `measureText` で測っていた。結果は同じ)。
  - TukabarkSampleScenario01 で設定画面・ユニットメニュー 2 種・武器選択窓・反撃窓が
    旧描画とピクセル一致し、反撃窓の 2 行目クリックで回避が選ばれることを確認した。
- **ステータスパネル（済、2026-12）**: マップ画面右のパネルを
  `scene::status_panel::build_status_panel_frame` (`Layer::StatusWindow`) で組み立てる。
  src-web の `draw_map_view` はこれを描くか、マップが無ければ黒地を塗るだけになった。
  `render::Font` に斜体 (`Font::italic`) を足し、フォントの生成は `Font::new` / `widgets::font`
  に揃えた。ユニット上・空きマス・武器選択中 (敵のパネルと戦闘予測) の 3 画面で旧描画と
  ピクセル一致を確認した。
- **タイトル・設定画面（済、2026-12）**: `scene::title::build_frame` /
  `scene::configuration::build_frame` が画面全体を組み立てる (`build_frame` が `Some` を返す
  シーンになった)。VB5 風のコントロール (エッチング枠・ラベル・チェックボックス・
  コンボ・テキスト欄・スクロールバー・ボタン・画像の代わりの点線枠) は `scene::widgets` に
  置く。配置はタイトルが `TitleLayout`、設定画面がクリック判定 (`configuration::hit_test`) と
  同じ `ConfigurationLayout` から取る。
  - 図形に `Prim::FillPolygon` (コンボの▼)・`Prim::StrokeDashedRect` (画像の代わり)、
    文字に `Baseline::Alphabetic` と `FontFamily` (Ui / Serif / Sans / Mono) を足した。
  - タイトルの画像は予約キー `render::TITLE_ICON_KEY` / `TITLE_LOGO_KEY` で指定し、
    src-web の `Assets::find_image` が読み込み済みの `title_icon` / `title_logo` に引き当てる。
    無ければ `Prim::Image` の `fallback` (点線枠 / 「SRC」の文字) を描く。
  - TukabarkSampleScenario01 のタイトル・設定画面で旧描画とピクセル一致を確認した。
- **パイロット一覧・ユニット一覧（済、2026-12）**: 共通の表を `scene::data_list::build_list_frame`
  が組み立て、各画面は列の定義 (`Column { title, width, cell }`) と配色 (`ListStyle`) だけを
  持つ。見出しとセルの値は同じ列の定義から作る。
  - 以前は見出しを core の列定義、値を src-web の描画関数が別々に並べていて、列がずれて
    いた。パイロット一覧は見出し 14 列に対して値が 7 つしかなく、開くとパニックして
    アプリ全体が止まっていた。値は静的データ (`catalog`) にあるものを見出しに合わせて並べ
    直した (パイロット: 名前・愛称・性別・クラス・地形・SP・Exp・能力 6 種、ユニット:
    名前・愛称・クラス・サイズ・HP・EN・装甲・運動性・地形・移動)。原典の部隊表のように
    出撃中のパイロット / ユニットの実体を並べるのは別の課題。
  - セルからはみ出す文字を切るため `Prim::Clip { rect, prims }` を足した。
  - 旧描画が止まるか列が変わるので、ピクセル比較はせず、TukabarkSampleScenario01 で両画面を
    目視で確認した。
- **ユニット詳細（済、2026-12）**: `scene::unit_detail::build_frame` が組み立てる。ボタンは
  クリック判定 (`hit_button`) と同じ `prev_button` / `next_button` / `close_button` から描く。
  - 精神コマンド・技能の折り返しは、src-web が `measureText` で測っていたのをやめ、
    `util::text::wrap_items` (項目を ` / ` で繋ぎ、表示幅 = 半角 1・全角 2 の桁数で折る。
    12px の文字で 1 桁 6px) にした。core だけで行が決まり、テストできる。
  - Tukabark のデータでパイロット 2 人を `Create` してインターミッションの「ステータス」から
    開き、2 機とも旧描画とピクセル一致 (精神コマンドの 2 行折り返しを含む) を確認した。
  - 見つけた不具合 (2026-12 修正済み): この手順で `Create` した機体は武器欄が「（武器なし）」
    になっていた。原因は `Create` ではなく、詳細画面が武器の実行時状態 (撃ったことのある
    弾数武器にしか無い) を回していたこと。データの全武器を回し、残弾は
    `UnitInstance::bullets_left` で読むようにした。
- **戦闘演出・戦闘会話窓（済、2026-12）**: `scene::combat_view` の
  `build_battle_effects_frame` (弾道・着弾・ダメージ数字・撃破・MISS) と
  `build_combat_window_frame` (攻防 2 機の HUD と攻撃側のメッセージ)。窓の暗幕と枠は
  対話ウィンドウと同じ `dialog::window_prims` から作る。src-web の `draw_prims` は使う所が
  なくなったので削除した。
  - 演出の形は `BattleAnim::progress` だけで決まる。フェードは色の文字列に不透明度を
    埋め込むのをやめ、`Prim::Alpha { alpha, prims }` (外側の不透明度に掛ける) で表す
    (図形の色は `&'static str` のまま)。円は `Prim::FillCircle`。SRC_BA の効果画像は
    色キー透過が要るので `Prim::Sprite { key, rect, alpha, fallback }` とし、読めなければ
    `fallback` のリングを描く。
  - 確認: 時計 (`performance.now`) と `requestAnimationFrame` を JS で差し替えて 16ms ずつ
    手で進め、Tukabark (`animation.txt` を除いて内蔵演出を使わせる) の攻撃の 3 時点を
    旧描画と比べた。2 時点は一致、1 時点は 1 画素が 1 階調違う (旧描画は不透明度を
    小数 3 桁に丸めて色の文字列に入れていた)。
  - 後で `Prim::FillCircle` は `Prim::Ellipse` に、`Prim::FillPolygon` は `Prim::Polygon` に
    まとめた (スクリプト描画の項)。
- **スクリプト描画（済、2026-12）**: `.eve` の `PaintString` / `Line` / `PSet` / `Circle` /
  `Oval` / `Arc` / `Polygon` / `PaintPicture` / `ClearPicture x1 y1 x2 y2` / フェードの命令列
  (`ScriptOverlay`) を `scene::script_view::build_script_frame` が組み立てる。これで src-web が
  自前で描く画面は無くなった。
  - スクリプトは色・書体を自由に指定するので、図形の色を `render::Color`
    (`Cow<'static, str>`: エンジンの配色は借用、スクリプトの色は所有) にし、書体に
    `FontFamily::Named` を足した (このため `Font` は `Copy` でなくなった)。
  - 足した図形: 楕円 `Ellipse` と多角形 `Polygon` (どちらも塗りと縁取り `Stroke` を
    選べる)、円弧 `Arc` (扇形の塗り付き)、画像 `Picture` (大きさ省略は実寸、
    `Place::Center` は実寸で位置を決める。反転・回転・白黒・セピア・色キー透過)、
    矩形消去 `ClearRect` と、それを下の盤面まで効かせないための `Offscreen`
    (別の画面に描いてから重ねる)。
  - 半分マスク (`上半分` 等) は画像の実寸に依らない (大きさ省略時は 32) ので、core が
    黒の矩形・三角形として出す。
  - 確認: 上の命令を一通り使う `.eve` (原典パッケージのユニット画像を同梱した zip) を、
    `ClearPicture` で一部を消す版と消さない版の 2 つ読み込み、どちらも旧描画とピクセル
    一致を確かめた。
  - 既知のずれ (未修正、移行前から): ペンの初期値は overlay が覚えている「最後の」色・
    書体なので、同じ命令列で最初の `Color` / `Font` より前にある描画も最後の値で描かれる。
- **フレームの合成（済、2026-12）**: どの部品をどの順に重ねるかも core に移した。
  `render::build_frame(&FrameView)` が 1 フレーム全体を返し (`Option` ではなくなった)、
  src-web の `draw_scene` はそれを描くだけになった。
  - マップ画面は `scene::map_view::build_map_screen_frame` が、盤面・ステータスパネル
    (マップが無ければ黒地と案内)・スクリプト描画・戦闘演出・戦闘会話窓・コマンドメニューを
    `RenderFrame::append` で 1 枚にまとめる。Hotpoint 付きの独自画面ではスクリプト描画だけ。
  - 重なりは `Layer` だけで決まる。従来の呼び出し順に合わせて、ステータスパネル
    (`StatusWindow`) をスクリプト描画の下に、コマンドメニュー (`Menu`) を戦闘会話窓
    (`Message`) の上に並べ替えた。反撃・武器選択・対話の窓 (`Dialog`) はどのシーンでも
    最前面で、開くのはこの順にどれか 1 つ。
  - 確認: Tukabark の初期画面・攻撃範囲の表示中・戦闘中 (戦闘会話窓)、マップ無しの
    スクリプト画面の 4 つで旧描画とピクセル一致。

---

## 1. 診断 — なぜ座標・重なりバグが繰り返されるのか

VB5 版 SRC (`SRC_20121125/`) / C# 移植 (`SRC.Sharp/`) からの移植で、画像・文字の
座標位置や重なりが期待と合わず、アドホック修正が繰り返されてきた。調査の結果、
個別バグではなく**構造的要因**が特定された:

1. **座標計算の分散**: 全描画ロジックが `crates/src-web/src/render.rs` (2566行) に
   集中し、各 `draw_*` 関数が独立にオフセット・中央寄せを手計算。マジックナンバー
   (フォント 9〜18px が十数種、行高 12/14/16/20/24/26 混在、pad 2/6/8/12) が散在。
2. **独自レイアウトと原典座標の不整合**: 現実装は独自レイアウト (CANVAS 1280x480、
   マップ中央寄せ ox=320、右パネル STATUS_PANEL_X=480)。一方 `.eve` スクリプトの
   PaintPicture/PaintString は**原典の 640x480 画面座標前提**で書かれており、
   座標変換ずれが構造的に発生し続ける。
3. **テキスト計測の不在**: measureText 不使用。`wrap_text()` は ASCII=1幅/非ASCII=2幅
   の文字数近似のみ。textBaseline 設定が関数ごとにバラバラ ("top"/"middle"/"bottom" 混在)。
4. **Z 順 = 関数呼び出し順**: 重なり制御が draw_scene 内の呼び出し順序に暗黙依存。
   重なりバグの温床 (docs/CURRENT_WORK.md §8.2〜8.4 に実例)。
5. **テスト不能**: Canvas 描画は WASM のみで `cargo test` 不可。座標バグはブラウザ
   目視でしか発見できない。

### 活用できる既存資産

- `crates/src-core/src/script_overlay.rs` — `.eve` 命令を `DrawCmd` enum のリストに
  蓄積し src-web が実行する**表示リストパターンが既に存在**(.eve 専用)。これを
  全シーン描画に一般化するのが本設計の核。
- `crates/src-core/src/scene/mod.rs` — `Scene::size()` / `render_reads()` の宣言的
  検証パターン。
- SRC.Sharp が移植の成功例: ピクセル統一 (Twip 廃止)、`MapToPixelX/Y` の定式化
  (`SRC.Sharp/SRC.Sharp/SRCSharpForm/SRCSharpFormGUI.cs:369-405`)、フォント
  プリセット (`SRCSharpFormGUI.draw.cs:682-718`)、IGUI による描画抽象化。
- `crates/src-core/src/ui/` (IGUI 系 trait) は**実装のないデッドコード**(モック
  テストのみ) → 新アーキテクチャ導入後に削除。

## 2. 決定事項

1. **原典準拠に統一**: 640x480 論理画面・32px セル・原典ウィンドウ配置に完全準拠。
   Canvas 上の拡大/センタリングは外側 1 箇所のみで変換(レターボックス方式)。
2. **基盤先行・段階移行**: 表示リスト + レイアウト層 + ネイティブテスト基盤を先に
   作り、画面を 1 つずつ移行。
3. **優先順**: ①マップ・ユニット描画 → ②ステータス・一覧画面 → ③ダイアログ →
   ④イベント絵・戦闘演出。

## 3. 原典座標仕様 (準拠目標)

| 項目 | 値 | 原典出所 |
|------|-----|---------|
| マスサイズ | 32x32 px | Map.bas (`MapPWidth = 32 * w`) |
| 論理画面 (新GUI) | 640x480 px (20x15 マス) | GUI.bas `MainWidth=20, MainHeight=15` |
| ユニットステータス窓 | `(MainPWidth-240, 10, 235, MainPHeight-20)` 右オーバーレイ | Status.bas:308 |
| HP/EN ゲージ幅 | 88 px | GUI.bas `GauageWidth` |
| 顔画像 | 64x64 px | picFace |
| マップ⇔ピクセル変換 | `MapToPixelX(X) = 32 * ((MainWidth+1)/2 - 1 - (MapX - X))` | SRCSharpFormGUI.cs:369-405 |
| フォント | MS PGothic 系。メッセージ 16pt Bold / ステータス 9pt / システム 9pt Bold / 戦闘アニメ 8pt | SRCSharpFormGUI.draw.cs:682-718 |

## 4. 新アーキテクチャ

```
src-core (純粋 Rust・ネイティブテスト可)            src-web (薄い実行器)
┌─────────────────────────────────┐   ┌──────────────────────┐
│ render/layout.rs  原典定数+Rect  │   │ 1) レターボックス変換 │
│ render/frame.rs   RenderFrame    │──→│    (scale+offset 1箇所)│
│ render/scenes/*   シーン別フレーム│   │ 2) FrameCmd を Canvas │
│ TextMetrics trait (計測抽象)     │   │    に逐次実行          │
└─────────────────────────────────┘   │ 3) measureText 提供    │
  App::build_frame(&TextMetrics)       └──────────────────────┘
   → RenderFrame (毎フレーム生成・serialize しない)
```

主要型 (新規 `crates/src-core/src/render/` モジュール):

```rust
// layout.rs — 原典定数の唯一の出所。マジックナンバーをここに集約
pub const CELL_PX: i32 = 32;
pub const MAIN_W_CELLS: i32 = 20;          // 新GUI
pub const MAIN_H_CELLS: i32 = 15;
pub const SCREEN_W: i32 = 640;             // = MAIN_W_CELLS * CELL_PX
pub const SCREEN_H: i32 = 480;
pub const GAUGE_W: i32 = 88;
pub const FACE_PX: i32 = 64;
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect { fn inset(..), fn rows(..), fn anchor_*(..), fn contains(..) }
pub fn unit_status_rect() -> Rect;          // 原典 Status.bas:308 の式
pub fn map_to_pixel(map_xy, view_center) -> (i32, i32);  // SRC.Sharp 式
pub fn pixel_to_map(px_xy, view_center) -> (i32, i32);   // 逆変換(入力用)

// frame.rs — Z 層付き表示リスト
pub enum Layer {  // VB5 の描画順を enum 化。u8 順でソート
    MapLower, MapUpper, Ranges, Units, Cursor,
    ScriptOverlay, BattleAnim, StatusWindow, Menu, Message, Dialog, Fade,
}
pub enum FontPreset { Message, Status, System, BattleAnime }  // SRC.Sharp DrawStringMode 相当
pub struct FrameCmd { pub layer: Layer, pub cmd: DrawCmd }    // 既存 DrawCmd を流用・拡張
pub struct RenderFrame { cmds: Vec<FrameCmd> }                // push 後 layer 安定ソート
impl RenderFrame { fn push(layer, cmd), fn sorted_cmds(&self) -> &[FrameCmd] }

// 計測抽象 — web: ctx.measureText / native テスト: 全角=size, 半角=size/2 の決定的近似
pub trait TextMetrics { fn text_width(&self, text: &str, font: FontPreset) -> i32; }
```

`DrawCmd` (script_overlay.rs) への追加: `Text { rect, text, font: FontPreset, align, wrap }`
(計測込みの整形済み出力でも可)、`Image { name, dst: Rect, .. }`、`StrokeRect`、
`Gauge { rect, ratio, kind }`。**既存バリアントの serde 形は変更しない**(セーブ互換維持。
RenderFrame 自体は毎フレーム導出されるため serialize 不要)。

src-web 側は `render.rs` を最終的に「①論理 640x480 → 実 Canvas のスケール+レターボックス
変換(`ctx.translate/scale` 1 箇所)②`FrameCmd` 逐次実行 ③`TextMetrics` の measureText 実装」
のみに縮退させる。**入力系も同じ変換を逆適用**(マウス実座標 → 論理 640x480 →
`pixel_to_map`)し、描画と入力の座標源を単一化する。

## 5. 段階移行フェーズ

各フェーズは単独で `just check` + `just test` + ブラウザ目視 (`just serve`) が通る単位。
移行中は `App::build_frame()` が対応済みシーンのみ `Some(RenderFrame)` を返し、src-web は
None のシーンを既存レガシーパスで描く(新旧併存の管理点はこの 1 箇所)。

- **Phase R0 — 基盤**: `src-core/src/render/{layout,frame}.rs` 新設、`TextMetrics` trait、
  src-web にレターボックス変換 + FrameCmd 実行器 + measureText 実装を追加。golden テスト
  基盤 (`crates/src-core/tests/render_frame.rs`)。`map_to_pixel` が SRC.Sharp の式と一致
  することを表で検証するテストを含む。
- **Phase R1 — マップ・ユニット描画** (優先①): `draw_map_view` のタイル/ユニット/カーソル/
  移動範囲を `render/scenes/map_view.rs` のフレーム生成へ移植。原典 640x480・`MapToPixel`
  式に切替。スクロール・マウスヒットテストを `pixel_to_map` に統一。
- **Phase R2 — ステータス・一覧画面** (優先②): ステータスパネルを原典の右オーバーレイ窓
  (235px, Status.bas 準拠) に変更。PilotList/UnitList/Intermission の行レイアウトを
  `Rect::rows` ベースに移植。
- **Phase R3 — ダイアログ・メニュー**: Talk/Confirm/Menu/コマンドメニューを
  Layer::Dialog/Menu に移植。折返しを TextMetrics ベースに置換 (`wrap_text` の文字数近似を廃止)。
- **Phase R4 — イベント絵・戦闘演出**: script_overlay を Layer::ScriptOverlay として
  RenderFrame に合流 (`.eve` 座標は 640x480 論理座標にそのまま一致するようになる)。
  battle_anim の進捗マジック定数を名前付き定数化。
- **Phase R5 — 後片付け**: src-web/render.rs のレガシーパス削除、`ui/` trait 層
  (IGUI 系デッドコード) 削除、CLAUDE.md の描画記述更新 (現状「描画エントリポイント:
  src-core::render::draw_scene()」は実態と不一致)。

## 6. テスト戦略

- **golden テスト**: `App` を test_harness で状態構築 → `build_frame(&FixedMetrics)` →
  `RenderFrame` を整形ダンプし expected と比較 (既存の `.eve` シナリオ
  `tests/fixtures/scenarios/*.expected` と同じ流儀)。座標リグレッションがネイティブ
  `just test` で検出可能になる。
- **原典突合テスト**: `map_to_pixel`/`pixel_to_map` の往復性と SRC.Sharp 式との一致、
  `unit_status_rect` 等の原典式の検証。
- **宣言検証の拡張**: 既存 `Scene::render_reads()` パターンに倣い、各 Layer の描画順序
  不変条件をテスト化。
- **目視検証**: 各フェーズ完了時に `just serve` + ブラウザでシナリオ実行
  (preview/スクリーンショット)。

## 7. リスクと対策

| リスク | 対策 |
|--------|------|
| セーブデータ互換 (`script_overlay` は serialize 対象) | `DrawCmd` 既存バリアントの serde 形を変えない。追加フィールドは `#[serde(default)]`。`RenderFrame` は非永続 (毎フレーム導出) |
| 入力ヒットテストのずれ | 描画と入力を同じ `layout.rs` 定数 + 逆変換関数に強制。Rect::contains でヒットテスト |
| 移行中の新旧混在 | `build_frame() -> Option<RenderFrame>` の 1 点でシーン単位に切替。新旧で同一シーンを二重描画しない |
| 640x480 への縮小で現 1280 レイアウトの情報量が減る | 原典の新GUI 同様、ステータスはオーバーレイ窓に移行。レターボックスで実 Canvas サイズは自由 |
| TextMetrics の web/native 差で golden テストがずれる | golden テストは FixedMetrics (決定的近似) 固定。実機差はレイアウト破綻でなく数 px の見た目差に留まる設計 (rect ベース配置) |

## 8. 検証方法 (各フェーズ共通)

```sh
nix --extra-experimental-features 'nix-command flakes' develop --command just check
nix --extra-experimental-features 'nix-command flakes' develop --command just test
nix --extra-experimental-features 'nix-command flakes' develop --command just lint
# 目視: just serve → http://127.0.0.1:8080 でシナリオ実行
```

コミット前に `just fmt` 必須 (CLAUDE.md 規約)。
