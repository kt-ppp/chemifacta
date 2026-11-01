#!/usr/bin/env python3
"""BAL2 release stage timings; temporary instrumented copy, original math/order.

Example: python3 tools/profile-bal2-stages.py --factories 1,10 --output /tmp/bal2-stages.json
The fixture has explicit surveyed knowledge and, for ten plants, benchmark-only
capital. Generation, construction, warmup, serialization and Godot are excluded.
"""
import argparse
import json
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RUNNER = r'''
pub use chemifacta_economy::{Economy, EconomyError, LedgerCategory, DayReport, EconomyConfig, MAX_MONEY};
#[allow(dead_code)]
mod regional;
use regional::{RegionalIndustry, FactorySize};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_process::soda::{SodaRoute, SodaSettings};
use chemifacta_world::Region;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args:Vec<String>=std::env::args().collect();
    let count:usize=args[1].parse()?;
    let mut region=Region::generate(0x4348454d)?;
    for report in fully_surveyed_knowledge(&region)?.reports() {region.apply_survey(report.clone())?;}
    let mut engine=RegionalIndustry::new(&mut region)?;
    let topology=PublicScenario::build(&region,region.knowledge())?;
    let city=region.truth().cities()[0].position;
    let node=topology.network.nodes().values().find(|n|n.position==city).ok_or("city route")?.id;
    let mut economy=Economy::new(12)?;
    economy.borrow("medium")?;
    if count>1 {economy.credit(LedgerCategory::Sale,100_000_000,"BAL2 benchmark capital")?;}
    for _ in 0..count {engine.build_scaled(&mut region,node,SodaRoute::Solvay,SodaSettings::default(),FactorySize::Pilot,if count>1 {0.1}else{1.0},&mut economy)?;}
    for _ in 0..3 {engine.advance_day(&mut region,&mut economy)?;}
    let days=10u32;
    TIMES.with(|t|t.borrow_mut().clear());
    let start=std::time::Instant::now();
    let mut produced=0;
    for _ in 0..days {produced+=engine.advance_day(&mut region,&mut economy)?.produced.len();}
    let total=start.elapsed().as_secs_f64()*1000.0/f64::from(days);
    let stages=TIMES.with(|t|t.borrow().iter().map(|(k,v)|(k.clone(),v.as_secs_f64()*1000.0/f64::from(days))).collect::<std::collections::BTreeMap<_,_>>());
    let rest=total-stages.values().sum::<f64>();
    let runtime=engine.save_json()?;
    let value:serde_json::Value=serde_json::from_slice(&runtime)?;
    let env=serde_json::to_vec(&value["runtime"]["environment"])?.len();
    let freight=serde_json::to_vec(&value["runtime"]["logistics"])?.len();
    let world=region.save_json()?;
    let account=serde_json::to_vec(&economy)?;
    println!("PERF1_JSON={}",serde_json::json!({"factories":count,"warmup_days":3,"measured_days":days,"produced_factory_days":produced,"total_ms_per_day":total,"stages_ms_per_day":stages,"clone_commit_drop_ms_per_day":rest,"runtime_save_bytes":runtime.len(),"environment_canonical_bytes":engine.environment().save_json()?.len(),"environment_encoded_bytes":env,"logistics_encoded_bytes":freight,"runtime_other_bytes":runtime.len()-env-freight,"world_save_bytes":world.len(),"economy_save_bytes":account.len(),"conservation_balanced":engine.conservation_audit(&region)?.balanced}));
    if let Some(dir)=args.get(2) {
        std::fs::create_dir_all(dir)?;
        std::fs::write(format!("{dir}/runtime-{count}.json"),runtime)?;
        std::fs::write(format!("{dir}/world-{count}.json"),world)?;
        std::fs::write(format!("{dir}/economy-{count}.json"),account)?;
    }
    Ok(())
}
thread_local! {static TIMES:std::cell::RefCell<std::collections::BTreeMap<String,std::time::Duration>>=std::cell::RefCell::new(std::collections::BTreeMap::new());}
fn record(key:&str,duration:std::time::Duration){TIMES.with(|t|*t.borrow_mut().entry(key.into()).or_default()+=duration);}
'''

