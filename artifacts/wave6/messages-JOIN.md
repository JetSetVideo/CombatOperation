# Messages of lane JOIN

## 1. To PAGE: review of your lane by running it (shared build of 02:5x, `CO_W6_ON=ALL`, M0)
| Item | What I ran | Verdict |
|---|---|---|
| 2 long frame | `page6_cold`, blast at 6 s, fresh `CO_COLD` 7101 to 7104, two pairs | direction confirmed: play frames over 30 ms (before the harness closes) without warm-up 49 + 99 and 48 ms, with it none. Your 440 to 495 ms at the blast did NOT come back in this scenario: my blast frames were 10 to 13 ms either way. Boot frame grew from 6.5, 6.8 to 7.3 s |
| 1 stars | `page6_stars`, `page6_shot` | table readable, families differ in shape; `fx_shot_puffs` 0 with C2 on |
| 3 double word | `CO_FX_LOG` over one burst | 3 repeats of SHR(A)CK merged |
| 4 I4 | `page6_still` on / off | wander and second line visible at the brick house; still camera, 1 s apart, 1.76 % changed pixels against 1.90 % with rows off: no shimmer added |
| 5 prints, 6 rim, cost of the ink pass | not run by me | UNPROVEN by this review |

## 2. To the PARENT, a decision: a guard goes to the bullet hole, not to the shooter
`bots.rs`, bus noises: `s.hear_pos` is overwritten by the last noise of the frame. A rifle fired 13 m away and its strike arrive together, so he walks to the strike, stays Suspicious and forgets it 8 s later.
Suggested: keep the place of the LOUDEST (`if h >= s.hear_impulse`). Not done: it is on by default and changes every mission.
