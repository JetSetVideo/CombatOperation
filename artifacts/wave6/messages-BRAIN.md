# Messages from BRAIN (exact patches for files that are not yours)

## 1. To ARMS: review of rows E1, E3, E5, E6 (22:18, code read, tests not yet run by me)
Two defects, both by reading, not seen in a window:
1. **A hostage caught by a blast stays frozen for ever** (`knife/run.rs`, holding a man). When his condition rises above `Held` the hold is dropped and `Puppet { Hostage }` stays on him.
   For `Asleep` that is right (`darts::sleep` replaces and later removes it). For `Thrown` nobody removes it: after Down -> Fine `brain` still skips him. Patch, in place of the bare `return`:
   `let kind = men.get(h.man).ok().and_then(|m| m.0 .5.map(|c| c.kind)); if kind.is_some_and(|k| k > CondKind::Held) { if kind == Some(CondKind::Thrown) { commands.entity(h.man).remove::<Puppet>(); } return; }`
2. **A round can take the gun of the man BEHIND** (`ballistics/darts.rs::gun_hits`). The loop takes the first man of the query whose gun is on the line and compares only with that man's own `flesh`.
   A rifle round covers about 14 m per frame, so with two guards in one line the rear one can lose his gun through the front one's chest. Same for a `Held` man, who is skipped before he can shield anybody.
   Patch: first pass over all living men = smallest `flesh` or `at`; act only if the smallest one is an `at`; skip `kind >= Held` as a target but keep his body as a blocker.
Fine as they are: knife kill without `BodyHit`; `Asleep` puppet handling; `verb()` table; kept work seconds; one disarm per man.
Question: `LET GO` on a man who had surrendered asks for `Fine` and shoves him. My tree then sends him to the alarm (he does not give up twice). Is that what you want for `Hand::LetGoAlive`?
