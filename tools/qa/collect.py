#!/usr/bin/env python3
"""QA data analyst: walk every artifacts/shots/**/metrics.jsonl + summary.json and build a dashboard.

Usage:  python3 tools/qa/collect.py [--root artifacts/shots] [--out artifacts/qa]
Writes: artifacts/qa/dashboard.md, artifacts/qa/dashboard.json

Run identity:
  lane     = first path component under artifacts/shots (w1-combat -> wave w1, lane COMBAT)
  run      = the directory that holds metrics.jsonl (relative path)
  scenario = (1) artifacts/qa/runs.jsonl index written by tools/qa/matrix.py (exact), else
             (2) best overlap between the run's metrics `label`s and the labels of every
                 crates/co_game/scenarios/*.json (inferred, marked `~`), else '?'
  map      = level.mission + level.name from the metrics lines (+ ' night' if level.night)
Counters are per-shot snapshots: cumulative ones (hits, kills, penetrations...) use the max over
the run; cost counters (*_us, *_ms) use the median over the run's shots.
Stdlib only.
"""
import argparse
import glob
import json
import os
import statistics
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

# counter name -> unit conversion to microseconds
def cost_us(name, v):
    if name.endswith("_us"):
        return v
    if name.endswith("_cpu_ms") or name.endswith("_ms_max") or name.endswith(".anim_ms") or name.endswith("_cpu_ms_max"):
        return v * 1000.0
    return None


NOISY_LOAD = 8.0  # 1-min load average above which frame times are excluded from regression medians
# latency / gap counters, not system cost (they measure waiting, reported separately)
COST_EXCLUDE = {"world_build_ms", "input_to_shot_ms", "selftest_t", "input_sample_to_intent_us"}
CUMULATIVE_PREFIX = ("hit_", "body_hits", "impacts_", "kills", "penetrations", "ricochets", "near_misses",
                     "spall_fragments", "player_hits_taken", "player_shots", "projectiles_fired", "mission_score",
                     "mission_kills", "mission_hits", "mission_headshots", "mission_shots", "mission_grade",
                     "mission_percent", "mission_obj_done", "regen_cycles", "switches", "explosions",
                     "cells_destroyed", "cells_collapsed", "ai_alarm_raised", "ai_shots_fired", "supersonic_cracks",
                     "flash_detonations", "throws", "fx_spawned_total", "hud_panels_spawned", "mission_in_end_zone",
                     "player_impacts", "player_near_misses", "ai_max_awareness", "ai_states_alerted",
                     "ai_states_combat", "ai_states_searching", "ai_states_suspicious")


def pct(v, q):
    if not v:
        return None
    s = sorted(v)
    return s[min(len(s) - 1, int(q * (len(s) - 1) + 0.5))]


def load_jsonl(path):
    out = []
    try:
        with open(path) as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                try:
                    out.append(json.loads(line))
                except ValueError:
                    pass
    except OSError:
        pass
    return out


def scenario_label_index():
    idx = {}
    for p in glob.glob(os.path.join(ROOT, "crates/co_game/scenarios/*.json")):
        name = os.path.splitext(os.path.basename(p))[0]
        try:
            sc = json.load(open(p))
        except Exception:
            continue
        labels = {k.get("label") for k in sc.get("keys", []) if k.get("label")}
        idx[name] = (labels, sc.get("mission"))
    return idx


def matrix_index():
    idx = {}
    for rec in load_jsonl(os.path.join(ROOT, "artifacts/qa/runs.jsonl")):
        d = os.path.normpath(os.path.join(ROOT, rec.get("shots", "")))
        idx[d] = rec
    return idx


def guess_scenario(labels, sidx, run_name, mission=None):
    """Jaccard overlap of labels; ties broken by scenario `mission` == run level mission, then name in path."""
    cands = []
    for name, (sl, smission) in sidx.items():
        if not sl:
            continue
        inter = len(labels & sl)
        if inter == 0:
            continue
        s = inter / len(labels | sl)
        tie = (1 if (smission is not None and smission == mission) else 0,
               1 if name.split("_", 1)[-1] in run_name or name in run_name else 0)
        cands.append((s, tie, name))
    if not cands:
        return None, 0.0
    cands.sort(reverse=True)
    return cands[0][2], cands[0][0]


def lane_of(rel):
    top = rel.split(os.sep)[0]
    if top.startswith("w1b-"):
        return "w1b", top[4:].upper()
    if top.startswith("w1-"):
        return "w1", top[3:].upper()
    if top.startswith("w0"):
        return "w0", "PARENT"
    return "?", top.upper()


