//! Soldiers' heads in the game (wave 6): 54 men, and a face that shows what its owner is going through.
use super::soldier::to_mesh;
use super::*;
use co_body::heads::{face, head, HeadLook, Mood};

/// Filled as men appear: most missions need a dozen looks.
#[derive(Resource, Default)]
pub struct Heads {
    skulls: HashMap<HeadLook, Handle<Mesh>>,
    /// [ink, white]
    faces: HashMap<(HeadLook, Mood), [Handle<Mesh>; 2]>,
}

impl Heads {
    pub fn skull(&mut self, l: HeadLook, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.skulls.entry(l).or_insert_with(|| meshes.add(to_mesh(head(l).bake()))).clone()
    }
    pub fn face(&mut self, l: HeadLook, m: Mood, meshes: &mut Assets<Mesh>) -> [Handle<Mesh>; 2] {
        self.faces.entry((l, m)).or_insert_with(|| {
            let (ink, white) = face(l, m);
            [ink, white].map(|x| meshes.add(to_mesh(x.bake())))
        }).clone()
    }
}

/// One of the two drawn parts of a face.
#[derive(Component)]
pub struct FacePart {
    pub look: HeadLook,
    pub mood: Mood,
    pub white: bool,
}

pub fn mood(cond: Option<CondKind>, alert: AlertState, limp: bool) -> Mood {
    // `CO_BODY6_MOOD=Shout`: one mood for all (pictures).
    static FORCED: std::sync::OnceLock<Option<Mood>> = std::sync::OnceLock::new();
    if let Some(m) = FORCED.get_or_init(|| Mood::ALL.into_iter().find(|m| std::env::var("CO_BODY6_MOOD").is_ok_and(|v| v == format!("{m:?}")))) {
        return *m;
    }
    match cond.unwrap_or_default() {
        CondKind::Asleep => return Mood::Asleep,
        CondKind::Stunned => return Mood::Stunned,
        CondKind::Down | CondKind::Thrown | CondKind::Held | CondKind::Dead => return Mood::Pain,
        CondKind::Fine | CondKind::Surrendered => {}
    }
    match alert {
        _ if limp => Mood::Pain,
        AlertState::Unaware => Mood::Calm,
        AlertState::Suspicious | AlertState::Searching => Mood::Wary,
        AlertState::Alerted | AlertState::Combat => Mood::Shout,
    }
}

#[allow(clippy::type_complexity)]
pub fn act(
    men: Query<(&Children, Option<&ConditionC>, Option<&Awareness>, Option<&PoseC>), With<RigState>>,
    mut parts: Query<(&mut FacePart, &mut Mesh3d)>,
    heads: Option<ResMut<Heads>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut tele: ResMut<Telemetry>,
) {
    let Some(mut heads) = heads else { return };
    for (children, cond, aware, pose) in &men {
        let want = mood(cond.map(|c| c.kind), aware.map(|a| a.state).unwrap_or_default(), pose.is_some_and(|p| p.ragdoll));
        for c in children.iter() {
            let Ok((mut f, mut mesh)) = parts.get_mut(c) else { continue };
            if f.mood != want {
                f.mood = want;
                mesh.0 = heads.face(f.look, want, &mut meshes)[f.white as usize].clone();
                tele.add("body6_mood_changes", 0.5);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_shows_the_state_of_its_owner() {
        assert_eq!(mood(None, AlertState::Unaware, false), Mood::Calm);
        assert_eq!(mood(None, AlertState::Suspicious, false), Mood::Wary);
        assert_eq!(mood(Some(CondKind::Fine), AlertState::Combat, false), Mood::Shout);
        assert_eq!(mood(Some(CondKind::Asleep), AlertState::Combat, true), Mood::Asleep);
        assert_eq!(mood(Some(CondKind::Stunned), AlertState::Combat, false), Mood::Stunned);
        assert_eq!(mood(None, AlertState::Combat, true), Mood::Pain);
    }
}
