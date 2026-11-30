//! HP1e nitric acid core: sources, equilibria, the retort, ammonia
//! oxidation, the towers and the soda tower (docs/process/HP1e.md).

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::Ledger,
    nitric::{
        absorption::*, density::*, oxidation::*, retort::*, thermo::*, vle::partial_pressures, *,
    },
};

const MMHG: f64 = 133.322_387_415;

fn el() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn m(formula: &str) -> f64 {
    molar_mass_kg(formula, &el()).unwrap()
}

fn code<T: std::fmt::Debug>(r: Result<T, NitricError>) -> &'static str {
    match r {
        Err(NitricError::Refused(c)) => c.code(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn add(into: &mut BTreeMap<String, f64>, other: BTreeMap<String, f64>) {
    for (e, n) in other {
        *into.entry(e).or_insert(0.0) += n;
    }
}

fn same_elements(before: &BTreeMap<String, f64>, after: &BTreeMap<String, f64>) {
    for e in before.keys().chain(after.keys()) {
        let a = before.get(e).copied().unwrap_or(0.0);
        let b = after.get(e).copied().unwrap_or(0.0);
        assert!((a - b).abs() < 1e-9, "{e}: {a} -> {b}");
    }
}

/// Dried nitre with 1 mol NaNO3 (98 % NaNO3, 0.5 % water, 1.5 % Na2SO4) and
/// 92 % sulfuric acid at `ratio` mol H2SO4 per mol NaNO3.
fn charge(ratio: f64) -> (SodaNitre, SulfuricAcid) {
    let kg = m("NaNO3") / 0.98;
    (
        SodaNitre {
            sodium_nitrate: 1.0,
            water: 0.005 * kg / m("H2O"),
            sodium_sulfate: 0.015 * kg / m("Na2SO4"),
        },
        SulfuricAcid {
            sulfuric_acid: ratio,
            water: ratio * m("H2SO4") * 0.08 / 0.92 / m("H2O"),
        },
    )
}

fn retort(ratio: f64, pot_k: f64) -> RetortInput {
    let (nitre, acid) = charge(ratio);
    RetortInput {
        nitre,
        acid,
        charge_k: 298.15,
        pot_k,
        condenser_k: 288.15,
    }
}

fn oxidation(fraction: f64, heating: Heating) -> OxidationInput {
    OxidationInput {
        ammonia_mol: fraction,
        air_mol: 1.0 - fraction,
        heating,
        cooled_k: 298.15,
    }
}

/// The cooled gas of 10 % NH3 over a gauze held at 800 C.
fn oxidation_gas() -> GasLot {
    let r = oxidize(
        &oxidation(0.10, Heating::Electric { gauze_k: 1073.15 }),
        &el(),
    )
    .unwrap();
    GasLot {
        amounts: r.gas,
        temperature_k: 298.15,
    }
}

fn towers(count: u32, water: f64, water_k: f64, air_mol: f64) -> TowerInput {
    TowerInput {
        gas: oxidation_gas(),
        secondary_air_mol: air_mol,
        towers: count,
        absorbent: NitricAcidSolution {
            nitric_acid: 0.0,
            water,
        },
        water_k,
    }
}

#[test]
fn condensed_fits_and_solution_heats_reproduce_their_sources() {
    let ledger = Ledger::builtin().unwrap();
    let value = |id: &str| ledger.property(id).unwrap().values[0];
    let th = nitric_thermo().unwrap();
    for (computed, id) in [
        (
            th.sodium_nitrate_molar(298.15).unwrap(),
            "nitric.nasa.sodium_nitrate.formation_enthalpy",
        ),
        (
            th.sodium_sulfate_molar(298.15).unwrap(),
            "nitric.nasa.sodium_sulfate.formation_enthalpy",
        ),
        (
            th.sulfuric_liquid_molar(298.15).unwrap(),
            "nitric.nasa.sulfuric_acid_liquid.formation_enthalpy",
        ),
    ] {
        assert!(
            (computed - value(id)).abs() < 0.05,
            "{id}: {computed} against {}",
            value(id)
        );
    }
    // The steps between the phases are the transition heats of the report.
    let step = |f: &dyn Fn(f64) -> f64, t: f64| f(t + 1e-7) - f(t);
    let nitrate = |t: f64| th.sodium_nitrate_molar(t).unwrap();
    assert!((step(&nitrate, 579.6) - 15_050.0).abs() < 1.0);
    let sulfate = |t: f64| th.sodium_sulfate_molar(t).unwrap();
    for (t, heat) in [(458.0, 300.0), (514.0, 10_900.0), (1157.0, 23_500.0)] {
        assert!((step(&sulfate, t) - heat).abs() < 1.0, "{t} K");
    }
    // NBS C500 heats of solution, kcal/mol of the liquid acid.
    let kcal = 4184.0;
    assert!((th.sulfuric_solution_heat(1.0) - (-200.62 + 193.91) * kcal).abs() < 1e-6);
    assert!((th.nitric_solution_heat(5.0) - (-48.270 + 41.404) * kcal).abs() < 1e-6);
    assert!((th.nitric_solution_heat(1e6) - (-49.355 + 41.404) * kcal).abs() < 1e-6);
    // NaHSO4: NBS heat of formation; Cp the mean of Na2SO4 and H2SO4.
    assert!((th.sodium_hydrogen_sulfate_formation + 269.2 * kcal).abs() < 1e-6);
    assert!((th.sodium_hydrogen_sulfate_cp - 133.31).abs() < 0.01);
}

#[test]
fn oxides_reach_both_equilibria() {
    let th = nitric_thermo().unwrap();
    // Literature Kp of 2 NO2 <=> N2O4 at 298 K is near 7 per bar.
    let k = th.ln_k_dimer(298.15).unwrap().exp();
    assert!((5.0..9.0).contains(&k), "{k}");
    let gas = Mixture::of(&[
        (Species::Nitrogen, 0.8),
        (Species::Oxygen, 0.05),
        (Species::NitricOxide, 0.1),
    ]);
    for t in [298.15, 423.15, 700.0] {
        let out = equilibrate(&gas, t, 0.0).unwrap();
        let p = |n: f64| n / out.total() * ATM_PA / STANDARD_PA;
        let (no, o2, no2, n2o4) = (
            p(out.nitric_oxide),
            p(out.oxygen),
            p(out.nitrogen_dioxide),
            p(out.dinitrogen_tetroxide),
        );
        let oxidation = (no2 / (no * o2.sqrt())).ln() - th.ln_k_oxidation(t).unwrap();
        let dimer = (n2o4 / (no2 * no2)).ln() - th.ln_k_dimer(t).unwrap();
        assert!(oxidation.abs() < 1e-6, "{t}: {oxidation}");
        assert!(dimer.abs() < 1e-6, "{t}: {dimer}");
        same_elements(
            &gas.element_mol(&el()).unwrap(),
            &out.element_mol(&el()).unwrap(),
        );
    }
}

#[test]
fn partial_pressures_follow_the_ict_table() {
    let check = |w: f64, t: f64, acid: f64, water: f64| {
        let (a, b) = partial_pressures(w, t).unwrap();
        assert!((a - acid * MMHG).abs() < 1e-6 * MMHG, "{w} {t}: {a}");
        assert!((b - water * MMHG).abs() < 1e-6 * MMHG, "{w} {t}: {b}");
    };
    check(0.60, 298.15, 1.21, 7.7);
    check(0.90, 298.15, 27.0, 1.0);
    check(0.20, 373.15, 1.87, 675.0);
    check(1.00, 298.15, 57.0, 0.0);
    // Pure water.
    let (a, b) = partial_pressures(0.0, 298.15).unwrap();
    assert_eq!(a, 0.0);
    assert!((b - 3160.0).abs() < 30.0, "{b}");
    // Between the nodes, between the neighbours.
    let (a, b) = partial_pressures(0.575, 300.0).unwrap();
    let low = partial_pressures(0.55, 298.15).unwrap();
    let high = partial_pressures(0.60, 303.15).unwrap();
    assert!(a > low.0 && a < high.0);
    assert!(b < partial_pressures(0.55, 303.15).unwrap().1 && b > 0.0);
    assert_eq!(code(partial_pressures(0.5, 410.0)), "temperature_range");
    assert_eq!(code(partial_pressures(1.1, 298.15)), "composition_range");
}

#[test]
fn densities_follow_the_ict_table_and_invert() {
    for (w, t, d) in [
        (0.50, 293.15, 1310.0),
        (0.92, 288.15, 1496.0),
        (0.01, 298.15, 1002.41),
        (1.00, 278.15, 1540.2),
    ] {
        let got = density_kg_per_m3(w, t).unwrap();
        assert!((got - d).abs() < 1e-6, "{w} {t}: {got}");
        let back = mass_fraction_from_density(got, t).unwrap();
        assert!((back - w).abs() < 1e-6, "{w}: {back}");
    }
    // The extrapolation to pure water.
    let water = density_kg_per_m3(0.0, 293.15).unwrap();
    assert!((water - 998.2).abs() < 0.1, "{water}");
    assert_eq!(code(density_kg_per_m3(0.5, 313.15)), "temperature_range");
    assert_eq!(
        code(mass_fraction_from_density(1700.0, 293.15)),
        "composition_range"
    );
}

#[test]
fn retort_conserves_and_follows_its_stages() {
    let el = el();
    for (pot_k, progress) in [(423.15, 0.0), (473.15, 0.5), (523.15, 1.0), (553.15, 1.0)] {
        let input = retort(0.838, pot_k);
        let r = distil(&input, &el).unwrap();
        assert!((r.second_stage_progress - progress).abs() < 1e-12);
        assert!((r.first_stage_mol - 0.838).abs() < 1e-12);
        assert!((r.second_stage_mol - progress * 0.162).abs() < 1e-12);
        let decomposed = 0.01 * r.first_stage_mol + 0.10 * r.second_stage_mol;
        assert!((r.decomposed_mol - decomposed).abs() < 1e-12);
        let mut before = input.nitre.element_mol(&el).unwrap();
        add(&mut before, input.acid.element_mol(&el).unwrap());
        let mut after = r.distillate.element_mol(&el).unwrap();
        add(&mut after, r.cake.element_mol(&el).unwrap());
        add(&mut after, r.off_gas.element_mol(&el).unwrap());
        same_elements(&before, &after);
        assert!(r.pot_heat_j > 0.0 && r.condenser_heat_j > 0.0);
        // The heat is what the products hold over the charge.
        let th = nitric_thermo().unwrap();
        let held = th.nitre_cake(&r.cake, pot_k).unwrap()
            + th.nitric_solution(&r.distillate, input.condenser_k)
                .unwrap()
            + th.gas(&r.off_gas, input.condenser_k).unwrap();
        let given = th.soda_nitre(&input.nitre, 298.15).unwrap()
            + th.sulfuric_solution(&input.acid, 298.15).unwrap()
            + r.pot_heat_j
            - r.condenser_heat_j;
        assert!((held - given).abs() < 1e-6, "{held} {given}");
    }
    // With acid to spare only the first stage runs and the cake keeps acid.
    let r = distil(&retort(1.2, 523.15), &el).unwrap();
    assert_eq!(r.second_stage_mol, 0.0);
    assert!((r.cake.sulfuric_acid - 0.2).abs() < 1e-12);
    // A hotter pot gets more acid out of the same nitre, losing more to
    // decomposition.
    let cool = distil(&retort(0.838, 433.15), &el).unwrap();
    let hot = distil(&retort(0.838, 513.15), &el).unwrap();
    assert!(hot.distillate.nitric_acid > cool.distillate.nitric_acid);
    assert!(hot.decomposed_mol > cool.decomposed_mol);
}

#[test]
fn retort_beside_the_five_weeks_at_gretna() {
    // PP pp.62-64: five weeks to 1918-03-02: 1.374 t NaNO3 and 1.330 t
    // H2SO4 (both pure) per t HNO3; the nitre cake held 28.43 % free
    // sulfuric acid by analysis (31.45 % by the works' calculation). Not
    // fitted to; see docs/process/HP1e.md for how far it is a check.
    let el = el();
    let input = retort(0.838, 523.15);
    let r = distil(&input, &el).unwrap();
    let acid_kg = r.distillate.nitric_acid * m("HNO3");
    let nitre = input.nitre.sodium_nitrate * m("NaNO3") / acid_kg;
    let sulfuric = input.acid.sulfuric_acid * m("H2SO4") / acid_kg;
    let free = r.cake.free_acid_fraction(&el).unwrap();
    let strength = r.distillate.mass_fraction(&el).unwrap();
    let heat_gj_per_t = r.pot_heat_j / acid_kg / 1e6;
    println!(
        "retort: NaNO3 {nitre:.3} t/t, H2SO4 {sulfuric:.3} t/t, cake free acid {:.2} %, distillate {:.1} %, pot heat {heat_gj_per_t:.2} GJ/t",
        100.0 * free,
        100.0 * strength
    );
    assert!((nitre - 1.374).abs() < 0.03, "{nitre}");
    assert!((sulfuric - 1.330).abs() < 0.03, "{sulfuric}");
    assert!((0.28..0.33).contains(&free), "{free}");
    assert!((0.85..0.92).contains(&strength), "{strength}");
    assert!((1.0..2.5).contains(&heat_gj_per_t), "{heat_gj_per_t}");
}

#[test]
fn retort_refuses_outside_its_ranges() {
    let el = el();
    for pot_k in [392.0, 555.0, f64::NAN] {
        assert_eq!(
            code(distil(&retort(0.838, pot_k), &el)),
            "temperature_range"
        );
    }
    let mut input = retort(0.838, 473.15);
    input.condenser_k = 318.15;
    assert_eq!(code(distil(&input, &el)), "temperature_range");
    let mut input = retort(0.838, 473.15);
    input.acid.water = 5.0;
    assert_eq!(code(distil(&input, &el)), "composition_range");
    let mut input = retort(0.838, 473.15);
    input.nitre.sodium_nitrate = 0.0;
    assert_eq!(code(distil(&input, &el)), "input");
    let mut input = retort(0.838, 473.15);
    input.nitre.water = -1.0;
    assert_eq!(code(distil(&input, &el)), "input");
}

#[test]
fn oxidation_conserves_elements_and_energy() {
    let el = el();
    let th = nitric_thermo().unwrap();
    for (fraction, heating, selectivity) in [
        (0.11, Heating::Unheated, 0.88),
        (0.09, Heating::Preheated { feed_k: 473.15 }, 0.92),
        (0.10, Heating::Electric { gauze_k: 1073.15 }, 0.92),
    ] {
        let input = oxidation(fraction, heating);
        let r = oxidize(&input, &el).unwrap();
        assert_eq!(r.yield_to_nitric_oxide, selectivity);
        assert!((r.hot_gas.nitric_oxide - selectivity * fraction).abs() < 1e-12);
        assert!((1023.15..=1123.15).contains(&r.gauze_k), "{}", r.gauze_k);
        let mut feed = air(input.air_mol).unwrap();
        feed.ammonia += input.ammonia_mol;
        let mut after = r.gas.element_mol(&el).unwrap();
        add(
            &mut after,
            NitricAcidSolution {
                nitric_acid: 0.0,
                water: r.condensed_water_mol,
            }
            .element_mol(&el)
            .unwrap(),
        );
        same_elements(&feed.element_mol(&el).unwrap(), &after);
        // Feed enthalpy, plus the preheat and the electric heat, is what the
        // hot gas holds.
        let cold = th.gas(&feed, 298.15).unwrap();
        let hot = th.gas(&r.hot_gas, r.gauze_k).unwrap();
        assert!((cold + r.preheat_heat_j + r.electric_heat_j - hot).abs() < 1e-3);
        let out = th.gas(&r.gas, 298.15).unwrap()
            + r.condensed_water_mol * th.liquid_water_molar(298.15).unwrap();
        assert!((hot - out - r.cooling_heat_j).abs() < 1e-6);
        assert!(r.cooling_heat_j > 0.0);
        // Almost all of the NO is oxidized once cooled with oxygen to spare.
        assert!(r.gas.nitric_oxide < 1e-4 * r.gas.nitrogen_oxide_n());
    }
}

#[test]
fn oxidation_refuses_outside_its_ranges() {
    let el = el();
    let run = |f: f64, h: Heating| code(oxidize(&oxidation(f, h), &el));
    assert_eq!(run(0.075, Heating::Unheated), "composition_range");
    assert_eq!(run(0.125, Heating::Unheated), "explosive_mixture");
    // Adiabatic gauze temperatures outside 750-850 C.
    assert_eq!(run(0.09, Heating::Unheated), "temperature_range");
    assert_eq!(run(0.12, Heating::Unheated), "temperature_range");
    assert_eq!(
        run(0.10, Heating::Preheated { feed_k: 640.0 }),
        "temperature_range"
    );
    assert_eq!(
        run(0.10, Heating::Electric { gauze_k: 1173.15 }),
        "temperature_range"
    );
    // The mixture alone burns hotter than the chosen gauze.
    assert_eq!(
        run(0.12, Heating::Electric { gauze_k: 1123.15 }),
        "temperature_range"
    );
    let mut input = oxidation(0.10, Heating::Electric { gauze_k: 1073.15 });
    input.cooled_k = 333.15;
    assert_eq!(code(oxidize(&input, &el)), "temperature_range");
    input.cooled_k = 298.15;
    input.ammonia_mol = 0.0;
    assert_eq!(code(oxidize(&input, &el)), "input");
}

#[test]
fn towers_take_more_with_more_towers_and_keep_the_strength_limit() {
    let el = el();
    let expected = [0.5, 0.75, 0.875, 0.9375, 0.96875, 0.97, 0.97, 0.97];
    for (k, e) in expected.iter().enumerate() {
        assert!((tower_efficiency(k as u32 + 1).unwrap() - e).abs() < 1e-12);
    }
    assert_eq!(code(tower_efficiency(0)), "towers_range");
    assert_eq!(code(tower_efficiency(9)), "towers_range");
    let mut last = 0.0;
    for count in 1..=6 {
        let input = towers(count, 0.5, 298.15, 0.2);
        let r = absorb(&input, &el).unwrap();
        assert!(r.acid.nitric_acid > last);
        last = r.acid.nitric_acid;
        let mut before = input.gas.amounts.element_mol(&el).unwrap();
        add(&mut before, air(0.2).unwrap().element_mol(&el).unwrap());
        add(&mut before, input.absorbent.element_mol(&el).unwrap());
        let mut after = r.acid.element_mol(&el).unwrap();
        add(&mut after, r.tail.amounts.element_mol(&el).unwrap());
        same_elements(&before, &after);
        assert!(r.cooling_heat_j > 0.0);
        // The tail carries acid and water at the liquid's pressures.
        let (pa, pw) = partial_pressures(r.acid_mass_fraction, 298.15).unwrap();
        let y = |n: f64| n / r.tail.amounts.total() * ATM_PA;
        assert!((y(r.tail.amounts.nitric_acid) - pa).abs() < 1e-3);
        assert!((y(r.tail.amounts.water) - pw).abs() < 1e-3);
    }
    // 50 % with ordinary water, 65 % with water at 10 C or colder.
    assert_eq!(
        code(absorb(&towers(6, 0.3, 298.15, 0.2), &el)),
        "acid_too_strong"
    );
    let cold = absorb(&towers(6, 0.2, 283.15, 0.2), &el).unwrap();
    assert!(cold.acid_mass_fraction > 0.5 && cold.acid_mass_fraction <= 0.65);
    assert_eq!(
        code(absorb(&towers(6, 0.2, 284.15, 0.2), &el)),
        "acid_too_strong"
    );
    // Without more air the oxygen of this gas runs out.
    assert_eq!(
        code(absorb(&towers(8, 0.5, 298.15, 0.0), &el)),
        "oxygen_short"
    );
    assert_eq!(
        code(absorb(&towers(3, 0.5, 323.15, 0.2), &el)),
        "temperature_range"
    );
    assert_eq!(code(absorb(&towers(3, 0.0, 298.15, 0.2), &el)), "input");
    let mut input = towers(3, 0.5, 298.15, 0.2);
    input.gas.amounts = air(1.0).unwrap();
    assert_eq!(code(absorb(&input, &el)), "no_nitrogen_oxides");
    input.gas.amounts.ammonia = 0.1;
    input.gas.amounts.nitric_oxide = 0.1;
    assert_eq!(code(absorb(&input, &el)), "composition_range");
}

#[test]
fn soda_tower_takes_what_can_pair() {
    let el = el();
    let tail = absorb(&towers(3, 0.5, 298.15, 0.2), &el).unwrap().tail;
    let input = SodaInput {
        gas: tail.clone(),
        liquor: SodaLiquor {
            sodium_carbonate: 0.05,
            water: 3.0,
            ..Default::default()
        },
        liquor_k: 298.15,
    };
    let r = soda_tower(&input, &el).unwrap();
    let oxides = tail.amounts.nitrogen_oxide_n();
    assert!((r.absorbed_n_mol - oxides).abs() < 1e-12 + tail.amounts.nitric_oxide);
    assert!((r.liquor.sodium_nitrite + r.liquor.sodium_nitrate - r.absorbed_n_mol).abs() < 1e-12);
    let mut before = tail.amounts.element_mol(&el).unwrap();
    add(&mut before, input.liquor.element_mol(&el).unwrap());
    let mut after = r.gas.amounts.element_mol(&el).unwrap();
    add(&mut after, r.liquor.element_mol(&el).unwrap());
    same_elements(&before, &after);
    assert!(r.cooling_heat_j > 0.0);
    // Equal NO and NO2 give nitrite only.
    let mut gas = Mixture::of(&[(Species::Nitrogen, 1.0)]);
    gas.nitric_oxide = 0.01;
    gas.nitrogen_dioxide = 0.01;
    let pair = soda_tower(
        &SodaInput {
            gas: GasLot {
                amounts: gas,
                temperature_k: 298.15,
            },
            ..input.clone()
        },
        &el,
    )
    .unwrap();
    assert!((pair.liquor.sodium_nitrite - 0.02).abs() < 1e-12);
    assert_eq!(pair.liquor.sodium_nitrate, 0.0);
    // NO alone passes.
    gas.nitrogen_dioxide = 0.0;
    assert_eq!(
        code(soda_tower(
            &SodaInput {
                gas: GasLot {
                    amounts: gas,
                    temperature_k: 298.15,
                },
                ..input.clone()
            },
            &el
        )),
        "no_nitrogen_oxides"
    );
    let mut short = input.clone();
    short.liquor.sodium_carbonate = 0.001;
    assert_eq!(code(soda_tower(&short, &el)), "soda_short");
    let mut thick = input;
    thick.liquor.water = 1.0;
    assert_eq!(code(soda_tower(&thick, &el)), "composition_range");
}

#[test]
fn the_nitrogen_is_all_accounted_for() {
    let el = el();
    let ox = oxidize(&oxidation(0.11, Heating::Unheated), &el).unwrap();
    let mut input = towers(4, 0.4, 298.15, 0.25);
    input.gas = GasLot {
        amounts: ox.gas,
        temperature_k: 298.15,
    };
    let acid = absorb(&input, &el).unwrap();
    let soda = soda_tower(
        &SodaInput {
            gas: acid.tail.clone(),
            liquor: SodaLiquor {
                sodium_carbonate: 0.05,
                water: 3.0,
                ..Default::default()
            },
            liquor_k: 298.15,
        },
        &el,
    )
    .unwrap();
    let n = |map: BTreeMap<String, f64>| map.get("N").copied().unwrap_or(0.0);
    let total = n(acid.acid.element_mol(&el).unwrap())
        + n(soda.liquor.element_mol(&el).unwrap())
        + n(soda.gas.amounts.element_mol(&el).unwrap());
    let from = 0.11 + n(air(0.89 + 0.25).unwrap().element_mol(&el).unwrap());
    assert!((total - from).abs() < 1e-9, "{total} {from}");
    // The oxides could stand in for a chamber's nitre pot, 1 NaNO3 per N.
    let same = nitre_equivalent(&ox.gas, &el).unwrap();
    assert!((same.nitrogen_oxide_n_mol - 0.88 * 0.11).abs() < 1e-12);
    assert!((same.sodium_nitrate_kg - 0.88 * 0.11 * m("NaNO3")).abs() < 1e-12);
}

#[test]
fn runs_are_deterministic_and_round_trip() {
    let el = el();
    let input = retort(0.9, 493.15);
    let a = distil(&input, &el).unwrap();
    assert_eq!(a, distil(&input, &el).unwrap());
    let text = serde_json::to_string(&(input, &a)).unwrap();
    let (again, result): (RetortInput, RetortResult) = serde_json::from_str(&text).unwrap();
    assert_eq!(again, input);
    assert_eq!(result, a);
    assert_eq!(serde_json::to_string(&(again, result)).unwrap(), text);
    let ox = oxidation(0.10, Heating::Preheated { feed_k: 373.15 });
    let b = oxidize(&ox, &el).unwrap();
    assert_eq!(b, oxidize(&ox, &el).unwrap());
    let text = serde_json::to_string(&(ox, &b)).unwrap();
    let (again, result): (OxidationInput, OxidationResult) = serde_json::from_str(&text).unwrap();
    assert_eq!((again, &result), (ox, &b));
    let t = towers(5, 0.5, 293.15, 0.2);
    let c = absorb(&t, &el).unwrap();
    assert_eq!(c, absorb(&t, &el).unwrap());
    let text = serde_json::to_string(&(&t, &c)).unwrap();
    let (again, result): (TowerInput, TowerResult) = serde_json::from_str(&text).unwrap();
    assert_eq!((&again, &result), (&t, &c));
    for r in Refusal::ALL {
        assert_eq!(Refusal::from_code(r.code()), Some(r));
    }
}
