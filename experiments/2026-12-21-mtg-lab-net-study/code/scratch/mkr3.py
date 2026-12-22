import json
B = []


def add(name, **k):
    B.append({"name": name, "games": 5000, "task": "distil", "epochs": 10, "evals": 2, "patience": 20, "sched": "cos", **k})


add("r3-d-lr1e-3cos", lr=1e-3)
add("r3-d-lr1e-3cos-e30", lr=1e-3, epochs=30)
add("r3-d-lr3e-3cos", lr=3e-3)
add("r3-d-aug0.5-lr3e-3cos", lr=3e-3, aug=0.5)
add("r3-d-ents-lr3e-3cos", lr=3e-3, inputs="ents")
add("r3-d-64x1-lr3e-3cos", lr=3e-3, width=64, blocks=1)
add("r3-d-drop0.1-lr3e-3cos", lr=3e-3, iddrop=0.1)
json.dump(B, open("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches/r3.json", "w"), indent=0)
print(len(B))
