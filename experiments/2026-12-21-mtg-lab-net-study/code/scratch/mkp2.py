import json
D = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches/"
R = dict(task="adv", games=18000, lam=0.9, boot=["a-half0", "a-half1"], epochs=6, evals=2, patience=6, lr=3e-4, width=256, blocks=6)
E = dict(inputs="ents", iddrop=0.6, libdrop=0.95)
B = [dict(name="q-E-s0", **E, **R), dict(name="q-Ef-s0", facts=1, **E, **R),
     dict(name="q-C0-s0", inputs="full", init="c08", freeze=1, save=1, **R),
     dict(name="q-T-s0", arch="tokens", tok={"act": 1}, **E, **{**R, "blocks": 2}),
     dict(name="q-E1-s0", **E, **{**R, "width": 64, "blocks": 1}),
     dict(name="q-E512-s0", **E, **{**R, "width": 512})]
json.dump(B, open(D + "p2.json", "w"), indent=0)
S1 = [{**c, "name": c["name"][:-1] + "1", "seed": 1} for c in B[:4]]
json.dump(S1, open(D + "p3.json", "w"), indent=0)
print(len(B), len(S1))
