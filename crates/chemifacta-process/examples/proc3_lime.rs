//! PROC3 (docs/core/PROC3.md): the still's lime and carbonate.
//! `cargo run -p chemifacta-process --release --example proc3_lime [ratios] [revision]`
//! ratios: comma list of lime ratios (default `0.9,1.0,1.05,1.089,1.1,1.35`);
//! revision: 3 (PROC3, default) or 2 (PROC2 rules). R2 best otherwise
//! (packed 4 m / 4 m, 373.15 K, steam 0.3 kg/kg, 1,800 s).
//! For each ratio: (a) the factory train, whose limestone is metered;
//! (b) the same factory mother liquor charged with exactly `ratio x NH4+/2`
//! of Ca(OH)2 (what an unmetered still would get).
use chemifacta_core::{
    ammonia_recovery::{
        AbsorberConditions, AmmoniaRecoveryModel, ContactorDesign, LimeChemistry,
        RecoveryConditions,
    },
    species::Phase,
    units::AmountOfSubstance,
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

fn r2_best(lime: f64) -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: lime,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        preheater_stages: 0,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ratios: Vec<f64> = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "0.9,1.0,1.05,1.089,1.1,1.35".into())
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    let revision: u8 = std::env::args().nth(2).map_or(Ok(3), |s| s.parse())?;
    let model = ProcessModel::soda()?;
    let sp = |f: &str, p| model.species(f, p);
    let (lime, nh4) = (sp("Ca(OH)2", Phase::Solid)?, sp("NH4+", Phase::Aqueous)?);
    println!("revision {revision}");
    println!(
        "| ratio | factory: limestone kg/t | lime charged / (NH4+/2) | recovery | CaCO3 precipitated mol/mol lime | unmetered: recovery (PROC3) | unmetered: recovery (legacy) |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|");
    for ratio in ratios {
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(r2_best(ratio)),
            fuel_model_revision: revision,
            ..SodaSettings::default()
        };
        let (_, state, k) = settings.solve(&model, SodaRoute::Solvay)?;
        let feed = &state.streams["recovery-feed"].rates;
        let half_nh4 = 0.5 * feed.amount(&nh4).0;
        let core = AmmoniaRecoveryModel::builtin()?.with_lime_chemistry(settings.lime_chemistry());
        let r = core.recover(feed, &r2_best(ratio))?;
        // The same liquor with exactly ratio * NH4+/2 of lime.
        let mut unmetered = feed.clone();
        unmetered.set_amount(lime.clone(), AmountOfSubstance(ratio * half_nh4))?;
        let mut cells = Vec::new();
        for chemistry in [LimeChemistry::CarbonateFirst, LimeChemistry::Legacy] {
            let m = AmmoniaRecoveryModel::builtin()?.with_lime_chemistry(chemistry);
            cells.push(m.recover(&unmetered, &r2_best(ratio))?.recovery_fraction);
        }
        println!(
            "| {ratio} | {:.1} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} |",
            k.raw_materials_kg_per_t
                .get("CaCO3")
                .copied()
                .unwrap_or(0.0),
            feed.amount(&lime).0 / half_nh4,
            k.ammonia_recovery_fraction.unwrap_or(f64::NAN),
            r.carbonate_precipitated_mol / r.lime_consumed_mol.max(f64::MIN_POSITIVE),
            cells[0],
            cells[1],
        );
        if (ratio - 1.1).abs() < 1e-12 {
            println!("<!-- still heat {:.6e} W, residual -->", r.heat_required_j);
            for (s, n) in r.residual.amounts() {
                if n.0 != 0.0 {
                    println!(
                        "<!-- {:?} {:?} {:.6} -->",
                        s.formula().composition(),
                        s.phase(),
                        n.0
                    );
                }
            }
        }
    }
    Ok(())
}
