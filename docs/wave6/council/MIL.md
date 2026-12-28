# MIL — military and intelligence historian, 1954-2014

Labels: OBSERVED = source URL or file:line that I read. INFERRED = my professional judgement or a game choice.
All numbers are game parameters. Nothing here describes how to make or use a real device.

## 1. What the ask misses

**MIL-1 — A real sentry challenges with the weapon READY, not aimed.** (D2, D3)
- US guard manual: at about 30 steps (~23 m) the guard orders "HALT!", then "WHO IS THERE?". With a rifle he does it
  from port arms, with a pistol from raise pistol, and if possible he stays out of sight.
  OBSERVED https://www.vdf.virginia.gov/pdf/Training/FM%2022-6.pdf
- An East German border conscript (service from Nov 1971) recalls: by day "Halt! Stehenbleiben oder ich schiesse!", at
  night "Halt! Wer da? ...", then a warning shot in the air, then an aimed shot at the legs. One man's memoir, not the
  regulation. OBSERVED https://www.rolandpudimat.de/html/ddr/grenzdienst/grenzdienst.htm
- So our "first burst misses" fairness rule (co_ai/skill.rs:9-13) already has a history: draw it as a WARNING SHOT.
- Pointing early is an error, not a skill. In a police study, starting from the aimed position gained 0.11 s (0.51 s vs
  0.62 s from low ready) but more than doubled wrong shots.
  OBSERVED https://calibrepress.com/2020/09/new-study-muzzle-position-can-have-major-impact-on-your-shooting-decisions

**MIL-2 — Most of our enemies had no rank insignia.** Only M0, M5 and M7 are uniformed bodies. The rest are crews, gangs
and contractors, whose rank shows in dress, equipment and who gives orders. INFERRED, except:
- M1: Allied Control Council Order No. 1 (30 Aug 1945) banned former Wehrmacht members from wearing the uniform in its
  colour, or any rank badge. OBSERVED https://www.verfassungen.de/de45-49/kr-befehl1.htm . It covered Germany; that the
  same held in Austria in 1954 is INFERRED. The Grey Hand should show darker patches where badges were unpicked.
- M5: police shoulder boards 1965-80: plain cord for the candidate, one or two ~9 mm loops for the next two grades, then
  a crossbar with stars. OBSERVED https://www.polizei-abzeichen.com/mdi-wachtmeister-65-80
- M9: triads number their ranks: 49 ordinary member, 426 Red Pole (fighter), and "Hanging Blue Lantern" for a man not yet
  initiated. OBSERVED https://www.unafei.or.jp/publications/pdf/RS_No58/No58_07VE_Tat-wing3.pdf

**MIL-3 — The sleeping gun is fiction in every one of our years.**
- Real part: Crockford's darts in Georgia 1953-54, Palmer's commercial Cap-Chur gun 1957, Murdoch's patent in New Zealand
  1959. OBSERVED https://en.wikipedia.org/wiki/Dart_gun and https://teara.govt.nz/en/biographies/6m12/murdoch-colin-albert/print
- Speed: captive deer took 5.15 +/- 4.08 MINUTES on average to go down in one 1975 study.
  OBSERVED https://pubmed.ncbi.nlm.nih.gov/1176350/
- Spies: CIA testimony, 16 Sept 1975. The Agency asked for a hand-held dart launcher against GUARD DOGS; for people
  "success was never achieved", because a safe incapacitating amount is larger than a lethal one.
  OBSERVED https://www.intelligence.senate.gov/wp-content/uploads/2024/08/sites-default-files-94intelligence-activities-i.pdf
- Consequence: the dog is the historically honest target. On humans we sell it as comic licence and say so in the codex.

**MIL-4 — Sentry dog and patrol dog are different animals, and the change falls inside our campaign.**
- A sentry dog, once sent, would not stop until it bit and the handler took it off: "like a bullet once fired". The patrol
  dog attacks on command and can be called off; the US Air Force adopted it in 1969.
  OBSERVED https://vspa.com/k9/hist-vietnam.htm
- US Army rule: a challenge is given before a dog is released. OBSERVED (search excerpt) https://irp.fas.org/doddir/army/ar190-12.pdf
- A patrol dog "does not fear an armed person and, if fired at, will pursue and attack": no suppression for dogs.
  OBSERVED https://globalsecurity.org/military/library/policy/army/fm/19-10/Ch11.htm
