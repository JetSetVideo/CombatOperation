#!/usr/bin/env python3
"""VERIFY2 wave 4 — H-item closure evaluator over qa_w4_reel sweeps (telemetry only, stdlib).

  python3 tools/qa/w4close.py reel <sweep> [--missions 0-10]   -> artifacts/qa/w4/<sweep>_reel.md + _rows.jsonl
  python3 tools/qa/w4close.py metrics <run_dir> key1 key2 ...  -> per-shot table (dotted keys: player.weapon)

<sweep> = dir under ~/.hermes/cache/scratch/verify2/ holding m0..m10 runs of qa_w4_reel (jury_reel keys).
Phases come from the shot label prefix (J1..J9). Weapon classes as wave 3 (w3close.LONG/MEDIUM; rest = handgun).
"""
import json
import math
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRATCH = os.path.expanduser("~/.hermes/cache/scratch/verify2")
OUT = os.path.join(ROOT, "artifacts/qa/w4")

LONG = {"9mm stamped-steel SMG", ".45 drum SMG", "7.62 battle rifle", "7.62x39 assault rifle", "5.56 assault rifle",
        "5.56 short carbine", "12ga pump shotgun", "7.62 bolt sniper rifle", ".338 long-range rifle", ".50 anti-materiel rifle"}
MEDIUM = {"9mm compact SMG", "12ga sawn double", "Pistol-grip crossbow"}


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


def mrange(s):
    out = []
    for part in s.split(","):
        if "-" in part:
            a, b = part.split("-")
            out += list(range(int(a), int(b) + 1))
        else:
            out.append(int(part))
    return out


def phase(label):
    label = label or ""
    return label[:2] if label.startswith("J") else label[:6]


def wclass(w):
    if w in LONG:
        return "long"
    if w in MEDIUM:
        return "medium"
    return "handgun"


def pearson(xs, ys):
    n = len(xs)
    if n < 3:
        return None
    mx, my = sum(xs) / n, sum(ys) / n
    sx = math.sqrt(sum((x - mx) ** 2 for x in xs))
    sy = math.sqrt(sum((y - my) ** 2 for y in ys))
    if sx == 0 or sy == 0:
        return None
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / (sx * sy)


def num(v):
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else None


def fmt(v, nd=2):
    if v is None:
        return "-"
    if isinstance(v, float):
        return f"{v:.{nd}f}"
    return str(v)


def first(d, keys):
    for k in keys:
        v = num(get(d, k))
        if v is not None:
            return v
    return None


