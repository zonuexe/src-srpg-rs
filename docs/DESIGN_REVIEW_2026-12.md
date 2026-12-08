# 設計レビュー: コードの見通し (2026-12-04, HEAD `11f5f81`)

読み取りのみのレビュー。ソースは変更していない。対象は `crates/src-core`・`crates/src-web`（`tools/verify-archive` は参照のみ、`SRC.Sharp/` は対象外）。

前回の監査 (`docs/ARCHITECTURE_AUDIT.md`, 2026-10-27) の「済」を出発点にせず、実コードで裏を取り直した。表記は次のとおり。

- 【確認済】: コードを読んで確かめた事実。
- 【実測】: スクラッチのプローブ（リポジトリ外のバイナリクレートから `src-core` を呼ぶ）で動かして確かめた事実。
- 【推定】: コードからの推論。テストや原典との突き合わせはしていない。

> **対応状況 (2026-12-05)**: 段階 A〜D は PR #24 でマージ済み。ロードマップに入っていなかった
> F12（シーン遷移は `set_scene` / `detour_to` の 2 関数だけが書く）と F14（`DefenseChoice` /
> `ReactionRow` / `LifeState` / `StrikeInput`）も対応した。
>
> **追記 (2026-12-08)**: 残っていた RenderFrame（PR #27〜#29）、AI 進行と勝敗遷移の継続化
> （PR #30）、`StageState` の位置づけの整理も済んだ。実アーカイブ 5 本の自動プレイを
> 継続化の前と突き合わせた結果は `FLOW_REDESIGN.md` §4 にある。F17 の残り（統合テストを
> 話題ごとの 4 バイナリ `script` / `commands` / `oracle` / `e2e` にまとめる、`app/tests/combat.rs` を
> `app/tests/combat/` の 11 ファイルに分ける）も済んだ。

「原典挙動を変えない」が前提なので、提案はどれも「挙動不変の機械的な段」と「挙動が変わる段（原典との突き合わせを先に行う）」に分けた。

---

## 0. 要約: 上位 5 問題

1. **命中後の被ダメージ処理が 5 か所に手書きで複製され、すでに分岐している**（F1）。
   前回監査で「戦闘の一本化 済」とされたのは命中判定 (`resolve_strike`) と予測 (`strike_preview`) まで。その後の「吸収 → 不死身 → 損傷加算 → 復活 / 撃破 → 報酬 → 損傷率イベント → 気力」は、本線・`.eve Attack`・かばう / 援護防御・援護攻撃・反撃の 5 か所にコピーされている。終端処理は 4 通りに分かれている（`.max(0)` の有無、撃破イベントの発火方法、撃破者の引き直し方）。前回監査の B1（反撃撃破でイベントが出ない）と同じ型の不具合が、構造上まだ起こり得る。
2. **`App` は 85 フィールドの平らな状態袋で、「いま何を待っているか」が型になっていない**（F2）。
   エンジン側のサブメニュー 7 種（精神・変形・アビリティ・発進・マップ兵器・反撃手段・武器選択）は、スクリプト用の `PendingDialog::Menu`（`var_name: ""` が目印）と `#[serde(skip)]` の `pending_*` を組み合わせて表している。どの応答をどこへ回すかは `respond_dialog` の `if` の並び順で決まる。`ModalGate` が型にしているのは dialog と timer の 2 つだけ。
3. **攻撃の入力をフィールド経由で受け渡している**（F3）。
   `attack_resolve_and_run` は、攻撃者を UI のカーソル (`map_cursor`) から、武器を `selected_weapon_idx` から読む。援護の可否・反撃武器・再攻撃の有無は、呼び出し側が「フィールドに立てる → 呼ぶ → 戻す」でしか渡せない。関数シグネチャを見ても、何が入力なのか分からない。
4. **同じ問いに答える関数が複数あり、答えが食い違う**（F4）。
   - ユニットの指し方が idx と uid で混在している。
   - 位置からの線形検索が 16 か所あり、うち 12 か所は `off_map` を見ない。
   - 素の `UnitData` と実効値を合成した `UnitData` が同じ型で、取り違えても型で気付けない。
   - AI の移動範囲は素の `speed` を使い、`move_disabled` も見ない。プレイヤーの移動範囲は `effective_speed` を使う。
5. **セーブ / ロードの手順がフロントエンドに散らばっている**（F5）。
   - src-web にロード経路が 3 つあり、`再開` イベントを発火するかどうかが経路ごとに違う。
   - 実行時設定（`animate_ai` / `animate_battle` / `weapon_window_enabled`）は `#[serde(skip)]` なので、ロード後に既定値ではなく `false` に戻る。
   - 戦闘開始時のスナップショットは `script_vars` の中に JSON 文字列として保存される。次のスナップショットは前のスナップショットを含むので、入れ子になってステージを重ねるたびに肥大する。

次点は、スクリプト実行器の状態が `App` に約 20 フィールド散らばっていること（F6）と、評価器が `&App` しか受け取れないための歪み（F7: `Random` が状態ハッシュ、`Cell` / `thread_local`、ユーザ定義関数の文字列スプライス）。

---

## 1. 所見一覧

| # | 所見 | 影響 | コスト | 確度 |
|---|---|---|---|---|
| F1 | 被ダメージ適用パイプラインが 5 重に複製、終端が 4 系統。マップ攻撃は別の予測関数 | High | M | 確認済 |
| F2 | `App` 85 フィールド。待ち状態が `pending_*` 7 個と `PendingDialog::Menu` の流用で表される | High | M〜L | 確認済 |
| F3 | 攻撃の主体・武器・援護可否・再攻撃をフィールド経由で受け渡す | High | M | 確認済 |
| F4 | ユニット参照 (idx / uid / 位置走査)、素データと実効値、移動範囲の多重実装 | High | M | 確認済（挙動差は要原典確認） |
| F5 | ロード手順が src-web に 3 通り。実行時設定がロードで消える。スナップショットが入れ子で肥大 | High | S | 確認済 / 実測 |
| F6 | スクリプト実行器の状態が `ScriptContext` と `App` の約 20 フィールドに分散。crate 内専用の `pub` アクセサが 79 個 | Med | M〜L | 確認済 |
| F7 | 評価器が `&App` 固定。`Random` は状態ハッシュ、`Cell` / `thread_local`、ユーザ関数を文字列で埋め込む | Med | L | 確認済 / 実測 |
| F8 | `impl App` が 21 ファイルに散り、ファイル名と中身が合わない。`scene` は事実上 App の一部 | Med | M | 確認済 |
| F9 | src-web が目標ハイライトのルール・ビルトイン地形表・Hotpoint 判定を持つ。`draw_scene` は 25 引数 | Med | S〜M | 確認済 |
| F10 | コマンドの振り分けが 4 層。カタログとディスパッチの整合を検査するテストが無い。独自 DSL と互換処理が本線に混在 | Med | S | 確認済 |
| F11 | 表示設定 (`animate_*`) がゲーム進行の分岐を選ぶ。フェイズループが 2 本、ターン加算が 2 か所 | Med | M | 確認済 |
| F12 | シーン遷移の後始末 (`set_scene`) を直接代入 23 か所が迂回する | Med | S | 確認済 |
| F13 | 再開の後処理が 4 重。idle 推定の shim が残る（FLOW_REDESIGN Phase 2 は未完） | Med | S | 確認済 |
| F14 | 文字列で型を代用している (`def_mode`、`life_state`、状態名の部分一致、15 引数の `predict_*`) | Med | M | 確認済 |
| F15 | 小さな重複: `Lv` パーサ約 10 個、陣営パーサ 3 個、ユニット生成時の初期化が 2 方式 | Low〜Med | S | 確認済 |
| F16 | 長大関数 (`attack_resolve_and_run` 704 行、`ai_act_unit` 342 行、`exec_command_pc` 342 行) | Med | (F1/F3 で解消) | 確認済 |
| F17 | テスト配置が 3 系統。`fn run` の複製 27 個。統合テストのバイナリが 52 個 | Low〜Med | S | 確認済 |
| F18 | 設計文書・CLAUDE.md・doc コメントが実態とずれている | Low | S | 確認済 |

---

## 2. 詳細所見

### F1. 命中後の被ダメージ処理が 5 重に複製されている（High / M）

**事実【確認済】**

`apply_barrier_absorb → apply_active_field_absorb → apply_shield_defense → cap_damage_for_immortal` の 4 段が、同じ順序で 5 か所にある。

