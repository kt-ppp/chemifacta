//! MET2S-1 the copper items of the electricity screen (「電気の実験」): one
//! laboratory with the ELEC1b apparatus and stocks (voltmeter and ammeter not
//! yet calibrated, as [`electro::panel_lab`]) and the three copper benches on
//! it: the MET2a wet tank, the MET2b fire-refining hearth and the ELEC3b
//! refining cell. Each bench's stocks and analysis instruments keep their own
//! IDs (`cw-`, `cf-`, `cr-`), so the three never meet except through the
//! lots the player carries from one to the next (cement copper out of the
//! tank into the hearth, a cast anode into the cell).
//!
//! The records of the plain electricity bench keep their own manifest and
//! replay as before; only a bench made with [`panel_lab`] carries
//! [`MODEL_TAG`].

use crate::{Lab, LabError, copper_fire, copper_refining, electro, model::Bench};

/// Manifest tag of the combined bench (replay selects it first).
pub const MODEL_TAG: &str = "MET2S-elec-copper-panel";

/// The electricity panel's bench with the three copper benches' stocks and
/// analysis instruments added (the electricity stocks and the uncalibrated
/// meters are the panel's own).
pub fn panel_bench() -> Result<Bench, LabError> {
    let mut bench = electro::panel_bench()?;
    for other in [
        copper_fire::standard_bench()?,
        copper_refining::standard_bench()?,
    ] {
        for (id, lot) in other.lots {
            bench.lots.entry(id).or_insert(lot);
        }
        for (id, instrument) in other.instruments {
            bench.instruments.entry(id).or_insert(instrument);
        }
    }
    Ok(bench)
}

/// The electricity panel's laboratory with the copper benches.
pub fn panel_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_elec_copper_panel(panel_bench()?, seed)
}

impl Lab {
    /// The wet tank, the hearth and the refining cell on the electricity
    /// bench's apparatus.
    pub fn new_elec_copper_panel(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_copper_fire(bench, seed)?;
        lab.copper_refining_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-14-elec-copper-panel".into();
        lab.manifest.models.push(copper_refining::MODEL_TAG.into());
        lab.manifest
            .models
            .push(copper_refining::data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Operation, copper_fire};

    /// MET2S-1: the combined bench holds the stocks of the electricity bench
    /// and of the copper benches, runs a copper operation, and its record
    /// replays to the same state; a plain electricity bench does not carry
    /// the tag.
    #[test]
    fn the_combined_bench_runs_copper_steps_and_replays() {
        let mut lab = panel_lab(5).unwrap();
        let state = lab.state().clone();
        for id in [
            electro::ZINC_PLATE,
            copper_fire::BLISTER_STOCK,
            copper_fire::SAND_STOCK,
        ] {
            assert!(state.lots.contains_key(id), "{id}");
        }
        lab.execute(Operation::ChargeCopperHearth {
            hearth: "hearth".into(),
            stocks: vec![
                (copper_fire::BLISTER_STOCK.into(), 0.5),
                (copper_fire::SAND_STOCK.into(), 0.05),
            ],
            temperature_k: 1473.15,
        })
        .unwrap();
        let record = lab.record();
        assert!(record.manifest.models.iter().any(|m| m == MODEL_TAG));
        let replayed = Lab::replay(&record).unwrap();
        assert_eq!(replayed.state(), lab.state());
        let plain = electro::panel_lab(5).unwrap();
        assert!(
            !plain
                .record()
                .manifest
                .models
                .iter()
                .any(|m| m == MODEL_TAG)
        );
    }

    /// MET2S-1.1: the refining run's worked readings come from the player's
    /// weighings (Faraday's law for the efficiency), with the balance's
    /// uncertainty, and only on a bench with the refining cell.
    #[test]
    fn the_refining_readings_are_worked_from_the_weighings() {
        use chemifacta_core::electro::FARADAY_C_PER_MOL;
        let mut lab = panel_lab(5).unwrap();
        let loss = lab
            .execute(Operation::CalculateElectrodeMassChange {
                balance: electro::BALANCE.into(),
                side: electro::ElectrodeSide::Anode,
                before_kg: 0.2,
                after_kg: 0.19,
            })
            .unwrap();
        let m = &loss.measurements[0];
        assert_eq!(m.instrument, copper_refining::ANODE_LOSS);
        assert!((m.value - 0.01).abs() < 1e-12 && m.standard_uncertainty > 0.0);
        let gain = lab
            .execute(Operation::CalculateElectrodeMassChange {
                balance: electro::BALANCE.into(),
                side: electro::ElectrodeSide::Cathode,
                before_kg: 0.1,
                after_kg: 0.11,
            })
            .unwrap();
        assert!((gain.measurements[0].value - 0.01).abs() < 1e-12);
        // Two faradays deposit one mole of copper (63.5 g): 31.77 g is half.
        let eff = lab
            .execute(Operation::CalculateCurrentEfficiency {
                balance: electro::BALANCE.into(),
                gain_kg: 0.03177,
                charge_c: 2.0 * FARADAY_C_PER_MOL,
            })
            .unwrap();
        let e = &eff.measurements[0];
        assert_eq!(e.instrument, copper_refining::CURRENT_EFFICIENCY);
        assert!((e.value - 0.5).abs() < 1e-3, "{}", e.value);
        assert!(
            lab.execute(Operation::CalculateCurrentEfficiency {
                balance: electro::BALANCE.into(),
                gain_kg: 0.01,
                charge_c: 0.0,
            })
            .is_err()
        );
        // The plain electricity bench has no refining cell.
        let mut plain = electro::panel_lab(5).unwrap();
        assert!(
            plain
                .execute(Operation::CalculateElectrodeMassChange {
                    balance: electro::BALANCE.into(),
                    side: electro::ElectrodeSide::Anode,
                    before_kg: 0.2,
                    after_kg: 0.19,
                })
                .is_err()
        );
    }
}
