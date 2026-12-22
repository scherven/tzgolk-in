"""Commit the engine changes on tzgolk/perf, one commit per change. usage: commit_stack.py
Starts from BASE (996879e820) or a state equal to it; the finished files are in stack/final."""
import subprocess, sys
sys.argv = ["stack.py", "list"]
S = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/stack/"
WT = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf"
END = "\n\nCo-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>\n"
MSG = {
"pay": """casting: read \"can this be paid?\" off the payment plan

The listing asked it by making the payment on a copy of the game. The planner's
own answer is enough while every planned source only adds its mana; anything else
(replaced mana, mana-watching triggers, a source that can't be tapped) still pays
on a copy. Previews are kept for one listing. PHASE_PAYMENT_PLAN_AUDIT=1 makes both
answers and compares them.""",
"keywords": """off-zone keywords: lend the answer when nothing changes it

Most cards outside the battlefield have exactly their printed keywords. The query
says so instead of building a new list, and trigger collection skips cards whose
list is unchanged.""",
"store": """object map: flat lists in place of a hash trie

Same iteration order (the trie's), same sharing rules; walking all objects no longer
jumps through memory. Each object also remembers its hidden and its marked-visible
form until it is written, so a seat's view copies only what changed.""",
"types": """creature type names: one list shared by all copies of the state""",
"contexts": """triggers: describe a source only when one of its triggers can match""",
"display": """apply_ai_action_proposal_undisplayed: play on without the screen's fields

For self-play and search. The game is the same; card read-outs, log entries and
cosmetic events are left out. apply_ai_action_proposal is unchanged.""",
"activations": """activations: list a permanent's abilities without copying the ones that are skipped""",
"unaffordable": """costs: an activation whose mana can't be found is not tried on a copy""",
"rows": """turn ledgers: rows shared between copies of the state

created_tokens_this_turn, sacrificed_permanents_this_turn and zone_changes_this_turn
hold large records; adding one no longer copies its neighbours.""",
"fixed_mana": """mana sources: read fixed mana off the ability

A land whose one ability adds one fixed color needs neither a built resolution nor the
could-produce search. Compared with the full reading under PHASE_PAYMENT_PLAN_AUDIT=1.""",
}
def git(*a, **k):
    r = subprocess.run(["git", "-C", WT, *a], capture_output=True, text=True, **k)
    if r.returncode:
        sys.exit(r.stdout + r.stderr)
    return r.stdout
assert git("branch", "--show-current").strip() == "tzgolk/perf"
assert git("rev-parse", "HEAD").startswith("996879e820")
order = list(MSG)
for label in order:
    subprocess.run([sys.executable, S + "stack.py", "put", label], check=True, capture_output=True)
    git("add", "-A", "crates/engine/src")
    git("commit", "-q", "-F", "-", input=MSG[label] + END)
print(git("log", "--stat", "--format=%h %s", "996879e820..HEAD"))
print("left uncommitted:", git("status", "--short") or "nothing")