- Over 1,000 dogs lived in the Berlin border strip. OBSERVED https://thewallmuseum.com/en/animals-on-the-border-patrol/

**MIL-5 — Ticking bombs are clockwork; silent ones are the scary ones.**
- British wartime time pencils made no sound at all. OBSERVED https://en.wikipedia.org/wiki/Pencil_detonator
- Clockwork delays did tick, but bomb disposal men needed a stethoscope to hear it.
  OBSERVED https://www.dangeruxb.co.uk/bomb-disposal-tools.html
- Red digits are a 1970s object: the first LED watch went on sale in 1972.
  OBSERVED https://americanhistory.si.edu/collections/nmah_1173538
- From 1972 the British Army preferred to send a robot. OBSERVED https://en.wikipedia.org/wiki/Wheelbarrow_(robot)
- The last-second defusal is cinema: the 1964 Fort Knox countdown stops at 003 or 007 depending on the print.
  OBSERVED https://imdb.com/title/tt0058150/alternateversions
- A tick that grows as you approach (G2) is good comics and false history. Keep it, as licence.

**MIL-6 — Muzzle flash is several flashes.** Glow, primary, intermediate (a reddish disc), then a secondary flash: a large
white-yellow ball when leftover gas burns in the air. OBSERVED https://en.wikipedia.org/wiki/Muzzle_flash
- The secondary ball is sporadic, and more frequent with short barrels and rapid fire.
  OBSERVED https://www.nra.org/news/new-dragons-managing-muzzle-flash-from-today-s-suppressors
- A flash hider mainly protects the SHOOTER's night vision. OBSERVED https://en.wikipedia.org/wiki/Muzzle_flash_suppressor
- Today every gun shares one colour (fx.rs `FxInk::Flash`), one size rule (0.2 + loudness x 0.22) and one light:
  120k/140k lm, range 9/7 m, 0.07 s (render.rs:1411-1475). OBSERVED
- I found no solid source for weather changing flash COLOUR. Treat that part of C1 as art direction. INFERRED

**MIL-7 — Shooting a gun out of a hand happened once, famously, and it broke the gun.** Columbus, Ohio, 16 Aug 1993: a
police sniper, 82 yards, prone, scoped, at a seated man. The revolver came apart.
OBSERVED https://www.dispatch.com/story/news/crime/2015/02/01/columbus-sniper-one-amazing-shot/985803007/

**MIL-8 — Errors already in our code** (all OBSERVED, all cheap)
- M5, East Berlin 1972: slot-1 guards resolve to `ar556` (skill.rs:116; l05_railyard.rs:123-133). The real railway police
  trained with Kalashnikov-pattern rifles and the Makarov: https://transportpolizei.de/transportpolizei-einsatzkompanien-bereitschaften.html
- M2, Riviera 1959: garden-party guards carry `ar762` (skill.rs:117; l02_villa.rs:128-133). Give them p765 / smg9s.
- M11, 2014: wardrobe.rs has no arm for mission 11, so the agent AND the lair guards wear the era fallback.
- `flash` grenade is `era_from` 1950 (weapons.rs:295) and sits in the 1960s loadout (weapons.rs:369). First public use was
  Mogadishu, 1977: https://slate.com/news-and-politics/2004/10/what-s-a-stun-grenade.html . Set 1977; 1960s get `smoke`.
- The silenced .22 is heard at only 1.5 m (0.35 x 0.15 loudness through `audible_radius`), quieter than a walk (5.9 m).
  With that number no player ever needs the knife. No silencer is silent. See MIL-12.
- `choose()` can only raise the alarm in state Alerted, never in Combat (behaviour.rs:92-114). "Straight to the alarm"
  is impossible today once the enemy has seen the player.

**MIL-9 — Do not build ranks on "only 15-25 % of soldiers fired".** Marshall's figure (1947) has no surviving data behind
it. OBSERVED https://gwern.net/doc/history/s-l-a-marshall/1988-spiller.pdf . The defensible difference is FIRE DISCIPLINE:
trained men withheld fire on purpose. OBSERVED https://canadianmilitaryhistory.ca/wp-content/uploads/2012/03/4-Engen-Marshall-under-fire.pdf

(Read as search excerpts only, not full pages: IMDb, transportpolizei.de, AR 190-12, Spiller. Everything else was opened.)

## 2. My DECODE rows, rewritten

