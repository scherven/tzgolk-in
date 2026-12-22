---
id: 2026-12-21-mtg-lab-ppo-noise
title: Why play PPO stopped improving - gradient signal vs noise at the plateau (c08)
area: mtg
kind: probe
status: stopped
started: 2026-12-21 18:16
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: reconstructed (lab queue step files and logs, mtg/research/bridge2/03-ppo-noise.md draft of 20:50, transcript c33f5133; see Sources)
related: [2026-12-21-mtg-lab-avg-nets, 2026-12-21-mtg-lab-net-study, 2026-12-21-mtg-lab-decision-bank]
---

## Question
The bridge run's play PPO went almost flat after iteration ~1,000. Is that because, at the plateau, a 1,000-game PPO update is mostly
noise, and if so what knob (batch, passes, learning rate, lambda, critic, weight averaging) would help the next run?
Asked as part of the user's 2026-12-21 18:06 (local) request: "can we try bigger nets, more training, etc or is a paradigm shift
needed? have agents (and yourself) think on this and run experiments. if we're limited by compute, think about that too"
(session c33f5133). The answer sets the next run's update settings.

## Setup
- Code (uncommitted when recorded; snapshots in `code/`): `mtg/tools/ppo_noise.py` (per-group gradients, Adam-unit critical batch,
  parity), `mtg/tools/ppo_steps.py` (real updates, held-out gains, function-space KL, scans along the mean update),
  `mtg/tools/critic_fit.py` (better critics), and helper scripts in `mtg/data.nosync/lab/ppo-noise/*.py|*.sh` (copied to
  `code/lab-ppo-noise/`). Committed: `mtg/tools/gen_selfplay.py`, `mtg/tools/lab_queue.py`, `mtg-play extras` (`mtg/ai/src/extras.rs`),
  all commit `7000577`; trainer `selfplay/train/ppo.py`.
- Data: `cpu/020-gen-c08-20k` = 20,000 self-play games of c08 (`runs/bridge-play/nets/i01960.safetensors`) into
  `mtg/data.nosync/lab/sp-c08` (20 chunks, 41.6 min), then `cpu/021-extras-c08-20k` (coming draws + visible objects per record,
  16.5 min; format `mtg/research/bridge2/EXTRAS.md`). Note: sp-c08 used the final drafter's decks, which the play run never saw.
- Queue steps (all JSON in `code/queue-steps/`), GPU lane, nice 5, 2 threads: `050-noise-parity`, `050-noise-grads-t0..t2`,
  `050-noise-upd-t0`, `050-noise-upd-std-a`, `045-noise-v1/v2-grads-c08`, `045-noise-v2b-rms-c08` (first attempt rc 1: MPS out of
  memory; rerun ok), `044-noise-v2c-grads-c08`, `044-noise-v2d-path`, `044-noise-v3-upd-std`, `-v3b-heldout-std`, `-v3c-func-std`,
  `-v3d-signaldir`, `-v3e-scan-std`, `045-noise-func-std-a`, `045-noise-kldrift`, `045-noise-upd-lr1e-4-a`, `045-noise-upd-lr3e-5-a`.
- Scale: 20 updates of 1,000 games each with the run's settings (3 passes, lr 3e-4, minibatch 4096, clip 0.2, ent 0.01, gae 0.8);
  400 groups of 50 games for the gradient statistics; run's 197 saved nets compared on 16,384 decisions.
- Arms: lambda 0 / 0.5 / 0.8 (run) / 0.95 / 1.0, with/without entropy bonus; lr 3e-4 / 1e-4 / 3e-5; 1 pass vs 3.
  No phase-AI arm (this is an analysis of gradients, not a strength test).

## Decision rule
Written at 19:08 local, after a first look at 2,000 games and before the rest (03-ppo-noise.md section 1):
1. If half or more of a 1,000-game gradient is signal (critical batch < 1,000 games in Adam units), the noise hypothesis is wrong.
2. If the critical batch at i00000 and i00400 is within 2x of c08's, the noise was the same while the run improved, and noise alone
   does not explain the stop.
2b. avg(i1520-1960) vs avg(i1060-1500) over 3,000 deals: above 50% beyond the interval = still climbing (see `2026-12-21-mtg-lab-avg-nets`).
2c. If the signal of the gradient at the averaged net is under a quarter of c08's, most of c08's signal is the pull back to the centre.
3. A better critic goes into the next run if it raises the real gain per step of equal noise (judged by lambda 1) by >= 1.22x
   (= 1.5x fewer games), interval clear of 1 (rule changed 19:42, before any critic was fitted).
