//! B6: the big sheet, opened and closed with one press of `Action::Map` (D36). STUB of gate 7.1 step 1: nothing is drawn yet.
//! Owner: SHEET7, together with `plugins/mission.rs`, which fills `Sheet.marks`.
use super::*;

pub fn build(app: &mut App) {
    app.add_systems(Update, turn_page.after(hud_events).before(disc::radar).in_set(CoSet::Hud));
}

/// Writer of `Sheet.open`. SHEET7 decides what happens under a briefing, a pause or a debrief; today nobody reads `open`.
fn turn_page(intent: Res<PlayerIntent>, mut sheet: ResMut<Sheet>) {
    if intent.map_pressed && !w7_off("B6") {
        sheet.open = !sheet.open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_opens_the_next_closes() {
        let mut w = World::new();
        w.init_resource::<PlayerIntent>();
        w.init_resource::<Sheet>();
        let mut s = Schedule::default();
        s.add_systems(turn_page);
        let mut frame = |pressed| {
            w.resource_mut::<PlayerIntent>().map_pressed = pressed;
            s.run(&mut w);
            w.resource::<Sheet>().open
        };
        let on = !w7_off("B6");
        assert_eq!([frame(false), frame(true), frame(false), frame(false), frame(true), frame(false)], [false, on, on, on, false, false]);
    }
}
