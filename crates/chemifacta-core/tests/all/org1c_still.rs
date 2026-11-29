//! ORG1c: the coal-tar cut aggregate and the ethanol-water bench still
//! (docs/core/ORG1c.md).

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::{Ledger, Permission},
    metallurgy::{
        carbonization as c,
        lot::{Component, Lot},
        retort::{self, RetortSettings},
    },
    organic::OrganicLot,
    organic_still::{
        DISTILLATE_CUT_MATERIAL, HOLDUP_MATERIAL, PITCH_MATERIAL, RESIDUE_MATERIAL, StillError,
        StillRun, VENT_MATERIAL, audit,
        binary::{
            self, BinaryStillSettings, ETHANOL_RECORD, Equilibrium, RefluxSettings, Spirit,
            StillKind,
        },
        data,
        tar::{self, COAL_TAR_RECORD, TarCharge, TarStillSettings},
        view::{self, AppearanceKind},
    },
};

const ATM: f64 = 101_325.0;

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn ledger() -> Ledger {
    Ledger::builtin().unwrap()
}

fn pilot_program() -> RetortSettings {
    RetortSettings {
        heating_rate_k_per_min: c::rate_for(1173.15, 120.0),
        final_temperature_k: 1173.15,
        hold_minutes: 360.0,
        pressure_pa: ATM,
    }
}

/// The tar vessel of the B510 900 C pilot test of `sample` (45 kg of coal).
fn pilot_tar(sample: &str) -> Result<Lot, chemifacta_core::metallurgy::Error> {
    let e = els();
    let entry = c::pilot()
        .unwrap()
        .entries
        .iter()
        .find(|x| x.sample == sample)
        .unwrap();
    let lot = Lot::coal(&entry.analysis(), 45.0, &e)?;
    Ok(retort::carbonize(&lot, &pilot_program(), &e)?.tar_and_loss)
}

fn usable_pilot_tars() -> Vec<(String, Lot)> {
    let tars: Vec<_> = c::pilot()
        .unwrap()
        .entries
        .iter()
        .filter(|x| x.usable)
        .filter_map(|x| pilot_tar(&x.sample).ok().map(|t| (x.sample.clone(), t)))
        .collect();
    assert!(tars.len() >= 13, "only {} pilot tars", tars.len());
    tars
}

fn charge_of(lot: &Lot, kg: f64) -> TarCharge {
    tar::take_tar(lot, kg, &els()).unwrap().0
}

fn tar_settings(cuts_c: &[f64]) -> TarStillSettings {
    TarStillSettings {
        still: StillKind::SimpleRetort,
        cut_temperatures_k: cuts_c.iter().map(|t| t + 273.15).collect(),
        pressure_pa: ATM,
    }
}

fn spirit(strength: f64, kg: f64) -> OrganicLot {
    binary::spirit_lot(
        "material.ethanol_water_mixture",
        "test",
        Spirit {
            ethanol_kg: strength * kg,
            water_kg: (1.0 - strength) * kg,
        },
        &ledger(),
        &els(),
    )
    .unwrap()
    .unwrap()
}

fn spirit_settings(still: StillKind, cuts_k: &[f64]) -> BinaryStillSettings {
    BinaryStillSettings {
        still,
        cut_temperatures_k: cuts_k.to_vec(),
        pressure_pa: ATM,
    }
}

fn spirit_of(lot: &OrganicLot) -> Spirit {
    binary::spirit_of(lot, &ledger(), &els()).unwrap()
}

fn spirit_or_zero(lot: Option<&OrganicLot>) -> Spirit {
    lot.map_or(
        Spirit {
            ethanol_kg: 0.0,
            water_kg: 0.0,
        },
        spirit_of,
    )
}

fn mass(lot: &OrganicLot) -> f64 {
    lot.mass_kg(&ledger(), &els()).unwrap()
}

fn mol_by_record(run: &StillRun) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for lot in run.lots() {
        for c in &lot.components {
            *out.entry(c.record.clone()).or_insert(0.0) += c.mol;
        }
    }
    out
}

fn record_kg(lot: &OrganicLot, record: &str) -> f64 {
    let mut one = lot.clone();
    one.unidentified.clear();
    one.components.retain(|c| c.record == record);
    mass(&one)
}

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * a.abs().max(b.abs()).max(1e-12)
}

// ------------------------------------------------------------ data

