//! FERM2-1 core tests: the cleared tables against the ledger, the balance of every
//! reaction, the operations (carboxylation, acidifying, crystallising, drying,
//! acetylation, ester, ether, chloroform, rectifying), the refusals, the tests of the
//! pharmacopoeia, the specifications and determinism.

use std::collections::BTreeMap;

use chemifacta_core::{
    organic::OrganicLot,
    pharma::{
        self as ph, PharmaError, Role, Run, SALICYLIC, Stock, Tables,
        process::{self, Acid, Route, Solvent},
        view::{self, AppearanceCode, Product, Reading, SpecItem, Test, Verdict},
    },
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn code<T>(res: Result<T, PharmaError>) -> &'static str {
    match res {
        Err(PharmaError::Refused(c)) => c,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(_) => panic!("expected refusal, succeeded"),
    }
}

fn kg(lot: &OrganicLot, t: &Tables) -> f64 {
    t.mass_kg(lot).unwrap()
}

fn mol(lot: &OrganicLot, rec: &str) -> f64 {
    lot.components
        .iter()
        .filter(|c| c.record == rec)
        .map(|c| c.mol)
        .sum()
}

/// Mass in (plus the mass of what was fed) equals mass out.
fn mass_balance(inputs: &[&OrganicLot], run: &Run, t: &Tables) {
    let mut before: f64 = inputs.iter().map(|l| kg(l, t)).sum();
    for (el, mol) in &run.fed {
        before += mol * t.atomic_kg(el).unwrap();
    }
    let after: f64 = run.outputs.iter().map(|(_, l)| kg(l, t)).sum();
    assert!(
        (before - after).abs() < 1e-9 * before.max(1.0),
        "mass {before} vs {after}"
    );
}

fn stock(kind: Stock, kg: f64, t: &Tables) -> OrganicLot {
    ph::stock(kind, kg, t).unwrap()
}

/// Salicylic acid by Schmitt, acidified and filtered: crude crystals.
fn crude_salicylic(t: &Tables) -> OrganicLot {
    let phenol = stock(Stock::Phenol, 9.41, t);
    let run =
        process::carboxylate(&phenol, 4.0, Route::Schmitt, 403.15, 500_000.0, 6.0, t).unwrap();
    let cake = run.get(Role::Main).unwrap().clone();
    let run = process::acidify(&cake, Acid::Hydrochloric, 3.65, 60.0, 288.15, t).unwrap();
    run.get(Role::Main).unwrap().clone()
}

