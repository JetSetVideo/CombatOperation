#!/usr/bin/env python3
"""WORLD wave 6: mission_<id>_run.json from a routegen route + a small plan (modes per waypoint, fights, detours).
usage: w6plan.py <plan.json> [--name NAME] [--root DIR]
plan = {"mission", "modes": [[from, to, "sneak|crouch|run|sprint"]...], "skip": [i...], "insert": {"i": [[x,y,z,mode,[after keys]]...]} (before wp i),
        "after": {"i": [{"dt", ...harness fields}]}, "plank": [i...] (jump waypoints crossed on a plank), "duration", "slot0": weapon at the start}
A mode names how the agent walks TO that waypoint. "after" keys run once the waypoint is reached; the clock moves on after the last."""
import json, math, os, sys
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def main():
    a = sys.argv[1:]
    opt = lambda k, d: a[a.index(k) + 1] if k in a else d
    plan = json.load(open(a[0]))
    root = opt('--root', ROOT)
    mid = plan['mission']
    r = json.load(open(os.path.join(ROOT, f'artifacts/campaign/routes/m{mid}.json')))
    if plan.get('waypoints'):  # a hand-made route: [x, y, z, to, stair?]
        wps = [{'p': w[:3], 'to': str(w[3]), 'stair': len(w) > 4 and w[4]} for w in plan['waypoints']]
    else:
        wps = r['waypoints']
    kinds = {str(o['id']) for o in r['objectives'] if o['kind'] in ('Retrieve', 'Sabotage', 'Rescue') and o['radius'] > 0}
    mode_of = lambda i: next((m for f, t, m in reversed(plan['modes']) if f <= i <= t), 'run')
    skip, ins, after = set(plan.get('skip', [])), plan.get('insert', {}), plan.get('after', {})
    plank = set(plan.get('plank', []))  # jump waypoints that a plank carries: just walk
    keys, t, low = [{'t': 0, 'label': f'm{mid} briefing'}], 2.2, False
    if 'slot0' in plan:
        keys.append({'t': t, 'slot': plan['slot0'], 'label': 'weapon'})
        t += 1.2
    cur, length = r['spawn'], 0.0

    def go(p, mode, label, stair=False):
        nonlocal t, cur, low, length
        d = math.dist(cur, p)
        length += d
        k = {'t': round(t, 2), 'goto': [round(x, 2) for x in p], 'wait': True, 'wait_max': round(d / (0.25 if mode in ('sneak', 'crouch') else 1.2) + 8, 1), 'label': label}
        want_low = mode == 'crouch' and not stair
        if want_low != low:
            k['crouch'] = True
            low = want_low
        if mode in ('sneak', 'crouch') and not stair:
            k['sneak'] = True
        if mode == 'sprint' and not stair and d > 2.5:
            k['sprint'] = True
        keys.append(k)
        t += 0.15
        cur = p

    def follow(extra):
        nonlocal t
        base = t
        for e in extra:
            e = dict(e)
            e['t'] = round(base + e.pop('dt'), 2)
            keys.append(e)
            t = e['t'] + 0.1

    for i, w in enumerate(wps):
        for q in ins.get(str(i), []):
            go(q[:3], q[3], f'detour before {i}')
            follow(q[4] if len(q) > 4 else [])
        if i not in skip:
            go(w['p'], mode_of(i), f"wp{i}->{w['to']} {mode_of(i)}", w.get('stair', False))
            if w.get('jump') and i not in plank:  # a gap: jump 0.35 s after setting off (as route2goto.py does)
                keys.append(dict(keys[-1], t=round(keys[-1]['t'] + 0.35, 2), jump=True, label=keys[-1]['label'] + ' jump'))
                t += 0.4
        last = i + 1 == len(wps) or wps[i + 1]['to'] != w['to']
        follow(after.get(str(i), []))
        if last and w['to'] in kinds:
            g = [round(x, 2) for x in w['p']]
            for n in range(plan.get('presses', 1)):
                keys.append({'t': round(t, 2), 'goto': g, 'label': 'at objective'})
                keys.append({'t': round(t + 0.2, 2), 'goto': g, 'interact': True, 'label': f"interact obj {w['to']}"})
                t += 0.6
            keys.append({'t': round(t, 2), 'goto': g, 'label': f"search obj {w['to']}"})
            t += plan.get('search_s', 1.6)
    keys.append({'t': round(t, 2), 'label': 'arrived: end zone / debrief'})
    sc = {'duration': plan.get('duration', 400), 'shot_every': 15.0, 'end_on_finish': 4.0, 'mission': mid, 'shots_at': [0.2], 'keys': keys}
    out = os.path.join(root, f"crates/co_game/scenarios/{opt('--name', f'mission_{mid}_run')}.json")
    json.dump(sc, open(out, 'w'), indent=0)
    print(f'{out}: {len(keys)} keys, {length:.0f} m')


if __name__ == '__main__':
    main()