def collect(shots_root):
    sidx = scenario_label_index()
    midx = matrix_index()
    runs = []
    for mpath in sorted(glob.glob(os.path.join(shots_root, "**", "metrics.jsonl"), recursive=True)):
        d = os.path.dirname(mpath)
        rel = os.path.relpath(d, shots_root)
        lines = load_jsonl(mpath)
        if not lines and not os.path.exists(mpath):
            continue  # run dir deleted/rewritten while we walked (sibling lane re-running)
        summ = {}
        sp = os.path.join(d, "summary.json")
        if os.path.exists(sp):
            try:
                summ = json.load(open(sp))
            except Exception:
                summ = {}
        wave, lane = lane_of(rel)
        labels = {l.get("label") for l in lines if l.get("label")}
        rec = midx.get(os.path.normpath(d))
        lvl = next((l.get("level") for l in lines if l.get("level")), None) or {}
        sargs = summ.get("args") or {}
        if sargs.get("scenario"):
            scen, how = sargs["scenario"], "exact"
        elif rec:
            scen, how = rec.get("scenario"), "exact"
        else:
            g, s = guess_scenario(labels, sidx, rel, lvl.get("mission"))
            scen, how = (g, "~%.2f" % s) if g else ("?", "none")
        mp = "m%s %s%s" % (lvl.get("mission", "?"), lvl.get("name", "?"), " night" if lvl.get("night") else "")
        ft = summ.get("frame_time") or {}
        # fallback: aggregate shot windows when summary missing (run crashed / timed out)
        if not ft and lines:
            w = [l.get("window") or {} for l in lines]
            ft = {"ms_p50": statistics.median([x.get("ms_p50", 0) for x in w if x]) if any(w) else None,
                  "ms_p95": max([x.get("ms_p95", 0) for x in w if x], default=None),
                  "over_33ms": sum(x.get("over_33ms", 0) for x in w if x), "frames": sum(x.get("frames", 0) for x in w if x),
                  "partial": True}
        counters_series = {}
        for l in lines:
            for k, v in (l.get("counters") or {}).items():
                if isinstance(v, (int, float)):
                    counters_series.setdefault(k, []).append(float(v))
        costs = {}
        for k, vs in counters_series.items():
            if k in COST_EXCLUDE:
                continue
            us = [cost_us(k, v) for v in vs]
            if us and us[0] is not None:
                costs[k] = statistics.median(us)
        # PERF (wave 1b) adds per-frame aggregates of every *_us counter in summary.json: use the per-frame p50
        # (comparable with the wave-1 per-shot snapshot median); keep the mean (includes spikes) separately.
        costs_mean = {}
        for k, agg in (summ.get("counters_us") or {}).items():
            if k in COST_EXCLUDE:
                continue
            if isinstance(agg, dict) and isinstance(agg.get("p50"), (int, float)):
                costs[k] = float(agg["p50"])
                costs_mean[k] = float(agg.get("mean", agg["p50"]))
        cum = {k: max(vs) for k, vs in counters_series.items() if k.startswith(CUMULATIVE_PREFIX)}
        for k, v in (summ.get("counters_final") or {}).items():
            if k.startswith(CUMULATIVE_PREFIX) and isinstance(v, (int, float)):
                cum[k] = max(cum.get(k, v), float(v))
        flags = []
        if sargs.get("night"):
            flags.append("night")
        if sargs.get("stress"):
            flags.append("stress%s" % sargs["stress"])
        if sargs.get("no_hud"):
            flags.append("nohud")
        if flags:
            scen = scen + "[" + ",".join(flags) + "]"
        worst = None
        for l in lines:
            w = l.get("window") or {}
            if w.get("ms_max") is not None and (worst is None or w["ms_max"] > worst[0]):
                worst = (w["ms_max"], os.path.join(rel, l.get("png", "")), l.get("label"), w.get("ms_p95"))
        load = None
        if rec and rec.get("uptime"):
            try:
                load = float(rec["uptime"].split("load averages:")[1].split()[0].replace(",", "."))
            except (IndexError, ValueError):
                load = None
        focus = (summ.get("window") or {})
        runs.append({
            "load1": load, "other_instances": (rec or {}).get("other_instances"),
            "unfocused_frames": focus.get("unfocused_frames"), "noisy": bool(load is not None and load > NOISY_LOAD),
            "run": rel, "wave": wave, "lane": lane, "scenario": scen, "scenario_match": how, "map": mp,
            "shots": len(lines), "complete": bool(summ), "frame_time": ft, "entities_max": max([l.get("entities", 0) for l in lines], default=0),
            "costs_us": costs, "costs_mean_us": costs_mean, "gameplay": cum, "worst_frame": worst,
            "mtime": os.path.getmtime(mpath) if os.path.exists(mpath) else 0.0,
        })
    return runs


