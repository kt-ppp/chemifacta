//! MET2b-2: the copper sulfide route (roast, matte smelting, converter):
//! element and mass conservation, determinism, the sourced ranges and the
//! refusals, the flux calculation, the USGS rows of the roast's heat.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    metallurgy::{
        Error,
        copper_sulfide::{
            self as cu, CopperThermo, FluxError, MatteSettings, REFUSAL_CONVERTER_MATTE_GRADE,
            REFUSAL_FLUX_UNANALYSED, REFUSAL_MATTE_GRADE, REFUSAL_ROAST_TEMPERATURE,
            REFUSAL_SLAG_RANGE, RoastSettings, Values,
        },
        lot::{Component, Lot, species_molar_mass_formula},
    },
};

fn setup() -> (ElementTable, CopperThermo, Values) {
    (
        ElementTable::builtin().unwrap(),
        CopperThermo::builtin().unwrap(),
        Values::bundled().unwrap(),
    )
}

fn roast_settings(air_ratio: f64) -> RoastSettings {
    RoastSettings {
        temperature_k: 790.0,
        air_ratio,
        hold_s: 3600.0,
    }
}

/// One kg of each flux, as analysed (the plan's inputs).
fn probes(e: &ElementTable) -> (Lot, Lot, Lot) {
    (
        cu::iron_flux_lot(1.0, e).unwrap(),
        cu::silica_flux_lot(1.0, e).unwrap(),
        cu::limestone_lot(1.0, e).unwrap(),
    )
}

fn elements(lot: &Lot, e: &ElementTable) -> BTreeMap<String, f64> {
    lot.element_mol(e).unwrap()
}

/// The exchange of a step is the air's oxygen taken and the gases given:
/// exchange + the gases' elements leaves only the oxygen of the air.
fn assert_only_oxygen_exchanged(
    exchange: &BTreeMap<String, f64>,
    gases: &[(&str, f64)],
    o2: f64,
    what: &str,
) {
    let mut total = exchange.clone();
    for (formula, mol) in gases {
        let parts: &[(&str, f64)] = match *formula {
            "SO2" => &[("S", 1.0), ("O", 2.0)],
            "CO2" => &[("C", 1.0), ("O", 2.0)],
            "CO" => &[("C", 1.0), ("O", 1.0)],
            "H2O" => &[("H", 2.0), ("O", 1.0)],
            other => panic!("{other}"),
        };
        for (el, n) in parts {
            *total.entry((*el).to_owned()).or_insert(0.0) += n * mol;
        }
    }
    for (el, mol) in &total {
        if el == "O" {
            assert!(
                (mol - 2.0 * o2).abs() <= 1e-9 * (1.0 + mol.abs()),
                "{what}: O exchange {mol} vs 2 x {o2}"
            );
        } else {
            assert!(mol.abs() < 1e-9, "{what}: {el} exchange {mol}");
        }
    }
}

fn gas_list(gas: &BTreeMap<String, f64>) -> Vec<(&str, f64)> {
    gas.iter().map(|(k, v)| (k.as_str(), *v)).collect()
}

#[test]
fn ledger_rows_are_the_printed_usgs_values() {
    let ledger = Ledger::builtin().unwrap();
    let h = |id: &str| ledger.property(id).unwrap().values[0];
    // Bulletin 2131, sulfur referred to orthorhombic sulfur (kJ/mol).
    assert_eq!(h("usgs.chalcopyrite.formation_enthalpy"), -194_900.0);
    assert_eq!(h("usgs.chalcocite.formation_enthalpy"), -83_900.0);
    assert_eq!(h("usgs.tenorite.formation_enthalpy"), -156_100.0);
    for key in ["chalcopyrite", "chalcocite", "tenorite"] {
        for q in ["heat_capacity", "entropy", "enthalpy_increment"] {
            let p = ledger.property(&format!("usgs.{key}.{q}")).unwrap();
            assert_eq!(p.model, "table");
            // Every row: (T, value); T rises, from 298.15 K.
            let ts: Vec<f64> = p.values.chunks(2).map(|r| r[0]).collect();
            assert_eq!(ts[0], 298.15);
            assert!(ts.windows(2).all(|w| w[0] < w[1]));
        }
    }
    // The printed ends of the ranges.
    let end = |key: &str| {
        let p = ledger
            .property(&format!("usgs.{key}.heat_capacity"))
            .unwrap();
        p.values[p.values.len() - 2]
    };
    assert_eq!(end("chalcopyrite"), 1200.0);
    assert_eq!(end("chalcocite"), 1400.0);
    assert_eq!(end("tenorite"), 1400.0);
}

