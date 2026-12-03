//! MET3b-1: cupellation, the reduction of litharge and the Pattinson step
//! of the silver refining core: every element and the mass close, the
//! printed limits hold, the model refuses beyond them.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        Error,
        lead::{Amounts, LeadThermo},
        lot::{Component, Lot},
        silver::{
            self, CupelSettings, PattinsonSettings, ReduceSettings, SilverValues, cupel,
            liquid_silver_fraction, liquidus_temperature, pattinson_step, reduce_litharge,
            silver_fraction,
        },
        thermo::Species,
    },
};

fn molar_mass(formula: &str, e: &ElementTable) -> f64 {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e).unwrap()
}

fn setup() -> (ElementTable, LeadThermo, SilverValues) {
    (
        ElementTable::builtin().unwrap(),
        LeadThermo::builtin().unwrap(),
        SilverValues::bundled().unwrap(),
    )
}

/// Lead bullion of `kg` with `ag_fraction` silver by mass.
fn bullion(kg: f64, ag_fraction: f64, e: &ElementTable) -> Lot {
    let (m_pb, m_ag) = (molar_mass("Pb", e), molar_mass("Ag", e));
    Amounts {
        pb: kg * (1.0 - ag_fraction) / m_pb,
        ag: kg * ag_fraction / m_ag,
        ..Amounts::default()
    }
    .lot("material.lead_bullion", "test")
}

fn elements_of(lots: &[&Lot], e: &ElementTable) -> BTreeMap<String, f64> {
    silver::lots_elements(lots, e).unwrap()
}

fn assert_closed(
    charge: &BTreeMap<String, f64>,
    products: &BTreeMap<String, f64>,
    taken_from_room: &BTreeMap<String, f64>,
) {
    let scale: f64 = charge.values().sum::<f64>().max(1.0);
    let residual = silver::balance_residual(charge, products, taken_from_room);
    for (el, d) in residual {
        assert!(d.abs() < 1e-9 * scale, "{el} off by {d}");
    }
}

fn mass(lot: &Lot, e: &ElementTable) -> f64 {
    lot.mass_kg(e).unwrap()
}

fn cupel_settings(oxygen: f64) -> CupelSettings {
    CupelSettings {
        hearth_k: 1223.15,
        oxygen_ratio: oxygen,
    }
}

#[test]
fn the_bundled_values_are_valid_and_the_printed_limit_is_2_25_percent() {
    let v = SilverValues::bundled().unwrap();
    assert!((v.pattinson.limit_mass_fraction_ag - 0.0225).abs() < 1e-12);
    assert!(v.cupellation.hearth_absorbs_litharge > 0.0);
}

#[test]
fn the_heat_of_fusion_of_lead_is_the_usgs_gap_at_the_melting_point() {
    let (_, t, _) = setup();
    let (tm, hf) = t.lead_fusion().unwrap();
    assert!((tm - 600.6).abs() < 1e-9);
    // USGS B2131: the two printed 600.6 K rows differ by 4.81 kJ/mol.
    assert!((hf - 4810.0).abs() < 60.0, "{hf}");
}

#[test]
fn the_liquidus_is_the_ideal_dilute_one_and_its_limit_lies_about_26_k_down() {
    let (e, t, v) = setup();
    let (tm, hf) = t.lead_fusion().unwrap();
    // MET3.md 2.2: 2.25 mass % silver (x = 0.0423) lowers the freezing point
    // by about 26 K in the ideal dilute solution.
    let x = (0.0225 / molar_mass("Ag", &e))
        / (0.0225 / molar_mass("Ag", &e) + 0.9775 / molar_mass("Pb", &e));
    assert!((x - 0.0423_f64).abs() < 1e-3);
    let limit = liquidus_temperature(x, tm, hf).unwrap();
    assert!((tm - limit - 26.0).abs() < 3.0, "{}", tm - limit);
    // The two functions are inverses.
    assert!((liquid_silver_fraction(limit, tm, hf).unwrap() - x).abs() < 1e-12);
    // And the step reports the same limit.
    let r = pattinson_step(
        &bullion(1.0, 0.0003, &e),
        &PattinsonSettings {
            start_k: 700.0,
            pot_k: 590.0,
        },
        &v,
        &t,
        &e,
    )
    .unwrap();
    assert!((r.limit_k - limit).abs() < 1e-9);
}

