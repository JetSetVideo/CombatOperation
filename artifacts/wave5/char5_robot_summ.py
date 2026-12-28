import json,sys
for l in open(sys.argv[1]):
    d=json.loads(l); c=d.get("counters",d)
    g=lambda k: c.get(k, float('nan'))
    print(d.get("label"), round(d.get("t",0),1), "plates",g("robot_plates_left"),"limbs",g("robot_limbs_left"),"crawl",g("robot_crawl"),"dead",g("robot_dead"),"top",round(g("robot_top_y"),2),"len",round(g("robot_len"),2),"debris",g("robot_debris"),"rest",g("robot_debris_resting"),"hb",g("robot_hitboxes"),"drawn",g("robot_pieces_drawn"),"us",round(g("robot_us"),1),"fx_sparks",g("fx_robot_sparks"),"y",round(g("robot_y"),2))
