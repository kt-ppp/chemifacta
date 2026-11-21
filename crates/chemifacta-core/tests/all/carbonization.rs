//! MET1b-2: carbonization branches (RI 7561 500 C assay, B510 900 C pilot
//! test, USGS wood), the element allocation and the TP 140 regression.

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        balance::nnls,
        carbonization::{
            self as c, AssayInputs, Branch, evaluate_assay_models, ri7561,
            water_saturation_pressure_pa,
        },
        lot::{CoalAnalysis, Lot},
        retort::{RetortSettings, carbonize, carbonize_tp140, table},
    },
};

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn assay_program() -> RetortSettings {
    RetortSettings {
        heating_rate_k_per_min: c::rate_for(773.15, 50.0),
        final_temperature_k: 773.15,
        hold_minutes: 120.0,
        pressure_pa: 101_325.0,
    }
}

fn pilot_program() -> RetortSettings {
    RetortSettings {
        heating_rate_k_per_min: c::rate_for(1173.15, 120.0),
        final_temperature_k: 1173.15,
        hold_minutes: 360.0,
        pressure_pa: 101_325.0,
    }
}

fn wood_program(final_k: f64) -> RetortSettings {
    RetortSettings {
        heating_rate_k_per_min: 40.0,
        final_temperature_k: final_k,
        hold_minutes: 60.0,
        pressure_pa: 101_325.0,
    }
}

/// As-received analysis of an RI 7561 Appendix A row (N by difference).
fn analysis_of(row: &c::RiValidationRow) -> CoalAnalysis {
    let m = row.moisture_as_received / 100.0;
    let dry = 1.0 - m;
    let ash = row.ash_dry / 100.0 * dry;
    let maf = 1.0 - m - ash;
    let (h, o) = (1.008, 15.999);
    let water = 2.0 * h + o;
    CoalAnalysis {
        sample: format!("ri7561-row-{}", row.locator),
        moisture: m,
        volatile_matter: row.volatile_matter_dry / 100.0 * dry,
        fixed_carbon: row.fixed_carbon_dry / 100.0 * dry,
        ash,
        carbon: row.carbon_maf / 100.0 * maf,
        hydrogen: row.hydrogen_maf / 100.0 * maf + m * 2.0 * h / water,
        oxygen: row.oxygen_maf / 100.0 * maf + m * o / water,
        nitrogen: (100.0 - row.hydrogen_maf - row.carbon_maf - row.oxygen_maf - row.sulfur_maf)
            / 100.0
            * maf,
        sulfur: row.sulfur_maf / 100.0 * maf,
        calorific_value_cal_per_g: None,
        source: "test".into(),
    }
}

#[test]
fn ri7561_transcription_reproduces_appendix_a() {
    let data = ri7561().unwrap();
    assert_eq!(data.validation_rows.len(), 29);
    let e = els();
    let checks = [
        (c::CHAR, 8),
        (c::TAR, 9),
        (c::LIQUOR, 10),
        (c::GAS, 11),
        (c::CO2, 12),
        (c::CO, 14),
        (c::PARAFFINS, 15),
    ];
    let mut residuals: Vec<Vec<f64>> = vec![Vec::new(); checks.len()];
    for row in &data.validation_rows {
        let inputs = AssayInputs {
            wat: row.moisture_as_received,
            vd: row.volatile_matter_dry,
            fx: row.fixed_carbon_dry,
            ad: row.ash_dry,
            hy: row.hydrogen_maf,
            ca: row.carbon_maf,
            ox: row.oxygen_maf,
            su: row.sulfur_maf,
        };
        let p = evaluate_assay_models(&inputs, &e).unwrap();
        let observed = [
            row.char_maf,
            row.tar_plus_light_oil_maf,
            row.liquor_maf,
            row.gas_plus_hydrogen_sulfide_maf,
            row.carbon_dioxide,
            row.hydrogen,
            row.carbon_monoxide,
            row.methane_plus_ethane,
        ];
        for (k, (name, col)) in checks.iter().enumerate() {
            residuals[k].push(p.get(name).unwrap().0 - observed[col - 8]);
        }
    }
    for (k, (name, _)) in checks.iter().enumerate() {
        let se = data
            .models
            .iter()
            .find(|m| m.name == *name)
            .unwrap()
            .standard_error;
        let r = &residuals[k];
        let rms = (r.iter().map(|x| x * x).sum::<f64>() / r.len() as f64).sqrt();
        let mut a: Vec<f64> = r.iter().map(|x| x.abs()).collect();
        a.sort_by(f64::total_cmp);
        let median = a[a.len() / 2];
        // Construction rows: the fit error is the published standard error.
        assert!(rms < 1.3 * se, "{name}: rms {rms} vs SE {se}");
        assert!(median < se, "{name}: median {median} vs SE {se}");
    }
    // The hydrogen equation is kept for the record only.
    assert!(
        !data
            .models
            .iter()
            .find(|m| m.name == "hydrogen_volume_percent")
            .unwrap()
            .usable
    );
}