#[test]
fn data_files_agree_with_the_cleared_ledger_values() {
    let ledger = ledger();
    for id in [
        "rayleigh-1902",
        "lunge-1909",
        "gardner-1915",
        "smithsonian-1921",
        "smithsonian-1904",
    ] {
        let source = ledger.sources().find(|s| s.id == id).unwrap();
        assert_eq!(source.permission, Permission::Cleared, "{id}");
    }
    let ethanol = ledger.binding("org1", "ethanol").unwrap();
    assert_eq!(ethanol.id, ETHANOL_RECORD);
    assert!(ethanol.structure.as_ref().unwrap().graph.is_some());

    let values = |id: &str| ledger.property(id).unwrap().values.clone();
    let vle = data::vle().unwrap();
    let pairs: Vec<f64> = vle
        .equilibrium_points
        .iter()
        .flat_map(|p| [p.liquid, p.vapour])
        .collect();
    assert_eq!(values("org1c.ethanol_water.equilibrium_pairs"), pairs);
    let boiling: Vec<f64> = vle.boiling_points_c.iter().flatten().copied().collect();
    assert_eq!(values("org1c.ethanol_water.boiling_points"), boiling);
    assert_eq!(
        values("org1c.ethanol_water.azeotrope"),
        [vle.azeotrope_ethanol_mass_fraction]
    );

    let tar = data::tar().unwrap();
    let cuts: Vec<f64> = tar
        .reference_tar
        .cuts
        .iter()
        .flat_map(|c| [c.upper_k(), c.percent])
        .collect();
    let ledger_cuts = values("org1c.coal_tar.cut_percent");
    assert_eq!(cuts.len(), ledger_cuts.len());
    assert!(
        cuts.iter()
            .zip(&ledger_cuts)
            .all(|(a, b)| (a - b).abs() < 1e-9)
    );
    let r = &tar.reference_tar;
    assert_eq!(
        values("org1c.coal_tar.pitch_water_loss_percent"),
        [
            r.pitch_percent,
            r.water_percent,
            r.loss_percent_by_difference
        ]
    );
    for component in &tar.components {
        let name = component.record.strip_prefix("substance.").unwrap();
        assert_eq!(
            values(&format!("org1c.coal_tar.roscoe_1886_{name}")),
            [component.roscoe_pounds]
        );
    }
    let shares = |record: &str, cuts: &[&str]| -> Vec<f64> {
        let c = tar.components.iter().find(|c| c.record == record).unwrap();
        cuts.iter().map(|k| c.cut_shares[*k]).collect()
    };
    assert_eq!(
        values("org1c.coal_tar.germania_phenols_by_cut"),
        shares(
            "substance.phenol",
            &["light_oil", "middle_oil", "heavy_oil"]
        )
    );
    assert_eq!(
        values("org1c.coal_tar.germania_naphthalene_by_cut"),
        shares("substance.naphthalene", &["middle_oil", "heavy_oil"])
    );
    let gravity: Vec<f64> = data::density()
        .unwrap()
        .specific_gravity
        .iter()
        .enumerate()
        .flat_map(|(i, g)| [i as f64, *g])
        .collect();
    assert_eq!(values("org1e.ethanol_water.specific_gravity_15c"), gravity);
    let thermal = data::thermal().unwrap();
    let j = 4185.5;
    assert!(close(
        thermal.ethanol.cp_j_per_kg_k,
        values("org1c.ethanol.liquid_heat_capacity")[0] * j,
        1e-12
    ));
    assert!(close(
        thermal.ethanol.latent_j_per_kg,
        values("org1c.ethanol.heat_of_vaporization")[0] * j,
        1e-12
    ));
    let liquid = values("org1c.water.heat_of_liquid");
    assert!(close(
        thermal.water.cp_j_per_kg_k,
        (liquid[1] - liquid[0]) / 75.0 * j,
        1e-12
    ));
    assert!(close(
        thermal.water.latent_j_per_kg,
        values("org1c.water.heat_of_vaporization")[0] * j,
        1e-12
    ));
}

// ------------------------------------------------------ bench still