def eval_mission(run):
    S = shots(run)
    if not S:
        return None
    r = {"n": len(S)}
    w = get(S[-1], "player.weapon")
    r["weapon"] = w
    r["class"] = wclass(w)
    by = {}
    for d in S:
        by.setdefault(phase(d.get("label")), []).append(d)
    play = [d for d in S if phase(d.get("label")) != "J1"]
    # ---- H1 hands / sprint / extension / stock
    gk = "motion4.hg_gap_cm" if wclass(w) == "handgun" else "motion4.fore_gap_cm"
    hg = {p: [num(get(d, gk)) for d in by.get(p, [])] for p in ("J3", "J4", "J5", "J6", "J7")}
    r["h1_hg_max"] = {p: max([v for v in vs if v is not None], default=None) for p, vs in hg.items()}
    spr = by.get("J4", [])
    r["h1_sprint_lean"] = [num(get(d, "motion3.trunk_lean_deg")) for d in spr]
    r["h1_sprint_bore"] = [num(get(d, "motion3.bore_pitch_deg")) for d in spr]
    r["h1_sprint_held"] = [get(d, "gear_held") for d in spr]
    r["h1_sprint_thigh"] = [num(get(d, "motion3.thigh_max_deg")) for d in spr]
    aim = [d for d in play if (num(get(d, "motion3.pose_ads")) or 0) > 0.9]
    r["h1_aim_n"] = len(aim)
    r["h1_aim_ext"] = [first(d, ["motion5.arm_ext", "motion3.arm_ext_r"]) for d in aim]
    r["h1_aim_butt"] = [num(get(d, "motion4.butt_contact_cm")) for d in aim]
    def vals(k, ph):
        return [num(get(d, k)) for p in ph for d in by.get(p, []) if num(get(d, k)) is not None]
    sv = vals("motion5.support_vis_cm", ("J3", "J4", "J5"))
    r["h1_support_vis_min"] = min(sv) if sv else None
    r["h1_support_vis_n_hidden"] = sum(1 for x in sv if x <= -3)
    r["h1_support_vis_n"] = len(sv)
    gv = vals("motion5.gun_vis_pct", ("J3", "J4", "J5"))
    r["h1_gun_vis_min"] = min(gv) if gv else None
    r["h1_aim_pocket"] = [num(get(d, "motion5.butt_pocket")) for d in aim]
    r["h1_aim_eye_bore"] = [num(get(d, "motion5.eye_bore_cm")) for d in aim]
    r["h1_clip_max"] = max([num(get(d, "motion4.stock_clip_cm")) or 0 for d in play], default=None)
    # ---- H2 reticle vs spread
    xs, ys = [], []
    for d in play:
        a, b = num(get(d, "spread")), num(get(d, "hud_reticle_r"))
        if a is not None and b is not None:
            xs.append(a)
            ys.append(b)
    r["h2_r"] = pearson(xs, ys)
    lo = [y for x, y in zip(xs, ys) if x <= 2.0]
    hi = [y for x, y in zip(xs, ys) if x >= 12.0]
    r["h2_ratio"] = (sum(hi) / len(hi)) / (sum(lo) / len(lo)) if lo and hi and sum(lo) > 0 else None
    r["h2_ret_sprint"] = [first(d, ["hud_reticle_drawn", "hud_reticle_vis"]) for d in spr]
    dr = [num(get(d, "hud_reticle_drawn")) for d in play]
    r["h2_drawn_frac"] = (sum(1 for v in dr if v and v > 0) / len(dr)) if dr and any(v is not None for v in dr) else None
    wh = num((S[-1].get("window") or {}).get("h")) or 540.0
    rr = [num(get(d, "hud_reticle_r")) for d in play]
    r["h2_r_max_h"] = max([v for v in rr if v is not None], default=0) / 540.0
    for k in ("hud_strip_hud_off_frames", "hud_dmg_unfed", "hud_dmg_drops"):
        r["h2_" + k] = num(get(S[-1], k))
    r["h2_dmg_hits"] = num(get(S[-1], "hud_dmg_hits"))
    hp = [num(get(d, "hp")) for d in S]
    r["h2_hp_drops"] = sum(1 for a, b in zip(hp, hp[1:]) if a is not None and b is not None and b < a)
    r["h2_strip_frames"] = sum(1 for d in S if (num(get(d, "hud_strip_shown")) or 0) > 0)
    # ---- H4 camera
    def hfrac(d):
        v = num(get(d, "camera_player_height_frac"))
        if v is not None:
            return v
        a, b = num(get(d, "camera_head_row")), num(get(d, "camera_feet_row"))
        return (b - a) if a is not None and b is not None else None
    r["h4_hfrac"] = {p: [hfrac(d) for d in by.get(p, [])] for p in ("J2", "J3", "J5")}
    fire = by.get("J6", []) + by.get("J7", [])
    r["h4_threat"] = [first(d, ["camera_threat_in_shot", "camera_threat_on"]) for d in fire]
    eng = [d for d in fire if num(get(d, "camera_threat_engageable")) == 1]
    r["h4_eng_n"] = len(eng) if any(num(get(d, "camera_threat_engageable")) is not None for d in fire) else None
    r["h4_eng_in"] = sum(1 for d in eng if num(get(d, "camera_threat_in_shot")) == 1)
    r["h4_pitch_j9"] = [first(d, ["camera_pitch_deg"]) for d in by.get("J9", [])]
    r["h4_tilt_j9"] = [num(get(d, "camera_tilt_deg")) for d in by.get("J9", [])]
    sh = [num(get(d, "camera_shoulder")) for d in play]
    sh = [s for s in sh if s is not None]
    r["h4_swaps"] = sum(1 for a, b in zip(sh, sh[1:]) if a * b < 0)
    r["h4_swaps_key"] = num(get(S[-1], "camera_shoulder_swaps"))
    fov_walk = [num(get(d, "camera_fov_deg")) for d in by.get("J3", [])]
    fov_spr = [num(get(d, "camera_fov_deg")) for d in spr]
    fw = [v for v in fov_walk if v is not None]
    fs = [v for v in fov_spr if v is not None]
    r["h4_fov_kick"] = (max(fs) - min(fw)) if fw and fs else None
    # ---- H8 AI
    last = S[-1]
    for k in ("ai_combat_cover_pct", "ai_fire_cover_pct", "ai_fire_offscreen", "ai_dmg_offscreen", "ai_shots_fired",
              "ai_states_combat", "camera_threat_onscreen_pct"):
        r["h8_" + k] = num(get(last, k))
    r["hp_min"] = min([h for h in hp if h is not None], default=None)
    # hp drops vs threat in shot (H8)
    drops = []
    for a, b in zip(S, S[1:]):
        ha, hb = num(get(a, "hp")), num(get(b, "hp"))
        if ha is not None and hb is not None and hb < ha:
            drops.append(first(b, ["camera_threat_in_shot", "camera_threat_on"]))
    r["h8_drops"] = len(drops)
    r["h8_drops_threat_off"] = sum(1 for x in drops if x == 0)
    # ---- H7 char/gear
    def mx(k):
        vs = [num(get(d, k)) for d in play]
        vs = [x for x in vs if x is not None]
        return max(vs) if vs else None
    for k in ("gear_sling_clip_cm", "gear_strap_deltoid_cm", "rig_rag_sink_cm", "rig_rag_sink_after_cm", "gear_bot_fore_gap_max_cm",
              "gear_bot_long_n", "gear_slung", "gear_body_long"):
        r["h7_" + k] = mx(k)
    # ---- H9 heights on J5-J9
    r["h9_y"] = [round(get(d, "player.pos")[1], 2) for d in play if phase(d.get("label")) in ("J5", "J6", "J7", "J8", "J9")
                 and isinstance(get(d, "player.pos"), list)]
    return r


