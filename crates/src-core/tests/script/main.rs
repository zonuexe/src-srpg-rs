//! `.eve` の式・関数・制御構文のテスト。
//!
//! 統合テストは話題ごとに 1 つのバイナリへまとめている (リンクの回数を減らすため)。

#[path = "../common/mod.rs"]
mod common;

mod arithmetic;
mod call_return;
mod command_condition;
mod command_function_args;
mod conditions;
mod expression_functions;
mod expression_more;
mod function_lhs;
mod game_state_query;
mod info_function;
mod like_operator;
mod list_function;
mod loops;
mod math_function;
mod nested_function;
mod pilot_function;
mod scoped_label;
mod string_b_function;
mod string_function;
mod switch_case;
mod variable_function;