#[test]
fn the_still_reproduces_rayleigh_and_noyes_warfel() {
    let eq = Equilibrium::measured().unwrap();
    let vle = data::vle().unwrap();
    for p in vle.equilibrium_points.iter().filter(|p| p.used) {
        assert!(close(eq.vapour(p.liquid).unwrap(), p.vapour, 1e-12));
        assert!(close(
            eq.liquid_for_vapour(p.vapour).unwrap(),
            p.liquid,
            1e-12
        ));
    }
    // The untrusted May 25 point is not interpolated through.
    assert!(eq.vapour(0.9555).unwrap() > 0.9555);
    assert_eq!(eq.azeotrope(), 0.96);
    assert!(close(eq.vapour(0.96).unwrap(), 0.96, 1e-12));
    for [percent, celsius] in vle.boiling_points_c.iter().filter(|p| p[0] <= 96.0) {
        assert!(close(
            eq.bubble_k(percent / 100.0).unwrap(),
            celsius + 273.15,
            1e-12
        ));
    }
    // Pure water boils at 100 C; the head warms as the pot weakens.
    assert!(close(eq.bubble_k(0.0).unwrap(), 373.15, 1e-12));
    let mut previous = f64::INFINITY;
    for i in 0..=959 {
        let x = f64::from(i) * 0.001;
        for stages in [1.0, 3.0, 2.5] {
            if x > 0.0 {
                assert!(eq.head_vapour(x, stages).unwrap() > x);
            }
        }
        let t = eq.head_temperature_k(x, 1.0).unwrap();
        assert!(t <= previous + 1e-12, "x = {x}");
        previous = t;
    }
    assert!(matches!(eq.vapour(0.961), Err(StillError::Range(_))));
}

#[test]
fn gravity_and_strength_follow_the_table_both_ways() {
    let table = &data::density().unwrap().specific_gravity;
    for percent in 0..=100 {
        let w = f64::from(percent) / 100.0;
        let g = binary::specific_gravity(w).unwrap();
        assert!(close(g, table[percent as usize], 1e-15), "{percent}");
        let (back, _) = binary::strength_from_gravity(g).unwrap();
        assert!((back - w).abs() < 1e-12, "{percent}");
    }
    // Between whole per cents, and the slope of the interval.
    let (w, per_gravity) = binary::strength_from_gravity(0.97102).unwrap();
    assert!((w - 0.205).abs() < 1e-4, "{w}");
    assert!(close(per_gravity, 0.01 / (0.97164 - 0.97040), 1e-9));
    for beyond in [1.0001, 0.7942, f64::NAN] {
        assert!(matches!(
            binary::strength_from_gravity(beyond),
            Err(StillError::Range(_))
        ));
    }
}

#[test]
fn the_rayleigh_integrator_matches_the_linear_dilute_solution() {
    // Below the first measured point the equilibrium is the straight line
    // y = k x, so a plain retort gives W/W0 = (x/x0)^(1/(k-1)).
    let eq = Equilibrium::measured().unwrap();
    let first = &data::vle().unwrap().equilibrium_points[0];
    let k = first.vapour / first.liquid;
    let (x0, x1) = (0.019_f64, 0.006_f64);
    let t1 = eq.head_temperature_k(x1, 1.0).unwrap();
    let run = binary::distill(
        &spirit(x0, 1.0),
        &spirit_settings(StillKind::SimpleRetort, &[t1]),
        &ledger(),
        &els(),
    )
    .unwrap();
    let residue = spirit_of(run.residue.as_ref().unwrap());
    assert!(close(residue.strength(), x1, 1e-9));
    let expected = (x1 / x0).powf(1.0 / (k - 1.0));
    assert!(
        close(residue.mass_kg(), expected, 1e-9),
        "{} {expected}",
        residue.mass_kg()
    );
}

#[test]
fn spirit_runs_conserve_ethanol_water_and_energy_and_repeat_exactly() {
    let thermal = data::thermal().unwrap();
    for still in [StillKind::SimpleRetort, StillKind::FractionatingColumn] {
        for x0 in [0.0, 0.05, 0.2, 0.5, 0.75, 0.95] {
            let feed = spirit(x0, 1.0);
            let settings = spirit_settings(still, &[351.0, 355.0, 360.0, 366.0, 372.5]);
            let run = binary::distill(&feed, &settings, &ledger(), &els()).unwrap();
            audit(&feed, &run, &ledger(), &els()).unwrap();
            let mut total = Spirit {
                ethanol_kg: 0.0,
                water_kg: 0.0,
            };
            for lot in run.lots() {
                let s = spirit_of(lot);
                total.ethanol_kg += s.ethanol_kg;
                total.water_kg += s.water_kg;
            }
            let fed = spirit_of(&feed);
            assert!(close(total.ethanol_kg, fed.ethanol_kg, 1e-10), "{x0}");
            assert!(close(total.water_kg, fed.water_kg, 1e-10), "{x0}");
            // The burner gives at least the heat of vaporization of what
            // left the pot.
            let gone: Spirit = run
                .receivers
                .iter()
                .map(|r| spirit_or_zero(r.lot.as_ref()))
                .fold(
                    Spirit {
                        ethanol_kg: 0.0,
                        water_kg: 0.0,
                    },
                    |a, b| Spirit {
                        ethanol_kg: a.ethanol_kg + b.ethanol_kg,
                        water_kg: a.water_kg + b.water_kg,
                    },
                );
            let latent = gone.ethanol_kg * thermal.ethanol.latent_j_per_kg
                + gone.water_kg * thermal.water.latent_j_per_kg;
            assert!(run.energy.heat_in_j >= latent, "{x0}");
            assert!(run.energy.condenser_j >= latent, "{x0}");
            let again = binary::distill(&feed, &settings, &ledger(), &els()).unwrap();
            assert_eq!(format!("{run:?}"), format!("{again:?}"));
            if x0 == 0.0 {
                // Water boils above every boundary: nothing comes over.
                assert!(run.receivers.iter().all(|r| r.lot.is_none()));
                assert!(run.vent.is_none() && run.holdup.is_none());
            }
        }
    }
}

