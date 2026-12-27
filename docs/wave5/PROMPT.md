# Wave 5 — improved prompt (decoded from the owner's request, 2026-12-27)

Combat Operation is a third-person secret-agent shooter told as a living comic book: ten missions from 1954 to 2010,
drawn in ink, halftone and flat colour that change with the era (bande dessinée ligne claire → 70s pulp → 90s manga →
2000s graphic novel), with a slightly funky, tongue-in-cheek spy tone. Wave 5 turns the prototype into a game with a
front end, a training ground, a finale, and physical, readable combat.

## A. Front end and progression
A1 **Main menu** (Bevy UI, comic-cover style): Campaign, Shooting Range, Codex, Settings, Quit.
A2 **Campaign board**: all 11 missions unlocked from the start. Each card is colour-coded by state
    (never played / attempted / completed / completed with all objectives) and shows best time, best score,
    accuracy, kills, headshots, objectives done N/M, deaths, last played.
A3 **Save file**: `~/Library/Application Support/CombatOperation/progress.json` (versioned, written atomically after
    each debrief; a corrupt file is backed up and reset, never a crash).
A4 **Codex**: one page per model (agent outfits, each faction, every weapon, vehicles, the robot): a turning 3-D
    preview of the real in-game model, a Nano Banana Pro concept panel, a faction blurb in the comic's voice, and stats.
A5 **Briefing**: every mission opens on a briefing panel: objective list with icons, map thumbnail with markers, era
    caption. Objectives stay readable in the HUD and are ticked off with a comic "stamp".

## B. Weapons and handling
B1 **Grenade launcher** (break-action, era-appropriate): arcing 40 mm projectile with gravity + drag, a trajectory
    preview while aiming, impact/fuse detonation, blast falloff, fragments, knockback, destruction hooks.
B2 **Weapon pickup** animation (crouch-reach, grab, check) and **weapon swap** (holster/draw).
B3 **Reload animation per weapon class** (pistol mag, revolver speed-loader, SMG, rifle, bolt, shotgun shell by shell,
    launcher break-open), driven by the existing hand-IK, with a magazine prop that drops and stays.
B4 **Barrel heat**: each gun has heat capacity; every shot adds heat; cooling follows Newton's law toward the level's
    ambient temperature (arctic fast, desert slow, rain faster). Heat raises spread and recoil, shows as barrel smoke
    and a red-to-orange glow on the barrel mesh, and over-heat forces a cool-down. Ambient temperature lives in each
    level's definition.
B5 **Ballistics pass**: per-calibre velocity, drop and drag, penetration by material thickness, ricochet at grazing
    angles, tracer every Nth round, and impact decals per material.

## C. Player actions and camera
C1 **Kick**: short-range melee that pushes enemies (stagger/knockdown) and dynamic objects (barrels, boxes, doors).
C2 **Shoulder swap**: camera moves to the left or right shoulder automatically (wall on the aim side, cover edge,
    corner peeks) and on a key; smooth 0.25 s transition, never clipping through walls.
C3 **Interactions**: one context prompt system (doors, pickups, switches, terminals, hostages) with comic speech-tags.

## D. World, levels and physical props
D1 **Altitude**: every map gains real height (ramps, stairs, rooftops, cliffs, ridges, basements) and its walk-grid,
    bot navigation and scripted routes follow it.
D2 **Biome depth**: more layers of set dressing per biome (foreground, mid, skyline), weather and time of day tied to
    effects (dust in the desert, breath and snow in the arctic, steam in the jungle).
D3 **Destructible props**: explosive barrels, wooden ammo crates (spill ammo, then cook off), fuel tanks (shot = leak
    and jet of fire, then explode), each with burning, smoke and chain reactions.
D4 **Glass**: windows crack where hit, then shatter into physics shards; shards stay on the floor and crunch with
    sound and a "KRSSH" effect when walked on.
D5 **Spawn points**: scripted enemy entrances (rappel from a roof, door kick, van unloading, lift doors, parachute
    drop), triggered by zones or objectives with a comic "panel" cut-in.
D6 **Shooting range** level: every weapon laid out on a long table, pop-up and moving targets at 10/25/50/100 m,
    a score board, a timer course and per-weapon stats; it feeds the Codex weapon pages.
D7 **Finale — mission 11, the villain's lair**: a robot enemy with destructible armour plates and dismemberable limbs
    (arm off = it loses that weapon, leg off = it crawls), sparks, oil, a boss health bar and phases.

## E. Comic / manga effects
E1 A larger library of onomatopoeia per event and per era, speed lines, screen-tones, focus lines and panel borders.
E2 **Impact frames**: on big hits, headshots, explosions and kicks, 2-4 frames of inverted ink / colour flash with a
    short hit-stop.
E3 Effects follow the conditions: weather, temperature, material hit, distance and the era palette.

## F. Art pipeline
F1 **Nano Banana Pro** (`google/gemini-3-pro-image` on OpenRouter) generates the concept sheets for characters, factions,
    weapons, props and the robot in the game's comic style, used as Codex panels, as texture/decals and as reference for
    remodelling in code. Every prompt and output is logged in `assets/concept/jobs.jsonl`; budget cap per wave.
F2 Models are improved against those sheets (silhouette, proportions, colour blocks, ink lines) and checked by the
    role jury on captures.

## G. How it is built (swarm contract)
Expert lanes with disjoint file ownership, ring review, independent verifiers, a role jury on captures and a vote
gate per wave, as in waves 1-4 (see `docs/wave4/BRIEF.md`). Every claim is proven with tests, harness telemetry and
screenshots; nothing is reported done without evidence.