def fmt(v, nd=1):
    if v is None:
        return "-"
    if isinstance(v, float):
        return ("%." + str(nd) + "f") % v
    return str(v)


def build(runs):
    by_scen = {}
    for r in runs:
        by_scen.setdefault((r["wave"], r["scenario"]), []).append(r)
    scen_rows = []
    for (wave, scen), rs in sorted(by_scen.items()):
        clean = [r for r in rs if not r["noisy"]] or []
        p50 = [r["frame_time"].get("ms_p50") for r in clean if r["frame_time"].get("ms_p50") is not None]
        p95 = [r["frame_time"].get("ms_p95") for r in clean if r["frame_time"].get("ms_p95") is not None]
        o33 = [r["frame_time"].get("over_33ms", 0) for r in rs]
        fr = [r["frame_time"].get("frames", 0) for r in rs]
        scen_rows.append({"wave": wave, "scenario": scen, "runs": len(rs), "noisy_runs": len(rs) - len(clean), "maps": sorted({r["map"] for r in rs}),
                          "p50_med": statistics.median(p50) if p50 else None, "p50_min": min(p50) if p50 else None,
                          "p50_max": max(p50) if p50 else None, "p95_med": statistics.median(p95) if p95 else None,
                          "over33_total": sum(o33), "frames_total": sum(fr),
                          "lanes": sorted({r["lane"] for r in rs})})
    # system cost per lane-owned counter: median over all runs of the newest wave available
    cost = {}
    for r in runs:
        for k, v in r["costs_us"].items():
            cost.setdefault(k, {}).setdefault(r["wave"], []).append(v)
    cost_rows = []
    for k, w in cost.items():
        row = {"counter": k}
        for wave, vs in w.items():
            row[wave + "_med_us"] = statistics.median(vs)
            row[wave + "_max_us"] = max(vs)
            row[wave + "_runs"] = len(vs)
        row["sort"] = row.get("w1b_med_us", row.get("w1_med_us", 0))
        cost_rows.append(row)
    cost_rows.sort(key=lambda r: -r["sort"])
    # gameplay totals per wave
    game = {}
    for r in runs:
        g = game.setdefault(r["wave"], {})
        for k, v in r["gameplay"].items():
            g[k] = g.get(k, 0) + v
    # regression: same scenario w1 vs w1b
    reg = []
    s1 = {s["scenario"]: s for s in scen_rows if s["wave"] == "w1"}
    s2 = {s["scenario"]: s for s in scen_rows if s["wave"] == "w1b"}
    for name in sorted(set(s1) | set(s2)):
        a, b = s1.get(name), s2.get(name)
        pa, pb = (a or {}).get("p50_med"), (b or {}).get("p50_med")
        delta = (pb - pa) if (pa is not None and pb is not None) else None
        verdict = "-" if delta is None else ("REGRESSION" if delta > 2.0 and pb > pa * 1.15 else ("better" if delta < -2.0 else "same"))
        reg.append({"scenario": name, "w1_p50": pa, "w1b_p50": pb, "delta_ms": delta, "w1_runs": (a or {}).get("runs", 0),
                    "w1b_runs": (b or {}).get("runs", 0), "verdict": verdict})
    worst = sorted([r["worst_frame"] + (r["run"],) for r in runs if r["worst_frame"]], key=lambda x: -x[0])[:10]
    return {"runs": runs, "scenarios": scen_rows, "costs": cost_rows, "gameplay": game, "regression": reg,
            "worst_frames": [{"ms_max": w[0], "png": "artifacts/shots/" + w[1], "label": w[2], "win_p95": w[3]} for w in worst]}


