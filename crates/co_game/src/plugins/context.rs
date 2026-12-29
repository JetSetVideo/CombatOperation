//! Wave 6, lane ARMS: HAND and STRIKE (CRITIC-1). One tag at a time, one press = one action. Lanes push `Candidate`s in
//! `ContextSet::Submit`; here `co_input::context::pick` chooses one and `ContextAction` publishes it for the rest of the
//! frame. Doors, ropes, grabs come with their rows; a lane submits a target only when it can really act on it.
//! Telemetry `ctx_tag` (0 = none, else priority 1..8), `ctx_hand` (presses that hit a tag), `ctx_hand_void`.
use crate::state::*;
use bevy::prelude::*;
use co_input::context::{pick, Candidate, Hand, PickState, Strike, Target, View};

pub struct ContextPlugin;

impl Plugin for ContextPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_tag)
            .add_systems(Update, submit_documents.in_set(ContextSet::Submit))
            .add_systems(Update, pick_context.in_set(ContextSet::Pick))
            .add_systems(Update, draw_tag.in_set(CoSet::Hud));
    }
}

/// Eye height of the one gameplay eye.
const EYE_M: f32 = 1.62;
const TAKE_M: f32 = 1.6;
const COMBAT_NEAR_M: f32 = 20.0;

/// Documents within reach.
fn submit_documents(items: Query<(&InteractiveC, &GlobalTransform)>, player: Query<&Transform, With<Player>>, solids: Res<WorldSolids>, mut out: ResMut<ContextCandidates>) {
    let Ok(tf) = player.single() else { return };
    let (root, eye) = (tf.translation, tf.translation + Vec3::Y * EYE_M);
    for (it, gt) in &items {
        let p = gt.translation();
        let dist = (p - root).with_y(0.0).length();
        if it.kind != co_world::InteractiveKind::Document || !it.on || dist > TAKE_M || (p.y - root.y).abs() > TAKE_M {
            continue;
        }
        let d = p - eye;
        let clear = !solids.raycast(&co_core::Ray::new(eye, d.normalize_or(Vec3::NEG_Y)), d.length() - 0.15).is_some_and(|(i, _)| solids.solids[i].material.props().transparency < 0.5);
        out.0.push(Candidate { hand: Hand::Take, target: Target::Interactive(it.id), pos: p, range: TAKE_M, dist, clear, any_angle: false, word: Hand::Take.word() });
    }
}

fn pick_context(
    time: Res<Time>,
    intent: Res<PlayerIntent>,
    mut cands: ResMut<ContextCandidates>,
    mut st: Local<PickState>,
    mut out: ResMut<ContextAction>,
    player: Query<(&Transform, &AimState, &Health), With<Player>>,
    bots: Query<(&Transform, &Awareness), (With<Bot>, Without<Player>)>,
    mut tel: ResMut<Telemetry>,
) {
    let list = std::mem::take(&mut cands.0);
    let Ok((tf, aim, hp)) = player.single() else { return };
    let (sy, cy) = aim.yaw.sin_cos();
    let (sp, cp) = aim.pitch.sin_cos();
    let view = View {
        eye: tf.translation + Vec3::Y * EYE_M,
        dir: Vec3::new(-sy * cp, sp, -cy * cp),
        combat: bots.iter().any(|(b, a)| a.state == AlertState::Combat && b.translation.distance(tf.translation) < COMBAT_NEAR_M),
    };
    let tag = if hp.alive { pick(&list, &view, &mut st, time.delta_secs()) } else { None };
    *out = ContextAction { tag, hand_pressed: intent.interact_pressed && hp.alive, strike_pressed: intent.kick_pressed && hp.alive };
    tel.set("ctx_tag", tag.map_or(0.0, |t| t.hand.prio() as f64));
    if out.hand_pressed {
        tel.add(if tag.is_some() { "ctx_hand" } else { "ctx_hand_void" }, 1.0);
    }
}

#[derive(Component)]
struct TagUi;

fn setup_tag(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Name::new("ContextTag"),
        TagUi,
        Text::new(""),
        TextFont { font: assets.load("fonts/Bangers-Regular.ttf"), font_size: 24.0, ..default() },
        TextColor(Color::srgb(0.08, 0.07, 0.10)),
        BackgroundColor(Color::srgb(0.97, 0.94, 0.84)),
        BorderColor(Color::srgb(0.08, 0.07, 0.10)),
        Node { position_type: PositionType::Absolute, border: UiRect::all(Val::Px(2.0)), padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)), ..default() },
        GlobalZIndex(3),
        Visibility::Hidden,
    ));
}

/// "F  TAKE" on the target (plain look; lane FX draws the speech-tag in gate 6.1).
fn draw_tag(ctx: Res<ContextAction>, set: Res<SettingsView>, strike: Option<Res<super::settings::StrikeLabel>>, status: Res<MissionStatus>, fx: Res<CameraFx>, args: Res<crate::cli::Args>, cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>, mut q: Query<(&mut Text, &mut Node, &mut Visibility), With<TagUi>>) {
    let Ok((mut text, mut node, mut vis)) = q.single_mut() else { return };
    let shown = ctx.tag.filter(|_| !args.no_hud && !status.briefing_open && !status.finished && fx.cinematic < 0.5);
    let at = shown.and_then(|t| cam.single().ok().and_then(|(c, g)| Some((t, c.world_to_viewport(g, t.pos).ok()?, c.logical_viewport_size()?))));
    let Some((tag, p, size)) = at else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    // Both keys when both do something here: "F  GRAB   G  KNIFE".
    let strike = strike.map_or("G".to_string(), |s| s.0.clone());
    let want = match (tag.hand, tag.strike) {
        (Hand::KnifeOnly, _) => format!("{strike}  KNIFE"),
        (_, Strike::Knife) => format!("{}  {}   {strike}  KNIFE", set.hand_label, tag.word),
        _ => format!("{}  {}", set.hand_label, tag.word),
    };
    if text.0 != want {
        text.0 = want;
    }
    node.left = Val::Px((p.x - 40.0).clamp(12.0, (size.x - 180.0).max(12.0)));
    node.top = Val::Px((p.y - 44.0).clamp(12.0, (size.y - 60.0).max(12.0)));
    vis.set_if_neq(Visibility::Visible);
}
