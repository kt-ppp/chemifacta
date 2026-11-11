//! CH1a: roasting / lead-chamber chemistry (core).
use chemifacta_core::{
    ammonia_recovery::ContactorDesign,
    high_temperature::HighTemperatureDatabase,
    mixture::Mixture,
    provenance::Classification,
    reaction::{Reaction, Term},
    species::{Phase, Species},
    sulfuric_acid::{
        BellJarConditions, BellJarObservation, ChamberConditions, GloverConditions,
        NitrousAbsorberConditions, Regime, RoasterConditions, SulfuricAcidModel,
    },
    units::{AmountOfSubstance, Temperature},
};

fn model() -> SulfuricAcidModel {
    SulfuricAcidModel::builtin().expect("builtin CH1a model")
}

fn mixture(model: &SulfuricAcidModel, items: &[(&Species, f64)]) -> Mixture {
    let _ = model;
    let mut m = Mixture::new();
    for (s, n) in items {
        m.set_amount((*s).clone(), AmountOfSubstance(*n)).unwrap();
    }
    m
}

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * a.abs().max(b.abs()).max(1e-300)
}

/// Burner gas for 1 kg S/day with `nitre` kg NaNO3 per 100 kg S.
fn burner_gas(m: &SulfuricAcidModel, nitre_per_100: f64) -> (Mixture, f64) {
    let s = 1.0 / m.molar_mass_kg(&m.species.sulfur).unwrap() / 86_400.0;
    let n = nitre_per_100 / 100.0 / m.molar_mass_kg(&m.species.nitre).unwrap() / 86_400.0;
    let feed = mixture(m, &[(&m.species.sulfur, s), (&m.species.nitre, n)]);
    let acid = mixture(
        m,
        &[
            (&m.species.acid, n),
            (&m.species.water, m.water_for_mass_fraction(n, 0.78)),
        ],
    );
    let r = m
        .roast(&feed, &acid, &RoasterConditions::default_for(m))
        .unwrap();
    (r.gas, r.gas_temperature_k)
}

fn conversion(m: &SulfuricAcidModel, nitre: f64, c: ChamberConditions) -> f64 {
    let (gas, t) = burner_gas(m, nitre);
    let r = m.chamber(&gas, t, &Mixture::new(), &c).unwrap();
    1.0 - r.so2_out_mol / r.so2_in_mol
}

#[test]
fn iupac_rate_constant_and_negative_temperature_dependence() {
    let m = model();
    let k = m.data.no_oxidation.rate_constant(298.15).unwrap();
    // Expression vs. the preferred 298 K value 2.0e-38 (+-0.1 in log k).
    assert!(close(k.k_cm6_per_molecule2_s, 2.0e-38, 0.03));
    // cm6 molecule-2 s-1 -> m6 mol-2 s-1 with the exact SI Avogadro constant.
    assert!(close(
        k.k_m6_per_mol2_s,
        k.k_cm6_per_molecule2_s * 6.022_140_76e23_f64.powi(2) * 1e-12,
        1e-14
    ));
    let cold = m.data.no_oxidation.rate_constant(280.0).unwrap();
    let warm = m.data.no_oxidation.rate_constant(350.0).unwrap();
    assert!(cold.k_m6_per_mol2_s > k.k_m6_per_mol2_s && k.k_m6_per_mol2_s > warm.k_m6_per_mol2_s);
    assert!(m.data.no_oxidation.rate_constant(269.0).is_err());
    assert!(m.data.no_oxidation.rate_constant(601.0).is_err());
}

