p='crates/engine/tests/integration/dilemma_real_cards.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,a[:70]; s=s.replace(a,b)
r('''        "The Caretaker",
        "Jett Reno, Problem Solver",
    ] {''','''        "The Caretaker",
    ] {''')
r('''        "Gabriel Lorca, Mirror Menace",
        "Melkotian''','''        "Gabriel Lorca, Mirror Menace",
        "Jett Reno, Problem Solver",
        "Melkotian''')
r("dilemma_observers_are_supported_and_three_class_cards_report_a_gap","dilemma_cards_are_supported_except_the_two_prototype_gaps")
s=s.replace("/// The six dilemma observers report no gap; the three other cards of the class\n","/// The dilemma observers and Jett Reno report no gap; the two other cards of the class\n")
import re
a=s.index("/// The dilemma observers and Jett"); b=s.index("#[test]",a); print(s[a:b])
s=s.replace(''' option
/// (CR 718.3a + CR 702.160a). Jett Reno, Problem Solver reads trigger-time
/// power instead of last-known power after she leaves (CR 608.2h). Palantír''',''' option
/// (CR 718.3a + CR 702.160a). Palantír''')
open(p,'w').write(s)