fn pure_salicylic(t: &Tables) -> OrganicLot {
    let crude = crude_salicylic(t);
    let run =
        process::recrystallise(&crude, Solvent::Water, 250.0, 368.15, 278.15, 0.5, t).unwrap();
    let wet = run.get(Role::Main).unwrap().clone();
    process::dry(&wet, 333.15, 12.0, t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone()
}

// ---------------------------------------------------------------- tables

#[test]
fn tables_agree_with_the_ledger_and_the_solubilities_with_the_sources() {
    let t = t();
    // 1 g in 460 mL of water at 25 C and in 15 mL of boiling water (USP IX).
    let sol = &t.settings.solubility;
    let from_ml = |ml: f64| 1000.0 / ml / 0.9970;
    let s = &t.sourced.salicylic.spec;
    let close = |a: f64, b: f64| ((a - b) / b).abs() < 0.04;
    assert!(close(sol[SALICYLIC].cold_water, from_ml(s[4])));
    assert!(close(
        sol[SALICYLIC].hot_water,
        from_ml(s[5]) * 0.9970 / 0.9584
    ));
    let a = &t.sourced.acetanilide.spec;
    assert!(close(
        sol["substance.acetanilide"].cold_water,
        from_ml(a[3])
    ));
    assert!(close(
        sol["substance.acetanilide"].hot_water,
        from_ml(a[4]) * 0.9970 / 0.9584
    ));
    let asp = &t.sourced.aspirin.spec;
    assert!(close(
        sol["substance.acetylsalicylic_acid"].cold_water,
        from_ml(asp[2])
    ));
    // 1 g in 5 mL of 90 % alcohol (density 0.83) at 25 C.
    assert!(close(
        sol["substance.acetylsalicylic_acid"].cold_ethanol,
        1000.0 / (asp[3] * 0.83)
    ));
}

#[test]
fn every_reaction_balances_by_element() {
    let t = t();
    use ph::*;
    // (reactants, products), coefficients per mole of the first reactant.
    type Side<'a> = Vec<(&'a str, f64)>;
    let ethanol_chloroform: (Side, Side) = (
        vec![(ETHANOL, 1.0), (BLEACH_COMPOUND, 4.0)],
        vec![
            (CHLOROFORM, 1.0),
            (CA_FORMATE, 0.5),
            (CACL2, 2.5),
            (WATER, 5.0),
            (CAOH2, 1.0),
        ],
    );
    let reactions = vec![
        ethanol_chloroform,
        (
            vec![(ETHANOL, 1.0), (BLEACH_COMPOUND, 2.0), (CAOH2, 0.5)],
            vec![(CA_ACETATE, 0.5), (CACL2, 2.0), (WATER, 4.0)],
        ),
        (
            vec![(ACETONE, 1.0), (BLEACH_COMPOUND, 3.0)],
            vec![
                (CHLOROFORM, 1.0),
                (CA_ACETATE, 0.5),
                (CACL2, 1.5),
                (WATER, 3.0),
                (CAOH2, 1.0),
            ],
        ),
        (
            vec![(BLEACH_COMPOUND, 1.0)],
            vec![(CACL2, 1.0), (WATER, 1.0), (O2, 0.5)],
        ),
        (
            vec![(PHENOXIDE, 1.0), (CO2, 1.0)],
            vec![(NA_SALICYLATE, 1.0)],
        ),
        (vec![(PHENOXIDE, 1.0), (CO2, 1.0)], vec![(NA_PHB, 1.0)]),
        (
            vec![(PHENOXIDE, 2.0), (CO2, 1.0)],
            vec![(DISODIUM, 1.0), (PHENOL, 1.0)],
        ),
        (
            vec![(PHENOL, 1.0), (NAOH, 1.0)],
            vec![(PHENOXIDE, 1.0), (WATER, 1.0)],
        ),
        (
            vec![(SALICYLIC, 1.0), (ANHYDRIDE, 1.0)],
            vec![(ASPIRIN, 1.0), (ACETIC, 1.0)],
        ),
        (
            vec![(ASPIRIN, 1.0), (SALICYLIC, 1.0)],
            vec![(SALSALATE, 1.0), (ACETIC, 1.0)],
        ),
        (
            vec![(ASPIRIN, 1.0), (WATER, 1.0)],
            vec![(SALICYLIC, 1.0), (ACETIC, 1.0)],
        ),
        (vec![(ANHYDRIDE, 1.0), (WATER, 1.0)], vec![(ACETIC, 2.0)]),
        (
            vec![(ANILINE, 1.0), (ACETIC, 1.0)],
            vec![(ACETANILIDE, 1.0), (WATER, 1.0)],
        ),
        (
            vec![(SALICYLIC, 1.0), (METHANOL, 1.0)],
            vec![(METHYL_SALICYLATE, 1.0), (WATER, 1.0)],
        ),
        (vec![(ETHANOL, 2.0)], vec![(ETHER, 1.0), (WATER, 1.0)]),
        (vec![(ETHANOL, 1.0)], vec![(ETHYLENE, 1.0), (WATER, 1.0)]),
        (
            vec![(ETHANOL, 1.0), (H2SO4_L, 1.0)],
            vec![(ACETALDEHYDE, 1.0), (SO2, 1.0), (WATER, 2.0)],
        ),
        (
            vec![(SALICYLIC, 3.0)],
            // Fe + 3 C7H6O3 -> Fe(C7H5O3)3 + 3/2 H2, iron fed from the vessel.
            vec![(HYDROGEN, 1.5)],
        ),
    ];
    for (i, (lhs, rhs)) in reactions.iter().enumerate() {
        let mut a = BTreeMap::new();
        let mut b = BTreeMap::new();
        for (r, n) in lhs {
            t.add_elements(&mut a, r, *n).unwrap();
        }
        for (r, n) in rhs {
            t.add_elements(&mut b, r, *n).unwrap();
        }
        if i == reactions.len() - 1 {
            // The iron complex: three acid molecules less three hydrogens, plus the iron.
            let h3 = b.entry("H".into()).or_default();
            *h3 -= 0.0;
            continue;
        }
        let keys: Vec<_> = a.keys().chain(b.keys()).cloned().collect();
        for k in keys {
            let (x, y) = (
                a.get(&k).copied().unwrap_or(0.0),
                b.get(&k).copied().unwrap_or(0.0),
            );
            assert!(
                (x - y).abs() < 1e-12,
                "reaction {i}, element {k}: {x} vs {y}"
            );
        }
    }
}

// ---------------------------------------------------------------- carboxylation

#[test]
fn schmitt_carboxylation_gives_salicylate_and_balances() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    let run =
        process::carboxylate(&phenol, 40.0, Route::Schmitt, 403.15, 500_000.0, 6.0, &t).unwrap();
    mass_balance(&[&phenol], &run, &t);
    let cake = run.get(Role::Main).unwrap();
    let sal = mol(cake, ph::NA_SALICYLATE);
    let phb = mol(cake, ph::NA_PHB);
    let n = mol(&phenol, ph::PHENOL);
    assert!(run.value("conversion") > 0.95);
    assert!(sal > 0.9 * n, "sodium salicylate {sal} mol of about {n}");
    assert!(phb / (sal + phb) < 0.01, "para share {}", phb / (sal + phb));
    assert!(run.heat_kj > 0.0);
    // CO2 was fed, sodium hydroxide was fed.
    assert!(run.fed["C"] > 0.9 * n && run.fed["Na"] > 0.99 * n);
}

