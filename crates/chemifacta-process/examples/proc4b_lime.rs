//! PROC4b reproducible physics tables. No economic fitting or state mutation.
use chemifacta_core::ammonia_recovery::{
    AmmoniaRecoveryModel, ContactorDesign, LimeParticleBin, LimeParticleDistribution,
    RecoveryConditions,
};
use chemifacta_core::species::Phase;
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use std::collections::BTreeMap;

fn conditions(ratio: f64, preheater: u32, w: f64) -> RecoveryConditions {
    let mut c = RecoveryConditions::improved();
    c.contactor = Some(ContactorDesign::Packed { height_m: 4.0 });
    c.absorber.contactor = c.contactor;
    c.stages = 0;
    c.absorber.stages = 0;
    c.lime_stoichiometric_ratio = ratio;
    c.preheater_stages = preheater;
    c.lime_stage.solids_mass_fraction = w;
    c
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let m = ProcessModel::soda()?;
    let lime = m.species("Ca(OH)2", Phase::Solid)?;
    let water = m.species("H2O", Phase::Liquid)?;
    let ratios = [1.0_f64, 1.1, 1.2, 1.35, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0];
    let mut feeds = BTreeMap::new();
    println!(
        "# flowsheet: preheat,w,ratio,recovery,limestone_kg_t,fuel_GJ_t,milk_water_kg_t,unreacted_lime_kg_t"
    );
    for pre in [0, 4] {
        for w in [0.20, 0.25, 0.30] {
            for ratio in ratios {
                let c = conditions(ratio, pre, w);
                let s = SodaSettings {
                    ammonia_recovery_conditions: Some(c),
                    ..Default::default()
                };
                let (_, state, k) = s.solve(&m, SodaRoute::Solvay)?;
                if ratio <= 1.5 {
                    println!(
                        "{pre},{w},{ratio},{:.8},{:.3},{:.6},{:.3},{:.3}",
                        k.ammonia_recovery_fraction.unwrap(),
                        k.raw_materials_kg_per_t["CaCO3"],
                        k.fuel_energy_gj_per_t,
                        state.streams["slaked-lime"].rates.amount(&water).0
                            * m.molar_mass("H2O")?
                            * 1000.0
                            / k.product_kg_s,
                        state.streams["cacl2-effluent"].rates.amount(&lime).0
                            * m.molar_mass("Ca(OH)2")?
                            * 1000.0
                            / k.product_kg_s
                    );
                }
                if w == 0.25 {
                    feeds.insert(
                        (pre, ratio.to_bits()),
                        (
                            state.streams["recovery-feed"].rates.clone(),
                            state.streams["slaked-lime"].rates.clone(),
                        ),
                    );
                }
            }
        }
    }
    println!("# sensitivity: preheat,label,r1,r1.1,r1.35,near_plateau_ratio,sampled_maximum");
    for pre in [0, 4] {
        for (label, d, j, coarse, tau) in [
            ("default", 1.0, 1.0, 0.15, 1800.0),
            ("Jx0.1", 1.0, 0.1, 0.15, 1800.0),
            ("Jx10", 1.0, 10.0, 0.15, 1800.0),
            ("D-30%", 0.7, 1.0, 0.15, 1800.0),
            ("D+30%", 1.3, 1.0, 0.15, 1800.0),
            ("coarse0.05", 1.0, 1.0, 0.05, 1800.0),
            ("coarse0.30", 1.0, 1.0, 0.30, 1800.0),
            ("tau900", 1.0, 1.0, 0.15, 900.0),
            ("tau3600", 1.0, 1.0, 0.15, 3600.0),
        ] {
            let core = AmmoniaRecoveryModel::builtin()?.with_lime_kinetic_scales(d, j)?;
            let mut values = Vec::new();
            for ratio in ratios {
                let mut c = conditions(ratio, pre, 0.25);
                c.lime_stage.residence_time_s = tau;
                // Preserve the fine:middle mass ratio 10:7 when varying the coarse tail.
                c.lime_stage.particles = LimeParticleDistribution::new(&[
                    LimeParticleBin {
                        diameter_m: 5e-6,
                        mass_fraction: (1.0 - coarse) * 10.0 / 17.0,
                    },
                    LimeParticleBin {
                        diameter_m: 25e-6,
                        mass_fraction: (1.0 - coarse) * 7.0 / 17.0,
                    },
                    LimeParticleBin {
                        diameter_m: 125e-6,
                        mass_fraction: coarse,
                    },
                ])?;
                let (feed, milk) = &feeds[&(pre, ratio.to_bits())];
                let r = if pre == 0 {
                    core.recover(feed, &c)?
                } else {
                    core.recover_with_lime_milk(feed, milk, &c)?
                };
                values.push(r.recovery_fraction);
            }
            let max = values.iter().copied().fold(0.0_f64, f64::max);
            let threshold = ratios[values.iter().position(|x| *x >= max - 0.005).unwrap()];
            println!(
                "{pre},{label},{:.8},{:.8},{:.8},{threshold},{max:.8}",
                values[0], values[1], values[3]
            );
        }
    }
    Ok(())
}
