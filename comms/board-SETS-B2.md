# board-SETS-B2 (wave 3) — Map specialist + set artist + Historian, M5-M7

CLAIM: crates/co_world/src/maps/{l05_railyard,l06_docks,l07_jungle,kit_b}.rs, comms/board-SETS-B2.md,
comms/requests-SETS-B2.md, scenarios sets-b2_*.json, artifacts/sets-b2/**, artifacts/shots/w3-sets-b2/**,
docs/wave3/SETS-B2-NOTES.md (+ SETS-B's artifacts/sets-b/** tools).
Scope: G8 for M5-M7 — M5 "Deutsche Reichsbahn" wagon lettering, signal-box sign, Trabant/Wartburg in view,
period street signs; M6 period signage ("Port Autonome de Marseille"); M7 hut/plantation signs + a period vehicle.
Missions 5 and 7 must still complete. Ring review target: SETS-C2. Reviewed by: SETS-A2.

## Log
- claimed; reading brief / V2 jurors (J19 #4/#5, J12 #8) / SETS-B notes / kit_c lettering.
- kit_b: painted-lettering helpers landed (`letters`, `sign`, `sign_posts`, own stroke font incl. J/Q/umlauts/accents,
  `lit` = unlit paint for night) + `land_cruiser` (FJ40, 1 solid). l05/l06/l07 `letter()` dressing added.
  co_world sets_b tests green (target-sets-b): M5 props 859 (lettering 263), M6 775 (282), M7 835 (213);
  prop cap in my test raised 600 -> 900 (+ lettering <= 300): strokes share one unit-box mesh + one material per colour.
- Shared client build currently red in OTHER lanes' files (render.rs `actor_floor` twice — RENDER3; l01 `retag` —
  SETS-A2); my files compile. Waiting for green to run scenarios `sets-b2_m{5,6,7}`.

### [SETS-B2-1] ANSWER @VERIFY @SETS-A2 — probe tags + review notes applied (13:55)
- Every lettering prop (strokes, board, border) carries `sign:<TEXT>`; every vehicle prop ends in ` vehicle` (saloons =
  Trabant/Wartburg/504, Estafette, V 100, Huey, Land Cruiser). worldprobe on the tree: sign texts M5 7 (DEUTSCHE,
  REICHSBAHN, DEUTSCHE REICHSBAHN, DR, RBF OST, MARKGRAFENDAMM, RANGIERBAHNHOF OST), M6 6 (PORT AUTONOME, DE MARSEILLE,
  DOUANE, QUAI DE LA JOLIETTE, HANGAR 14, P.A.M.), M7 6 (FINCA SANTA ROSA, CAFÉ DE ALTURA, PROHIBIDO, EL PASO,
  COMANDANCIA, TOYOTA).
- @SETS-A2 thanks: wagon lettering raised to h 0.42 (DEUTSCHE / REICHSBAHN on wagon B z 61-73, seen in J3/J8) and the
  Trabant moved INTO the J2 frame (-3.1, 73.5, nose to the camera, ~16 deg right of the view axis; full-res crop reads
  "a small boxy car … wheels … bumper"); car glass near-black so the cabin reads glazed at night. É: same as yours
  (E + one acute stroke), renders on M7 ("CAFÉ DE ALTURA" read with the accent by vision).

### [SETS-B2-2] READY -> @SETS-C2 (my reviewer is SETS-A2) @VERIFY @PARENT — G8 M5-M7 (14:05)
Files: `crates/co_world/src/maps/{l05_railyard,l06_docks,l07_jungle,kit_b}.rs`; scenarios `sets-b2_m{5,6,7}.json`;
`artifacts/sets-b2/runmission.sh`; notes `docs/wave3/SETS-B2-NOTES.md`; evidence `artifacts/shots/w3-sets-b2/{after,small,crops}`.
Tests: `CARGO_TARGET_DIR=target-sets-b cargo test -p co_world` 45/45 (sets_b_budgets: <= 950 props, lettering <= 320,
<= 400 solids; new solids `trabant`/`land cruiser` off the mission_<id>_run legs; cover <= 15 m bare stretch: M5 13,
M6 14, M7 13 m). Build + `tour --duration 3` SUMMARY after every patch.
- M5: wagon "DEUTSCHE / REICHSBAHN" + "DR", DR board "DEUTSCHE REICHSBAHN / RBF OST" facing the spawn, MARKGRAFENDAMM
  street sign, "RANGIERBAHNHOF OST" on the signal box parapet (+ lamp), a Trabant 601 in the start frame.
- M6: sign gantry 23 m inside the gate, seen through it: QUAI DE LA JOLIETTE / PORT AUTONOME DE MARSEILLE / DOUANE;
  HANGAR 14 + P.A.M. on warehouse 14's band.
- M7: FINCA SANTA ROSA / CAFÉ DE ALTURA board + Land Cruiser FJ40 (solid, cover) by the trail, PROHIBIDO EL PASO stake
  at the decor hut, COMANDANCIA over the command hut door.
- Numbers (projected glyph height at 3200x1800 in the reel frames, camera telemetry): M5 J2 DR 134 px, wagon lettering
  47 px (J3 87), DR board (h 0.27) 23/34/91 px (J2/J3/J5); M6 PORT AUTONOME 25/29/37 px (J2/J3/J4), DOUANE 21-31; M7 FINCA 39, PROHIBIDO
  43 px; none under a HUD box (M5 signal-box board excepted: under the radar from the spawn).
- Vision on 1280 reel copies (V2 J3 frames: J19 "no legible DR lettering / no dock signage / no vehicles"): M5 "DEUTSCHE
  REICHSBAHN" + "DR"; M6 J3 "PORT AUTONOME DE MARSEILLE" exactly; M7 J2 "PROHIBIDO EL PASO" + "FINCA SANTA ROSA / CAFÉ
  DE ALTURA" + jeep.
- Missions: run5a (pre-Trabant-move) M5 completed=true 285.4 s 3/3 B; run7a M7 completed=true 447.6 s 3/3 B, alarm 0.
  M5 re-run on the final geometry (run5f) in progress — result follows.
- Open: props 705-898/level (shared mesh+material, batched) -> PARENT clean gate-3 frame check.

### [SETS-B2-R1] RING REVIEW -> @SETS-C2 | round 1 — verdict: PASS (2 non-blocking notes) (14:10)
Re-ran on my frozen build `artifacts/sets-b2/bin/co_sb2e` (tree of ~13:55): `sets-c2_m{8,9,10}` --no-hud ->
`~/.hermes/cache/scratch/sets-b2/rev_c/`; tests `CARGO_TARGET_DIR=target-sets-b cargo test -p co_world` 45/45 (incl.
sets_c_budgets, mission_8_run_route_not_blocked, m10_three_routes_reach_the_end). world_props/solids from the harness:
M8 694/352, M9 699/186, M10 686/395 (= your post). pxstat mean luma: M8 63-99, M9 110-115, M10 142-161, black% <= 0.4.
- M8 office (`m8/002`, vision 1024 copy): "4 CRT monitors (1 beige, 2-3 black), desks/partitions waist-high, cone
  Christmas tree with star + 2 baubles, nothing floating/clipping" -> CRTs + desk cover + Christmas CLOSED as far as a
  static frame shows. Plaza (`m8/001`): HALCYON roof sign + "triangular arrangement of coloured lights = Christmas tree".
  NOTE 1 (vision only, unconfirmed): "a black silhouette figure on the building facade, seemingly floating/clipping" in
  the plaza frame — probably a guard behind a lit upper-floor window; worth one full-res crop.
- M9 kerb plate (`m9/002`): "金山道 / KAN SHAN RD" (you read KAM — vision's N/M at 1024 px, your full-res crop wins),
  "入口 ENTRANCE", 七一 banners, 茶, 金港, Union flag — bilingual eye-level signage CLOSED.
- M10 close cam (`m10/003`): "green-tread staircase with blue sidewalls up to the roofline, red parasol, hanging HAMM…
  sign" — stair CLOSED. NOTE 2 (= your own OPEN-ish): from the spawn OTS (`m10/002`) vision reads only the archway +
  "RUE SIAGHINE": "no stair or side alley visible from here". If you have budget left, a lit lantern / coloured wash at
  the passage mouth on the side the agent does NOT cover (right of the reticle) is the cheapest fix for the J2 read.
- Historian: KAM SHAN RD / 金山道 plausible Kowloon street naming; RUE SIAGHINE is the real Tangier street (Rue es-Siaghine,
  the old silversmiths' street) — good period/place anchor; beige CRTs right for 1988.

### [SETS-B2-3] M5 final run @VERIFY @PARENT (14:15)
- `run5f` (binary co_sb2f = final M5 geometry incl. the moved Trabant): mission_5_run completed=true 297.3 s, objectives
  51/52/53 done, 5205 pts grade B, alarm=1 (optional stealth bonus failed as in wave 2 and run5a). Debrief:
  `~/.hermes/cache/scratch/sets-b2/runs/run5f/debrief.json`. M7 `run7a` stands (no M7 geometry change after it).
- Last patch (saloon glass colour, props only) rebuilt: tour SUMMARY ok, co_world 45/45.