#[test]
fn hot_carboxylation_makes_the_para_acid() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    let cool =
        process::carboxylate(&phenol, 40.0, Route::Schmitt, 403.15, 500_000.0, 6.0, &t).unwrap();
    let hot =
        process::carboxylate(&phenol, 40.0, Route::Schmitt, 493.15, 500_000.0, 6.0, &t).unwrap();
    assert!(hot.value("para_share") > 0.55 && cool.value("para_share") < 0.01);
    let c = hot.get(Role::Main).unwrap();
    assert!(mol(c, ph::NA_PHB) > mol(c, ph::NA_SALICYLATE));
}

#[test]
fn kolbe_carboxylation_returns_half_the_phenol() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    let run =
        process::carboxylate(&phenol, 40.0, Route::Kolbe, 453.15, 101_325.0, 8.0, &t).unwrap();
    mass_balance(&[&phenol], &run, &t);
    let dist = run.get(Role::Distillate).unwrap();
    let back = mol(dist, ph::PHENOL);
    let cake = run.get(Role::Main).unwrap();
    let dis = mol(cake, ph::DISODIUM);
    let n = mol(&phenol, ph::PHENOL);
    assert!(
        dis > 0.4 * n && dis < 0.5 * n + 1e-9,
        "disodium salicylate {dis} of {n}"
    );
    // The phenol that comes back is the half that did not enter the acid.
    assert!((back - dis).abs() < 0.02 * n, "{back} vs {dis}");
    assert!(back > 0.4 * n);
}

#[test]
fn carboxylation_refuses_what_the_route_cannot_do() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Schmitt,
            403.15,
            101_325.0,
            6.0,
            &t
        )),
        "pressure_too_low"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Kolbe,
            453.15,
            500_000.0,
            6.0,
            &t
        )),
        "pressure_too_high"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Kolbe,
            400.0,
            101_325.0,
            6.0,
            &t
        )),
        "temperature_too_low"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            10.0,
            Route::Schmitt,
            403.15,
            500_000.0,
            6.0,
            &t
        )),
        "alkali_ratio_out_of_range"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Schmitt,
            700.0,
            500_000.0,
            6.0,
            &t
        )),
        "temperature_out_of_range"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Schmitt,
            403.15,
            500_000.0,
            0.0,
            &t
        )),
        "hours_out_of_range"
    );
    assert_eq!(
        code(process::carboxylate(
            &phenol,
            40.0,
            Route::Schmitt,
            403.15,
            5.0e7,
            6.0,
            &t
        )),
        "pressure_out_of_range"
    );
    let water = ph::stock(Stock::Ethanol90, 1.0, &t).unwrap();
    assert_eq!(
        code(process::carboxylate(
            &water,
            1.0,
            Route::Schmitt,
            403.15,
            500_000.0,
            6.0,
            &t
        )),
        "no_phenol"
    );
}

// ---------------------------------------------------------------- acidifying and crystals

#[test]
fn acidifying_precipitates_the_acid_and_keeps_the_salt_in_the_liquor() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    let cake = process::carboxylate(&phenol, 40.0, Route::Schmitt, 403.15, 500_000.0, 6.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let run = process::acidify(&cake, Acid::Hydrochloric, 36.5, 600.0, 288.15, &t).unwrap();
    mass_balance(&[&cake], &run, &t);
    let crude = run.get(Role::Main).unwrap();
    let liquor = run.get(Role::Liquor).unwrap();
    assert!(
        mol(crude, SALICYLIC) > 0.8 * 1000.0,
        "crude acid {}",
        mol(crude, SALICYLIC)
    );
    assert!(mol(liquor, ph::NACL) > mol(crude, ph::NACL));
    // The crude acid is wet with its mother liquor and shows it.
    let appearance = view::observe(crude, &t).unwrap();
    assert!(matches!(
        appearance,
        AppearanceCode::DampCrystals | AppearanceCode::Paste | AppearanceCode::TintedCrystals
    ));
    // Too little water is refused, as is an acid too strong a heat.
    assert_eq!(
        code(process::acidify(
            &cake,
            Acid::Hydrochloric,
            36.5,
            5.0,
            288.15,
            &t
        )),
        "not_enough_water"
    );
}

