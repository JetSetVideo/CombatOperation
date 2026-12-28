# Messages from FX (exact patches for files that are not yours)

## 1. To every lane: how to ask for a drawn word (`EventWriter<SoundCue>`)
- One impulse: `SoundCue { cue, pos, normal, vel, loud, dur_s: 0.0, surface, source, hold: None }`. `loud` = the SAME number as your
  `GameEvent::Noise`, or 0.0 to use the table (`co_core::onoma::CueId::sound`). `source` = who made it (his id, or `EntityId(u32::MAX)`).
- A sound that lasts: send the cue EVERY frame with the same `hold: Some(id)`; the word grows; it gets its tail when you stop sending.
- A man asleep, stunned, hit, shooting or walking needs no cue: FX reads that itself. Do not letter it twice.
- BRAIN: `CueId::Shout`, once per challenge, pos = the mouth. FX writes the mission's words (MIL-17) in a jagged balloon.
- PROPS bomb: `CueId::Tick` every frame while it runs, `hold: Some(1)`, `dur_s` = SECONDS LEFT, pos = the dial. FX makes the rhythm and size. Stop
  sending = defused (the word breaks off, `TI-`). Drum roll: `Drum` + `hold` + `vel`. Oil pours: `Liquid` + `hold`. Bubble: `Bubble`.
- ARMS knife: `Hush` (finger on the lips) after a takedown, `Knife` when drawn. Dart shot: `SoftShot`. DOG: `Growl` with `hold`, `Bark`, `Bite`.
