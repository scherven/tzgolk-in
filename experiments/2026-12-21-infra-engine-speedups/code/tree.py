"""Merged call tree from a demangled macOS `sample` file.
usage: tree.py FILE tree [ROOT_SUBSTR] [MINPCT] [MAXDEPTH]   top-down tree below functions whose name contains ROOT
       tree.py FILE self [N]                                 self time per function
       tree.py FILE callees FUNC [MINPCT] [DEPTH]            merged subtree under every topmost occurrence of FUNC
       tree.py FILE callers FUNC [DEPTH] [N]
       tree.py FILE incl [N] [SUBSTR]                        inclusive per function (topmost occurrence only)
All percentages are of the busy samples (threads that ran the workload)."""
import re, sys
from collections import Counter, defaultdict

pat = re.compile(r"^([ +!:|]*)(\d+) (.*?)  \(in ([^)]*)\)")


def short(s):
    s = re.sub(r"\s*\+ \d+.*", "", s)
    s = re.sub(r"<[^<>]*>", lambda m: m.group(0) if " as " in m.group(0) or len(m.group(0)) < 60 else "<..>", s)
    s = s.replace("alloc::", "").replace("core::", "").replace("engine::", "").replace("types::", "").replace("game::", "").replace("game_state::", "")
    return s[:170]


def load(fn):
    L = open(fn, errors="replace").read().split("\n")
    a = next(i for i, l in enumerate(L) if l.startswith("Call graph:"))
    b = next(i for i, l in enumerate(L) if l.startswith("Total number in stack"))
    root = [None, 0, []]  # name, n, children
    st = [(-1, root)]
    for l in L[a + 1:b]:
        m = pat.match(l)
        if not m:
            continue
        ind = len(m[1])
        node = [short(m[3]), int(m[2]), []]
        while st[-1][0] >= ind:
            st.pop()
        st[-1][1][2].append(node)
        st.append((ind, node))
    return root


def merge(nodes):
    """merge a list of nodes with same name into dict name -> [n, [children nodes]]"""
    d = {}
    for n in nodes:
        e = d.setdefault(n[0], [0, []])
        e[0] += n[1]
        e[1].extend(n[2])
    return d


def find(node, f, out):
    for c in node[2]:
        if f in c[0]:
            out.append(c)
        else:
            find(c, f, out)


def busy(root):
    out = []
    for f in ("PlayGame>::to_move_inner", "PlayGame>::apply_index", "search_batch", "replay"):
        out = []
        find(root, f, out)
    # busy = samples of worker threads: threads which contain to_move
    tot = 0
    for t in root[2]:
        o = []
        find(t, "to_move", o)
        if o:
            tot += t[1]
    return tot


def show(nodes, tot, minp, depth, ind=0):
    d = merge(nodes)
    for k, (n, ch) in sorted(d.items(), key=lambda x: -x[1][0]):
        if 100 * n / tot < minp:
            continue
        s = n - sum(c[1] for c in ch)
        print(f"{'  ' * ind}{100 * n / tot:5.1f}% {k}" + (f"   [self {100 * s / tot:.1f}]" if 100 * s / tot >= 0.3 else ""))
        if ind < depth:
            show(ch, tot, minp, depth, ind + 1)


def main():
    root = load(sys.argv[1])
    cmd = sys.argv[2]
    tot = busy(root)
    print("busy samples", tot)
    if cmd == "tree":
        f = sys.argv[3] if len(sys.argv) > 3 else ""
        minp = float(sys.argv[4]) if len(sys.argv) > 4 else 1.0
        depth = int(sys.argv[5]) if len(sys.argv) > 5 else 60
        out = []
        find(root, f, out)
        show(out, tot, minp, depth)
    elif cmd == "callees":
        out = []
        find(root, sys.argv[3], out)
        show(out, tot, float(sys.argv[4]) if len(sys.argv) > 4 else 0.5, int(sys.argv[5]) if len(sys.argv) > 5 else 8)
    elif cmd == "self":
        c = Counter()

        def rec(n):
            for x in n[2]:
                s = x[1] - sum(y[1] for y in x[2])
                c[x[0]] += s
                rec(x)
        for t in root[2]:
            o = []
            find(t, "to_move", o)
            if o:
                rec([None, 0, [t]])
        for k, v in c.most_common(int(sys.argv[3]) if len(sys.argv) > 3 else 60):
            print(f"{100 * v / tot:5.2f}%  {k}")
    elif cmd == "incl":
        c = Counter()

        def rec(n, seen):
            for x in n[2]:
                if x[0] not in seen:
                    c[x[0]] += x[1]
                    rec(x, seen | {x[0]})
                else:
                    rec(x, seen)
        for t in root[2]:
            o = []
            find(t, "to_move", o)
            if o:
                rec([None, 0, [t]], frozenset())
        sub = sys.argv[4] if len(sys.argv) > 4 else ""
        k = 0
        for name, v in c.most_common():
            if sub in name:
                print(f"{100 * v / tot:5.2f}%  {name}")
                k += 1
                if k >= int(sys.argv[3] if len(sys.argv) > 3 else 100):
                    break
    elif cmd == "callers":
        f = sys.argv[3]
        depth = int(sys.argv[4]) if len(sys.argv) > 4 else 4
        c = Counter()
        t = [0]

        def rec(n, path):
            for x in n[2]:
                if f in x[0]:
                    c[" < ".join(path[::-1][:depth])] += x[1]
                    t[0] += x[1]
                else:
                    rec(x, path + [x[0]])
        rec(root, [])
        print(f"{f}: {100 * t[0] / tot:.1f}%")
        for k, v in c.most_common(int(sys.argv[5]) if len(sys.argv) > 5 else 15):
            print(f"  {100 * v / tot:5.2f}%  {k}")


main()
