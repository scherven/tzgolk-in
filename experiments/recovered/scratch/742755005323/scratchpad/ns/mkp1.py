import json
D = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches/"
R = dict(task="adv", games=18000, lam=0.9, boot=["a-half0", "a-half1"], epochs=6, evals=2, patience=6, lr=3e-4, width=256, blocks=6)
E = dict(inputs="ents", iddrop=0.6, libdrop=0.95)
B = [dict(name="p-E", **E, **R), dict(name="p-E-facts", facts=1, **E, **R),
     dict(name="p-C", inputs="full", init="c08", trunk_lr=0.1, **R), dict(name="p-C-facts", inputs="full", init="c08", trunk_lr=0.1, facts=1, **R),
     dict(name="p-T", arch="tokens", tok={"act": 1}, **E, **{**R, "blocks": 2}),
     dict(name="p-F", inputs="full", iddrop=0.6, libdrop=0.95, **R)]
json.dump(B, open(D + "p1.json", "w"), indent=0)
print(len(B))
