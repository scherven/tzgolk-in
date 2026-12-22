# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T06:04:29.389Z UTC).
# Writes search-play2/steps.json and its trainctl job.
mkdir -p data.nosync/search-play2 data.nosync/runs/search-play2 && python3.12 - <<'EOF'
import json
R="{repo}/mtg"
N=R+"/data.nosync/bridge/nets/play-accepted-c01.safetensors"
N0=R+"/data.nosync/bridge/nets/play-accepted-c00.safetensors"
env=["/usr/bin/env","MTG_FORMAT=set:FDN",f"MTG_HUMAN_DECKS={R}/data.nosync/bridge/decks-current.jsonl",f"MTG_DECK_MODEL={R}/data.nosync/bridge/s-current.json","nice","-n","15",R+"/data.nosync/heur-lab/bin/mtg-play7","arena"]
def step(name,a,b,deals,seed):
    return {"name":name,"cmd":env+["--a",a,"--b",b,"--deals",str(deals),"--players","2","--threads","6","--seed",str(seed),"--quiet","--out","{out}/"+name+".json","--log","{out}/"+name+".bin.zst"]}
S=f"search:{N}@sims=16,k=4,end=1"
steps=[step("end-vs-c00",S,f"net:{N0}",100,22),
       step("end-vs-heur",S,"bot:heuristic",60,21),
       step("net-vs-c00-log",f"net:{N}",f"net:{N0}",100,22)]
json.dump({"out":"{repo}/mtg/data.nosync/search-play2","steps":steps},open("data.nosync/search-play2/steps.json","w"),indent=1)
EOF
echo mac > data.nosync/runs/search-play2/OWNER; echo '{"kind": "job", "iters": 3, "cmd": ["{py}", "mtg/tools/lab_job.py", "mtg/data.nosync/search-play2/steps.json", "--job", "{run}"]}' > data.nosync/runs/search-play2/config.json; # [removed: trainctl start of run search-play2 via the local API, which reads the trainctl token] echo; nice -n 15 python3.12 /private/tmp/claude-501/s/619014157578/scratchpad/agentwr.py data.nosync/argmax/ab-argmax.jsonl; tail -1 data.nosync/argmax/ab-noeffect-heur.log