**MIL-10 — D3 Ranks.** Definition: `Rank { Recruit, Regular, Elite }`, a second axis beside `Role`. Rank changes the
DECISION first, the numbers second, and is readable at 15 m.

| Parameter | Recruit | Regular | Elite |
|---|---|---|---|
| `aim` multiplier on Skill.aim (cap 0.9) | 0.70 | 1.00 | 1.35 |
| `reaction_mult` multiplier | 1.40 | 1.00 | 0.75 |
| move speed multiplier | 0.95 | 1.00 | 1.10 |
| freeze on first confirmed sight, s | 1.5-2.5 | 0.5-0.9 | 0 |
| challenge length, s | 2.5-3.5 | 1.5-2.5 | 0.6-1.0 |
| weapon during challenge | aimed, muzzle shaking | ready, then aimed | ready, half behind cover |
| chance to fire at a shadow or noise | 20 % | 3 % | 0 % |
| first act after contact | shoots or shouts | cover, shout, then alarm if < 25 m | straight to alarm if path < 40 m |
| while one runs to the alarm | nobody covers him | 1 covers | 1 covers, others flank |
| when disarmed | 60 % surrender / 40 % flee | nearest weapon < 10 m | nearest weapon < 15 m, else melee |

Mix per level: early M1-M3 50/40/10 %, middle M4-M7 30/50/20, late M8-M11 20/45/35. Officers and snipers are never Recruit.
At most ONE alarm runner at a time. Dogs and civilians have no rank.
Acceptance: unit test, 200 seeds: median sight-to-alarm-touch at 20 m is Elite < Regular < Recruit, with Elite <= 60 % of
Recruit; `choose()` can return RaiseAlarm in Combat for Elite; telemetry `ai_rank_{recruit,regular,elite}` matches the mix.

**MIL-11 — Rank marks per mission** (one headgear change + one block >= 12 cm on chest, arm or shoulder; colours not alone)

| M | Recruit | Regular | Elite |
|---|---|---|---|
| 0 1965 | bare helmet | helmet, 2 chevrons | cap, 3 chevrons |
| 1 1954 | wool cap, civilian coat, armband | mountain cap, dark unpicked patches | white smock, cap with metal badge |
| 2 1959 | white jacket, no flower | white jacket, red flower | black tuxedo, opal pin |
| 3 1963 | plain white hard hat | hard hat, 1 black band | black beret, black belt and holster |
| 4 1968 | bare head, striped jersey | sailor cap, neckerchief | dark suit, sunglasses |
| 5 1972 | field cap, plain shoulder cord | peaked cap, 2 loops | peaked cap, crossbar + star, belt |
| 6 1977 | flat cap, docker overalls | leather jacket | suit jacket, open collar, gold chain |
| 7 1985 | bandana, mixed kit | boonie, full tiger stripe | beret, chest webbing, red scarf |
| 8 1988 | knit cap, no vest | vest | vest + radio headset, gloves |
| 9 1997 | loud print shirt | black suit | black suit, red tie, gold watch |
| 10 2010 | cap, no carrier | cap + plate carrier | helmet + headset + carrier |
| 11 2014 | grey foul-weather shell | + orange arm band | black shell, helmet, 2 orange bands |

M5's shoulder pieces and M9's numbered grades are OBSERVED (MIL-2); the other rows are INFERRED design.
Acceptance: line-up capture of 3 ranks per mission; at 15 m, no HUD, a juror sorts them right in >= 9 of 12 missions.

**MIL-12 — E1 Knife.** Definition: slot-free tool on its own key; one state machine, four context verbs. One verb prompt at
a time, priority: defuse > cut rope > take hostage (hold) > silent takedown (tap).

| Verb | Reach / arc | Time | Noise (loudness) | Fails when |
|---|---|---|---|---|
| Takedown | 1.3 m, rear 120 deg, target below Alerted | 1.4 s | 0.10 (3.5 m) | target turns: he blocks, 0.8 s shove |
| Frontal slash | 1.4 m | 0.6 s | 0.25 | never kills an Alerted Regular or Elite in one hit |
| Hostage | 1.0 m, rear 120 deg | 0.9 s grab, hold up to 20 s | 0.15 | Elite breaks free after 6 s, Recruit never |
| Defuse | 1.2 m | 5 s hold, progress kept in 3 steps | 0.05 | released, hit or stunned |
| Cut rope | 1.2 m | 0.7 s | 0.10 | - |

