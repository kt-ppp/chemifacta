//! CER1b-2 / CER1c: the lime bench's refusals as the screen's codes
//! (docs/design/cer1c-screens.md 断るときの文), and the bench's places and
//! tests by the screen's keys. The bench itself is driven by the ceramics
//! panel's boundary (`ceramics_session`), which returns numbers, codes and
//! container IDs only. A strength outside the series is `unevaluated` with
//! its reason code, never zero.
use chemifacta_core::lime::{mortar::Curing, strength::StrengthMode};
use chemifacta_lab::LabError;

/// The screen's code of a lime bench refusal (`None`: an internal problem).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["outside the lime thermochemistry range"]) {
            "furnace_range"
        } else if has(&["siliceous charge above the hydraulic-phase data"]) {
            "siliceous_too_hot"
        } else if has(&["burn a dry, unslaked charge"]) {
            "not_dry"
        } else if has(&["not a burnt lime", "no free lime to slake"]) {
            "not_quicklime"
        } else if has(&["slake with water"]) {
            "not_water"
        } else if has(&["slake the lime first"]) {
            "slake_first"
        } else if has(&["not a mortar ingredient", "weigh something into the mortar"]) {
            "not_ingredient"
        } else if has(&["the mortar has no binder"]) {
            "no_binder"
        } else if has(&["mould a fresh mortar", "weigh into an unmoulded mortar"]) {
            "not_mortar"
        } else if has(&[
            "specimen size outside the bench's moulds",
            "number of specimens outside the bench's moulds",
            "a slab is exposed on one or two faces",
        ]) {
            "mould_size"
        } else if has(&["not enough mortar for the specimens"]) {
            "not_enough_mortar"
        } else if has(&["curing conditions outside the hardening data"]) {
            "curing_range"
        } else if has(&["already broken"]) {
            "broken"
        } else if has(&["still in its mould"]) {
            "in_mould"
        } else if has(&["not a specimen", "choose the specimens"]) {
            "not_specimen"
        } else if has(&["nothing to observe"]) {
            "nothing_to_observe"
        } else if has(&["component outside the lime model"]) {
            "unsupported"
        } else if has(&["is not empty", "another container"]) {
            "occupied"
        } else {
            return None;
        },
    )
}

/// 「部屋の空気」「湿った箱」「封をして」「水中」 by the screen's keys.
pub(crate) fn place(code: &str) -> Result<Option<Curing>, String> {
    Ok(Some(match code {
        "air" => Curing::room().map_err(|e| e.to_string())?,
        "moist" => Curing::Moist,
        "sealed" => Curing::Sealed,
        "water" => Curing::Water,
        _ => return Ok(None),
    }))
}

/// 「引っ張る」「押しつぶす」 by the screen's keys.
pub(crate) fn mode(code: &str) -> Option<StrengthMode> {
    match code {
        "tension" => Some(StrengthMode::Tension),
        "compression" => Some(StrengthMode::Compression),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::lime::{
        calcine::{CalcineSettings, Ventilation},
        mortar::Shape,
    };
    use chemifacta_lab::{
        Lab, Operation,
        lime::{self, operation_seconds},
    };

    const DAY_S: f64 = 86_400.0;
    const CELSIUS_ZERO_K: f64 = 273.15;

    fn run(lab: &mut Lab, op: Operation) {
        lab.execute(op).unwrap();
    }

    #[test]
    fn refusals_have_the_screens_codes_and_leave_the_bench() {
        let mut lab = lime::lime_lab(1).unwrap();
        run(
            &mut lab,
            Operation::SampleLot {
                from: lime::CLAYEY_LIMESTONE.into(),
                to: lime::CHARGE.into(),
                mass_kg: 0.05,
            },
        );
        // A siliceous charge above 1200 C: the screen's code, bench unchanged.
        let before = lab.state().clone();
        let err = lab
            .execute(Operation::CalcineLot {
                charge: lime::CHARGE.into(),
                product: lime::BURNT.into(),
                settings: CalcineSettings {
                    temperature_k: 1250.0 + CELSIUS_ZERO_K,
                    hold_s: 3600.0,
                    ventilation: Ventilation::Covered,
                },
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("siliceous_too_hot"));
        assert_eq!(lab.state(), &before);
        let burn = Operation::CalcineLot {
            charge: lime::CHARGE.into(),
            product: lime::BURNT.into(),
            settings: CalcineSettings {
                temperature_k: 1000.0 + CELSIUS_ZERO_K,
                hold_s: 3.0 * 3600.0,
                ventilation: Ventilation::Covered,
            },
        };
        assert_eq!(
            operation_seconds(&burn),
            Some(1800.0 + 3.0 * 3600.0 + 1800.0)
        );
        run(&mut lab, burn);
        // Quicklime into a mortar: slake it first.
        let err = lab
            .execute(Operation::AddToMortar {
                from: lime::QUICKLIME.into(),
                mortar: lime::MORTAR.into(),
                mass_kg: 0.01,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("slake_first"));
        // A dry-hydrate mortar, briquettes; accelerated air is refused;
        // compression is not evaluated (a code in the observation, not 0).
        for (from, kg) in [
            (lime::HYDRATE, 0.03),
            (lime::SAND, 0.17),
            (lime::WATER, 0.03),
        ] {
            run(
                &mut lab,
                Operation::AddToMortar {
                    from: from.into(),
                    mortar: lime::MORTAR.into(),
                    mass_kg: kg,
                },
            );
        }
        run(
            &mut lab,
            Operation::MouldSpecimens {
                mortar: lime::MORTAR.into(),
                shape: Shape::Briquette,
                count: 2,
                demould_s: DAY_S,
                prefix: lime::SPECIMEN.into(),
            },
        );
        let err = lab
            .execute(Operation::CureSpecimens {
                specimens: vec![format!("{}-1", lime::SPECIMEN)],
                curing: Curing::Air {
                    temperature_k: 293.15,
                    relative_humidity: 0.6,
                    co2_fraction: 0.04,
                },
                days: 7.0,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("curing_range"));
        let cure = Operation::CureSpecimens {
            specimens: vec![format!("{}-1", lime::SPECIMEN)],
            curing: place("air").unwrap().unwrap(),
            days: 7.0,
        };
        assert_eq!(operation_seconds(&cure), Some(7.0 * DAY_S));
        run(&mut lab, cure);
        let r = lab
            .execute(Operation::TestStrength {
                specimen: format!("{}-1", lime::SPECIMEN),
                mode: mode("compression").unwrap(),
            })
            .unwrap();
        let text = serde_json::to_string(&r.player_view().observations).unwrap();
        assert!(text.contains("NoSeries"), "{text}");
        let err = lab
            .execute(Operation::TestStrength {
                specimen: format!("{}-1", lime::SPECIMEN),
                mode: StrengthMode::Tension,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("broken"));
        assert!(place("oven").unwrap().is_none() && mode("bend").is_none());
        // The record replays.
        let replayed = Lab::replay(&lab.record()).unwrap();
        assert_eq!(replayed.state(), lab.state());
    }
}
