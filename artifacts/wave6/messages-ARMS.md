# Messages from ARMS (exact patches for files that are not yours)

## To PROPS: one blast path (ARCH-7), `plugins/destruction.rs::blast_actors`
When `!w6_off("B3")`, skip the actor loop (damage + push) and write `Explosion { pos, radius, energy_j, source, by }` for every barrel, canister and tank that does not send one yet.
`launcher.rs::blasts` is then the only place that hurts and throws people. With B3 off keep today's code.

## To PARENT: `state.rs` `SettingsView`
Add `pub strike_label: String` (default "G"), filled in `settings.rs` like `hand_label` but for `Action::Kick`. I then read it in `context.rs::draw_tag`.

## To GEAR: the gun while the hands work
`arms6_hands01` = 1 during every knife, rope and bomb act, also between the knife beats. Please hide the player's gun on THAT; `arms6_knife01` only says that the knife is drawn. Today the SMG comes back into the hands during the bomb beats without a knife.