#[test]
fn cupellation_with_air_in_excess_leaves_the_silver_and_closes_every_element() {
    let (e, _, v) = setup();
    let charge = bullion(1.0, 0.005, &e);
    let r = cupel(&charge, &cupel_settings(1.5), &v, &e).unwrap();
    let alloy = r.alloy_lot("t");
    let litharge = r.litharge_lot("t");
    let hearth = r.hearth_lot("t");
    assert_closed(
        &elements_of(&[&charge], &e),
        &elements_of(&[&alloy, &litharge, &hearth], &e),
        &r.atmosphere_exchange_mol,
    );
    let total_mass = mass(&alloy, &e) + mass(&litharge, &e) + mass(&hearth, &e);
    let oxygen_kg = r.atmosphere_exchange_mol["O"] * molar_mass("O", &e);
    assert!((total_mass - mass(&charge, &e) - oxygen_kg).abs() < 1e-12);
    // All the lead is oxidised: the alloy is silver.
    assert_eq!(r.alloy.pb, 0.0);
    assert!((r.fineness - 1.0).abs() < 1e-12);
    // The hearth took its share of the litharge; the rest ran off.
    let absorbed = r.hearth.pbo / (r.hearth.pbo + r.litharge.pbo);
    assert!((absorbed - v.cupellation.hearth_absorbs_litharge).abs() < 1e-12);
    // The silver went to the alloy but for the drops the litharge carried.
    let lost = 1.0 - r.silver_recovery;
    assert!(
        (lost - v.cupellation.silver_in_litharge).abs() < 1e-12,
        "{lost}"
    );
}

#[test]
fn cupellation_with_less_air_gives_a_richer_alloy_not_silver() {
    let (e, _, v) = setup();
    let charge = bullion(1.0, 0.02, &e);
    let r = cupel(&charge, &cupel_settings(0.8), &v, &e).unwrap();
    assert!(r.alloy.pb > 0.0 && r.fineness > 0.02 && r.fineness < 1.0);
    // The alloy is richer than the charge by the lead taken away.
    let alloy = r.alloy_lot("t");
    assert!(silver_fraction(&alloy, &e).unwrap() > 0.02 * 4.0);
    let a = cupel(&charge, &cupel_settings(0.4), &v, &e).unwrap();
    assert!(a.fineness < r.fineness, "less air, less enrichment");
}

#[test]
fn cupellation_refuses_what_it_cannot_model() {
    let (e, _, v) = setup();
    let charge = bullion(1.0, 0.005, &e);
    let mut s = cupel_settings(1.0);
    s.hearth_k = 1300.0;
    assert!(matches!(cupel(&charge, &s, &v, &e), Err(Error::Range(_))));
    s.hearth_k = 900.0;
    assert!(matches!(cupel(&charge, &s, &v, &e), Err(Error::Range(_))));
    assert!(cupel(&charge, &cupel_settings(0.0), &v, &e).is_err());
    assert!(cupel(&charge, &cupel_settings(1.6), &v, &e).is_err());
    // Anything but lead and silver metal is refused, never lumped.
    let ore = Lot::new(
        "material.lead_bullion",
        "t",
        vec![Component::Chemical {
            record: "substance.galena".into(),
            formula: "PbS".into(),
            phase: "s".into(),
            mol: 1.0,
        }],
    );
    assert!(cupel(&ore, &cupel_settings(1.0), &v, &e).is_err());
}

fn carbon(kg: f64, e: &ElementTable) -> Lot {
    Lot::new(
        "material.charcoal",
        "t",
        vec![
            Component::Phase {
                species: Species::Carbon,
                mol: kg / molar_mass("C", e),
            },
            Component::Unresolved {
                record: "ash".into(),
                mass_kg: 0.01 * kg,
            },
        ],
    )
}