4. A net made from the 20,000 games must beat c08 over 1,500 paired deals (95% interval above 50%), then on 3,000 fresh deals,
   and beat avg-1060-1960 to say more than averaging.
5. (20:21, before its arenas) c08 + 0.1 x mean gradient step: predicted ~+2 points when both sample, 0 to +0.5 when both take the top
   move. A clear top-move win means the "signal is only 'be less random'" reading is wrong.

## Results
From the finished steps (95% intervals; "points" = percentage points of win rate):
- Parity: recomputed log-probs match the recorded ones (max diff 2.3e-4 over 161,798 decisions); random-sign control gives zero signal.
- Critical batch at c08, Adam units: **23,100 games (20,500-26,400) at lambda 0.8**; signal share of a 1,000-game gradient 4.2%.
  lambda 0: 4,400; 0.5: 8,300; 0.95: 81,900; 1.0: 292,000 (189,000-643,000). In raw units it looks far better (970 games).
- Real share of the run's (lambda 0.8) signal, judged by unbiased lambda 1: 0.65 +-0.20.
- One real update: **+38.4 +-1.1 points on its own 1,000 games, -0.21 +-0.16 on other games** (lambda 0.8; 20 updates / 40 pairs);
  8.9% (8.0-9.8%) of its policy change is signal; noise 0.0108 KL, mostly the trunk (0.0046).
- Mean of 16 updates applied x1/x3/x6: sampling-player gain -0.05 / -0.33 / -1.09, i.e. the common part pushes toward more random play.
  Plain gradient step of the same games: +2.2 points at KL 0.03 (sampling player), ~0 (+0.2 +-1.9) top-move player (2 chunks only).
- Run's own path (`044-noise-v2d-path`, `045-noise-kldrift`): 10-iteration step KL 0.106 (it 0-50) to 0.083 (1,800-1,960), pull-back
  between neighbouring steps -25% throughout: the noise was the same from the start; what shrank was the distance left. KL between
  plateau nets saturates (0.09 at 10 its, 0.57 at 900): a cloud, not a free walk.
- Advantage variance sources at c08: critic jumps when only my own move resolves 33%, draws ~half.
- Toy confirmation of "heat" = lr x passes / sqrt(minibatch) as the single knob; averaging and lower-noise gradients are the only
  things that beat the trade.
- Result logs: `results/*.txt` (verbatim queue logs of the main finished steps). Big outputs: `mtg/data.nosync/lab/ppo-noise/`.
- Queue stopped on 2026-12-22 at 00:29 on the user's word; unfinished steps wait in their queues and resume from their files.

## Verdict
Rule 1: **holds** - at c08 a 1,000-game update is ~96% noise in Adam units. Rule 2b: the centre stood still (0.507 +-0.010).
Rules 2, 2c, 3, 4, 5: PENDING (steps queued, below). Confound: sp-c08 used decks the play run never saw, so part of c08's "signal"
may be "learn the new decks"; the same measurements on the run's own decks are pending (`045-gen-*-old*`).

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (the comparison of critics, which are trained, and noise tests at older nets) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Still queued when the lanes were paused (~20:33 local, the other session paused them because the Mac's swap was 94% full):
GPU `044-noise-v3f-scan-dir08`, `-v3g-grads-c08-low`, `-v4a-upd-{1pass,lr1e-4,lr3e-5}`, `-v4b-heldout-*`, `-v4c-upd-shuffled`,
`-v4d-scan-shuffled`, `-v4e-scan-*`, `-v6-search`, `045-noise-v4-func-*`, `-v5-crit-{ents,oracle}`, `-v9-whole-nets`,
`046-noise-v8-grads-c08-5k`, `050-noise-v5-crit-dense`; CPU `045-gen-{0-old-c08,1-old-avg,i00000-old,i00400-old,i01000-old}`,
`044/045/046/050-noise-arena-*` (temperature-1 controls, dir08 x0.1, noise6 seeds). Fill Results/Verdict from
`mtg/research/bridge2/03-ppo-noise.md` once it is final. Do not re-measure the c08 critical batch without a new reason.

## Sources
- Certain (logs): `mtg/data.nosync/lab/queue/gpu/*noise*.{json,log,done}`, `cpu/020-*`, `cpu/021-*`, `runs/lab-gpu/log.jsonl`.
- Numbers quoted from the draft write-up `mtg/research/bridge2/03-ppo-noise.md` (untracked, 20:50 draft; may still change).
- Why: user message in transcript `c33f5133-be31-4c27-a4d8-88f3b7b7589e.jsonl` (2026-12-21 23:06 UTC = 18:06 local).
- Code snapshots copied 2026-12-21 ~21:00 local from the working tree; the tools may change after this.
