import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import torch, net_study as S
m = S.make({**S.CFG, "task": "adv", "name": "x", "init": "c08", "inputs": "full", "facts": 1}, S.load_spec(), torch.device("cpu"))
c = S.load_net(S.C08, S.load_spec(), "cpu")
print(m.net.act1.weight.shape, (m.net.act1.weight[:, :72] == c.act1.weight).all().item(), (m.net.stem.weight == c.stem.weight).all().item(), m.net.policy.weight.abs().max().item())