#[test]
fn litharge_is_reduced_to_lead_and_the_silver_returns_with_it() {
    let (e, t, v) = setup();
    let charge = bullion(1.0, 0.01, &e);
    let c = cupel(&charge, &cupel_settings(1.0), &v, &e).unwrap();
    let litharge = c.litharge_lot("t");
    let fuel = carbon(0.1, &e);
    let r = reduce_litharge(
        &litharge,
        &fuel,
        &ReduceSettings { furnace_k: 950.0 },
        &v,
        &t,
        &e,
    )
    .unwrap();
    let metal = r.metal_lot("t");
    let residue = r.residue_lot("t");
    // Elements: litharge + fuel = metal + residue + the CO2 that left.
    let taken_out: BTreeMap<String, f64> = r
        .atmosphere_exchange_mol
        .iter()
        .map(|(el, n)| (el.clone(), *n))
        .collect();
    assert_closed(
        &elements_of(&[&litharge, &fuel], &e),
        &elements_of(&[&metal, &residue], &e),
        &taken_out,
    );
    // All the litharge was reduced (carbon in excess), in the source's
    // stoichiometry: 2 PbO + C = 2 Pb + CO2.
    assert!((r.reduced_mol - r.co2_mol * 2.0).abs() < 1e-12);
    assert!(r.lead_recovery > 0.97 && r.lead_recovery < 1.0);
    assert!(r.heat_j > 0.0, "the reduction needs heat: {}", r.heat_j);
}

#[test]
fn too_little_carbon_leaves_litharge_unreduced() {
    let (e, t, v) = setup();
    let litharge = cupel(&bullion(1.0, 0.01, &e), &cupel_settings(1.0), &v, &e)
        .unwrap()
        .litharge_lot("t");
    let fuel = carbon(0.002, &e);
    let r = reduce_litharge(
        &litharge,
        &fuel,
        &ReduceSettings { furnace_k: 900.0 },
        &v,
        &t,
        &e,
    )
    .unwrap();
    let pbo_in = Amounts::of_lot(&litharge).unwrap().pbo;
    assert!(r.reduced_mol < pbo_in);
    // The carbon is all used.
    let c_in = 0.002 / molar_mass("C", &e);
    assert!((r.co2_mol - c_in).abs() < 1e-12);
    let residue = r.residue_lot("t");
    assert!(
        Amounts::of_lot(&Lot::new(
            "x",
            "t",
            residue
                .components
                .iter()
                .filter(|c| !matches!(c, Component::Unresolved { .. }))
                .cloned()
                .collect()
        ))
        .unwrap()
        .pbo > 0.0
    );
}

#[test]
fn the_reduction_refuses_outside_the_litharge_rows_and_without_carbon() {
    let (e, t, v) = setup();
    let litharge = cupel(&bullion(1.0, 0.01, &e), &cupel_settings(1.0), &v, &e)
        .unwrap()
        .litharge_lot("t");
    for k in [700.0, 1100.0] {
        assert!(matches!(
            reduce_litharge(
                &litharge,
                &carbon(0.1, &e),
                &ReduceSettings { furnace_k: k },
                &v,
                &t,
                &e
            ),
            Err(Error::Range(_))
        ));
    }
    let none = Lot::new("m", "t", vec![]);
    assert!(
        reduce_litharge(
            &litharge,
            &none,
            &ReduceSettings { furnace_k: 900.0 },
            &v,
            &t,
            &e
        )
        .is_err()
    );
}

fn pot(start: f64, pot_k: f64) -> PattinsonSettings {
    PattinsonSettings {
        start_k: start,
        pot_k,
    }
}

#[test]
fn a_pattinson_step_enriches_the_liquid_and_closes_every_element() {
    let (e, t, v) = setup();
    let charge = bullion(10.0, 0.0005, &e);
    let r = pattinson_step(&charge, &pot(700.0, 592.0), &v, &t, &e).unwrap();
    let (crystals, enriched, skim) = (
        r.crystals_lot("t"),
        r.enriched_lot("t"),
        r.skimmings_lot("t"),
    );
    assert_closed(
        &elements_of(&[&charge], &e),
        &elements_of(&[&crystals, &enriched, &skim], &e),
        &r.atmosphere_exchange_mol,
    );
    let w_charge = silver_fraction(&charge, &e).unwrap();
    let w_crystals = silver_fraction(&crystals, &e).unwrap();
    let w_enriched = silver_fraction(&enriched, &e).unwrap();
    assert!(w_crystals < w_charge && w_charge < w_enriched);
    assert!(r.crystallised_mol > 0.0);
    // The liquid is the liquidus' at the pot temperature (the crystals carry
    // mother liquor of the same composition away, so the liquid keeps it).
    let (tm, hf) = t.lead_fusion().unwrap();
    let x = liquid_silver_fraction(592.0, tm, hf).unwrap();
    let w_liquidus =
        x * molar_mass("Ag", &e) / (x * molar_mass("Ag", &e) + (1.0 - x) * molar_mass("Pb", &e));
    assert!(
        (w_enriched - w_liquidus).abs() < 1e-9,
        "{w_enriched} {w_liquidus}"
    );
    // Mass: crystals + enriched + skimmings = charge + the air's oxygen.
    let oxygen_kg = r.atmosphere_exchange_mol["O"] * molar_mass("O", &e);
    let out = mass(&crystals, &e) + mass(&enriched, &e) + mass(&skim, &e);
    assert!((out - mass(&charge, &e) - oxygen_kg).abs() < 1e-12);
    // The skimmings are the step's share of the lead.
    assert!(
        (r.skimmings.pbo / (charge_lead(&charge)) - v.pattinson.skim_fraction_per_step).abs()
            < 1e-12
    );
}

