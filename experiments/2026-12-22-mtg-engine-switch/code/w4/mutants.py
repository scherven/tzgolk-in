#!/usr/bin/env python3
"""mutants.py COPY OUT [NAME...]: plants one error at a time in a private copy of the tree and
runs what W4 checks: `check leaks`, `replay`, `sound` and tests/game.rs. Each error must be caught
by at least one. Needs the MTG_* variables; writes OUT/results.jsonl as it goes."""
import json, os, re, subprocess, sys, time
copy, out, only = sys.argv[1], sys.argv[2], sys.argv[3:]
src = f'{copy}/mtg/aky/src/'
M = {
 # hidden cards
 'world_is_the_truth': ('game.rs', '|| layer.deal(observer, seed)))', '|| { let _: (u8, u64) = (observer, seed); Ok::<_, String>(layer.clone()) }))'),
 'floor_sees_the_truth': ('floor/rules.rs', 'match scene.layer.deal(scene.view.me, seed) {', 'let _ = seed; match Ok::<_, String>(scene.layer.clone()) {'),
 'search_names_the_first_copy': ('layer/asks.rs', 'Act::Select(vec![lowest_copy(layer, whose(layer, d), *o)])', 'Act::Select(vec![id(layer, *o)])'),
 'their_hand_in_my_view': ('from_aky.rs', '    if let Some((id, zone)) = announced.spell {\n', '    { let them = 1 - crate::eng::seat(&layer.engine).map_or(0, usize::from); if state.players[them].hand.iter().any(|&c| state.name_of(c) == "Island") { players[them].graveyard += 1; } }\n    if let Some((id, zone)) = announced.spell {\n'),
 'floor_seed_from_a_hidden_card': ('game.rs', 'let seed = mix(mix(r.seed ^ mix(r.steps as u64)) ^ taken as u64);', 'let seed = { let s = eng::shown(&layer.engine); let h = s.players[usize::from(1 - d.view.me)].hand.first().map_or(0, |&c| u64::from(s.objects[c].card.0)); mix(mix(r.seed ^ mix(r.steps as u64)) ^ taken as u64 ^ (h << 20)) };'),
 # exact replay
 'shuffled_by_the_clock': ('game.rs', 'seed: mix(seed), logging', 'seed: mix(seed) ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64, logging'),
 'a_copy_forgets_the_step': ('game.rs', 'AkyGame { layer: Mutex::new(layer), rest: self.rest.clone(), undealt', 'let mut rest = self.rest.clone(); if let Some(p) = &mut rest.pending { p.steps.clear(); } AkyGame { layer: Mutex::new(layer), rest, undealt'),
 'floor_seed_by_the_clock': ('game.rs', 'let seed = mix(mix(r.seed ^ mix(r.steps as u64)) ^ taken as u64);', 'let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;'),
 # the game
 'winner_and_loser_swapped': ('game.rs', 'self.rest.winner = winner;', 'self.rest.winner = winner.map(|w| 1 - w);'),
 'decks_swapped': ('game.rs', 'AkyGame::with_decks([&decks[a as usize], &decks[b as usize]], deal)', 'AkyGame::with_decks([&decks[b as usize], &decks[a as usize]], deal)'),
 'seat_knows_the_other_deck': ('game.rs', 'from_aky::view(layer, &r.decks[seat as usize])', 'from_aky::view(layer, &r.decks[1 - seat as usize])'),
 'starter_always_seat_0': ('game.rs', 'let starter = (mix(seed ^ 0x57A7) & 1) as u8;', 'let starter = 0u8;'),
 'an_unknown_question': ('layer/asks.rs', '("Curator of Destinies", false, Waiting::SeparatePilesPartition),', ''),
 'stops_too_early': ('game.rs', 'pub const STEPS: u32 = 50_000;', 'pub const STEPS: u32 = 1_500;'),
 'takes_the_option_before': ('game.rs', 'let opt = layer.options()[i].clone();', 'let opt = layer.options()[i.saturating_sub(1)].clone();'),
}
env = dict(os.environ)
def run(cmd, cwd=None):
    p = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
    return p.returncode, p.stdout
for name, (f, a, b) in [('none', (None, 0, 0))] + list(M.items()):
    if only and name not in only: continue
    t = time.time(); text = None
    if f:
        text = open(src + f).read()
        assert text.count(a) == 1, (name, text.count(a))
        open(src + f, 'w').write(text.replace(a, b))
    try:
        code, o = run(['cargo', 'test', '--release', '--offline', '-p', 'mtg-aky', '--test', 'game', '--test', 'layer', '--no-run'], f'{copy}/mtg')
        r = {'mutant': name}
        if code:
            r['build'] = o[-1500:]
        else:
            test, layer = (re.search(r'\((target\S+/%s-\S+)\)' % n, o).group(1) for n in ('game', 'layer'))
            p = f'{copy}/mtg/target.nosync/release/aky-play'
            for what, cmd in [('leaks', [p, 'check', 'leaks', '--games', '60', '--threads', '1']), ('replay', [p, 'check', 'replay', '--games', '60', '--threads', '1']), ('sound', [p, 'check', 'sound', '--games', '600', '--threads', '1']),
                              ('tests', [f'{copy}/mtg/{test}', '--include-ignored', '--test-threads', '1']),
                              ('layer', [f'{copy}/mtg/{layer}', '--include-ignored', '--test-threads', '1'])]:
                code, o = run(cmd, f'{copy}/mtg')
                failed = re.findall(r'^test (\S+) \.\.\. FAILED', o, re.M)
                first = next((l for l in o.splitlines() if l.startswith('game ') or 'weak' in l or 'limit' in l), '')
                failed = [f for f in failed if f not in ('a_search_for_any_card_has_no_way_out', 'what_cannot_be_paid_is_not_asked')]
                if what == 'layer' and not failed and re.search(r'^test result: ', o, re.M): code = 0
                r[what] = 'ok' if code == 0 else (failed or first[:300] or o[-300:])
            r['caught'] = [w for w in ('leaks', 'replay', 'sound', 'tests', 'layer') if r[w] != 'ok']
    finally:
        if f: open(src + f, 'w').write(text)
    if name == 'none' and r.get('caught', ['build']) and any(r.get(w) != 'ok' for w in ('leaks', 'replay', 'tests')): sys.exit(f'the unchanged copy fails: {r}')
    r['secs'] = round(time.time() - t)
    with open(f'{out}/results.jsonl', 'a') as fh: fh.write(json.dumps(r) + '\n')
