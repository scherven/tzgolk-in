//! A text progress bar with rate and ETA, redrawn at most every 0.5 s on
//! stderr (one line, carriage return).

use std::io::Write;
use std::time::Instant;

pub struct Bar {
    label: String,
    total: u64,
    t0: Instant,
    last: Option<Instant>,
}

pub fn render(label: &str, done: u64, total: u64, secs: f64, extra: &str) -> String {
    let f = if total == 0 { 1.0 } else { done as f64 / total as f64 };
    let w = 30;
    let fill = (f * w as f64).round() as usize;
    let rate = done as f64 / secs.max(1e-9);
    let eta = if rate > 0.0 { (total.saturating_sub(done)) as f64 / rate } else { 0.0 };
    format!(
        "{label} [{}{}] {done}/{total} {:>5.1}%  {rate:.1}/s  elapsed {}  eta {} {extra}",
        "#".repeat(fill),
        "-".repeat(w - fill),
        100.0 * f,
        hms(secs),
        hms(eta)
    )
}

pub fn hms(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

impl Bar {
    pub fn new(label: &str, total: u64) -> Bar {
        Bar { label: label.into(), total, t0: Instant::now(), last: None }
    }
    pub fn tick(&mut self, done: u64, extra: &str) {
        let now = Instant::now();
        if self.last.map_or(false, |l| now.duration_since(l).as_secs_f64() < 0.5) {
            return;
        }
        self.last = Some(now);
        eprint!("\r{}", render(&self.label, done, self.total, self.t0.elapsed().as_secs_f64(), extra));
        let _ = std::io::stderr().flush();
    }
    pub fn finish(&mut self, done: u64) {
        eprintln!("\r{}", render(&self.label, done, self.total, self.t0.elapsed().as_secs_f64(), ""));
    }
}
