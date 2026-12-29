# Wave 7 DECISIONS after gate 7.0 (PARENT, 29 Dec)

These win over the specs where they differ. "Default" = my choice for something only the owner can judge; he can change it at any time.

| # | Question | Decision |
|---|---|---|
| D1 | Radar layout: RADAR draws health below and alert above, STYLE's sheet draws eight health marks left and alert right | RADAR's geometry, VITALS' **five** segments. STYLE gives only the shape of a segment, the paper, the print, the borders |
| D2 | One red for two meanings on RADAR's sheet | STYLE's colours: alert red = vermilion `ALERT[3]`, health = crimson `HEALTH`. Lost health shows PAPER, the empty alert track shows INK |
| D3 | TAB is the shoulder swap today | TAB = map. Shoulder swap = middle mouse, plus key **B** (free) for trackpads. Untouched old saves migrate. Default |
| D4 | Does the game run while the map is open? | Yes, as in a stealth game: open it in cover. Default |
| D5 | No regeneration | Ships ONLY together with the 29 packs, `C2` and one switch. Guards stop healing too |
| D6 | A dead leg under a heavy load is slower than a running guard | The floor applies to the FINAL sprint speed: never under 4.4 m/s (a guard runs 4.2). Default |
| D7 | HAZARD opens the clip from Hunt, ALERT's table let the dog only search there | Hunt = assault for dogs. The owner wants the dog pulling and jumping as soon as you are found. Done in `alert.rs` |
| D8 | Tempo in two modules | ALERT owns the rate, JOINTS pause, weight and clock |
| D9 | The new cones make guards worse at the side: at 20 m and 45 deg from 2.8 s to never | Own switch `A7`, not in 7.1. In 7.2 compare all missions with it on and off before it stays |
| D10 | `HoldExit` needs exits, no level lists them | `end_zone` first; WORLD's door list in 7.2 |
| D11 | Left-shoulder shooting | Not in wave 7. The law is ready and mirrored. Default |
| D12 | Head tilt | Law of JOINTS with the butt moved: `WELD_IN` 3 to about 9-10 cm. Never one without the other. First item of 7.3 |
| D13 | "Order of letters" | Letters fall, climb, bend and shake; spelling is never shuffled. Default |
| D14 | Three different fireballs in the game | One: `fire::fireball_radius`. FX, blast light and BOOM read it |
| D15 | Captive dies 77 s after a missed clock even if the player is silent | Kept, and the briefing says it. Default |
| D16 | The two M6 / M9 flags | GROUND's: Marseille; colonial Hong Kong ensign |
| D17 | Carrying a cut claymore (my own addition) | Dropped. HAZARD is right |
| D18 | Single toes | One bending toe piece per boot. Nobody sees more at 3.6 m |
| D19 | 450-line limit | Tests do not count. `words` 517, `ink` 495, `fire` 490 lines of law are accepted. MISSION's table moves to its own file when it enters the game |
| D20 | Colours, radar print, borders per level were in 7.6 | Moved to 7.1 with the radar: little work, large effect |
| D21 | A blast with no man in Combat (VERIFY 2) | Raises the ring to Hunt, not to red. Red always needs a man who sees you |
| D22 | The captor's bark, KLIK and three numerals (VERIFY 3) | They get their own `Cause` and count as tells, so the director can never drop them. WORDS builds it before H2 |
| D23 | A trap ripple must not kill a healthy man (VERIFY 4) | `chain_hp` (85) is the cap AFTER `k_damage`, so harder levels cannot break it. Built with H5 |
| D24 | Mines hit the legs, 65 hp (VERIFY 5) | Kept. Not a light hit, so nothing returns |
| D25 | Flat ground near drums (VERIFY 6) | 3.5 m round a drum lane, 1.5 m round other solids |
| D26 | Two `Ground` lists (VERIFY 7) | WORDS writes `sounds_like(ground::Ground)`. Gravel, ballast, flagstone and grass get their own voices. Before 7.5 |
| D27 | Names (VERIFY 8, 9) | The action is `Map`. Switches are `CO_W7_OFF=<rows>` only; `CO_W7_ALERT=<a>` stays as a test hook |
| D28 | Crouched boots (VERIFY 12) | No word on the page, still heard up to 3.4 m instead of 5.7 |
| D29 | Number of levels (VERIFY 13) | 13: eleven missions, the proving ground (0) and the range (12) |
| D30 | Tone units (VERIFY 14) | Pixels at 1080 rows everywhere |
| D31 | A shooter beyond the map edge at red (VERIFY 15) | Covered: `Disc::rim` puts a SEEN man as a tick on the rim. An unseen one stays unknown |

