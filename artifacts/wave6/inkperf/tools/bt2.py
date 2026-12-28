# bt2.py <reps> <n> <shader,csv> ... per scene picks +NIGHT when the dump is a night level (shader names ending in ! are taken as is)
import ab,sys,subprocess,os,struct
S=sys.argv[3].split(","); print("wait",round(ab.lock()),flush=True)
try:
    for d in S:
        nt=struct.unpack("<48f",open(f"{ab.W}/dump/{d}/ink.bin","rb").read()[:192])[7]>.5
        sh=[x if not x.endswith("*") else x[:-1]+("+NIGHT" if nt else "") for x in sys.argv[4:]]
        print(d,"sl",ab.sl(),"load %.1f"%os.getloadavg()[0]); r=subprocess.run([ab.W+"/target_bench/debug/inkbench","time",sys.argv[1],sys.argv[2],f"{ab.W}/dump/{d}"]+sh,capture_output=True,text=True); print(r.stdout,r.stderr[-1500:],flush=True)
finally: ab.unlock()