| 経路 | 位置 | 損傷の加算 | 撃破時の処理 |
|---|---|---|---|
| 本線攻撃 | `app/battle.rs:480-490` | `damage += d`（下限なし） | 復活 → `remove_unit_at` → `fire_destruction_label` → 撃破者を**位置で**引き直し（`battle.rs:509` など、`off_map` を見ない）→ 報酬 |
| `.eve Attack` (`script_strike`) | `app/battle.rs:1179-1202` | `(damage + d).max(0)` | `remove_unit_at` だけ。復活・破壊イベント・報酬・損傷率イベントは無い |
| かばう / 援護防御 (`strike_cover`) | `app/battle.rs:1436-1462` | `.max(0)`、最大 HP は `effective_max_hp` | 復活 → `event_runtime::fire_destruction_labels` を**直接**呼ぶ → `check_victory`。報酬なし |
| 援護攻撃 | `app/battle.rs:2014-2047` | `+=`（下限なし） | 復活 → `fire_destruction_label` → 撃破者を **uid で**引き直し → 報酬 |
| 反撃 | `app/battle.rs:2712-2749` | `+=`（下限なし） | 復活 → `fire_destruction_label` → 撃破者を**位置で**引き直し → 報酬 |

生存時の「損傷率イベント + 気力 +1」も、本線 (`:559-563`)・援護 (`:2052-2056`)・反撃 (`:2755-2759`) で手書きされている。かばうでは損傷率イベントだけを出し、`.eve Attack` ではどちらも出さない。

マップ攻撃 (`app/map_attack.rs:174-186`) は、`strike_preview` ではなく `combat::predict_with_status` を直接呼ぶ。地形の環境、精神によるダメージ補正レベル、ECM、特殊能力から合成する疑似状態を通らない。吸収 (`apply_barrier_absorb` ほか) も呼ばない。前回監査の「戦闘入力のビルダーを 1 つに」は、マップ攻撃では達成されていない。

さらに、本線では `let msg = if hit { … }`（`battle.rs:439-639`、約 200 行）という**メッセージ文字列を作る式の中で**、損傷の加算・撃破・報酬・イベント発火を行っている。

**なぜ見通しを悪くするか**

- 「撃破されたら何が起きるか」を知るには 5 か所を読み比べる必要がある。どの差が原典どおりの意図的なもので、どれがコピー漏れなのかはコードから判別できない。
- 前回の B1（反撃撃破で破壊イベントが出ない）、B7（基本 HP と実効 HP の取り違え）は、どちらもこの複製の間で起きた食い違いだった。今も、下限 (`.max(0)`) の有無や撃破者の引き直し方が経路ごとに違う。
- 本線で吸収（負のダメージ）が `+=` されると損傷が負になり得る。そうなるかどうかは `resolve_strike` 側の符号の扱いに依存するが、それを示すコメントもテストも無い【推定】。

**再構成案**

```rust
/// 命中後の被ダメージ適用 (原典 Unit.Damage 〜 撃破判定)。
struct DamageCtx<'a> { target: &'a str /*uid*/, attacker: &'a str, weapon_class: &'a str,
                       max_hp: i64, kind: StrikeKind }
enum DamageOutcome { Survived { old_damage: i64, remaining: i64 }, Revived, Destroyed(Victim) }
struct Victim { pilot: String, unit: String, party: Party, exp: i32, value: i64 }

impl App {
    fn absorb_damage(&mut self, def: usize, atk: usize, class: &str, max_hp: i64, d: i64) -> i64; // 4 段
    fn apply_damage(&mut self, ctx: &DamageCtx, raw: i64) -> DamageOutcome;                     // 加算 + 復活/除去
    fn settle_destroyed(&mut self, v: Victim, killer_uid: &str, how: DestroyEvent) -> i64;        // イベント + 報酬
    fn settle_survived(&mut self, target: &str, max_hp: i64, old: i64, morale_up: bool);          // 損傷率 + 気力
}
```

経路ごとの違い（報酬の有無、イベントの種類、気力上昇の有無）は `StrikeKind` や `DestroyEvent { Normal, MapAttack, None }` で**明示的に**表す。コピーの差として暗黙に残さない。

**段階的移行**

1. **挙動不変**: 4 段の吸収チェーンを `absorb_damage` に抽出し、5 か所を置き換える。呼ぶ順序が同じなので乱数の消費列も変わらない。
2. **挙動不変**: `let msg = if hit {…}` を「適用 (`apply_damage`) → 結果からメッセージを作る」に分ける。最初の段は `DamageOutcome` を返すだけにして、メッセージの文言はそのまま保つ。
3. **挙動差の確認**: 下限 `.max(0)`、`.eve Attack` の撃破処理（復活・イベント・報酬なし）、かばうの報酬なしを、VB5 原典 (`Unit.cls` の `Damage` / `Attack` / `AttackCmd`) と突き合わせる。意図どおりなら `StrikeKind` に理由をコメントで残し、違えば回帰テスト付きで別 PR にする。
4. マップ攻撃を `strike_preview` に寄せるかどうかは、原典 `Unit.MapAttack` の計算式を確かめてから決める（挙動が変わる）。

---

### F2. `App` は状態袋で、待ち状態が型になっていない（High / M〜L）

**事実【確認済】**

- `App` (`app/mod.rs:251-617`) は **85 フィールド**、うち `#[serde(skip)]` が 40。
- 内訳は、スクリプト実行器・ステージ進行・盤面ビュー・入力モード・戦闘の一時値・インターミッション・VFS・演出・実行時設定。フロントエンドが読む値と、関数間の受け渡し用の値も混ざっている。
- エンジン側のサブメニューの表し方は次の 2 つの組み合わせ。
  - `PendingDialog::Menu { var_name: String::new(), .. }` を `set_pending_dialog` で立てる（例: `app/spirit.rs:128-140`、`app/reaction.rs:112-128`、`unit_commands.rs:185/410/910`、`map_attack.rs:383`）。
  - それとは別に、`pending_spirit` / `pending_transform` / `pending_ability` / `pending_launch` / `pending_map_weapon` / `pending_reaction` / `pending_weapon_select`（`mod.rs:409-444`、すべて `serde(skip)`）を立てる。
- 応答の振り分けは `respond_dialog` (`app/dialog.rs:36-64`) の **7 段の `if self.pending_X.is_some()`** で、並び順が優先順位になっている。クリックの振り分け (`app/input.rs:23-51`) は、さらに別の順序（反撃 → 武器選択 → Hotpoint → 通常 Menu）で同じフィールドを見ている。
- `ModalGate` (`modal.rs`) が型にしているのは `pending_dialog` と `pending_timer` の 2 つだけ。モジュールの doc にある「新たなモーダル種を追加する場合は variant を増やす」は守られていない。
- 着地点選択では、`ActionMode::LandingSelect` の外に `landing_queue` / `landing_source` / `landing_menu_uid`（`mod.rs:481-490`）が別フィールドとしてある。乗り換えでも `ride_change_source` が `IntermissionMode::RideChange` の外にある。

**なぜ見通しを悪くするか**

- 「いまプレイヤーは何を選んでいるか」が 1 つの値で表されていない。調べるには `pending_dialog`・`pending_*` 7 個・`action_mode`・`command_menu`・`landing_*`・`intermission_mode`・`ride_change_source`・`pending_game_over`・`hotpoints` の組み合わせを読む必要がある。ありえない組み合わせ（`pending_spirit` と `pending_reaction` が同時に立つなど）を型で排除できない。
- `PendingDialog::Menu` は doc 上はスクリプトの `Ask` / `Menu` 用の型。それがエンジンの UI にも流用されていて、`var_name` が空かどうかが暗黙の判別子になっている。
- 【推定】エンジン側のサブメニューを開いたままセーブすると、`pending_dialog`（保存される）と `pending_spirit` など（保存されない）が食い違う。ロード後に選択すると `respond_dialog` がスクリプト経路に落ち、空の変数名に代入してから `resume` を呼ぶ。src-web のクイックセーブがこの状態で押せるかどうかは確かめていない。

**再構成案**

```rust
/// エンジン自身が出すモーダル (スクリプトの PendingDialog とは別)。
enum EngineModal {
    Spirit(PendingSpirit), Transform(PendingTransform), Ability(PendingAbility),
    Launch(PendingLaunch), MapWeapon(PendingMapWeapon),
    Reaction(PendingReaction), WeaponSelect(PendingWeaponSelect),
}
struct Interaction {            // プレイヤー操作の状態機械 (serde(skip) 群)
    command_menu: Option<CommandMenu>,
    action_mode: ActionMode,     // LandingSelect に landing_queue / source / menu_uid を内包
    engine_modal: Option<EngineModal>,
    selected_weapon_idx: usize,
}
enum ModalGate { Open, Dialog(..), Timer(..), DialogOverTimer{..}, Engine(EngineModalKind) }
```

`respond_dialog` は `if let Some(m) = self.interaction.engine_modal.take() { return self.resolve_engine_modal(m, choice) }` の 1 行になり、優先順位の問題が消える。

**段階的移行**

