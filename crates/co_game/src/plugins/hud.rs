//! ART-HUD lane. Reticle (spread + sway, same frame as the shot), status text,
//! comic "headshot" panels with written onomatopoeia (XIII homage).
//! Wave 0 is functional; the art lanes own the comic typography and panels.
use crate::state::*;
use bevy::prelude::*;
use co_core::GameEvent;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(Update, (reticle, status_text, comic_panels).in_set(CoSet::Hud));
    }
}

#[derive(Component)]
pub struct Tick(pub Vec2);
#[derive(Component)]
pub struct StatusText;
#[derive(Component)]
pub struct ComicPanel {
    pub life: f32,
}

fn spawn_hud(mut commands: Commands, args: Res<crate::cli::Args>) {
    if args.no_hud {
        return;
    }
    for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        let (w, h) = if dir.x != 0.0 { (12.0, 2.5) } else { (2.5, 12.0) };
        commands.spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(w), height: Val::Px(h), ..default() },
            BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.9)),
            Outline { width: Val::Px(1.0), color: Color::WHITE, offset: Val::Px(0.0) },
            Tick(dir),
        ));
    }
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 18.0, ..default() },
        TextColor(Color::srgb(0.08, 0.07, 0.06)),
        Node { position_type: PositionType::Absolute, left: Val::Px(18.0), bottom: Val::Px(14.0), ..default() },
        StatusText,
    ));
}

fn reticle(
    windows: Query<&Window>,
    player: Query<&AimState, With<Player>>,
    cam: Query<&Projection, With<MainCamera>>,
    mut ticks: Query<(&Tick, &mut Node)>,
) {
    let (Ok(win), Ok(aim), Ok(proj)) = (windows.single(), player.single(), cam.single()) else { return };
    let fov = if let Projection::Perspective(p) = proj { p.fov } else { 1.2 };
    let h = win.height();
    let px_per_rad = (h * 0.5) / (fov * 0.5).tan();
    let r = aim.spread_deg.to_radians().tan() * px_per_rad + 6.0;
    let c = Vec2::new(win.width() * 0.5, h * 0.5) + Vec2::new(aim.sway_deg.x, -aim.sway_deg.y) * px_per_rad * std::f32::consts::PI / 180.0;
    for (t, mut node) in &mut ticks {
        let (w, hh) = if t.0.x != 0.0 { (12.0, 2.5) } else { (2.5, 12.0) };
        let p = c + Vec2::new(t.0.x, -t.0.y) * (r + 6.0);
        node.left = Val::Px(p.x - w * 0.5);
        node.top = Val::Px(p.y - hh * 0.5);
    }
}

fn status_text(
    time: Res<Time>,
    player: Query<(&Health, &LoadoutView, &Kinematics, &AimState, &Stress), With<Player>>,
    mut q: Query<&mut Text, With<StatusText>>,
    level: Res<LevelInfo>,
) {
    let (Ok((hp, lo, k, aim, st)), Ok(mut text)) = (player.single(), q.single_mut()) else { return };
    let fps = 1.0 / time.delta_secs().max(1e-4);
    text.0 = format!(
        "{}  {}\nHP {:>3.0}/{:.0}  |  {}  {}/{}{}\n{:?} {:?}  spread {:.2}°  supp {:.2}  fatigue {:.2}  |  {:.0} fps",
        level.name, level.era_year,
        hp.hp, hp.regen_cap,
        lo.weapon_name, lo.ammo_in_mag, lo.ammo_reserve,
        if lo.switching > 0.0 { format!("  [switching {:.2}s]", lo.switching) } else { String::new() },
        k.stance, k.gait, aim.spread_deg, st.suppression, st.fatigue, fps
    );
}

fn comic_panels(
    mut commands: Commands,
    time: Res<Time>,
    mut ev: EventReader<SimEvent>,
    mut panels: Query<(Entity, &mut ComicPanel, &mut Node)>,
    args: Res<crate::cli::Args>,
) {
    let dt = time.delta_secs();
    for e in ev.read() {
        if args.no_hud {
            continue;
        }
        if let GameEvent::BodyHit { part, .. } = &e.0 {
            if part.is_headshot() {
                let n = panels.iter().count() as f32;
                commands
                    .spawn((
                        Node { position_type: PositionType::Absolute, right: Val::Px(30.0 + n * 210.0), top: Val::Px(30.0), width: Val::Px(190.0), height: Val::Px(120.0), border: UiRect::all(Val::Px(4.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        BackgroundColor(Color::srgb(1.0, 0.93, 0.35)),
                        BorderColor(Color::BLACK),
                        ComicPanel { life: 1.6 },
                    ))
                    .with_children(|p| {
                        p.spawn((Text::new("BLAM!"), TextFont { font_size: 48.0, ..default() }, TextColor(Color::srgb(0.85, 0.08, 0.05))));
                    });
            }
        }
    }
    for (ent, mut p, mut node) in &mut panels {
        p.life -= dt;
        if p.life < 0.3 {
            node.top = Val::Px(30.0 - (0.3 - p.life) * 300.0);
        }
        if p.life <= 0.0 {
            commands.entity(ent).despawn();
        }
    }
}