def reel(sweep, missions):
    rows = {}
    for m in missions:
        run = os.path.join(SCRATCH, sweep, f"m{m}")
        e = eval_mission(run)
        if e:
            rows[m] = e
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, f"{sweep.replace('/', '_')}_rows.jsonl"), "w") as f:
        for m, e in rows.items():
            f.write(json.dumps({"mission": m, **e}) + "\n")
    L = [f"# {sweep} — H-item telemetry per mission (qa_w4_reel)\n"]
    L.append("## H1 hands (hg gap max cm per phase; J4 sprint lean/bore/held; aim ext + butt)")
    L.append("| M | weapon | J3 | J4 | J5 | J6 | J7 | sprint lean | sprint bore | held | aim n | ext | butt | clip max |")
    L.append("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for m, e in rows.items():
        h = e["h1_hg_max"]
        L.append(f"| M{m} | {e['weapon']} ({e['class']}) | {fmt(h['J3'])} | {fmt(h['J4'])} | {fmt(h['J5'])} | {fmt(h['J6'])} | {fmt(h['J7'])} | "
                 f"{','.join(fmt(v,1) for v in e['h1_sprint_lean'])} | {','.join(fmt(v,0) for v in e['h1_sprint_bore'])} | "
                 f"{','.join(str(v) for v in e['h1_sprint_held'])} | {e['h1_aim_n']} | {','.join(fmt(v) for v in e['h1_aim_ext'])} | "
                 f"{','.join(fmt(v,1) for v in e['h1_aim_butt'])} | {fmt(e['h1_clip_max'])} |")
    L.append("\n### H1 visibility from the live camera (MOTION5 keys): support_vis_cm min J3-J5 (hidden <= -3: n/N), gun vis % min, ADS butt pocket, eye-bore cm")
    L.append("| M | support vis min | hidden n/N | gun vis min | pocket (ADS) | eye-bore (ADS) |")
    L.append("|---|---|---|---|---|---|")
    for m, e in rows.items():
        L.append(f"| M{m} | {fmt(e['h1_support_vis_min'],1)} | {e['h1_support_vis_n_hidden']}/{e['h1_support_vis_n']} | {fmt(e['h1_gun_vis_min'],0)} | "
                 f"{','.join(fmt(v) for v in e['h1_aim_pocket'])} | {','.join(fmt(v,1) for v in e['h1_aim_eye_bore'])} |")
    L.append("\n## H2 reticle (Pearson r(reticle_r, spread), mean r spread>=12 / spread<=2, sprint vis), damage")
    L.append("| M | r | ratio | r max / 540 | drawn frac | sprint drawn | hp drops | dmg hits | dmg drops/unfed | strip hud-off | strip frames |")
    L.append("|---|---|---|---|---|---|---|---|---|---|---|")
    for m, e in rows.items():
        L.append(f"| M{m} | {fmt(e['h2_r'])} | {fmt(e['h2_ratio'])} | {fmt(e['h2_r_max_h'])} | {fmt(e['h2_drawn_frac'])} | "
                 f"{','.join(fmt(v,0) for v in e['h2_ret_sprint'])} | {e['h2_hp_drops']} | {fmt(e['h2_dmg_hits'])} | "
                 f"{fmt(e['h2_hud_dmg_drops'])}/{fmt(e['h2_hud_dmg_unfed'])} | {fmt(e['h2_hud_strip_hud_off_frames'])} | {e['h2_strip_frames']} |")
    L.append("\n## H4 camera (player height frac J2/J3/J5, threat in shot J6/J7, J9 pitch/tilt, swaps, sprint fov kick)")
    L.append("| M | J2 | J3 | J5 | threat J6/J7 | in shot / engageable | J9 pitch | J9 tilt | swaps (sign/key) | fov kick |")
    L.append("|---|---|---|---|---|---|---|---|---|---|")
    for m, e in rows.items():
        hf = e["h4_hfrac"]
        L.append(f"| M{m} | {','.join(fmt(v) for v in hf['J2'])} | {','.join(fmt(v) for v in hf['J3'])} | {','.join(fmt(v) for v in hf['J5'])} | "
                 f"{','.join(fmt(v,0) for v in e['h4_threat'])} | {e['h4_eng_in']}/{fmt(e['h4_eng_n'])} | {','.join(fmt(v,1) for v in e['h4_pitch_j9'])} | "
                 f"{','.join(fmt(v,1) for v in e['h4_tilt_j9'])} | {e['h4_swaps']}/{fmt(e['h4_swaps_key'])} | {fmt(e['h4_fov_kick'],1)} |")
    L.append("\n## H8 AI (end of reel)")
    L.append("| M | combat cover % | fire cover % | fire offscreen | dmg offscreen | ai shots | hp min |")
    L.append("|---|---|---|---|---|---|---|")
    for m, e in rows.items():
        L.append(f"| M{m} | {fmt(e['h8_ai_combat_cover_pct'],1)} | {fmt(e['h8_ai_fire_cover_pct'],1)} | {fmt(e['h8_ai_fire_offscreen'])} | "
                 f"{fmt(e['h8_ai_dmg_offscreen'])} | {fmt(e['h8_ai_shots_fired'])} | {fmt(e['hp_min'])} |")
    L.append("\n## H8 hp drops vs threat in shot (reel, god) / H7 gear+ragdoll maxima / H9 player y on J5-J9")
    L.append("| M | hp drops | drops w/ threat off | sling clip | strap deltoid | rag sink before/after | bot fore gap max (n) | slung / body long | y J5-J9 |")
    L.append("|---|---|---|---|---|---|---|---|---|")
    for m, e in rows.items():
        L.append(f"| M{m} | {e['h8_drops']} | {e['h8_drops_threat_off']} | {fmt(e['h7_gear_sling_clip_cm'])} | {fmt(e['h7_gear_strap_deltoid_cm'])} | "
                 f"{fmt(e['h7_rig_rag_sink_cm'])}/{fmt(e['h7_rig_rag_sink_after_cm'])} | {fmt(e['h7_gear_bot_fore_gap_max_cm'])} ({fmt(e['h7_gear_bot_long_n'])}) | "
                 f"{fmt(e['h7_gear_slung'])}/{fmt(e['h7_gear_body_long'])} | {min(e['h9_y'], default='-')}..{max(e['h9_y'], default='-')} |")
    txt = "\n".join(L) + "\n"
    open(os.path.join(OUT, f"{sweep.replace('/', '_')}_reel.md"), "w").write(txt)
    print(txt)


def metrics(run, keys):
    if not run.startswith("/"):
        run = os.path.join(SCRATCH, run)
    for d in shots(run):
        print(f"{d.get('t', 0):6.2f} {(d.get('label') or '')[:3]:3s} {d.get('png', '')[-16:]:16s} " +
              " ".join(f"{k.split('.')[-1][:14]}={fmt(num(get(d, k)) if num(get(d, k)) is not None else get(d, k))}" for k in keys))


def h8(run):
    """Per-run H8 numbers: every hp drop with the threat state of that frame; AI cover/offscreen counters at the end."""
    if not run.startswith("/"):
        run = os.path.join(SCRATCH, run)
    S = shots(run)
    drops = []
    for a, b in zip(S, S[1:]):
        ha, hb = num(get(a, "hp")), num(get(b, "hp"))
        if ha is not None and hb is not None and hb < ha:
            drops.append({"t": round(b.get("t", 0), 1), "label": (b.get("label") or "")[:12], "dhp": round(ha - hb, 1),
                          "threat_on": first(b, ["camera_threat_in_shot", "camera_threat_on"]),
                          "onscreen_n": num(get(b, "ai_onscreen_n"))})
    last = S[-1] if S else {}
    keys = ["ai_fire_cover_pct", "ai_combat_cover_pct", "ai_fire_offscreen", "ai_dmg_offscreen", "ai_dmg_unfair", "ai_fire_aimed",
            "ai_fire_supp", "ai_player_hits", "ai_shots_fired", "ai_warning_shots", "ai_states_combat", "ai_alarm_raised", "ai_h8",
            "camera_hits_taken", "camera_hits_offscreen", "hud_dmg_hits", "hud_dmg_unfed", "camera_threat_in_shot_pct"]
    r = {"run": run.split("verify2/")[-1], "shots": len(S), "hp_drops": len(drops),
         "drops_threat_off": sum(1 for d in drops if d["threat_on"] == 0), "drops": drops}
    r.update({k: num(get(last, k)) for k in keys})
    print(json.dumps(r))
    return r


def main(argv):
    if not argv:
        print(__doc__)
        return 1
    if argv[0] == "reel":
        ms = mrange(argv[argv.index("--missions") + 1]) if "--missions" in argv else list(range(11))
        reel(argv[1], ms)
    elif argv[0] == "metrics":
        metrics(argv[1], argv[2:])
    elif argv[0] == "h8":
        os.makedirs(OUT, exist_ok=True)
        with open(os.path.join(OUT, "h8.jsonl"), "a") as f:
            for run in argv[1:]:
                f.write(json.dumps(h8(run)) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