1. **挙動不変**: 保存場所は変えずに、`fn engine_modal_kind(&self) -> Option<EngineModalKind>` を現在の並び順どおりに作る。`respond_dialog` とクリックの振り分けをこれに対する `match` へ置き換え、優先順位を 1 か所に集める。
2. **挙動不変**: 7 個の `pending_*` を 1 つの `Option<EngineModal>` にまとめる。すべて `serde(skip)` なのでセーブ形式に影響はない。`landing_*` は `ActionMode::LandingSelect` へ、`ride_change_source` は `IntermissionMode::RideChange { source }` へ移す。`IntermissionMode` は `serde` 対象なので、互換が要るなら `#[serde(default)]` 付きの別フィールドのまま残す。
3. エンジンのモーダルが `pending_dialog` を流用するのをやめる。描画用のビューモデル（`prompt` / `options`）は core が `menu_view()` として返す。スクリプトの起動を抑える効果（`trigger_label` が `pending_dialog.is_some()` を見ている）は、`ModalGate::Engine` で同じ判定を返して保つ。

---

### F3. 攻撃の入力をフィールド経由で受け渡している（High / M）

**事実【確認済】**

- `attack_resolve_and_run(desired_target, post_move, def_mode)` (`app/battle.rs:111`) は、攻撃者を `self.map_cursor` の位置にいるユニットとして決める (`:126-138`)。
  - AI は攻撃前に `self.map_cursor = Some(new_pos)` を設定する (`app/ai.rs:474`)。
  - プレイヤーの攻撃も `attack_unit_at` で一度カーソルを動かしてから呼ぶ (`app/input.rs:427`)。
- 武器は `self.selected_weapon_idx`（W キーで選ぶ UI 状態）から読む (`battle.rs:153-157`)。
- 呼び出し側は「フィールドを立てる → 呼ぶ → 戻す」で引数を渡している。
  - 武器選択: `selected_weapon_idx` と `support_attack_declined`（`app/reaction.rs:523-528`）。
  - 反撃武器: `forced_counter_weapon` と `support_guard_declined`（`reaction.rs:513-519`、`battle.rs:2623` で `take`）。
  - 反撃手段: `support_guard_declined`（`reaction.rs:224-226`）。
  - 再攻撃: `reattack_in_progress` と `selected_weapon_idx` の差し替え（`battle.rs:705-729`）。
- `ai_nearest_target_tile` (`app/ai.rs:907-957`) は doc に「`attack_resolve_and_run` の None 分岐と同じ選択」とあり、実際にその探索をコピーしている。違いは、攻撃側の武器に**素の `UnitData`** (`unit_by_name`) を使う点。本体は `effective_combat_data` の武器を使う。

**なぜ見通しを悪くするか**

- 戦闘の入力が関数シグネチャに出てこない。入力を知るには、関数内で読んでいる 8 個のフィールドと、それを書き込む呼び出し元を全部追う必要がある。
- 戦闘の中で処理が中断した場合（攻撃イベントの Talk など）や再帰した場合（再攻撃）、フィールドを戻すタイミングが正しいかどうかは、各呼び出し元の書き方に依存している。
- AI が狙う相手の予測（反撃手段のプロンプトを出すかどうかの判断に使う）と実際の攻撃対象は、別のコードが計算している【推定: 実効武器と素の武器で射程が違えば食い違う】。

**再構成案**

```rust
struct AttackRequest {
    attacker: String,            // uid
    target: AttackTarget,        // Tile((u32,u32)) | NearestHostile
    weapon: WeaponChoice,        // Auto | Index(usize)
    post_move: bool,
    defense: DefenseChoice,      // F14: None | Counter | Evade | Guard
    use_support_attack: bool,
    use_support_guard: bool,
    counter_weapon: Option<usize>,
    reattack: bool,
}
fn execute_attack(&mut self, req: AttackRequest) -> bool;
fn choose_target(&self, attacker_idx: usize, ..) -> Option<(usize, WeaponData)>; // AI 予測と本体で共有
```

**段階的移行**

1. **挙動不変**: 本体を `execute_attack(req)` に改名し、旧 `attack_resolve_and_run` は「現在のフィールドから `AttackRequest` を組み立てて呼ぶ」薄いラッパーにする。
2. **挙動不変**: 呼び出し元を 1 つずつ `execute_attack` の直接呼び出しに移し、「立てる → 呼ぶ → 戻す」を消す。見た目の挙動（AI 攻撃時にカーソルが動く）は表示の問題として、呼び出し側でカーソルを動かす行を残す。
3. **挙動不変**: `forced_counter_weapon` / `*_declined` / `reattack_in_progress` のフィールドを削除する。
4. **挙動が変わり得る**: `ai_nearest_target_tile` と本体の目標探索を `choose_target` に統一する。素の武器と実効武器のどちらが原典どおりかを先に確かめる（原典 `COM.bas` の攻撃目標選択）。

---

### F4. ユニット参照・データの種類・移動範囲に複数の答えがある（High / M）

**事実【確認済】**

- **idx と uid の混在**
  - `app/` には `idx: usize` を取る関数が約 120、`uid: &str` を取る関数が約 60 ある。
  - `unit_instances[...]` への添字アクセスは `app/` と `event_runtime/` で 392 か所。
  - 「index がずれ得るので uid / 位置で引き直す」という防御的なコメントが 8 か所ある（`battle.rs:285/349/1869/1908/2654`、`map_attack.rs:97/136`、`event_runtime/commands/units.rs:298`）。
- **位置からの線形検索**
  - `.position(|u| u.x == .. && u.y == ..)` などの形が 16 か所あり、うち **12 か所が `off_map` を見ない**。
  - 該当箇所は `battle.rs:135, 354, 362, 509, 538, 2521, 2599, 2604, 2744`、`ai.rs:140`、`input.rs:889, 1334`。
  - 一方で `GameDatabase::uid_at`（`db.rs:235`、`pos_index` を引く）があり、これは盤上のユニットだけを返す。`.eve Unit` の短い書式は `(0,0)` に `off_map` のユニットを作る（`event_runtime/mod.rs:1105-1106`）。こうした盤外のユニットが先に一致すると、`(0,0)` 付近の攻撃で別のユニットを掴み得る【推定】。
- **素のデータと実効データが同じ型**
  - `GameDatabase::effective_combat_data` (`db.rs:1037`) は、静的な `PilotData` / `UnitData` を複製して育成・改造・強化パーツ・状態を書き込み、**同じ型**で返す。
  - 素のデータを引く `unit_by_name(` は src-core・src-web 全体で約 85 か所、実効データを引く `effective_combat_data(` は app で 24 か所。どちらが求められているかは型からは分からない。前回の B7 はこの取り違えだった。
- **移動範囲**
  - プレイヤーと描画は `db.unit_move_range_from` (`db.rs:593-609`) を使う。`move_disabled()` を確認し、移動力は `effective_speed(u)`。
  - AI (`app/ai.rs:196-207, 328-362`) は移動力に `unit_by_name(..).speed`（素の値、無ければ 3）を使い、`move_disabled()` を見ない。移動コスト関数も `db::unit_terrain_cost_fn` (`db.rs:630-655`) のコピーを自前で組み立てている。
- **ユニット名の解決**: `event_runtime` で `matches_unit_handle` を使った `.iter().find(..)` が 88 か所あり、ヘルパー `find_unit` は使われていない（`find_unit(` の呼び出しは 0 件）。

**なぜ見通しを悪くするか**

- 「どのユニットか」「どの数値か」「どこへ動けるか」という基本的な問いに答える関数が複数あり、どれを使えば正しいのかを呼び出しごとに判断しなければならない。
- index が無効になるタイミングを読者が頭で追う必要がある。

**再構成案**

- **ユニット参照を uid に統一する。** `db.unit_at(x, y) -> Option<&UnitInstance>`（`pos_index` 経由）と `db.unit_mut(uid)` を正規の入口にし、idx は関数の中だけで使う。index を受け取る関数は、`with_unit_idx(uid, |idx| …)` のように index の寿命を狭く閉じ込める。
- **素と実効を型で分ける。** `pub struct Effective<T>(T)`（`Deref<Target = T>`）を作り、`effective_combat_data` は `(Effective<PilotData>, Effective<UnitData>)` を返す。戦闘の予測など実効値が必要な関数は `&Effective<UnitData>` を受け取るようにする。素のデータは `catalog.unit(name)` という名前でだけ引けるようにして、意図を名前に出す。
- **AI の移動範囲を `db.unit_move_range_from` に寄せる。**
- **ユニット名の解決を 1 つにする。** `event_runtime` 用に `UnitQuery`（`by_handle` / `by_handle_or_var`）を 1 つ用意する。

**段階的移行**