#[test]
fn solution_enthalpy_reproduces_nbs_rows_and_limits() {
    let m = model();
    let h = &m.data.solution_enthalpy;
    for p in &h.points {
        assert_eq!(
            h.per_mol_acid(p.water_per_acid).unwrap(),
            p.solution_enthalpy_j_per_mol
        );
    }
    assert_eq!(h.per_mol_acid(0.0).unwrap(), 0.0);
    assert_eq!(h.mixture_j(1.0, 0.0).unwrap(), 0.0);
    assert!(h.per_mol_acid(1e12).unwrap() > -95_281.0 - 1e-6);
    assert!(close(h.per_mol_acid(1e12).unwrap(), -95_281.0, 1e-4));
    // Dilution is always exothermic and the integral heat is monotone.
    let mut last = 0.0;
    for n in [0.5, 1.0, 1.7, 3.0, 10.0, 100.0, 1e4, 1e7] {
        let v = h.per_mol_acid(n).unwrap();
        assert!(v < last, "{n}");
        last = v;
    }
    // Linearity in extent: 2x acid and water -> 2x heat.
    assert!(close(
        h.mixture_j(2.0, 6.0).unwrap(),
        2.0 * h.mixture_j(1.0, 3.0).unwrap(),
        1e-15
    ));
}

#[test]
fn thermo_supplement_is_additive_and_flags_estimates() {
    let builtin = HighTemperatureDatabase::builtin().unwrap();
    let extended = HighTemperatureDatabase::sulfuric_acid().unwrap();
    // CH1a: 13 species; CH1a.1 adds N2O(g) for the empirical chamber loss.
    assert_eq!(extended.iter().count(), builtin.iter().count() + 14);
    for entry in builtin.iter() {
        assert_eq!(extended.get(&entry.reference.species).unwrap(), entry);
    }
    let m = model();
    let nitrosyl = m
        .thermal
        .state(&m.species.nitrosyl, Temperature(298.15))
        .unwrap();
    assert_eq!(nitrosyl.classification, Classification::Estimated);
    assert!(
        m.thermal
            .state(&m.species.nitrosyl, Temperature(300.0))
            .is_err()
    );
    // A supplement may not redefine an existing species.
    let duplicate = include_str!("../../../../data/ch1a-thermo.toml");
    assert!(extended.extended(duplicate).is_err());
    // 2 NO + O2 -> 2 NO2 at 298.15 K agrees with the NBS Gibbs energies
    // (2 x 51.31 - 2 x 86.55 kJ/mol) within the table rounding.
    let r = Reaction::new(
        vec![
            Term::new(m.species.no.clone(), 2),
            Term::new(m.species.o2.clone(), 1),
        ],
        vec![Term::new(m.species.no2.clone(), 2)],
    )
    .unwrap();
    let g = m.thermal.reaction(&r, Temperature(298.15)).unwrap();
    assert!(
        (g.delta_g_j_per_mol - (-70_480.0)).abs() < 100.0,
        "{}",
        g.delta_g_j_per_mol
    );
    // Sulfur combustion is exothermic with the expected NBS enthalpy.
    let burn = Reaction::new(
        vec![
            Term::new(m.species.sulfur.clone(), 1),
            Term::new(m.species.o2.clone(), 1),
        ],
        vec![Term::new(m.species.so2.clone(), 1)],
    )
    .unwrap();
    let h = m.thermal.reaction(&burn, Temperature(298.15)).unwrap();
    assert_eq!(h.delta_h_j_per_mol, -296_830.0);
}