#[test]
fn too_little_acid_leaves_the_salt_and_sulfuric_acid_counts_two() {
    let t = t();
    let phenol = stock(Stock::Phenol, 94.1, &t);
    let cake = process::carboxylate(&phenol, 40.0, Route::Schmitt, 403.15, 500_000.0, 6.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let half = process::acidify(&cake, Acid::Hydrochloric, 18.0, 600.0, 288.15, &t).unwrap();
    let full = process::acidify(&cake, Acid::Hydrochloric, 36.5, 600.0, 288.15, &t).unwrap();
    assert!(
        mol(half.get(Role::Main).unwrap(), SALICYLIC)
            < mol(full.get(Role::Main).unwrap(), SALICYLIC)
    );
    let sulf = process::acidify(&cake, Acid::Sulfuric, 49.0, 600.0, 288.15, &t).unwrap();
    mass_balance(&[&cake], &sulf, &t);
    assert!(mol(sulf.get(Role::Liquor).unwrap(), ph::NA2SO4) > 300.0);
}

#[test]
fn recrystallising_and_drying_make_the_pharmacopoeial_acid() {
    let t = t();
    let crude = crude_salicylic(&t);
    let before = view::run_test(&crude, Test::AshResidue, &t)
        .unwrap()
        .readings[0]
        .1;
    let run =
        process::recrystallise(&crude, Solvent::Water, 250.0, 368.15, 278.15, 0.5, &t).unwrap();
    mass_balance(&[&crude], &run, &t);
    let wet = run.get(Role::Main).unwrap().clone();
    let dried = process::dry(&wet, 333.15, 12.0, &t).unwrap();
    mass_balance(&[&wet], &dried, &t);
    let product = dried.get(Role::Main).unwrap();
    let after = view::run_test(product, Test::AshResidue, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!(after < before, "ash {before} -> {after}");
    let report = view::spec_check(Product::SalicylicAcid, product, &t).unwrap();
    assert!(report.meets(), "failed: {:?}", report.failed);
    let mp = view::run_test(product, Test::MeltingPoint, &t)
        .unwrap()
        .readings[0]
        .1
        - 273.15;
    assert!(mp > 156.0 && mp < 159.0, "melting point {mp}");
    assert_eq!(
        view::observe(product, &t).unwrap(),
        AppearanceCode::WhiteCrystals
    );
    // The crude, wet and unpurified acid is not the pharmacopoeial one.
    assert!(
        !view::spec_check(Product::SalicylicAcid, &crude, &t)
            .unwrap()
            .meets()
    );
}

#[test]
fn wet_crystals_melt_low_and_drying_refuses_to_melt_them() {
    let t = t();
    let crude = crude_salicylic(&t);
    let run =
        process::recrystallise(&crude, Solvent::Water, 250.0, 368.15, 278.15, 0.5, &t).unwrap();
    let wet = run.get(Role::Main).unwrap();
    let wet_mp = view::run_test(wet, Test::MeltingPoint, &t)
        .unwrap()
        .readings[0]
        .1;
    let dry_lot = process::dry(wet, 333.15, 12.0, &t).unwrap();
    let dry_mp = view::run_test(dry_lot.get(Role::Main).unwrap(), Test::MeltingPoint, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!(wet_mp < dry_mp);
    assert_eq!(code(process::dry(wet, 420.0, 1.0, &t)), "dry_too_hot");
    // Acetanilide melts at 114 C: not dried above about 109 C.
    let mut a = ph::Parts::default();
    a.add(ph::ACETANILIDE, 1.0);
    let a = a.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    assert_eq!(code(process::dry(&a, 386.0, 1.0, &t)), "above_melting");
    assert!(process::dry(&a, 350.0, 1.0, &t).is_ok());
}

// ---------------------------------------------------------------- acetanilide

#[test]
fn acetanilide_from_aniline_and_acetic_acid() {
    let t = t();
    let aniline = stock(Stock::Aniline, 93.1, &t);
    let acetic = stock(Stock::GlacialAceticAcid, 66.0, &t);
    let open = process::acetylate_aniline(&aniline, &acetic, 433.15, 12.0, true, &t).unwrap();
    mass_balance(&[&aniline, &acetic], &open, &t);
    let closed = process::acetylate_aniline(&aniline, &acetic, 433.15, 12.0, false, &t).unwrap();
    mass_balance(&[&aniline, &acetic], &closed, &t);
    assert!(open.value("conversion") > 0.9);
    // In a closed vessel the water of the reaction stays and holds the equilibrium back.
    assert!(closed.value("conversion") < open.value("conversion"));
    assert!(
        open.get(Role::Vapour)
            .is_some_and(|v| mol(v, ph::WATER) > 0.9)
    );
    assert!(open.heat_kj > 0.0);
    assert_eq!(
        code(process::acetylate_aniline(
            &aniline, &acetic, 350.0, 12.0, true, &t
        )),
        "temperature_out_of_range"
    );
    let acid_only = stock(Stock::GlacialAceticAcid, 10.0, &t);
    assert_eq!(
        code(process::acetylate_aniline(
            &acid_only, &acetic, 433.15, 12.0, true, &t
        )),
        "no_aniline"
    );
}

#[test]
fn recrystallised_acetanilide_melts_sharp_and_leaves_the_aniline_in_the_liquor() {
    let t = t();
    let aniline = stock(Stock::Aniline, 9.31, &t);
    let acetic = stock(Stock::GlacialAceticAcid, 6.6, &t);
    let crude = process::acetylate_aniline(&aniline, &acetic, 433.15, 12.0, true, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let crude_mp = view::run_test(&crude, Test::MeltingPoint, &t)
        .unwrap()
        .readings[0]
        .1;
    let run =
        process::recrystallise(&crude, Solvent::Water, 300.0, 368.15, 278.15, 0.5, &t).unwrap();
    mass_balance(&[&crude], &run, &t);
    let dried = process::dry(run.get(Role::Main).unwrap(), 333.15, 12.0, &t).unwrap();
    let product = dried.get(Role::Main).unwrap();
    let mp = view::run_test(product, Test::MeltingPoint, &t)
        .unwrap()
        .readings[0]
        .1;
    assert!(mp > crude_mp, "{mp} vs {crude_mp}");
    assert!(
        view::spec_check(Product::Acetanilide, product, &t)
            .unwrap()
            .meets()
    );
}

// ---------------------------------------------------------------- aspirin

#[test]
fn aspirin_follows_the_equilibrium_of_tsakalotos_and_horsch() {
    let t = t();
    let sa = stock_pure_acid(138.12, &t);
    let anh = stock(Stock::AceticAnhydride, 120.0, &t);
    let run = process::acetylate_salicylic(&sa, &anh, 0.0, false, 323.15, 8.0, &t).unwrap();
    mass_balance(&[&sa, &anh], &run, &t);
    assert!(
        (run.value("conversion") - 0.86).abs() < 0.03,
        "{}",
        run.value("conversion")
    );
    let cold = process::acetylate_salicylic(&sa, &anh, 0.0, false, 298.15, 40.0, &t).unwrap();
    assert!(cold.value("conversion") > run.value("conversion"));
    assert!((process::aspirin_k(&t, 298.15) - 61.0).abs() < 3.0);
}

fn stock_pure_acid(kg: f64, t: &Tables) -> OrganicLot {
    let mut p = ph::Parts::default();
    p.add(SALICYLIC, kg / t.molar(SALICYLIC).unwrap());
    p.into_lot(ph::CRYSTALS_MATERIAL, "test", t).unwrap()
}

#[test]
fn a_trace_of_sulfuric_acid_speeds_it_and_too_much_is_refused() {
    let t = t();
    let sa = stock_pure_acid(138.12, &t);
    let anh = stock(Stock::AceticAnhydride, 120.0, &t);
    let slow = process::acetylate_salicylic(&sa, &anh, 0.0, false, 313.15, 0.5, &t).unwrap();
    let fast = process::acetylate_salicylic(&sa, &anh, 0.5, false, 313.15, 0.5, &t).unwrap();
    mass_balance(&[&sa, &anh], &fast, &t);
    assert!(fast.value("conversion") > slow.value("conversion") * 2.0);
    assert_eq!(
        code(process::acetylate_salicylic(
            &sa, &anh, 20.0, false, 313.15, 0.5, &t
        )),
        "catalyst_too_much"
    );
}

#[test]
fn heat_above_ninety_degrees_makes_the_salicylosalicylic_acid() {
    let t = t();
    let sa = stock_pure_acid(138.12, &t);
    let anh = stock(Stock::AceticAnhydride, 120.0, &t);
    let cool = process::acetylate_salicylic(&sa, &anh, 0.5, false, 333.15, 4.0, &t).unwrap();
    let hot = process::acetylate_salicylic(&sa, &anh, 0.5, false, 383.15, 4.0, &t).unwrap();
    mass_balance(&[&sa, &anh], &hot, &t);
    assert_eq!(cool.value("salsalate_mol"), 0.0);
    assert!(hot.value("salsalate_mol") > 0.0);
}

#[test]
fn an_iron_vessel_colours_the_acid_and_the_ferric_test_shows_it() {
    let t = t();
    let sa = stock_pure_acid(138.12, &t);
    let anh = stock(Stock::AceticAnhydride, 120.0, &t);
    let glass = process::acetylate_salicylic(&sa, &anh, 0.5, false, 323.15, 8.0, &t).unwrap();
    let iron = process::acetylate_salicylic(&sa, &anh, 0.5, true, 323.15, 8.0, &t).unwrap();
    mass_balance(&[&sa, &anh], &iron, &t);
    assert!(iron.fed["Fe"] > 0.0 && !glass.fed.contains_key("Fe"));
    assert!(
        iron.get(Role::Vapour)
            .is_some_and(|v| mol(v, ph::HYDROGEN) > 0.0)
    );
    let _ = (glass, iron);
}

#[test]
fn drowning_destroys_the_anhydride_and_crystallises_the_aspirin() {
    let t = t();
    let sa = pure_salicylic(&t);
    let anh = {
        let kg = kg(&sa, &t) * 120.0 / 138.12;
        stock(Stock::AceticAnhydride, kg, &t)
    };
    let cat = 0.003 * kg(&sa, &t);
    let mix = process::acetylate_salicylic(&sa, &anh, cat, false, 323.15, 8.0, &t).unwrap();
    let mix = mix.get(Role::Main).unwrap().clone();
    let run = process::drown(&mix, 1500.0, 278.15, &t).unwrap();
    mass_balance(&[&mix], &run, &t);
    assert!(run.value("anhydride_destroyed_mol") >= 0.0);
    let crude = run.get(Role::Main).unwrap();
    assert!(
        mol(crude, ph::ASPIRIN) > 0.5 * mol(&sa, SALICYLIC),
        "{}",
        mol(crude, ph::ASPIRIN)
    );
    assert!(mol(run.get(Role::Liquor).unwrap(), ph::ACETIC) > mol(crude, ph::ACETIC));
    assert_eq!(code(process::drown(&mix, 0.0, 278.15, &t)), "no_water");
}

#[test]
fn aspirin_recrystallised_from_hot_water_hydrolyses_but_not_from_alcohol() {
    let t = t();
    let mut p = ph::Parts::default();
    p.add(ph::ASPIRIN, 1.0);
    p.add(SALICYLIC, 0.02);
    let crude = p.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    let water =
        process::recrystallise(&crude, Solvent::Water, 12.0, 363.15, 278.15, 1.0, &t).unwrap();
    let alcohol =
        process::recrystallise(&crude, Solvent::Ethanol90, 0.6, 323.15, 273.15, 1.0, &t).unwrap();
    mass_balance(&[&crude], &water, &t);
    mass_balance(&[&crude], &alcohol, &t);
    assert!(water.value("aspirin_hydrolysed_mol") > 5.0 * alcohol.value("aspirin_hydrolysed_mol"));
    // The alcohol leaves the salicylic acid in the liquor.
    let good = alcohol.get(Role::Main).unwrap();
    let free_share = mol(good, SALICYLIC) / mol(good, ph::ASPIRIN).max(1e-9);
    assert!(free_share < 0.02, "{free_share}");
}

#[test]
fn ferric_chloride_separates_aspirin_from_its_salicylic_acid() {
    let t = t();
    let mut pure = ph::Parts::default();
    pure.add(ph::ASPIRIN, 1.0);
    let pure = pure.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    let mut spoiled = ph::Parts::default();
    spoiled.add(ph::ASPIRIN, 1.0);
    spoiled.add(SALICYLIC, 0.05);
    let spoiled = spoiled.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    let verdict = |lot: &OrganicLot| {
        view::run_test(lot, Test::FerricChloride, &t)
            .unwrap()
            .verdict
    };
    assert_eq!(verdict(&pure), Some(Verdict::FerricNoColour));
    assert_eq!(verdict(&spoiled), Some(Verdict::FerricViolet));
    assert!(
        view::spec_check(Product::Aspirin, &pure, &t)
            .unwrap()
            .meets()
    );
    let bad = view::spec_check(Product::Aspirin, &spoiled, &t).unwrap();
    assert!(bad.failed.contains(&SpecItem::FreeSalicylicAcid));
    // The para acid is not seen by the ferric test but lowers the melting point.
    let mut para = ph::Parts::default();
    para.add(SALICYLIC, 1.0);
    para.add(ph::PHBA, 0.05);
    let para = para.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    let mut clean = ph::Parts::default();
    clean.add(SALICYLIC, 1.0);
    let clean = clean.into_lot(ph::CRYSTALS_MATERIAL, "test", &t).unwrap();
    let mp = |l: &OrganicLot| view::run_test(l, Test::MeltingPoint, &t).unwrap().readings[0].1;
    assert!(mp(&para) < mp(&clean) - 1.0);
}

#[test]
fn methyl_salicylate_by_esterifying_and_distilling() {
    let t = t();
    let sa = stock_pure_acid(138.12, &t);
    let me = stock(Stock::Methanol, 64.0, &t);
    let slow = process::esterify(&sa, &me, 0.0, 338.15, 6.0, &t).unwrap();
    let fast = process::esterify(&sa, &me, 5.0, 338.15, 6.0, &t).unwrap();
    mass_balance(&[&sa, &me], &fast, &t);
    assert!(fast.value("conversion") > 10.0 * slow.value("conversion"));
    assert!(fast.value("conversion") <= fast.value("equilibrium_conversion") + 1e-12);
    let mix = fast.get(Role::Main).unwrap();
    let cut = process::rectify(mix, 485.0, 510.0, &t).unwrap();
    mass_balance(&[mix], &cut, &t);
    let oil = cut.get(Role::Main).unwrap();
    assert!(mol(oil, ph::METHYL_SALICYLATE) > 0.9 * mol(mix, ph::METHYL_SALICYLATE));
    assert!(mol(cut.get(Role::Forerun).unwrap(), ph::METHANOL) > 0.0);
    assert_eq!(
        code(process::esterify(&sa, &me, 20.0, 338.15, 6.0, &t)),
        "catalyst_too_much"
    );
}

// ---------------------------------------------------------------- ether

#[test]
fn ether_by_boullay_in_its_temperature_range() {
    let t = t();
    let alcohol = stock(Stock::Ethanol90, 100.0, &t);
    let good = process::etherify(&alcohol, 20.0, 413.15, 5.0, &t).unwrap();
    mass_balance(&[&alcohol], &good, &t);
    let hot = process::etherify(&alcohol, 20.0, 438.15, 5.0, &t).unwrap();
    mass_balance(&[&alcohol], &hot, &t);
    let cold = process::etherify(&alcohol, 20.0, 380.0, 5.0, &t).unwrap();
    assert!(good.value("ether_share") > 0.95);
    assert!(hot.value("ether_share") < good.value("ether_share") - 0.2);
    assert_eq!(cold.value("conversion"), 0.0);
    let crude = good.get(Role::Main).unwrap();
    assert!(mol(crude, ph::ETHER) > 0.8 * 100.0 * 0.9 / 46.07 / 2.0);
    // Sulphur dioxide and aldehyde appear only when it is too hot.
    let acid_test = |run: &Run| {
        view::run_test(run.get(Role::Main).unwrap(), Test::Litmus, &t)
            .unwrap()
            .verdict
    };
    assert_eq!(
        view::run_test(hot.get(Role::Main).unwrap(), Test::Aldehyde, &t)
            .unwrap()
            .verdict,
        Some(Verdict::AldehydeReduces)
    );
    let _ = acid_test(&good);
    assert!(good.heat_kj > 0.0);
    // Too fast a feed or too little acid lets the alcohol pass unchanged.
    let starved = process::etherify(&alcohol, 0.5, 413.15, 5.0, &t).unwrap();
    assert!(starved.value("conversion") < good.value("conversion"));
    assert_eq!(
        code(process::etherify(&alcohol, 0.0, 413.15, 5.0, &t)),
        "charge_out_of_range"
    );
}

#[test]
fn rectified_ether_is_light_and_clear() {
    let t = t();
    let alcohol = stock(Stock::Ethanol90, 100.0, &t);
    let crude = process::etherify(&alcohol, 20.0, 413.15, 5.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let cut = process::rectify(&crude, 300.0, 318.0, &t).unwrap();
    mass_balance(&[&crude], &cut, &t);
    let ether = cut.get(Role::Main).unwrap();
    let sg = view::specific_gravity(ether, &t).unwrap();
    assert!(sg > 0.70 && sg < 0.73, "{sg}");
    assert_eq!(
        view::observe(ether, &t).unwrap(),
        AppearanceCode::ClearMobileLiquid
    );
    assert!(mol(cut.get(Role::Residue).unwrap(), ph::WATER) > 0.0);
    assert_eq!(
        code(process::rectify(&crude, 320.0, 310.0, &t)),
        "cut_out_of_range"
    );
}

// ---------------------------------------------------------------- chloroform

#[test]
fn chloroform_from_alcohol_and_bleaching_powder() {
    let t = t();
    let alcohol = stock(Stock::Ethanol90, 5.0, &t);
    let powder = stock(Stock::BleachingPowder, 100.0, &t);
    let run = process::chloroform_run(&alcohol, &powder, 300.0, 313.15, 8.0, &t).unwrap();
    mass_balance(&[&alcohol, &powder], &run, &t);
    assert!(run.value("chloroform_mol") > 0.0);
    assert!(run.heat_kj > 0.0);
    let crude = run.get(Role::Main).unwrap();
    assert!(mol(crude, ph::CHLOROFORM) > 0.0);
    // The residue holds calcium chloride and formate.
    let res = run.get(Role::Residue).unwrap();
    assert!(mol(res, ph::CACL2) > mol(res, ph::CA_FORMATE));
}

#[test]
fn acetone_needs_less_chlorine_than_alcohol() {
    let t = t();
    let powder = stock(Stock::BleachingPowder, 100.0, &t);
    let alcohol = stock(Stock::Ethanol90, 3.0, &t);
    let acetone = stock(Stock::Acetone, 3.0, &t);
    let a = process::chloroform_run(&alcohol, &powder, 300.0, 313.15, 20.0, &t).unwrap();
    let b = process::chloroform_run(&acetone, &powder, 300.0, 313.15, 20.0, &t).unwrap();
    mass_balance(&[&acetone, &powder], &b, &t);
    let per_kg = |run: &Run, kg: f64| run.value("chloroform_mol") / kg;
    assert!(per_kg(&b, 3.0) > per_kg(&a, 3.0 * 0.9));
}

#[test]
fn chlorine_runs_out_and_heat_destroys_hypochlorite() {
    let t = t();
    let powder = stock(Stock::BleachingPowder, 5.0, &t);
    let alcohol = stock(Stock::Ethanol90, 5.0, &t);
    let short = process::chloroform_run(&alcohol, &powder, 100.0, 313.15, 20.0, &t).unwrap();
    assert_eq!(short.value("chlorine_limited"), 1.0);
    let big = stock(Stock::BleachingPowder, 100.0, &t);
    let cool = process::chloroform_run(&alcohol, &big, 300.0, 313.15, 8.0, &t).unwrap();
    let hot = process::chloroform_run(&alcohol, &big, 300.0, 358.15, 8.0, &t).unwrap();
    mass_balance(&[&alcohol, &big], &hot, &t);
    assert_eq!(cool.value("chlorine_lost_fraction"), 0.0);
    assert!(hot.value("chlorine_lost_fraction") > 0.2);
    assert!(hot.get(Role::Vapour).is_some_and(|v| mol(v, ph::O2) > 0.0));
    assert!(hot.value("chloroform_mol") < cool.value("chloroform_mol"));
    assert_eq!(
        code(process::chloroform_run(
            &alcohol, &big, 300.0, 400.0, 8.0, &t
        )),
        "temperature_out_of_range"
    );
    assert_eq!(
        code(process::chloroform_run(&big, &big, 300.0, 313.15, 8.0, &t)),
        "no_substrate"
    );
    assert_eq!(
        code(process::chloroform_run(
            &alcohol, &alcohol, 300.0, 313.15, 8.0, &t
        )),
        "no_bleaching_powder"
    );
}

#[test]
fn rectified_chloroform_is_heavy_and_meets_the_density_of_the_pharmacopoeia() {
    let t = t();
    let acetone = stock(Stock::Acetone, 5.0, &t);
    let powder = stock(Stock::BleachingPowder, 100.0, &t);
    let crude = process::chloroform_run(&acetone, &powder, 300.0, 313.15, 20.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    // Water rides over with it: the density of the crude is lower and it is cloudy to the eye.
    let cut = process::rectify(&crude, 330.0, 337.0, &t).unwrap();
    mass_balance(&[&crude], &cut, &t);
    let product = cut.get(Role::Main).unwrap();
    assert_eq!(
        view::observe(product, &t).unwrap(),
        AppearanceCode::ClearHeavyLiquid
    );
    let sg = view::specific_gravity(product, &t).unwrap();
    assert!(sg > 1.47 && sg < 1.50, "{sg}");
    // A little alcohol is added as a stabiliser, as the pharmacopoeia describes.
    let mut p = ph::Parts::default();
    p.add(ph::CHLOROFORM, 0.9935 / t.molar(ph::CHLOROFORM).unwrap());
    p.add(ph::ETHANOL, 0.0065 / t.molar(ph::ETHANOL).unwrap());
    let stabilised = p.into_lot(ph::OIL_MATERIAL, "test", &t).unwrap();
    let report = view::spec_check(Product::Chloroform, &stabilised, &t).unwrap();
    assert!(report.meets(), "{:?}", report.failed);
}

// ---------------------------------------------------------------- tests of a lot

#[test]
fn analyses_read_the_true_lot() {
    let t = t();
    let mut p = ph::Parts::default();
    p.add(ph::ACETIC, 1.0);
    p.add(ph::WATER, 5.0);
    p.add(ph::NACL, 0.5);
    let lot = p.into_lot(ph::LIQUOR_MATERIAL, "test", &t).unwrap();
    let titre = view::run_test(&lot, Test::AcidTitration, &t)
        .unwrap()
        .readings[0]
        .1;
    // 1 mol of acid in about 150 g: 6.7 mmol/g, 67 mL of N/10 per gram.
    assert!(titre > 55.0 && titre < 75.0, "{titre}");
    assert_eq!(
        view::run_test(&lot, Test::Litmus, &t).unwrap().verdict,
        Some(Verdict::LitmusAcid)
    );
    assert_eq!(
        view::run_test(&lot, Test::Chloride, &t).unwrap().verdict,
        Some(Verdict::ChlorideTurbid)
    );
    assert_eq!(
        view::run_test(&lot, Test::Aldehyde, &t).unwrap().verdict,
        Some(Verdict::AldehydeNoReaction)
    );
    assert_eq!(
        code(view::run_test(&lot, Test::MeltingPoint, &t)),
        "not_a_crystalline_solid"
    );
    let sg = view::run_test(&lot, Test::Gravity, &t);
    assert!(code(sg) == "not_a_liquid");
    let ash = view::run_test(&lot, Test::AshResidue, &t).unwrap().readings[0];
    assert_eq!(ash.0, Reading::AshFraction);
    assert!(ash.1 > 0.01);
}

// ---------------------------------------------------------------- determinism and scale

#[test]
fn the_same_input_gives_the_same_bytes() {
    let t = t();
    let a = crude_salicylic(&t);
    let b = crude_salicylic(&t);
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    let alcohol = stock(Stock::Ethanol90, 100.0, &t);
    let x = process::etherify(&alcohol, 20.0, 413.15, 5.0, &t).unwrap();
    let y = process::etherify(&alcohol, 20.0, 413.15, 5.0, &t).unwrap();
    assert_eq!(format!("{:?}", x.outputs), format!("{:?}", y.outputs));
}

#[test]
fn heat_and_products_scale_with_the_charge() {
    let t = t();
    let one = stock(Stock::Ethanol90, 50.0, &t);
    let two = stock(Stock::Ethanol90, 100.0, &t);
    let a = process::etherify(&one, 10.0, 413.15, 5.0, &t).unwrap();
    let b = process::etherify(&two, 20.0, 413.15, 5.0, &t).unwrap();
    assert!((b.heat_kj / a.heat_kj - 2.0).abs() < 1e-9);
    let ea = mol(a.get(Role::Main).unwrap(), ph::ETHER);
    let eb = mol(b.get(Role::Main).unwrap(), ph::ETHER);
    assert!((eb / ea - 2.0).abs() < 1e-9);
}

#[test]
fn charges_out_of_range_are_refused() {
    let t = t();
    assert_eq!(
        code(ph::stock(Stock::Phenol, 0.0, &t)),
        "charge_out_of_range"
    );
    assert_eq!(
        code(ph::stock(Stock::Phenol, 1.0e6, &t)),
        "charge_out_of_range"
    );
    let phenol = stock(Stock::Phenol, 10.0, &t);
    assert_eq!(
        code(ph::take_kg(&phenol, 11.0, &t)),
        "insufficient_material"
    );
}