#[test]
fn a_column_gives_a_stronger_first_cut_and_later_cuts_weaken() {
    let feed = spirit(0.10, 1.0);
    let cuts = [358.0, 363.0, 368.0, 372.0];
    let first = |still| {
        let run =
            binary::distill(&feed, &spirit_settings(still, &cuts), &ledger(), &els()).unwrap();
        run.receivers
            .iter()
            .map(|r| r.lot.as_ref().map(|l| spirit_of(l).strength()))
            .collect::<Vec<_>>()
    };
    let retort = first(StillKind::SimpleRetort);
    let column = first(StillKind::FractionatingColumn);
    // 10 % wash boils at about 365 K in a plain retort: nothing before 363 K.
    assert!(retort[0].is_none() && retort[1].is_none());
    assert!(column[0].unwrap() > retort[2].unwrap());
    for strengths in [&retort, &column] {
        let some: Vec<f64> = strengths.iter().flatten().copied().collect();
        assert!(some.windows(2).all(|w| w[0] > w[1]), "{some:?}");
    }
}

#[test]
fn the_bench_still_refuses_what_its_data_do_not_cover() {
    let run = |lot: &OrganicLot, cuts: &[f64], pressure: f64| {
        let mut s = spirit_settings(StillKind::SimpleRetort, cuts);
        s.pressure_pa = pressure;
        binary::distill(lot, &s, &ledger(), &els())
    };
    let wash = spirit(0.2, 1.0);
    assert!(matches!(
        run(&wash, &[360.0], 80_000.0),
        Err(StillError::Range(_))
    ));
    assert!(matches!(
        run(&wash, &[344.0], ATM),
        Err(StillError::Range(_))
    ));
    assert!(matches!(
        run(&wash, &[373.15], ATM),
        Err(StillError::Range(_))
    ));
    assert!(matches!(
        run(&wash, &[365.0, 360.0], ATM),
        Err(StillError::Input(_))
    ));
    assert!(matches!(run(&wash, &[], ATM), Err(StillError::Input(_))));
    assert!(matches!(
        run(&spirit(0.97, 1.0), &[360.0], ATM),
        Err(StillError::Range(_))
    ));
    assert!(matches!(
        run(&spirit(0.2, 0.01), &[360.0], ATM),
        Err(StillError::Range(_))
    ));
    assert!(matches!(
        run(&spirit(0.2, 6.0), &[360.0], ATM),
        Err(StillError::Range(_))
    ));
    // A tar cut is not a spirit.
    let tar_run = tar::distill(
        &charge_of(&pilot_tar("usbm-b510-390").unwrap(), 1.0),
        &tar_settings(&[170.0]),
        &ledger(),
        &els(),
    )
    .unwrap();
    assert!(matches!(
        run(tar_run.receivers[0].lot.as_ref().unwrap(), &[360.0], ATM),
        Err(StillError::Range(_))
    ));
}

