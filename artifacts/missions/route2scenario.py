#!/usr/bin/env python3
"""MISSIONS: turn a MAPS route (artifacts/maps/routes.md) into an open-loop harness scenario.

usage: route2scenario.py <mission_id> [--sneak] [--speed 3.9|1.29] [--start 2.6] [--shot-every 3]
Writes crates/co_game/scenarios/mission_<id>_run.json.

Model (measured with scenarios/mission_calib.json, see board): forward run speed 3.96 m/s,
reaching ~95% within 0.1 s; look x is rad/s of yaw to the right; yaw 0 faces -Z and
yaw = atan2(-dx, -dz) (same convention as harness aim_at). Each segment: stop, turn in
TURN_S seconds, then run forward dist / speed + ACCEL_S. A PAUSE_S stop is inserted at the
waypoint closest to every Retrieve / Sabotage / Rescue objective (the 1.5 s "search" rule).
"""
import json, math, re, sys, os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TURN_S = 0.4
ACCEL_S = 0.06
PAUSE_S = 2.2


def parse_routes(mid):
    txt = open(os.path.join(ROOT, 'artifacts/maps/routes.md')).read()
    sec = re.split(r'^## ', txt, flags=re.M)
    for s in sec:
        if s.split(' ', 1)[0].strip() == str(mid):
            objs = [(int(m.group(1)), m.group(2), tuple(float(v) for v in m.group(3).split(',')))
                    for m in re.finditer(r'- objective (\d+) (\w+) at \(([^)]*)\)', s)]
            route = re.search(r'route \([^)]*\): (.*)', s).group(1)
            pts = [tuple(float(v) for v in p.split(',')) for p in re.findall(r'\[([^\]]*)\]', route)]
            sp = re.search(r'spawn Vec3\(([^)]*)\) yaw ([-\d.]+)', s)
            spawn = tuple(float(v) for v in sp.group(1).split(','))
            return spawn, float(sp.group(2)), objs, pts
    raise SystemExit(f'mission {mid} not in routes.md')


def wrap(a):
    while a > math.pi:
        a -= 2 * math.pi
    while a < -math.pi:
        a += 2 * math.pi
    return a


def main():
    mid = int(sys.argv[1])
    args = sys.argv[2:]
    opt = lambda k, d: float(args[args.index(k) + 1]) if k in args else d
    sneak = '--sneak' in args
    speed, t, every = opt('--speed', 1.29 if sneak else 3.9), opt('--start', 2.6), opt('--shot-every', 3.0)
    spawn, yaw, objs, pts = parse_routes(mid)
    if '--max-wp' in args:
        pts = pts[:int(opt('--max-wp', len(pts)))]
    name = args[args.index('--name') + 1] if '--name' in args else f'mission_{mid}_run'
    pause_at = set()
    for oid, kind, p in objs:
        if kind in ('Retrieve', 'Sabotage', 'Rescue'):
            i = min(range(len(pts)), key=lambda i: math.dist((pts[i][0], pts[i][2]), (p[0], p[2])))
            pause_at.add(i)
    keys = [{'t': 0, 'label': f'm{mid} briefing (auto-close 2 s)'}]
    cur = (spawn[0], spawn[2])
    for i, p in enumerate(pts):
        dx, dz = p[0] - cur[0], p[2] - cur[1]
        d = math.hypot(dx, dz)
        if d > 0.3:
            want = math.atan2(-dx, -dz)
            dy = wrap(want - yaw)
            if abs(dy) > 0.02:
                keys.append({'t': round(t, 3), 'look': [round(-dy / TURN_S, 4), 0.0], 'label': f'turn to wp{i}'})
                t += TURN_S
                yaw = want
            k = {'t': round(t, 3), 'move': [0, 1], 'label': f'{"sneak" if sneak else "run"} to wp{i} {list(p)}'}
            if sneak:
                k['sneak'] = True
            keys.append(k)
            t += d / speed + ACCEL_S
            cur = (p[0], p[2])
        if i in pause_at:
            keys.append({'t': round(t, 3), 'label': f'search at wp{i}'})
            t += PAUSE_S
    keys.append({'t': round(t, 3), 'label': 'arrived: end zone / debrief'})
    sc = {'duration': round(t + 4.0, 1), 'shot_every': every, 'shots_at': [round(t + 2.0, 1), round(t + 3.5, 1)], 'keys': keys}
    out = os.path.join(ROOT, f'crates/co_game/scenarios/{name}.json')
    json.dump(sc, open(out, 'w'), indent=1)
    print(f'{out}: {len(keys)} keys, walk ends t={t:.1f}s, duration {sc["duration"]}, pauses at wps {sorted(pause_at)}')


main()
