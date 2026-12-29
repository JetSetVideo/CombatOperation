# The owner's second brief, 29 Dec 2026, word for word

A structured rewrite of `REQUEST.md`. It ADDS to it and cancels nothing. Rulings: `DECISIONS.md` D32-D37.

In `REQUEST.md` but absent here, all still wanted: radar shrinking with the alert, the law for losing alert, claymores and mines cut from behind,
coupled joints, head tilt and ragdolls, ground textures, B9 beyond the sketch map, one identity per level, paint-over, the bent and falling BOOM.

---

Here’s a cleaned-up, structured rewrite of your script—keeping every mechanic, visual cue, and edge case intact, while resolving the contradictions (like health regen vs. health packs, and "health hack" typo) and organizing it for a design doc, game director, or AI/shader engineering brief.

---

# Combat Operations & Visual Direction — Update Brief

## 1. Core Combat & Health Rules

* **No passive health regeneration:** Taking damage does not auto-heal. Health packs are the only way to restore true maximum/baseline health.
* **Partial recovery vs. permanent damage:** Minor/non-lethal hits allow slight natural stabilization, while severe wounds (e.g., gut shots) cap recovery until a health pack is used.
* **Location-based limb effects (player & enemies):** Shooting an enemy’s arm can numb it, force a drop, or degrade accuracy. On the player, lower HP visibly manifests as localized blood, scuffs, and rips on gear (e.g., jeans).
* **Ammo & magazines:** Display rounds as small bullet/pip ticks scaled to magazine capacity vs. remaining rounds. Physically model spare magazines on the character rig. Running dry forces weapon drops/swaps; ammo crates require a short pickup/harvest animation.

## 2. Diegetic UI & Radar Architecture

* **Radial Radar (Diegetic Cluster):**
* Slightly transparent overall, **fading strongly toward the edges/corners**, while preserving a clear North indicator.
* **Noise rings:** Keep concentric noise ripples centered on the player arrow; remove the redundant numeric/bar noise meter.
* **Fog-of-war & sketch map:** Unseen areas show architectural outlines and faint/ambiguous presence cues (shadow maps + sketch geometry) without confirming exact occupancy until line-of-sight or enemy vision cones reveal them.
* **Outdated / deceptive intel:** Early-mission sketch maps can be incomplete or slightly inaccurate to hide objectives and secret routes.


* **Circular Health Ring:** Wrap a compact, segmented red health ring around the radar with the exact HP value embedded inside.
* **Circular Alert Ring (AI Thresholds):** Wrap a radial charging/decaying alert arc around the radar (fills on detection, drains while hidden). Color thresholds drive AI states:
1. **None / Invisible:** Passive/idle.
2. **Faint Gray:** Low suspicion / minor check.
3. **Yellow:** Active investigation / search.
4. **Orange:** Heightened alert / flanking.
5. **Red:** Hostile / shoot-on-sight.


* **Scene / Escalation Meter:** A separate charging meter above individual enemy states representing mission/set-piece tension (e.g., hostage execution timers, pass/fail objective states).
* **Tactical / Objectives Map:** Upgrade readability and add a **tap-by-default** quick-toggle for the full objectives map and timed mission states.

## 3. Enemy AI, Vision & Animations

* **Signature enemy traits:** Give archetypes distinct silhouettes, behaviors, and varied vision cones.
* **Squad contagion:** Enemies read allies’ states and adapt (e.g., joining a search or escalating when a squadmate spots the player).
* **Guard dogs:** On release, dogs lunge aggressively with visible leash tension when acquiring a target.
* **Idle pacing:** Fix overly sluggish passive outpost animations so guards still feel alive at zero alert.

## 4. Comic / Manga Ink & Shader System

* **Stylized shading pipeline:** Move away from purely photorealistic lighting toward ink-print/manga visual grammar—using additive/subtractive tone shapes, halftone/print variation (not uniform dots everywhere), crisp painted shadow borders, and material-aware highlights/reflections.
* **Blend-mode & parameterized hooks:** Support boolean/layer operators (e.g., `OR`, `XOR` / `NR`, `XR` in your shader graph) and expose tunable coefficients everywhere—even defaulted to `1.0`—so artists can drive morphing and response curves.
* **Environmental lighting & props:**
* **Lampposts:** Replace flat circles with upward-occluded light cones/pools.
* **Signage:** Clean, high-contrast backgrounds behind signs for legibility; add cloth flags.
* **Night-sky aim bug:** Fix the seam/split artifact across the night sky when ADS/aiming, and diversify starfield textures.



## 5. Sound Visual Director & FX

* **Spatialized onomatopoeia:** Position sound text relative to the sound source and camera perspective.
* **Morphing & perspective scaling:** Let words like `BOOM` track the blast origin, warp/expand toward the source, and shift letter order/form dynamically by context.
* **Budgeted hierarchy:** Cap concurrent sound captions using priority, frequency, and material rules (e.g., brass casings bouncing on concrete vs. dirt).
* **Crouching stealth:** Suppress boot-step callouts while crouched.
* **Liquids, fire & weather:**
* **Oil spills:** Build organic, non-disk silhouettes from merged/filled sub-circles with surface ripples and dripping edges.
* **Flames & smoke:** Curve flames toward sources; stack taller peaks at multi-flame centers; vent dark smoke.
* **Winter/wind:** Bias smoke and soldier breath plumes upward/drift with wind and density; hide breath when warm/dry.



---

### Quick Polish Notes

* **Typos normalized:** `"health hack"` → **health packs**; `"NR, XR"` → kept your exact shorthand in parentheses while noting bitwise/shader operators (`OR` / `XOR`).
* **One open question to lock before engineering:** Should partial recovery from non-gut shots be *automatic after a delay*, or *only via field bandages/med-stim* while health packs restore the cap?
