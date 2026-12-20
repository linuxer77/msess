//! Size and speed of a persistent search cache: `cargo run --release --example search_cache_bench`.
use std::time::Instant;
use txcript::search::{DocKey, Extracted, Origin, Query, Scan};

fn main() {
    let sessions = txcript::local::discover();
    let t = Instant::now();
    let mut blobs: Vec<Vec<u8>> = Vec::new();
    let (mut raw, mut packed) = (0usize, 0usize);
    for s in &sessions {
        let Ok(tr) = s.read() else { continue };
        let mut doc = Extracted::new(DocKey { harness: s.harness, id: s.meta.id.clone(), source: None }, &tr);
        doc.retain_origins(&Origin::DEFAULT);
        let json = serde_json::to_vec(&doc).unwrap();
        let z = zstd::encode_all(&json[..], 3).unwrap();
        raw += json.len();
        packed += z.len();
        blobs.push(z);
    }
    println!("build: {} docs in {:.1}s, json {:.1} MB, zstd {:.1} MB",
        blobs.len(), t.elapsed().as_secs_f64(), raw as f64 / 1e6, packed as f64 / 1e6);
    for pat in ["retry logic", "opencode import", "zzqxv"] {
        for (mode, q) in [("fuzzy", Query::fuzzy(pat)), ("substring", Query::substring(pat))] {
            let t = Instant::now();
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
            let chunk = blobs.len().div_ceil(threads);
            let hits: usize = std::thread::scope(|sc| {
                let hs: Vec<_> = blobs.chunks(chunk).map(|part| { let q = q.clone(); sc.spawn(move || {
                    let mut scan = Scan::new(&q);
                    part.iter().filter(|z| {
                        let json = zstd::decode_all(&z[..]).unwrap();
                        let doc: Extracted = serde_json::from_slice(&json).unwrap();
                        scan.search(&doc).is_some_and(|f| !f.hits.is_empty())
                    }).count()
                })}).collect();
                hs.into_iter().map(|h| h.join().unwrap()).sum()
            });
            println!("{mode:<9} {pat:?}: {hits} docs in {:.0} ms ({threads} threads)", t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