#[test]
fn roaster_conserves_and_burns_sulfur_and_pyrite() {
    let m = model();
    let feed = mixture(&m, &[(&m.species.pyrite, 1.0), (&m.species.nitre, 0.05)]);
    let acid = mixture(&m, &[(&m.species.acid, 0.05), (&m.species.water, 0.08)]);
    let c = RoasterConditions::default_for(&m);
    let r = m.roast(&feed, &acid, &c).unwrap();
    assert!(close(
        r.sulfur_burnt_mol,
        2.0 * (1.0 - c.unburnt_pyrite_fraction),
        1e-12
    ));
    assert!(close(
        r.residue.amount(&m.species.hematite).0,
        0.5 * 0.98,
        1e-12
    ));
    assert!(close(
        r.residue.amount(&m.species.nitre_cake).0,
        0.05,
        1e-12
    ));
    assert!(r.gas.amount(&m.species.hno3_gas).0 == 0.0);
    assert!(r.gas.amount(&m.species.no).0 + r.gas.amount(&m.species.no2).0 > 0.0);
    assert!(r.energy_residual_j.abs() < 1e-9 * r.inlet_enthalpy_j.abs());
    assert!(r.heat_rejected_j > 0.0);
    let t_ad = r.adiabatic_gas_temperature_k.unwrap();
    assert!(t_ad > c.gas_temperature_k && t_ad < 2500.0, "{t_ad}");
    // Below theoretical air some sulfur stays unburnt.
    let short = m
        .roast(
            &mixture(&m, &[(&m.species.sulfur, 1.0)]),
            &Mixture::new(),
            &RoasterConditions {
                air_ratio: 0.5,
                ..c
            },
        )
        .unwrap();
    assert!(close(short.residue.amount(&m.species.sulfur).0, 0.5, 1e-12));
    // The burner gas cannot be hotter than the flame allows.
    assert!(
        m.roast(
            &mixture(&m, &[(&m.species.sulfur, 1.0)]),
            &Mixture::new(),
            &RoasterConditions {
                air_ratio: 6.0,
                gas_temperature_k: 1150.0,
                ..c
            },
        )
        .is_err()
    );
}

#[test]
fn without_nitre_no_sulfuric_acid_with_nitre_acid() {
    let m = model();
    let c = ChamberConditions {
        volume_m3: 1.0,
        ..ChamberConditions::default()
    };
    let none = conversion(&m, 0.0, c);
    assert_eq!(none, 0.0);
    let some = conversion(&m, 8.0, c);
    assert!(some > 0.99, "{some}");
}

#[test]
fn chamber_conversion_is_monotone_in_temperature_nitre_and_volume() {
    let m = model();
    let base = ChamberConditions {
        volume_m3: 0.15,
        ..ChamberConditions::default()
    };
    let x = conversion(&m, 6.0, base);
    assert!(x > 0.05 && x < 0.95, "{x}");
    let colder = conversion(
        &m,
        6.0,
        ChamberConditions {
            temperature_k: 303.15,
            ..base
        },
    );
    let hotter = conversion(
        &m,
        6.0,
        ChamberConditions {
            temperature_k: 343.15,
            ..base
        },
    );
    assert!(colder > x && x > hotter, "{colder} {x} {hotter}");
    assert!(conversion(&m, 9.0, base) > x);
    assert!(conversion(&m, 3.0, base) < x);
    let bigger = conversion(
        &m,
        6.0,
        ChamberConditions {
            volume_m3: 0.3,
            ..base
        },
    );
    assert!(bigger > x);
}

#[test]
fn chamber_integration_converges_with_step_count() {
    let m = model();
    let base = ChamberConditions {
        volume_m3: 0.15,
        ..ChamberConditions::default()
    };
    let at = |steps| conversion(&m, 6.0, ChamberConditions { steps, ..base });
    let (a, b, c, d) = (at(250), at(500), at(1000), at(4000));
    assert!((c - d).abs() < 1e-6, "{c} {d}");
    // Successive refinements shrink the difference.
    assert!((b - c).abs() <= (a - b).abs() + 1e-15);
    // Default steps are converged to better than 1e-6 here.
    assert!((conversion(&m, 6.0, base) - d).abs() < 1e-6);
}

