"""Same logits before and after the change of batch shapes? argv: directory of the code, output."""
import sys
sys.path.insert(0, sys.argv[1])
import numpy as np, torch
import net_study as S
torch.set_num_threads(2)
spec, cpu = S.load_spec(), torch.device("cpu")
g = S.Games([S.LAB / "sp-c08/c000", S.LAB / "sp-c08/c001"], spec, cpu, policy=True)
rng = np.random.default_rng(1)
rows = np.concatenate([rng.choice(np.flatnonzero(g.kind == k), 150) for k in (0, 1, 2, 4)])
r = torch.from_numpy(rows)
st = S.Study(cpu)
from types import SimpleNamespace
lp, _ = S.policy_of(S.load_net(S.C08, spec, cpu), g)
T = SimpleNamespace(on_dev=torch.from_numpy(lp))
out = {"lp": lp}
for name, cfg in (("facts", dict(facts=1, inputs="ents")), ("tok", dict(arch="tokens", tok={"act": 1}, inputs="ents", blocks=2)), ("c08", dict(init="c08", inputs="full"))):
    m = S.make({**S.CFG, "task": "distil", "name": "x", **cfg}, spec, cpu)
    torch.manual_seed(5)
    with torch.no_grad():
        for p in (m.net.act_q.weight, m.net.policy.weight): torch.nn.init.normal_(p, std=0.05)
        if name == "tok": torch.nn.init.normal_(m.p2.weight, std=0.3)
        res = m.logits(g, rows, r, m.z(g, rows, r, False))
        kl, ag = S.kl_of(*res, T)
        out[name + "_kl"], out[name + "_ag"] = kl.numpy(), ag.numpy()
        l = torch.log_softmax(res[0], 1)
        out[name] = np.concatenate([l[i, :g.nlegal[row]].numpy() for i, row in enumerate(rows)])
np.savez(sys.argv[2], **out)