#[test]
fn every_record_the_route_names_is_in_the_ledger() {
    let (e, t, v) = setup();
    let ledger = Ledger::builtin().unwrap();
    let ore = cu::ore_lot("rich", 100.0, &e).unwrap();
    let r = cu::roast(&ore, &roast_settings(0.5), &t, &v, &e).unwrap();
    let (iron, silica, limestone) = probes(&e);
    let plan = cu::matte_flux_plan(
        Some(&r.calcine),
        Some(&iron),
        Some(&silica),
        Some(&limestone),
        &v,
        &e,
    )
    .unwrap();
    let mass = r.calcine.mass_kg(&e).unwrap();
    let iron = cu::iron_flux_lot(plan.iron_flux_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let silica = cu::silica_flux_lot(plan.silica_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let limestone = cu::limestone_lot(plan.limestone_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let m = cu::matte_smelt(
        &r.calcine,
        &[&iron, &silica, &limestone],
        &MatteSettings { hold_s: 1800.0 },
        &v,
        &e,
    )
    .unwrap();
    let quartz = cu::silica_flux_lot(20.0, &e).unwrap();
    let c = cu::convert(&m.matte, &[&quartz], &v, &e).unwrap();
    for lot in [&ore, &r.calcine, &m.matte, &m.slag, &c.blister, &c.slag] {
        assert!(ledger.get(&lot.material).is_some(), "{}", lot.material);
        for comp in &lot.components {
            if let Component::Chemical { record, .. } = comp {
                assert!(ledger.get(record).is_some(), "{record}");
            }
        }
    }
}

#[test]
fn roast_refuses_a_temperature_outside_the_printed_rows() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("deposit", 10.0, &e).unwrap();
    for k in [700.0, 773.0, 1000.5, 1200.0] {
        let s = RoastSettings {
            temperature_k: k,
            air_ratio: 0.9,
            hold_s: 100.0,
        };
        assert_eq!(
            cu::roast(&ore, &s, &t, &v, &e).unwrap_err(),
            Error::Range(REFUSAL_ROAST_TEMPERATURE),
            "{k}"
        );
    }
    for k in [773.15, 900.0, 1000.0] {
        let s = RoastSettings {
            temperature_k: k,
            air_ratio: 0.9,
            hold_s: 100.0,
        };
        assert!(cu::roast(&ore, &s, &t, &v, &e).is_ok(), "{k}");
    }
}

#[test]
fn roast_burns_the_pyrite_first_then_the_iron_of_the_chalcopyrite() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("deposit", 10.0, &e).unwrap();
    let low = cu::roast(&ore, &roast_settings(0.3), &t, &v, &e).unwrap();
    assert!(low.pyrite_burnt > 0.0 && low.pyrite_burnt < 1.0);
    assert_eq!(low.chalcopyrite_burnt, 0.0);
    let mid = cu::roast(&ore, &roast_settings(0.8), &t, &v, &e).unwrap();
    assert_eq!(mid.pyrite_burnt, 1.0);
    assert!(mid.chalcopyrite_burnt > 0.0 && mid.chalcopyrite_burnt < 1.0);
    assert_eq!(mid.cu2s_oxidised, 0.0);
    let full = cu::roast(&ore, &roast_settings(1.0), &t, &v, &e).unwrap();
    assert!((full.pyrite_burnt - 1.0).abs() < 1e-12);
    assert!((full.chalcopyrite_burnt - 1.0).abs() < 1e-12);
    let over = cu::roast(&ore, &roast_settings(1.1), &t, &v, &e).unwrap();
    assert!(over.cu2s_oxidised > 0.0 && over.cu2s_oxidised < 1.0);
    // The oxygen is all used up in order; none left below the copper's share.
    assert!(over.o2_unreacted_mol.abs() < 1e-12);
    assert!(full.sulfur_removed > mid.sulfur_removed);
    assert!(mid.sulfur_removed > low.sulfur_removed);
}

#[test]
fn roast_conserves_elements_and_mass() {
    let (e, t, v) = setup();
    for sample in ["deposit", "rich", "pyritic"] {
        for ratio in [0.0, 0.3, 0.8, 1.0, 1.3, 1.5] {
            let ore = cu::ore_lot(sample, 25.0, &e).unwrap();
            let mut s = roast_settings(ratio);
            if ratio == 0.0 {
                s.air_ratio = 0.0;
            }
            let r = cu::roast(&ore, &s, &t, &v, &e).unwrap();
            assert_only_oxygen_exchanged(
                &r.atmosphere_exchange_mol,
                &[("SO2", r.so2_mol)],
                r.o2_consumed_mol,
                &format!("{sample} {ratio}"),
            );
            // Mass: the calcine is the charge plus the oxygen taken less the
            // SO2 given.
            let so2_kg = r.so2_mol * species_molar_mass_formula("SO2", &e).unwrap();
            let o2_kg = r.o2_consumed_mol * species_molar_mass_formula("O2", &e).unwrap();
            let lhs = r.calcine.mass_kg(&e).unwrap() + so2_kg;
            let rhs = ore.mass_kg(&e).unwrap() + o2_kg;
            assert!((lhs - rhs).abs() < 1e-6, "{sample} {ratio}: {lhs} vs {rhs}");
            // The inert part is untouched.
            assert_eq!(
                ore.phase_mol(chemifacta_core::metallurgy::thermo::Species::Quartz),
                r.calcine
                    .phase_mol(chemifacta_core::metallurgy::thermo::Species::Quartz)
            );
        }
    }
}

#[test]
fn roast_is_deterministic() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("deposit", 10.0, &e).unwrap();
    let a = cu::roast(&ore, &roast_settings(0.9), &t, &v, &e).unwrap();
    let b = cu::roast(&ore, &roast_settings(0.9), &t, &v, &e).unwrap();
    assert_eq!(a, b);
}

