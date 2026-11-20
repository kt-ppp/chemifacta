use chemifacta_core::ledger::{Ledger, LedgerStamp};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = std::time::Instant::now();
    let ledger = Ledger::builtin()?;
    println!(
        "load_ms={:.6} records={} properties={} stamp={:?}",
        start.elapsed().as_secs_f64() * 1000.,
        ledger.records().count(),
        ledger.properties().count(),
        LedgerStamp::current()
    );
    for ((permission, legacy), count) in ledger.permission_counts() {
        println!("permission={permission:?} inherited={legacy} numeric_values={count}");
    }
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        let shared = Ledger::builtin()?;
        assert!(shared.shares_storage(&ledger));
    }
    println!(
        "shared_1000_ms={:.6}",
        start.elapsed().as_secs_f64() * 1000.
    );
    Ok(())
}