#[test]
fn a_total_reflux_sample_measures_the_stages_of_the_still() {
    for (still, x0) in [
        (StillKind::SimpleRetort, 0.10),
        (StillKind::FractionatingColumn, 0.05),
        (StillKind::FractionatingColumn, 0.02),
    ] {
        let feed = spirit(x0, 1.0);
        let settings = RefluxSettings {
            still,
            sample_kg: 0.005,
            reflux_s: 1800.0,
            pressure_pa: ATM,
        };
        let run = binary::reflux_sample(&feed, &settings, &ledger(), &els()).unwrap();
        let sample = spirit_of(&run.sample);
        assert!(close(sample.mass_kg(), 0.005, 1e-9));
        let n = binary::stages_from_strengths(x0, sample.strength()).unwrap();
        let truth = still.stages().unwrap();
        // The pot weakens a little while the sample is drawn.
        assert!((n - truth).abs() < 0.06 * truth, "{still:?} {x0}: {n}");
        assert!(n <= truth + 1e-9);
        assert!(run.energy.heat_in_j > 500.0 * 1800.0);
    }
    // Exact strengths give the exact number.
    let eq = Equilibrium::measured().unwrap();
    for n in [1.0, 2.4, 3.0, 7.5] {
        let y = eq.head_vapour(0.05, n).unwrap();
        assert!((binary::stages_from_strengths(0.05, y).unwrap() - n).abs() < 1e-9);
    }
    assert!(matches!(
        binary::stages_from_strengths(0.2, 0.2),
        Err(StillError::Range(_))
    ));
    // At or past the 96 % mixture: richer than any still.
    assert_eq!(
        binary::stages_from_strengths(0.2, 0.961),
        Err(StillError::Range(
            "richer than any still of the allowed stages"
        ))
    );
    assert!(matches!(
        binary::stages_from_strengths(0.001, 0.95),
        Err(StillError::Range(_))
    ));
    let feed = spirit(0.2, 1.0);
    let bad = |sample_kg, reflux_s| {
        binary::reflux_sample(
            &feed,
            &RefluxSettings {
                still: StillKind::SimpleRetort,
                sample_kg,
                reflux_s,
                pressure_pa: ATM,
            },
            &ledger(),
            &els(),
        )
    };
    assert!(matches!(bad(0.2, 1800.0), Err(StillError::Range(_))));
    assert!(matches!(bad(0.0, 1800.0), Err(StillError::Range(_))));
    assert!(matches!(bad(0.01, 60.0), Err(StillError::Range(_))));
}

// ---------------------------------------------------------- coal tar

#[test]
fn every_usable_pilot_tar_splits_into_cuts_with_its_elements_conserved() {
    let data = data::tar().unwrap();
    let holdup = data::settings().unwrap().tar.holdup_fraction;
    for (sample, lot) in usable_pilot_tars() {
        let tar_kg = tar::tar_mass_kg(&lot);
        let charge_kg = tar_kg.min(2.0);
        let (charge, rest) = tar::take_tar(&lot, charge_kg, &els()).unwrap();
        // The gas-side benzene and the pilot's unrecovered loss stay behind.
        let rest = rest.unwrap();
        assert!(close(
            rest.mass_kg(&els()).unwrap() + charge_kg,
            lot.mass_kg(&els()).unwrap(),
            1e-12
        ));
        assert!(rest.components.iter().any(
            |c| matches!(c, Component::Chemical { record, .. } if record == "substance.benzene")
        ));
        let run = tar::distill(
            &charge,
            &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
            &ledger(),
            &els(),
        )
        .unwrap_or_else(|e| panic!("{sample}: {e}"));
        let feed = charge.feed(&ledger(), &els()).unwrap();
        audit(&feed, &run, &ledger(), &els()).unwrap();
        for (receiver, cut) in run.receivers.iter().zip(&data.reference_tar.cuts) {
            let lot = receiver.lot.as_ref().unwrap();
            assert_eq!(lot.material, cut.record);
            let expected = data.dry_fraction(cut.percent) * charge_kg * (1.0 - holdup);
            assert!(close(mass(lot), expected, 1e-10), "{sample} {}", cut.id);
        }
        let residue = run.residue.as_ref().unwrap();
        assert_eq!(residue.material, PITCH_MATERIAL);
        assert!(close(
            mass(residue),
            data.dry_fraction(data.reference_tar.pitch_percent) * charge_kg,
            1e-10
        ));
        assert_eq!(run.vent.as_ref().unwrap().material, VENT_MATERIAL);
        assert_eq!(run.holdup.as_ref().unwrap().material, HOLDUP_MATERIAL);
        // The identified amounts are Roscoe's recovered yields.
        let identified = mol_by_record(&run);
        for component in &data.components {
            let kg: f64 = run.lots().map(|l| record_kg(l, &component.record)).sum();
            assert!(close(
                kg,
                data.recovered_fraction(component) * charge_kg,
                1e-10
            ));
            assert!(identified[&component.record] > 0.0);
        }
        // Each product has some unidentified remainder.
        for lot in run.lots() {
            assert!(lot.unidentified.iter().all(|u| !u.element_mol.is_empty()));
            assert!(!lot.unidentified.is_empty());
        }
        assert!(run.energy.heat_in_j > 0.0);
    }
}