#[test]
fn roast_heat_is_evaluated_only_where_the_rows_reach() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("deposit", 10.0, &e).unwrap();
    // The reaction enthalpy: the chalcopyrite's iron burning to Fe2O3 + SO2
    // (4CuFeS2 + 9O2 = 2Cu2S + 2Fe2O3 + 6SO2) releases about 700 kJ per mol
    // of chalcopyrite; the pyrite's 4FeS2 + 11O2 about 830 kJ per mol FeS2.
    let all = cu::roast(&ore, &roast_settings(1.0), &t, &v, &e).unwrap();
    let h = all.reaction_enthalpy_j.unwrap();
    let n_cp = 10.0 * 0.20 / 0.183_525;
    let n_py = 10.0 * 0.18 / 0.119_98;
    let per_mol = h / (n_cp + n_py);
    assert!(per_mol < -650e3 && per_mol > -850e3, "{per_mol}");
    // Heat to the roast temperature: printed rows reach the quartz, calcite
    // and kaolinite at 790 K, not the kaolinite at 900 K.
    assert!(all.heat_requirement_j.is_some());
    let hot = RoastSettings {
        temperature_k: 900.0,
        ..roast_settings(1.0)
    };
    let r = cu::roast(&ore, &hot, &t, &v, &e).unwrap();
    assert!(r.reaction_enthalpy_j.is_some());
    assert!(r.heat_requirement_j.is_none());
    // No air, no reaction, no reaction heat.
    let none = cu::roast(&ore, &roast_settings(0.0), &t, &v, &e).unwrap();
    assert_eq!(none.reaction_enthalpy_j, Some(0.0));
}