1. **挙動不変**: `Effective<T>` を導入して `effective_combat_data` の戻り値だけ包む。呼び出し側は `Deref` があるのでほぼ変更不要。
2. **挙動不変**: `matches_unit_handle` を使った検索 88 か所を `UnitQuery::by_handle` に機械的に置き換える。最初に一致したものを返すという意味は変えない。
3. **挙動が変わり得る**: 位置検索 12 か所を `uid_at` に置き換える。盤外のユニットが一致しなくなるので、先に characterization テスト（盤外のユニットが同じ座標にいるケース）を書く。原典 `MapDataForUnit` は盤上だけを見るので、原典に寄る方向の変更と考えられる。
4. **挙動が変わる**: AI の移動力を `effective_speed` / `move_disabled` に揃える。原典 `COM.bas` は `u.Speed`（実効値）を使うと思われるので確認する。加速・強化パーツ・移動不能が敵 AI に効くようになる。

---

### F5. セーブ / ロードの手順がフロントエンドに散らばっている（High / S）

**事実**

- 【確認済】src-web のロード経路は 3 つあり、手順が揃っていない。

  | 経路 | 位置 | `再開` イベント | 実行時設定 (`set_animate_*`) |
  |---|---|---|---|
  | クイックロード | `crates/src-web/src/lib.rs:945-974` | 発火する | 再設定しない |
  | スクリプト要求の再ロード | `crates/src-web/src/lib.rs:979-999` | 発火する | 再設定しない |
  | スロットロード | `crates/src-web/src/lib.rs:1303-1335` | **発火しない** | 再設定しない |

  `set_animate_ai(true)` / `set_animate_battle(true)` を呼ぶのは、起動時とシナリオ読込時（`lib.rs:60-62, 651-652, 703-704`）だけ。
- 【確認済】`animate_ai` / `animate_battle` / `weapon_window_enabled` / `auto_counter` は `#[serde(skip)]`（`app/mod.rs:378-414`）で、`App` にはコンテナ単位の `#[serde(default)]` が無い。そのためロード後は型の既定値になる。`weapon_window_enabled` は `App::new()` では `true`（`mod.rs:800`）だが、ロード後は `false` になる。
  - 武器選択窓は `animate_battle && weapon_window_enabled` のときだけ出る (`input.rs:766`)。したがって、どのロード経路を通っても、以後は逐次 AI 演出・戦闘演出・武器選択窓が無効になる。
  - 【実測】`App::new()` → `to_save_json` → `from_save_json` で `weapon_window()` が `true` から `false` に変わる（付録 B）。
- 【確認済】スナップショットの保存場所がスクリプト変数になっている。
  - `__restart_save`（戦闘開始時、`stage_flow.rs:136-141`）と `__quicksave`（`input.rs:1299-1307`、`intermission.rs:278-283`、`commands/stage.rs:175-183`）は、どちらも `to_save_json()` の結果を `script_vars` に入れている。
  - `to_save_json` は `script_vars` も保存するので、新しいスナップショットは前のスナップショットを JSON 文字列として含む。この 2 つの変数はどこでも消されない。
  - 【実測】シナリオ無しの `App::new()` で戦闘開始を 8 回繰り返すと、セーブ JSON は 18.7 KB から 645.5 KB になった。1 回あたり約 1.6〜1.9 倍で、入れ子のエスケープ (`\"` → `\\\"` …) が積み上がるため増え方は指数的（付録 B）。実際のシナリオでは基礎サイズが大きいので、ステージ数に応じて localStorage の容量に早く届くと見込まれる【推定】。
  - `test_harness.rs:450` はこの「JSON の塊」を表示から除いており、ノイズになることは認識されている。

**なぜ見通しを悪くするか**

- 「ロードとは何をすることか」（デシリアライズ、索引の再構築、実行時設定の再適用、`再開` の発火）を core が定義していない。フロントエンドの各経路がそれぞれに組み立てている。
- `App` に「保存すべき状態」と「フロントエンドの実行時設定」が同居しているので、`serde(skip)` を付けると「ロード後に既定値へ戻ってよい値」という意味になってしまう。

**再構成案**

```rust
#[derive(Clone, Copy)]
pub struct RuntimePrefs { pub animate_ai: bool, pub animate_battle: bool,
                          pub weapon_window: bool, pub auto_counter: bool }
impl App {
    pub fn runtime_prefs(&self) -> RuntimePrefs;
    /// ロードの唯一の入口: デシリアライズ + pos_index 再構築 + prefs 再適用 + 再開イベント。
    pub fn restore(json: &str, prefs: RuntimePrefs, fire_resume: bool) -> Result<App, String>;
}
```

スナップショットは保存の対象外にしたうえで入れ子を断つ。`snapshots: Snapshots { restart: Option<String>, quick: Option<String> }` という専用フィールドに移し、`to_save_json` はスナップショットを除いた状態を保存し、スナップショット自体は別キーで持つ。現状、ロード後に `Restart` が効く挙動を保つ必要があるなら、セーブ JSON の中に入れ子にしない形で残す。

**段階的移行**

1. **挙動不変**: `App::restore` を追加し、src-web の 3 経路が呼ぶようにする。ここでは各経路の現状（`再開` を発火するかどうか）を引数で再現する。
2. **不具合修正**（挙動が変わる。別コミット）: ロード後に実行時設定を再適用する。スロットロードでも `再開` を発火するかどうかは、原典のロードの挙動に合わせて決める。
3. **不具合修正**: スナップショットを取る前に、既存の `__restart_save` / `__quicksave` を除いてからシリアライズする（`script_vars` から外した複製を保存する）。保存内容のうち、入れ子になっていた部分だけが変わる。

---

### F6. スクリプト実行器の状態が散らばっている（Med / M〜L）

**事実【確認済】**

- `ScriptContext` (`event_runtime/mod.rs:84-88`) が持つのは `statements` / `labels` / `pc` だけ。
- 実行器の状態の残りは `App` の約 20 フィールドにある。
  - `script_for_stack`, `script_call_stack`, `script_sublocal_stack`, `upvar_level`, `upvar_base_argnum`
  - `last_return_value`, `case_literal_args`, `exec_pc`, `current_event_label_pc`, `script_depth`
  - `keystate_call_count`, `wait_click_right`, `wait_clock`, `pending_timer`, `talk_pages(_speaker)`
  - `hotpoints`, `start_passed_pcs`, `event_queue`, `flow`, `flow_draining`, `selected_unit_for_event`
- その結果、`App` の `pub fn` 151 個のうち **79 個は src-core の外（src-web、tools、統合テスト）から使われていない**。多くは `push_for_frame` / `pop_call_return` / `set_upvar_level` / `increment_keystate_call_count` のように、`event_runtime` が `App` の非公開フィールドに触るためだけのアクセサ。
- コールフレームは `Vec<String>` の位置で中身を表している (`event_runtime/vars.rs:315-340`: `[upvar_level, upvar_base, prev_argnum, Args...]`)。一方、`App` のフィールドの doc (`app/mod.rs:296-297`) には「`[Args(1)..Args(9), ArgNum, upvar_level, upvar_base_argnum]` (長さ 12)」とあり、**実装と食い違っている**。
- `script_call_stack` と `script_sublocal_stack` は「必ず同じ深さ」を doc コメントで約束しているだけの、並行した 2 本の Vec になっている。
- 起動のたびに `lib.statements.clone()` と `labels.clone()` でライブラリ全体を複製している（`mod.rs:648, 666, 693`、`commands/unit_state.rs:165`）。中断中は複製がセーブ JSON にもう 1 部入る。ユーザ定義関数のほうは、`Rc` のスナップショットを `thread_local` に持つ別の仕組みを使う (`mod.rs:344-356`)。

**なぜ見通しを悪くするか**

- 「スクリプト実行器の状態を 1 か所で見る」ことができない。`App` の公開 API の半分が実行器の内部で、外部 API としての `App` の輪郭が隠れている。
- 文字列の位置で値を表しているため、doc が実装からずれても気付けない。

**再構成案**

```rust
#[derive(Serialize, Deserialize, Default)]
pub struct ScriptRuntime {
    vars: BTreeMap<String,String>,
    frames: Vec<CallFrame>,          // call_stack + sublocal_stack を統合
    loops: Vec<LoopFrame>,
    suspended: Option<SuspendedRun>, // pc とライブラリの版
    event_queue: VecDeque<(String, Option<String>)>,
    flow: Vec<FlowCont>,
    #[serde(skip)] diag: ScriptDiag, // exec_pc, keystate 回数, last_error, depth …
}
struct CallFrame { return_pc: usize, saved_args: Vec<String>, argnum: usize,
                   upvar_level: usize, upvar_base: usize, sublocals: Vec<(String, Option<String>)> }
```

`App` は `script: ScriptRuntime` を `#[serde(flatten)]` で持つ。こうすれば既存のフィールド名のままセーブ形式を保てる（`Catalog` を分けたときと同じ手法）。

**段階的移行**

