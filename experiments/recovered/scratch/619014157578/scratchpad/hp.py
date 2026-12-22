import json,sys,glob,os
for rd in sys.argv[1:]:
    hp={}
    for p in sorted(glob.glob(rd+"/analysis/humanpick/i*.json")):
        j=json.load(open(p))
        if "all" in j: hp[j["iter"]]=round(j["all"]["top1"],3)
    sc=[json.loads(l) for l in open(rd+"/log.jsonl")]
    ms={r["iter"]:round(r["mean_score"],3) for r in sc if r["iter"]%10==0}
    print(os.path.basename(rd)," humanpick",hp,"\n   reward(mean_score)",ms, " ent",round(sc[-1]["ent_act"],2))