fn charge_lead(lot: &Lot) -> f64 {
    Amounts::of_lot(lot).unwrap().pb
}

#[test]
fn the_crystals_carry_the_mother_liquor_the_values_say() {
    let (e, t, v) = setup();
    let charge = bullion(10.0, 0.0005, &e);
    let r = pattinson_step(&charge, &pot(700.0, 592.0), &v, &t, &e).unwrap();
    let solid_kg = r.crystallised_mol * molar_mass("Pb", &e);
    let crystals_kg = mass(&r.crystals_lot("t"), &e);
    let carried_kg = crystals_kg - solid_kg;
    assert!(
        (carried_kg / solid_kg - v.pattinson.mother_liquor_per_crystal).abs() < 1e-9,
        "{}",
        carried_kg / solid_kg
    );
}

#[test]
fn the_2_25_percent_limit_is_a_wall_not_a_curve() {
    let (e, t, v) = setup();
    let (tm, hf) = t.lead_fusion().unwrap();
    let x = (0.0225 / molar_mass("Ag", &e))
        / (0.0225 / molar_mass("Ag", &e) + 0.9775 / molar_mass("Pb", &e));
    let limit = liquidus_temperature(x, tm, hf).unwrap();
    let charge = bullion(10.0, 0.01, &e);
    // At the limit's temperature the enriched lead is at 2.25 %.
    let r = pattinson_step(&charge, &pot(700.0, limit), &v, &t, &e).unwrap();
    let w = silver_fraction(&r.enriched_lot("t"), &e).unwrap();
    assert!((w - 0.0225).abs() < 1e-6, "{w}");
    // Colder than the limit: refused, nothing extrapolated.
    assert!(matches!(
        pattinson_step(&charge, &pot(700.0, limit - 0.5), &v, &t, &e),
        Err(Error::Range(_))
    ));
    // Warmer than the melting point of lead, or a melt that is not liquid.
    assert!(pattinson_step(&charge, &pot(700.0, tm + 1.0), &v, &t, &e).is_err());
    assert!(pattinson_step(&charge, &pot(tm - 1.0, 590.0), &v, &t, &e).is_err());
    // A melt already above the limit cannot be enriched at all.
    let rich = bullion(10.0, 0.03, &e);
    assert!(matches!(
        pattinson_step(&rich, &pot(700.0, 590.0), &v, &t, &e),
        Err(Error::Range(_))
    ));
    // A melt exactly at the limit stays within it.
    assert!(pattinson_step(&bullion(10.0, 0.0225, &e), &pot(700.0, limit), &v, &t, &e).is_ok());
}