1. **挙動不変**: `Vfs { files, open, next_handle }`（3 フィールド）を切り出す。前回監査で「容易」とされたまま残っている。小さいので、`flatten` でセーブ形式が変わらないことを確かめる練習台になる。
2. **挙動不変**: `ScriptRuntime` に診断系の `serde(skip)` フィールド群を移す。
3. **挙動不変**: 永続化されるフィールドを `flatten` で移す。互換テストは `db.rs` の `catalog_split_keeps_save_format` に倣う。
4. **セーブ形式が変わる**: `CallFrame` で 2 本のスタックを統合する。`CURRENT_WORK.md` の「互換不問」方針を確認してから行うか、カスタムの (de)serialize で旧形式を読めるようにする。
5. `ScriptContext` からステートメントの複製をなくす。ライブラリの版番号と `pc` だけを持たせ、本体は `Rc` で共有する。

---

### F7. 評価器が `&App` 固定であることによる歪み（Med / L）

**事実**

- 【確認済】`eval.rs` の公開関数は、`condition_with_calls` を除いてすべて `&App` を取る (`event_runtime/eval.rs:79-741`)。その結果、次の回避策が積み重なっている。
  - **`Random(n)` が乱数ではない。** `pseudo_random` (`event_runtime/mod.rs:1531-1539`) は、`script_vars` の件数・ユニット数・メッセージ件数だけから値を決める。状態が変わらなければ同じ値を返す。
    - 【実測】既に定義済みの変数への `Set a Random(1000)` と `Set b Random(1000)` は同じ値になる（付録 B）。
    - 【推定】`Do … Set r Random(6) … Loop Until r = 6` のようなループは、`r` を定義した後は状態が変わらないので抜けられず、`STEP_LIMIT` まで回る。
  - **内部可変性で書き換えている。** `keystate_call_count` / `exec_pc` / `wait_click_right` を `Cell` で持つ (`app/mod.rs:576-603`)。ユーザ定義関数の深さ・ステップ予算・スナップショットは `thread_local` に置いている (`mod.rs:344-356`)。
  - **ユーザ定義関数を文字列で埋め込んでいる。** `preprocess_user_functions` (`mod.rs:514-563`) は、評価の**前に**関数呼び出しの戻り値を元の文字列へ埋め込む (`out.push_str(&v)`)。条件式は `preprocess_call_expressions_in_condition` という別の前処理を通る。【推定】空白や演算子を含む戻り値は、埋め込んだあとに再び字句として分割される。原典では関数の戻り値は値として扱われ、再解釈されない。
- 【確認済】原典 SRC の `Random` は `Dice`（実際の乱数）。

**なぜ見通しを悪くするか**

- 「単一の評価器」という説明（CLAUDE.md、前回監査）は、評価器本体についてだけ正しい。実際には、文字列の前処理 2 つ・`Cell`・`thread_local` まで含めないと、式の評価結果を説明できない。
- 原典にある副作用（乱数を進める、サブルーチンを呼ぶ）を、評価器の外へ追い出す形で実装している。

**再構成案**

評価器が受け取るものを `&App` から `&mut dyn EvalHost` に変える。

```rust
trait EvalHost {
    fn var(&self, name: &str) -> Option<&str>;
    fn call_builtin(&mut self, name: &str, args: &[String]) -> Option<String>;
    fn call_user(&mut self, label: &str, args: &[String]) -> Option<String>;
    fn dice(&mut self, n: u32) -> u32;
}
```

ユーザ定義関数の呼び出しと乱数は、評価の途中で `EvalHost` を通して行う。

**段階的移行**

1. **挙動不変**: `pseudo_random` を `EvalHost::dice` の既定実装として包み、呼び出しを 1 か所に集める。
2. **挙動不変**: `Cell` のフィールドを `ScriptRuntime::diag` に移す（F6 と同時に行う）。
3. **挙動が変わる**（別判断）: `Random` を `App` の乱数 (`next_u32`) に切り替える。原典に寄る変更だが、乱数の消費列が変わるので、オラクルの期待値とフィクスチャの更新が要る。
4. **挙動が変わり得る**: 文字列への埋め込みをやめ、値として返す。C# オラクルの `paths_func` で突き合わせる。

---

### F8. `impl App` が 21 ファイルに散り、ファイル名が中身を表さない（Med / M）

**事実【確認済】**

- `impl App` ブロックは 21 ファイルにある（`app/` 17 + `scene/{map_view,reaction,unit_detail,weapon_select}.rs` 4）。`app/*.rs` は全部 `use super::*;` で、`App` の非公開フィールドに全部触れられる。
- `app/` の 17 ファイルの間で、同じ `App` メソッドを呼び合う「ファイル間の辺」は 87 本ある（有向で取り得る 272 本中）。`ai.rs` / `battle.rs` / `input.rs` はそれぞれ他の 10 ファイルを呼ぶ。
- 名前と中身が合わない例:
  - 武器選択のルール `pick_attack_weapon` / `weapon_usable_post_move` と、「AI / 内部専用」と doc にある `attack_target` が `input.rs` にある (`input.rs:330, 351, 390`)。`battle.rs` と `map_attack.rs` は**入力モジュールのルール**を呼んでいる。
  - 攻撃可否の判定 `can_attack_target` が `reaction.rs:289` にある。使っているのは入力の `AttackSelect`。
  - 精神効果の判定 `unit_under_spirit_effect` が `map_attack.rs:327` にあり、`battle.rs` から呼ばれる。
  - `combat_rules.rs`（ルール）が、`battle.rs` の `fire_destruction_label` と `unit_commands.rs` の `set_unit_form` / `find_empty_adjacent_tile` を呼ぶ。
  - `app/mod.rs` の末尾 (`:1673-1688`) に、中身が他へ移った後の見出しコメントだけが 5 つ残っている。`:1298` の「仮想ファイルシステム」見出しの下には `selected_weapon_idx` と `to_save_json` が並んでいる。
  - `stage_flow.rs` のモジュール doc は「セーブ/ロード、毎フレームの `tick`」を含むと書いているが、どちらも `mod.rs` にある。
- モジュール間の循環: `app ⇄ event_runtime` のほかに次がある。
  - `app ⇄ scene`: `scene/*.rs` に `impl App` がある。`scene/reaction.rs:102` は `crate::app::REACTION_TOGGLE_SUPPORT_GUARD` を使う。
  - `app ⇄ scenario`: `app/vfs.rs:103` が `scenario::ingest_data_file` を呼ぶ。

  前回監査の「本番の循環は app ⇄ event_runtime のみ」、目標レイヤの「L6 presentation: scene」は実態と合っていない。

**なぜ見通しを悪くするか**

- ファイル分割が「章立て」にとどまり、モジュール境界になっていない。「X はどこで決まるか」をファイル名からは推測できず、grep するしかない。
- `use super::*` と `pub(super)` で、ファイル間の結合が宣言として見えない。

**再構成案**

`App` のメソッドを増やすのではなく、**`&App` / `&GameDatabase` を受け取る自由関数のルールモジュール**に寄せる。

- `rules/weapon.rs`: `pick_attack_weapon`、`weapon_usable_post_move`、`weapon_firable`、`weapon_skill_ok`、`can_attack_target`。
- `rules/spirit_effect.rs`: `unit_under_spirit_effect`、`sp_effect_level`。
- `rules/targeting.rs`: 支援・アビリティ・攻撃の候補集合（F9 と共有）。

`App` 側のファイルは「進行」（battle の手順、input の振り分け、stage_flow）だけを持つようにする。`scene/*.rs` の `impl App` は `fn build_xxx(app: &App) -> View` という自由関数にすると、scene → app の一方向の依存になる。

**段階的移行**（すべて挙動不変）

1. 見出しの残骸と、誤った doc を直す。
2. 誤配置の 6 関数を `rules/` へ移す。最初は `impl App` のまま移し、`pub(crate)` にしてから、引数を `&self` から `&GameDatabase` へ狭める。
3. `scene/*.rs` の `impl App` を自由関数に変える。src-web の呼び出し 4 か所を直す。

---

### F9. src-web がルールと判定を持っている（Med / S〜M）

**事実【確認済】**

- **目標ハイライト** (`crates/src-web/src/render.rs:212-340`) を src-web が自前で計算している。
  - `AttackSelect`: 素の `UnitData.weapons` の最小 / 最大射程だけを見る。移動後か、気力、弾数、必要技能は見ない。
  - `SpiritTarget`: `off_map` を見ない。
  - `SupportTarget`: 隣接する味方を全部光らせ、要支援かどうかを見ない。
  - `AbilityTarget`: 射程だけを見る。
  - 一方、core がクリックを受け付けるかの判定は `support_target_uids` (`app/unit_commands.rs:9`)、`ability_target_valid` (`:480`)、`can_attack_target` (`app/reaction.rs:289`) で、src-web のハイライトとは別の実装になっている。
  - 同じファイル内でも、`MoveSelect` は `db.unit_move_range` を、マップ攻撃は core のビューモデルを、`LandingSelect` は core の候補をそのまま使う。`db.rs:580` のコメントにある「表示と判定で同一ロジックを使う」原則が、半分だけ適用されている。
