//! 盤面・ユニット・ステージに作用する `.eve` コマンドのテスト。
//!
//! 統合テストは話題ごとに 1 つのバイナリへまとめている (リンクの回数を減らすため)。

#[path = "../common/mod.rs"]
mod common;

mod audio_commands;
mod battle_anim_lib;
mod damage_heal;
mod intermission;
mod item_equip;
mod map_attack;
mod map_command;
mod misc_commands;
mod necessary_skill_gate;
mod script_coordinates;
mod sort_command;
mod stage_progression;
mod status_morale;
mod unit_lifecycle;
mod unit_placement;
mod vfs_commands;