def instrument(source):
    boundaries = [
        ('        region.advance_day()?;', '        let stage=std::time::Instant::now();\n        region.advance_day()?;\n        crate::record("world",stage.elapsed());\n        let stage=std::time::Instant::now();'),
        ('        let pending = self.logistics.shipments().clone();','        crate::record("production",stage.elapsed());\n        let stage=std::time::Instant::now();\n        let pending = self.logistics.shipments().clone();'),
        ('        let rain = f64::from(region.truth().climate().annual_precipitation_mm) / 365.0;','        crate::record("logistics",stage.elapsed());\n        let stage=std::time::Instant::now();\n        let rain = f64::from(region.truth().climate().annual_precipitation_mm) / 365.0;'),
        ('        self.sync_projection(region)?;','        self.sync_projection(region)?;\n        crate::record("environment",stage.elapsed());\n        let stage=std::time::Instant::now();'),
        ('        Ok(RegionalDayReport {','        crate::record("economy",stage.elapsed());\n        Ok(RegionalDayReport {'),
        ('        next.validate_daily(&world)?;','        let audit=std::time::Instant::now();\n        next.validate_daily(&world)?;\n        crate::record("audits",audit.elapsed());'),
    ]
    for old,new in boundaries:
        if source.count(old)!=1: raise RuntimeError(f'profiling boundary changed: {old}')
        source=source.replace(old,new,1)
    return source


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo',type=Path,default=ROOT)
    parser.add_argument('--label',default='after')
    parser.add_argument('--repeat',type=int,default=3)
    parser.add_argument('--factories',default='1,10')
    parser.add_argument('--snapshot-dir',type=Path)
    parser.add_argument('--output',type=Path)
    args=parser.parse_args()
    repo=args.repo.resolve()
    cargo=shutil.which('cargo') or str(Path.home()/'.cargo/bin/cargo')
    results=[]
    with tempfile.TemporaryDirectory(prefix='chemifacta-bal2-profile-') as folder:
        folder=Path(folder); (folder/'src').mkdir()
        (folder/'src/regional.rs').write_text(instrument((repo/'crates/chemifacta-economy/src/regional.rs').read_text()))
        (folder/'src/regional').mkdir()
        capacity=(repo/'crates/chemifacta-economy/src/regional/capacity.rs').read_text()
        capacity=capacity.replace('"../../../../data/industry/capacity.toml"', json.dumps(str(repo/'data/industry/capacity.toml')))
        (folder/'src/regional/capacity.rs').write_text(capacity)
        (folder/'src/main.rs').write_text(RUNNER)
        dependencies=[f'chemifacta-{name} = {{path={json.dumps(str(repo/"crates"/("chemifacta-"+name)))}}}' for name in ['core','lab','economy','process','world','environment','industry','logistics']]
        (folder/'Cargo.toml').write_text('[package]\nname="chemifacta-bal2-profiler"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[dependencies]\n'+'\n'.join(dependencies)+'\nserde={version="1.0",features=["derive"]}\nserde_json={version="1.0",features=["float_roundtrip"]}\nthiserror="2.0"\ntoml={version="0.8",default-features=false,features=["parse"]}\n')
        # Fixed target path permits incremental reuse but baseline and current
        # executables remain distinct. Build once; three fresh process runs.
        target=repo/'target/bal2-profile'
        subprocess.run([cargo,'build','--release','--offline','--manifest-path',str(folder/'Cargo.toml'),'--target-dir',str(target)],check=True)
        for count in map(int,args.factories.split(',')):
            runs=[]
            for repetition in range(args.repeat):
                cmd=[str(target/'release/chemifacta-bal2-profiler'),str(count)]
                if args.snapshot_dir is not None and repetition==0:cmd.append(str(args.snapshot_dir.resolve()))
                output=subprocess.check_output(cmd,text=True)
                row=json.loads(next(line.split('=',1)[1] for line in output.splitlines() if line.startswith('PERF1_JSON=')))
                runs.append(row); print(json.dumps({'label':args.label,'repetition':repetition+1,**row}),flush=True)
            median=dict(runs[0])
            for key in ['total_ms_per_day','clone_commit_drop_ms_per_day']:
                median[key]=statistics.median(row[key] for row in runs)
            median['stages_ms_per_day']={key:statistics.median(row['stages_ms_per_day'][key] for row in runs) for key in runs[0]['stages_ms_per_day']}
            results.append({'label':args.label,'median':median,'runs':runs})
    if args.output:args.output.write_text(json.dumps(results,indent=2)+'\n')
    print(json.dumps({'medians':[r['median'] for r in results]}),flush=True)

if __name__=='__main__':main()
