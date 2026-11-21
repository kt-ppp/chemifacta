//! CER1b-1 / CER1c: the glass bench's refusals as the screen's codes
//! (docs/design/cer1c-screens.md 断るときの文). The bench itself is driven
//! by the ceramics panel's boundary (`ceramics_session`), which returns
//! numbers, codes and container IDs only; lot compositions and model results
//! are never returned.
use chemifacta_lab::LabError;

/// The screen's code of a glass bench refusal (`None`: an internal problem).
pub(crate) fn refusal(error: &LabError) -> Option<&'static str> {
    let m = error.to_string();
    let has = |parts: &[&str]| parts.iter().any(|p| m.contains(p));
    Some(
        if has(&["requested mass exceeds the lot", "container does not exist"]) {
            "short"
        } else if has(&["not fully melted"]) {
            "not_melted"
        } else if has(&["outside the liquidus data"]) {
            "not_judged"
        } else if has(&["viscosity outside the data"]) {
            "viscosity_outside"
        } else if has(&["outside the glass thermochemistry range"]) {
            "furnace_range"
        } else if has(&["forming above the furnace temperature"]) {
            "above_furnace"
        } else if has(&["already been worked"]) {
            "already_worked"
        } else if has(&["already cooled"]) {
            "already_cooled"
        } else if has(&["annealing hold between room and working temperature"]) {
            "anneal_range"
        } else if has(&["component outside the glass model"]) {
            "unsupported"
        } else if has(&["not a melt"]) {
            "not_a_melt"
        } else if has(&["weigh into an unfired batch", "is not empty"]) {
            "occupied"
        } else {
            return None;
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_core::glass::model::MeltSettings;
    use chemifacta_lab::{Lab, Operation, glass};

    fn run(lab: &mut Lab, op: Operation) {
        lab.execute(op).unwrap();
    }

    fn batch(lab: &mut Lab, into: &str) {
        for (from, grams) in [
            (glass::SAND, 77.0),
            (glass::SODA_ASH, 22.2),
            (glass::LIMESTONE, 24.4),
        ] {
            run(
                lab,
                Operation::AddToBatch {
                    from: from.into(),
                    batch: into.into(),
                    mass_kg: grams * 1e-3,
                },
            );
        }
    }

    #[test]
    fn refusals_have_the_screens_codes_and_leave_the_bench() {
        let mut lab = glass::glass_lab(1).unwrap();
        batch(&mut lab, glass::BATCH);
        run(
            &mut lab,
            Operation::MeltBatch {
                batch: glass::BATCH.into(),
                melt: glass::MELT.into(),
                settings: MeltSettings {
                    temperature_k: 1273.15,
                    hold_s: 3600.0,
                },
            },
        );
        // Forming a partly melted batch: the screen's code, bench unchanged.
        let before = lab.state().clone();
        let err = lab
            .execute(Operation::FormGlass {
                melt: glass::MELT.into(),
                piece: glass::PIECE.into(),
                temperature_k: 1223.15,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("not_melted"));
        assert_eq!(lab.state(), &before);
        // CER1b-1.2: a melted glass of the game is formed at 1000 C; below
        // the data's temperatures forming gives the screen's code.
        batch(&mut lab, "cer-batch-2");
        run(
            &mut lab,
            Operation::MeltBatch {
                batch: "cer-batch-2".into(),
                melt: "cer-melt-2".into(),
                settings: MeltSettings {
                    temperature_k: 1723.15,
                    hold_s: 3600.0,
                },
            },
        );
        let err = lab
            .execute(Operation::FormGlass {
                melt: "cer-melt-2".into(),
                piece: glass::PIECE.into(),
                temperature_k: 773.15,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("viscosity_outside"));
        let err = lab
            .execute(Operation::MeltBatch {
                batch: glass::SAND.into(),
                melt: "cer-melt-3".into(),
                settings: MeltSettings {
                    temperature_k: 1900.0,
                    hold_s: 60.0,
                },
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("furnace_range"));
        run(
            &mut lab,
            Operation::FormGlass {
                melt: "cer-melt-2".into(),
                piece: glass::PIECE.into(),
                temperature_k: 1273.15,
            },
        );
        let err = lab
            .execute(Operation::FormGlass {
                melt: glass::PIECE.into(),
                piece: "cer-piece-2".into(),
                temperature_k: 1273.15,
            })
            .unwrap_err();
        assert_eq!(refusal(&err), Some("already_worked"));
        // The record replays.
        let replayed = Lab::replay(&lab.record()).unwrap();
        assert_eq!(replayed.state(), lab.state());
    }
}
