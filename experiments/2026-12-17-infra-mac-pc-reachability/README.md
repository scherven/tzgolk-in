---
id: 2026-12-17-infra-mac-pc-reachability
title: Mac can't reach the PC — Local Network permission, GlobalProtect VPN, or the PC dropping off?
area: infra
kind: probe
status: running
started: 2026-12-17 15:49
ended: 
machine: both
asked_by: agent
recorded: reconstructed (session transcripts 4a81ad7f 2026-12-17 and c33f5133 2026-12-21; mtg/data.nosync/lab/pc-reach.log)
related: [2026-12-16-infra-multi-machine-switch-test]
---

## Question
Why does the Mac intermittently lose its connection to the PC's trainctl server (192.168.1.155:8765) while the PC can still reach the Mac? Pulling the PC's data, mirroring its runs, switching runs and shared collection all depend on that link.
- Agent-raised, not a user request: on 2026-12-17 the Mac's mirror of the PC's runs stopped around 12:39, and the session got "No route to host".
- It came back on 2026-12-21 ("The PC drops in and out of reach; ping says nothing about it").

## Setup
**2026-12-17** (15:49–16:44 local):
- From the session's shell: `curl -m 5` to the PC's :8765 and `ping`.
- On the PC (cross-session message from the PC's Claude):
  - trainctl listens on 0.0.0.0:8765, unchanged DHCP address, same Wi-Fi, Private network profile, firewall allows python.exe;
  - the PC reaches the Mac (ping 6 ms, curl OK).
- On the Mac: could the session reach the router and other LAN devices? Was the GlobalProtect VPN client installed?

**2026-12-21** (from 18:17 local, owned by the live session `c33f5133`): one curl to `http://192.168.1.155:8765/` every 30 s for 4 hours (480 samples) into `mtg/data.nosync/lab/pc-reach.log`:

```bash
for i in $(seq 1 480); do printf '%s %s\n' "$(date +%H:%M:%S)" "$(curl -s -m 4 -o /dev/null -w '%{http_code} %{time_total}' http://192.168.1.155:8765/)" >> pc-reach.log; sleep 30; done
```

## Decision rule
2026-12-17, as framed to the user:
- if Terminal reaches the PC and the session's shell doesn't, it's the macOS Local Network permission (the user would allow Claude and Terminal);
- if nothing on the Mac reaches it, look at routing (VPN).

None set for the 12-21 log.

## Results
**2026-12-17:**
- The PC's side was fine.
- EHOSTUNREACH is not what a Windows firewall drop looks like (that would be a timeout). On macOS it's the classic symptom of a denied Local Network permission, which was the first hypothesis.
- Within the hour the link worked again with nothing changed:
  - the session reached the router and other devices (a missing permission would block those too);
  - the Mac fetched the PC's commits;
  - the Mac's server resumed mirroring (`scorer-gen-a` at 16:30).
- Ping kept failing only because Windows blocks ICMP by default, so ping was a misleading test.
- Best guess, unconfirmed: GlobalProtect (Palo Alto VPN client on the Mac) taking over LAN routing while connected.

**2026-12-21 (partial: 335 of 480 samples, to 21:07):**
- 314 answered 200, mostly in 0.05–0.17 s; one 200 took 4.0 s at 18:18:00.
- 21 failed (000), all between **18:18:34 and 18:59:36**: 9 in a row from 18:18:34 to 18:23:37, then scattered.
- No failures from 19:00 to 21:07.
- Most failures hit the 4 s timeout; three failed instantly (5–25 ms), i.e. refused or unreachable rather than slow.

**2026-12-21, 21:55-21:58 (session "Mac processes"):** the Mac's running trainctl server fails where other programs succeed.
- `trainctl.py status`, which asks the server (PID 53900, up since 12-19 01:11, parent PID 1), gave "No route to host" 12 times in 12 over 40 s.
- Seconds later curl, Python 3.10, Python 3.12 and /usr/bin/python3 from a session's shell each got 6 of 6 answers from the PC, and `trainctl.call(..., "status")` run directly worked.
- Side by side, server and shell at the same moments: see `results/server-vs-shell-2026-12-21.txt`.
- The link itself also wavers: 1 of 3 curls at 21:55:02 was refused at once and 1 timed out; pings to the router lost 84%.
- `switch` runs inside the server, so it can't work in this state. The server reached the PC again at 22:02:51 without a restart and had lost it by 22:07.

**2026-12-21, 22:13:10-22:13:41 (same session):** nothing on the Mac reached the PC, and the Mac's Wi-Fi was losing its router too.
- Server 0 of 12, curl 0 of 12. The Mac had no hardware address for the PC (`arp`: incomplete), so its requests got no answer at the lowest level; ports, tokens and trainctl don't come into it.
- Router pings over the same 25 s: 48% lost, 12 in a row. At 21:55: 84% lost to the router, 92% to 1.1.1.1.
- Signal was good (-54 dBm, 5 GHz channel 64) but the link rate low (102 Mbit/s). Default route on en0, no tunnel route: GlobalProtect was running but not carrying this traffic.
- Points to the Mac's Wi-Fi link or the router. Not explained: 21:55-21:58, when the server failed while shells got through. Not tested: the PC's own link to the router.

**2026-12-21, 22:18-22:20 (same session): two separate faults; the server's went away with a restart.**
- 22:18:37, Wi-Fi now on 2.4 GHz channel 1: router 0 of 30 lost, curl 8 of 8, but the server still 0 of 4.
- Server restarted 22:19 (PID 53900 -> 68125): server 6 of 6, curl 6 of 6.
- The old server came from an earlier Claude session and had outlived it (parent PID 1). A guess, not checked: macOS judges local network access by the app that started a process, and that app was gone.
- If it returns: compare curl with `trainctl.py status`; if only the server fails, restart it.

## Verdict
Not settled.
- The Local Network permission was ruled out on 12-17. GlobalProtect is plausible but was never checked while an outage was happening.
- The 12-21 log shows outages clustered in one 40-minute window, followed by a stable stretch. That fits a transient routing or Wi-Fi event or PC-side load more than a standing block.
- Memory pressure on the Mac that evening (load 30–60, swap nearly full) is a confound for the slow answers.

## Next
- When the PC is unreachable: check whether GlobalProtect is connected, and use curl to :8765, not ping.
- The 12-21 log was still being written by session `c33f5133` (ends about 22:17); fill in the final counts and set `ended` when it finishes.
- shared_collect already plays a down helper's games locally and skips it for 5 minutes, so outages cost speed, not data.

## Sources
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-17 20:19–21:44 UTC: the PC's cross-session findings, the blocker message, and the resolution (certain).
- Transcript `c33f5133-be31-4c27-a4d8-88f3b7b7589e.jsonl` (2026-12-21): the probe command and the note that the PC drops in and out (certain).
- `mtg/data.nosync/lab/pc-reach.log`, read at 21:07 local (counts above; certain up to that time).
- Times are local (UTC−5).
