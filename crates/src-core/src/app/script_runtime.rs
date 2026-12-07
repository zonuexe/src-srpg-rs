//! `.eve` スクリプト実行器の状態。`App` が `#[serde(flatten)]` で持つので、セーブ
//! データの形 (各フィールドが最上位に並ぶ) は切り出す前と変わらない。
//!
//! 実行器 (`event_runtime`) は `App` のアクセサ越しにここを読み書きする。表示・入力の
//! 待ち (`pending_timer` / `talk_pages` / `hotpoints` 等) はここに含めない。

/// スクリプト実行器の状態 (変数・実行位置・呼び出しスタック・継続・イベントキュー・診断)。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct ScriptRuntime {
    /// 実行中のユーザ定義関数のネスト段数。
    #[serde(skip)]
    pub(super) user_func_depth: u32,
    /// ユーザ定義関数のネスト全体で共有するステップ予算の消費量。最外段の開始時に 0 へ戻す。
    #[serde(skip)]
    pub(super) user_func_steps: usize,
    /// `.eve` の `Set` / `Local` で代入されたシナリオ変数。
    /// 元 SRC では `Event.bas::SetVariable` 等で扱う動的シンボル表。
    pub(super) script_vars: std::collections::BTreeMap<String, String>,
    /// 中断可能な実行コンテキスト。`Talk` / `Confirm` などで一時停止して
    /// `pending_dialog` を表示し、ユーザ応答後に `event_runtime::resume` で再開する。
    /// モーダル中のセーブを許容するため save/load 経路でも保存・復元する。
    #[serde(default)]
    pub(super) script_ctx: Option<crate::event_runtime::ScriptContext>,
    /// `For` / `ForEach` ループのフレームスタック（ネスト対応）。
    #[serde(default)]
    pub(super) script_for_stack: Vec<crate::event_runtime::LoopFrame>,
    /// `Call` のコールフレーム (戻り先・呼び出し元の引数・`Local` の退避)。
    #[serde(default)]
    pub(super) script_call_frames: Vec<crate::event_runtime::CallFrame>,
    /// 旧形式のセーブのコールスタック (`(戻り先, [upvar_level, upvar_base_argnum,
    /// ArgNum, Args..])`)。読むだけで書かず、ロード時に `script_call_frames` へ移す。
    #[serde(default, skip_serializing)]
    pub(super) script_call_stack: Vec<(usize, Vec<String>)>,
    /// 旧形式のセーブの `Local` 退避 (`script_call_stack` と同じ深さ)。同上。
    #[serde(default, skip_serializing)]
    pub(super) script_sublocal_stack: Vec<Vec<(String, Option<String>)>>,
    /// 現フレームで `UpVar` を呼び出した回数。`Call` 時に 0 へリセット、
    /// `Return` 時に呼び出し元の値へ復元する。
    #[serde(default)]
    pub(super) upvar_level: usize,
    /// 現フレームで最初の `UpVar` を呼ぶ直前の ArgNum。`UpVar` を複数回
    /// 呼び出す際に何段目の祖先の引数を追加するか判断するために使う。
    #[serde(default)]
    pub(super) upvar_base_argnum: usize,
    /// `Case` の値のうち、評価しても自分自身になったため文字列として固定したもの
    /// (原典 `ExecSwitchCmd` の `SetArgsType j, StringType`。以後は再評価しない)。
    /// キーは (文の並びの識別, pc, 引数位置)。原典もセーブには持たない。
    #[serde(skip)]
    pub(super) case_literal_args: std::collections::HashSet<(usize, usize, usize)>,
    /// 直近の `.eve` スクリプト実行エラー (デバッグ用)。`run_loop` が
    /// Err を返したときに `L<行>: <メッセージ>` 形式で記録する。
    #[serde(skip)]
    pub(super) last_script_error: Option<String>,
    /// `Return <value>` で返された直近の値。
    /// `Call(<label>)` 形式の条件式評価（`evaluate_command_condition`）で
    /// サブルーチンが返す値を受け取るために使用する。
    /// スクリプト実行中にのみ意味を持つ一時値なので save/load しない。
    #[serde(skip)]
    pub(super) last_return_value: String,
    /// `Unit <name> <rank>` の短い形式で生成した「カレントユニット」の `uid`。
    /// SRC の `Event.SelectedUnitForEvent` 相当。後続の `Ride <pilot>`
    /// (unit 省略形) はこの uid のユニットに搭乗員を載せる。空文字は未設定。
    #[serde(default)]
    pub(super) selected_unit_for_event: String,
    /// スクリプト完了後に実行する継続のスタック (docs/FLOW_REDESIGN.md §2.2)。
    /// イベントを起動する側が「完了後にやること」を push し、
    /// `event_runtime::run_loop` がスクリプト完了 (インライン完了 / resume 後の
    /// 完了 / エラー終了) を検知すると [`Self::on_script_completed`] が idle な間
    /// pop して実行する。suspend 中のセーブを生き残る (`serde(default)`)。
    #[serde(default)]
    pub(super) flow: Vec<crate::flow::FlowCont>,
    /// [`Self::on_script_completed`] の再入ガード。継続の実行中に起動した
    /// スクリプトがインライン完了したとき、内側の完了通知では drain せず
    /// 外側のループに続きを任せる (再帰防止)。
    #[serde(skip)]
    pub(super) flow_draining: bool,
    /// 継続の消化がこれより下 (先に積まれた継続) を pop しない床。AI の 1 歩の間だけ
    /// 歩みの前の長さを置き、歩みの中の割込みイベントをその場で消化させつつ、
    /// AI フェイズの後に続く継続には手を付けさせない (`App::resume_ai_phase`)。
    #[serde(skip)]
    pub(super) flow_floor: usize,
    /// 割込みイベントのキュー (原典 `Event.bas::EventQue` 相当)。
    /// スクリプト実行中に発生した自動発火イベント (`破壊` / `全滅` / `損傷率`
    /// 等) はここに積まれ、現在のスクリプト完了後に
    /// [`Self::on_script_completed`] が FIFO で実行する。実行中でなければ
    /// 投函と同時に実行される。
    ///
    /// 各要素は `(ラベル名, 発火スコープ)`。スコープが `Some(file)` なら当該
    /// ファイル内のラベルとして発火し (`ターン` / `破壊` / `全滅` 等の章ローカル
    /// イベント)、`None` なら global 解決する (`GameOver` 等のシステムイベント)。
    /// 全 22 章を 1 ライブラリに同時ロードする本実装では、章ローカルイベントを
    /// global 解決すると同名ラベル (各章の `ターン 1 敵` 等) が別章へ漏れて
    /// 「話が飛ぶ」ため、現ステージファイルにスコープする。
    #[serde(default)]
    pub(super) event_queue: std::collections::VecDeque<(String, Option<String>)>,
    /// スクリプト実行ループ (`event_runtime::run_loop`) のネスト深さ。
    /// 0 でないあいだは「スクリプト実行中」であり、完了通知 (drain) は
    /// 最外殻の run_loop が完了したときだけ行う。実行中の ctx はローカル変数
    /// なので `script_ctx.is_none()` では実行中を判別できないことに注意。
    #[serde(skip)]
    pub(super) script_depth: usize,
    /// 直近のステージ実行が **通過** した `スタート` / `Start` ラベル行の PC 一覧
    /// (= スタートイベントの中身がインライン実行された事実の記録)。
    /// `advance_to_next_stage` / `start_scenario` が実行前にクリアし、
    /// event_runtime がラベル行通過時に積む。`FlowCont::AfterStageFileRun` が
    /// 「現ステージファイルの `スタート` を既に実行したか」を**ファイルの
    /// PC 範囲**で判定する (旧実装の「中断せず完了したら実行済みとみなす」
    /// 推定の置き換え)。bool でなく PC で持つのは、ロード時に lib .eve の
    /// top-level 実行が他ファイルの `スタート` を通過しても混同しないため。
    #[serde(default)]
    pub(super) start_passed_pcs: Vec<usize>,
    /// `KeyState()` 関数の呼び出し回数。`run_loop` の開始時にリセットされ、
    /// Do While (KeyState()=0) ループが STEP_LIMIT まで走り続けるのを防ぐ。
    /// 一定回数を超えると `KeyState()` は「押された」を返してループを脱出させる。
    #[serde(skip)]
    pub(super) keystate_call_count: usize,
    /// 直近に実行した .eve 文の pc (script_library インデックス)。診断用 transient。
    /// `run_loop_inner` が各文の実行前に更新する。対話 (Ask/Menu) が中断したとき
    /// `current_exec_pc()` でその発生元 pc を取得し、`script_library().labels` の逆引きで
    /// 発生元ラベルを特定できる (動的構築されたメニューの源を追う triage 用)。
    #[serde(skip)]
    pub(super) exec_pc: usize,
    /// 現在実行中の自動発火イベントラベルの pc (`trigger_label*` で起動したもの)。
    /// 引数無し `ClearEvent` が「いま実行中のイベントラベルを消す」(SRC
    /// `Event.CurrentLabel` 相当) ために使う。trigger 時に設定し、最外殻 run_loop の
    /// **完了時**にクリア (Talk 中断→resume を跨いで保持)。非イベント実行中は None
    /// なので、その場合の引数無し ClearEvent は no-op (SRC 準拠)。transient。
    #[serde(skip)]
    pub(super) current_event_label_pc: Option<usize>,
}

impl ScriptRuntime {
    /// 旧形式のセーブ (コールスタックと `Local` 退避が別の 2 本) を
    /// `script_call_frames` に移す。新形式のセーブでは何もしない。
    pub(super) fn migrate_legacy_call_stack(&mut self) {
        if self.script_call_stack.is_empty() {
            return;
        }
        let mut sublocals = std::mem::take(&mut self.script_sublocal_stack).into_iter();
        self.script_call_frames = std::mem::take(&mut self.script_call_stack)
            .into_iter()
            .map(|(ret, saved)| {
                crate::event_runtime::CallFrame::from_legacy(
                    ret,
                    &saved,
                    sublocals.next().unwrap_or_default(),
                )
            })
            .collect();
    }
}
