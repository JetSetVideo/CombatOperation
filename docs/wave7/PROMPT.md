# Wave 7: the improved prompt, "The page knows"

Status: draft 2, after the twelve lanes of gate 7.0. Nothing here is in the game until `PLAN.md` says so. Rows: `DECODE.md`, rulings: `DECISIONS.md`,
numbers: `spec/<LANE>.md` and `lab/co_law`.

## 1. The prompt, ready to paste

> Combat Operation is a living comic book. In this chapter **the page itself carries the information**: no bars, no plain boxes.
> Every fact the player needs is a drawn thing, placed where the fact is.
>
> **One circle says it all.** The radar is a scrap of printed paper, clear at its rim, with the north always sharp. Your noise is
> circles leaving your own arrow, exactly as far as a guard could hear. Health is a red arc round the disc, cut in segments, the
> number set inside it. The alert is a second arc: absent, then grey, yellow, orange, red. As it charges, the disc shrinks:
> danger takes the map away from you.
>
> **You know only what you have learnt.** Walls are sketch lines. A man you never saw is not there. A man you heard is a smudge.
> A man you saw has a cone that ages. The briefing map was drawn by someone who may have been wrong; the true wall is inked
> over it when you find it. TAB unfolds the whole sheet while the world goes on: objectives, clocks, notes, secrets.
>
> **The scene thinks above the men.** Their reports charge one alert. Its level decides whether guards keep their rounds, search
> in pairs, hold the exits or shoot on sight. Guards read each other: a man who sees his friend run, runs. Hidden, you lose alert
> quickly just under a threshold and slowly just above the next one down. Calm guards are bored but alive: they shift,
> smoke, look about, never freeze. At orange one man holds you while another comes round the side.
>
> **Wounds stay.** Nothing heals by itself except the last sting of a graze. A medical pack is the only full return. Blood and
> torn cloth stay where the round went in, and each lost segment costs you a little steadiness. The same holds for guards: a numb
> arm drops its rifle.
>
> **Count your rounds.** The magazine is a row of drawn cartridges, the spares hang on your belt and leave it one by one. When
> they are gone, drop the gun and take another, or open a case.
>
> **Bodies are chains.** A shoulder that rises takes the neck with it. The cheek goes to the stock, the other shoulder drops, the
> eyes stay level. Toes push off last. In death the same chain loses its tone and falls.
>
> **Sound is written where it is born.** Words lie in the perspective of their source. A casing speaks when it touches the floor,
> in the voice of that calibre on that ground. A director gives each page room for a few voices and never spells twice alike.
> Crouched boots write no word. BOOM stands in its own fireball, lit by it, its near edge the largest.
>
> **Light is cut with scissors.** Shadows, highlights and reflections are shapes, added, subtracted and inverted on each other by
> rules that change with the ink, the material and the place. Borders are drawn. The sky has more than dots. A lamp lights what
> its shade allows and nothing above.
>
> **Oil, fire and air obey.** Oil hangs in a thread, drips, spreads as one shape and ripples. Flames grow from burning oil, tallest
> at the heart, and end in dark smoke. In the cold, smoke and breath climb fast; in summer breath is invisible.
>
> **Some ground kills.** Claymores face one way and mines leave a tell. Come from behind, crouched, and cut the wire.
> Once you are found, the dog pulls at the end of his leash, the handler leans back to hold him, and the clip opens.
>
> **Thirteen levels, thirteen books.** Each has its own paper, inks, letters, sounds, props, weapons, men, flags and ground.

## 2. Vocabulary

