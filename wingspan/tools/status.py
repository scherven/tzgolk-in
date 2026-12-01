#!/usr/bin/env python3
"""Regenerate STATUS.md from the repository itself (run from wingspan/).

Bars are computed, not typed:
- milestones: tools/milestones.txt
- rules covered by tests: rule ids (e.g. 4.3) in RULES-CORE.md that some test
  under tests/ cites as "§4.3"
- powers: names in the per-set tables of src/data/powers.rs, names cited in
  tests/powers*.rs, and names in tools/reviewed-powers.txt
- fuzz: fuzz-last.txt (core) and fuzz-last-<set>.txt written by the fuzz binary
- expansions: RULES-<SET>.md rule ids "EU-1.2" cited in tests as "§EU-1.2"
"""
import datetime, glob, json, os, re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)


def bar(done, total, width=30):
    frac = done / total if total else 0.0
    full = round(frac * width)
    return f"`{'█' * full}{'░' * (width - full)}` {done}/{total} ({frac:.0%})"


def read(p):
    return open(p, encoding="utf-8").read() if os.path.exists(p) else ""


# Milestones
miles, sections = [], []
for line in read("tools/milestones.txt").splitlines():
    if line.startswith("## "):
        sections.append((line[3:], []))
    m = re.match(r"\[( |x|~)\] (.*)", line)
    if m and sections:
        sections[-1][1].append((m.group(1), m.group(2)))
        miles.append(m.group(1))
m_done = sum(1 for s in miles if s == "x") + 0.5 * sum(1 for s in miles if s == "~")

# Rules covered by tests
spec = read("RULES-CORE.md")
rule_ids = sorted(set(re.findall(r"^(?:#+ )?(\d+\.\d+) ", spec, re.M)), key=lambda r: tuple(map(int, r.split("."))))
tests = "".join(read(p) for p in glob.glob("tests/*.rs"))
cited = {r for r in rule_ids if re.search(r"§" + re.escape(r) + r"(?!\d)", tests)}

# Powers: names in the core_power table, names cited in tests/powers.rs,
# and names listed in tools/reviewed-powers.txt (added only after an
# independent agent review found the encoding correct).
powers = read("src/data/powers.rs")
def table_names(fn):
    start = powers.find(f"pub fn {fn}(")
    end = powers.find("\npub fn ", start + 1)
    body = powers[start:end if end >= 0 else len(powers)]
    body = body[body.find("Some(match name {"):]
    return set(re.findall(r'"([^"]+)"', body))
encoded = table_names("core_power")
ptests = read("tests/powers.rs")
tested = {n for n in encoded if f'"{n}"' in ptests}
reviewed = {l.split("#")[0].strip() for l in read("tools/reviewed-powers.txt").splitlines()} & encoded
core_powered = 180
fuzz = read("fuzz-last.txt").strip() or "not run yet"

# Expansions: (title, rules doc, rule prefix, power table fn, power tests, bird count, fuzz file)
EXPANSIONS = [
    ("European", "RULES-EUROPEAN.md", "EU", "european_power", "tests/powers_european.rs", 81, "fuzz-last-european.txt"),
    ("Oceania", "RULES-OCEANIA.md", "OC", "oceania_power", "tests/powers_oceania.rs", 95,
     ["fuzz-last-oceania.txt", "fuzz-last-european-oceania.txt"]),
    ("Asia", "RULES-ASIA.md", "AS", "asia_power", "tests/powers_asia.rs", 90,
     ["fuzz-last-asia.txt", "fuzz-last-european-oceania-asia.txt"]),
    ("Americas", "RULES-AMERICAS.md", "AM", "americas_power", "tests/powers_americas.rs", 111,
     ["fuzz-last-americas.txt", "fuzz-last-european-oceania-asia-americas.txt"]),
    # Promo packs: one power table and several test files (one per two packs).
    ("Promo packs", "RULES-PROMOS.md", "PR", "promo_power", "tests/powers_promos*.rs", 150,
     ["fuzz-last-promous.txt", "fuzz-last-promoca.txt", "fuzz-last-promouk.txt", "fuzz-last-promonz.txt",
      "fuzz-last-promoeurope.txt", "fuzz-last-promoasia.txt",
      "fuzz-last-promous-promoca-promouk-promonz-promoeurope-promoasia.txt",
      "fuzz-last-european-oceania-asia-americas-promous-promoca-promouk-promonz-promoeurope-promoasia.txt"]),
]
reviewed_all = {l.split("#")[0].strip() for l in read("tools/reviewed-powers.txt").splitlines()}
exp_sections = []
for title, doc, pre, fn, ptest, count, ffile in EXPANSIONS:
    espec = read(doc)
    eids = sorted(set(re.findall(r"^(?:#+ )?(" + pre + r"-\d+\.\d+) ", espec, re.M)),
                  key=lambda r: tuple(map(int, r.split("-")[1].split("."))))
    ecited = {r for r in eids if re.search("§" + re.escape(r) + r"(?!\d)", tests)}
    enc = table_names(fn)
    et = "".join(read(p) for p in sorted(glob.glob(ptest)))
    etested = {n for n in enc if f'"{n}"' in et}
    erev = reviewed_all & enc
    exp_sections.append((title, [
        (f"{title} rules covered by tests", len(ecited), len(eids)),
        (f"{title} birds encoded", len(enc), count),
        (f"{title} birds with a power test", len(etested), count),
        (f"{title} birds agent-reviewed", len(erev), count),
    ], " / ".join(read(f).strip() or "not run yet" for f in ([ffile] if isinstance(ffile, str) else ffile)),
        [r for r in eids if r not in ecited]))

