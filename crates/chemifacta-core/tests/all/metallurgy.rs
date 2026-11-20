use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{
        Error,
        equilibrium::{element_totals, equilibrate},
        lot::{Component, Lot},
        reduction::{
            CrucibleCharge, Heating, calcite_decomposition_temperature, co2_to_co_ratio, fire,
        },
        retort::{RetortSettings, carbonize, table},
        thermo::{
            R, Reaction, Species, Thermochemistry, fictive_ferrous_oxide_reactions, reaction_set,
        },
    },
};

fn thermo() -> Thermochemistry {
    Thermochemistry::builtin().unwrap()
}

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn reaction(id: &str) -> Reaction {
    reaction_set().into_iter().find(|r| r.id == id).unwrap()
}

#[test]
fn printed_rows_transitions_and_ranges() {
    let t = thermo();
    // Printed rows are exact; between rows is an estimate.
    let fe = t.at(Species::Iron, 1000.0).unwrap();
    assert!(!fe.estimated);
    assert_eq!(fe.entropy_j_per_mol_k, 66.50);
    assert!(t.at(Species::Iron, 1050.0).unwrap().estimated);
    // Iron alpha -> gamma at 1185 K and gamma -> delta at 1667 K, each with
    // its own latent heat from the two printed rows (H(T)-H298 = T x column).
    let tr = t.transitions(Species::Iron);
    assert_eq!(tr.len(), 2);
    assert_eq!(tr[0].kelvin, 1185.0);
    assert_eq!(tr[0].to_record, "phase.iron_gamma");
    assert!((tr[0].latent_heat_j_per_mol - 1185.0 * (29.10 - 28.33)).abs() < 1e-6);
    assert!((tr[1].latent_heat_j_per_mol - 1667.0 * (31.60 - 31.09)).abs() < 1e-6);
    assert_eq!(
        t.at(Species::Iron, 1185.0).unwrap().phase_record,
        "phase.iron_gamma"
    );
    assert_eq!(
        t.low_side_at(Species::Iron, 1185.0).unwrap().phase_record,
        "substance.iron"
    );
    // Magnetite's magnetic transition is continuous; hematite's is not.
    let mag = t.transitions(Species::Magnetite);
    assert!(mag[0].latent_heat_j_per_mol.abs() < 1e-6);
    let hem = t.transitions(Species::Hematite);
    assert!((hem[0].latent_heat_j_per_mol - 950.0 * (97.54 - 96.89)).abs() < 1e-6);
    // Quartz endpoints at 844 K are computed estimates, not printed rows.
    let q = t.transitions(Species::Quartz);
    assert!(q[0].estimated && q[0].latent_heat_j_per_mol > 0.0);
    assert!(t.at(Species::Quartz, 844.0).unwrap().estimated);
    // Outside the printed rows nothing is returned.
    for (s, k) in [
        (Species::Iron, 1850.0),
        (Species::Calcite, 1250.0),
        (Species::Wustite, 1650.0),
        (Species::Quartz, 1750.0),
        (Species::Carbon, 290.0),
    ] {
        assert_eq!(
            t.at(s, k),
            Err(Error::Range("temperature outside the printed USGS rows"))
        );
    }
    assert!(t.at(Species::Iron, f64::NAN).is_err());
}

#[test]
fn corrected_lime_rows_and_kept_legacy_values() {
    let ledger = Ledger::builtin().unwrap();
    let t = thermo();
    let lime = t.at(Species::Lime, 300.0).unwrap();
    assert_eq!(lime.entropy_j_per_mol_k, 38.36);
    let lime = t.at(Species::Lime, 800.0).unwrap();
    assert!((lime.enthalpy_j_per_mol - (-635_100.0 + 800.0 * 30.91)).abs() < 1e-6);
    // The older evaluations stay in the ledger beside USGS; the model uses USGS.
    let hem = Thermochemistry::legacy_formation_enthalpy(&ledger, Species::Hematite);
    assert!(hem.iter().any(|(_, v)| *v == -824_200.0), "{hem:?}");
    assert_eq!(
        t.at(Species::Hematite, 298.15).unwrap().enthalpy_j_per_mol,
        -826_200.0
    );
}

