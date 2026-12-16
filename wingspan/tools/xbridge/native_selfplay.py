#!/usr/bin/env python3
"""Their bundled net against itself in *their* engine: the reference for the
bridge calibration (xarena --ours theirs runs the same net in our engine).

    <their venv>/bin/python -I tools/xbridge/native_selfplay.py --games 200 --out FILE.jsonl [--sample]

Appends one line per game; rerunning skips games already in FILE (resume).
"""
from __future__ import annotations

import argparse
import json
import os
import random

import torch

from wingspan import cards, release, state
from wingspan.engine import core
from wingspan.players import loaders
from wingspan.training import policy


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--games", type=int, default=100)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--out", required=True)
    ap.add_argument("--sample", action="store_true", help="sample from the policy instead of argmax")
    args = ap.parse_args()
    torch.set_num_threads(1)
    device = torch.device("cpu")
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
    done = set()
    if os.path.exists(args.out):
        for line in open(args.out):
            done.add(json.loads(line)["game"])
    birds, bonuses, goals = cards.load_all()
    with open(args.out, "a") as f:
        for g in range(args.games):
            if g in done:
                continue
            rng = random.Random(args.seed * 100003 + g)
            gs = state.new_game(rng, birds, bonuses, goals, num_players=2)
            eng = core.Engine.play_one_game(
                gs,
                [agent, agent],
                split_setup_bonus=True,
                split_setup_food=True,
                combine_gain_food=True,
                verbose_turn_log=False,
            )
            scores = [p.final_score for p in eng.state.players]
            f.write(json.dumps({"game": g, "scores": scores}) + "\n")
            f.flush()


if __name__ == "__main__":
    main()