VERIFY 1 = D7, 10 = D20, 11 = D5.

## Faults in today's game found on the way (wave 6 or earlier)
| Where | Fault | Goes to |
|---|---|---|
| `grade.wgsl` stars | split and stretched north, new stars at every zoom | now, E4 |
| `hud.rs::detection_marks` | ? and ! over guards through walls, up to 90 m | 7.1 |
| `hud.rs` noise rings | a sprint is drawn at 10.5 m, guards hear it at 22.6 m | 7.1 |
| `props.rs` `AmmoPicked` | picking up spilled ammunition gives nothing | 7.1 |
| M4 | no ammunition crate at all | 7.1 |
| `co_net/server.rs::visible` | sends every enemy within 45 m, a cheat client sees all | 7.1 |
| bots | wounded guards never limp | 7.2 |
| `Dog::leashed` | clip opens in the step the handler sees you, the pull is hardly ever visible | 7.2, H4 |
| M3 M5 M6 M7 dossiers | name places the map does not have there | 7.1 M6, 7.6 rest: becomes B9 |
| casings | vanish at 1.1 s, third bounce at 1.13 s | 7.5 |
| `co_net/sim.rs::ground_height` | ignores terrain | 7.4 |
| `skill.rs::role_weapon_id` | a 1955 rifle in January 1954 (M1) | 7.6 |

## Not proven by gate 7.0
No law has run in the game. No GPU cost is measured. Fade times, pack counts, clocks and tells need a person who plays.

## After the owner's second brief (`REQUEST-2.md`, 29 Dec)
| # | Question | Decision |
|---|---|---|
| D32 | **A9 was decoded backwards.** We made calm guards slower (0.55 x). The owner: "fix overly sluggish passive outpost animations" | Calm is never slower than wave 6. `calm_tempo` 0.55 -> 1.15, dog 0.8 -> 1.0, `calm_pause_s` 3.5 -> 1.5 s, pause now follows the alert, not the tempo. Rounds on foot: `tempo.min(1.0)` until Hunt, speed and clip together, so stealth timing does not change. Done in `alert.rs`, `joints.rs`. 1.15 is a GUESS: judge on a side-by-side film. Every "slow", "half speed", "0.55 x today" in the specs is void |
| D33 | "A separate charging meter above individual enemy states" for hostage timers and pass/fail | Two things, never one number: the scene alert (ring) and the STAKES meter = `Hostage.danger` or the nearest `Clock`. Drawn as the watch / captive portrait on the page edge that MISSION already has, now filling. Absent when nothing is at stake. One at a time, nearest end first. Ships with H1 H2 in 7.6 |
| D34 | Orange = "heightened alert / flanking"; our Hunt only holds exits and advances | At Hunt, with two or more free guards who know a last-seen place: one holds, one goes round, at least 60 deg apart seen from that place, by a path that exists. One flanker at a time (two for Elite). He goes to the last SEEN place, never to the agent's true one. Recruits do not flank. Built in 7.2, switch `A5` |
| D35 | Does a light wound come back by itself or by a bandage? (the brief's open question) | By itself: 6 s without a hit, then 1 hp/s, at most 40 % of that light limb hit, never past the current segment. No bandage or stim item: a second healing item blurs "only the pack". Default |
| D36 | "Tap by default" for the map | One press of TAB opens it, the next closes it. No holding. Default |
| D37 | "OR / XOR" against our "NR = NOR, XR = XOR" | No conflict: INK has OR AND NOT XOR NOR, a rule table picks one per material and ink |
