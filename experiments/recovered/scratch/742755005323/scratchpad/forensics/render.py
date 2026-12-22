"""Draft + sections -> the report. Sections still missing are shown as pending."""
import re
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; OUT="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/01-forensics.md"
P="*Pending: the test is queued; this line will be replaced by its result.*"
SEC={}
exec(open(S+"sections.py").read())
t=open(S+"report-draft.md").read(); miss=[]
def f(m):
    k=m.group(1)
    if k not in SEC: miss.append(k); return "" if k=="NOTCHECKED" else ("pending" if k in("BUILDPATH","FREEPATH") else P)
    return SEC[k].strip("\n")
t=re.sub(r"@@([A-Z0-9]+)@@",f,t); t=re.sub(r"\n{3,}","\n\n",t)
open(OUT,"w").write(t); print("written",len(t.split()),"words; pending:",miss)