#[test]
fn chamber_conserves_energy_and_scales_with_flow_and_volume() {
    let m = model();
    let (gas, t) = burner_gas(&m, 6.0);
    let c = ChamberConditions {
        volume_m3: 0.2,
        ..ChamberConditions::default()
    };
    let r = m.chamber(&gas, t, &Mixture::new(), &c).unwrap();
    assert!(r.energy_residual_j.abs() < 1e-9 * r.inlet_enthalpy_j.abs());
    assert!(r.heat_rejected_j > 0.0 && r.steam_heat_j > 0.0);
    let mut big = Mixture::new();
    for (s, n) in gas.amounts() {
        big.set_amount(s.clone(), AmountOfSubstance(n.0 * 10.0))
            .unwrap();
    }
    let r10 = m
        .chamber(
            &big,
            t,
            &Mixture::new(),
            &ChamberConditions {
                volume_m3: 2.0,
                ..c
            },
        )
        .unwrap();
    assert!(close(r10.so2_out_mol, 10.0 * r.so2_out_mol, 1e-9));
    assert!(close(r10.residence_time_s, r.residence_time_s, 1e-12));
    // Determinism: identical inputs give bit-identical results.
    assert_eq!(m.chamber(&gas, t, &Mixture::new(), &c).unwrap(), r);
}

#[test]
fn chamber_without_enough_water_forms_crystals() {
    let m = model();
    let (gas, t) = burner_gas(&m, 8.0);
    let wet = ChamberConditions {
        volume_m3: 1.0,
        ..ChamberConditions::default()
    };
    let ok = m.chamber(&gas, t, &Mixture::new(), &wet).unwrap();
    assert_eq!(ok.nitrosyl_formed_mol, 0.0);
    let w = ok.acid_mass_fraction.unwrap();
    assert!(w > 0.6 && w < 0.7, "{w}");
    let dry = m
        .chamber(
            &gas,
            t,
            &Mixture::new(),
            &ChamberConditions {
                steam_ratio: 1.5,
                ..wet
            },
        )
        .unwrap();
    assert!(dry.nitrosyl_formed_mol > 0.0);
    assert!(dry.regimes.contains(&Regime::Crystallising));
    assert!(dry.so2_out_mol > ok.so2_out_mol);
    let none = m
        .chamber(
            &gas,
            t,
            &Mixture::new(),
            &ChamberConditions {
                steam_ratio: 0.0,
                ..wet
            },
        )
        .unwrap();
    // Only the water already in the burner gas (nitre pot) is available.
    assert!(none.acid_formed_mol <= gas.amount(&m.species.steam).0 * (1.0 + 1e-12));
    assert!(none.acid_formed_mol < 0.1 * ok.acid_formed_mol);
}

#[test]
fn glover_denitrates_and_concentrates_within_heat() {
    let m = model();
    let (gas, t) = burner_gas(&m, 4.0);
    let so2 = gas.amount(&m.species.so2).0;
    let acid = 0.3 * so2;
    let feed = mixture(
        &m,
        &[
            (&m.species.acid, acid),
            (&m.species.water, m.water_for_mass_fraction(acid, 0.65)),
            (&m.species.nitrosyl, 0.01 * so2),
        ],
    );
    let c = GloverConditions::default_for(&m);
    let r = m.glover(&gas, t, &feed, &c).unwrap();
    assert_eq!(r.acid.amount(&m.species.nitrosyl).0, 0.0);
    assert!(r.so2_converted_mol > 0.0);
    // CH1a.1: the reachable strength is the water vapour-pressure balance
    // between the hot exit acid and the entering gas (Gmitro & Vermeulen
    // 1963), no longer the estimated 0.78 cap.
    assert!(!r.heat_limited);
    assert!(r.vapour_limited);
    let w = r.acid_mass_fraction.unwrap();
    let total: f64 = gas.amounts().values().map(|n| n.0).sum();
    let p_in = gas.amount(&m.species.steam).0 / total * 101_325.0;
    let p_eq = m
        .data
        .water_vapour_pressure
        .pressure_pa(w, r.acid_exit_temperature_k)
        .unwrap();
    assert!(close(p_eq, p_in, 1e-6), "{p_eq} vs {p_in}");
    // Wetter inlet gas -> weaker reachable acid.
    let mut wet_gas = gas.clone();
    let steam = wet_gas.amount(&m.species.steam).0;
    wet_gas
        .set_amount(
            m.species.steam.clone(),
            AmountOfSubstance(steam + 0.3 * so2),
        )
        .unwrap();
    let wet = m.glover(&wet_gas, t, &feed, &c).unwrap();
    assert!(wet.acid_mass_fraction.unwrap() < w);
    assert!(r.energy_residual_j.abs() < 1e-9 * r.inlet_enthalpy_j.abs());
    // Much more acid than the hot gas can concentrate: heat-limited.
    let heavy = mixture(
        &m,
        &[
            (&m.species.acid, 3.0 * so2),
            (&m.species.water, m.water_for_mass_fraction(3.0 * so2, 0.65)),
        ],
    );
    let h = m.glover(&gas, t, &heavy, &c).unwrap();
    assert!(h.heat_limited);
    assert!(!h.vapour_limited);
    assert!(h.acid_mass_fraction.unwrap() < w);
    // Outside the data's temperature range the declared estimate is the cap.
    let vp = &m.data.water_vapour_pressure;
    assert!(vp.pressure_pa(0.78, vp.max_k + 1.0).is_none());
    assert!(vp.pressure_pa(0.30, 350.0).is_none());
}

