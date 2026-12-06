//! 戦闘演出 (弾道・着弾・ダメージ数字) と戦闘会話窓の表示リスト。
//!
//! 演出の進み具合は [`BattleAnim::progress`] だけで決まるので、同じ状態からは同じ
//! 図形列ができる。効果画像 (SRC_BA のフレーム) が読めたかどうかは描画側しか知らない
//! ため、[`Prim::Sprite`] の `fallback` に幾何学的なフラッシュを入れておく。

use crate::battle_anim::{AttackKind, BattleAnim};
use crate::db::GameDatabase;
use crate::render::{Align, Area, Baseline, Layer, Prim, RenderFrame};
use crate::scene::dialog::{window_area, window_prims, PAD};
use crate::scene::map_view::{map_to_pixel_center, TILE_SIZE};
use crate::scene::widgets::{combatant_hud, font, resolve_combatant_hud, text_at};
use crate::util::text::wrap_columns;

/// 演出種別ごとの基調色。
fn kind_color(kind: AttackKind) -> &'static str {
    match kind {
        AttackKind::Beam => "rgb(120,220,255)",
        AttackKind::Shoot => "rgb(255,220,120)",
        AttackKind::Melee => "rgb(255,255,255)",
        AttackKind::Generic => "rgb(255,200,200)",
    }
}

/// 着弾の効果画像の名前の頭と枚数。
fn impact_frames(kind: AttackKind) -> (&'static str, usize) {
    match kind {
        AttackKind::Beam => ("effect_burn(lightblue)", 11),
        AttackKind::Shoot => ("effect_burn(red)", 11),
        AttackKind::Melee => ("effect_flair", 8),
        AttackKind::Generic => ("effect_burn(white)", 11),
    }
}

fn faded(alpha: f64, prims: Vec<Prim>) -> Prim {
    Prim::Alpha {
        alpha: alpha.clamp(0.0, 1.0),
        prims,
    }
}

/// 影付きの中央寄せの文字 (ダメージ数字・MISS)。影は `shadow_alpha` 倍の濃さで
/// `offset` px 右下にずらす。
fn shadowed_text(
    (x, y): (f64, f64),
    text: &str,
    size_px: u32,
    color: &'static str,
    alpha: f64,
    (shadow_alpha, offset): (f64, f64),
) -> Vec<Prim> {
    let t = |x, y, color| {
        text_at(
            x,
            y,
            text,
            font(size_px, true),
            color,
            Align::Center,
            Baseline::Middle,
        )
    };
    vec![
        faded(
            alpha * shadow_alpha,
            vec![t(x + offset, y + offset, "#000")],
        ),
        faded(alpha, vec![t(x, y, color)]),
    ]
}

/// 戦闘演出の表示リスト (`clear: None`、`Layer::BattleAnim`)。盤面の上に重ねる。
pub fn build_battle_effects_frame(anim: &BattleAnim, scroll: (u32, u32)) -> RenderFrame {
    let mut f = RenderFrame::default();
    f.extend(Layer::BattleAnim, battle_effects(anim, scroll));
    f
}

