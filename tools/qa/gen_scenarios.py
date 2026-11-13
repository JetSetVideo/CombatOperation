#!/usr/bin/env python3
"""Generate the Tester-A gameplay probes crates/co_game/scenarios/qa_play_*.json (re-run after edits).

Map 0 (Proving Ground) geometry used (crates/co_world/src/maps/l00_proving.rs):
  spawn (0,0,22); concrete wall z=2 with a gap at x -2..3; plywood fence z=-6 x -3..3;
  brick house centre (-14,-22), east wall x=-10 with a door gap z -23..-21 closed by a wooden door leaf;
  bot1 = static guard at (-14,0,-22) yaw PI (no patrol path) -> our body-part target;
  roof (reinforced concrete) at y 3.2..3.5 = the low ceiling; water trough (-2,0.4,-14) 3x0.8x1;
  platform x 10..18 z -28..-20 h 2; stairs x 6..10 z -25..-23.
Body-part target points for bot1 (standing, origin between the feet): head y~1.65, chest ~1.3, leg ~0.6,
hand ~0.95 (approximate: `point:` aims are used where bot1 is not the nearest bot; the 5 m run uses the
harness `nearest_bot_*` targets which read the real hit-box centres).
"""
import json
import os

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, "crates/co_game/scenarios")

# Waypoints are `wait` keys (harness PERF-2): the key clock freezes until the goto is reached (<= 0.5 m, max 12 s).
# Routes avoid the plywood fence (z=-6, x -3..3) and the trough (x -3.5..-0.5, z -14.5..-13.5).
ROUTE_HOUSE = [[0.5, 0.0, 4.0], [1.5, 0.0, -1.0], [4.5, 0.0, -5.0], [4.5, 0.0, -9.0], [2.0, 0.0, -16.5],
               [-4.0, 0.0, -19.5], [-8.6, 0.0, -22.0]]
BOT1 = (-14.0, -22.0)
PART_Y = {"hand": 0.95, "leg": 0.6, "chest": 1.3, "head": 1.65}


def write(name, sc):
    with open(os.path.join(OUT, name + ".json"), "w") as f:
        json.dump(sc, f, indent=1)
    print("wrote", name)


def route_keys(route, t0=0.0, dt=0.6, label="route", **extra):
    keys, t = [], t0
    for p in route:
        k = {"t": round(t, 2), "goto": p, "wait": True, "wait_max": 90, "label": "%s -> %s" % (label, p)}
        k.update(extra)
        keys.append(k)
        t += dt
    return keys, t


def parts_run(dist_label, route, use_nearest, slot=2):
    keys, t = route_keys(route, label="route " + dist_label, sprint=True)
    keys[0]["slot"] = slot  # 0-based loadout index (BUG-002): 2 = assault rifle on map 0
    keys.append({"t": round(t, 2), "interact": True, "label": "open door"})
    t += 0.6
    for part in ["hand", "leg", "chest", "head"]:
        target = ("nearest_bot_" + part) if use_nearest else "point:%.2f,%.2f,%.2f" % (BOT1[0], PART_Y[part], BOT1[1])
        keys.append({"t": round(t, 2), "aim": True, "aim_at": target, "label": "aim %s %s" % (part, dist_label)})
        keys.append({"t": round(t + 1.2, 2), "aim": True, "aim_at": target, "fire": True, "label": "fire %s %s" % (part, dist_label)})
        keys.append({"t": round(t + 1.26, 2), "aim": True, "aim_at": target, "label": "after %s %s" % (part, dist_label)})
        t += 2.8
    # shots on absolute time (waits shift keys): 1 s cadence catches every 1.5 s "after" window
    return {"duration": round(t + 30, 1), "shot_every": 1.0, "mission": 0, "god": True, "keys": keys}