| Term | Definition |
|---|---|
| Parameter | A number with a unit: 1.5 s, 45 m. It has a lowest and a highest legal value |
| Coefficient | A multiplier without unit, named `k_…`. It ships at 1.0, which changes nothing; a level or a designer may move it within its bounds |
| Law | A pure function that takes parameters and gives a value in a stated range, for every legal parameter |
| Scene alert | One number, 0 to 1, for the whole scene. Not the same as a guard's own state |
| Pressure | What the guards know at this instant, 0 to 1. It pushes the scene alert up |
| Threshold / band | The value where a level begins / the interval between two thresholds |
| Hold | The wait before a value starts to fall |
| Hysteresis | Leaving a state is harder than entering it, so it cannot flicker |
| Contagion | A guard changing because of what he SEES an ally do |
| Fog of knowledge | What the player has learnt about each man: unknown, heard, seen, last seen |
| Intel map | The briefing sketch. It may be wrong, and says how sure it is |
| Vision cone | Where a guard sees: a wide near lobe, a narrow far lobe, blurred borders, nothing behind |
| Segment | One of the parts of the health arc. Light wounds may refill the current one, never a lost one |
| Wound / mark | The lasting effect on a body part / the drawn trace on skin and cloth |
| Coupled limit | A joint range that depends on the angle of its neighbour |
| Cheek weld | Cheek resting on the stock with the eye behind the sight |
| Muscle tone | 1 = the body holds its pose, 0 = it hangs. It fades in death, dips when stunned |
| Cue | The event that asks for a sound word: place, loudness, surface, cause |
| Director | The rule that chooses which cues become words, where and how large |
| Shape operators | OR joins, AND keeps the overlap, NOT turns over, XOR keeps what belongs to one only, NOR keeps what belongs to none |
| Spotted black | A large area of solid ink that carries the drawing |
| Tone | A printed pattern: dots, lines, crosses, dry brush, wash |
| Misregistration | A colour plate printed slightly beside its line |
| Quiet zone | An area kept free of tone so that text reads |
| Smooth union | Joining circles so that the gap between them fills like liquid |
| Tell | The small visible sign that gives a hidden danger away |
| Identity table | The page that lists what makes each level itself |

## 3. Decisions where the request pulls two ways

1. **Health "never returns" and "a bit can be recovered":** only the last sting of a light limb wound returns, never past the current segment.
2. **Radar shrinks, but health and alert live on it:** the disc shrinks, the arcs thicken as it does, and digits keep a minimum height.
3. **Noise level removed, noise kept:** the bar goes, circles stay and tell the truth in metres.
4. **High alert falls faster but lasts longer:** the rate grows with the level, and so does the wait before it starts.
5. **Shapes cut by operators, readable men:** no operator may merge a man into his background. A guard's outline wins over any rule.
6. **More words, less clutter:** variety comes from spelling and form, not from count. Wave 6's limit of 7 stays.
7. **Hidden danger, fair play:** nothing may wound the player without a tell he could have seen or heard first.

## 4. The numbers the page is built on (all tested in `lab/co_law`, none tried in play)

| What | Value |
|---|---|
| Alert thresholds: grey, yellow, orange, red | 0.10, 0.35, 0.65, 0.90; full red to nothing 43 s |
| Radar: calm to open fire | radius 96 to 56 px, view 45 to 26 m, never under 52 px |
| Noise circles: sneak, walk, run, sprint, rifle | none, 5.7, 14.5, 22.6, 70 m |
| What you know: heard, seen man out of view, his cone | forgotten after 4, 30, 6 s |
| Health | 5 segments of 20; a light limb wound gives back at most 40 % of itself; a pack takes 3.5 s |
| Packs | 29 in eleven levels and the proving ground |
| Sound words | at most 7 at once |
| Hostage | warnings at 0.40, 0.65, 0.88 of danger, at least 4 s apart |
| Fire | 5 L of oil burns 0.4 m high, 200 L 3.2 m, two pools joined 3.8 m |
| Fire smoke | climbs 5.0 m/s at -9 C, 2.3 m/s at 27 C |
| Traps | M1 three old mines; M7 two claymores, four mines; M11 three claymores, two mines |
| Leash | opens 1.4 s after the dog has found you |

## 5. Global limits

Frame time and flash limits of wave 6 stay. Every law passes `param::sweep`. Every coefficient ships at 1.0. Any colour that carries
meaning is doubled by a shape. Every row has an off switch. No row is called done from a test alone when the player should SEE it.
