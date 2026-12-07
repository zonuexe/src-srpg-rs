//! 進行フローの明示的継続 (continuation)。
//!
//! VB5 原典 (`SRC_20121125/SRC.bas`) では `StartScenario` / `StartTurn` が
//! 線形手続きで、「`HandleEvent "スタート"` から戻ったら次は `StartTurn "味方"`」
//! のように **「次にやること」は VB5 のコールスタックが暗黙に保持** していた。
//! 非ブロッキング化した本実装ではスクリプトが suspend/resume するため、その
//! 継続情報を serde 可能なデータ ([`FlowCont`]) として `App::flow` スタックに
//! 明示的に積む。
//!
//! 動作規則 (docs/FLOW_REDESIGN.md §2.2):
//!
//! 1. イベントを起動する側は、起動前に「完了後にやること」を `App::flow` に
//!    push する。
//! 2. スクリプトが **完了** したら (インライン完了でも suspend 後の resume
//!    完了でも) `event_runtime::run_loop` が `App::on_script_completed()` を
//!    呼び、idle な間 `flow` を pop して継続を実行する。
//! 3. 継続の実行がさらにイベントを起動して suspend したら、そこで drain は
//!    止まり、次の完了時に再開する。
//!
//! これにより「スクリプトがインラインで完了したか suspend したか」を呼び出し
//! 側が区別する必要がなくなる (旧 `start_battle_phase_after_inline_load` の
//! 廃止理由)。

/// スクリプト完了後に実行する継続 1 件。
///
/// 1 バリアント = VB5 原典の「`HandleEvent` 呼び出し直後のコード」に相当する。
/// `App::flow: Vec<FlowCont>` にスタックとして積まれ、
/// `App::on_script_completed()` が idle 時に pop して実行する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FlowCont {
    /// `スタート` / `Start` イベント完了後: 味方フェイズを開始する。
    /// 原典 `StartScenario` 末尾の `StartTurn "味方"` に相当
    /// (SRC.bas L1262)。`begin_battle` が `スタート` 発火前に push する。
    AfterStartEvent,
    /// インターミッションのサブコマンド `.eve` 完了後: メニュー
    /// (`Scene::Intermission`) へ復帰する。
    ReturnToIntermissionMenu,
    /// `Continue` チェインのステージファイル実行完了後:
    ///
    /// - `次ステージ` が再予約されていれば何もしない (ループバック)。
    /// - ステージファイルが `スタート` ラベルを **通過実行** していれば
    ///   (`App::start_passed_pcs` のファイル範囲判定)、`スタート` を再発火せずに Battle へ入る
    ///   (再発火すると敵が二重配置される)。
    /// - 通過していなければ通常経路 (auto_progress → `begin_battle` が
    ///   ファイルスコープで `スタート` を発火) に任せる。
    AfterStageFileRun,
    /// `Continue <file>` (非インターミッション) によるシナリオ終了後:
    /// `次ステージ` の予約を消費して次ステージを起動する
    /// (`advance_to_next_stage`)。原典の `IsScenarioFinished` →
    /// `StartScenario(次ステージ)` 相当。`Continue` コマンドが flow を
    /// 一括差し替え (旧ステージの継続を破棄) した上で積む。
    LoadNextStage,
    /// `全滅 敵` / `全滅 中立` イベント完了後: 敵対勢力が全滅したまま Battle なら
    /// 勝利にする (`game_clear`)。ハンドラが勝利演出・`Continue` などで進行を
    /// 解決していればこの時点で Battle ではない (`Continue` なら継続ごと破棄される)
    /// ので何もしない。原典は勝利を全面的にシナリオに任せるが、本移植は空の
    /// ハンドラで詰まないよう組込みの勝利を補う (実機報告: 東方夢想伝01)。
    AfterAnnihilationEvent,
    /// 敵/中立/ＮＰＣ フェイズの AI を 1 歩進める (原典 `StartTurn` の CPU ループの 1 周)。
    /// 1 歩 = 次のユニットを 1 体動かして勝敗を確かめるか、キューが空なら次フェイズへ。
    /// 歩みの中の割込みイベントはその場で実行する。歩みが積んだ継続を先に済ませるよう、
    /// ランナーが続く限り歩みの前の位置に積み直す。逐次演出では `tick` が「間」を数えて
    /// から消化する。
    ResumeAiPhase,
    /// 勝利イベント (`クリア` / `Victory` / `勝利` / `Ending` / `エンディング`) 完了後:
    /// まだ勝利のまま (ハンドラが `Continue` などで進行を解決しなかった) なら、
    /// クリック / Enter で先へ進む組込みの待ちに入る。`Continue` なら継続ごと破棄される。
    AfterVictoryEvent,
    /// 敗北イベント (`GameOver` / `ゲームオーバー` / `GameOver.eve` の `プロローグ`)
    /// 完了後: まだ敗北のままで再ロードも要求されていなければ、コンティニュー /
    /// タイトルを選ぶ組込みの待ちに入る (原典はここで `TerminateSRC`)。
    AfterDefeatEvent,
}
