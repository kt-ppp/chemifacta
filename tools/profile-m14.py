#!/usr/bin/env python3
"""Profile an instrumented temporary copy of M14; never edit simulation sources.

The copied engine uses unchanged model operations and transaction ordering. Only
Instant measurements are inserted at named boundaries, outside saved state.
"""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CARGO = shutil.which("cargo") or str(Path.home() / ".cargo/bin/cargo")


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise RuntimeError(f"M14 profiling boundary changed: {old!r}")
    return source.replace(old, new, 1)


def main():
    source = (ROOT / "crates/chemifacta-economy/src/regional.rs").read_text()
    source = replace_once(source, "        region.advance_day()?;", "        let stage = std::time::Instant::now();\n        region.advance_day()?;\n        crate::record(\"world\", stage.elapsed());\n        let stage = std::time::Instant::now();")
    source = replace_once(source, "        let pending = self.logistics.shipments().clone();", "        crate::record(\"production\", stage.elapsed());\n        let stage = std::time::Instant::now();\n        let pending = self.logistics.shipments().clone();")
    source = replace_once(source, "        let rain = f64::from(region.truth().climate().annual_precipitation_mm) / 365.0;", "        crate::record(\"logistics\", stage.elapsed());\n        let stage = std::time::Instant::now();\n        let rain = f64::from(region.truth().climate().annual_precipitation_mm) / 365.0;")
    source = replace_once(source, "        self.sync_projection(region)?;", "        self.sync_projection(region)?;\n        crate::record(\"environment\", stage.elapsed());\n        let stage = std::time::Instant::now();")
    source = replace_once(source, "        Ok(RegionalDayReport {", "        crate::record(\"economy\", stage.elapsed());\n        Ok(RegionalDayReport {")
    source = replace_once(source, "        next.validate_daily(&world)?;", "        let audit = std::time::Instant::now();\n        next.validate_daily(&world)?;\n        crate::record(\"conservation_audits\", audit.elapsed());")
    runner = (ROOT / "crates/chemifacta-economy/examples/regional_day.rs").read_text()
    runner = runner.replace("use chemifacta_economy::{Economy, regional::RegionalIndustry};", "pub use chemifacta_economy::{Economy, EconomyError, LedgerCategory, DayReport, EconomyConfig, MAX_MONEY};\n#[allow(dead_code)]\nmod regional;\nuse regional::RegionalIndustry;")
    runner = runner.replace("    let started = std::time::Instant::now();", "    TIMES.with(|t|t.borrow_mut().clear());\n    let started = std::time::Instant::now();")
    runner = runner.replace('    println!("save_bytes={}", engine.save_json()?.len());', '''    let archive=engine.save_json()?;
    let value:serde_json::Value=serde_json::from_slice(&archive)?;
    let env_encoded=serde_json::to_vec(&value["runtime"]["environment"])?.len();
    let freight_encoded=serde_json::to_vec(&value["runtime"]["logistics"])?.len();
    let stages=TIMES.with(|times|times.borrow().iter().map(|(key,duration)|(key.clone(),duration.as_secs_f64()*1000.0/f64::from(days))).collect::<std::collections::BTreeMap<_,_>>());
    let stage_sum:f64=stages.values().sum();
    let total=elapsed.as_secs_f64()*1000.0/f64::from(days);
    println!("M14_PROFILE_JSON={}",serde_json::json!({
        "measured_days":days,"warmup_days":3,"factories":engine.factories().len(),"terrain_side":region.truth().terrain().side(),
        "total_ms_per_day":total,"stages_ms_per_day":stages,"clone_commit_drop_and_profiler_ms_per_day":total-stage_sum,
        "runtime_save_bytes":archive.len(),"environment_canonical_bytes":engine.environment().save_json()?.len(),
        "environment_encoded_bytes":env_encoded,"logistics_canonical_bytes":engine.logistics().save_json()?.len(),
        "logistics_encoded_bytes":freight_encoded,"runtime_other_encoded_bytes":archive.len()-env_encoded-freight_encoded,
        "world_save_bytes":region.save_json()?.len(),"economy_save_bytes":serde_json::to_vec(&economy)?.len(),
        "conservation_balanced":engine.conservation_audit(&region)?.balanced,
        "scope":"Release Linux; simulation stage uses instrumented temporary source copy; no Godot rendering/DTOs, no host outbound freight. Production includes source purification/procurement preparation and rollback clones; logistics includes dispatch arrivals; environment includes M13 internal validation; audits are final whole-material checks."
    }));''')
    runner += '''
thread_local! { static TIMES:std::cell::RefCell<std::collections::BTreeMap<String,std::time::Duration>>=std::cell::RefCell::new(std::collections::BTreeMap::new()); }
fn record(key:&str,duration:std::time::Duration){TIMES.with(|times|{*times.borrow_mut().entry(key.to_owned()).or_default()+=duration;});}
'''
    with tempfile.TemporaryDirectory(prefix="chemifacta-m14-profile-") as folder:
        folder = Path(folder)
        (folder / "src").mkdir()
        (folder / "src/regional.rs").write_text(source)
        (folder / "src/main.rs").write_text(runner)
        dependencies = []
        for name in ["core", "lab", "economy", "process", "world", "environment", "industry", "logistics"]:
            dependencies.append(f'chemifacta-{name} = {{ path = {json.dumps(str(ROOT / "crates" / ("chemifacta-" + name)))} }}')
        (folder / "Cargo.toml").write_text('[package]\nname = "chemifacta-m14-profiler"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n[dependencies]\n' + '\n'.join(dependencies) + '\nserde = { version = "1.0", features = ["derive"] }\nserde_json = { version = "1.0", features = ["float_roundtrip"] }\nthiserror = "2.0"\n')
        subprocess.run([CARGO, "run", "--offline", "--release", "--manifest-path", str(folder / "Cargo.toml"), "--target-dir", str(ROOT / "target")], check=True, cwd=ROOT)


if __name__ == "__main__":
    main()