def write_md(db, path):
    L = []
    a = L.append
    runs = db["runs"]
    a("# QA dashboard (generated by tools/qa/collect.py — do not edit)\n")
    a("Runs: %d (%s). Scenario `~0.xx` = inferred from label overlap; `exact` = from tools/qa/matrix.py.\n" % (
        len(runs), ", ".join("%s=%d" % (w, sum(1 for r in runs if r["wave"] == w)) for w in sorted({r["wave"] for r in runs}))))
    a("Frame-time numbers depend on machine load (9 sibling lanes building): compare medians of many runs, not one run.\n")
    a("## Frame time per scenario (median over runs)\n")
    a("Runs with 1-min load > %.0f (known only for tools/qa/matrix.py runs) are counted in `noisy` and excluded from p50/p95.\n" % NOISY_LOAD)
    a("| wave | scenario | runs (noisy) | p50 med | p50 min..max | p95 med | >33ms / frames | lanes |")
    a("|---|---|---|---|---|---|---|---|")
    for s in db["scenarios"]:
        a("| %s | %s | %d (%d) | %s | %s..%s | %s | %d / %d | %s |" % (s["wave"], s["scenario"], s["runs"], s["noisy_runs"], fmt(s["p50_med"]),
          fmt(s["p50_min"]), fmt(s["p50_max"]), fmt(s["p95_med"]), s["over33_total"], s["frames_total"], ",".join(s["lanes"])))
    a("\n## Regression vs wave 1 (p50 median, ms; REGRESSION = +2 ms and +15 %)\n")
    a("| scenario | w1 p50 (runs) | w1b p50 (runs) | delta | verdict |")
    a("|---|---|---|---|---|")
    for r in db["regression"]:
        if r["w1_runs"] and r["w1b_runs"]:
            a("| %s | %s (%d) | %s (%d) | %s | %s |" % (r["scenario"], fmt(r["w1_p50"]), r["w1_runs"], fmt(r["w1b_p50"]),
              r["w1b_runs"], fmt(r["delta_ms"]), r["verdict"]))
    only1 = [r["scenario"] for r in db["regression"] if r["w1_runs"] and not r["w1b_runs"]]
    a("\nNot yet re-run in w1b: %s\n" % (", ".join(only1) or "none"))
    a("## System cost counters (µs, median of per-run medians; top 25)\n")
    a("| counter | w1 med | w1 max | w1b med | w1b max | w1b runs |")
    a("|---|---|---|---|---|---|")
    for c in db["costs"][:25]:
        a("| %s | %s | %s | %s | %s | %s |" % (c["counter"], fmt(c.get("w1_med_us")), fmt(c.get("w1_max_us")),
          fmt(c.get("w1b_med_us")), fmt(c.get("w1b_max_us")), c.get("w1b_runs", 0)))
    a("\n## Gameplay counters (sum over runs of per-run max)\n")
    waves = sorted(db["gameplay"])
    keys = sorted({k for g in db["gameplay"].values() for k in g})
    a("| counter | " + " | ".join(waves) + " |")
    a("|---|" + "---|" * len(waves))
    for k in keys:
        if k.startswith("hit_") or k.startswith("body_hits") or k in ("kills", "penetrations", "ricochets", "mission_score",
                "mission_kills", "mission_headshots", "regen_cycles", "switches", "ai_max_awareness", "ai_alarm_raised",
                "ai_states_alerted", "ai_states_combat", "mission_in_end_zone", "player_hits_taken", "spall_fragments"):
            a("| %s | %s |" % (k, " | ".join(fmt(db["gameplay"][w].get(k, 0), 0) for w in waves)))
    a("\n## 10 worst frames (window ms_max)\n")
    a("| ms_max | window p95 | label | png |")
    a("|---|---|---|---|")
    for w in db["worst_frames"]:
        a("| %s | %s | %s | `%s` |" % (fmt(w["ms_max"]), fmt(w["win_p95"]), w["label"], w["png"]))
    a("\n## Runs (newest 60)\n")
    a("| run | scenario | map | shots | complete | p50 | p95 | >33 | load1 / others |")
    a("|---|---|---|---|---|---|---|---|---|")
    for r in sorted(runs, key=lambda r: -r["mtime"])[:60]:
        ft = r["frame_time"]
        a("| %s | %s %s | %s | %d | %s | %s | %s | %s | %s |" % (r["run"], r["scenario"], r["scenario_match"], r["map"], r["shots"],
          "y" if r["complete"] else "NO", fmt(ft.get("ms_p50")), fmt(ft.get("ms_p95")), ft.get("over_33ms", "-"),
          "%s / %s" % (fmt(r["load1"]), r["other_instances"] if r["other_instances"] is not None else "-")))
    with open(path, "w") as f:
        f.write("\n".join(L) + "\n")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.join(ROOT, "artifacts/shots"))
    ap.add_argument("--out", default=os.path.join(ROOT, "artifacts/qa"))
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    runs = collect(a.root)
    db = build(runs)
    with open(os.path.join(a.out, "dashboard.json"), "w") as f:
        json.dump(db, f, indent=1, default=str)
    write_md(db, os.path.join(a.out, "dashboard.md"))
    print("runs=%d scenarios=%d cost_counters=%d worst=%s" % (len(runs), len(db["scenarios"]), len(db["costs"]),
          db["worst_frames"][0]["ms_max"] if db["worst_frames"] else None))


if __name__ == "__main__":
    sys.exit(main())
