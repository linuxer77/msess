//! Times discovery per agent: `cargo run --release --example scan_timing`.
fn main() {
    for spec in msess_core::agents::AGENTS {
        let t = std::time::Instant::now();
        let n = txcript::local::discover_harness(spec.id).map(|v| v.len()).unwrap_or(0);
        println!("{:<14} {:>5} sessions {:>8.0} ms", spec.id.as_str(), n, t.elapsed().as_secs_f64() * 1e3);
    }
}
