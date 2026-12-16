#!/usr/bin/env python3
"""bmboucher/wingspan's net against itself in *their* engine, logging each
seat's setup hand, kept birds and final mat, for bird rankings
(tools/bird_value.py rank --files ... --players N).

    <their venv>/bin/python -I tools/xbridge/native_birdlog.py --games N --out FILE.jsonl
        [--players 2] [--seed 1] [--shard K --shards M] [--sample]

Output lines use ppo_collect's bird-log format with our card ids (matched by
bird name): {"seed","n","first","past":null,"scores","seats":[{"dealt","kept",
"drawn":[],"played":[[bird,-1]]}]}. Their engine does not expose draws or play
rounds here, so `drawn` is empty and `played` is the final mat (round -1).
The game index is stored in "game"; rerunning skips games already in FILE
(resume), and each line is one whole game, so Ctrl-C loses at most the game
in flight. --shard/--shards splits the game indices across processes (one
FILE each).

Their net was trained on 2-player games; with --players > 2 it plays outside
its training range.
"""
from __future__ import annotations

import argparse
import json
import os
import random
import sys

import torch

from wingspan import cards, release, state
from wingspan.engine import core
from wingspan.players import loaders
from wingspan.training import policy


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--games", type=int, default=100)
    ap.add_argument("--players", type=int, default=2)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--shard", type=int, default=0)
    ap.add_argument("--shards", type=int, default=1)
    ap.add_argument("--out", required=True)
    ap.add_argument("--ids", required=True, help="JSON {bird name: our card id}")
    ap.add_argument("--sample", action="store_true", help="sample from the policy instead of argmax")
    args = ap.parse_args()
    torch.set_num_threads(1)
    device = torch.device("cpu")
    ids = json.load(open(args.ids))
    rd = release.release_dir()
    net, _ = loaders.load_policy_net(rd / "last.pt", device)
    net.eval()
    setup_net = loaders.load_setup_net(rd, device)
    if args.sample:
        from wingspan.players import factory, spec

        sp = spec.parse_player_spec("release", rd)
        agent, _ = factory.build_agent(sp, device, random.Random(args.seed), greedy=False)
    else:
        agent = policy.greedy_agent(net, device, setup_net=setup_net)

    dealt: dict[int, list[int]] = {}
    orig_deal = core.Engine.deal_setup_inputs

    def deal_setup_inputs(self, player):
        out = orig_deal(self, player)
        dealt[player.id] = [ids[b.name] for b in out[0]]
        return out

    core.Engine.deal_setup_inputs = deal_setup_inputs
    kept: dict[int, list[int]] = {}
    orig_setup = core.Engine._setup_phase

    def setup_phase(self, *a, **k):
        r = orig_setup(self, *a, **k)
        for p in self.state.players:
            kept[p.id] = [ids[b.name] for b in p.hand]
        return r

    core.Engine._setup_phase = setup_phase

    done = set()
    if os.path.exists(args.out):
        for line in open(args.out):
            try:
                done.add(json.loads(line)["game"])
            except json.JSONDecodeError:
                pass
    birds, bonuses, goals = cards.load_all()
    n = args.players
    try:
        with open(args.out, "a") as f:
            for g in range(args.shard, args.games, args.shards):
                if g in done:
                    continue
                rng = random.Random(args.seed * 100003 + g)
                gs = state.new_game(rng, birds, bonuses, goals, num_players=n)
                first = gs.current_player
                dealt.clear(); kept.clear()
                eng = core.Engine.play_one_game(
                    gs, [agent] * n, split_setup_bonus=True, split_setup_food=True,
                    combine_gain_food=True, verbose_turn_log=False,
                )
                seats = []
                for p in eng.state.players:
                    mat = [ids[pb.bird.name] for row in p.board.values() for pb in row]
                    seats.append({"dealt": dealt[p.id], "kept": kept.get(p.id, []), "drawn": [],
                                  "played": [[b, -1] for b in mat]})
                f.write(json.dumps({"game": g, "seed": args.seed * 100003 + g, "n": n, "first": first, "past": None,
                                    "scores": [p.final_score for p in eng.state.players], "seats": seats}) + "\n")
                f.flush()
    except KeyboardInterrupt:
        print("native_birdlog: interrupted; finished games are kept", file=sys.stderr)


if __name__ == "__main__":
    main()
