#!/usr/bin/env python3
"""CAMPAIGN: routegen JSON (artifacts/campaign/routes/m<id>.json) -> closed-loop harness scenario.

usage: route2goto.py <id> [--run-speed 3.0] [--sneak-speed 1.1] [--sneak-m 22] [--slack 1.35]
                         [--all-sneak] [--no-sneak] [--name NAME] [--extra JSON]
Writes crates/co_game/scenarios/mission_<id>_run.json.

Each waypoint becomes one `goto` key held for dist/speed*slack + 0.5 s (the harness stops within
0.5 m and waits, so early arrival only costs time; late arrival would cut a corner -> generous slack).
Segments whose waypoint is seen by a bot (eye-to-eye LOS, routegen `seen_by_m`) closer than
--sneak-m are walked with `sneak`. Jump waypoints: goto the landing point, press `jump` 0.35 s later.
At each Retrieve / Sabotage / Rescue arrival: hold `interact` 0.4 s then dwell 1.6 s (search rule).
--extra: JSON file {"after_wp": {"<index>": [keys relative to that moment...]}} for set pieces
(eliminate shots etc.); each extra key has "dt" (seconds after arrival) and harness fields.
"""
import json, math, os, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def main():
    mid = int(sys.argv[1])
    a = sys.argv[2:]
    opt = lambda k, d: type(d)(a[a.index(k) + 1]) if k in a else d
    # measured (r1 traces): run 3.3-3.9, stand-sneak ~0.7, crouch-sneak ~0.35 m/s
    run_v, sneak_v, sneak_m, slack = opt('--run-speed', 3.3), opt('--sneak-speed', 0.7), opt('--sneak-m', 22.0), opt('--slack', 1.35)
    est = 0.0
    hear_m = opt('--hear-m', 15.0)
    crouch_m = opt('--crouch-m', 10.0)
    name = opt('--name', f'mission_{mid}_run')
    r = json.load(open(os.path.join(ROOT, f'artifacts/campaign/routes/m{mid}.json')))
    extra = json.load(open(opt('--extra', ''))) if '--extra' in a else {}
    after = extra.get('after_wp', {})
    interact_ids = {str(o['id']) for o in r['objectives'] if o['kind'] in ('Retrieve', 'Sabotage', 'Rescue') and o['radius'] > 0}
    t = 0.0
    keys = [{'t': 0, 'label': f'm{mid} briefing (sim paused; harness auto-close)'}]
    t = extra.get('start', 2.2)
    cur = r['spawn']
    crouched = False
    wps = r['waypoints']
    for i, w in enumerate(wps):
        p = w['p']
        d = math.dist(cur, p)
        seen = w['seen_by_m']
        near = w.get('near_m') or 1e9
        # sneak when a bot has eye-to-eye sight within --sneak-m, or is within earshot (--hear-m) through walls
        sneak = ('--all-sneak' in a) or (('--no-sneak' not in a) and ((seen is not None and seen < sneak_m) or near < hear_m))
        # stair flights: walk them standing, at run speed (r3m1: crouch-sneaking agent slid back down m1's
        # 0.5 m-rise flight, 2.5 -> 0.0 between run 105 and 112 s; standing still at the foot for 23 s)
        stair = w.get('stair', False) or (i > 0 and wps[i - 1].get('stair', False))
        if stair:
            sneak = False
        v = sneak_v if sneak else run_v
        # `wait` (PERF-2): the key timeline freezes until the goto is reached (<= 0.5 m) or wait_max runs out,
        # so hold = estimate only; arrival is closed-loop.
        # PERF's `wait` freezes the key clock from the key's start until arrival, so the hold time only
        # runs AFTER arrival: keep it tiny (0.15 s) or the agent idles there.
        hold = d / v * slack + 0.5 if '--no-wait' in a else 0.15
        k = {'t': round(t, 2), 'goto': [round(p[0], 2), round(p[1], 2), round(p[2], 2)], 'label': f'wp{i}->{w["to"]}{" sneak" if sneak else ""}'}
        if '--no-wait' not in a:
            k['wait'] = True
            k['wait_max'] = round(d / 0.25 + 8.0, 1)
        if sneak:
            k['sneak'] = True
        # crouch is a toggle in the harness (rising edge): press only on stance transitions
        want_crouch = sneak and not stair and '--no-crouch' not in a and seen is not None and seen < crouch_m
        if want_crouch != crouched:
            k['crouch'] = True
            crouched = want_crouch
        keys.append(k)
        if w['jump']:
            j = dict(k, t=round(t + 0.35, 2), jump=True, label=k['label'] + ' jump')
            j.pop('crouch', None)
            keys.append(j)
            crouched = False  # a jump from a low stance stands up (player.rs)
            hold += 0.8
        t += hold
        est += d / (v if not (sneak and seen is not None and seen < crouch_m and '--no-crouch' not in a) else 0.35) + 0.4
        cur = p
        last_of_leg = i + 1 == len(wps) or wps[i + 1]['to'] != w['to']
        if last_of_leg and w['to'] in interact_ids:
            keys.append({'t': round(t, 2), 'goto': k['goto'], 'interact': True, 'label': f'interact obj {w["to"]}'})
            keys.append({'t': round(t + 0.4, 2), 'goto': k['goto'], 'label': f'search obj {w["to"]}'})
            t += 2.0
        for ek in after.get(str(i), []):
            e = dict(ek)
            e['t'] = round(t + e.pop('dt'), 2)
            keys.append(e)
        if str(i) in after:
            t = max(t, max(k2['t'] for k2 in keys) + 0.1)
    keys.append({'t': round(t, 2), 'label': 'arrived: end zone / debrief'})
    # waits stretch the timeline: budget 2.5x the walk estimate; CO_CAMPAIGN_END quits at the debrief or on a 75 s stall
    dur = round(t + 6.0, 1) if '--no-wait' in a else round((est + t) * 2.5 + 60.0, 1)
    sc = {'duration': dur, 'shot_every': opt('--shot-every', 15.0), 'end_on_finish': 4.0, 'mission': mid,
          'shots_at': sorted({0.2, round((est + t) * 0.5, 1)} | set(extra.get('shots_at', []))),
          'keys': keys}
    out = os.path.join(ROOT, f'crates/co_game/scenarios/{name}.json')
    with open(out, 'w') as f:
        json.dump(sc, f, indent=0)
    print(f'{out}: {len(keys)} keys, key time {t:.1f} s + walk est {est:.1f} s, duration {dur} s, sneak segs {sum(1 for k in keys if k.get("sneak"))}, crouch toggles {sum(1 for k in keys if k.get("crouch"))}')


if __name__ == '__main__':
    main()