#[test]
fn assay_branch_closes_the_element_balance() {
    let e = els();
    for row in &ri7561().unwrap().validation_rows[..3] {
        let a = analysis_of(row);
        let lot = Lot::coal(&a, 0.05, &e).unwrap();
        let r = carbonize(&lot, &assay_program(), &e).unwrap();
        let fit = r.fit.as_ref().unwrap();
        assert_eq!(fit.branch, Branch::Assay500);
        assert!(fit.max_normalized_residual <= c::ASSAY_RESIDUAL_LIMIT);
        // Char near the regression (maf basis plus all ash).
        let maf = 0.05 * (1.0 - a.moisture - a.ash);
        let char_kg = r.coke.mass_kg(&e).unwrap() - a.ash * 0.05;
        assert!((char_kg / maf * 100.0 - row.char_maf).abs() < 4.0 * 1.256);
        assert_eq!(r.coke.unresolved_kg().values().sum::<f64>(), a.ash * 0.05);
        // Deterministic to the bit.
        assert_eq!(r, carbonize(&lot, &assay_program(), &e).unwrap());
    }
}

#[test]
fn assay_branch_accepts_a_tp140_coal_and_refuses_outside() {
    let e = els();
    let entry = &table().unwrap()[0];
    let a = entry.analysis("usbm-tp140");
    let lot = Lot::coal(&a, 0.05, &e).unwrap();
    assert!(carbonize(&lot, &assay_program(), &e).is_ok());
    // 600 C at atmospheric pressure: no data.
    let mut p = assay_program();
    p.final_temperature_k = 873.15;
    assert!(matches!(carbonize(&lot, &p, &e), Err(Error::Range(_))));
    // Too fast a heating.
    let mut p = assay_program();
    p.heating_rate_k_per_min = 60.0;
    assert!(matches!(
        c::carbonize_assay(&lot, &p, &e),
        Err(Error::Range(_))
    ));
    // Analysis outside the construction samples (very low volatile matter).
    let mut low = a.clone();
    low.volatile_matter = 0.04;
    low.fixed_carbon = a.fixed_carbon + a.volatile_matter - 0.04;
    let lot = Lot::coal(&low, 0.05, &e).unwrap();
    assert!(matches!(
        carbonize(&lot, &assay_program(), &e),
        Err(Error::Range(_))
    ));
}

#[test]
fn tp140_results_unchanged() {
    let e = els();
    for entry in table().unwrap() {
        let a = entry.analysis("usbm-tp140");
        let lot = Lot::coal(&a, entry.coal_g / 1000.0, &e).unwrap();
        let program = RetortSettings {
            heating_rate_k_per_min: (1323.15 - 298.15) / 60.0,
            final_temperature_k: 1323.15,
            hold_minutes: 0.0,
            pressure_pa: 3000.0,
        };
        let r = carbonize(&lot, &program, &e).unwrap();
        assert_eq!(r, carbonize_tp140(&lot, &program, &e).unwrap());
        assert!(r.fit.is_none());
        assert!(r.coke.wood_analysis.is_none());
    }
}

fn pilot_lot(sample: &str, kg: f64) -> Lot {
    let entry = c::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == sample)
        .unwrap();
    Lot::coal(&entry.analysis(), kg, &els()).unwrap()
}

#[test]
fn pilot_branch_reproduces_the_b510_tests() {
    let e = els();
    for entry in c::pilot().unwrap().entries.iter() {
        let Ok(lot) = Lot::coal(&entry.analysis(), 45.0, &e) else {
            // B510 No. 392: the printed analysis does not sum to 100 %.
            assert!(!entry.usable, "{}", entry.sample);
            continue;
        };
        let r = carbonize(&lot, &pilot_program(), &e);
        // No. 385: printed ash inconsistency (excluded in the data); No. 386:
        // its liquor, CO, CO2 and coke need more oxygen than the analysed
        // coal holds (largest residual about 4.05 sigma, limit 4).
        if !entry.usable || entry.sample == "usbm-b510-386" {
            assert!(matches!(r, Err(Error::Range(_))), "{}", entry.sample);
            continue;
        }
        let r = r.unwrap_or_else(|err| panic!("{}: {err}", entry.sample));
        let fit = r.fit.as_ref().unwrap();
        assert_eq!(fit.branch, Branch::Pilot900);
        let coke = r.coke.mass_kg(&e).unwrap() / 45.0 * 100.0;
        assert!(
            (coke - entry.yield_percent.coke).abs() < 0.04 * entry.yield_percent.coke,
            "{} coke {coke}",
            entry.sample
        );
        assert!(fit.loss_kg >= 0.0);
    }
}

