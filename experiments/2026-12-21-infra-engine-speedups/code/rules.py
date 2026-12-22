"""Every CR number in the lines my branch adds, looked up in the rules text. usage: rules.py WORKTREE BASE RULES.txt"""
import re, subprocess, sys
wt, base, rules = sys.argv[1:]
have = {}
for l in open(rules, encoding="utf-8-sig", errors="replace"):
    m = re.match(r"(\d{3}\.\d+[a-z]?)\.? (.*)", l.rstrip())
    if m:
        have.setdefault(m[1], m[2])
diff = subprocess.run(["git", "-C", wt, "diff", "--cached", base], capture_output=True, text=True, check=True).stdout
seen = sorted({n for l in diff.splitlines() if l.startswith("+") for n in re.findall(r"\b([1-9]\d\d\.\d+[a-z]?)\b", l)})
print(len(have), "rules;", len(seen), "numbers used; missing:", [n for n in seen if n not in have])
for n in seen:
    print(f"  {n} {have.get(n, '?')[:110]}")