#[test]
fn absorber_needs_strong_acid_and_more_packing_recovers_more() {
    let m = model();
    let gas = mixture(
        &m,
        &[
            (&m.species.no, 0.01),
            (&m.species.no2, 0.02),
            (&m.species.o2, 0.1),
            (&m.species.n2, 1.0),
        ],
    );
    let strong = mixture(
        &m,
        &[
            (&m.species.acid, 1.0),
            (&m.species.water, m.water_for_mass_fraction(1.0, 0.78)),
        ],
    );
    let weak = mixture(
        &m,
        &[
            (&m.species.acid, 1.0),
            (&m.species.water, m.water_for_mass_fraction(1.0, 0.6)),
        ],
    );
    let at = |h: f64, acid: &Mixture| {
        m.absorb_nitrous(
            &gas,
            323.15,
            acid,
            &NitrousAbsorberConditions {
                contactor: ContactorDesign::Packed { height_m: h },
                ..Default::default()
            },
        )
        .unwrap()
    };
    let low = at(2.0, &strong);
    let high = at(8.0, &strong);
    assert!(high.recovery_fraction > low.recovery_fraction && low.recovery_fraction > 0.0);
    assert!(at(0.0, &strong).recovery_fraction == 0.0);
    let w = at(8.0, &weak);
    assert!(w.acid_too_weak && w.recovery_fraction == 0.0);
    assert!(high.vitriol.amount(&m.species.hno3_liquid).0 > 0.0);
    assert!(high.energy_residual_j.abs() < 1e-9 * high.inlet_enthalpy_j.abs());
    let trays = m
        .absorb_nitrous(
            &gas,
            323.15,
            &strong,
            &NitrousAbsorberConditions {
                contactor: ContactorDesign::BubbleCapTray,
                stages: 6,
                temperature_k: 298.15,
            },
        )
        .unwrap();
    assert!(trays.recovery_fraction > 0.0);
}

#[test]
fn aqueous_sulfurous_acid_constants_follow_the_database() {
    let m = model();
    let (pka1, pka2) = m.sulfurous_pka().unwrap();
    // Analytic llnl.dat forms vs their explicit log_k (9.0656-7.2054, 7.2054).
    assert!((pka1 - 1.8602).abs() < 0.03, "{pka1}");
    assert!((pka2 - 7.2054).abs() < 0.03, "{pka2}");
    let kh = m.so2_henry_mol_kg_atm(298.15).unwrap();
    assert!((kh.log10() - 0.17).abs() < 0.02);
    // Henry solubility falls with temperature.
    assert!(m.so2_henry_mol_kg_atm(330.0).unwrap() < kh);
    // Saturated BaSO4: m(Ba) ~ sqrt(Ksp) with Ksp = 10^-9.88 (M2).
    let mut sat = Mixture::new();
    sat.set_amount(m.species.water.clone(), AmountOfSubstance(55.5))
        .unwrap();
    sat.set_amount(m.species.barium_sulfate.clone(), AmountOfSubstance(0.001))
        .unwrap();
    let r = m.speciate(&sat, 0.0).unwrap();
    let ba = r.solution.amount(&m.species.ba_ion).0 / (55.5 * m.water_molar_kg());
    assert!(close(ba, 10f64.powf(-9.88 / 2.0), 0.02), "{ba}");
}