#[test]
fn pilot_branch_refuses_other_programs_and_scales() {
    let e = els();
    let lot = pilot_lot("usbm-b510-390", 45.0);
    let mut p = pilot_program();
    p.hold_minutes = 30.0;
    assert!(matches!(carbonize(&lot, &p, &e), Err(Error::Range(_))));
    let small = pilot_lot("usbm-b510-390", 5.0);
    assert!(matches!(
        carbonize(&small, &pilot_program(), &e),
        Err(Error::Range(_))
    ));
    // A coal not tested in B510.
    let a = table().unwrap()[0].analysis("usbm-tp140");
    let other = Lot::coal(&a, 45.0, &e).unwrap();
    assert!(matches!(
        carbonize(&other, &pilot_program(), &e),
        Err(Error::Range(_))
    ));
}

#[test]
fn wood_branch_matches_the_usgs_chars() {
    let e = els();
    let data = c::wood_data().unwrap();
    for w in &data.woods {
        let lot = Lot::wood(&w.analysis(), 0.015, &e).unwrap();
        for row in data.chars.iter().filter(|r| r.wood == w.sample) {
            let r = carbonize(&lot, &wood_program(row.temperature_c + 273.15), &e).unwrap();
            let char_pct = r.coke.mass_kg(&e).unwrap() / 0.015 * 100.0;
            assert!((char_pct - row.yield_percent).abs() < 1e-9);
            assert_eq!(r.fit.as_ref().unwrap().branch, Branch::Wood);
        }
        // 450 C is not tabulated; 8 h is outside the one-hour rows.
        assert!(matches!(
            carbonize(&lot, &wood_program(723.15), &e),
            Err(Error::Range(_))
        ));
        let mut long = wood_program(573.15);
        long.hold_minutes = 480.0;
        assert!(matches!(carbonize(&lot, &long, &e), Err(Error::Range(_))));
    }
}

#[test]
fn allocation_solver_and_reference_values() {
    // min |x - (1, -1)|, x >= 0 -> (1, 0).
    let x = nnls(&[vec![1.0, 0.0], vec![0.0, 1.0]], &[1.0, -1.0]).unwrap();
    assert_eq!(x, vec![1.0, 0.0]);
    // IAPWS-IF97 saturation pressure at 373.15 K: 0.101418 MPa.
    let p = water_saturation_pressure_pa(373.15).unwrap();
    assert!((p - 101_418.0).abs() < 1.0);
}

/// Numbers for docs/process/MET1b-2.md (`--ignored --nocapture`).
#[test]
#[ignore]
fn report_numbers() {
    let e = els();
    for entry in c::pilot().unwrap().entries.iter().filter(|x| x.usable) {
        let lot = Lot::coal(&entry.analysis(), 45.0, &e).unwrap();
        let Ok(r) = carbonize(&lot, &pilot_program(), &e) else {
            println!("{} refused", entry.sample);
            continue;
        };
        let fit = r.fit.unwrap();
        let worst = fit
            .residuals
            .iter()
            .max_by(|a, b| a.normalized().abs().total_cmp(&b.normalized().abs()))
            .unwrap();
        println!(
            "{} max {:.2} ({}) air {:.3} mol/kg loss {:.4} kg/kg",
            entry.sample,
            fit.max_normalized_residual,
            worst.label,
            fit.air_mol / 45.0,
            fit.loss_kg / 45.0
        );
        for r in fit.residuals.iter().filter(|r| r.normalized().abs() > 1.5) {
            println!("    {} {:.2}", r.label, r.normalized());
        }
    }
    for row in &ri7561().unwrap().validation_rows {
        let lot = Lot::coal(&analysis_of(row), 0.05, &e).unwrap();
        match carbonize(&lot, &assay_program(), &e) {
            Ok(r) => println!(
                "assay {} max {:.2}",
                row.locator,
                r.fit.unwrap().max_normalized_residual
            ),
            Err(err) => println!("assay {} refused: {err}", row.locator),
        }
    }
}
