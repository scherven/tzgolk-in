. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
python3.12 - <<'P'
import sys,pathlib,shutil,json
sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools"); import model_tests as m
r=pathlib.Path("/private/tmp/claude-501/s/891920145250/scratchpad/w4check/out/run"); (r/"notes").mkdir(parents=True,exist_ok=True)
for a in ("cap2","cap-s2"):
    shutil.copy(r.parent/a/"notes.jsonl",r/"notes/i00000.jsonl"); (r/"log.jsonl").write_text(json.dumps({"iter":0,"games":60 if a=="cap2" else 8})+"\n")
    print(a, m.notes(r), m.cut_off(r))
P