fn battle_effects(anim: &BattleAnim, scroll: (u32, u32)) -> Vec<Prim> {
    let ts = f64::from(TILE_SIZE);
    let center = |(tx, ty): (u32, u32)| map_to_pixel_center(i64::from(tx), i64::from(ty), scroll);
    let p = anim.progress();
    let (dcx, dcy) = center(anim.defender);
    let (acx, acy) = center(anim.attacker);
    let color = kind_color(anim.kind);
    let mut out = Vec::new();

    if !anim.hit {
        // ミス: "MISS" が上昇しながらフェード。
        let ny = dcy - ts * 0.3 - p * ts * 0.6;
        out.extend(shadowed_text(
            (dcx, ny),
            "MISS",
            18,
            "rgb(220,235,255)",
            1.0 - p,
            (0.7, 1.0),
        ));
        return out;
    }

    // 1) 弾道 / 斬撃: 攻撃側→防御側の線を前半で伸ばす (ビームは持続)。
    let travel = (p / 0.45).clamp(0.0, 1.0);
    let beam = anim.kind == AttackKind::Beam;
    if travel < 1.0 || beam {
        let end = if beam {
            (dcx, dcy)
        } else {
            (acx + (dcx - acx) * travel, acy + (dcy - acy) * travel)
        };
        let alpha = if beam { (1.0 - p) * 0.8 } else { 0.7 };
        let width = if anim.kind == AttackKind::Melee {
            2.0
        } else {
            4.0
        };
        out.push(faded(
            alpha,
            vec![Prim::Polyline {
                points: vec![(acx, acy), end],
                color,
                width,
            }],
        ));
    }

    // 2) 着弾: 効果画像のフレームを impact の進みに沿って 1 枚ずつ進める。読めなければ
    //    防御側に広がりながら消えるリングと白い芯。
    if p >= 0.25 {
        let impact = ((p - 0.25) / 0.75).clamp(0.0, 1.0);
        let (prefix, count) = impact_frames(anim.kind);
        let frame = ((impact * count as f64) as usize).min(count - 1) + 1;
        let size = ts * 1.8;
        // 終盤 (impact > 0.8) でフェードアウト。
        let fade = if impact > 0.8 {
            ((1.0 - impact) / 0.2).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let ring = ((p - 0.3) / 0.7).clamp(0.0, 1.0);
        let radius = ts * (0.25 + ring * 0.55);
        out.push(Prim::Sprite {
            key: format!("{prefix}{frame:02}"),
            rect: Area::new(dcx - size / 2.0, dcy - size / 2.0, size, size),
            alpha: fade,
            fallback: vec![
                faded(
                    (1.0 - ring) * 0.85,
                    vec![Prim::FillCircle {
                        cx: dcx,
                        cy: dcy,
                        r: radius,
                        color,
                    }],
                ),
                faded(
                    (1.0 - ring) * 0.9,
                    vec![Prim::FillCircle {
                        cx: dcx,
                        cy: dcy,
                        r: radius * 0.4,
                        color: "#fff",
                    }],
                ),
            ],
        });
    }

    // 3) ダメージ数字: 着弾後に上昇しながらフェード。
    if p >= 0.3 && anim.damage > 0 {
        let rise = (p - 0.3) / 0.7;
        let ny = dcy - ts * 0.3 - rise * ts * 0.7;
        out.extend(shadowed_text(
            (dcx, ny),
            &anim.damage.to_string(),
            22,
            "rgb(255,90,70)",
            1.0 - rise,
            (0.8, 1.5),
        ));
    }

    // 4) 撃破表示。
    if anim.killed && p >= 0.45 {
        let ka = ((p - 0.45) / 0.55).clamp(0.0, 1.0);
        let alpha = 1.0 - (ka - 0.5).abs() * 2.0;
        out.push(faded(
            alpha,
            vec![text_at(
                dcx,
                dcy - ts * 1.1,
                "撃破",
                font(16, true),
                "rgb(255,210,80)",
                Align::Center,
                Baseline::Middle,
            )],
        ));
    }
    out
}

/// 戦闘中に重ねる戦闘会話窓 (`clear: None`、`Layer::Message`)。対話ウィンドウと同じ窓に、
/// 上段は攻防 2 機の HUD (機体画像 + HP/EN)、下段は攻撃側の顔・名前・メッセージ。
/// 2 機とも盤面にいなければ (撃破されて取り除かれたなど) `None`。
pub fn build_combat_window_frame(
    db: &GameDatabase,
    anim: &BattleAnim,
    last_message: Option<&str>,
) -> Option<RenderFrame> {
    let atk = resolve_combatant_hud(db, anim.attacker);
    let def = resolve_combatant_hud(db, anim.defender);
    if atk.is_none() && def.is_none() {
        return None;
    }
    let cw = f64::from(crate::CANVAS_WIDTH);
    let win = window_area();
    let mut p = window_prims();

    // 上段: 攻防 2 機の HUD。
    let block_w = (cw - 12.0 - PAD * 3.0) / 2.0;
    let hud_top = win.y + PAD;
    if let Some(a) = &atk {
        p.extend(combatant_hud(6.0 + PAD, hud_top, block_w, a, false, true));
    }
    if let Some(d) = &def {
        p.extend(combatant_hud(
            6.0 + PAD * 2.0 + block_w,
            hud_top,
            block_w,
            d,
            false,
            true,
        ));
    }

    // 区切り線。
    let div_y = hud_top + 44.0;
    p.push(Prim::Polyline {
        points: vec![(6.0 + PAD, div_y + 0.5), (cw - 6.0 - PAD, div_y + 0.5)],
        color: "#4a5068",
        width: 1.0,
    });

    // 下段: 攻撃側の顔 + 名前 + メッセージ。
    let sy = div_y + PAD;
    let face_x = 6.0 + PAD;
    let face_size = ((win.y + win.h - PAD) - sy).clamp(48.0, 88.0);
    let face = Area::new(face_x, sy, face_size, face_size);
    p.push(Prim::StrokeRect {
        rect: face,
        color: "#a8b8d0",
        width: 1.0,
    });
    let text_x = face_x + face_size + PAD;
    let mut ty = sy;
    if let Some(a) = &atk {
        p.push(Prim::Image {
            keys: vec![a.face.clone()],
            rect: face,
            overlay: Vec::new(),
            fallback: Vec::new(),
        });
        if !a.name.is_empty() {
            p.push(text_at(
                text_x,
                ty,
                a.name.as_str(),
                font(15, true),
                "#ffffff",
                Align::Left,
                Baseline::Top,
            ));
            ty += 22.0;
        }
    }
    if let Some(msg) = last_message {
        for line in wrap_columns(msg, 46) {
            p.push(text_at(
                text_x,
                ty,
                line,
                font(14, false),
                "#e6e6f0",
                Align::Left,
                Baseline::Top,
            ));
            ty += 19.0;
            if ty > win.y + win.h - 18.0 {
                break;
            }
        }
    }

    let mut f = RenderFrame::default();
    f.extend(Layer::Message, p);
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(hit: bool, elapsed: f64) -> BattleAnim {
        BattleAnim {
            elapsed,
            total: 1.0,
            attacker: (1, 1),
            defender: (3, 1),
            hit,
            damage: 1200,
            killed: true,
            kind: AttackKind::Beam,
        }
    }

    fn texts(prims: &[Prim]) -> Vec<String> {
        let mut out = Vec::new();
        for p in prims {
            match p {
                Prim::Text { text, .. } => out.push(text.clone()),
                Prim::Alpha { prims, .. } => out.extend(texts(prims)),
                _ => {}
            }
        }
        out
    }

    /// 命中の終盤はダメージ数字と撃破、ミスは MISS だけを出す。
    #[test]
    fn effects_follow_hit_and_progress() {
        let hit = battle_effects(&anim(true, 0.6), (0, 0));
        let t = texts(&hit);
        assert!(t.contains(&"1200".to_string()));
        assert!(t.contains(&"撃破".to_string()));
        assert!(hit.iter().any(|p| matches!(p, Prim::Sprite { .. })));

        // 着弾前は弾道だけ。
        let early = battle_effects(&anim(true, 0.1), (0, 0));
        assert!(texts(&early).is_empty());
        assert!(!early.iter().any(|p| matches!(p, Prim::Sprite { .. })));

        let miss = battle_effects(&anim(false, 0.5), (0, 0));
        assert_eq!(texts(&miss), vec!["MISS", "MISS"]);
    }

    /// 演出は防御側のマスの中心に出る (スクロール込み)。
    #[test]
    fn impact_is_centered_on_the_defender() {
        let a = anim(true, 0.6);
        let scroll = (1, 0);
        let (cx, cy) = map_to_pixel_center(3, 1, scroll);
        let sprite = battle_effects(&a, scroll)
            .into_iter()
            .find_map(|p| match p {
                Prim::Sprite { rect, .. } => Some(rect),
                _ => None,
            })
            .unwrap();
        assert_eq!(sprite.x + sprite.w / 2.0, cx);
        assert_eq!(sprite.y + sprite.h / 2.0, cy);
    }
}
