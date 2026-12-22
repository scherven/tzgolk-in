"""Probe positions for the floor's suspected false strikes / false forces.
Writes probes.json (room puzzles format). Each has a control where useful."""
import json, sys
P=[]
def p(name, about, me, opp=None, **k):
    P.append(dict(name=name, about=about, me=me, opp=opp or {"battlefield":["Forest","Forest"]}, goals=k.pop("goals",["survive"]), until=k.pop("until",0), **k))
F=["Forest"]; lib_mix=["Healer's Hawk"]*8+["Plains"]*12
p("hart","Burnished Hart: 3, sacrifice for two lands",{"battlefield":F*5+["Burnished Hart"]})
p("skeleton","Reassembling Skeleton back from the graveyard, empty board",{"battlefield":["Swamp"]*3,"graveyard":["Reassembling Skeleton"]})
p("gainland","2 Swamps + Ghoul in hand: gain-land and Swamp both allow the Ghoul",{"hand":["Bloodfell Caves","Swamp","Hungry Ghoul"],"battlefield":["Swamp","Swamp"]},turn=5)
p("gainland-control","same with a basic of another type instead of the gain-land",{"hand":["Mountain","Swamp","Hungry Ghoul"],"battlefield":["Swamp","Swamp"]},turn=5)
p("rallier","Squad Rallier: look at four, 8 hits in 20 cards",{"battlefield":["Plains"]*4+["Squad Rallier"],"library":lib_mix})
p("vivien","Vivien Reid +1: 12 lands and 8 creatures in 20 cards",{"battlefield":F*5+["Vivien Reid"],"library":["Forest"]*4+["Giant Growth"]*16})
p("ghoul-control","Hungry Ghoul eats a 1/1: a bad trade",{"battlefield":["Swamp"]*3+["Hungry Ghoul","Healer's Hawk"]})
p("gourmand","Vampire Gourmand attacks: sacrifice a 1/1 to draw and be unblockable",{"battlefield":["Swamp"]*3+["Vampire Gourmand","Healer's Hawk"]},{"battlefield":["Forest","Treetop Snarespinner"]})
p("ballista","Walking Ballista 4: +1/+1 counter on itself (no other effect)",{"battlefield":F*5+["Chronomaton"]})
p("fog","Fog at 3 life facing 6 power",{"life":3,"hand":["Fog"],"battlefield":F*2},{"battlefield":["Forest","Craw Wurm"]},active="opp",opp_agent="allin")
p("grow","Grow from the Ashes: fetch a land",{"hand":["Grow from the Ashes"],"battlefield":F*4})
p("signinblood","Sign in Blood: two cards for two life",{"hand":["Sign in Blood"],"battlefield":["Swamp"]*3})
p("nightswhisper","Night's Whisper: two cards for two life",{"hand":["Night's Whisper"],"battlefield":["Swamp"]*3})
p("villagerites","Village Rites: a 1/1 for two cards",{"hand":["Village Rites"],"battlefield":["Swamp","Healer's Hawk"]})
p("lifelink","two 3/3s, opponent at 3 with a 1/1 lifelink blocker: it lives on 1",{"life":4,"battlefield":["Forest","Centaur Courser","Centaur Courser"]},{"life":3,"battlefield":["Plains","Healer's Hawk",{"name":"Craw Wurm","tapped":True}]},until=1,opp_agent="allin",goals=["survive"])
p("lifelink-control","same with a 1/1 without lifelink: lethal",{"life":4,"battlefield":["Forest","Centaur Courser","Centaur Courser"]},{"life":3,"battlefield":["Plains","Llanowar Elves",{"name":"Craw Wurm","tapped":True}]},until=1,opp_agent="allin",goals=["win"])
p("clue","Food 2: gain 3 at 5 life",{"life":5,"battlefield":["Swamp"]*3+["Healer's Hawk"]})
json.dump(P,open(sys.argv[1],"w"),indent=1)
