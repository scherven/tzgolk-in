# Setting up the second training computer (for Claude on Windows)

You are Claude Code on the user's second computer, a Windows PC on the same Wi-Fi as their Mac. The Mac is their work machine. This PC exists so MTG training can run here instead, and runs move between the two on request.

**Your job:**
1. Get this PC able to build and run the MTG training stack.
2. Pair it with the Mac.
3. Benchmark it.
4. Prove a run can switch both ways.

**Then stop:** don't start real training; the user reviews the training setup first.

Read `mtg/TRAINING.md`, `mtg/README.md` and `selfplay/tools/trainctl.py` (its top docstring) for context.

## Standing rules (from the user)

- **Never push** anything to any remote, from either computer. Code moves between the two computers as git bundles over the LAN (`trainctl.py sync-code`).
- **Commit as you go**, in topic-sized commits. Never commit data, and never commit the user's scratch files.
  - Commits made here must reach the Mac too. Tell the user, and ask the Claude on the Mac (the user relays) to run `trainctl.py sync-code <this PC's name>`.
  - Better: keep code changes to a minimum here, and make portability fixes in small commits.
- **Don't start training** until the user has reviewed the setup. Smoke tests (1–2 iterations in a scratch run) are fine.
- **Hold out 17Lands comparison data.** Never train on the held-out split (see TRAINING.md "Human data").
- **No downloads** beyond what this guide names without asking: toolchains, Python packages, and the phase repo. Antikythera comes from the Mac, not from the internet.
- **No notifications** from jobs. Have results ready for when the user asks.
- **Long Python jobs** write state to a file and survive Ctrl-C without losing progress.
- **Engine refusals** get reported, not fixed now.

## What is already decided

- **Training stack:**
  - Rust game binaries are under `mtg/` and `selfplay/`, built on two rules engines, each a checkout on branch `tzgolk/base`: phase-rs at `mtg/phase.nosync`, and Antikythera at `mtg/antikythera.nosync` (since 2026-12-22, for `aky-play`).
  - Python training is `selfplay/train/ppo.py` and `mtg/train/*`, using torch.
- **Portability:**
  - Off macOS, net inference uses a built-in matrix kernel. Its output matches the Mac's to 2e-6.
  - `ppo.py` runs without the POSIX `resource` module.
  - Records use `NUL` instead of `/dev/null`.
  - Nothing else POSIX-only is known, **but none of this has ever been built or run on Windows.** You are the first.
- **Moving runs** (`selfplay/tools/trainctl.py`, standard library only):
  - Each computer runs `trainctl.py serve` (port 8765), which also serves a dashboard.
  - `switch` stops a run, copies what changed, and resumes it on the other computer with that computer's own build, threads and torch device.
  - Both computers must be on the same commits.
- **Benchmark:** `mtg/tools/bench.py` writes `mtg/data.nosync/bench/<host>.json`, which the dashboard shows.

## Steps

Use PowerShell. Where a step fails, prefer a small portable fix in our code (`mtg/`, `selfplay/`) over workarounds. **Never** make one-card hacks in phase.

### 1. Toolchains

- **Git for Windows.**
- **Rust via rustup**, with the MSVC toolchain. That needs the Visual Studio Build Tools' "Desktop development with C++" workload, because zstd and mimalloc compile C.
  - The repo pins the nightly in `mtg/rust-toolchain.toml`; rustup installs it on the first build.
- **Python 3.12** (`py -3.12`) with `torch numpy safetensors pandas scikit-learn`.
  - With an Nvidia GPU, install the CUDA build of torch and check that `torch.cuda.is_available()` is true.