#[test]
fn every_declared_reaction_balances_elements() {
    for r in reaction_set()
        .into_iter()
        .chain(fictive_ferrous_oxide_reactions())
    {
        for (e, v) in r.element_imbalance() {
            assert!(v.abs() < 1e-12, "{} {e} {v}", r.id);
        }
    }
}

#[test]
fn wustite_iron_boundary_comes_from_the_printed_thermochemistry() {
    let t = thermo();
    let step = reaction("wustite_to_iron_by_co");
    // Independent check against the printed formation Gibbs energies at
    // 1000 K (CO2 -395.9, CO -199.9, Fe0.947O -199.0 kJ/mol; 0.1 kJ rounding).
    let printed = (-395.9 + 199.9 + 199.0) * 1000.0;
    assert!((step.delta_g(&t, 1000.0).unwrap() - printed).abs() < 400.0);
    let mut last = f64::INFINITY;
    for k in [
        900.0, 1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1500.0, 1600.0,
    ] {
        // pCO2/pCO at the boundary falls with temperature (exothermic step):
        // hotter needs a more reducing gas to make iron.
        let ratio = co2_to_co_ratio(&t, &step, k).unwrap();
        assert!(ratio < last, "{k}");
        last = ratio;
    }
    let co_at_1000 = 1.0 / (1.0 + co2_to_co_ratio(&t, &step, 1000.0).unwrap());
    assert!((co_at_1000 - 1.0 / (1.0 + (-printed / (R * 1000.0)).exp())).abs() < 0.03);
    // Wustite is unstable below its eutectoid: 4 Fe0.947O = Fe3O4 + 0.788 Fe.
    let eutectoid = |k: f64| {
        t.at(Species::Magnetite, k).unwrap().gibbs_j_per_mol(k)
            + 0.788 * t.at(Species::Iron, k).unwrap().gibbs_j_per_mol(k)
            - 4.0 * t.at(Species::Wustite, k).unwrap().gibbs_j_per_mol(k)
    };
    assert!(eutectoid(800.0) < 0.0 && eutectoid(900.0) > 0.0);
    // The fictive stoichiometric FeO would be stable even at 600 K: this is
    // why the equilibrium does not use it as a phase.
    let fictive = |k: f64| {
        t.at(Species::Magnetite, k).unwrap().gibbs_j_per_mol(k)
            + t.at(Species::Iron, k).unwrap().gibbs_j_per_mol(k)
            - 4.0 * t.at(Species::FerrousOxide, k).unwrap().gibbs_j_per_mol(k)
    };
    assert!(fictive(600.0) > 0.0);
    // CO always takes hematite to magnetite (K >> 1).
    assert!(
        reaction("hematite_to_magnetite_by_co")
            .equilibrium_constant(&t, 900.0)
            .unwrap()
            > 1e3
    );
}

#[test]
fn limestone_decomposition_temperature() {
    let t = thermo();
    let one_bar = calcite_decomposition_temperature(&t, 100_000.0)
        .unwrap()
        .unwrap();
    // Printed 1200 K row gives K = exp(5.6 kJ/RT) ~ 1.75 > 1, 1100 K < 1.
    assert!((1100.0..1200.0).contains(&one_bar), "{one_bar}");
    let lean = calcite_decomposition_temperature(&t, 1_000.0)
        .unwrap()
        .unwrap();
    assert!(lean < one_bar - 100.0);
    // Outside the printed range there is no answer.
    assert_eq!(calcite_decomposition_temperature(&t, 1e7).unwrap(), None);
}