#[test]
fn joined_cuts_and_early_stops_add_up_to_the_same_products() {
    let lot = pilot_tar("usbm-b510-390").unwrap();
    let charge = charge_of(&lot, 1.5);
    let all = tar::distill(
        &charge,
        &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
        &ledger(),
        &els(),
    )
    .unwrap();
    let one = tar::distill(&charge, &tar_settings(&[360.0]), &ledger(), &els()).unwrap();
    let joined = one.receivers[0].lot.as_ref().unwrap();
    assert_eq!(joined.material, DISTILLATE_CUT_MATERIAL);
    let sum: f64 = all
        .receivers
        .iter()
        .map(|r| mass(r.lot.as_ref().unwrap()))
        .sum();
    assert!(close(mass(joined), sum, 1e-10));
    assert!(close(
        mass(one.residue.as_ref().unwrap()),
        mass(all.residue.as_ref().unwrap()),
        1e-10
    ));
    // Stopping after the creosote leaves the anthracene in the still.
    let early = tar::distill(&charge, &tar_settings(&[230.0, 270.0]), &ledger(), &els()).unwrap();
    assert_eq!(
        early.receivers[0].lot.as_ref().unwrap().material,
        DISTILLATE_CUT_MATERIAL
    );
    assert_eq!(
        early.receivers[1].lot.as_ref().unwrap().material,
        "material.tar_heavy_oil"
    );
    let residue = early.residue.as_ref().unwrap();
    assert_eq!(residue.material, RESIDUE_MATERIAL);
    let anthracene = mol_by_record(&early)["substance.anthracene"];
    assert!(close(
        residue
            .components
            .iter()
            .filter(|c| c.record == "substance.anthracene")
            .map(|c| c.mol)
            .sum(),
        anthracene,
        1e-12
    ));
    assert!(early.energy.heat_in_j < all.energy.heat_in_j);
    assert!(mass(early.vent.as_ref().unwrap()) < mass(all.vent.as_ref().unwrap()));
    // Deterministic, bytes and all.
    let again = tar::distill(&charge, &tar_settings(&[230.0, 270.0]), &ledger(), &els()).unwrap();
    assert_eq!(format!("{early:?}"), format!("{again:?}"));
}

#[test]
fn the_tar_aggregate_refuses_other_tars_boundaries_and_charges() {
    let e = els();
    let lot = pilot_tar("usbm-b510-390").unwrap();
    let tar_kg = tar::tar_mass_kg(&lot);
    assert!(tar::take_tar(&lot, tar_kg * 1.01, &e).is_err());
    assert!(tar::take_tar(&lot, 0.0, &e).is_err());
    let charge = charge_of(&lot, 1.0);
    let run = |s: &TarStillSettings| tar::distill(&charge, s, &ledger(), &els());
    for cuts in [&[200.0][..], &[160.0], &[170.0, 300.0]] {
        assert!(
            matches!(run(&tar_settings(cuts)), Err(StillError::Range(_))),
            "{cuts:?}"
        );
    }
    assert!(matches!(
        run(&tar_settings(&[230.0, 170.0])),
        Err(StillError::Input(_))
    ));
    assert!(matches!(run(&tar_settings(&[])), Err(StillError::Input(_))));
    let mut vacuum = tar_settings(&[170.0]);
    vacuum.pressure_pa = 3000.0;
    assert!(matches!(run(&vacuum), Err(StillError::Range(_))));
    let small = charge_of(&lot, 0.01);
    assert!(matches!(
        tar::distill(&small, &tar_settings(&[170.0]), &ledger(), &els()),
        Err(StillError::Range(_))
    ));
    // The 500 C low-temperature tar and the vacuum tar of TP 140 are not
    // this tar.
    let entry = &retort::table().unwrap()[0];
    let coal = Lot::coal(&entry.analysis("usbm-tp140"), 0.001, &e).unwrap();
    let settings = RetortSettings {
        heating_rate_k_per_min: (entry.conditions.final_temperature_k - 298.15)
            / entry.conditions.heat_up_minutes,
        final_temperature_k: entry.conditions.final_temperature_k,
        hold_minutes: 0.0,
        pressure_pa: entry.conditions.pressure_pa_max,
    };
    let vacuum_tar = retort::carbonize(&coal, &settings, &e)
        .unwrap()
        .tar_and_loss;
    assert!(matches!(
        tar::take_tar(&vacuum_tar, 0.0001, &e),
        Err(StillError::Range(_))
    ));
    // A tar far too poor in hydrogen cannot hold the identified components.
    let odd = Lot::new(
        COAL_TAR_RECORD,
        "test",
        vec![Component::Matrix {
            record: COAL_TAR_RECORD.into(),
            mass_kg: 1.0,
            mass_fractions: [("C".to_owned(), 0.999), ("H".to_owned(), 0.001)]
                .into_iter()
                .collect(),
        }],
    );
    assert!(matches!(
        tar::distill(
            &charge_of(&odd, 1.0),
            &tar_settings(&[360.0]),
            &ledger(),
            &els()
        ),
        Err(StillError::Range(_))
    ));
}

