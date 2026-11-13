import json, sys
for d in sys.argv[1:]:
    print("==", d)
    for l in open(d + "/metrics.jsonl"):
        m = json.loads(l)
        c = m.get("counters", {})
        net = {k[4:]: round(v, 2) for k, v in c.items() if k.startswith("net_")}
        p = m.get("player") or {}
        w = m.get("window") or {}
        print(m["png"], "t=%.1f" % m["t"], "hp=%s" % p.get("hp"), "pos=%s" % [round(x, 2) for x in p.get("pos", [])], "p50=%.0fms" % (w.get("ms_p50") or 0), json.dumps(net, separators=(",", ":")))
