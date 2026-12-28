# FX handoff (wave 6)
State 29 Dec, 00:10. Everything is in the shared tree. No git writes. Tests: co_game 206, co_core 31, 0 failed. Last 3 s tour: SUMMARY, 0 panics.

## Built
| Row | Where | Seen in the game |
|---|---|---|
| G1 | `co_core/src/onoma/*`, `plugins/fx/letters.rs`, cues in `fx.rs`, `fx/world5.rs` | yes, on by default, drawn as UI text until gate 6.2 |
| LetterPass | `letter_pass.rs`, `fx/page.rs`, `letters.wgsl`, `assets/fonts/letters/` (+ Anton, OFL) | yes, `CO_LETTERS=pass` or row E5 |
| E5 stars | `fx/stars.rs` | yes: 3, 2, 1, 0 stars over a 6 s stun |
| G2 | `fx/ground.rs`, `letters.rs::tick` | step words, prints, brass on stone and mud, tick, gust word: yes |
| I4 | `ink_post.wgsl`, `comic.rs::hand_ink` | yes, HALF of LETTER-16: uneven hatch, forgotten strokes, gaps in interior lines |
| Impact frames in ms | `comic.rs`, 22 ms per picture, 2 to 4 pictures | yes, see the open problem |

## Sizing rule (M0, one step cue, loudness 0.30, 4.7 to 4.8 m, cap height at 1080 rows)
| Moment | LetterPass run | UI text run |
|---|---|---|
| silence | 32 px | 32 px |
| gunfire (noise floor about 1.2) | no word | no word |
| first word after the last shot | +5.7 s, 17 px | +8.5 s, 20 px |
| later | 24 px at +10.2 s | 22 px at +9.9 s |

In the UI run the step at +7.0 s was refused: "no room", mood words are silent while guards fight.
The step is a QA cue, so place and loudness are identical. Real steps on M1 vanish and return the same way (`own_snow`).
Files: `artifacts/wave6/fx/g1-*`.

## Other numbers
- Owner's twelve words, one run on M4: SHHHHH CRAAAAASH SHRAACK TSSSSSS TINK TIIING BOOOOONG BLAM BOOOOOOM GLOOOO BLOOOP WOOOOOOOO. All from QA cues.
- M3 scripted run: 209 words drawn (177 crisp, 32 pencil), at most 6 words and 49 letters at once (limits 7 and 96).
- Tick: 24 px at 30 m, 73 px at 7.2 m, 115 px at 0.8 m with 21 s left; red below 30 s.
- Prints, M1, 16 s: 103 made by everybody, 52 of them left feet.
- I4 off against the old shader: 1.4 to 2.1 % changed pixels; two equal runs: 1.4 to 1.9 %. I4 on: 2.4 to 2.8 %.
- CPU `fx_letters_us`: p50 4 to 9, p95 9 to 514, worst 4006 (machine shared with nine lanes).

## Open problems
1. The explosion's impact frame stood 563 ms in the game because one frame took 592 ms; the kick's stood 59 ms. Cause of the long frame not looked for.
   Nominal 44 to 88 ms. Tested in units for 20 to 240 fps.
2. Prints are faint on M1's night snow.

## Unproven
GPU cost of `LetterPass` and I4. Line deviation, hatch angle spread and still-camera shimmer of I4 (LETTER-16 a, b, c). 26 to 32 prints per 20 m.
Wood and steel floors for brass. Gust word from the real wind (seen with `CO_FX_GUST` and `wooo` only). PROPS' real oil puddle and burning puddle.
Bomb on M8. Stars on the agent himself and on more than one man.

## Not built
I4: wander, second line, overshoot, lift-off, plate shift, missed corner, pencil lines, lavish pages. G2: drag marks, dog prints, paper hulls, the O as a dial.
LETTER-20 to 22. LIGHT's seam C1 / C2 (accepted). `Prints::near` has no reader.

## Switches
`CO_W6_OFF=G1` = the wave-5 words (seen: RA-TA-TA!). `CO_W6_ON=E5,G2,I4`. `CO_LETTERS=ui|pass`. `CO_INK=clean|hand|lavish`.
QA: `CO_FX_CUE=boom@2,step@5:0.3` (app seconds, about 2 s ahead of the shot clock), `CO_FX_GUST=<s>`, `CO_FX_LOG=<file>` (one line per asked word and why).

## Commands
```
cargo test -p co_game -p co_core
CO_AI_PASSIVE=1 CO_LETTERS=pass CO_FX_LOG=/tmp/w.jsonl CO_FX_CUE=step@3.5:0.30,step@6.5:0.30,step@8:0.30,step@14:0.30,step@17:0.30 \
  ./target/debug/combat_operation --scenario fx6_proof --mission 0 --width 960 --height 540 --no-hud
CO_W6_ON=E5 CO_W6_CONDITION=stunned@2,6 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario fx6_stun --mission 0 --no-hud
CO_W6_ON=E5,G2,E1 CO_AI_PASSIVE=1 CO_PROPS6_BOMB=0,0,-8,40 ./target/debug/combat_operation --scenario fx6_tick --mission 0 --no-hud
```
Atlas: `cd crates/co_game/assets/fonts/letters && uv run --with pillow --with numpy --with scipy --with fonttools python make.py`
