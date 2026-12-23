import re
p='/private/tmp/claude-501/s/891920145250/scratchpad/critic-patches/eng/crates/antikythera-core/src/state.rs'
t=open(p).read()
if 'field_dump' in t: raise SystemExit
body=t[t.index('pub struct GameState {'):]
body=body[:body.index('\n}\n')]
names=re.findall(r'^    pub(?:\([a-z]+\))? (\w+):',body,re.M)
skip={'pool','cache','mana_cache','log','shown','spare_options','objects','casting_face','mid','flow','lki'}
t+='\nimpl GameState {\n    /// TEST ONLY (critic): every field in words.\n    #[allow(clippy::all)]\n    pub fn field_dump(&self) -> Vec<(&\'static str, String)> { vec![\n'
for n in names:
    if n in skip: continue
    t+=f'        ("{n}", format!("{{:?}}", self.{n})),\n'
t+='        ("flow", format!("{:?}", self.flow)),\n    ] }\n}\n'
open(p,'w').write(t)
q=p.replace('state.rs','engine/shown.rs')
s=open(q).read()
s=s.replace('''    #[cold]
    fn make_shown''','''    /// TEST ONLY (critic): the ordinary question asked anew of the state.
    pub fn relist(&self) -> crate::decision::StepResult {
        let mut s = self.state.clone();
        s.cbump();
        s.run()
    }

    #[cold]
    fn make_shown''',1)
open(q,'w').write(s)