// ------------------------------------------------------- what is seen

#[test]
fn what_is_seen_follows_the_cuts_without_composition() {
    let lot = pilot_tar("usbm-b510-390").unwrap();
    assert_eq!(
        view::view_tar_source(&lot).unwrap().appearance,
        AppearanceKind::BlackTar
    );
    let run = tar::distill(
        &charge_of(&lot, 1.0),
        &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
        &ledger(),
        &els(),
    )
    .unwrap();
    let seen: Vec<_> = run
        .receivers
        .iter()
        .map(|r| view::view_lot(r.lot.as_ref().unwrap(), &ledger(), &els()).unwrap())
        .collect();
    assert_eq!(seen[0].appearance, AppearanceKind::TarOil);
    assert_eq!(seen[0].floats_on_water, Some(true));
    assert!(!seen[0].crystals_on_cooling);
    for s in &seen[1..] {
        assert_eq!(s.floats_on_water, Some(false));
        assert!(s.crystals_on_cooling);
    }
    assert_eq!(seen[3].appearance, AppearanceKind::GreenOil);
    let pitch = view::view_lot(run.residue.as_ref().unwrap(), &ledger(), &els()).unwrap();
    assert_eq!(pitch.appearance, AppearanceKind::BlackPitch);
    assert!(!format!("{seen:?}").contains("substance"));
    let clear = view::view_lot(&spirit(0.5, 0.2), &ledger(), &els()).unwrap();
    assert_eq!(clear.appearance, AppearanceKind::ClearLiquid);
}

// ------------------------------------------------------- save and load

#[test]
fn organic_lots_survive_saving_and_old_headers() {
    let run = tar::distill(
        &charge_of(&pilot_tar("usbm-b510-390").unwrap(), 1.0),
        &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
        &ledger(),
        &els(),
    )
    .unwrap();
    for lot in run.lots() {
        let text = lot.save_toml().unwrap();
        let back = OrganicLot::load_toml(&text, &ledger(), &els()).unwrap();
        assert_eq!(&back, lot);
        // A save made before ORG1c's ledger pack: only the content hash
        // differs, and it is read and re-stamped.
        let old = text.replace("fnv1a64:", "fnv1a64:0");
        assert_eq!(
            &OrganicLot::load_toml(&old, &ledger(), &els()).unwrap(),
            lot
        );
    }
}

// ------------------------------------------------------------ history

/// The aggregate against other measured tars and works yields, without
/// fitting. Only the facts the sources themselves support are asserted.
#[test]
fn the_reference_cuts_lie_among_the_historical_tars() {
    let data = data::tar().unwrap();
    let ranges = &data.normal_tar_ranges;
    let r = &data.reference_tar;
    let within = |v: f64, range: [f64; 2]| v >= range[0] && v <= range[1];
    assert!(within(r.cuts[0].percent, ranges.light_oil));
    assert!(within(r.cuts[1].percent, ranges.middle_oil));
    assert!(within(r.cuts[2].percent, ranges.heavy_oil));
    assert!(within(r.cuts[3].percent, ranges.anthracene_oil));
    // Printed rows that do not add up are kept and noted.
    for t in &data.historical_tars {
        let sum = t.water
            + t.light_oil
            + t.middle_oil
            + t.heavy_oil
            + t.anthracene_oil
            + t.pitch
            + t.loss;
        assert!(
            (sum - 100.0).abs() < 1e-6 || !t.note.is_empty(),
            "{} adds to {sum}",
            t.id
        );
    }
    // Roscoe's anthracene lies with the works yields, below the anthracene in
    // the Germania crude (a lower bound of the content).
    let anthracene = data
        .components
        .iter()
        .find(|c| c.record == "substance.anthracene")
        .unwrap();
    let percent = 100.0 * data.recovered_fraction(anthracene);
    assert!((0.25..=0.35).contains(&percent), "{percent}");
    let germania = &data.historical_anthracene_in_crude[0];
    assert!(percent < germania.crude_percent_of_tar * germania.pure_percent_of_crude / 100.0);
}

