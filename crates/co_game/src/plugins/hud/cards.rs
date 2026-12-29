//! The health and stealth card and the weapon card. Moved out of `hud.rs` unchanged at gate 7.1. Owner: CARDS7.
use super::*;
use std::fmt::Write as _;

/// Systems this file adds beside `weapon_card` and `health_stealth`, which keep their place in the chain of `HudPlugin`. CARDS7 registers here.
pub fn build(_app: &mut App) {}

/// Holster share of a switch before the weapon name changes (armory average);
/// only used until the name flips, then the real split is known.
pub const HOLSTER_SHARE: f32 = 0.45;

/// Nodes of both cards.
pub struct CardsUi {
    pub hp_card: Entity,
    pub hp_fill: Entity,
    pub hp_lost: Entity,
    pub hp_cap_tick: Entity,
    pub hp_text: Entity,
    pub hp_hit: Entity,
    pub seen_fill: Entity,
    pub noise_fill: Entity,
    pub alert_fill: Entity,
    pub posture: Entity,
    pub wpn_name: Entity,
    pub wpn_ammo: Entity,
    pub sw_fill: Entity,
    pub sw_split: Entity,
    pub sw_text: Entity,
    pub pips: Vec<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPhase {
    Ready,
    Holster,
    Draw,
}

/// Weapon switch phase + overall progress 0..1. The holster phase lasts while the
/// name in hand is still the old weapon (COMBAT swaps it at holster end).
pub fn switch_phase(from_name: &str, cur_name: &str, switching: f32, total: f32) -> (SwitchPhase, f32) {
    if switching <= 0.0 || total <= 0.0 {
        return (SwitchPhase::Ready, 1.0);
    }
    let p = (1.0 - switching / total).clamp(0.0, 1.0);
    if cur_name == from_name {
        (SwitchPhase::Holster, p)
    } else {
        (SwitchPhase::Draw, p)
    }
}

/// Switch display from COMBAT's `LoadoutView.switch_phase/switch_progress` (+ the
/// `WeaponSwitched.seconds` total): (phase, overall fill 0..1, holster/draw split 0..1).
/// None = COMBAT has not filled the phase yet (caller falls back to the name rule).
pub fn switch_view(phase: u8, phase_p: f32, switching: f32, total: f32) -> Option<(SwitchPhase, f32, Option<f32>)> {
    let p = phase_p.clamp(0.0, 1.0);
    match phase {
        0 if switching <= 0.0 => Some((SwitchPhase::Ready, 1.0, None)),
        0 => None,
        1 => {
            if total <= 0.0 {
                return Some((SwitchPhase::Holster, 0.5 * p, None));
            }
            let elapsed = (total - switching).max(0.0);
            let split = (p > 0.05).then(|| (elapsed / p / total).clamp(0.05, 0.95));
            Some((SwitchPhase::Holster, (elapsed / total).clamp(0.0, 1.0), split))
        }
        _ => {
            if total <= 0.0 {
                return Some((SwitchPhase::Draw, 0.5 + 0.5 * p, None));
            }
            let draw_s = switching / (1.0 - p).max(1e-3);
            let split = (p < 0.95).then(|| (1.0 - draw_s / total).clamp(0.05, 0.95));
            Some((SwitchPhase::Draw, (1.0 - switching / total).clamp(0.0, 1.0), split))
        }
    }
}

/// Ink-splatter vignette opacity from health fraction and pain.
pub fn vignette_alpha(hp_frac: f32, pain: f32) -> f32 {
    let h = (1.0 - hp_frac.clamp(0.0, 1.0) - 0.15).max(0.0) / 0.85;
    (h.powf(0.8) * 0.95 + pain.clamp(0.0, 1.0) * 0.25).clamp(0.0, 0.95)
}

/// A bar (outer ink frame + fill) inside `parent`; returns the fill entity.
fn bar(commands: &mut Commands, parent: Entity, w: f32, h: f32, ink: Color, fill: Color) -> (Entity, Entity) {
    let outer = commands
        .spawn((
            Node { width: Val::Px(w), height: Val::Px(h), border: UiRect::all(Val::Px(2.0)), ..default() },
            BorderColor(ink),
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.5)),
            ChildOf(parent),
        ))
        .id();
    let f = commands.spawn((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(fill), ChildOf(outer))).id();
    (outer, f)
}

fn row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }, ChildOf(parent)))
        .id()
}