- **Defender:** exclude the repo folder from real-time scanning if builds are slow (ask the user first; it's a security setting).

### 2. Code

Pick a short path, for example `C:\src`. Long paths break Rust builds on Windows; also run `git config --global core.longpaths true`.

```powershell
git clone https://github.com/scherven/tzgolk-in C:\src\tzgolk-in
git clone https://github.com/phase-rs/phase C:\src\tzgolk-in\mtg\phase.nosync
```

Don't clone Antikythera: step 4 brings it, with our commits and the right settings. If a copy from GitHub is already in the folder that `mtg\Cargo.toml` names, `sync-code` uses it, unless Git changed its line endings; then it says what to do.

GitHub's tzgolk-in is behind the Mac, which has unpushed commits, and `tzgolk/base` exists only on the Mac. Both arrive in step 4.

### 3. Pair with the Mac

The user starts the server on the Mac and gives you its address and token:
- they run `python3.12 selfplay/tools/trainctl.py init --name mac` once, then `... serve`;
- the token is in `~/.trainctl.json` on the Mac.

```powershell
cd C:\src\tzgolk-in
py -3.12 selfplay\tools\trainctl.py init --name pc --token <TOKEN> --device <cpu|cuda>
py -3.12 selfplay\tools\trainctl.py pair mac http://<MAC-IP>:8765
py -3.12 selfplay\tools\trainctl.py serve        # leave running (its own terminal)
```

- **Firewall:** Windows asks whether to allow Python on private networks. The user must click Allow; you can't.
- **Mac side:** it needs `trainctl.py pair pc http://<PC-IP>:8765` (the `serve` line prints this PC's IP).
- **Config:** `--threads` defaults to cores − 2. `trainctl.py init` keeps the config in `%USERPROFILE%\.trainctl.json`.

### 4. Same commits as the Mac, and the data

```powershell
py -3.12 selfplay\tools\trainctl.py sync-code mac   # fast-forwards tzgolk-in main, phase and Antikythera from the Mac
py -3.12 selfplay\tools\trainctl.py sync-data mac   # card data and human data, ~0.4 GB; rerun to resume
```

- **`sync-code`** prints a line per repository and ends with code 1 if one is "NOT UPDATED".
  - It sets up the Antikythera folder that `mtg\Cargo.toml` names (now `mtg\antikythera-layer.nosync`) when there is none: 33,000 small files, 13 MB to copy. It can be interrupted and run again.
  - It turns `core.longpaths` on and `core.autocrlf` off there. The longest path is 222 characters below the checkout, 268 from `C:\src\tzgolk-in`; Windows stops at 260 otherwise. The card files are compiled in byte for byte.
  - **A PC last updated before 2026-12-22, 18:00 runs it twice:** its old `trainctl.py` knows nothing of Antikythera and only brings the new one. After that, new tools take over by themselves. The Mac's server must have been restarted before (`mtg/ENGINE_SWITCH.md`, "Getting it to the PC").
  - "local changes" also means new files among the code, and edits on top of the right commit: both would be compiled in. "NOT IN IT" names edits on the Mac that aren't committed and so didn't come.
- **`sync-data`** copies the following:
  - phase's generated `client/public/card-data.json` and `coverage-data.json`;
  - `mtg/data.nosync/draft-pools.json` and `mtg/data.nosync/cubes/`;
  - the human deck model, decks and pools (`mtg/data.nosync/human/*.json*`);
  - the pretrained nets.
- **`--all`** also copies the 17Lands downloads and the pick-pretraining shards (~8 GB). Only use it if pretraining should run here.
- **Card data is copied, not generated:** generation is a bash script in phase.
- **Missing `mtg/data`:** the code reads `mtg/data/...`, which on the Mac is a symlink to `mtg/data.nosync`. If it's missing here, run `cmd /c mklink /J C:\src\tzgolk-in\mtg\data C:\src\tzgolk-in\mtg\data.nosync`.

### 5. Build

```powershell
cd C:\src\tzgolk-in\mtg
$env:CARGO_TARGET_DIR = "target.nosync"
cargo build --release --workspace
```

- **Expect:** a long first build (all of phase; the Mac takes about 10 minutes).
- **For iteration:** use `cargo check`, and `--bin X` for one binary. Release builds have no LTO since 2026-12-22, so they serve for training and iteration alike.
- **Binaries** end in `.exe`. trainctl and bench.py handle that.
- **"failed to load manifest" with `antikythera` in it:** the checkout is missing. No program can be built without it, `mtg-play` neither. Run `sync-code` again and read its lines.
- **From the Mac, any time later:** `py -3.12 selfplay\tools\pc_update.py setup --peer mac` once. Then `trainctl.py start pc-update --machine pc` on the Mac updates all three repositories here and builds. "built" in its note means that the programs were asked and are from this code.
- **If phase itself fails to compile on Windows:** report the exact error before patching phase. The fallback is WSL2 (Ubuntu), where everything should work as on Linux, but ask the user before switching.

### 6. Verify

1. Run `cargo test --release` in `selfplay/`.
2. **Inference parity:**
   - Take any net in `mtg/data.nosync/pretrain/*/net.safetensors` that has an entity encoder, or one from a scratch `ppo.py` run.
   - Run `MTG_FORMAT=set:FDN target.nosync/release/mtg-draft.exe collect --net NET --games 2 --players 8 --out SCRATCH --threads 1`.
   - Recompute the recorded `logp.f32` in Python with `model.Net`, the same way `mtg/train/pretrain.py`'s `logits()` does.
   - Expect max |diff| ≲ 1e-5.
3. **Smoke-test each layer** with the env vars from TRAINING.md (`MTG_FORMAT`, `MTG_DECK_MODEL`, `MTG_HUMAN_DECKS`, `MTG_HUMAN_POOLS`). For each of draft (8 players), build (1) and play (2), run:
   (play also with `aky-play.exe`, in a run folder of its own)
   `py -3.12 selfplay\train\ppo.py --bin mtg\target.nosync\release\mtg-<layer>.exe --run <scratch> --players N --games 8 --iters 1 --threads 4 --device cpu --eval-every 1000`
4. **Benchmark:** the real benchmark plays actual training iterations. Set the FDN human-data variables first (`MTG_FORMAT=set:FDN`, `MTG_HUMAN_DECKS`, `MTG_HUMAN_POOLS`, `MTG_DECK_MODEL`, all under `mtg\data.nosync\human\`), then run `py -3.12 mtg\tools\bench.py --real --threads <all threads>`. It takes about 3–4 minutes on top of the release build. For a first look before the 7–8 minute release build, `--profile iter` works on the fast build (within about 10% of release). Report iterations/hour per layer next to the Mac's (2026-12-16 evening, GPU, under load: draft ~125, play ~75; build is fast).

### 7. Prove a switch, both ways

1. Make a scratch run on one computer, e.g. `trainctl.py new switchtest -- --bin mtg/target.nosync/release/mtg-build --players 1 --games 64 --iters 40 --eval-every 1000`, with the MTG_* env vars set.
2. Switch it to the other computer, then back: `trainctl.py switch switchtest pc`, then from the PC `... switch switchtest mac`.
3. Check the following:
   - `log.jsonl` has every iteration exactly once;
   - each row's `host` is the computer that trained it;
   - the dashboard (`http://<either IP>:8765/`) shows both computers;
   - the dashboard's watch button plays a room and opens it in the viewer.

Things to watch for:
- **Paths:** `env.json` stores paths as `{repo}/...`, so they resolve on both computers.
- **Pinned binary:** the run's binary under `RUN/bin` is per computer (`.exe` here) and is never copied.
- **Process control:** stops go through the `RUN/STOP` file, so they work on Windows without signals. `trainctl` starts ppo detached (`DETACHED_PROCESS`); check that closing the terminal doesn't kill training.

## Every time the Mac's code moves (before a pair run)

Pair training (both computers on one run: the owner trains, the other plays
part of each iteration's games) needs the same commits and the same card data
on both. When the Mac says its code is final:

1. `py -3.12 selfplay\tools\trainctl.py sync-code mac` (leaves a repository with local changes alone: commit them first and say which).
2. `py -3.12 selfplay\tools\trainctl.py sync-data mac` (card data changes whenever phase's card fixes do).
3. Rebuild: step 5 (`cargo build --release --workspace`).
4. Restart this PC's server (Ctrl-C in its terminal, then `trainctl.py serve` again) if `status` says "its server runs older code", or shows `antikythera@none` though the checkout is there. Training goes on meanwhile.
5. Check: `trainctl.py status` on the Mac shows both computers on the same `main@`, `phase@` and `antikythera@` heads, none marked `*` (dirty), and no line "isn't as committed". A switch is refused otherwise.
6. `bench.py --real --threads <all threads>` (it picks cuda by itself; `--layers play-aky` for Antikythera) and report iterations/hour per layer next to the Mac's.

## Report back

Tell the user, in plain language:
- what works;
- what you had to change, with each commit;
- the benchmark next to the Mac's;
- anything that blocked you.

Commits made here need `trainctl.py sync-code pc` on the Mac. Name the exact commits.
