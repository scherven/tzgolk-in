# Compute options (2026-12-21)

## Answer
- **Renting is cheap.** 100 expert-iteration rounds cost about $25-40 on spot machines and take about 10-30 h. The PC alone takes 67 h.
- **The real costs are setup (about half a day) and untested scaling.** Nobody has built this on Linux or run it on more than 16 threads.
- **Recommendation: do not rent or buy yet.** Wait for the speed-ups and for a method that improves (search rounds 0-6 are flat). Then rent for bursts. Do not buy hardware.
- If you want to try it: a $5-20 pilot on one 64-core spot machine answers the open questions.

## 1. The workload in core-hours
Unit: **PE-h** = one M4 Pro performance core, fully loaded, for one hour.

Assumptions (not measured):
- An E-core = 0.4 PE, so this Mac = 10 + 4 x 0.4 = 11.6 PE.
- Mac at 20 games/s with all threads gives 0.58 PE-s per game.
- The PC at 39 games/s is then 22.6 PE. Its CPU model is unknown, and it runs 16 threads.
- Plain games at about 5 ms x 85 decisions give 0.43 PE-s. So treat every PE-h figure as -25% / +20%.
- A hyperthreaded core with both threads busy = 1.25 x one thread. It is not 2 x.

| Job | PE-h | Measured basis | PC alone |
|---|---|---|---|
| 1,000 plain games | 0.16 | 20 games/s Mac, 39 PC | 26 s |
| 1 million simulated decisions | 1.4 | 2,418 s per round (mean of play-expert rounds 1-5, about 10M simulations) | 4 min |
| 1 expert round | 14 | same | 40 min |
| 100 rounds | 1,400 | x100 | 67 h |
| 1M plain games | 160 | | 7.1 h |
| Bridge-style run | about 500 (400-600) | see below | about 22 h |

Bridge run breakdown:
- Play PPO: 1.97M games, 16.7 h of collect on the PC.
- Draft PPO: 3.9M games, 6.7 h of collect (PC and Mac).
- Scorer labels: at least 141k games.
- Not included: evals, the 900k earlier labels (about 145 PE-h), and about 6 h of GPU updates.

The E-core and PC equivalences do not matter for the home times, which are measured. They do matter for every rented time below.

## 2. Prices and speeds
All pages were read on 2026-12-21. Most are third-party trackers. Spot prices move hourly. **Check the provider's console before spending.**