- **地形**: ステータスパネル (`render.rs:2553, 2710`) はビルトインの `data::terrain::lookup` を直接引き、シナリオの `terrain.txt` を無視する。同じ関数の中で、命中補正は `db.terrain_hit_mod`（シナリオ定義が優先）を使っている。
- **Hotpoint 待ちの判定** (`Menu { store_value: true } && !hotpoints.is_empty()`) が 4 か所にある: `app/dialog.rs:155-161`、`app/input.rs:52-58`、`render.rs:137-145`、`app/mod.rs:1079-1087`（最後だけ `store_value` を見ない）。
- `draw_scene` は 25 引数 (`render.rs:40-65`)。`lib.rs:1360-1404` で `App` のアクセサを 1 つずつ渡している。ステータスパネルは、`StatusPanelView`（core）と DB の直接参照の混成になっている。
- `RENDER_REDESIGN.md` は「方針承認済み / 未着手」のまま。その間に `render.rs` は 2,566 行から 3,755 行に増えた。

**なぜ見通しを悪くするか**

- 「この対象を選べるか」が、表示（src-web）と受付（core）で別々に書かれていて、ずれても検出されない。
- ネイティブのテストは src-web を通らないので、表示側のルールはテストされていない。

**再構成案**

- core に `fn target_overlay(&self) -> Vec<((u32, u32), OverlayKind)>`（`scene::map_view`）を置く。受付と同じ述語で計算し、src-web は塗るだけにする。
- `PendingDialog` か `ModalGate` に `is_hotpoint_wait(&hotpoints)` を 1 つ置き、4 か所から呼ぶ。
- `draw_scene` の引数を `FrameView<'a>`（core が組み立てる読み取り専用の束）にまとめる。`RENDER_REDESIGN` の `RenderFrame` へ進む前段として扱う。

**段階的移行**

1. **挙動不変**: Hotpoint 判定を 1 関数にまとめる。`mod.rs:1079` の `store_value` を見ない差は、呼び出し元が先に判定しているので結果は変わらない。
2. **表示だけが変わる**: ハイライトを core の候補集合に切り替える。ゲームのルールは変わらず、光るマスが受付と一致するようになる。
3. **表示だけが変わる**: ステータスパネルの地形を `db.terrain_display` に切り替える。

---

### F10. コマンドの振り分けが 4 層あり、カタログと整合を検査していない（Med / S）

**事実【確認済】**

- 1 行の `.eve` が実行される経路は次の 4 層。
  1. `run_loop_inner` がラベル行を判定する。
  2. `commands::dispatch` (`event_runtime/commands/mod.rs:67-78`) が 10 カテゴリの `exec` を `or_else` で順に試す。
  3. `exec_command_pc` の **CamelCase フォールバック `match name`** (`event_runtime/mod.rs:983-1218`) が、`Stage` / `Message` / `MapSize` / `SetTile` / `Pilot` / `Unit` / `Weapon` / `Place` / `Turn` / `Briefing` / `Start` を処理する。CLAUDE.md の「1 コマンド 1 関数は `commands/` 以下」に反して、原典コマンドの `Pilot` / `Unit` も mod.rs の中に直書きされている。
  4. どれにも当たらなければ、暗黙の `Call` か `command_catalog::handle_unrecognized` へ進む。
- `command_catalog` は「単一の真実源」を名乗るが、ディスパッチとの整合は**実行時に `log::warn!` を出すだけ** (`command_catalog.rs:858-882`)。テスト (`:889-985`) はカタログ自身の重複と一部の必須名しか見ていない。
- 本移植独自のテスト用 DSL（`MapSize` / `SetTile` / `Place`、14 引数の `Unit`、12 引数の `Pilot`、`Weapon`）と、原典に無い互換処理が本番のディスパッチに混在している。互換処理の例は、`UseAbility` がアビリティ名で効果を決め打ちする分岐 (`commands/battle.rs:202-260`: 修理・補給・状態回復・自爆・バリア・分身…) で、ユニットデータにアビリティが無いときに走る。

**再構成案と移行**

1. **挙動不変**: 各カテゴリモジュールに `pub(super) const NAMES: &[&str]` を置き、`match` と同じ名前を列挙する（宣言マクロで `match` と共有すると、ずれ自体が起きない）。カタログの `Implemented` の集合と「`NAMES` の和 ∪ フォールバック名」が一致することをテストする。
2. **挙動不変**: CamelCase フォールバックを `commands/port_ext.rs`（本移植独自）と `commands/units.rs`（原典の `Pilot` / `Unit` のインスタンス化書式）に移し、`exec_command_pc` を振り分けだけにする。
3. 互換処理の分岐は `commands/compat.rs` に隔離し、`verify-archive` の走査で実シナリオでの使用件数を測ってから、残すか消すかを決める（消すと挙動が変わる）。

---

### F11. 表示設定がゲーム進行の分岐を選んでいる（Med / M）

**事実【確認済】**

- `animate_ai` の値で、フェイズループが 2 本に分かれる。
  - `false`（テスト・ヘッドレス）: `end_phase` 内の同期ループ (`app/stage_flow.rs:603-625`)。
  - `true`（ブラウザ）: `ai_runner_tick` (`app/ai.rs:98-107`)。
  - ターン数の加算もこの 2 か所にあり、`Turn::end_phase` (`turn.rs:93`) は本番から呼ばれない（前回監査 1-5 の指摘が未解消）。
- 反撃手段のプロンプトは `animate_ai && !auto_counter` のときだけ出る (`ai.rs:481`)。武器選択窓は `animate_battle && weapon_window_enabled` のときだけ出る (`input.rs:766`)。`CURRENT_WORK.md` によれば後者は「既存テスト保護のため」。
- `set_animate_ai(true)` を使うテストは 5 か所しかない。ネイティブのテストの大半は、ブラウザと**別の**進行経路を検証している。

**再構成案と移行**

`FLOW_REDESIGN.md` Phase 3 の方針（`ResumeAiPhase` 継続 + Animation Wait）を採る。`animate_ai=false` は「待ちを即座に解決するペーシング」として、進行経路そのものは 1 本にする。

1. **挙動不変**: フェイズを進める処理（次フェイズへ移り、ラップ時にターン数を +1）を `advance_phase()` 1 関数にまとめ、2 か所から呼ぶ。`Turn::end_phase` を使うか削除する。
2. **挙動不変**: 同期ループを「`ai_runner` を作り、空になるまで `ai_runner_step` を回す」形に書き換える。乱数の消費順は、1 体ずつ同じ順序で処理するので変わらない。テストで確かめる。

---

### F12. シーン遷移の後始末を直接代入が迂回している（Med / S）

**事実【確認済】**

- `set_scene` (`app/mod.rs:1639-1659`) は、MapView から出るときに `script_overlay` と `command_menu` を片付ける。しかし `self.scene = X` の直接代入が `app/` に 23 か所ある（`input.rs` 15、`stage_flow.rs` 4、`intermission.rs` 4。`script_flow.rs:191` を含む）。
- そのうち MapView から出ていく遷移（`input.rs:128/136` の PilotList / UnitList、`stage_flow.rs:478/495` など）でも後始末は行われない。意図したものかどうかはコードから読み取れない。
- `Scene::render_reads()` / `overlays()` は今も `scene/mod.rs` の外から使われていない（前回監査で「死蔵」と指摘済み）。

**再構成案と移行**

1. **挙動不変**: `fn go_to(&mut self, scene: Scene, keep: KeepState)` を導入する。直接代入していた箇所は `KeepState::Overlay` などを明示して、現在の挙動（後始末をしない）を保つ。意図が名前に表れる。
2. `render_reads` / `overlays` を削除するか、`FrameView` の構築で実際に使う。
3. 直接代入は `App` 内で `self.scene` を書き換えるだけなので、clippy では禁止できない。`scene` を `Interaction` か `ScreenState` 型の非公開フィールドにして、`go_to` 以外から書けないようにする。

---

### F13. 再開の後処理が 4 重。idle 推定の shim が残っている（Med / S）

**事実【確認済】**

- 次の 4 連の呼び出しが 4 か所に複製されている: `mod.rs:1424-1427`、`dialog.rs:134-137`、`dialog.rs:178-181`、`dialog.rs:201-204`。

  ```rust
  let _ = crate::event_runtime::resume(self);
  self.on_script_completed();
  self.return_from_intermission_subcommand_if_idle();
  self.auto_progress_stage_state_if_idle();
  ```

- `FLOW_REDESIGN.md` で削除予定とされた shim 2 つ（`auto_progress_stage_state_if_idle`、`return_from_intermission_subcommand_if_idle`）は残っている。Phase 3（`WaitKind`）は未着手で、F2 の `pending_*` の乱立はその症状にあたる。

**移行**

1. **挙動不変**: `fn resume_after_modal(&mut self)` に集約する。
2. `FLOW_REDESIGN` Phase 2 の残り（shim の削除）は、ブラウザでの通し検証が前提とされているので、その手順を `CURRENT_WORK` に明記する。