pub fn spawn_cards(commands: &mut Commands, palette: &Palette, comic: &Handle<Font>, bang: &Handle<Font>) -> CardsUi {
    let (ink, paper) = (palette.ink, palette.paper);
    let card_bg = paper.with_alpha(0.95);
    let shadow = |o: f32| hard_shadow(ink, o);

    // Health + stealth card (bottom-left).
    let card = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(22.0),
                bottom: Val::Px(22.0),
                width: Val::Px(300.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor(ink),
            shadow(5.0),
            Transform::from_rotation(Quat::from_rotation_z(0.012)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let stealth_row = |commands: &mut Commands, label: &str, col: Color| {
        let r = row(commands, card);
        commands.spawn((Text::new(label), tfont(comic, 14.0), TextColor(ink), Node { width: Val::Px(58.0), ..default() }, ChildOf(r)));
        bar(commands, r, 200.0, 11.0, ink, col).1
    };
    let seen_fill = stealth_row(commands, "SEEN", palette.accents[1]);
    let noise_fill = stealth_row(commands, "NOISE", palette.accents[2]);
    let alert_fill = stealth_row(commands, "ALERT", palette.accents[0]);
    let hp_row = row(commands, card);
    commands.spawn((Text::new("HEALTH"), tfont(bang, 20.0), TextColor(ink), ChildOf(hp_row)));
    let hp_text = commands.spawn((Text::new("100"), tfont(bang, 22.0), TextColor(palette.accents[0]), TextShadow { offset: Vec2::splat(1.5), color: ink }, ChildOf(hp_row))).id();
    let hp_outer = commands
        .spawn((
            Node { width: Val::Px(272.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(3.0)), ..default() },
            BorderColor(ink),
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
            ChildOf(card),
        ))
        .id();
    let hp_fill = commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(palette.accents[0]), ChildOf(hp_outer))).id();
    let hp_lost = commands
        .spawn((
            Node { position_type: PositionType::Absolute, right: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgb(0.35, 0.33, 0.36)),
            ChildOf(hp_outer),
        ))
        .id();
    let hp_cap_tick = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Percent(100.0), top: Val::Px(-7.0), width: Val::Px(4.0), height: Val::Px(26.0), ..default() },
            BackgroundColor(ink),
            Outline::new(Val::Px(1.0), Val::ZERO, paper),
            ChildOf(hp_outer),
        ))
        .id();
    // H2: red "HIT!" lettering flashed on the health card on every hit taken (J27 #3/#4).
    let hp_hit = commands
        .spawn((
            Node { position_type: PositionType::Absolute, right: Val::Px(8.0), top: Val::Px(-22.0), ..default() },
            Text::new("HIT!"),
            tfont(bang, 30.0),
            TextColor(ALARM_RED),
            TextShadow { offset: Vec2::splat(2.5), color: ink },
            Transform::from_rotation(Quat::from_rotation_z(0.12)),
            Visibility::Hidden,
            ChildOf(card),
        ))
        .id();


    // Weapon card (bottom-right).
    let wcard = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(22.0),
                bottom: Val::Px(22.0),
                width: Val::Px(320.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor(ink),
            shadow(5.0),
            Transform::from_rotation(Quat::from_rotation_z(-0.015)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let posture = commands.spawn((Text::new(""), tfont(bang, 18.0), TextColor(palette.accents[2]), ChildOf(wcard))).id();
    let wpn_name = commands.spawn((Text::new(""), tfont(bang, 24.0), TextColor(ink), ChildOf(wcard))).id();
    let wpn_ammo = commands.spawn((Text::new(""), tfont(bang, 42.0), TextColor(palette.accents[0]), TextShadow { offset: Vec2::splat(2.0), color: ink }, ChildOf(wcard))).id();
    let sw_outer = commands
        .spawn((Node { width: Val::Px(292.0), height: Val::Px(12.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(ink), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.5)), ChildOf(wcard)))
        .id();
    let sw_fill = commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ink), ChildOf(sw_outer))).id();
    let sw_split = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Percent(45.0), top: Val::Px(-5.0), width: Val::Px(3.0), height: Val::Px(18.0), ..default() },
            BackgroundColor(ink),
            Visibility::Hidden,
            ChildOf(sw_outer),
        ))
        .id();
    // Slot pips (weapon keys 1-5, the one in hand inked) + the switch word.
    let pip_row = commands.spawn((Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(6.0), margin: UiRect::top(Val::Px(4.0)), ..default() }, ChildOf(wcard))).id();
    let pips: Vec<Entity> = (0..5)
        .map(|k| {
            let pip = commands
                .spawn((
                    Node { width: Val::Px(20.0), height: Val::Px(20.0), border: UiRect::all(Val::Px(2.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BorderColor(ink),
                    BackgroundColor(paper),
                    Transform::from_rotation(Quat::from_rotation_z(0.05 * (k as f32 - 2.0))),
                    ChildOf(pip_row),
                ))
                .id();
            commands.spawn((Text::new(format!("{}", k + 1)), tfont(bang, 12.0), TextColor(ink), ChildOf(pip)));
            pip
        })
        .collect();
    let sw_text = commands.spawn((Text::new(""), tfont(bang, 15.0), TextColor(ink), Node { margin: UiRect::left(Val::Px(8.0)), ..default() }, ChildOf(pip_row))).id();
    CardsUi { hp_card: card, hp_fill, hp_lost, hp_cap_tick, hp_text, hp_hit, seen_fill, noise_fill, alert_fill, posture, wpn_name, wpn_ammo, sw_fill, sw_split, sw_text, pips }
}

#[allow(clippy::too_many_arguments)]
pub fn weapon_card(
    mut st: ResMut<HudState>,
    player: Query<(&LoadoutView, &AimState, &Kinematics), With<Player>>,
    palette: Res<Palette>,
    mut ui: UiQ,
    mut bg: Query<&mut BackgroundColor>,
    mut txt: Query<&mut Text>,
    mut buf: Local<String>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    let Some(u) = &st.ui else { return };
    let Ok((lo, aim, k)) = player.single() else { return };
    buf.clear();
    if aim.ads > 0.5 {
        buf.push_str("AIMING  ");
    }
    buf.push_str(match k.gait {
        Gait::Sprint => "SPRINT  ",
        Gait::Sneak => "SNEAK  ",
        Gait::Run => "RUN  ",
        Gait::Walk => "WALK  ",
        Gait::Airborne => "JUMP  ",
        Gait::Landing => "LAND  ",
        Gait::Idle => "",
    });
    buf.push_str(match k.stance {
        Stance::Crouch => "CROUCH",
        Stance::Prone => "PRONE",
        Stance::Stand => "",
    });
    if buf.trim().is_empty() {
        buf.clear();
        buf.push_str("STEADY");
    }
    set_text(&mut txt, u.cards.posture, buf.trim_end());
    buf.clear();
    buf.push_str(&lo.weapon_name.to_uppercase());
    set_text(&mut txt, u.cards.wpn_name, &buf);
    buf.clear();
    let _ = write!(buf, "{} / {}", lo.ammo_in_mag, lo.ammo_reserve);
    set_text(&mut txt, u.cards.wpn_ammo, &buf);
    // COMBAT's phase fields first; the old name-flip rule only while they are unfilled.
    let (phase, p, split) = match switch_view(lo.switch_phase, lo.switch_progress, lo.switching, st.sw_total) {
        Some((ph, p, sp)) => {
            st.sw_source = 1;
            (ph, p, sp.unwrap_or(HOLSTER_SHARE))
        }
        None => {
            st.sw_source = 2;
            let (phase, p) = switch_phase(&st.sw_from, &lo.weapon_name, lo.switching, st.sw_total);
            if phase == SwitchPhase::Draw && st.sw_split <= 0.0 {
                st.sw_split = p.max(0.01);
            }
            (phase, p, if st.sw_split > 0.0 { st.sw_split } else { HOLSTER_SHARE })
        }
    };
    size(&mut ui, u.cards.sw_fill, Val::Percent(p * 100.0), Val::Percent(100.0));
    show(&mut ui, u.cards.sw_split, phase != SwitchPhase::Ready);
    if let Ok((mut n, _, _)) = ui.get_mut(u.cards.sw_split) {
        if n.left != Val::Percent(split * 100.0) {
            n.left = Val::Percent(split * 100.0);
        }
    }
    let (col, label) = match phase {
        SwitchPhase::Ready => (palette.ink, ""),
        SwitchPhase::Holster => (palette.accents[0], "HOLSTERING..."),
        SwitchPhase::Draw => (palette.accents[1], "DRAWING..."),
    };
    set_bg(&mut bg, u.cards.sw_fill, col);
    set_text(&mut txt, u.cards.sw_text, label);
    // Slot pips: the weapon key in hand is inked.
    for (k, &pip) in u.cards.pips.iter().enumerate() {
        let on = k == lo.active_slot as usize;
        set_bg(&mut bg, pip, if on { palette.accents[1] } else { palette.paper });
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

#[allow(clippy::too_many_arguments)]
pub fn health_stealth(
    mut st: ResMut<HudState>,
    player: Query<(&Health, &Stress, Option<&StealthSignature>), With<Player>>,
    bots: Query<&Awareness, With<Bot>>,
    palette: Res<Palette>,
    mut ui: UiQ,
    mut img: Query<&mut ImageNode>,
    mut txt: Query<&mut Text>,
    mut buf: Local<String>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    let Some(u) = &st.ui else { return };
    let Ok((hp, stress, sig)) = player.single() else { return };
    let max = hp.max.max(1.0);
    let frac = (hp.hp / max).clamp(0.0, 1.0);
    let cap = (hp.regen_cap / max).clamp(0.0, 1.0);
    size(&mut ui, u.cards.hp_fill, Val::Percent(frac * 100.0), Val::Percent(100.0));
    size(&mut ui, u.cards.hp_lost, Val::Percent((1.0 - cap) * 100.0), Val::Percent(100.0));
    if let Ok((mut n, _, _)) = ui.get_mut(u.cards.hp_cap_tick) {
        let l = Val::Percent(cap * 100.0);
        if n.left != l {
            n.left = l;
        }
    }
    buf.clear();
    let _ = write!(buf, "{:.0}", hp.hp.max(0.0).ceil());
    set_text(&mut txt, u.cards.hp_text, &buf);
    set_img(&mut img, u.vignette, palette.ink.with_alpha(vignette_alpha(frac, stress.pain)));
    let (vis, noise) = sig.map(|s| (s.visibility, s.noise)).unwrap_or((0.0, 0.0));
    let alert = bots.iter().map(|a| a.level).fold(0.0f32, f32::max);
    size(&mut ui, u.cards.seen_fill, Val::Percent(vis.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
    size(&mut ui, u.cards.noise_fill, Val::Percent(noise.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
    size(&mut ui, u.cards.alert_fill, Val::Percent(alert.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_phases_follow_name_swap() {
        assert_eq!(switch_phase("9mm SMG", "9mm SMG", 0.0, 1.5).0, SwitchPhase::Ready);
        let (ph, p) = switch_phase("9mm SMG", "9mm SMG", 1.2, 1.5);
        assert_eq!(ph, SwitchPhase::Holster);
        assert!((p - 0.2).abs() < 1e-5);
        assert_eq!(switch_phase("9mm SMG", "7.62 battle rifle", 0.5, 1.5).0, SwitchPhase::Draw);
    }

    #[test]
    fn switch_bar_reads_combat_phase_fields() {
        // 0.6 s holster + 0.9 s draw = 1.5 s.
        assert_eq!(switch_view(0, 0.0, 0.0, 1.5), Some((SwitchPhase::Ready, 1.0, None)));
        assert_eq!(switch_view(0, 0.0, 0.7, 1.5), None, "unfilled -> name fallback");
        let (ph, p, split) = switch_view(1, 0.5, 1.2, 1.5).unwrap();
        assert_eq!(ph, SwitchPhase::Holster);
        assert!((p - 0.2).abs() < 1e-5 && (split.unwrap() - 0.4).abs() < 1e-4, "{p} {split:?}");
        let (ph, p, split) = switch_view(2, 1.0 / 3.0, 0.6, 1.5).unwrap();
        assert_eq!(ph, SwitchPhase::Draw);
        assert!((p - 0.6).abs() < 1e-5 && (split.unwrap() - 0.4).abs() < 1e-3, "{p} {split:?}");
        // No WeaponSwitched seen: halves.
        assert_eq!(switch_view(2, 0.5, 0.3, 0.0).unwrap().1, 0.75);
    }

    #[test]
    fn vignette_grows_as_health_drops() {
        assert_eq!(vignette_alpha(1.0, 0.0), 0.0);
        assert!(vignette_alpha(0.85, 0.0) < 0.01);
        assert!(vignette_alpha(0.3, 0.0) > vignette_alpha(0.6, 0.0));
        assert!(vignette_alpha(0.0, 1.0) <= 0.95);
    }
}