#[test]
fn bell_jar_sulfite_without_nitre_sulfate_with_nitre() {
    let m = model();
    let plain = m.bell_jar(&BellJarConditions::default()).unwrap();
    assert_eq!(plain.sulfur_to_sulfate_mol, 0.0);
    assert!(plain.observations.contains(&BellJarObservation::BlueFlame));
    assert!(
        !plain
            .observations
            .contains(&BellJarObservation::ReddishBrownGas)
    );
    let a = plain.analysis.as_ref().unwrap();
    assert!(a.ph < 3.0, "sulfurous acid is acidic: {}", a.ph);
    let t = m.barium_chloride_test(&a.solution, 0.005, 0.02).unwrap();
    assert!(t.precipitate_formed && t.dissolved_in_acid, "{t:?}");
    assert!(t.barium_sulfate_before_mol == 0.0);

    let nitre = m
        .bell_jar(&BellJarConditions {
            nitre_g: 0.2,
            ..BellJarConditions::default()
        })
        .unwrap();
    assert!(nitre.sulfur_to_sulfate_mol > 0.5 * nitre.sulfur_burnt_mol);
    assert!(
        nitre
            .observations
            .contains(&BellJarObservation::ReddishBrownGas)
    );
    assert!(
        nitre
            .observations
            .contains(&BellJarObservation::LiquidDropsOnGlass)
    );
    let t = m
        .barium_chloride_test(&nitre.analysis.as_ref().unwrap().solution, 0.005, 0.02)
        .unwrap();
    assert!(t.precipitate_formed && !t.dissolved_in_acid);
    assert!(t.barium_sulfate_after_mol > 0.0);
    assert!(nitre.energy_residual_j.abs() < 1e-9 * nitre.heat_released_j.abs().max(1.0));
    assert!(nitre.heat_released_j > plain.heat_released_j);
    // Bit-identical replay.
    assert_eq!(
        m.bell_jar(&BellJarConditions {
            nitre_g: 0.2,
            ..BellJarConditions::default()
        })
        .unwrap(),
        nitre
    );
}

#[test]
fn bell_jar_time_temperature_and_water_effects() {
    let m = model();
    let base = BellJarConditions {
        nitre_g: 0.05,
        minutes: 5.0,
        ..BellJarConditions::default()
    };
    let x = m.bell_jar(&base).unwrap().sulfur_to_sulfate_mol;
    let longer = m
        .bell_jar(&BellJarConditions {
            minutes: 20.0,
            ..base
        })
        .unwrap()
        .sulfur_to_sulfate_mol;
    let colder = m
        .bell_jar(&BellJarConditions {
            temperature_k: 278.15,
            ..base
        })
        .unwrap()
        .sulfur_to_sulfate_mol;
    assert!(longer > x && colder > x, "{x} {longer} {colder}");
    // A few drops of water: strong acid holds the nitrous gas as crystals.
    let dry = m
        .bell_jar(&BellJarConditions {
            water_ml: 0.3,
            minutes: 60.0,
            nitre_g: 0.2,
            ..base
        })
        .unwrap();
    assert!(
        dry.observations
            .contains(&BellJarObservation::WhiteCrystalsOnGlass)
    );
    // Research state does not exist as an input: the same conditions always
    // give the same chemistry.
    assert_eq!(m.bell_jar(&base).unwrap().sulfur_to_sulfate_mol, x);
}

