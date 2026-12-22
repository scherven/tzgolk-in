import json
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/batches/"
B=[]
def add(name,tok={},**k):
    B.append({"name":name,"arch":"tokens","games":5000,"blocks":2,"inputs":"ents","iddrop":0.6,"libdrop":0.95,"tok":tok,**k})
add("r4-t")
add("r4-t-pool",{"kind":"pool"})
add("r4-t-drop0",{"drop":0.0})
add("r4-t-drop0.6",{"drop":0.6})
add("r4-t-d64L1",{"d":64,"layers":1})
add("r4-t-nodense",{"dense":0})
add("r4-t-bagall",{"bags":"all"})
add("r4-t-lr1e-4",lr=1e-4)
add("r4-t-h0.2",hdrop=0.2)
add("r4-t-L4",{"layers":4})
json.dump(B,open(D+"r4.json","w"),indent=0); print(len(B))
