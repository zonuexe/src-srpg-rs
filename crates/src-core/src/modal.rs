//! モーダル進行制御の型付きビュー / Typed view of script-blocking modal state.
//!
//! 元来 `App` は `pending_dialog: Option<PendingDialog>` と
//! `pending_timer: Option<f64>` を独立した 2 つの Option として保持しており、
//! 「両方立っている時の振る舞い」「片方だけのときの再開タイミング」が
//! `tick()` / `respond_dialog()` / `event_runtime::resume()` の各所に
//! 暗黙に散らばっていた。
//!
//! 本モジュールはストレージは変えず、(エンジンのサブメニュー, `pending_dialog`,
//! `pending_timer`) の組み合わせを `ModalGate` 1 つの enum で型化し、不変条件
//! (誰が誰をブロックするか、tick がいつ resume を呼ぶか) を 1 箇所に集約する。
//!
//! 新たなモーダル種を追加する場合は `ModalGate` に variant を増やすこと
//! で `App::modal_gate()` の caller (tick / respond_dialog / render /
//! test_harness::snapshot) で漏れが compile error になる。配線不足の
//! 早期検出に使う。

use crate::dialog::PendingDialog;

/// スクリプト進行を阻害している「ゲート」。`App::modal_gate()` で取得する。
///
/// 不変条件:
/// - `Open` は dialog/timer 両方 `None` の時のみ。
/// - `Dialog(_)` は dialog 有り / timer 無し。
/// - `Timer(_)` は dialog 無し / timer 有り。
/// - `DialogOverTimer { .. }` は両方有り。dialog が先に応答され
///   `Timer(_)` に降格し、timer が満了したら `Open` に遷移する。
/// - `Engine(_)` はエンジン自身のサブメニュー (精神・反撃手段・武器選択など) が
///   開いている。スクリプトの対話・タイマより先に応答を受ける。
/// - `pending_audio` はスクリプトをブロックしない出力キューなのでここには含めない。
#[derive(Debug, Clone, PartialEq)]
pub enum ModalGate {
    /// エンジンのサブメニューの選択待ち。
    Engine(EngineModalKind),
    /// スクリプト実行可。
    Open,
    /// 対話 UI 応答待ち (タイマ無し)。
    Dialog(PendingDialog),
    /// タイマ消費待ち (対話無し)。秒数 > 0。
    Timer(f64),
    /// 対話 UI + タイマが同時に立っている。応答後に Timer のみ残る。
    DialogOverTimer { dialog: PendingDialog, timer: f64 },
}

impl ModalGate {
    /// スクリプトが現在ブロックされているか。`Open` 以外で `true`。
    pub fn is_blocked(&self) -> bool {
        !matches!(self, Self::Open)
    }

    /// このゲート種別の短い文字列ラベル (debug / snapshot 用)。
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Engine(_) => "Engine",
            Self::Dialog(_) => "Dialog",
            Self::Timer(_) => "Timer",
            Self::DialogOverTimer { .. } => "DialogOverTimer",
        }
    }

    /// 「ユーザの dialog 応答を待っている」か (timer のみではない)。
    /// `respond_dialog` / `respond_dialog_text` が意味を持つ条件。
    pub fn awaits_dialog_response(&self) -> bool {
        matches!(
            self,
            Self::Engine(_) | Self::Dialog(_) | Self::DialogOverTimer { .. }
        )
    }

    /// 「tick で timer を減らすべき」か。
    pub fn awaits_timer_tick(&self) -> bool {
        matches!(self, Self::Timer(_) | Self::DialogOverTimer { .. })
    }
}

/// `(engine, dialog, timer)` から `ModalGate` を組み立てる純粋関数。
///
/// `App::modal_gate()` 経由で使う。ストレージを直接読まないので、テストや
/// 別経路から直接渡しても使える。
pub fn classify(
    engine: Option<EngineModalKind>,
    dialog: Option<&PendingDialog>,
    timer: Option<f64>,
) -> ModalGate {
    if let Some(kind) = engine {
        return ModalGate::Engine(kind);
    }
    match (dialog, timer) {
        (None, None) => ModalGate::Open,
        (Some(d), None) => ModalGate::Dialog(d.clone()),
        (None, Some(t)) => ModalGate::Timer(t),
        (Some(d), Some(t)) => ModalGate::DialogOverTimer {
            dialog: d.clone(),
            timer: t,
        },
    }
}

/// ゲームの進行 (AI ランナーの次の 1 体など) がいま待っているもの
/// ([`crate::App::wait_kind`])。先に挙げたものほど優先して報告する。
///
/// スクリプトを止めるのは `Modal` だけで、演出 (`MoveAnim` / `BattleAnim`) は
/// 表示の待ちにすぎない (スクリプトは演出と並んで進む)。
#[derive(Debug, Clone, PartialEq)]
pub enum WaitKind {
    /// 何も待っていない。
    None,
    /// 対話・タイマ・エンジンのサブメニュー。
    Modal(ModalGate),
    /// 移動のスライド演出。
    MoveAnim,
    /// 戦闘演出 (移動演出が終わってから進む)。
    BattleAnim,
}

impl WaitKind {
    pub fn is_waiting(&self) -> bool {
        !matches!(self, Self::None)
    }
}

/// エンジン自身が出すサブメニューの種類 。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineModalKind {
    /// 精神コマンド
    Spirit,
    /// 変形先
    Transform,
    /// アビリティ一覧
    Ability,
    /// 発進
    Launch,
    /// マップ兵器一覧
    MapWeapon,
    /// 反撃手段 (反撃 / 回避 / 防御)
    Reaction,
    /// 武器選択窓
    WeaponSelect,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::PendingDialog;

    fn talk() -> PendingDialog {
        PendingDialog::Talk {
            speaker: "A".into(),
            body: "B".into(),
        }
    }

    #[test]
    fn classify_covers_four_states() {
        assert_eq!(classify(None, None, None), ModalGate::Open);
        assert!(matches!(
            classify(None, Some(&talk()), None),
            ModalGate::Dialog(_)
        ));
        assert!(matches!(
            classify(None, None, Some(0.5)),
            ModalGate::Timer(_)
        ));
        assert!(matches!(
            classify(None, Some(&talk()), Some(0.5)),
            ModalGate::DialogOverTimer { .. }
        ));
        assert_eq!(
            classify(Some(EngineModalKind::Spirit), Some(&talk()), None),
            ModalGate::Engine(EngineModalKind::Spirit)
        );
    }

    #[test]
    fn predicates_match_state() {
        let g = ModalGate::Open;
        assert!(!g.is_blocked());
        assert!(!g.awaits_dialog_response());
        assert!(!g.awaits_timer_tick());

        let g = ModalGate::Dialog(talk());
        assert!(g.is_blocked());
        assert!(g.awaits_dialog_response());
        assert!(!g.awaits_timer_tick());

        let g = ModalGate::Timer(1.0);
        assert!(g.is_blocked());
        assert!(!g.awaits_dialog_response());
        assert!(g.awaits_timer_tick());

        let g = ModalGate::DialogOverTimer {
            dialog: talk(),
            timer: 1.0,
        };
        assert!(g.is_blocked());
        assert!(g.awaits_dialog_response());
        assert!(g.awaits_timer_tick());
    }
}
