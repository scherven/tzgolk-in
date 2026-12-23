f=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/${1:-g1.log}
grep -a DIFFERENT $f; sed -n '/panicked/,/^note/p' $f | grep -v "^note"