---

### F14. 文字列で型を代用している（Med / M）

**事実【確認済】**

- `def_mode: &str`（`""` / `"反撃"` / `"回避"` / `"防御"`）が 27 か所で比較されている（例: `battle.rs:761-762, 986, 1001, 1022`）。`PendingReaction.modes: Vec<String>` は番兵 `"援護防御切替"` (`mod.rs:88, 96`) を含む。
- `UnitInstance.life_state: String`（`""` / `"格納"` / `"合体"` / `"離脱"`）を `off_map: bool` と `stored_in: Option<String>` と組み合わせて「どこにいるか」を表している。
- `predict_with_status_terrain` (`combat.rs:368-388`) は位置引数 15 個。状態は `&[String]` で受け取り、`has = |s, name| s.iter().any(|t| t.contains(name))` という**部分一致**で調べる (`:389`)。
- `push_combat_feature_statuses` (`app/mod.rs:704-725`) は、特殊能力 `盾` / `バリアシールド` を疑似状態 `"バリア"` に変換して予測へ渡している。

**再構成案と移行**

- `enum DefenseChoice { Auto, Counter, Evade, Guard }` を作り、`.eve Attack` の引数との境界で `parse` する。挙動不変。
- 反撃メニューの行は `enum ReactionRow { Mode(DefenseChoice), ToggleSupportGuard }` にする。
- `predict_*` には `StrikeInput { atk: Side, def: Side, terrain, env, dmg_levels, ecm }` を渡す。本番の呼び出し元は `strike_preview` の 1 か所だけなので、置き換えは安い。テストの呼び出し約 60 か所はビルダー関数で吸収する。
- 状態名は最初は文字列のまま `StatusSet` で包み、`contains_like(name)` で「部分一致である」ことを名前に表す。`enum` 化は原典の状態名一覧を確定させてからにする。

---

### F15. 小さな重複（Low〜Med / S）

【確認済】

- **`Lv` 接尾辞のパーサ**が約 10 か所ある: `feature.rs:67, 90`、`necessary_skill.rs:120, 254`、`combat.rs:502, 628`、`db.rs:1126`、`app/combat_rules.rs:1079, 1386`、`app/pilot_message.rs:778`、`app/unit_commands.rs:788, 807`、`app/mod.rs:688`、`data/special_power.rs:136`。前回監査 1-5 の指摘が未解消。整数として読むものと、C# の `StrToDbl` に倣うものが混ざっている（`necessary_skill.rs:254` の doc）。統合するときは**各箇所の意味を保ったまま**、`util::level::{parse_int_lv, parse_dbl_lv}` の 2 系統へ寄せる。
- **陣営名のパーサ**が 3 つある: `app/mod.rs:647`（真偽値を返し、`"全"` も受け付ける）、`event_runtime/mod.rs:1518`（`Option` を返す）、`event_runtime/mod.rs:1760`（`Result` を返す）。対応表を `Party::from_label` 1 つにして、残りを薄いラッパーにする（挙動不変）。
- **ユニット生成時の初期化**が 2 方式ある。
  - `event_runtime`: 非公開関数 `populate_active_features` (`event_runtime/mod.rs:1483`) を `register_unit` の**前に**呼ぶ（呼び出し 5 か所）。
  - App: `set_unit_form` を `register_unit` の**後に**呼ぶ（`app/unit_commands.rs:868-871, 1398-1404`）。

  2 つが等価かどうかは確かめていない【推定】。ユニットの生成は `GameDatabase::instantiate_unit(data_name, pilot, party, pos) -> uid` という 1 つの入口に寄せる。

---

### F16. 長大関数（Med）

【確認済】

- 100 行を超える関数は src-core に 37 個、200 行超が 12 個。
- 上位は `attack_resolve_and_run` 704 行、`exec_command_pc` 342 行、`ai_act_unit` 342 行、`predict_with_status_terrain` 318 行、`counter_strike` 260 行、`execute_map_attack` 257 行、`handle_click_map_view` 232 行、`begin_phase` 230 行。
- src-web では `draw_status_panel` 415 行、`draw_script_overlay` 299 行。

長さだけを理由に分割はしない。`attack_resolve_and_run` は F1 と F3、`exec_command_pc` は F10 の結果として自然に短くなる。`begin_phase`（毒・死の宣告・EN 回復など、フェイズ開始時の効果）は、前回監査どおり `GameDatabase` を受け取るルール関数に移せる。

---

### F17. テスト配置（Low〜Med / S）

【確認済】

- テストは 3 系統に分かれている: ファイル末尾の `#[cfg(test)]`（約 930）、`app/tests` と `event_runtime/tests`（約 600）、`crates/src-core/tests/*.rs`（52 ファイル、約 1,210）。
- 同じ話題が系統をまたいで散っている。例えば式の評価は `event_runtime/tests/expressions.rs`・`tests/expression_more.rs`・`tests/expression_functions.rs`・`tests/arithmetic.rs` にある。
- 統合テストの **27 ファイルが同じ `fn run(src) -> App` を複製**している。`tests/common/` は無い。統合テストのファイルがそれぞれ別バイナリになるので、リンク時間もかかる。
- `test_harness` は本番の `pub mod` だが、使っているのは統合テスト 7 ファイルだけ。
- `app/tests/combat.rs` は 5,269 行で、F1 の 5 経路をまとめて検証している。

**移行**（すべて挙動不変）

1. `tests/common/mod.rs` を作り、`run` を共有する。
2. 統合テストを話題ごとに数個のバイナリにまとめる（`tests/eve.rs` が `mod eve { mod loops; … }` を持つ形）。
3. `app/tests/combat.rs` を F1 の型（`absorb_damage` / `apply_damage` / `settle_*`）ごとに分ける。

---

### F18. 文書と実態のずれ（Low / S）

【確認済】

- **`docs/ARCHITECTURE_AUDIT.md`**
  - 「戦闘の一本化 済」は命中判定と予測までの話。被ダメージの適用は 5 重のまま（F1）。
  - 「本番の循環は app ⇄ event_runtime のみ」は誤り（F8）。
  - 「src-web は戦闘ルールを持たない」は、目標ハイライトとビルトイン地形について誤り（F9）。
  - 提案のうち、`ScriptRuntime` / `Vfs` の分離、`Turn::end_phase`、`Lv` パーサ、陣営パーサ、`render_reads`、`test_harness` を `tests/common` へ移すこと、は未着手。表で未着手と分かるようにしたい。
- **`docs/RENDER_REDESIGN.md`**: 「未着手」のまま。数値（CANVAS 1280、`render.rs` 2566 行、`ui/` が存在する）が古い。
- **`docs/CURRENT_WORK.md`**
  - 最新の「現在地」が 2026-06-21 で止まっている。
  - §3 は削除済みの `eval_int_expr_app` / `resolve_expr_atoms` を参照し、`def_mode` に `"援護防御"` があると書く。
  - §6 は `app.rs` / `event_runtime.rs` が単一ファイルで「no_std 互換」と書く。
- **`CLAUDE.md`**
  - `app/` のファイル一覧に `combination` と `pilot_message` が無い。
  - 「`${name}` / `$(name)` の両形式に対応」とあるが、`${` を扱うコードもテストも見当たらない。
  - 「ブロッキング I/O は async/await で非同期化すること」は、FLOW_REDESIGN の「async は不採用」と矛盾する。
- **doc コメント**
  - `script_call_stack` のフレームの並び (`app/mod.rs:296-297`) が実装 (`vars.rs:315-340`) と違う（F6）。
  - `stage_flow.rs` のモジュール doc は、中身にないもの（セーブ / ロード、`tick`）を挙げている（F8）。

---

## 3. 段階的ロードマップ（PR 単位）

各 PR は `just fmt` → `just test` → `just lint` → `just check` が緑であることを条件とする。「挙動不変」の PR では既存テストを書き換えない（移動とリネームは除く）。挙動が変わる段は、必ず独立したコミットにし、回帰テストを付ける。

### 段階 A: 小さく、すぐ効く（各 S、すべて挙動不変）

- **A1** 再開の後処理を `resume_after_modal()` にまとめる（F13）。`app/mod.rs` の見出しの残骸、`stage_flow.rs` のモジュール doc、`script_call_stack` の doc を直す（F8, F18）。
- **A2** 陣営パーサを `Party::from_label` 1 つにする（F15）。Hotpoint 待ちの判定を 1 関数にする（F9）。
- **A3** `absorb_damage` を抽出し、5 か所を置き換える（F1 手順 1）。
- **A4** `fn engine_modal_kind()` を導入し、`respond_dialog` とクリックの振り分けを `match` にする（F2 手順 1）。
- **A5** カタログとディスパッチの整合テストを追加する。CamelCase フォールバックを `commands/port_ext.rs` に移す（F10 手順 1-2）。
- **A6** `tests/common` を作り、`fn run` の 27 複製を消す（F17 手順 1）。

