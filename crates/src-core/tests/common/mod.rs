//! 統合テストの共通ヘルパ。各テストバイナリの `main.rs` が `#[path]` で読み込む。

use src_core::data::event;
use src_core::{event_runtime, App};

/// `.eve` ソースを新しい App で最後まで実行して返す。
pub fn run(src: &str) -> App {
    let mut app = App::new();
    let stmts = event::parse(src).expect("parse");
    event_runtime::execute(&mut app, &stmts).expect("execute");
    app
}