#[test]
fn pure_hematite_reduction_by_co_follows_the_equilibrium_direction() {
    let t = thermo();
    let charge = BTreeMap::from([(Species::Hematite, 1.0), (Species::CarbonMonoxide, 30.0)]);
    for k in [1100.0, 1300.0, 1500.0] {
        let e = equilibrate(&t, &charge, k, 100_000.0).unwrap();
        assert!((e.amount(Species::Iron) - 2.0).abs() < 1e-9, "{k}");
        // The gas left is on the iron side of the wustite/Fe boundary.
        let limit = co2_to_co_ratio(&t, &reaction("wustite_to_iron_by_co"), k).unwrap();
        assert!(e.amount(Species::CarbonDioxide) / e.amount(Species::CarbonMonoxide) <= limit);
        assert_eq!(element_totals(&charge), {
            let mut x = element_totals(&e.amounts_mol);
            x.values_mut().for_each(|v| *v = (*v * 1e9).round() / 1e9);
            x
        });
    }
    // Too little CO: the solids stop at the boundary (wustite), the gas sits on it.
    let lean = BTreeMap::from([(Species::Hematite, 1.0), (Species::CarbonMonoxide, 4.0)]);
    let e = equilibrate(&t, &lean, 1200.0, 100_000.0).unwrap();
    assert!(e.amount(Species::Wustite) > 0.0 && e.amount(Species::Iron) > 0.0);
    let k = co2_to_co_ratio(&t, &reaction("wustite_to_iron_by_co"), 1200.0).unwrap();
    let ratio = e.amount(Species::CarbonDioxide) / e.amount(Species::CarbonMonoxide);
    assert!((ratio / k - 1.0).abs() < 1e-6, "{ratio} {k}");
    // Deterministic to the bit.
    let again = equilibrate(&t, &lean, 1200.0, 100_000.0).unwrap();
    assert_eq!(format!("{e:?}"), format!("{again:?}"));
}

fn ore(fe2o3_mol: f64, sio2_mol: f64) -> Lot {
    Lot::new(
        "material.hematite_ore",
        "test-ore",
        vec![
            Component::Phase {
                species: Species::Hematite,
                mol: fe2o3_mol,
            },
            Component::Phase {
                species: Species::Quartz,
                mol: sio2_mol,
            },
        ],
    )
}

fn charcoal(mol: f64) -> Lot {
    Lot::new(
        "material.charcoal",
        "test-charcoal",
        vec![Component::Phase {
            species: Species::Carbon,
            mol,
        }],
    )
}

#[test]
fn crucible_in_charcoal_and_in_air() {
    let t = thermo();
    let els = elements();
    let packed = CrucibleCharge {
        charge: ore(0.05, 0.05),
        pack: Some(charcoal(1.0)),
        air_mol: 0.5,
        gas_mol: BTreeMap::new(),
        pressure_pa: 101_325.0,
    };
    let r = fire(
        &t,
        &packed,
        Heating::Isothermal {
            temperature_k: 1300.0,
        },
        &els,
    )
    .unwrap();
    assert!((r.product.phase_mol(Species::Iron) - 0.1).abs() < 1e-9);
    assert_eq!(r.product.phase_mol(Species::Hematite), 0.0);
    assert!(r.equilibrium_bound);
    assert!(r.residual_j.abs() < 1e-6);
    // Same elements in as out (charge + pack + air = product + pack + gas).
    let mut out = r.product.element_mol(&els).unwrap();
    for (e, v) in r.pack_residue.as_ref().unwrap().element_mol(&els).unwrap() {
        *out.entry(e).or_insert(0.0) += v;
    }
    for (e, v) in element_totals(&r.off_gas_mol) {
        *out.entry(e).or_insert(0.0) += v;
    }
    let mut input = packed.charge.element_mol(&els).unwrap();
    for (e, v) in packed.pack.as_ref().unwrap().element_mol(&els).unwrap() {
        *input.entry(e).or_insert(0.0) += v;
    }
    *input.entry("O".into()).or_insert(0.0) += 0.5 * 0.21 * 2.0;
    *input.entry("N".into()).or_insert(0.0) += 0.5 * 0.79 * 2.0;
    for (e, v) in &input {
        assert!((out[e] - v).abs() < 1e-9, "{e}");
    }
    // External heat = H(products at T) - H(inputs at 298.15 K).
    assert!((r.external_heat_j - (r.enthalpy_out_j - r.enthalpy_in_j)).abs() < 1e-9);
    // In air without carbon nothing reduces; magnetite is oxidised.
    let air = CrucibleCharge {
        charge: Lot::new(
            "material.crucible_product",
            "test",
            vec![Component::Phase {
                species: Species::Magnetite,
                mol: 0.01,
            }],
        ),
        pack: None,
        air_mol: 1.0,
        gas_mol: BTreeMap::new(),
        pressure_pa: 101_325.0,
    };
    let r = fire(
        &t,
        &air,
        Heating::Isothermal {
            temperature_k: 1100.0,
        },
        &els,
    )
    .unwrap();
    assert!((r.product.phase_mol(Species::Hematite) - 0.015).abs() < 1e-9);
    // Iron-oxygen above the printed wustite rows is refused, not guessed.
    assert!(matches!(
        fire(
            &t,
            &packed,
            Heating::Isothermal {
                temperature_k: 1650.0
            },
            &els
        ),
        Err(Error::Range(_))
    ));
    // Organic matter and wet charges are refused.
    let wet = CrucibleCharge {
        charge: Lot::new(
            "material.hematite_ore",
            "t",
            vec![Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: 0.1,
            }],
        ),
        ..air.clone()
    };
    assert!(matches!(
        fire(
            &t,
            &wet,
            Heating::Isothermal {
                temperature_k: 1100.0
            },
            &els
        ),
        Err(Error::Input(_))
    ));
}

