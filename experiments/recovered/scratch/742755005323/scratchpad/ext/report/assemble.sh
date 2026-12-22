#!/bin/bash
# builds the report from its parts
R=/private/tmp/claude-501/s/742755005323/scratchpad/ext/report
O=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/07-extensibility.md
cat $R/0-head.md $R/1-options.md $R/[2-9]-*.md $R/rules.md 2>/dev/null | grep -v '^@.*@$' > $O.tmp && mv $O.tmp $O; wc $O