#[test]
fn a_warm_pot_crystallises_nothing_and_a_cold_one_removes_more_heat() {
    let (e, t, v) = setup();
    let (tm, _) = t.lead_fusion().unwrap();
    let charge = bullion(10.0, 0.0005, &e);
    // Only just below the melting point the silver of the charge keeps the
    // whole melt liquid: no crystals, the liquid is the charge less the skim.
    let warm = pattinson_step(&charge, &pot(700.0, tm), &v, &t, &e).unwrap();
    assert_eq!(warm.crystallised_mol, 0.0);
    assert_eq!(warm.crystals, Amounts::default());
    let cold = pattinson_step(&charge, &pot(700.0, 590.0), &v, &t, &e).unwrap();
    let colder = pattinson_step(&charge, &pot(700.0, 580.0), &v, &t, &e).unwrap();
    assert!(cold.crystallised_mol > 0.0);
    assert!(colder.crystallised_mol > cold.crystallised_mol);
    assert!(
        colder.heat_removed_j > cold.heat_removed_j && cold.heat_removed_j > warm.heat_removed_j
    );
    // The heat of fusion of the crystals is part of what is removed.
    let (_, hf) = t.lead_fusion().unwrap();
    assert!(cold.heat_removed_j > cold.crystallised_mol * hf);
    // Energy: the removed heat equals the enthalpy the lead lost (rebuilt
    // here from the printed rows).
    let lead = charge_lead(&charge) * (1.0 - v.pattinson.skim_fraction_per_step);
    let h = |liquid: bool, k: f64| t.enthalpy_on_branch(silver_lead(), k, liquid).unwrap();
    let cp = t.heat_capacity_on_branch(silver_lead(), tm, true).unwrap();
    let solid = cold.crystallised_mol;
    let expected = lead * h(true, 700.0)
        - (solid * h(false, 590.0) + (lead - solid) * (h(true, tm) - cp * (tm - 590.0)));
    assert!((cold.heat_removed_j - expected).abs() < 1e-6 * expected.abs());
}

fn silver_lead() -> chemifacta_core::metallurgy::lead::LeadSpecies {
    chemifacta_core::metallurgy::lead::LeadSpecies::Lead
}

#[test]
fn a_run_of_pots_concentrates_the_silver_but_never_passes_the_limit() {
    let (e, t, v) = setup();
    // Each pot's enriched lead is the next pot's melt, the pots colder and
    // colder down to just above the limit [the player's cascade].
    let mut melt = bullion(1000.0, 0.0003, &e);
    let silver_in = Amounts::of_lot(&melt).unwrap().ag;
    let mut fractions = vec![silver_fraction(&melt, &e).unwrap()];
    let mut crystals_ag = 0.0;
    for k in [596.0, 592.0, 588.0, 584.0, 580.0, 577.0] {
        let r = pattinson_step(&melt, &pot(700.0, k), &v, &t, &e).unwrap();
        crystals_ag += r.crystals.ag;
        melt = r.enriched_lot("t");
        fractions.push(silver_fraction(&melt, &e).unwrap());
    }
    assert!(fractions.windows(2).all(|w| w[1] > w[0]), "{fractions:?}");
    assert!(fractions.iter().all(|w| *w <= 0.0225 + 1e-6));
    assert!(*fractions.last().unwrap() > 0.01, "{fractions:?}");
    // The silver is in the enriched lead or the crystals (the mother liquor
    // they carry); none is created or lost (skimmings carry none).
    let ag_left = Amounts::of_lot(&melt).unwrap().ag;
    assert!((ag_left + crystals_ag - silver_in).abs() < 1e-9 * silver_in);
}

#[test]
fn the_silver_steps_are_deterministic() {
    let (e, t, v) = setup();
    let run = || {
        let r = pattinson_step(&bullion(5.0, 0.001, &e), &pot(700.0, 588.0), &v, &t, &e).unwrap();
        let c = cupel(&bullion(5.0, 0.01, &e), &cupel_settings(0.9), &v, &e).unwrap();
        (format!("{r:?}"), format!("{c:?}"))
    };
    assert_eq!(run(), run());
}

#[test]
fn crystals_that_carry_all_the_liquid_leave_nothing_and_still_close() {
    let (e, t, v) = setup();
    // A melt so poor in silver that the liquid it leaves at the limit is less
    // than the mother liquor of the crystals: the crystals take it all.
    let charge = bullion(10.0, 0.0005, &e);
    let r = pattinson_step(&charge, &pot(700.0, 575.0), &v, &t, &e).unwrap();
    assert!(r.enriched_silver_fraction.is_none() || r.enriched.pb < 1e-9);
    let (crystals, enriched, skim) = (
        r.crystals_lot("t"),
        r.enriched_lot("t"),
        r.skimmings_lot("t"),
    );
    assert_closed(
        &elements_of(&[&charge], &e),
        &elements_of(&[&crystals, &enriched, &skim], &e),
        &r.atmosphere_exchange_mol,
    );
}