#[test]
fn limestone_flux_calcines_and_fuel_fired_tests_solve_temperature() {
    let t = thermo();
    let els = elements();
    let charge = CrucibleCharge {
        charge: Lot::new(
            "material.crucible_product",
            "t",
            vec![Component::Phase {
                species: Species::Calcite,
                mol: 0.1,
            }],
        ),
        pack: None,
        air_mol: 0.2,
        gas_mol: BTreeMap::new(),
        pressure_pa: 101_325.0,
    };
    let cold = fire(
        &t,
        &charge,
        Heating::Isothermal {
            temperature_k: 900.0,
        },
        &els,
    )
    .unwrap();
    assert!(cold.product.phase_mol(Species::Lime) < 0.1);
    // Above the printed calcite range the lime side is certain at 1 atm.
    let hot = fire(
        &t,
        &charge,
        Heating::Isothermal {
            temperature_k: 1400.0,
        },
        &els,
    )
    .unwrap();
    assert!((hot.product.phase_mol(Species::Lime) - 0.1).abs() < 1e-12);
    assert!(hot.external_heat_j > 0.1 * 150_000.0);
    // Fuel-fired: carbon burnt with excess air and a quartz heat sink finds
    // the temperature where the enthalpy balance closes.
    let fuel = CrucibleCharge {
        charge: Lot::new(
            "material.crucible_product",
            "t",
            vec![
                Component::Phase {
                    species: Species::Carbon,
                    mol: 0.05,
                },
                Component::Phase {
                    species: Species::Quartz,
                    mol: 2.0,
                },
            ],
        ),
        pack: None,
        air_mol: 1.0,
        gas_mol: BTreeMap::new(),
        pressure_pa: 101_325.0,
    };
    let r = fire(
        &t,
        &fuel,
        Heating::FuelFired {
            external_heat_j: 0.0,
        },
        &els,
    )
    .unwrap();
    assert!(
        r.temperature_k > 400.0 && r.temperature_k < 1700.0,
        "{}",
        r.temperature_k
    );
    assert!(r.external_heat_j.abs() < 1e-3 * r.enthalpy_in_j.abs());
    // Without the heat sink the adiabatic temperature leaves the data range.
    let hot = CrucibleCharge {
        charge: charcoal(0.2),
        air_mol: 1.0,
        ..fuel
    };
    assert!(matches!(
        fire(
            &t,
            &hot,
            Heating::FuelFired {
                external_heat_j: 0.0
            },
            &els
        ),
        Err(Error::Range(_))
    ));
}

