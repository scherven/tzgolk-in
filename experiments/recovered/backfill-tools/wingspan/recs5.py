import shutil
from recs4 import *
S='/private/tmp/claude-501/s/619014157578/scratchpad/'
extra={
 'wingspan-c2d-tuck-diagnosis':[('tuck_inline.sh','transcript_tuck_analysis.sh','inline Python that computed the score breakdown and shadow agreement')],
 'wingspan-xarena-bmboucher-calibration':[('xarena_calib_cmds.sh','transcript_xarena_cmds.sh','xarena calibration and benchmark commands, with the bridge edits made between them')],
 'wingspan-c2-ladder-runs':[('c2_branch_cmds.sh','transcript_c2_branch_cmds.sh','the ladder init / branch / watchdog commands that created c2a–c2d')],
 'wingspan-ppo4-run':[('birdvalue_cmds.sh','transcript_ppo4_birdvalue_cmds.sh','ppo4 launch, ppo.py 4-player edits and bird_value.py commands')],
 'wingspan-birdvalue-refs':[('birdvalue_cmds.sh','transcript_ppo4_birdvalue_cmds.sh','bird_value.py collect/rank commands and the native_birdlog launch')],
 'wingspan-ppo1-baseline':[('ppo1_launch_cmds.sh','transcript_ppo_launch_cmds.sh','the ppo1 / ppo-e03 / ppo-e05 launch commands')],
}
for r in R:
    for src,name,why in extra.get(r['slug'],[]):
        r['setup']=r['setup'].rstrip()+f"\n- Uncommitted commands recovered from the session transcript: `code/{name}` ({why})."
ids=[write(r) for r in R]
for r in R:
    rid=f"{r['date']}-{r['slug']}"
    for src,name,why in extra.get(r['slug'],[]):
        shutil.copyfile(S+src, f'{EXP}/{rid}/code/{name}')
        gk=f'{EXP}/{rid}/code/.gitkeep'
        if os.path.exists(gk): os.remove(gk)
print(len(ids))