#[test]
#[ignore = "report numbers for docs/core/ORG1c.md"]
fn report_numbers() {
    let ledger = ledger();
    let e = els();
    let data = data::tar().unwrap();
    println!("== dry fractions");
    for c in &data.reference_tar.cuts {
        println!("{} {:.3}", c.id, 100.0 * data.dry_fraction(c.percent));
    }
    println!(
        "pitch {:.3} loss {:.3}",
        100.0 * data.dry_fraction(data.reference_tar.pitch_percent),
        100.0 * data.dry_fraction(data.reference_tar.loss_percent_by_difference)
    );
    for c in &data.components {
        println!("{} {:.3} %", c.record, 100.0 * data.recovered_fraction(c));
    }
    println!("== pilot tars (2 kg, all cuts)");
    for (sample, lot) in usable_pilot_tars() {
        let charge = charge_of(&lot, tar::tar_mass_kg(&lot).min(2.0));
        let f = &charge.mass_fractions;
        let run = tar::distill(
            &charge,
            &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
            &ledger,
            &e,
        )
        .unwrap();
        println!(
            "{sample} tar {:.3} kg C {:.2} H {:.2} O {:.2} N {:.2} S {:.2} heat {:.0} kJ",
            tar::tar_mass_kg(&lot),
            100.0 * f.get("C").unwrap_or(&0.0),
            100.0 * f.get("H").unwrap_or(&0.0),
            100.0 * f.get("O").unwrap_or(&0.0),
            100.0 * f.get("N").unwrap_or(&0.0),
            100.0 * f.get("S").unwrap_or(&0.0),
            run.energy.heat_in_j / 1e3
        );
    }
    let run = tar::distill(
        &charge_of(&pilot_tar("usbm-b510-390").unwrap(), 1.5),
        &tar_settings(&[170.0, 230.0, 270.0, 360.0]),
        &ledger,
        &e,
    )
    .unwrap();
    println!("== b510-390, 1.5 kg: products (kg, components % of product)");
    for lot in run.lots() {
        let m = mass(lot);
        let parts: Vec<String> = lot
            .components
            .iter()
            .map(|c| format!("{} {:.2}", c.record, 100.0 * record_kg(lot, &c.record) / m))
            .collect();
        println!("{} {:.4} {}", lot.material, m, parts.join(", "));
    }
    println!("energy {:?}", run.energy);
    println!(
        "run seconds {:.0}",
        chemifacta_core::organic_still::run_seconds(&run).unwrap()
    );

    println!("== still");
    let eq = Equilibrium::measured().unwrap();
    for x in [0.0197, 0.05, 0.1, 0.2, 0.4, 0.6, 0.75, 0.9] {
        println!(
            "x {x} y1 {:.4} y3 {:.4} T1 {:.2} T3 {:.2}",
            eq.head_vapour(x, 1.0).unwrap(),
            eq.head_vapour(x, 3.0).unwrap(),
            eq.head_temperature_k(x, 1.0).unwrap() - 273.15,
            eq.head_temperature_k(x, 3.0).unwrap() - 273.15
        );
    }
    println!("== Rayleigh spiral: stages needed for the top strengths");
    let s = &data::vle().unwrap().spiral_benchmark;
    for (x, y) in [
        (
            s.feed_ethanol_mass_fractions[0],
            s.weakest_top_mass_fraction,
        ),
        (
            s.feed_ethanol_mass_fractions[3],
            s.strongest_top_mass_fraction,
        ),
        (
            s.feed_ethanol_mass_fractions[3],
            s.weakest_top_mass_fraction,
        ),
        (
            s.feed_ethanol_mass_fractions[0],
            s.strongest_top_mass_fraction,
        ),
    ] {
        println!(
            "feed {x} top {y}: {:.2} stages",
            binary::stages_from_strengths(x, y).unwrap()
        );
    }
    println!(
        "dilute chord slope {:.2} vs Rayleigh's {}",
        eq.vapour(0.0197).unwrap() / 0.0197,
        data::vle().unwrap().dilute_mass_enrichment_slope
    );
    for still in [StillKind::SimpleRetort, StillKind::FractionatingColumn] {
        let feed = spirit(0.10, 1.0);
        let run = binary::distill(
            &feed,
            &spirit_settings(still, &[353.15, 358.15, 363.15, 368.15, 372.15]),
            &ledger,
            &e,
        )
        .unwrap();
        println!(
            "{still:?} 10 % 1 kg first drop {:.2} C",
            run.first_drop_k.unwrap() - 273.15
        );
        for r in &run.receivers {
            let s = spirit_or_zero(r.lot.as_ref());
            println!(
                "  to {:.2} C: {:.4} kg at {:.4}",
                r.upper_k - 273.15,
                s.mass_kg(),
                s.strength()
            );
        }
        let residue = spirit_of(run.residue.as_ref().unwrap());
        println!(
            "  residue {:.4} kg at {:.5}; heat {:.0} kJ condenser {:.0} kJ time {:.0} s",
            residue.mass_kg(),
            residue.strength(),
            run.energy.heat_in_j / 1e3,
            run.energy.condenser_j / 1e3,
            chemifacta_core::organic_still::run_seconds(&run).unwrap()
        );
    }
}
