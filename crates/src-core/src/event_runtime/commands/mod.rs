//! `.eve` コマンドの実行本体。`exec_command_pc` が変数展開した引数を [`Cmd`] に
//! まとめて [`dispatch`] に渡し、カテゴリ別のモジュールがコマンド名で振り分ける。
//! 各コマンドは 1 関数で、戻り値は次に実行する pc (ジャンプ先を含む)。
//! どのカテゴリにも無い名前は `None` を返し、`exec_command_pc` 側の
//! 本移植独自の書式 ([`port_ext`]) / ラベル呼び出し / 未登録警告へ進む。

use super::*;

/// カテゴリモジュールのコマンド表。コマンド名 (小文字) と実行関数の対応から、
/// 振り分けの `exec` と、名前の一覧 `NAMES` (カタログとの整合テスト用) を作る。
macro_rules! command_table {
    ($($($name:literal)|+ => $f:ident(app, c)),* $(,)?) => {
        #[cfg(test)]
        pub(super) const NAMES: &[&str] = &[$($($name),+),*];

        pub(super) fn exec(app: &mut App, c: &Cmd) -> Option<Result<usize, ScriptError>> {
            Some(match c.lname.as_str() {
                $($($name)|+ => $f(app, c),)*
                _ => return None,
            })
        }
    };
}

mod audio;
mod battle;
mod control;
mod dialog;
mod files;
mod graphics;
pub(super) mod port_ext;
mod stage;
mod unit_state;
mod units;
mod variables;

/// 1 コマンド分の実行コンテキスト。
#[derive(Clone, Copy)]
pub(super) struct Cmd<'a> {
    /// 小文字化したコマンド名 (振り分けキー)。
    pub lname: &'a String,
    /// ユーザ定義関数だけを解決した、変数展開前の引数。
    pub args: &'a Vec<String>,
    /// `args` と同じ並びの原文トークン (クォートを外していない)。式評価器に渡す。
    pub raw_args: &'a Vec<String>,
    /// 原典 `GetArgAsString` どおり評価済みの引数 (`eval::arg_as_string`)。
    pub xargs: &'a Vec<String>,
    pub line: usize,
    pub pc: usize,
    pub stmts: &'a [EventStatement],
    pub labels: &'a HashMap<String, usize>,
}

impl Cmd<'_> {
    /// 第 `i` 引数 (0 始まり) の整数値 (原典 `GetArgAsLong`: 文字列リテラルは 0、数値は偶数丸め、
    /// 項は評価した値を数値として読む。数値でなければ 0)。引数が無ければ `None`。
    pub fn long(&self, app: &mut App, i: usize) -> Option<i64> {
        let raw = self.raw_args.get(i)?;
        Some(match self.evaluated(i) {
            Some(v) => eval::evaluated_arg_as_long(raw, v),
            None => eval::arg_as_long(app, raw),
        })
    }

    /// 第 `i` 引数 (0 始まり) の実数値 (原典 `GetArgAsDouble`)。引数が無ければ `None`。
    pub fn double(&self, app: &mut App, i: usize) -> Option<f64> {
        let raw = self.raw_args.get(i)?;
        Some(match self.evaluated(i) {
            Some(v) => eval::evaluated_arg_as_double(raw, v),
            None => eval::arg_as_double(app, raw),
        })
    }

    /// `xargs[i]` が原文を評価した値ならそれを返す (原文のまま渡す位置なら `None`)。
    fn evaluated(&self, i: usize) -> Option<&str> {
        if evaluates_raw_args(self.lname) || raw_arg_position(self.lname, i) {
            return None;
        }
        self.xargs.get(i).map(String::as_str)
    }
}

/// `c.lname` のコマンドを実行する。該当コマンドが無ければ `None`。
pub(super) fn dispatch(app: &mut App, c: &Cmd) -> Option<Result<usize, ScriptError>> {
    control::exec(app, c)
        .or_else(|| variables::exec(app, c))
        .or_else(|| dialog::exec(app, c))
        .or_else(|| stage::exec(app, c))
        .or_else(|| units::exec(app, c))
        .or_else(|| unit_state::exec(app, c))
        .or_else(|| battle::exec(app, c))
        .or_else(|| graphics::exec(app, c))
        .or_else(|| audio::exec(app, c))
        .or_else(|| files::exec(app, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_catalog::{CommandKind, COMMAND_CATALOG};
    use std::collections::BTreeSet;

    fn dispatched_names() -> BTreeSet<String> {
        [
            audio::NAMES,
            battle::NAMES,
            control::NAMES,
            dialog::NAMES,
            files::NAMES,
            graphics::NAMES,
            stage::NAMES,
            unit_state::NAMES,
            units::NAMES,
            variables::NAMES,
        ]
        .concat()
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    fn reaches_handler(name: &str, dispatched: &BTreeSet<String>) -> bool {
        dispatched.contains(&name.to_lowercase()) || port_ext::NAMES.contains(&name)
    }

    /// カタログで実装済みとしたコマンド (別名を含む) は、どれかの振り分けに届く。
    #[test]
    fn implemented_catalog_entries_are_dispatched() {
        let dispatched = dispatched_names();
        let missing: Vec<&str> = COMMAND_CATALOG
            .iter()
            .filter(|s| s.kind == CommandKind::Implemented)
            .flat_map(|s| std::iter::once(s.name).chain(s.aliases.iter().copied()))
            .filter(|n| !reaches_handler(n, &dispatched))
            .collect();
        assert!(
            missing.is_empty(),
            "カタログ上は実装済みだが振り分けに無い: {missing:?}"
        );
    }

    /// 振り分けにあるコマンドは、カタログに実装済み (か制御フロー) として載っている。
    #[test]
    fn dispatched_commands_are_in_catalog() {
        let unlisted: Vec<String> = dispatched_names()
            .into_iter()
            .chain(port_ext::NAMES.iter().map(|n| n.to_string()))
            .filter(|n| !n.starts_with("__"))
            .filter(|n| {
                !matches!(
                    crate::command_catalog::lookup(n).map(|s| s.kind),
                    Some(CommandKind::Implemented | CommandKind::ControlFlow)
                )
            })
            .collect();
        assert!(
            unlisted.is_empty(),
            "振り分けにあるがカタログで実装済みでない: {unlisted:?}"
        );
    }
}
