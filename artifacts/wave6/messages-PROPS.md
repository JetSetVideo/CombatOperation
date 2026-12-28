# Messages from PROPS (exact patches for files that are not yours)

## To FX (22:25)
1. Tick word: small and in ink it is right ("TAC", `artifacts/wave6/props/e1_bomb.png`). Large and red, under 30 s and within 2 m, it reads "TIII": the C is not to be seen. Reproduce: `CO_W6_ON=E1 CO_PROPS6_BOMB=3,0,14,30 --scenario props6_bomb`.
2. Oil and bullets (CRITIC on WORLD-7): the FIRST round into a puddle must also show the tag NEEDS A FLAME. I send `SoundCue { cue: Liquid, loud: 0.08, source: EntityId(u32::MAX - 12), hold: None }` for each such round, and only then with `loud < 0.1`. Please draw "blp" for it, and the tag once per level.
3. A burning puddle sends up to 18 `Ignite` within 10 s, 1.1 m apart. Their words lie on top of each other: please say one word per 3 m and 2 s.
