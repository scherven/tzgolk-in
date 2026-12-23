#!/usr/bin/env python3
"""Plants errors in the look-ahead, each behind a number read from PLANT, so one build tries
them all. usage: plant.py REPO/mtg; it writes the two files and leaves what they were in
*.keep beside itself, for `plant.py REPO/mtg back`."""
import os, sys, shutil
here = os.path.dirname(os.path.abspath(__file__))
A = 'aky/src/floor/lookahead.rs'; B = 'aky/src/floor/lookahead/start.rs'
P = [
 (A, 'if clean && self.effect < Effect::Seen', 'if (clean || bad(1)) && self.effect < Effect::Seen', "a line with a response of one's own tells what the option does"),
 (A, 'let both = |x: bool, y: bool| if mine {', 'let both = |x: bool, y: bool| if mine || bad(2) {', 'the opponent chooses what lets me win'),
 (A, 'if !mine && (unread || seen < moves.len())', 'if !mine && ((unread && !bad(3)) || (seen < moves.len() && !bad(4)))', "3: an answer of the opponent's that can't be read is passed over; 4: one the budget leaves out is"),
 (A, 'sure: wins && !self.start.chance(&after)', 'sure: wins && (bad(5) || !self.start.chance(&after))', 'a win by luck is sure'),
 (B, 's.rng != t.rng || self.libraries_differ(a) ||', '(s.rng != t.rng && !super::bad(6)) || self.libraries_differ(a) ||', 'dice and shuffles are no chance'),
 (A, 'if !quick(s, seat) && !able(s, seat) {', 'if !quick(s, seat) && (bad(7) || !able(s, seat)) {', 'abilities are no response'),
 (A, 'if depth > DEPTH && more.is_none()', 'if depth > (if bad(8) { 1 } else { DEPTH }) && more.is_none()', 'two questions deep only'),
 (A, 'DecisionKind::SearchLibrary => l.waiting() == Waiting::DigChoice,', 'DecisionKind::SearchLibrary => bad(9) || l.waiting() == Waiting::DigChoice,', 'the order of cards searched for never counts'),
 (A, 'moves.len() - k - 1 < n)', 'moves.len() - k - 1 < n + usize::from(bad(10)))', 'a set just large enough is not begun'),
 (B, '} else if self.resolving || self.libraries_differ(a)', '} else if (self.resolving && !super::bad(11)) || self.libraries_differ(a)', 'an answer in the middle of a resolution can do nothing'),
 (B, 'if self.shows(a) || untaps ||', 'if self.shows(a) || (untaps && !super::bad(12)) ||', 'untapping a land is no effect'),
 (B, '+ lands as f32 + 2.0 * used as f32', '+ lands as f32 + if super::bad(13) { 0.0 } else { 2.0 } * used as f32', 'a trinket used up costs its worth'),
 (B, 'new.saturating_sub(lost)', 'new.saturating_sub(if super::bad(14) { 0 } else { lost })', 'cards given up count as kept'),
 (B, 'let cards = self.cards(a, 0) + permits(a.state).saturating_sub(self.permits);', 'let cards = self.cards(a, 0) + if super::bad(15) { 0 } else { permits(a.state).saturating_sub(self.permits) };', 'a card to play from exile is worth nothing'),
 (B, '|| self.source_better(a) {', '|| (self.source_better(a) && !super::bad(16)) {', 'what an ability does for its own source is a cost'),
 (A, 'nothing: e.effect <= Effect::Shield && !e.unknown &&', 'nothing: e.effect <= (if bad(18) { Effect::Hidden } else { Effect::Shield }) && (bad(17) || !e.unknown) &&', "17: an option not read to its end does nothing; 18: one with an effect nobody sees does nothing"),
 (B, '''            || self.libraries_differ(a)
            || permits(t) > self.permits''', '''            || (self.libraries_differ(a) && !super::bad(19))
            || permits(t) > self.permits''', 'a look at the library is no gain'),
 (A, 'self.unknown |= !at_priority;', 'self.unknown |= !at_priority && !bad(20);', 'answers the budget leaves out are not told'),
 (A, 'self.unknown |= !mine && !at_priority;', 'self.unknown |= !mine && !at_priority && !bad(21);', "an answer of the opponent's that can't be read is not told"),
 (B, '(attacked && more_shields)', '((attacked || super::bad(22)) && more_shields)', 'preventing damage nobody deals is an effect'),
 (B, 'alone: others().next().is_none(),', 'alone: super::bad(23) || others().next().is_none(),', 'what is on the stack already counts for the option'),
 (B, 'lasting(t) > lasting(s) && !shows', '(lasting(t) > lasting(s) && !super::bad(25)) && !shows', 'an effect that lasts is no gain'),
 (A, 'DecisionKind::OrderTriggers => {', 'DecisionKind::OrderTriggers if !bad(26) => {', 'each trigger put in order is a question of its own'),
 (A, 'self.alike && offered == self.others', '(self.alike && !bad(27)) && offered == self.others', 'every order of cards picked is tried'),
 (A, 'Status::Ask(seat)) if l.waiting() == Waiting::Priority => seat', 'Status::Ask(seat)) if l.waiting() == Waiting::Priority && !(bad(24) && !l.engine.state().stack.is_empty()) => seat', "a land that does something as it enters can't be judged"),
]
root = sys.argv[1]
for f in (A, B):
    k = os.path.join(here, os.path.basename(f) + '.keep')
    if sys.argv[2:] == ['back']: shutil.copy(k, os.path.join(root, f))
    else: shutil.copy(os.path.join(root, f), k)
if sys.argv[2:] == ['back']: sys.exit()
src = {f: open(os.path.join(root, f)).read() for f in (A, B)}
for f, a, b, _ in P:
    assert src[f].count(a) == 1, (src[f].count(a), a)
    src[f] = src[f].replace(a, b)
src[A] += '''
pub(crate) fn bad(n: u32) -> bool {
    static PLANT: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::env::var("PLANT").ok().map_or(0, |v| v.parse().expect("a number")));
    *PLANT == n
}
'''
for f in src: open(os.path.join(root, f), 'w').write(src[f])