#[test]
fn units_reject_unsupported_inputs() {
    let m = model();
    let (gas, t) = burner_gas(&m, 4.0);
    assert!(
        m.chamber(
            &gas,
            t,
            &Mixture::new(),
            &ChamberConditions {
                temperature_k: 380.0,
                ..Default::default()
            }
        )
        .is_err()
    );
    assert!(
        m.chamber(
            &gas,
            t,
            &Mixture::new(),
            &ChamberConditions {
                steps: 0,
                ..Default::default()
            }
        )
        .is_err()
    );
    let bad = mixture(&m, &[(&m.species.hematite, 1.0)]);
    assert!(
        m.roast(&bad, &Mixture::new(), &RoasterConditions::default_for(&m))
            .is_err()
    );
    assert!(
        m.bell_jar(&BellJarConditions {
            water_ml: 6000.0,
            ..Default::default()
        })
        .is_err()
    );
    let _ = Phase::Gas;
}

#[test]
fn water_vapour_pressure_reproduces_gmitro_vermeulen_tables() {
    let m = model();
    let vp = &m.data.water_vapour_pressure;
    let mm = 101_325.0 / 760.0;
    // Table A-I printed values (mm Hg): 84 % at 25/50/100 C, 86 % at 25/100 C.
    for (w, c, printed) in [
        (0.84, 25.0, 0.3952e-1),
        (0.84, 50.0, 0.2840),
        (0.84, 100.0, 6.327),
        (0.86, 25.0, 0.2088e-1),
        (0.86, 100.0, 3.976),
    ] {
        let p = vp.pressure_pa(w, c + 273.15).unwrap() / mm;
        assert!(close(p, printed, 2e-3), "{w} {c}: {p} vs {printed}");
    }
    // Monotone: stronger acid has a lower water pressure; hotter is higher.
    let mut last = f64::INFINITY;
    for i in 0..=55 {
        let w = 0.40 + 0.01 * f64::from(i);
        let p = vp.pressure_pa(w, 398.15).unwrap();
        assert!(p < last);
        last = p;
        assert!(vp.pressure_pa(w, 333.15).unwrap() < p);
        let back = vp.mass_fraction_at(p, 398.15).unwrap();
        assert!((back - w).abs() < 1e-9);
    }
    // No extrapolation outside 40-95 % or 273.15-573.15 K.
    assert!(vp.pressure_pa(0.39, 350.0).is_none());
    assert!(vp.pressure_pa(0.96, 350.0).is_none());
    assert!(vp.pressure_pa(0.70, 600.0).is_none());
}

#[test]
fn chamber_reduces_a_little_nitric_oxide_to_nitrous_oxide() {
    let m = model();
    let s = m.data.nitrous_oxide.per_so2_oxidised();
    // Inglis 0.002 % x Lunge's exit gas per mol SO2 ((8144.9-699.4-349.7)/699.4).
    assert!(close(s, 2.0e-5 * (8144.9 - 699.4 - 349.7) / 699.4, 1e-12));
    let (gas, t) = burner_gas(&m, 6.0);
    let r = m
        .chamber(&gas, t, &Mixture::new(), &ChamberConditions::default())
        .unwrap();
    let oxidised = r.so2_in_mol - r.so2_out_mol;
    assert!(close(r.n2o_formed_mol, s * oxidised, 1e-12));
    assert!(close(
        r.gas.amount(&m.species.n2o).0,
        r.n2o_formed_mol,
        1e-12
    ));
    // Elements and energy still close (checked inside); energy residual ~0.
    assert!(r.energy_residual_j.abs() < 1e-9 * r.inlet_enthalpy_j.abs());
    // No SO2 oxidised (no nitre): no N2O.
    let (dry, t0) = burner_gas(&m, 0.0);
    let z = m
        .chamber(&dry, t0, &Mixture::new(), &ChamberConditions::default())
        .unwrap();
    assert_eq!(z.n2o_formed_mol, 0.0);
    // The laboratory bell jar has no N2O term (industrial flue-gas basis).
    let b = m
        .bell_jar(&chemifacta_core::sulfuric_acid::BellJarConditions::default())
        .unwrap();
    assert_eq!(b.gas.amount(&m.species.n2o).0, 0.0);
}
