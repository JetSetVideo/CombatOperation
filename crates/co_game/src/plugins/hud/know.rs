//! What the player knows of the men: the marks over their heads, and from gate 7.1 on their `MemoryR`. Moved out of `hud.rs` unchanged.
//! Owner: KNOW7.
use super::*;

/// Systems this file adds beside `detection_marks`, which keeps its place in the chain of `HudPlugin`. KNOW7 registers here.
pub fn build(app: &mut App) {
    app.add_systems(Update, remember.after(hud_events).before(disc::radar).in_set(CoSet::Hud));
}

/// B3: writes `MemoryR`. STUB: KNOW7 fills it; until then `MemoryR.live` stays false and every reader draws what wave 8 drew.
fn remember() {}

const N_MARKS: usize = 16;

/// Marks over the heads, one pool.
pub struct KnowUi {
    pub marks: Vec<Entity>,
}

/// Segment a->b passes through (or starts inside) the sphere (c, r).
pub fn seg_hits_sphere(a: Vec3, b: Vec3, c: Vec3, r: f32) -> bool {
    let ab = b - a;
    let t = ((c - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(c) < r
}

/// A smoke cloud (pos on the ground, radius m) as a sphere: centred ~0.45 r up.
pub fn smoke_sphere(pos: Vec3, radius: f32) -> (Vec3, f32) {
    (pos + Vec3::Y * radius * 0.45, radius)
}

pub fn spawn_marks(commands: &mut Commands, palette: &Palette, bang: &Handle<Font>) -> KnowUi {
    let ink = palette.ink;
    // Detection marks over bots' heads.
    let marks: Vec<Entity> = (0..N_MARKS)
        .map(|_| {
            commands
                .spawn((
                    Node { position_type: PositionType::Absolute, width: Val::Px(60.0), ..default() },
                    Text::new("?"),
                    tfont(bang, 40.0),
                    TextColor(palette.accents[1]),
                    TextShadow { offset: Vec2::splat(3.0), color: ink },
                    TextLayout::new_with_justify(JustifyText::Center),
                    GlobalZIndex(6),
                    Visibility::Hidden,
                    HudRoot,
                ))
                .id()
        })
        .collect();
    KnowUi { marks }
}

/// True when a smoke cloud hides the segment eye -> target (behind or inside it).
pub fn smoked(smokes: &[(Vec3, f32, f32)], eye: Vec3, target: Vec3) -> bool {
    smokes.iter().any(|(c, r, _)| seg_hits_sphere(eye, target, *c, *r))
}

#[allow(clippy::too_many_arguments)]
pub fn detection_marks(
    mut st: ResMut<HudState>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    bots: Query<(&GlobalTransform, &Awareness, &Health, Option<&HitboxSet>), With<Bot>>,
    palette: Res<Palette>,
    mut ui: UiQ,
    mut txt: Query<&mut Text>,
    mut col: Query<(&mut TextColor, &mut TextFont)>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    let Some(u) = &st.ui else { return };
    let Ok((camera, cgt)) = cam.single() else { return };
    let mut k = 0;
    let mut smoked_n = 0;
    let eye = cgt.translation();
    for (gt, aw, hp, hb) in &bots {
        if k >= u.know.marks.len() {
            break;
        }
        if !hp.alive || matches!(aw.state, AlertState::Unaware) {
            continue;
        }
        let head = hb
            .and_then(|h| h.parts.iter().find(|(p, _)| *p == BodyPart::Head).map(|(_, c)| (c.a + c.b) * 0.5))
            .unwrap_or(gt.translation() + Vec3::Y * 1.75);
        // Behind or inside a smoke cloud: no '?' / '!' (the cloud denies the read).
        if smoked(&st.smokes, eye, head) {
            smoked_n += 1;
            continue;
        }
        let p = head + Vec3::Y * 0.45;
        let rel = p - cgt.translation();
        if rel.dot(cgt.forward().as_vec3()) < 0.3 || rel.length() > 90.0 {
            continue;
        }
        let Ok(sp) = camera.world_to_viewport(cgt, p) else { continue };
        let e = u.know.marks[k];
        k += 1;
        let bang = matches!(aw.state, AlertState::Alerted | AlertState::Combat);
        set_text(&mut txt, e, if bang { "!" } else { "?" });
        let fs = (28.0 + aw.level.clamp(0.0, 1.0) * 24.0 / 4.0).round() * 4.0;
        let fs = fs.clamp(28.0, 56.0);
        let scr = camera.logical_viewport_size().unwrap_or(Vec2::new(1600.0, 900.0));
        let zone = centre_zone_at(scr, st.reticle_y);
        // Inside the reticle zone the mark is ghosted so it never hides the target.
        let ghost = rects_overlap((sp.x - 15.0, sp.y - fs, 30.0, fs), zone);
        if let Ok((mut c, mut f)) = col.get_mut(e) {
            let want = if bang { palette.accents[0] } else { palette.accents[1] };
            let want = if ghost { want.with_alpha(0.35) } else { want };
            if c.0 != want {
                c.0 = want;
            }
            if f.font_size != fs {
                f.font_size = fs;
            }
        }
        place(&mut ui, e, sp.x - 30.0, sp.y - fs);
        show(&mut ui, e, true);
    }
    st.marks_shown = k as u32;
    st.marks_smoked = smoked_n;
    for &e in &u.know.marks[k..] {
        show(&mut ui, e, false);
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_hides_markers_behind_and_inside() {
        let (c, r) = smoke_sphere(Vec3::new(0.0, 0.0, -10.0), 3.0);
        let smokes = [(c, r, 5.0)];
        let eye = Vec3::new(0.0, 1.6, 0.0);
        assert!(smoked(&smokes, eye, Vec3::new(0.0, 1.7, -20.0)), "behind the cloud");
        assert!(smoked(&smokes, eye, Vec3::new(0.5, 1.7, -10.0)), "inside the cloud");
        assert!(!smoked(&smokes, eye, Vec3::new(8.0, 1.7, -10.0)), "beside the cloud");
        assert!(!smoked(&smokes, eye, Vec3::new(0.0, 1.7, -4.0)), "in front of the cloud");
        assert!(!smoked(&[], eye, Vec3::new(0.0, 1.7, -20.0)));
    }
}