### 段階 B: 境界を引き直す（各 M）

- **B1** `App::restore` を導入し、src-web の 3 経路から呼ぶ（挙動不変）。そのうえで別コミットで、実行時設定の再適用とスナップショットの入れ子の解消を行う（不具合修正。F5）。
- **B2** `AttackRequest` / `execute_attack` を導入し、フィールド経由の受け渡しを消す（F3 手順 1-3、挙動不変）。
- **B3** `let msg = if hit {…}` を「適用 → メッセージ」に分ける。`apply_damage` / `settle_*` を抽出する（F1 手順 2、挙動不変）。
- **B4** `pending_*` 7 個を `Option<EngineModal>` にまとめる。`landing_*` を `ActionMode` に入れる（F2 手順 2、挙動不変）。
- **B5** `Vfs` を切り出し、続けて `ScriptRuntime` の診断系フィールドを移す（F6 手順 1-2、挙動不変）。
- **B6** 誤配置の関数を `rules/` へ移し、`scene` の `impl App` を自由関数にする（F8、挙動不変）。
- **B7** `Effective<T>` を導入し、`UnitQuery::by_handle` を作る（F4 手順 1-2、挙動不変）。

### 段階 C: 挙動差を原典と突き合わせて解消する（各 M、原典の確認を先に）

- **C1** F1 手順 3: `.max(0)` の有無、`.eve Attack` の撃破処理、かばうの報酬の差を VB5 `Unit.cls` と照合し、意図を `StrikeKind` で明示するか修正する。
- **C2** F4 手順 3-4: 位置検索を `uid_at` にする（盤外のユニットを除外）。AI の移動力・移動不能を `unit_move_range_from` に揃える。
- **C3** F3 手順 4: AI の目標予測と本体の目標探索を統一する（素の武器か実効武器か）。
- **C4** F9 手順 2-3: 目標ハイライトとステータスパネルの地形を core のビューモデルに切り替える（表示だけが変わる）。
- **C5** F11: フェイズループを 1 本にする（`advance_phase` → 同期モードは runner を一気に回す）。

### 段階 D: 長期（L）

- **D1** `ScriptRuntime` の永続化フィールドを `flatten` で移し、`CallFrame` で 2 本のスタックを統合し、`ScriptContext` からステートメントの複製をなくす（F6。セーブ形式の方針を確認してから）。
- **D2** 評価器のホストを `&mut dyn EvalHost` にし、`Cell` / `thread_local` / 文字列への埋め込みをなくす。`Random` を乱数に切り替えるかどうかは別判断として、オラクルと一緒に更新する（F7）。
- **D3** `FLOW_REDESIGN` Phase 2 の残りと Phase 3（`WaitKind` への統一）を進める。F2 の `EngineModal` を `WaitKind` の 1 種として取り込む。
- **D4** `RENDER_REDESIGN` を現状に合わせて書き直したうえで、`FrameView` から `RenderFrame` へ移す（F9）。

**優先順位の根拠**: 段階 A は 1 PR あたり 1 日以内で、以後の作業の足場になる（特に A3 と A4 は F1 と F2 の本体の前提）。B1 は利用者に見える不具合（ロード後に演出と武器選択窓が消える、セーブが肥大する）を伴うので、B の中でも先に行う。B2 と B3 は戦闘コードを触る全員の読解コストを下げるので、C1〜C3 より前に置く。

---

## 4. 検討したが問題なしと判断したもの

- **座標境界 `event_runtime::coord`**: スクリプトの 1 始まりと盤面の 0 始まりの変換が 1 か所に集約され、§7 の表どおりに使い分けられている。
- **`eval.rs` 本体**: 原典の `EvalExpr` / `EvalTerm` に沿った構造で、C# オラクルとの突き合わせもある。問題は周辺（F7）で、評価器そのものではない。
- **`commands::Cmd` と `Cmd::long` / `Cmd::double`**: 原典の `GetArgAsLong` / `GetArgAsDouble` との対応が明快。
- **`GameDatabase` の位置索引**: 座標の書き込みは `db.rs` の中（`move_unit` / `set_off_map`）だけで、`app` と `event_runtime` から `.x =` / `.y =` / `.off_map =` を直接書く箇所は 0 件（生成前のローカル値を除く）。`UnitList` で追加と削除を API に限定できている。`DerefMut` があるので型で強制されているわけではないが、現状は守られている。
- **`FlowCont` / `event_queue`**: 原典の「`HandleEvent` の次の行」と `EventQue` を明示的な継続とキューにした設計で、方向は正しい（残っている作業は F13 だけ）。
- **シナリオの取り込み**: src-web (`archive.rs:31-41`)、verify-archive、テストが `src_core::archive` / `scenario::load_scenario` を共有している。
- **`scene/*` のジオメトリ共有**: `reaction_choice_at` などを描画とクリック判定の両方が使い、座標源が 1 つになっている（ビューモデルの `impl App` の位置だけが F8 の対象）。
- **`movement.rs`**: 純粋関数で、テストが厚い（重複は AI 側のコピーだけ。F4）。
- **ブロック構造の実行時走査** (`blocks.rs`): `If` / `Do` / `For` の対応を毎回走査するのは原典 `CmdData` と同型で、性能上の問題も報告されていない。
- **`data` / `db` / `necessary_skill` / `pilot_instance` の依存**: 機械的な走査で循環に見えたのは doc リンク (`data/necessary.rs:2`) だけで、実際のコードには循環が無い。
- **`#![forbid(unsafe_code)]`、`std::fs` 不使用、スレッド不使用**の制約は守られている（`thread_local` は単一スレッドでの再入対策として使われている。F7 参照）。
- **`app ⇄ event_runtime` の循環そのもの**: 単一クレートの中で、インタプリタのホストとドメインが相互に呼ぶのは本質的。依存性逆転で切る価値は低いという前回の判断に同意する。問題は循環ではなく、境界面の太さ（F6 のアクセサ 79 個）。

---

## 付録 A: 計測値（HEAD `11f5f81`）

| 項目 | 値 |
|---|---|
| `App` のフィールド / うち `serde(skip)` | 85 / 40 |
| `impl App` を含むファイル | 21 |
| `App` の `pub fn` / src-core の外から使われないもの | 151 / 79 |
| `app/` のファイル間の呼び出し辺 | 87（272 本中） |
| 100 行超の関数（src-core / src-web） | 37 / 16 |
| `unit_instances[..]` 添字アクセス（app + event_runtime） | 392 |
| `.unit_instances` への参照（app + event_runtime + scene） | 607 |
| `matches_unit_handle(u, ..)` による検索 | 88 |
| `unit_by_name(` / `effective_combat_data(` | 約 85 / 24 |
| 統合テストのファイル / `fn run` の複製 | 52 / 27 |

## 付録 B: プローブ（リポジトリ外のスクラッチクレート、`src-core` を path 依存で使用）

実行環境: `nix develop` の rustc 1.95.0、ホストターゲット。プローブのソースはスクラッチ領域にだけ置いた（リポジトリには加えていない）。

**1. スナップショットの入れ子による肥大**（F5）

`App::new()` から `set_stage_state(Sortie); begin_battle()` を 8 回繰り返し、`__restart_save` の長さと `to_save_json()` の長さを測った。

| 回 | `__restart_save` | セーブ JSON |
|---|---|---|
| 0 | 8,750 B | 18,681 B |
| 1 | 18,681 B | 30,903 B |
| 2 | 30,903 B | 47,668 B |
| 3 | 47,668 B | 73,480 B |
| 4 | 73,480 B | 117,347 B |
| 5 | 117,347 B | 197,285 B |
| 6 | 197,285 B | 349,326 B |
| 7 | 349,326 B | 645,534 B |

各回の `__restart_save` は、前の回のセーブ JSON と同じ大きさになっている。つまりスナップショットは、前のスナップショットを含む状態全体を保存している。

**2. ロード後の実行時設定**（F5）

`App::new()` → `set_animate_ai(true)` / `set_animate_battle(true)` → `to_save_json` → `from_save_json` の結果、`weapon_window()` は `true` から `false` になった。`animate_ai` / `animate_battle` も同じく `#[serde(skip)]` の `bool` なので `false` に戻る（コードで確認済、プローブでは未計測）。

**3. `Random` の再現性**（F7）

| スクリプト | 結果 |
|---|---|
| `Set r 0` / `Set a Random(1000)` / `Set b Random(1000)` / `Set c Random(1000)` | 768 / 37 / 216 |
| `Set a 0` / `Set b 0` / `Set a Random(1000)` / `Set b Random(1000)` | **37 / 37** |

最初のスクリプトで値が変わるのは、`Set` のたびに変数が 1 つ増えて状態ハッシュの入力が変わるため。変数を先に定義して状態が変わらないようにすると、同じ値が続く。
