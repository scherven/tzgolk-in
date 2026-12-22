#[path = "../../../../../../mtg/aky/src/speed.rs"]
mod speed;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| args[i].parse().expect("a number");
    speed::run(&args[0], n(1), n(2), n(3));
}
