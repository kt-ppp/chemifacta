//! W4 fixture: record the part-by-part SHA-256 of a planet archive written by
//! the pre-W4 revision (docs/planet/W4.md, "fixture").
//! Run: cargo run -p chemifacta-planet --example w4_fixture <archive.json> <revision> > manifest.json
#[path = "../tests/support/archive_parts.rs"]
mod archive_parts;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("archive path");
    let revision = args.next().expect("revision");
    let bytes = std::fs::read(path).expect("archive");
    let parts = archive_parts::parts(&bytes);
    // One part per line, so a regenerated fixture diffs part by part.
    let head = serde_json::json!({
        "revision": revision,
        "scenario": "measure_w1 6: seed 0x4348454d, regions 3 and 2 then 4-6 opened, three pilot factories (0.1) in each of regions 1-3, 3 warm-up days and 30 days",
        "economy": "legacy archive (pre-W4 schema 2)",
        "depth": archive_parts::DEPTH,
    });
    let head = serde_json::to_string(&head).unwrap();
    println!("{},\"parts\":{{", &head[..head.len() - 1]);
    let lines: Vec<_> = parts
        .iter()
        .map(|(name, (len, sha))| {
            format!("{}:[{len},\"{sha}\"]", serde_json::to_string(name).unwrap())
        })
        .collect();
    println!("{}", lines.join(",\n"));
    println!("}}}}");
}