fn pittsburgh(mass_kg: f64) -> Lot {
    let entry = table()
        .unwrap()
        .iter()
        .find(|e| e.sample == "usbm-tp140-650")
        .unwrap();
    Lot::coal(&entry.analysis("usbm-tp140"), mass_kg, &elements()).unwrap()
}

fn tp140_program() -> RetortSettings {
    RetortSettings {
        heating_rate_k_per_min: (1323.15 - 298.15) / 60.0,
        final_temperature_k: 1323.15,
        hold_minutes: 0.0,
        pressure_pa: 3000.0,
    }
}

#[test]
fn carbonization_distributes_every_element_from_the_table() {
    let els = elements();
    let lot = pittsburgh(0.001);
    let r = carbonize(&lot, &tp140_program(), &els).unwrap();
    // Coke = residue of the source (100 - moisture - total volatile).
    let coke = r.coke.mass_kg(&els).unwrap();
    assert!((coke - (100.0 - 0.93 - 33.7) * 1e-5).abs() < 1e-12);
    // The printed water of decomposition is high (source p.12); it was
    // lowered to close oxygen, and tar and loss is heavier than printed.
    assert!(r.water_adjustment_kg > 0.0);
    assert!(r.tar_and_loss_kg.1 > r.tar_and_loss_kg.0);
    // The model's gas weight and the printed one agree within 10 %.
    assert!(
        (r.gas_kg.1 / r.gas_kg.0 - 1.0).abs() < 0.1,
        "{:?}",
        r.gas_kg
    );
    assert!(!r.heat_evaluated);
    assert!((r.program_seconds - 3600.0).abs() < 1e-6);
    // Every tabulated coal closes its balance.
    for entry in table().unwrap() {
        let lot = Lot::coal(&entry.analysis("usbm-tp140"), 0.0005, &els).unwrap();
        let r = carbonize(&lot, &tp140_program(), &els).unwrap();
        assert!(r.coke.mass_kg(&els).unwrap() > 0.0, "{}", entry.sample);
    }
    // Deterministic.
    assert_eq!(r, carbonize(&lot, &tp140_program(), &els).unwrap());
}

#[test]
fn carbonization_outside_the_table_has_no_result() {
    let els = elements();
    let lot = pittsburgh(0.001);
    for settings in [
        RetortSettings {
            final_temperature_k: 1100.0,
            ..tp140_program()
        },
        RetortSettings {
            heating_rate_k_per_min: 5.0,
            ..tp140_program()
        },
        RetortSettings {
            hold_minutes: 60.0,
            ..tp140_program()
        },
        RetortSettings {
            pressure_pa: 101_325.0,
            ..tp140_program()
        },
    ] {
        assert!(matches!(
            carbonize(&lot, &settings, &els),
            Err(Error::Range(_))
        ));
    }
    // A larger charge than the source scale.
    assert!(matches!(
        carbonize(&pittsburgh(0.1), &tp140_program(), &els),
        Err(Error::Range(_))
    ));
    // A coal that is not a tabulated sample.
    let mut other = table().unwrap()[0].analysis("x");
    other.carbon -= 0.01;
    other.oxygen += 0.01;
    let lot = Lot::coal(&other, 0.001, &els).unwrap();
    assert!(matches!(
        carbonize(&lot, &tp140_program(), &els),
        Err(Error::Range(_))
    ));
    // Wood has no table entry yet.
    let wood = Lot::new("material.wood", "w", vec![]);
    assert!(matches!(
        carbonize(&wood, &tp140_program(), &els),
        Err(Error::Range(_))
    ));
}

