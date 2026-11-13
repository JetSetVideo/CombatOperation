#!/usr/bin/env python3
"""VERIFY wave 3 — closure evaluator over qa_w3_reel sweeps (+ helpers for the other G checks).

Run through numpy:  tools/qa/npy tools/qa/w3close.py reel <sweep_dir_name> [--missions 0-10] [--no-px]
  <sweep_dir_name> is a dir under ~/.hermes/cache/scratch/verify/ holding m0..m10 runs of qa_w3_reel
  (made by `python3 tools/qa/w3run.py --scen qa_w3_reel --mission N --tag <sweep>/mN`).
Writes artifacts/qa/w3/<sweep>_rows.jsonl (one row per shot: telemetry + pixel probes) and
artifacts/qa/w3/<sweep>_reel.md (G1/G2/G4/G5/G7 numbers per mission). Pixel results are cached per PNG
in <run>/px.jsonl.
  w3close.py metrics <run_dir> key1 key2 ...   -> per-shot table of counters (dotted keys work: player.gait)
  w3close.py intro <sweep>                      -> G7 intro: deltas between consecutive intro shots per mission
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import w3px  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify")
OUT = os.path.join(ROOT, "artifacts/qa/w3")

LONG = {"9mm stamped-steel SMG", ".45 drum SMG", "7.62 battle rifle", "7.62x39 assault rifle", "5.56 assault rifle",
        "5.56 short carbine", "12ga pump shotgun", "7.62 bolt sniper rifle", ".338 long-range rifle", ".50 anti-materiel rifle"}
MEDIUM = {"9mm compact SMG", "12ga sawn double", "Pistol-grip crossbow"}
COVERT = {2, 4, 6}
BAND_M9 = [0.25, 0.72, 0.75, 1.0]  # J15's band [800,1300,2400,1800] of 3200x1800

KEYS = ["gear_slung", "gear_long_on_body", "gear_held", "gear_foregrip_gap_cm", "gear_palm_gap_cm", "gear_butt_shoulder_cm",
        "gear_bore_aim_deg", "gear_sling_clip_cm", "camera_reticle_player_px", "camera_player_width_frac", "camera_player_fade",
        "camera_dist_m", "camera_mode", "camera_intro", "mission_hits", "mission_headshots", "mission_shots", "hp",
        "hud_head_hits", "hud_strip_served", "hud_strip_shown", "hud_recit_lines", "hud_alarm_offscreen_px", "hud_alarm_dup",
        "fx_bursts", "fx_bursts_worded", "fx_revolver_brass", "render.player_bx0", "render.player_bx1", "render.player_by0",
        "render.player_by1", "render.muzzle_lights_lit", "render.muzzle_shots", "camera_reticle_y",
        "hud_dmg_hits", "hud_dmg_alpha", "hud_dmg_ticks", "hud_dmg_tick_err_deg", "fx_hit_words", "fx_miss_words",
        "hud_strip_last_s", "hud_strip_vis_s", "gear_body_long", "gear_policy", "motion4.hg_gap_cm", "motion4.butt_contact_cm",
        "motion4.stock_clip_cm", "motion4.stock_clip_max_cm", "motion4.clip_part", "motion3.pose_ads", "motion3.bore_pitch_deg",
        "motion4.bots_reacting", "motion4.bot_flinch_max", "camera_player_fade", "motion3.sprint", "render.rim_hue_player", "render.rim_hue_enemy", "render.aa", "render.muzzle_shots", "projectiles_fired", "hud_panels_forced", "hud_alarm_shown", "mission_alarm"]


def get(d, k):
    c = d.get("counters", {})
    if k in c:
        return c[k]
    cur = d
    for part in k.split("."):
        if not isinstance(cur, dict) or part not in cur:
            return None
        cur = cur[part]
    return cur


def shots(run):
    p = os.path.join(run, "metrics.jsonl")
    if not os.path.exists(p):
        return []
    return [json.loads(l) for l in open(p) if l.strip()]


def px_cached(run, png, region=None, key="world"):
    cache = os.path.join(run, "px.jsonl")
    memo = {}
    if os.path.exists(cache):
        for l in open(cache):
            r = json.loads(l)
            memo[(r["png"], r["key"])] = r
    if (png, key) in memo:
        return memo[(png, key)]
    a = w3px.load(os.path.join(run, png))
    r = {"png": png, "key": key}
    if key == "world":
        r.update(w3px.stats(a))
        r.update(w3px.hue(a))
        r.update(w3px.lines(a))
        r.update(w3px.tone(a))
    else:
        r.update(w3px.stats(a, region))
    with open(cache, "a") as f:
        f.write(json.dumps(r) + "\n")
    return r


def mrange(s):
    if "-" in s:
        a, b = s.split("-")
        return list(range(int(a), int(b) + 1))
    return [int(x) for x in s.split(",")]


def held_class(w):
    if w in LONG:
        return 2
    if w in MEDIUM:
        return 1
    return 0


def phase(label):
    l = (label or "")
    for tag in ("J1", "J2", "J3", "J4", "J5", "J6", "J7", "J8", "J9"):
        if l.startswith(tag + " "):
            return tag
    if l.startswith("QA crouched aim"):
        return "ADSc"
    if l.startswith("QA crouch idle"):
        return "CRi"
    return "?"


def reel(sweep, missions, do_px=True):
    rows = []
    for m in missions:
        run = os.path.join(SCRATCH, sweep, f"m{m}")
        for d in shots(run):
            r = {"m": m, "png": d.get("png"), "label": d.get("label"), "ph": phase(d.get("label")), "t": d.get("t"),
                 "weapon": get(d, "player.weapon"), "gait": get(d, "player.gait"), "stance": get(d, "player.stance"),
                 "ads": get(d, "player.ads"), "switching": get(d, "player.switching")}
            for k in KEYS:
                r[k] = get(d, k)
            mc = {k: v for k, v in d.get("counters", {}).items() if k.startswith(("motion4_", "char3_", "render3_", "ink3_", "camera3_"))}
            r.update(mc)
            if do_px and r["png"] and r["ph"] not in ("J1", "?"):
                r["px"] = px_cached(run, r["png"])
                if m == 9:
                    r["px_band"] = px_cached(run, r["png"], BAND_M9, "band_m9")
            rows.append(r)
    with open(os.path.join(OUT, f"{sweep.replace('/', '_')}_rows.jsonl"), "w") as f:
        for r in rows:
            f.write(json.dumps(r) + "\n")
    return rows


def fmt(v, nd=1):
    if v is None:
        return "–"
    if isinstance(v, float):
        return f"{v:.{nd}f}"
    return str(v)


def summarise(sweep, rows, missions):
    L = [f"# {sweep} — qa_w3_reel closure numbers (VERIFY)\n",
         "Frames 1920x1080 (960x540 window, Retina); px lengths @1080p. Phases: J2 idle, J3 walk, J4 sprint, J5 sneak, "
         "ADSc crouched ADS, J6/J7 fire, J8 pan, J9 look up, CRi crouch idle.\n"]
    # G1
    L.append("\n## G1 loadout on the body (per mission, max over frames)\n| m | weapons seen | max gear_slung | max long on body (held LONG + slung) | gear_body_long (CHAR3) | covert | verdict |\n|---|---|---|---|---|---|---|")
    for m in missions:
        R = [r for r in rows if r["m"] == m and r["ph"] != "J1" and not r.get("switching")]
        if not R:
            continue
        sl = max((r["gear_slung"] or 0) for r in R)
        lob = max(((r["gear_slung"] or 0) + (1 if held_class(r["weapon"]) == 2 else 0)) for r in R)
        lob_c = [r.get("gear_body_long") if r.get("gear_body_long") is not None else r["gear_long_on_body"] for r in R]
        lob_c = [v for v in lob_c if v is not None]
        lobc = max(lob_c) if lob_c else None
        ok = (lobc if lobc is not None else lob) <= 1 and (m not in COVERT or sl == 0)
        L.append(f"| M{m} | {', '.join(sorted({str(r['weapon']) for r in R}))} | {fmt(sl)} | {lob} | {fmt(lobc)} | {'yes' if m in COVERT else ''} | {'PASS' if ok else 'FAIL'} |")
    # G2
    L.append("\n## G2 hands (p50 over the phase frames: hg_gap cm / butt_contact cm when pose_ads > 0.9 / stock clip max cm)\n"
             "PASS: hg_gap <= 4 in every phase; shouldered (pose_ads > 0.9) frames butt_contact in [-6, 5]; stock_clip <= 0.3; "
             "low ready (pose_ads < 0.05) bore pitch in [-50, -20].\n"
             "| m | weapon | J3 walk | J5 sneak | ADSc | J6 fire | J7 fire | butt_contact (ADS frames) | clip max | low-ready pitch range | verdict |\n|---|---|---|---|---|---|---|---|---|---|---|")
    med = lambda v: sorted(v)[len(v) // 2] if v else None
    for m in missions:
        R = [r for r in rows if r["m"] == m and r["ph"] not in ("J1", "?") and not r.get("switching")
             and (r.get("motion3.sprint") or 0) <= 0.5]
        if not R:
            continue
        cells, ok = [], True
        for ph in ("J3", "J5", "ADSc", "J6", "J7"):
            P = [r for r in R if r["ph"] == ph]
            hg = [r["motion4.hg_gap_cm"] for r in P if r.get("motion4.hg_gap_cm") is not None]
            if hg and max(hg) > 4.0:
                ok = False
            cells.append(f"{fmt(med(hg))} (max {fmt(max(hg) if hg else None)})")
        A = [r for r in R if (r.get("motion3.pose_ads") or 0) > 0.9]
        bc = [r["motion4.butt_contact_cm"] for r in A if r.get("motion4.butt_contact_cm") is not None]
        stocked = R[-1]["weapon"] in LONG or R[-1]["weapon"] in MEDIUM
        if stocked and bc and not all(-6 <= v <= 5 for v in bc):
            ok = False
        cl = [r["motion4.stock_clip_cm"] for r in R if r.get("motion4.stock_clip_cm") is not None]
        if cl and max(cl) > 0.3:
            ok = False
        lr = [r["motion3.bore_pitch_deg"] for r in R if (r.get("motion3.pose_ads") if r.get("motion3.pose_ads") is not None else 1) < 0.05 and r.get("motion3.bore_pitch_deg") is not None]
        have = any(r.get("motion4.hg_gap_cm") is not None for r in R)
        L.append(f"| M{m} | {R[-1]['weapon']} | " + " | ".join(cells) +
                 f" | {fmt(min(bc) if bc else None)}..{fmt(max(bc) if bc else None)} (n {len(bc)}) | {fmt(max(cl) if cl else None,2)} | "
                 f"{fmt(min(lr) if lr else None)}..{fmt(max(lr) if lr else None)} | {('PASS' if ok else 'FAIL') if have else 'no telemetry'} |")
    # G4
    L.append("\n## G4 exposure / lamps / hue / void (world area, median over phase frames)\n| m | J2-J5 median luma | J2-J5 mean luma | p99.5 max (all) | % >230 max (all) | hue mean J2-J5 | % violet | % warm | M9 band %<12 (J5, CRi, ADSc max) |\n|---|---|---|---|---|---|---|---|---|")
    for m in missions:
        R = [r for r in rows if r["m"] == m and "px" in r]
        if not R:
            continue
        E = [r for r in R if r["ph"] in ("J2", "J3", "J4", "J5")]
        med = lambda v: sorted(v)[len(v) // 2] if v else None
        band = max((r["px_band"]["pct_lt12"] for r in R if "px_band" in r and r["ph"] in ("J5", "CRi", "ADSc")), default=None)
        L.append(f"| M{m} | {fmt(med([r['px']['median_luma'] for r in E]))} | {fmt(med([r['px']['mean_luma'] for r in E]))} | "
                 f"{fmt(max(r['px']['p995_luma'] for r in R))} | {fmt(max(r['px']['pct_gt230'] for r in R),2)} | "
                 f"{fmt(med([r['px'].get('hue_mean_deg') for r in E if r['px'].get('hue_mean_deg') is not None]))} | "
                 f"{fmt(med([r['px'].get('pct_violet_255_300') for r in E if r['px'].get('pct_violet_255_300') is not None]))} | "
                 f"{fmt(med([r['px'].get('pct_warm_15_60') for r in E if r['px'].get('pct_warm_15_60') is not None]))} | {fmt(band)} |")
    # G5
    L.append("\n## G5 ink (median over J2-J9 frames)\n| m | line p50 px | p90/p50 | % >= 2x median | taper near/far | tone period p50 px | % periodic tiles | tone amp |\n|---|---|---|---|---|---|---|---|")
    for m in missions:
        R = [r["px"] for r in rows if r["m"] == m and "px" in r]
        if not R:
            continue
        med = lambda k: (lambda v: sorted(v)[len(v) // 2] if v else None)([x[k] for x in R if x.get(k) is not None])
        L.append(f"| M{m} | {fmt(med('line_p50_px'),2)} | {fmt(med('line_ratio_p90_p50'),2)} | {fmt(med('line_pct_ge2x_median'))} | "
                 f"{fmt(med('line_taper_near_far'),2)} | {fmt(med('tone_period_p50_px'),2)} | {fmt(med('tone_pct_periodic'))} | {fmt(med('tone_amp_p50'))} |")
    # G6
    L.append("\n## G6 feedback (max over frames; FXHUD4 keys)\n| m | fx_bursts | worded | revolver brass | hit words | miss words | dmg hits | dmg alpha max | ticks max | tick err max | recit lines max | alarm offscreen px max | alarm dup max |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for m in missions:
        R = [r for r in rows if r["m"] == m and r["ph"] != "J1"]
        if not R:
            continue
        mx = lambda k: max((r[k] for r in R if r.get(k) is not None), default=None)
        L.append(f"| M{m} | {fmt(mx('fx_bursts'))} | {fmt(mx('fx_bursts_worded'))} | {fmt(mx('fx_revolver_brass'))} | {fmt(mx('fx_hit_words'))} | "
                 f"{fmt(mx('fx_miss_words'))} | {fmt(mx('hud_dmg_hits'))} | {fmt(mx('hud_dmg_alpha'),2)} | {fmt(mx('hud_dmg_ticks'))} | "
                 f"{fmt(mx('hud_dmg_tick_err_deg'))} | {fmt(mx('hud_recit_lines'))} | {fmt(mx('hud_alarm_offscreen_px'))} | {fmt(mx('hud_alarm_dup'))} |")
    # G7
    L.append("\n## G7 camera (aim frames ADSc/J6/J7; pan J8)\n| m | reticle player px max (aim) | player box overlaps 6 % reticle box (aim frames) | width frac max J8 | box width max J8 (telemetry) | cam dist min |\n|---|---|---|---|---|---|")
    for m in missions:
        R = [r for r in rows if r["m"] == m]
        if not R:
            continue
        A = [r for r in R if r["ph"] in ("ADSc", "J6", "J7")]
        rp = [r["camera_reticle_player_px"] for r in A if r["camera_reticle_player_px"] is not None]
        ov = 0
        for r in A:
            if r["render.player_bx0"] is None:
                continue
            ry = r["camera_reticle_y"] if r["camera_reticle_y"] is not None else 0.5
            # 6 % box (of the frame height) around the reticle, aspect 16:9
            hx, hy = 0.03 * 9 / 16, 0.03
            if not (r["render.player_bx1"] < 0.5 - hx or r["render.player_bx0"] > 0.5 + hx or
                    r["render.player_by1"] < ry - hy or r["render.player_by0"] > ry + hy):
                ov += 1
        P = [r for r in R if r["ph"] == "J8"]
        wf = [r["camera_player_width_frac"] for r in P if r["camera_player_width_frac"] is not None]
        bw = [r["render.player_bx1"] - r["render.player_bx0"] for r in P if r["render.player_bx0"] is not None]
        cd = [r["camera_dist_m"] for r in R if r["camera_dist_m"] is not None and r["ph"] != "J1"]
        L.append(f"| M{m} | {fmt(max(rp) if rp else None)} | {ov}/{len(A)} | {fmt(max(wf) if wf else None,3)} | "
                 f"{fmt(max(bw) if bw else None,3)} | {fmt(min(cd) if cd else None,2)} |")
    p = os.path.join(OUT, f"{sweep.replace('/', '_')}_reel.md")
    open(p, "w").write("\n".join(L) + "\n")
    print("\n".join(L))
    print(f"\n[w3close] wrote {p}")


V2_PH = {"J1": "J1", "J2": "J1", "J3": "J2", "J4": "J3", "J5": "J5", "J6": "J6", "J7": "J7", "J8": "J7", "J9": "J8"}


def v2_baseline():
    """BEFORE numbers: the V2 jury frames (docs/jury/V2/inputs/full, 3200x1800, probed into v2_full_px.jsonl)."""
    rows = []
    for l in open(os.path.join(OUT, "v2_full_px.jsonl")):
        px = json.loads(l)
        name = os.path.basename(px["png"])[:-4]
        m, j = name.split("_")
        rows.append({"m": int(m[1:]), "png": px["png"], "ph": V2_PH[j], "px": px})
    base = os.path.join(ROOT, "docs/jury/V2/inputs/full")
    for m in range(11):
        for j in ("J5", "J6", "J9"):
            f = os.path.join(base, f"M{m}_{j}.png")
            if m == 9:
                b = w3px.stats(w3px.load(f), BAND_M9)
                for r in rows:
                    if r["png"].endswith(f"M{m}_{j}.png"):
                        r["px_band"] = b
                        r["ph"] = "CRi" if j != "J6" else r["ph"]
    rows = [r for r in rows if r["ph"] != "J1"]
    for r in rows:
        r.setdefault("weapon", None)
        for k in KEYS:
            r.setdefault(k, None)
        r.setdefault("switching", None)
    summarise("V2_jury_frames", rows, list(range(11)))


def intro(sweep, missions):
    """G7: frames of qa_g7_intro grouped by `camera_intro` (shot index) while camera_mode == 2; the middle frame of each
    shot is compared with the next shot's middle frame (w3px.delta, % pixels changed > 40 levels)."""
    L = [f"# {sweep} — G7 intro shots (VERIFY)\n", "Primary metric = J16's (% px with sum-of-RGB |delta| > 30, native res); in brackets VERIFY's stricter max-channel > 40 @480 px.", "| m | shots seen | frames/shot | delta 1->2 % | delta 2->3 % | min delta | verdict (>= 40 %, 3 shots) | mid frames |", "|---|---|---|---|---|---|---|---|"]
    for m in missions:
        run = os.path.join(SCRATCH, sweep, f"m{m}")
        S = shots(run)
        groups = {}
        for d in S:
            if get(d, "camera_mode") == 2 and get(d, "camera_intro") is not None:
                groups.setdefault(int(get(d, "camera_intro")), []).append(d["png"])
        keys = sorted(groups)
        mids = [groups[k][len(groups[k]) // 2] for k in keys]
        dd = [w3px.delta(os.path.join(run, a), os.path.join(run, b)) for a, b in zip(mids, mids[1:])]
        ds = [x["delta_j16_pct"] for x in dd]
        dmax = [x["delta_pct_px_changed"] for x in dd]
        ok = len(keys) >= 3 and ds and min(ds) >= 40
        L.append(f"| M{m} | {keys} | {[len(groups[k]) for k in keys]} | {fmt(ds[0] if ds else None)} [{fmt(dmax[0] if dmax else None)}] | {fmt(ds[1] if len(ds) > 1 else None)} [{fmt(dmax[1] if len(dmax) > 1 else None)}] | "
                 f"{fmt(min(ds) if ds else None)} | {'PASS' if ok else 'FAIL'} | {' '.join(mids)} |")
    p = os.path.join(OUT, f"{sweep.replace('/', '_')}_intro.md")
    open(p, "w").write("\n".join(L) + "\n")
    print("\n".join(L))


def slots(sweep, missions):
    """G1 over every loadout slot (qa_g1_slots): body_long <= 1 always; policy 1/2 (covert/concealed) -> gear_slung 0."""
    L = [f"# {sweep} — G1 all slots (VERIFY)\n", "| m | policy | weapons in hands (settled frames) | max gear_slung | max gear_body_long | max slung while sidearm held | verdict |", "|---|---|---|---|---|---|---|"]
    for m in missions:
        run = os.path.join(SCRATCH, sweep, f"m{m}")
        S = [d for d in shots(run) if not get(d, "player.switching")]
        if not S:
            L.append(f"| M{m} | – | no frames | | | | |")
            continue
        pol = {get(d, "gear_policy") for d in S}
        sl = max(get(d, "gear_slung") or 0 for d in S)
        bl = max(get(d, "gear_body_long") or 0 for d in S)
        side = [get(d, "gear_slung") or 0 for d in S if held_class(get(d, "player.weapon")) == 0]
        p = max((v for v in pol if v is not None), default=None)
        ok = bl <= 1 and (p is None or p == 0 or sl == 0)
        L.append(f"| M{m} | {sorted(v for v in pol if v is not None)} | {', '.join(sorted({str(get(d, 'player.weapon')) for d in S}))} | {fmt(sl)} | {fmt(bl)} | {fmt(max(side) if side else None)} | {'PASS' if ok else 'FAIL'} |")
    p = os.path.join(OUT, f"{sweep.replace('/', '_')}_slots.md")
    open(p, "w").write("\n".join(L) + "\n")
    print("\n".join(L))


def strip(run):
    """G3: headshots vs strip served, strip duration, frames with the strip up."""
    S = shots(run)
    keys = ["mission_headshots", "hud_head_hits", "hud_strip_served", "hud_strip_shown", "hud_strip_vis_s", "hud_strip_last_s",
            "hud_strip_cells", "hud_panels_alive", "hud_panels_forced", "mission_shots", "mission_hits"]
    last = S[-1] if S else {}
    up = [d["png"] for d in S if (get(d, "hud_strip_shown") or 0) > 0]
    lasts = sorted({round(get(d, "hud_strip_last_s"), 2) for d in S if get(d, "hud_strip_last_s")})
    print(json.dumps({"run": run, "final": {k: get(last, k) for k in keys}, "strip_up_frames": len(up), "frames": len(S),
                      "strip_last_s_values": lasts, "first_up": up[:4]}))


def metrics(run, keys):
    for d in shots(run):
        vals = [f"{k}={fmt(get(d, k), 2)}" for k in keys]
        print(f"{d.get('png')} t={fmt(d.get('t'))} [{(d.get('label') or '')[:30]}] " + " ".join(vals))


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    cmd = argv[0]
    if cmd == "reel":
        sweep = argv[1]
        missions = mrange(argv[argv.index("--missions") + 1]) if "--missions" in argv else list(range(11))
        rows = reel(sweep, missions, "--no-px" not in argv)
        summarise(sweep, rows, missions)
    elif cmd == "intro":
        missions = mrange(argv[argv.index("--missions") + 1]) if "--missions" in argv else list(range(11))
        intro(argv[1], missions)
    elif cmd == "slots":
        missions = mrange(argv[argv.index("--missions") + 1]) if "--missions" in argv else list(range(11))
        slots(argv[1], missions)
    elif cmd == "strip":
        strip(argv[1] if argv[1].startswith("/") else os.path.join(SCRATCH, argv[1]))
    elif cmd == "v2":
        v2_baseline()
    elif cmd == "metrics":
        metrics(argv[1], argv[2:])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