def single_part(dist_label, route, part, use_nearest, slot=2):
    """One aimed round per run (god mode; run with CO_AI_PASSIVE=1): the first round hits an unalerted, static bot1."""
    keys, t = route_keys(route, label="route " + dist_label, sneak=True)
    keys[0]["slot"] = slot
    keys.append({"t": round(t, 2), "interact": True, "label": "open door"})
    t += 0.8
    target = ("nearest_bot_" + part) if use_nearest else "point:%.2f,%.2f,%.2f" % (BOT1[0], PART_Y[part], BOT1[1])
    keys.append({"t": round(t, 2), "aim": True, "aim_at": target, "label": "aim %s %s" % (part, dist_label)})
    keys.append({"t": round(t + 1.5, 2), "aim": True, "aim_at": target, "fire": True, "label": "fire %s %s" % (part, dist_label)})
    keys.append({"t": round(t + 1.56, 2), "aim": True, "aim_at": target, "label": "after %s %s" % (part, dist_label)})
    return {"duration": 75.0, "shot_every": 1.0, "mission": 0, "god": True, "keys": keys}


def main():
    r5 = ROUTE_HOUSE + [[-9.0, 0.0, -22.0]]
    r20s = [[0.5, 0.0, 4.0], [1.5, 0.0, -1.0], [4.5, 0.0, -5.0], [5.5, 0.0, -18.0], [6.0, 0.0, -22.0]]
    r60s = [[16.0, 0.0, 10.0], [44.0, 0.0, -14.0]]
    for part in ["hand", "leg", "chest", "head"]:
        write("qa_part_5m_%s" % part, single_part("5m", r5, part, True))
        write("qa_part_20m_%s" % part, single_part("20m", r20s, part, False))
        write("qa_part_60m_%s" % part, single_part("60m", r60s, part, False))
    write("qa_play_parts_5m", parts_run("5m", ROUTE_HOUSE + [[-9.0, 0.0, -22.0]], True))
    r20 = [[0.5, 0.0, 4.0], [1.5, 0.0, -1.0], [4.5, 0.0, -5.0], [5.5, 0.0, -18.0], [6.0, 0.0, -22.0]]
    write("qa_play_parts_20m", parts_run("20m", r20, False))
    r60 = [[16.0, 0.0, 10.0], [44.0, 0.0, -14.0]]
    write("qa_play_parts_60m", parts_run("60m", r60, False))

    # Weapon switch spam (0-based slots 0..4 + an invalid 5), then while firing, then while sprinting.
    keys = [{"t": 0.0, "label": "idle"}]
    t = 1.0
    for i in range(16):
        keys.append({"t": round(t, 2), "slot": i % 6, "label": "spam slot %d" % (i % 6)})
        t += 0.25
    for i in range(8):
        keys.append({"t": round(t, 2), "slot": i % 5, "fire": True, "aim": True, "label": "spam+fire slot %d" % (i % 5)})
        t += 0.3
    for i in range(8):
        keys.append({"t": round(t, 2), "slot": (i % 2) * 3, "move": [0, 1], "sprint": True, "label": "spam+sprint slot %d" % ((i % 2) * 3)})
        t += 0.35
    keys.append({"t": round(t, 2), "label": "settle (expect slot idx 3)"})
    write("qa_play_switch_spam", {"duration": round(t + 3.0, 1), "shot_every": 1.5, "mission": 0, "keys": keys})
    # Switch queue: start a long switch (SMG idx1 -> rifle idx2), 0.3 s later ask for idx0. Expect idx0 at the end.
    write("qa_play_switch_queue", {"duration": 7.0, "shot_every": 1.0, "mission": 0, "keys": [
        {"t": 0.0, "label": "idle (SMG idx1)"},
        {"t": 1.0, "slot": 2, "label": "request rifle idx2"},
        {"t": 1.3, "slot": 0, "label": "request idx0 during the switch"},
        {"t": 2.0, "label": "wait (expect idx0 = active_slot 1 at the end)"}]})

    # Jump into walls, then crouch/jump under the brick-house roof (ceiling y 3.2), jump into the inner wall.
    keys, t = route_keys([[7.0, 0.0, 3.0]], label="run at concrete wall", sprint=True)
    keys += [
        {"t": t, "move": [0, 1], "sprint": True, "jump": True, "label": "jump into wall"},
        {"t": t + 0.2, "move": [0, 1], "sprint": True, "label": "press into wall"},
        {"t": t + 1.1, "move": [0, 1], "jump": True, "label": "jump into wall again"},
        {"t": t + 1.3, "move": [0, 1], "label": "press into wall 2"},
        {"t": t + 2.1, "move": [1, 0], "jump": True, "label": "strafe-jump along wall"},
        {"t": t + 2.3, "move": [1, 0], "label": "strafe along wall"},
    ]
    k2, t = route_keys([[1.0, 0.0, 4.0]] + ROUTE_HOUSE[1:], t0=t + 3.0, label="to house", sprint=True)
    keys += k2
    keys += [
        {"t": t, "interact": True, "label": "open door"},
        {"t": t + 0.6, "crouch": True, "goto": [-12.0, 0.0, -21.0], "wait": True, "wait_max": 8, "label": "crouch into house under roof"},
        {"t": t + 1.2, "goto": [-12.0, 0.0, -21.0], "jump": True, "label": "jump under roof (ceiling 3.2)"},
        {"t": t + 1.4, "goto": [-12.0, 0.0, -21.0], "label": "land under roof"},
        {"t": t + 2.4, "goto": [-13.5, 0.0, -24.5], "jump": True, "label": "jump into inner corner"},
        {"t": t + 2.6, "goto": [-13.5, 0.0, -25.5], "label": "press inner corner"},
        {"t": t + 4.0, "label": "settle"},
    ]
    write("qa_play_walls", {"duration": 60.0, "shot_every": 1.0, "mission": 0, "keys": keys})

    # Water: map 0 trough (solid 'Water' block 0.8 high), map 4 harbour basin (1.5 m quay drop into 0.8 m water).
    keys, t = route_keys([[0.5, 0.0, 4.0], [-4.0, 0.0, -3.0], [-4.5, 0.0, -11.0], [-2.0, 0.0, -12.6]], label="to trough", sprint=True)
    keys += [
        {"t": t, "goto": [-2.0, 0.0, -14.0], "sprint": True, "label": "sprint into water trough"},
        {"t": t + 1.5, "goto": [-2.0, 0.0, -14.0], "jump": True, "label": "jump in trough"},
        {"t": t + 1.7, "goto": [-2.0, 0.0, -14.0], "fire": True, "label": "fire while in trough"},
        {"t": t + 2.5, "goto": [-2.0, 0.0, -16.0], "label": "walk out south"},
        {"t": t + 4.0, "label": "settle"},
    ]
    write("qa_play_water_trough", {"duration": 45.0, "shot_every": 1.0, "mission": 0, "keys": keys})
    keys, t = route_keys([[0.0, 1.5, 42.0]], label="to quay edge", sprint=True)
    keys += [
        {"t": t, "goto": [0.0, 0.0, 33.0], "sprint": True, "label": "sprint off quay into basin"},
        {"t": t + 3.0, "goto": [0.0, 0.0, 30.0], "fire": True, "label": "fire in water"},
        {"t": t + 4.0, "goto": [0.0, 0.0, 30.0], "jump": True, "label": "jump in water"},
        {"t": t + 4.2, "goto": [0.0, 1.5, 46.0], "sprint": True, "label": "try to climb back on quay"},
        {"t": t + 8.0, "goto": [0.0, 1.5, 46.0], "jump": True, "label": "jump at quay wall"},
        {"t": t + 8.2, "goto": [0.0, 1.5, 46.0], "label": "press quay wall"},
        {"t": t + 10.0, "label": "settle"},
    ]
    write("qa_play_water_harbour", {"duration": 40.0, "shot_every": 1.0, "mission": 4, "keys": keys})
    try:
        os.remove(os.path.join(OUT, "qa_play_water_docks.json"))
    except OSError:
        pass

    # Fire while sprinting / jumping / prone, then reload while sprinting.
    keys = [
        {"t": 0.0, "label": "idle"},
        {"t": 0.8, "move": [0, 1], "sprint": True, "label": "sprint"},
        {"t": 1.8, "move": [0, 1], "sprint": True, "fire": True, "label": "fire while sprinting"},
        {"t": 3.3, "move": [0, 1], "sprint": True, "fire": True, "aim": True, "label": "ADS+fire while sprinting"},
        {"t": 4.8, "move": [0, 1], "sprint": True, "jump": True, "fire": True, "label": "jump+fire while sprinting"},
        {"t": 5.0, "move": [0, 1], "sprint": True, "fire": True, "label": "airborne fire"},
        {"t": 6.0, "move": [0, 1], "sprint": True, "reload": True, "label": "reload while sprinting"},
        {"t": 7.0, "prone": True, "label": "go prone"},
        {"t": 7.3, "fire": True, "label": "fire prone"},
        {"t": 8.5, "prone": True, "move": [0, 1], "sprint": True, "label": "sprint from prone"},
        {"t": 9.5, "label": "settle"},
    ]
    write("qa_play_sprint_fire", {"duration": 10.5, "shot_every": 0.75, "mission": 0, "keys": keys})

    # Regen cycles: step out east of the fence in view of bot0/bot2 (get shot), retreat behind the wall, wait, repeat.
    keys = []
    t = 0.0
    for cyc in (1, 2, 3):
        k, t = route_keys([[0.5, 0.0, 4.0], [1.5, 0.0, -1.0], [6.0, 0.0, -2.0]], t0=t, label="expose %d" % cyc, sprint=True)
        keys += k
        keys.append({"t": round(t, 2), "aim": True, "aim_at": "nearest_bot_chest", "fire": True, "label": "trade fire %d" % cyc})
        t += 3.0
        k, t = route_keys([[1.5, 0.0, -1.0], [0.5, 0.0, 4.0], [-4.0, 0.0, 6.0]], t0=t, label="retreat %d" % cyc, sprint=True)
        keys += k
        keys.append({"t": round(t, 2), "label": "hide + regen %d" % cyc})
        t += 12.0
    keys.append({"t": round(t, 2), "label": "end"})
    write("qa_play_regen", {"duration": round(t + 25, 1), "shot_every": 2.0, "mission": 0, "keys": keys})

    # Stealth from every angle of bot1 (house, faces +Z) by day and night: sneak a 7.5 m ring, watch 3 s per point.
    import math
    for night in (False, True):
        keys, t = route_keys([[0.5, 0.0, 4.0], [1.5, 0.0, -1.0], [4.5, 0.0, -5.0], [4.5, 0.0, -9.0], [2.0, 0.0, -16.5]],
                             label="sneak in", sneak=True)
        for deg in [90, 45, 0, -45, -90, -135, 180, 135]:  # 0 = in front of bot1 (it faces +Z)
            a = math.radians(deg)
            p = [round(BOT1[0] + 7.5 * math.sin(a), 2), 0.0, round(BOT1[1] + 7.5 * math.cos(a), 2)]
            keys.append({"t": round(t, 2), "goto": p, "wait": True, "wait_max": 15, "sneak": True, "label": "sneak ring %+d deg" % deg})
            keys.append({"t": round(t + 0.5, 2), "sneak": True, "aim_at": "point:%.1f,1.6,%.1f" % BOT1, "label": "watch bot1 from %+d deg" % deg})
            t += 3.5
        write("qa_play_stealth_%s" % ("night" if night else "day"),
              {"duration": round(t + 90, 1), "shot_every": 3.0, "mission": 0, "night": night, "keys": keys})


if __name__ == "__main__":
    main()
