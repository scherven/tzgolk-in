"""Which stage each stack sample of rustc was in: counts per thread name / known function. usage: stage.py SAMPLE..."""
import re, sys
for f in sys.argv[1:]:
    t = open(f, errors="replace").read(); t = t[:t.find("Total number in stack")] if "Total number in stack" in t else t
    th = re.findall(r"^    (\d+) Thread_\d+(.*)$", t, re.M)
    names = {}
    for n, x in th:
        k = "llvm unit" if re.search(r"opt |cgu|LTO|llvm", x) else x.split(":")[-1].strip()[:24]; names[k] = names.get(k, 0) + 1
    keys = ["parse_crate", "expand", "resolve", "typeck", "borrowck", "mir_promoted", "optimized_mir", "metadata", "collect_and_partition", "collector", "codegen_unit", "codegen_mono", "LLVM", "incremental", "lint", "type_check"]
    print(f.split("/")[-1], names, {k: t.count(k) for k in keys if t.count(k)})