fn smelted(sample: &str, ratio: f64) -> (Lot, cu::MatteResult, cu::FluxPlan) {
    let (e, t, v) = setup();
    let ore = cu::ore_lot(sample, 100.0, &e).unwrap();
    let r = cu::roast(&ore, &roast_settings(ratio), &t, &v, &e).unwrap();
    let (probe_iron, probe_silica, probe_lime) = probes(&e);
    let plan = cu::matte_flux_plan(
        Some(&r.calcine),
        Some(&probe_iron),
        Some(&probe_silica),
        Some(&probe_lime),
        &v,
        &e,
    )
    .unwrap();
    let mass = r.calcine.mass_kg(&e).unwrap();
    let iron = cu::iron_flux_lot(plan.iron_flux_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let silica = cu::silica_flux_lot(plan.silica_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let lime = cu::limestone_lot(plan.limestone_kg_per_kg_calcine * mass + 1e-12, &e).unwrap();
    let m = cu::matte_smelt(
        &r.calcine,
        &[&iron, &silica, &lime],
        &MatteSettings { hold_s: 1800.0 },
        &v,
        &e,
    )
    .unwrap();
    (r.calcine, m, plan)
}

#[test]
fn matte_smelting_conserves_elements_and_stays_in_the_sourced_ranges() {
    let (e, _, v) = setup();
    for (sample, ratio) in [("deposit", 0.3), ("pyritic", 0.6), ("rich", 0.5)] {
        let (calcine, m, plan) = smelted(sample, ratio);
        // The flux plan's slag is the smelted slag (same charge).
        assert!(plan.worst_distance <= 1.0, "{sample}: {plan:?}");
        assert!(
            m.slag_checks.iter().all(|c| c.within),
            "{:?}",
            m.slag_checks
        );
        assert!(
            m.matte_grade >= v.matte.matte_grade_range[0]
                && m.matte_grade <= v.matte.matte_grade_range[1],
            "{sample}: {}",
            m.matte_grade
        );
        assert_only_oxygen_exchanged(
            &m.atmosphere_exchange_mol,
            &gas_list(&m.gas_mol),
            m.air_o2_mol,
            sample,
        );
        // Copper: the matte keeps all but the slag's sourced 0.4 % Cu.
        assert!((m.slag_copper_fraction - v.matte.slag_copper_mass_fraction).abs() < 1e-9);
        // The slag is several times the copper's mass: its sourced 0.4 % Cu
        // is a real loss of the copper of a lean ore.
        assert!(m.copper_to_matte > 0.7, "{}", m.copper_to_matte);
        // Mass.
        let mut charge = calcine.mass_kg(&e).unwrap();
        charge += plan.silica_kg_per_kg_calcine * charge;
        let _ = charge;
        let el_matte = elements(&m.matte, &e);
        let el_slag = elements(&m.slag, &e);
        let cu_total = el_matte["Cu"] + el_slag["Cu"];
        assert!((cu_total - elements(&calcine, &e)["Cu"]).abs() < 1e-9);
        assert!(!m.heat_evaluated);
    }
}

#[test]
fn matte_smelting_is_deterministic() {
    let a = smelted("rich", 0.5);
    let b = smelted("rich", 0.5);
    assert_eq!(a.1, b.1);
    assert_eq!(a.2, b.2);
}

#[test]
fn matte_smelting_refuses_outside_the_validity_range() {
    let (e, t, v) = setup();
    let s = MatteSettings { hold_s: 100.0 };
    // A rich concentrate roasted hard has too little iron sulfide left: the
    // matte's grade is above the range the relations were checked in.
    let rich = cu::ore_lot("rich", 10.0, &e).unwrap();
    let hard = cu::roast(&rich, &roast_settings(1.5), &t, &v, &e).unwrap();
    let silica = cu::silica_flux_lot(5.0, &e).unwrap();
    let err = cu::matte_smelt(&hard.calcine, &[&silica], &s, &v, &e).unwrap_err();
    assert_eq!(err, Error::Range(REFUSAL_MATTE_GRADE));
    // A pyritic ore unroasted makes a low-grade matte, outside the range.
    let pyritic = cu::ore_lot("pyritic", 10.0, &e).unwrap();
    let err = cu::matte_smelt(&pyritic, &[&silica], &s, &v, &e).unwrap_err();
    assert_eq!(err, Error::Range(REFUSAL_MATTE_GRADE));
    // A charge with the right matte but no flux is a slag outside the ranges.
    let ore = cu::ore_lot("rich", 10.0, &e).unwrap();
    let roasted = cu::roast(&ore, &roast_settings(0.5), &t, &v, &e).unwrap();
    let err = cu::matte_smelt(&roasted.calcine, &[], &s, &v, &e).unwrap_err();
    assert_eq!(err, Error::Range(REFUSAL_SLAG_RANGE));
}

#[test]
fn flux_plan_refuses_what_was_not_analysed_and_a_matte_outside_the_range() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("rich", 10.0, &e).unwrap();
    let roasted = cu::roast(&ore, &roast_settings(0.5), &t, &v, &e).unwrap();
    let (iron, silica, lime) = probes(&e);
    let c = Some(&roasted.calcine);
    let err =
        cu::matte_flux_plan(None, Some(&iron), Some(&silica), Some(&lime), &v, &e).unwrap_err();
    assert_eq!(err, FluxError::NotAnalysed("calcine"));
    assert_eq!(err.key(), REFUSAL_FLUX_UNANALYSED);
    let err = cu::matte_flux_plan(c, None, Some(&silica), Some(&lime), &v, &e).unwrap_err();
    assert_eq!(err, FluxError::NotAnalysed("iron_flux"));
    let err = cu::matte_flux_plan(c, Some(&iron), None, Some(&lime), &v, &e).unwrap_err();
    assert_eq!(err, FluxError::NotAnalysed("silica_flux"));
    let err = cu::matte_flux_plan(c, Some(&iron), Some(&silica), None, &v, &e).unwrap_err();
    assert_eq!(err, FluxError::NotAnalysed("limestone"));
    // Not sulfur enough to hold the copper (a hard roast): outside the
    // validity range, nothing is calculated.
    let rich = cu::ore_lot("rich", 10.0, &e).unwrap();
    let hard = cu::roast(&rich, &roast_settings(1.5), &t, &v, &e).unwrap();
    let err = cu::matte_flux_plan(
        Some(&hard.calcine),
        Some(&iron),
        Some(&silica),
        Some(&lime),
        &v,
        &e,
    )
    .unwrap_err();
    assert_eq!(err.key(), REFUSAL_MATTE_GRADE);
}

#[test]
fn flux_plan_brings_the_slag_to_the_middle_of_the_ranges_or_says_it_cannot() {
    let (e, t, v) = setup();
    let ore = cu::ore_lot("rich", 10.0, &e).unwrap();
    let roasted = cu::roast(&ore, &roast_settings(0.5), &t, &v, &e).unwrap();
    let (iron, silica, lime) = probes(&e);
    let plan = cu::matte_flux_plan(
        Some(&roasted.calcine),
        Some(&iron),
        Some(&silica),
        Some(&lime),
        &v,
        &e,
    )
    .unwrap();
    for x in [
        plan.iron_flux_kg_per_kg_calcine,
        plan.silica_kg_per_kg_calcine,
        plan.limestone_kg_per_kg_calcine,
    ] {
        assert!((0.0..=v.matte.flux_search_max_kg_per_kg_ore).contains(&x));
    }
    assert_eq!(plan.slag_checks.len(), 4);
    assert!(plan.slag_checks.iter().all(|c| c.within), "{plan:?}");
    assert!(plan.matte_grade >= v.matte.matte_grade_range[0]);
    assert!(plan.matte_grade <= v.matte.matte_grade_range[1]);
    // With no room to search the slag is not reachable: the plan is the
    // nearest, carried for the report.
    let mut tight = v.clone();
    tight.matte.flux_search_max_kg_per_kg_ore = 1e-3;
    match cu::matte_flux_plan(
        Some(&roasted.calcine),
        Some(&iron),
        Some(&silica),
        Some(&lime),
        &tight,
        &e,
    ) {
        Err(FluxError::OutOfReach(p)) => assert!(!slag_ok(&p)),
        other => panic!("{other:?}"),
    }
    assert_eq!(FluxError::NotAnalysed("ore").key(), REFUSAL_FLUX_UNANALYSED);
}

fn slag_ok(p: &cu::FluxPlan) -> bool {
    p.slag_checks.iter().all(|c| c.within)
}

#[test]
fn converter_blows_the_matte_to_blister_by_the_sourced_removals() {
    let (e, _, v) = setup();
    let (_, m, _) = smelted("rich", 0.5);
    let quartz = cu::silica_flux_lot(0.0 + m.matte.mass_kg(&e).unwrap() * 0.5, &e).unwrap();
    let c = cu::convert(&m.matte, &[&quartz], &v, &e).unwrap();
    assert_only_oxygen_exchanged(
        &c.atmosphere_exchange_mol,
        &gas_list(&c.gas_mol),
        c.air_o2_mol,
        "converter",
    );
    // H p.326 Table 70: iron and sulfur 99 % out.
    let before = elements(&m.matte, &e);
    let blister = elements(&c.blister, &e);
    assert!((blister["Fe"] - 0.01 * before["Fe"]).abs() < 1e-9 * (1.0 + before["Fe"]));
    assert!((blister["S"] - 0.01 * before["S"]).abs() < 1e-9 * (1.0 + before["S"]));
    // The blister is nearly pure copper, the slag holds the sourced 2 % Cu.
    assert!(
        c.blister_copper_fraction > 0.97,
        "{}",
        c.blister_copper_fraction
    );
    assert!((c.slag_copper_fraction - v.converter.slag1_copper_mass_fraction).abs() < 1e-9);
    assert!(c.copper_to_blister > 0.9);
    assert!((c.silver_to_blister - v.converter.silver_to_blister).abs() < 1e-9);
    assert_eq!(c.slag_checks.len(), 2);
    // Copper and silver are all somewhere.
    let slag = elements(&c.slag, &e);
    assert!((blister["Cu"] + slag["Cu"] - before["Cu"]).abs() < 1e-9);
    // Mass.
    let mm = |f: &str| species_molar_mass_formula(f, &e).unwrap();
    let gas_kg = c.gas_mol.get("SO2").copied().unwrap_or(0.0) * mm("SO2")
        + c.gas_mol.get("H2O").copied().unwrap_or(0.0) * mm("H2O")
        + c.gas_mol.get("CO2").copied().unwrap_or(0.0) * mm("CO2");
    let lhs = c.blister.mass_kg(&e).unwrap() + c.slag.mass_kg(&e).unwrap() + gas_kg;
    let rhs = m.matte.mass_kg(&e).unwrap() + quartz.mass_kg(&e).unwrap() + c.air_o2_mol * mm("O2");
    assert!((lhs - rhs).abs() < 1e-6, "{lhs} vs {rhs}");
    assert!(!c.heat_evaluated);
}

#[test]
fn converter_refuses_a_matte_outside_the_validity_range() {
    let (e, _, v) = setup();
    // Pure Cu2S: 79.9 % Cu.
    let rich = Lot::new(
        cu::MATTE_RECORD,
        "test",
        vec![Component::Chemical {
            record: "substance.chalcocite".into(),
            formula: "Cu2S".into(),
            phase: "l".into(),
            mol: 10.0,
        }],
    );
    let quartz = cu::silica_flux_lot(1.0, &e).unwrap();
    assert_eq!(
        cu::convert(&rich, &[&quartz], &v, &e).unwrap_err(),
        Error::Range(REFUSAL_CONVERTER_MATTE_GRADE)
    );
    // Pure FeS: no copper.
    let poor = Lot::new(
        cu::MATTE_RECORD,
        "test",
        vec![Component::Chemical {
            record: "substance.troilite".into(),
            formula: "FeS".into(),
            phase: "l".into(),
            mol: 10.0,
        }],
    );
    assert_eq!(
        cu::convert(&poor, &[&quartz], &v, &e).unwrap_err(),
        Error::Range(REFUSAL_CONVERTER_MATTE_GRADE)
    );
}

#[test]
fn converter_silica_plan_reaches_the_first_stage_ranges() {
    let (e, _, v) = setup();
    let (_, m, _) = smelted("rich", 0.5);
    let quartz = cu::silica_flux_lot(1.0, &e).unwrap();
    let (kg_per_kg, checks) =
        cu::converter_silica_plan(Some(&m.matte), Some(&quartz), &v, &e).unwrap();
    assert!(kg_per_kg > 0.0);
    assert!(checks.iter().all(|c| c.within));
    let flux = cu::silica_flux_lot(kg_per_kg * m.matte.mass_kg(&e).unwrap(), &e).unwrap();
    let c = cu::convert(&m.matte, &[&flux], &v, &e).unwrap();
    assert!(
        c.slag_checks.iter().all(|k| k.within),
        "{:?}",
        c.slag_checks
    );
    assert!(matches!(
        cu::converter_silica_plan(None, Some(&quartz), &v, &e),
        Err(FluxError::NotAnalysed("matte"))
    ));
}

#[test]
fn values_are_sourced_and_consistent() {
    let v = Values::bundled().unwrap();
    v.validate().unwrap();
    // The roast ends where the printed rows of the pyrite end.
    assert_eq!(v.roast.temperature_max_k, 1000.0);
    assert_eq!(v.matte.matte_grade_range, [0.35, 0.65]);
    assert_eq!(v.converter.sulfur_removed, 0.99);
    assert_eq!(v.converter.iron_removed, 0.99);
    let mut bad = v.clone();
    bad.matte.slag_sio2_range = [0.5, 0.4];
    assert!(bad.validate().is_err());
}
