fn f(n: u64) -> u64 { if n % 3 == 0 { n / 3 } else { n + 1 } }
fn main() { let mut s = 0; for i in 0..std::env::args().count() as u64 * 100000 { s += f(i); } println!("{s}"); }