#[test]
fn coal_lot_keeps_moisture_organic_matter_and_ash_apart() {
    let els = elements();
    let lot = pittsburgh(1.0);
    assert!((lot.mass_kg(&els).unwrap() - 1.0).abs() < 1e-12);
    assert_eq!(lot.unresolved_kg()["material.coal_ash"], 0.0907);
    let e = lot.element_mol(&els).unwrap();
    assert!((e["C"] * 0.012011 - 0.7673).abs() < 1e-6);
    let (a, b) = lot.split(0.25).unwrap();
    assert!((a.mass_kg(&els).unwrap() - 0.25).abs() < 1e-12);
    assert!((b.mass_kg(&els).unwrap() - 0.75).abs() < 1e-12);
}

mod assay {
    use super::*;
    use chemifacta_core::metallurgy::assay::{Comp, Totals, digest, gravimetric_factor, model};

    fn digest_solution(fe2o3_mol: f64, fe3o4_mol: f64, hcl_mol: f64) -> Totals {
        let sample = Lot::new(
            "material.hematite_ore",
            "t",
            vec![
                Component::Phase {
                    species: Species::Hematite,
                    mol: fe2o3_mol,
                },
                Component::Phase {
                    species: Species::Magnetite,
                    mol: fe3o4_mol,
                },
                Component::Phase {
                    species: Species::Quartz,
                    mol: 0.003,
                },
            ],
        );
        let d = digest(&sample, hcl_mol).unwrap();
        assert_eq!(d.fraction_dissolved, 1.0);
        assert_eq!(d.residue, vec![(Species::Quartz, 0.003)]);
        let mut comps = d.dissolved.clone();
        *comps.entry(Comp::H).or_insert(0.0) += hcl_mol;
        *comps.entry(Comp::Cl).or_insert(0.0) += hcl_mol;
        Totals {
            comps,
            water_mol: 1.1 + d.water_formed_mol,
        }
    }

    fn with_ammonia(mut t: Totals, nh3_mol: f64) -> Totals {
        *t.comps.entry(Comp::NH3).or_insert(0.0) += nh3_mol;
        t.water_mol += 3.0;
        t
    }

    #[test]
    fn acid_digest_keeps_iron_dissolved_and_ammonia_precipitates_it() {
        let m = model().unwrap();
        let acid = digest_solution(0.005, 0.0, 0.12);
        let s = m.speciate(&acid).unwrap();
        assert_eq!(s.ferric_hydroxide_mol, 0.0);
        assert!(s.ph < 1.0, "{}", s.ph);
        assert!(s.concentrated);
        // Excess ammonia: essentially all iron(III) comes down.
        let s = m.speciate(&with_ammonia(acid.clone(), 0.2)).unwrap();
        assert!(s.ph > 8.0 && s.ph < 10.5, "{}", s.ph);
        assert!(
            (s.ferric_hydroxide_mol - 0.01).abs() < 1e-8,
            "{}",
            s.ferric_hydroxide_mol
        );
        // Too little ammonia leaves iron in an acid solution.
        let short = m.speciate(&with_ammonia(acid.clone(), 0.1)).unwrap();
        assert!(
            short.ferric_hydroxide_mol < 0.01 * 0.999,
            "{}",
            short.ferric_hydroxide_mol
        );
        // Element and charge balance of the speciation.
        let total = |s: &chemifacta_core::metallurgy::assay::Speciation, c: Comp| -> f64 {
            s.aqueous
                .iter()
                .map(|(f, n)| {
                    m.decompose(f, "aq")
                        .unwrap()
                        .0
                        .iter()
                        .filter(|(x, _)| *x == c)
                        .map(|(_, v)| v * n)
                        .sum::<f64>()
                })
                .sum::<f64>()
                + match c {
                    Comp::Fe3 => s.ferric_hydroxide_mol,
                    Comp::H => -3.0 * s.ferric_hydroxide_mol,
                    _ => 0.0,
                }
        };
        let t = with_ammonia(acid, 0.2);
        let s = m.speciate(&t).unwrap();
        for c in [Comp::H, Comp::Fe3, Comp::Cl, Comp::NH3] {
            let want = t.comps.get(&c).copied().unwrap_or(0.0);
            assert!(
                (total(&s, c) - want).abs() < 1e-12 * want.abs().max(1.0),
                "{c:?}"
            );
        }
    }