areas = [
    ("Milestones", m_done, len(miles)),
    ("Core rules covered by tests", len(cited), len(rule_ids)),
    ("Core birds encoded (all 180, incl. 6 no-power)", len(encoded), core_powered),
    ("Core birds with a power test", len(tested), core_powered),
    ("Core birds agent-reviewed", len(reviewed), core_powered),
]
# Overall: phases weighted by rough size of the work, not by milestone count
# (one expansion is far more work than one core milestone).
WEIGHTS = {"Phase 0": 0.10, "Phase 1": 0.35, "Phase 2": 0.40, "Phase 3": 0.15}
def phase_frac(title):
    for t, items in sections:
        if t.startswith(title):
            return sum(1 if s == "x" else 0.5 if s == "~" else 0 for s, _ in items) / max(len(items), 1)
    return 0.0
core_bars = [d / t for _, d, t in areas[1:] if t]
phase1 = 0.5 * phase_frac("Phase 1") + 0.5 * sum(core_bars) / len(core_bars)
overall = sum(w * (phase1 if k == "Phase 1" else phase_frac(k)) for k, w in WEIGHTS.items())

out = ["# Wingspan engine — status", "",
       f"_Generated by `tools/status.py` on {datetime.datetime.now():%Y-%m-%d %H:%M}. "
       "Do not edit by hand: tick `tools/milestones.txt` and re-run._", "",
       f"**Overall** {bar(round(overall * 100), 100)}  ",
       "_weights: spec/design 10%, core engine 35%, expansions 40%, training integration 15%_", "",
       f"**Core engine** {bar(round(phase1 * 100), 100)}", "",
       "| Area | Progress |", "|---|---|"]
out += [f"| {a} | {bar(int(d) if d == int(d) else d, t)} |" for a, d, t in areas]
out += ["", f"**Last fuzz run:** {fuzz}", ""]
for title, rows, efuzz, uncited in exp_sections:
    out += [f"**{title} expansion**", "", "| Area | Progress |", "|---|---|"]
    out += [f"| {a} | {bar(d, t)} |" for a, d, t in rows]
    out += ["", f"**Last {title} fuzz run:** {efuzz}  ",
            f"_{title} rules not yet cited by any test:_ " + (", ".join(f"§{r}" for r in uncited) or "none"), ""]
out += ["## Milestones", ""]
for title, items in sections:
    done = sum(1 for s, _ in items if s == "x")
    out.append(f"### {title} — {done}/{len(items)}")
    out += [f"- {'✅' if s == 'x' else '🔶' if s == '~' else '⬜'} {t}" for s, t in items]
    out.append("")
out += ["## Rules not yet cited by any test", "",
        ", ".join(f"§{r}" for r in rule_ids if r not in cited) or "none", ""]
open("STATUS.md", "w", encoding="utf-8").write("\n".join(out) + "\n")
print(f"STATUS.md: overall {overall:.0%}")
