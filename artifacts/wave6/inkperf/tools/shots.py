# shots.py <tag> <new|old>:<var> <missions,csv> [ENV=V ...]  -> cap/<tag>/m<i>/*.png (3200x1800)
import sys,os,subprocess,shutil,glob
import ab
tag,cfg,ms=sys.argv[1:4]; env=dict(os.environ,CO_NO_MENU="1",CO_AI_PASSIVE="1"); env.update(e.split("=",1) for e in sys.argv[4:])
t="repo2" if cfg[0]=="n" else "base"; d=f"{ab.W}/{t}/crates/co_game/assets/shaders/render/"; o=f"{ab.W}/set_{t}"
ab.lock()
try:
    for f in os.listdir(o):
        v=f"{ab.W}/var/{cfg[4:]}/{f}"; shutil.copy(v if os.path.exists(v) else f"{o}/{f}",d+f)
    for m in ms.split(","):
        out=f"{ab.W}/cap/{tag}/m{m}"; shutil.rmtree(out,ignore_errors=True); os.makedirs(out)
        p=subprocess.run(["caffeinate","-dims",f"{ab.W}/{'target2' if t=='repo2' else 'target_base'}/debug/combat_operation","--scenario",f"ip_night_m{m}","--mission",m,"--no-hud","--shots",out,"--width","1600","--height","900"],env=env,capture_output=True,text=True)
        for i,f in enumerate(sorted(glob.glob(out+"/*.png"))): os.rename(f,f"{out}/{i}.png")
        if "SUMMARY" not in p.stdout: print(m,(p.stdout+p.stderr)[-900:])
        else: print(m,len(glob.glob(out+"/*.png")),end=" ")
finally:
    ab.unlock()
    for f in os.listdir(o): shutil.copy(f"{o}/{f}",d+f)
print()
