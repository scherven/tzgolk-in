#!/usr/bin/env python3.12
"""Stands in for mtg-draft and mtg-play: writes down its command and MTG_* variables, and answers like them."""
import json, os, random, sys
a = sys.argv[1:]
get = lambda k: a[a.index(k) + 1] if k in a else None
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"cmd": [os.path.basename(sys.argv[0]), *a], "env": {k: v for k, v in sorted(os.environ.items()) if k.startswith("MTG_")}}) + "\n")
deck = json.loads(os.environ["FAKE_DECK"])
if a[0] == "stats":
    for d in range(2):
        print(json.dumps({"policies": [0] + [1] * 7, "game": {"seats": [{"picks": deck, "deck": deck, "colors": "WU", "score": 0.5}] * 8}}))
elif a[0] == "arena":
    if get("--log"): open(get("--log"), "w").close()
    if get("--results"):
        with open(get("--results"), "w") as f:
            for d in range(int(get("--deals"))):
                f.write(json.dumps({"deal": d, "a_seat": 0, "scores": [1, 0] if d % 3 else [0, 1]}) + "\n")
    print(json.dumps({"margin": 0.01, "margin_ci95": 0.02, "win": 0.5, "win_ci95": 0.03}))