Hostage effect: Recruits lower weapons, Regulars hold aim and call out, Elites flank for a clear line. Player walks at
50 % speed with a sidearm only. No blood beyond the present comic level, no gore close-up.
Fix with it: suppressed .22 loudness 0.05 -> 0.20 (audible 9 m, was 1.5 m) so the knife has a reason to exist.

Three models, not eleven. Generic names in game; dates are the real types behind them.

| Model | Missions | Real type and date |
|---|---|---|
| Slim double-edged dagger | M0 M1 M3 M4 | British commando dagger, first batch Jan 1941: https://en.wikipedia.org/wiki/Fairbairn-Sykes |
| Fixed utility knife | M5 M7 M11 | AKM wire-cutter bayonet 1959: https://en.wikipedia.org/wiki/6KH3_bayonet ; Austrian field knife 1978: https://sharg.pl/The-History-of-Glock-Knives-From-the-Military-FM78-to-the-Survival-FM81-blog-eng-1784626231.html |
| Folding pocket knife | M2 M6 M8 M9 M10 | civilian folder, right for guests, dockers and plain clothes. INFERRED |

M7 may use a 1966 dagger: https://en.wikipedia.org/wiki/Gerber_Mark_II . M8's heroine has no knife in her dossier: she picks
up a letter opener (folding model, brass colour).
Covert sidearms, for the codex and enemy props only: Welrod 1942-45, last reported 1982
(https://www.nationalmuseum.af.mil/Visit/Museum-Exhibits/Fact-Sheets/Display/Article/196235/welrod-mark-iia-silenced-pistol),
Soviet PB 1967 (https://smallarmsreview.com/guns-of-the-spetsnaz-9mm-pb-silenced-pistol), PSS 1983
(https://en.wikipedia.org/wiki/PSS_silent_pistol). PB fits M5, PSS fits M7-M8. No new gun needed: reuse p22s art.
Acceptance: scenario `w6_knife` runs all verbs; telemetry `knife_{takedown,hostage,defuse,rope}` = 1 each; a bot facing away
10 m off stays Unaware after a takedown; unit test of the reach/arc gate at 1.29 / 1.31 m and 59 / 61 deg.

**MIL-13 — Bomb as set-dressing** (E1 defuse, G2). A closed case with a face, a lamp and a hold prompt. No wires to choose, no
opened interior, nothing instructive. Face by year:

| Missions | Face | Drawn sound |
|---|---|---|
| M1-M4 (to 1968) | round clock dial, one hand | tick |
| M5-M6 (1972-77) | dial; M6 may show red digits | tick |
| M7-M9 (1985-97) | red LED digits, blinking lamp | beep |
| M10-M11 (2010-14) | flat grey screen, digits | beep, then a long tone |

Place at most TWO: M8 roof (crew's charges, 90 s) and M11 silo (120 s). M3 and M7 are the player's own charges: no defusing.
Letter height = 1 + 1.5 x nearness + 1.0 x urgency (nearness 1 at 0 m, 0 at 12 m; urgency 0 -> 1 over the last 30 s), cap 3.0.
Interval 1.0 s, 0.5 s under 30 s, 0.25 s under 10 s. Failure = blast + mission continues with the objective lost.
Acceptance: `bomb_tick_scale` rises monotonically on an approach run and stays <= 3.0; defuse at 5.0 +/- 0.1 s stops it.

**MIL-14 — E3 Disarm.** Definition: a hit on the weapon's own hit box, or on HandR / FingersR (HandL / FingersL for long guns),
makes the enemy drop it.
- Weapon hit: drop chance 100 %, no body damage. Gun is BROKEN if hit by a rifle, shotgun or .357, else 35 % broken. A broken
  gun smokes, cannot be picked up, and reads as bent at 5 m.
- Hand hit: normal damage, drop 100 %, and that hand cannot hold a two-handed gun again. He may draw a sidearm in 1.5-2.5 s
  if his role has one (officers, elites).
- Dropped gun flies 1.5-3 m, clatters (loudness 0.30), stays usable 60 s unless broken.
- Weapon box: model size + 3 cm margin. No aim assist, so it stays a feat. Score: style +50.
Acceptance: a ray through the gun's centre at 10 m drops it in 100 % of 200 seeds with body damage 0; telemetry `disarms_gun`,
`disarms_hand`, `weapon_broken`.

**MIL-15 — E6 Dart gun.** Catalogue id `dart`, name "Tranquilliser dart gun (experimental)", `era_from` 1959.
- Single shot, 0.45 m, 1.4 kg, reload 2.4 s, muzzle 60 m/s, loudness 0.12 (4.4 m), visible drop, useful to 25 m.
- Delay before sleep (comic licence): dog 3 s, light body 5 s, medium 6 s, heavy 8 s; +3 s for an arm or leg hit.
  During the delay he slows, sways and may still shout or reach the alarm: that is the price of the weapon.
- No effect through a vest or plate carrier (M7 heavy, M8, M10 torso), helmet, or on GOLIATH.
- Sleep 90 s. A colleague wakes him in 3 s. The dart stays in the body: whoever finds it goes to Searching.
- Missions: not in M1 (1954, before any such gun). Optional M3-M11; M2 (1959) as an engraved prototype. Slot: replaces
  slot 4 where the loadout is stealthy (M4, M5, M10). 8 darts.
- Codex card must say: "Real darts needed minutes, not seconds. The CIA told the Senate in 1975 that its attempt for humans
  never succeeded." Source MIL-3. No drug names, no amounts.
Acceptance: unit test of the delay table; M1 loadout never contains `dart`; bot at 5 s after a torso hit still moves, at 9 s
is asleep; `dart_sleep`, `dart_woken`, `dart_evidence` telemetry.

**MIL-16 — C1 Muzzle flash table.** Definition: `FlashSpec { shape, core, edge, size_m, light_lm_mult, light_c, fireball_p }`
per catalogue id, multiplied by one weather factor. Size = widest drawn extent in metres. Colours are art choices guided by
MIL-6 (white-yellow ball, reddish disc). INFERRED numbers, ordered by real barrel length, charge and muzzle device.

| id | Shape | Core / edge | Size | Light x | Fireball p |
|---|---|---|---|---|---|
| p22s | none, grey puff | - | 0.06 | 0.05 | 0 |
| p765 | small round | FFE9A8 / F2A03C | 0.16 | 0.35 | 0.02 |
| p9 | round | FFE39A / F08C2E | 0.22 | 0.50 | 0.04 |
| p45 | wide, low | FFD27A / D9642A | 0.26 | 0.50 | 0.03 |
| r357 | ball + 2 side jets at the cylinder | FFF1C4 / F07A24 | 0.34 | 0.80 | 0.15 |
| r357s | big ball + side jets | FFF1C4 / F0641E | 0.46 | 0.95 | 0.35 |
| smg9s, smg9c | round, flickering | FFE39A / F08C2E | 0.24 | 0.50 | 0.05 |
| smg45 | wide, low | FFD27A / D9642A | 0.28 | 0.55 | 0.04 |
| br762 | 5-prong star | FFF0C0 / F59A32 | 0.42 | 1.00 | 0.08 |
| ar762 | ball kicked up-right (slant muzzle, 1959+) | FFDC8A / E8641E | 0.44 | 1.00 | 0.18 |
| ar556 | small 3-prong; 6-slot star from 1967 | FFF6D8 / F7B04A | 0.24 | 0.65 | 0.05 |
| cb556 | 6-slot star, short barrel | FFF6D8 / F59A32 | 0.36 | 0.85 | 0.15 |
| sg12p | long cone | FFE0A0 / EE7A26 | 0.50 | 1.05 | 0.12 |
| sg12d | double cone, very wide | FFE0A0 / E8581A | 0.75 | 1.40 | 0.45 |
| sn762 | narrow spear | FFF0C0 / F2A64A | 0.38 | 0.90 | 0.05 |
| sn338 | T: two side jets (brake) | FFF4D0 / F2A64A | 0.60 | 1.20 | 0.10 |
| am50 | big T + ground dust | FFFFFF / F59A32 | 0.95 | 1.60 | 0.25 |
| gl40 | dull ring, smoke | F0C890 / A06040 | 0.18 | 0.25 | 0 |
| xbow, dart | none | - | 0 | 0 | 0 |

Slant muzzle: https://thefirearmblog.com/blog/2019/03/18/history-and-evolution-of-soviet-russian-ak-muzzle-devices ; 1967
six-slot hider: https://retrorifles.com/m16a1-birdcage-flash-hiders ; short 5.56 barrels bright and loud:
https://en.wikipedia.org/w?title=CAR-15
Fireball = one frame at 1.8 x size in core colour, seeded per shot. First shot of a magazine: p x 2.
Ammunition, not only the gun: service powder carries about 1 % potassium salts that suppress the secondary flash (search
excerpt, https://patents.google.com/patent/US4315785A/en), so give irregulars (M6, M7, M9) fireball p x 1.5 for mixed or old
ammunition (INFERRED). Tracers: US 7.62 and 5.56 tracer burns strontium nitrate, i.e. red, OBSERVED
https://en.wikipedia.org/wiki/Tracer_ammunition ; green for 7.62x39 is the common account (INFERRED). One tracer every 4
rounds for `br762` red and `ar762` green, automatic fire only, never the player's stealth guns.
Weather factor (art direction): clear night size 1.0 light 1.0; rain 0.9 with cooler edge + sparkle; fog 0.8 with a 1.5 m
halo; snow 1.0 with light x 1.25 and blue shadow side; daylight size 0.7, light 0.4.
Acceptance: unit test: all ids have a row, r357s > r357, cb556 > ar556, p22s light <= 0.05; capture sheet 19 ids x 4 weathers
where a juror tells sg12d, ar556, r357 and am50 apart without the HUD.

**MIL-17 — Challenge words and alarm means per mission** (serves D2, D3; LETTER owns the drawing)

| M | Challenge | Alarm means |
|---|---|---|
| 1 | HALT! WER DA? | castle bell rope, wired bell |
| 2 | MONSIEUR? ... HE, VOUS! | house bell; guests' screams |
| 3 | HALT! IDENTIFY! | wall button, klaxon |
| 4 | CHI VA LA? | ship's bell, then klaxon |
| 5 | HALT! STEHENBLEIBEN! | line telephone + signal flare |
| 6 | HE, TOI! | shout, car horn, warehouse bell |
| 7 | ALTO! QUIEN VIVE? | whistle, hand siren |
| 8 | none: radio call first | handheld radio |
| 9 | BIN GO?! | shop alarm button, radio |
| 10 | HANDS! | headset |
| 11 | STOP! IDENTIFY! | headset + wall button |

M5: border sentries carried a plug-in handset for a wired post network, plus signal flares: OBSERVED
https://www.rolandpudimat.de/html/ddr/grenzdienst/grenzdienst.htm . For a rail yard it is INFERRED. Solid-state handheld radios
start in 1962 (https://greenradio.de/htm2/e_moto.htm). The words in M2-M4 and M6-M11 are INFERRED; M9 needs a native check.

## 3. New ideas

- **MIL-18 — Radio-era alarm (M, D3).** From M8 the alarm is a 3 s radio call by the highest rank present. Kill, disarm, stun or
  dart him and it stops. Before M8 it is a place he must run to. One rule makes 1954 and 2014 play differently.
- **MIL-19 — Password (S, D2).** A stolen document gives the night's password. Answering a challenge once per level lowers that
  sentry to Unaware if the player is > 8 m away with no weapon raised. The US manual pairs challenge and password.
- **MIL-20 — Dog doctrine by date (S, E7).** M1-M4: a released dog cannot be recalled and attacks until shaken off or put down.
  M5-M7: the handler can call it back; if the handler is down, the dog returns to him and barks. Leashes 1.5 m patrol,
  9 m search (60 and 360 inch leads: search excerpt of https://archive.org/stream/MManuals/UsafMilitaryWorkingDog_djvu.txt).
  Dogs already stand in M1-M7 only; keep it so.
- **MIL-21 — Missed check-in (M, D3 H1).** Posts report every 120 s (bell, telephone, radio). A dead, sleeping or hostage sentry
  misses his call: one pair comes to look. It gives body-hiding and the 90 s dart a clock.
- **MIL-22 — Signal flare (S, D3 F1).** M5 and M7 Regulars may fire one flare: 20 s of drifting light and moving shadows, which
  feeds D1. Reuses the point-light pool.

## 4. Cut or simplify

- Cut wire-choice puzzles and any opened bomb: wrong tone, no history, needs its own interface.
- Cut per-gun-per-weather art. 19 rows x 5 factors gives the variety; 95 hand-made flashes give nothing more.
- Cut eleven knives: three models.
- Cut dogs from M8-M11: no kennel, no story, and E7 is already the largest item.
- Cut exact rank badges below 12 cm: they vanish at play distance. Draw them in the codex.
- Do MIL-8 first: six corrections, each a few lines, and it stops ranks and knives being tuned on wrong numbers.

ROUND1 DONE