    #[test]
    fn iron_ii_from_magnetite_is_not_thrown_down_as_iron_iii_hydroxide() {
        let m = model().unwrap();
        let t = with_ammonia(digest_solution(0.0, 0.003, 0.12), 0.2);
        let s = m.speciate(&t).unwrap();
        // 2/3 of magnetite iron is iron(III): only that precipitates.
        assert!((s.ferric_hydroxide_mol - 0.006).abs() < 1e-8);
        let fe2: f64 = s
            .aqueous
            .iter()
            .filter(|(f, _)| {
                f.contains("Fe")
                    && m.decompose(f, "aq")
                        .unwrap()
                        .0
                        .iter()
                        .any(|(c, _)| *c == Comp::Fe2)
            })
            .map(|(_, n)| n)
            .sum();
        assert!((fe2 - 0.003).abs() < 1e-9);
    }

    #[test]
    fn gravimetric_factor_and_insufficient_acid() {
        let f = gravimetric_factor(&elements()).unwrap();
        assert!((f - 0.6994).abs() < 1e-4, "{f}");
        let sample = Lot::new(
            "x",
            "t",
            vec![Component::Phase {
                species: Species::Hematite,
                mol: 0.01,
            }],
        );
        let d = digest(&sample, 0.03).unwrap();
        assert!((d.fraction_dissolved - 0.5).abs() < 1e-12);
        assert_eq!(d.residue, vec![(Species::Hematite, 0.005)]);
        assert!(digest(&pittsburgh(0.001), 1.0).is_err());
    }
}

#[test]
#[ignore = "MET1b-1 report numbers; run with --ignored --nocapture"]
fn report_numbers() {
    let t = thermo();
    let step = reaction("wustite_to_iron_by_co");
    for k in [
        900.0, 1000.0, 1100.0, 1200.0, 1300.0, 1400.0, 1500.0, 1600.0,
    ] {
        let r = co2_to_co_ratio(&t, &step, k).unwrap();
        let m = co2_to_co_ratio(&t, &reaction("magnetite_to_wustite_by_co"), k).unwrap();
        println!(
            "{k} K: wustite/Fe CO fraction {:.3}; magnetite/wustite CO fraction {:.3}",
            1.0 / (1.0 + r),
            1.0 / (1.0 + m)
        );
    }
    for (p, label) in [(100_000.0, "1 bar"), (1_000.0, "0.01 bar")] {
        println!(
            "calcite at {label}: {:?}",
            calcite_decomposition_temperature(&t, p).unwrap()
        );
    }
    let els = elements();
    for e in table().unwrap() {
        let lot = Lot::coal(&e.analysis("usbm-tp140"), 0.001, &els).unwrap();
        let r = carbonize(&lot, &tp140_program(), &els).unwrap();
        println!(
            "{}: water adj {:.4} g; tar&loss {:?} g; gas {:?} g",
            e.sample,
            r.water_adjustment_kg * 1e3,
            (r.tar_and_loss_kg.0 * 1e3, r.tar_and_loss_kg.1 * 1e3),
            (r.gas_kg.0 * 1e3, r.gas_kg.1 * 1e3)
        );
    }
    let packed = CrucibleCharge {
        charge: ore(0.05, 0.05),
        pack: Some(charcoal(1.0)),
        air_mol: 0.5,
        gas_mol: BTreeMap::new(),
        pressure_pa: 101_325.0,
    };
    for k in [900.0, 1000.0, 1100.0, 1300.0] {
        let r = fire(&t, &packed, Heating::Isothermal { temperature_k: k }, &els).unwrap();
        println!(
            "packed {k} K: Fe {:.4} Fe3O4 {:.4} wus {:.4} Q {:.0} J gas {:?}",
            r.product.phase_mol(Species::Iron),
            r.product.phase_mol(Species::Magnetite),
            r.product.phase_mol(Species::Wustite),
            r.external_heat_j,
            r.off_gas_mol
        );
    }
}