| Machine | Price per hour | vCPU is | $ per physical core-h | Speed per core vs M4 P | Source |
|---|---|---|---|---|---|
| AWS c8a.48xlarge (Turin, 192 cores) spot | $3.3-3.7 us-east-1; $2.23 eu-south-2. On-demand $10.35-11.10 | full core (vendor knowledge, not on the pages) | 0.012-0.019 spot | 0.7 (0.55-0.85) | [Vantage](https://instances.vantage.sh/aws/ec2/c8a.48xlarge), [RunsOn](https://go.runs-on.com/instances/ec2/c8a) |
| AWS c8g (Graviton4) spot | 48xl $0.52 ap-south-2; 16xl $0.82 us-east-1 (on-demand $2.55) | full core | 0.003-0.013 | 0.5 (0.4-0.55) | [RunsOn](https://go.runs-on.com/instances/ec2/c8g), [Usage AI](https://instances.usage.ai/aws/ec2/c8g.16xlarge) |
| AWS c9g (Graviton5) | about 9% over c8g on-demand | full core | spot not found | about 0.6 (guess from +17-27% over Graviton4) | [price check](https://ustechautomations.com/resources/blog/graviton5-instances-price), [benchmarks](https://sparecores.com/article/aws-graviton5-benchmarks) |
| Azure F64als v7 (Turin, 64 cores) | spot $0.725; on-demand $3.87 | full core | 0.011 spot | 0.7 | [Vantage](https://instances.vantage.sh/azure/vm/f64als-v7) |
| GCP c4d-highcpu-96 (Turin, 48 cores) | spot $1.46-1.67; on-demand $3.77-3.82 | hyperthread | 0.030-0.035 spot | 0.9 with SMT | [cloudprice](https://cloudprice.net/gcp/compute/instances/c4d-highcpu-96), [Spare Cores](https://sparecores.com/server/gcp/c4d-highcpu-96) |
| Oracle E5 preemptible | about $0.015 per OCPU-h plus RAM | OCPU = 1 core | 0.017 | 0.75 with SMT (guess) | [comparison](https://controlplane.com/blog/post/cloud-vm-pricing-compared), [Oracle](https://www.oracle.com/europe/cloud/compute/pricing/). **Weak: official list not readable** |
| Hetzner AX162 (48 cores), monthly | EUR 317 limited tier / 612 standard, + setup 39 / 304 | hyperthread | EUR 0.009 / 0.017 if busy all month | 0.75 with SMT | [cloudtally](https://cloudtally.eu/blog/hetzner-june-2026-price-increase) |
| Hetzner AX102 (7950X3D, 16 cores), monthly | EUR 157 limited / 257 standard, + setup 39 / 129 | hyperthread | EUR 0.013 / 0.022 | 1.0 with SMT | same |
| OVH Advance-4 (16 cores), monthly | EUR 300 + setup about 300 | hyperthread | EUR 0.026 | 0.9 | [OVH](https://blog.ovhcloud.com/en/posts/dedicated-servers-pricing-update-h2-2026/) |
| Hetzner cloud CCX63 | EUR 853/month | hyperthread | poor | - | cloudtally |
| Hetzner auction, Vast.ai, RunPod | **not verified** | varies | one anecdote: Vast $0.006 per vCPU-h, RunPod CPU $0.03-0.04 per vCPU-h | unknown host | [anecdote](https://github.com/benholland1024/pluggybot/issues/510) |

Speed column:
- It comes from PassMark single-thread: M4 Pro 4,542, Turin 9R45 3,812, 7950X3D 4,144, Graviton4 1,946 ([Turin](https://www.cpubenchmark.net/cpu.php?cpu=AMD+EPYC+9R45), [M4 Pro](https://www.cpubenchmark.net/singleThread.html), RunsOn).
- One Geekbench 6 result gives Graviton4 [1,898](https://browser.geekbench.com/v6/cpu/9018347) against about 3,900 for M4 Pro.
- I cut the x86 figures for all-core clocks. This is judgement.
- **None of it measures our allocation-heavy engine.** Memory bandwidth and L3 per core could move any row by 1.5x.

## 3. Time and cost
Speeds assume perfect scaling.

| Option | PE | 1M games | 100 rounds | Bridge-style run |
|---|---|---|---|---|
| PC at home | 22.6 | 7.1 h, $0 | 67 h, $0 | 22 h |
| Mac + PC at home | about 34 | 4.7 h, $0 | about 45 h, $0 (needs shared search collect; not built) | about 15 h |
| c8a.48xl spot | 134 | 1.2 h, $3-4 | 10 h, $23-36 | 4 h, $8-13 |
| c8a.48xl on-demand | 134 | 1.2 h, $12 | 10 h, $108 | 4 h, $39 |
| c8g.48xl spot (ap-south-2 / us-east) | 96 | 1.7 h, $1 / $4 | 15 h, $8 / $36 | 5 h, $3 / $13 |
| Azure F64als v7 spot | 45 | 3.6 h, $3 | 31 h, $23 | 11 h, $8 |
| Oracle E5 preemptible, 64 cores | 48 | 3.3 h, $4 | 29 h, $32 | 10 h, $11 |
| GCP c4d-highcpu-96 spot | 43 | 3.7 h, $6 | 33 h, $52 | 12 h, $19 |
| Hetzner AX162 limited | 36 | 4.4 h | 39 h | 14 h. Flat EUR 356 first month |
| Hetzner AX102 limited | 16 | 10 h | 88 h | 31 h. Flat EUR 196 first month |

- Several spot machines give the same cost and less time.
- New cloud accounts often have small vCPU quotas. A 192-core request may be refused (not verified for this account).
- Spot capacity at the cheapest region's price is not guaranteed.

### Buying instead

| Hardware | Cost | PE | Break-even, running 24/7, against spot at about $0.02 per PE-h |
|---|---|---|---|
| Minisforum MS-A2 (9955HX, 64 GB) | about $1,800 ([store](https://store.minisforum.com/products/minisforum-ms-a2-workstation)) | about 14 | about 9-10 months |
| Mac mini M5 Pro, 18-core | from $1,899, only 24 GB at base ([listing](https://appleinsider.com/articles/26/10/05/mac-mini-m5-pro-review-mini-gets-serious-with-one-caveat)) | about 15-18 (guess) | about 8 months |
| Used 2 x EPYC 7763 server (128 cores) | about $2,500-4,000, **guess**: only CPU prices found (about $500 sold, more asked, [tracker](https://pcpartvalue.com/cpu/amd-amd-epyc-7763-server)) | about 70 | about 3-4 months; about 15 months against the cheapest spot |

- Power is taken as $0.17 per kWh (assumed): 0.14 kW for the mini PC, 0.6 kW for the server.
- DDR RAM is near record prices ([report](https://www.pcgameshardware.de/RAM-Hardware-154108/News/DDR5-chips-cheaper-RAM-prices-higher-memory-crisis-December-2026-1562200/)).
- Any engine speed-up of S multiplies every break-even time by S, unless there is S times more work.
- **Verdict: do not buy.** A used server only pays off with months of nonstop jobs, and it is loud and hot.

## 4. What it takes to run here
Checked by reading only. Nothing was built.

**Linux build: looks fine.**
- The only OS-specific Rust I found is in `selfplay/src/nn.rs` (Accelerate on macOS, a built-in kernel elsewhere) and `selfplay/src/records.rs` (a Windows file flag).
- `bench.py` handles Linux. The `ppo.py` platform branches look safe.
- `selfplay/tools/service.py` is macOS-only (launchd, caffeinate) and is not needed.
- You need: the pinned nightly `nightly-2026-11-19`, a C compiler (zstd, mimalloc), Python 3.12 and torch. A CPU build of torch is enough.
- Set `RUSTFLAGS="-C target-cpu=native"`. Without it the x86 build of the net kernel uses only SSE2. **The PC build probably has the same gap** (no flag in `mtg/.cargo`), so test it there for free. The net is about 7% of search time, so the gain is small.
- Not checked: phase's own crates for platform code.

**Data to copy** (under 1 GB without build output):
- Both repos (`phase.nosync` at `tzgolk/base` exists only on the Mac; leave out `target/`, 8.9 GB).
- `mtg/phase.nosync/client/public/{card-data,coverage-data,draft-pools}.json` (card data is 97 MB).
- `mtg/data.nosync/draft-pools.json` (48 MB), the nets, `state.pt`, and the decks file named by `MTG_HUMAN_DECKS`.

**How to run it: skip the helper protocol for search.**
- `expert.py` does not use shared collect. Run the whole job on the rented box instead.
- Training on CPU should take under a minute per round (the Mac benchmark trains 15k rows/s on CPU, with a different shape).
- Over SSH: push code and data, start the job, `rsync` the run folder back after every chunk or round.

**Exposing trainctl is risky.**
- It serves plain HTTP on `0.0.0.0`.
- One token is shared by all machines, and it also goes in the dashboard URL.
- The API can start and move jobs, and job runs hold arbitrary commands. Treat a leaked token as remote code execution on every paired machine.
- Never forward port 8765 on the home router.
- If you want PPO shared collect with a cloud helper:
  - Block inbound 8765 on the box.
  - Tunnel with `ssh -L 8766:localhost:8765` and pair the peer as `http://127.0.0.1:8766`. The owner calls the helper, so this direction is enough.
  - The helper also fetches files from the owner, so it needs `ssh -R` for the Mac's server. That hands the box the Mac's token.
  - Use a throwaway token and remove it afterwards.

**If a machine disappears**
- Notice: about 2 min on AWS (from memory, not checked today), [30 s on Azure](https://learn.microsoft.com/azure/virtual-machines/spot-vms), 2 min on Oracle.
- `expert.py` on the box: the unfinished chunk is deleted and replayed on restart. **If the disk goes with the VM, everything not synced back is lost.**
- PPO helper: `shared_collect.py` replays a failed or late share on the owner and skips that helper for 5 min. One iteration is slower; nothing is lost.

**Things that will bite on big machines** (from the code; not tested):
- `--chunk 100` games on 192 threads leaves most cores idle. Games are also split statically over threads, and the slowest thread already has 18-44% extra work.
- Fix that first: shared work queue, or bigger chunks and rounds, or several processes of 16-32 threads each.
- At 1-5 GB per process, c8a's 384 GB and c8g's 2 GB per core are enough.

## 5. Decision rule
Let **H** = PE-h of the experiment / 22.6 / S, where S is the engine speed-up. H is the hours on the PC.

| Case | Do |
|---|---|
| H under 24 h | Run at home |
| H 24-72 h, and you are not waiting on the result | Run at home over a weekend |
| H over 48 h and it blocks the next decision, or several arms are wanted at once | Rent spot, about $0.02 per PE-h |
| Month-long nonstop work | Price a Hetzner AX162 limited server or auction box |
| The method is still flat | Do not rent. More compute has not been shown to help |

| Speed-up S | 100 rounds on PC | 4 arms of 100 rounds | 1 bridge-style run |
|---|---|---|---|
| 1 | 67 h: rent if blocking | 11 days: rent | 22 h: home |
| 2 | 33 h: home over a weekend | 5.5 days: rent | 11 h: home |
| 3 | 22 h: home | 3.7 days: rent if blocking | 7 h: home |
| 5 | 13 h: home | 2.2 days: borderline | 4 h: home |

- At S of about 3, a single experiment of today's size no longer needs renting.
- Renting stays useful for parallel arms and for runs 10x larger.

## Before spending: the pilot
Rent one 64-core spot machine for 2-3 h (under $5). Measure:
1. Plain games/s at 1, 16 and 64 threads. This replaces the speed column.
2. One search chunk, one process against four.
3. The same net's parity against the Mac.

It changes the decision if per-core speed is under 0.4 PE, or if 64 threads give less than 40 times one thread. In either case use several small machines, or stay home.

Creating a cloud account and spending money are your calls. I did not sign up for anything.

## Not checked
- The PC's CPU and GPU models. Check these first: they set the whole home baseline.
- Engine speed on any other CPU. No Linux build was made. No benchmark was run for this report.
- Official AWS, GCP, Azure and Oracle price pages (trackers only).
- Hetzner stock and auction listings, Vast.ai and RunPod CPU offers, cloud quotas, taxes, data transfer fees.
