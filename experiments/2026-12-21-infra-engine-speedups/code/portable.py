"""Make the harness build on Windows too: no Mac calls there, and the main work on a thread with a big stack. usage: portable.py ROOT"""
import sys
root = sys.argv[1]


def edit(f, subs):
    p = f"{root}/mtg/ai/src/{f}"
    t = open(p).read()
    for a, b in subs:
        assert t.count(a) == 1, (f, t.count(a), a[:60])
        t = t.replace(a, b)
    open(p, "w", newline="\n").write(t)


edit("play.rs", [('''    extern "C" {
        /// macOS: (instructions, cycles) of the calling thread for kind 1.
''', '''    #[cfg(target_os = "macos")]
    extern "C" {
        /// macOS: (instructions, cycles) of the calling thread for kind 1.
'''), ('''    pub fn counts() -> [u64; 2] {
        let mut b = [0u64; 2];
        unsafe { thread_selfcounts(1, b.as_mut_ptr(), 16) };
        b
    }
''', '''    /// Zeros on other systems.
    pub fn counts() -> [u64; 2] {
        #[allow(unused_mut)]
        let mut b = [0u64; 2];
        #[cfg(target_os = "macos")]
        {
            unsafe { thread_selfcounts(1, b.as_mut_ptr(), 16) };
        }
        b
    }
''')])
edit("bin/mtg-play.rs", [('''    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RUsage {
''', '''    #[cfg(target_os = "macos")]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RUsage {
'''), ('''    extern "C" {
        fn proc_pid_rusage(''', '''    #[cfg(target_os = "macos")]
    extern "C" {
        fn proc_pid_rusage('''), ('''    fn usage() -> [f64; 6] {
        let mut r = RUsage {''', '''    #[cfg(target_os = "macos")]
    fn usage() -> [f64; 6] {
        let mut r = RUsage {'''), ('''    fn replay(lg: &LoggedGame) -> Result<PlayGame, String> {
''', '''    /// Not counted on other systems: engine_check.py reads the whole process's CPU seconds there.
    #[cfg(not(target_os = "macos"))]
    fn usage() -> [f64; 6] {
        [0.0; 6]
    }

    fn replay(lg: &LoggedGame) -> Result<PlayGame, String> {
'''), ('''fn main() {
    // `stats` replays logged games''', '''fn main() {
    // Windows gives a program's main thread 1 MB of stack; some card effects need more.
    std::thread::Builder::new().stack_size(256 << 20).spawn(run).unwrap().join().unwrap();
}

fn run() {
    // `stats` replays logged games''')])
