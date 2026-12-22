# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a5aeda26ce411a023.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T18:02:02.017Z Bash -> $S/food.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/food.py <<'PYEOF'
p='/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs/src/eval.rs'
s=open(p).read()
old = """    // Feeding is a cost per food day, not per round; the permanent discounts
    // are worth the corn they save over every food day still to come.
    let food_days_left = RESOURCE_DAYS
        .iter()
        .chain(POINT_DAYS.iter())
        .filter(|&&d| d > g.day)
        .count() as f32;
    let saved = pl.free_workers as f32 * 2.0
        + (pl.worker_discount as f32).min(2.0) * workers;
    v += saved * food_days_left / CORN_PER_POINT;"""
new = """    // ...and every one of them has to be fed on every food day still to come,
    // which is what makes the sixth worker a decision rather than a freebie.
    //
    // This used to credit the *discounts* — `free_workers * 2 + discount *
    // workers` — without ever charging the meals, so an extra mouth was pure
    // upside and a seat that had bought two more workers than the field read
    // 14 points ahead for it. Charging the bill is the same arithmetic with
    // the baseline put back: a fed worker costs `each` corn a food day.
    let food_days_left = RESOURCE_DAYS
        .iter()
        .chain(POINT_DAYS.iter())
        .filter(|&&d| d > g.day)
        .count() as f32;
    let each = 2.0 - (pl.worker_discount as f32).min(2.0);
    let fed = (workers - pl.free_workers as f32).max(0.0);
    v -= fed * each * food_days_left / CORN_PER_POINT;"""
assert s.count(old)==1
open(p,'w').write(s.replace(old,new))
print("food charge applied")
PYEOF
echo staged; tail -4 /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/tasks/b36erauzw.output