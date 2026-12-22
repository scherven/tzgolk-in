"""Batch 3, part 1: trigger source contexts without a throw-away zone-change record."""
import re
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"

def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))

# 1. game_object.rs: the context half of the snapshot becomes its own function.
p = "game/game_object.rs"
s = open(R + p).read()
a = s.index("            trigger_source_context: Some(TriggerSourceContext {\n                identity: ObjectIdentityBinding::new(\n                    ObjectIncarnationRef::from_object(self),\n                    from.unwrap_or(self.zone),")
end_marker = "                subject_scope: crate::types::game_state::SubjectIncarnationScope::Live,\n            }),\n"
b = s.index(end_marker, a) + len(end_marker)
block = s[a:b]
body = block[len("            trigger_source_context: Some("):-len("),\n")]
lines = body.split("\n")
# lines[0] = "TriggerSourceContext {", rest is indented by 12 more than needed at the function level (16 -> 12)
out = ["        " + lines[0]]
for l in lines[1:]:
    assert l == "" or l.startswith("    "), l
    out.append(l[4:])
body2 = "\n".join(out).replace("from.unwrap_or(self.zone)", "from")
s = s[:a] + "            trigger_source_context: Some(self.trigger_source_snapshot(from.unwrap_or(self.zone))),\n" + s[b:]
# insert the new function before the doc comment of snapshot_for_zone_change
k = s.index("    pub fn snapshot_for_zone_change(\n")
# walk back over the doc comment / attributes
pre = s[:k]
ls = pre.split("\n")
i = len(ls) - 1  # last element is '' (text after final newline)
assert ls[i] == "", repr(ls[i])
j = i - 1
while ls[j].lstrip().startswith("///") or ls[j].lstrip().startswith("#["):
    j -= 1
ins = "\n".join([
    "    /// This object as a trigger source observed in `from`: the source half of",
    "    /// [`Self::snapshot_for_zone_change`]. Attachments, linked exile, combat status and the cards",
    "    /// exiled this turn are relations of the game state, so the caller fills them in.",
    "    pub(crate) fn trigger_source_snapshot(&self, from: Zone) -> TriggerSourceContext {",
    body2,
    "    }",
    "",
])
ls = ls[: j + 1] + ins.split("\n") + ls[j + 1:]
s = "\n".join(ls) + s[k:]
open(R + p, "w").write(s)

# 2. triggers.rs: build the context directly.
sub("game/triggers.rs", """    let mut record = source.snapshot_for_zone_change(source.id, Some(source.zone), source.zone);
    record.attachments = super::zones::capture_attachment_snapshot(state, source);
    record.linked_exile_snapshot =
        super::zones::capture_linked_exile_snapshot(state, source.id, source.zone);
    record.combat_status = super::zones::capture_combat_status(state, source.id);
    record.sync_trigger_source_context();
    let mut source_context = record
        .trigger_source_context()
        .cloned()
        .expect("zone-change source snapshot always owns its trigger source context");
    source_context.cards_exiled_this_turn = state
""", """    // The context a zone-change record of this object would own once its relations are captured
    // (`ZoneChangeRecord::sync_trigger_source_context`), without building the record around it.
    let mut source_context = source.trigger_source_snapshot(source.zone);
    source_context.attachments = super::zones::capture_attachment_snapshot(state, source);
    source_context
        .lki
        .attachments
        .clone_from(&source_context.attachments);
    source_context.linked_exile_snapshot =
        super::zones::capture_linked_exile_snapshot(state, source.id, source.zone);
    source_context.combat_status = super::zones::capture_combat_status(state, source.id);
    source_context.cards_exiled_this_turn = state
""")

# 3. mana_sources.rs: no `Taps` trigger, no context.
sub("game/mana_sources.rs", """    let obj = state.objects.get(&object_id)?;
    let source_context = trigger_source_context_for_latch(state, obj);
    let mut harm_amounts = obj
""", """    let obj = state.objects.get(&object_id)?;
    // Most sources have no such trigger; the context below is only read by its filter.
    if !obj
        .trigger_definitions
        .iter_all()
        .any(|entry| entry.definition().mode == TriggerMode::Taps)
    {
        return None;
    }
    let source_context = trigger_source_context_for_latch(state, obj);
    let mut harm_amounts = obj
""")
print("ok")
