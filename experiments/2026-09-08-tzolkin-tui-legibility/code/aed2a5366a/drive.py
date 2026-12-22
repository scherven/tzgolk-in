# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-aed2a5366a2b91c80.jsonl
# line 201, 2026-09-09T00:31:49.768Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/drive.py; version 1 of 1
# (scratchpad file, never committed)
import os, pty, time, sys, select
# Drive the real TUI through a pty: without one, crossterm's raw mode fails and
# nothing about the worker thread gets exercised.
cmd = sys.argv[1:]
pid, fd = pty.fork()
if pid == 0:
    os.environ['TERM'] = 'xterm-256color'
    os.environ['COLUMNS'] = '132'; os.environ['LINES'] = '44'
    os.execv(cmd[0], cmd)
import fcntl, termios, struct
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 44, 132, 0, 0))
out = b''
def pump(secs):
    global out
    end = time.time() + secs
    while time.time() < end:
        r,_,_ = select.select([fd], [], [], 0.1)
        if r:
            try: out += os.read(fd, 65536)
            except OSError: return False
    return True
pump(1.0)
frames_during = []
for key in [b'n', b'n', b'j', b'n']:
    os.write(fd, key)
    # Sample twice inside the search window: if the loop blocked, the second
    # sample is identical to the first and the clock never moved.
    time.sleep(0.05); pump(0.12); frames_during.append(len(out))
    pump(1.2)
os.write(fd, b'q')
pump(0.6)
try: os.waitpid(pid, os.WNOHANG)
except Exception: pass
txt = out.decode('utf8', 'replace')
print("BYTES:", len(out), "samples:", frames_during)
for pat in ['thinking', 'Thinking —', 'search 1 of 2', 'search 2 of 2', 'chose ', 'against', 'panic', 'sub-decisions', 'not ']:
    print(f"  {pat!r:24} -> {txt.count(pat)}")
open('/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/tui.raw','w').write(txt)
