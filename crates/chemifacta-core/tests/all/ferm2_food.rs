//! FERM2-2 core tests: the cleared tables against the ledger, the balance of every operation
//! of the sugar house and the char bed, the refusals, the behaviour of the chemistry
//! (lime dose and heat, carbonation end point, sulphitation, char exhaustion and
//! revivification, the crystal yield), the bicarbonate specification and determinism.

use chemifacta_core::{
    food::{
        self as fd, FoodError, Role, Run, Stock, Tables, audit, bed,
        sugar::{self, Gas},
        view::{self, AppearanceCode, Product, SpecItem, Test, Verdict},
    },
    organic::OrganicLot,
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn code<T>(res: Result<T, FoodError>) -> &'static str {
    match res {
        Err(FoodError::Refused(c)) => c,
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

fn lump(lot: &OrganicLot, label: &str) -> f64 {
    lot.unidentified
        .iter()
        .filter(|u| u.label == label)
        .map(|u| u.mass_kg)
        .sum()
}

fn reading(lot: &OrganicLot, test: Test, t: &Tables) -> f64 {
    view::run_test(lot, test, t).unwrap().readings[0].1
}

/// Mass of the reagents fed from outside, kg.
fn fed_kg(run: &Run, t: &Tables) -> f64 {
    run.fed
        .iter()
        .map(|(el, mol)| mol * t.atomic_kg(el).unwrap())
        .sum()
}

/// The mass out equals the mass in plus what was fed, and the elements are the same.
fn balanced(inputs: &[&OrganicLot], run: &Run, t: &Tables) {
    let outs: Vec<&OrganicLot> = run.outputs.iter().map(|(_, l)| l).collect();
    audit(inputs, &run.fed, &outs, t).unwrap();
    let before: f64 = inputs.iter().map(|l| kg(l, t)).sum::<f64>() + fed_kg(run, t);
    let after: f64 = outs.iter().map(|l| kg(l, t)).sum();
    assert!(
        (before - after).abs() < 1e-7 * before,
        "mass {before} against {after}"
    );
}

/// 100 kg of juice with `lime_kg` of lime, defecated.
fn limed(lime_kg: f64, k: f64, hours: f64, t: &Tables) -> (OrganicLot, Run) {
    let juice = fd::stock(Stock::DiffusionJuice, 100.0, t).unwrap();
    let lime = fd::stock(Stock::Lime, lime_kg, t).unwrap();
    let run = sugar::defecate(&juice, &lime, k, hours, t).unwrap();
    balanced(&[&juice, &lime], &run, t);
    (juice, run)
}

/// Lime for the stock juice to a good defecation, then CO2 to the end point.
fn clarified(t: &Tables) -> OrganicLot {
    let (_, d) = limed(1.5, 358.15, 0.3, t);
    let l = d.get(Role::Main).unwrap().clone();
    let free = mol(&l, "species.legacy_025") * t.molar("species.legacy_015").unwrap();
    let c = sugar::carbonate(&l, Gas::CarbonDioxide, free / 0.92 * 0.94, 358.15, 0.3, t).unwrap();
    c.get(Role::Main).unwrap().clone()
}

#[test]
fn tables_agree_with_the_ledger_and_the_data_has_a_fingerprint() {
    let a = t();
    let b = t();
    assert_eq!(fd::data::fingerprint_text(), fd::data::fingerprint_text());
    assert_eq!(a.sourced.char.composition.len(), 14);
    assert!(a.sourced.char.composition[0] > 5.0);
    assert!(b.settings.granulated.pol_min > 0.99);
}

#[test]
fn stock_lots_are_made_from_the_analyses() {
    let t = t();
    let char = fd::stock(Stock::BoneChar, 100.0, &t).unwrap();
    assert!((kg(&char, &t) - 100.0).abs() < 1e-8);
    let c = &t.sourced.char.composition;
    let carbon = mol(&char, "species.legacy_056") * t.molar("species.legacy_056").unwrap();
    assert!((carbon - c[0]).abs() < 1e-8, "carbon {carbon}");
    let raw = fd::stock(Stock::RawSugar, 10.0, &t).unwrap();
    assert!((reading(&raw, Test::Polarisation, &t) - 0.957).abs() < 0.001);
    assert_eq!(
        view::observe(&raw, &t).unwrap(),
        AppearanceCode::TintedCrystals
    );
    let juice = fd::stock(Stock::DiffusionJuice, 10.0, &t).unwrap();
    assert!((reading(&juice, Test::Brix, &t) - 0.146).abs() < 0.005);
    assert_eq!(code(fd::stock(Stock::Lime, 0.0, &t)), "charge_out_of_range");
}

#[test]
fn defecation_precipitates_the_acids_and_balances() {
    let t = t();
    let (juice, run) = limed(1.5, 358.15, 0.3, &t);
    let l = run.get(Role::Main).unwrap();
    assert!(mol(l, "substance.calcium_oxalate") > 0.0);
    assert!(mol(l, "substance.whitlockite") > 0.0);
    assert_eq!(mol(l, "substance.oxalic_acid"), 0.0);
    assert!(mol(l, "species.legacy_025") > 0.0, "excess lime remains");
    assert!(run.value("organic_coagulated") > 0.3);
    assert!(run.heat_kj > 0.0);
    assert!(kg(l, &t) > kg(&juice, &t));
    assert_eq!(view::observe(l, &t).unwrap(), AppearanceCode::CloudyLiquid);
}

#[test]
fn hot_lime_destroys_invert_sugar_and_more_lime_coagulates_more() {
    let t = t();
    let (_, cold) = limed(1.5, 328.15, 0.3, &t);
    let (_, hot) = limed(1.5, 358.15, 0.3, &t);
    assert!(hot.value("invert_destroyed_mol") > cold.value("invert_destroyed_mol"));
    assert!(hot.value("organic_coagulated") > cold.value("organic_coagulated") + 0.2);
    let (_, little) = limed(0.5, 358.15, 0.3, &t);
    let (_, much) = limed(3.0, 358.15, 0.3, &t);
    assert!(much.value("organic_coagulated") > little.value("organic_coagulated"));
    let (_, scorch) = limed(1.5, 366.15, 3.0, &t);
    assert!(scorch.value("caramel_mol") > 0.0);
    assert_eq!(hot.value("caramel_mol"), 0.0);
}

#[test]
fn carbonation_to_the_end_point_clears_and_beyond_it_redissolves() {
    let t = t();
    let (_, d) = limed(1.5, 358.15, 0.3, &t);
    let l = d.get(Role::Main).unwrap();
    let lime_mol = mol(l, "species.legacy_025");
    let m_co2 = t.molar("species.legacy_015").unwrap();
    let right = lime_mol * m_co2 / 0.92 * 0.94;
    let good = sugar::carbonate(l, Gas::CarbonDioxide, right, 358.15, 0.3, &t).unwrap();
    balanced(&[l], &good, &t);
    let scum = good.get(Role::Residue).unwrap();
    assert!(mol(scum, "species.legacy_023") > 0.9 * lime_mol);
    assert!(good.value("redissolved") < 0.05);
    assert!(good.value("alkalinity_cao") < 0.0010);
    assert!((good.heat_kj - 113.8 * good.value("absorbed_mol")).abs() < 1e-6);
    let over = sugar::carbonate(l, Gas::CarbonDioxide, right * 1.5, 358.15, 0.3, &t).unwrap();
    balanced(&[l], &over, &t);
    assert!(over.value("redissolved") > good.value("redissolved") + 0.2);
    assert!(
        over.get(Role::Vapour).is_some(),
        "gas that was not taken leaves"
    );
    // The clear juice still holds more of the coagulated colour after over-carbonation.
    let colour = |r: &Run| lump(r.get(Role::Main).unwrap(), "ferm2:colour");
    assert!(colour(&over) > colour(&good));
}

#[test]
fn sulphitation_bleaches_and_an_excess_of_sulphur_dioxide_inverts() {
    let t = t();
    let (_, d) = limed(1.5, 358.15, 0.3, &t);
    let l = d.get(Role::Main).unwrap();
    let lime_mol = mol(l, "species.legacy_025");
    let m_so2 = t.molar("species.legacy_055").unwrap();
    let right = lime_mol * m_so2 / 0.92 * 0.94;
    let good = sugar::carbonate(l, Gas::SulphurDioxide, right, 358.15, 0.3, &t).unwrap();
    balanced(&[l], &good, &t);
    let co2 = sugar::carbonate(
        l,
        Gas::CarbonDioxide,
        lime_mol * 0.044 / 0.92 * 0.94,
        358.15,
        0.3,
        &t,
    )
    .unwrap();
    assert!(good.value("bleached") > 0.1);
    assert!(
        lump(good.get(Role::Main).unwrap(), "ferm2:colour")
            < lump(co2.get(Role::Main).unwrap(), "ferm2:colour")
    );
    let excess = sugar::carbonate(l, Gas::SulphurDioxide, right * 1.5, 358.15, 6.0, &t).unwrap();
    balanced(&[l], &excess, &t);
    assert!(excess.value("acid_over_mol") > 0.0);
    assert!(excess.value("inverted_mol") > good.value("inverted_mol"));
    assert!(
        reading(excess.get(Role::Main).unwrap(), Test::Reducing, &t)
            > reading(good.get(Role::Main).unwrap(), Test::Reducing, &t)
    );
}

#[test]
fn evaporation_takes_water_and_heat_and_scales_gypsum() {
    let t = t();
    let clear = clarified(&t);
    let run = sugar::evaporate(&clear, 0.65, 343.15, 1.0, &t).unwrap();
    balanced(&[&clear], &run, &t);
    let syrup = run.get(Role::Main).unwrap();
    assert!((reading(syrup, Test::Brix, &t) - 0.65).abs() < 1e-3);
    let latent = sugar::latent_kj_per_kg(343.15, &t);
    assert!(
        (run.heat_kj + run.value("water_removed_kg") * latent).abs() < 1e-6 * run.heat_kj.abs()
    );
    assert!(run.value("scale_kg") > 0.0);
    // A longer, hotter boil makes more colour.
    let long = sugar::evaporate(&clear, 0.65, 383.15, 20.0, &t).unwrap();
    assert!(long.value("caramel_mol") > 20.0 * run.value("caramel_mol"));
    assert_eq!(
        code(sugar::evaporate(&clear, 0.05, 343.15, 1.0, &t)),
        "brix_out_of_range"
    );
    assert_eq!(
        code(sugar::evaporate(syrup, 0.30, 343.15, 1.0, &t)),
        "brix_not_higher"
    );
}

#[test]
fn bone_black_decolourises_and_wears_out() {
    let t = t();
    let clear = sugar::evaporate(&clarified(&t), 0.55, 343.15, 1.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    let run = bed::char_filter(&clear, &char, 353.15, 353.15, 4.0, &t).unwrap();
    balanced(&[&clear, &char], &run, &t);
    let out = run.get(Role::Main).unwrap();
    assert!(reading(out, Test::Colour, &t) < reading(&clear, Test::Colour, &t));
    assert!(run.value("colour_taken") > 0.5);
    assert!(run.value("organic_taken") > 0.2);
    // Invert sugar is taken far more than sucrose.
    assert!(run.value("invert_taken") > 0.3);
    // The same black used again takes less (its capacity is used up).
    let spent = run.get(Role::Residue).unwrap();
    let second = bed::char_filter(&clear, spent, 353.15, 353.15, 4.0, &t).unwrap();
    balanced(&[&clear, spent], &second, &t);
    assert!(second.value("colour_taken") < run.value("colour_taken"));
    // A fast flow does not use the black.
    let fast = bed::char_filter(&clear, &char, 353.15, 353.15, 0.5, &t).unwrap();
    assert!(fast.value("flow_factor") < run.value("flow_factor"));
    assert!(fast.value("colour_taken") < run.value("colour_taken"));
}

#[test]
fn the_carbonate_of_the_black_takes_the_acid_and_hot_black_scorches() {
    let t = t();
    let (_, d) = limed(1.5, 358.15, 0.3, &t);
    let l = d.get(Role::Main).unwrap();
    let m_so2 = t.molar("species.legacy_055").unwrap();
    let acid = sugar::carbonate(
        l,
        Gas::SulphurDioxide,
        mol(l, "species.legacy_025") * m_so2 * 1.3,
        358.15,
        0.3,
        &t,
    )
    .unwrap();
    let liquor = acid.get(Role::Main).unwrap();
    let char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    let run = bed::char_filter(liquor, &char, 353.15, 353.15, 4.0, &t).unwrap();
    balanced(&[liquor, &char], &run, &t);
    assert!(run.value("carbonate_used_mol") > 0.0);
    assert!(run.get(Role::Vapour).is_some());
    let hot = bed::char_filter(liquor, &char, 353.15, 413.15, 4.0, &t).unwrap();
    assert!(hot.value("scorched_mol") > run.value("scorched_mol"));
    assert_eq!(
        code(bed::char_filter(liquor, &char, 353.15, 453.15, 4.0, &t)),
        "bed_temperature_out_of_range"
    );
}

#[test]
fn sweetening_off_recovers_sugar_and_leaves_the_colour() {
    let t = t();
    let clear = clarified(&t);
    let syrup = sugar::evaporate(&clear, 0.55, 343.15, 1.0, &t).unwrap();
    let liquor = syrup.get(Role::Main).unwrap();
    let char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    let run = bed::char_filter(liquor, &char, 353.15, 353.15, 4.0, &t).unwrap();
    let spent = run.get(Role::Residue).unwrap();
    let wash = bed::sweeten_off(spent, 30.0, 363.15, &t).unwrap();
    balanced(&[spent], &wash, &t);
    let sweet = wash.get(Role::Liquor).unwrap();
    assert!(mol(sweet, "substance.sucrose") > 0.0);
    let washed = wash.get(Role::Main).unwrap();
    assert!(lump(washed, "ferm2:adsorbed_colour") > 0.0);
    assert!(
        mol(washed, "substance.sucrose") < mol(spent, "substance.sucrose") * 0.5,
        "most of the sugar is out"
    );
    let little = bed::sweeten_off(spent, 3.0, 363.15, &t).unwrap();
    assert!(little.value("displaced") < wash.value("displaced"));
}

#[test]
fn revivification_restores_the_black_unless_it_is_burnt_too_hard_or_too_cold() {
    let t = t();
    let clear = sugar::evaporate(&clarified(&t), 0.55, 343.15, 1.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    let run = bed::char_filter(&clear, &char, 353.15, 353.15, 4.0, &t).unwrap();
    let washed = bed::sweeten_off(run.get(Role::Residue).unwrap(), 30.0, 363.15, &t).unwrap();
    let bed_lot = washed.get(Role::Main).unwrap();
    let before = bed::activity(&fd::Parts::of(bed_lot), &t).unwrap();
    let good = bed::revivify(bed_lot, 800.0, 3.0, 15.0, &t).unwrap();
    balanced(&[bed_lot], &good, &t);
    let revived = good.get(Role::Main).unwrap();
    assert_eq!(
        view::observe(revived, &t).unwrap(),
        AppearanceCode::BlackGranules
    );
    assert!(before > 0.95, "before {before}");
    assert!(
        good.value("activity") > 0.9,
        "after {} {:?}",
        good.value("activity"),
        good.report
    );
    assert!(lump(revived, "ferm2:adsorbed_colour") < 0.1 * lump(bed_lot, "ferm2:adsorbed_colour"));
    assert!(good.heat_kj != 0.0);
    // No air: the carbon left in the pores clogs them.
    let no_air = bed::revivify(bed_lot, 800.0, 3.0, 0.001, &t).unwrap();
    balanced(&[bed_lot], &no_air, &t);
    assert!(no_air.value("activity") < good.value("activity"));
    // Too hot: the carbon of the black itself burns.
    let hot = bed::revivify(bed_lot, 1050.0, 3.0, 200.0, &t).unwrap();
    balanced(&[bed_lot], &hot, &t);
    assert!(hot.value("constituent_burnt_mol") > 10.0 * good.value("constituent_burnt_mol"));
    assert!(hot.value("activity") < good.value("activity"));
    // Barely heated: little is charred.
    let cold = bed::revivify(bed_lot, 520.0, 3.0, 15.0, &t).unwrap();
    assert!(cold.value("charred") < good.value("charred"));
    assert_eq!(
        code(bed::revivify(bed_lot, 2000.0, 3.0, 20.0, &t)),
        "temperature_out_of_range"
    );
}

#[test]
fn calcium_sulphide_builds_up_in_a_black_that_is_burnt_with_the_sulphate() {
    let t = t();
    let clear = clarified(&t);
    // Gypsum-rich liquor: the black takes the sulphate and reduces it in the kiln.
    let mut sulphated = fd::Parts::of(&clear);
    sulphated.add_in(
        "species.legacy_034",
        chemifacta_core::species::Phase::Aqueous,
        3.0,
    );
    let liquor = sulphated
        .into_lot("material.sugar_liquor", "test", &t)
        .unwrap();
    let mut char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    let cas0 = mol(&char, "species.legacy_050");
    for _ in 0..3 {
        let run = bed::char_filter(&liquor, &char, 353.15, 353.15, 4.0, &t).unwrap();
        let w = bed::sweeten_off(run.get(Role::Residue).unwrap(), 30.0, 363.15, &t).unwrap();
        let r = bed::revivify(w.get(Role::Main).unwrap(), 1000.0, 3.0, 20.0, &t).unwrap();
        char = r.get(Role::Main).unwrap().clone();
    }
    assert!(mol(&char, "species.legacy_050") > cas0);
}

/// Raw sugar to granulated: melt, defecate, carbonate, filter through the black, boil, spin
/// and dry. Returns the lots that the tests look at.
fn refine(char_kg: f64, t: &Tables) -> (OrganicLot, Run, Run) {
    let raw = fd::stock(Stock::RawSugar, 50.0, t).unwrap();
    let melt = sugar::melt(&raw, 25.0, 353.15, t).unwrap();
    balanced(&[&raw], &melt, t);
    let melted = melt.get(Role::Main).unwrap();
    let lime = fd::stock(Stock::Lime, 0.5, t).unwrap();
    let d = sugar::defecate(melted, &lime, 358.15, 0.3, t).unwrap();
    balanced(&[melted, &lime], &d, t);
    let l = d.get(Role::Main).unwrap();
    let lime_mol = mol(l, "species.legacy_025");
    let g = lime_mol * t.molar("species.legacy_015").unwrap() / 0.92 * 0.94;
    let c = sugar::carbonate(l, Gas::CarbonDioxide, g, 358.15, 0.3, t).unwrap();
    balanced(&[l], &c, t);
    let clear = c.get(Role::Main).unwrap();
    let char = fd::stock(Stock::BoneChar, char_kg, t).unwrap();
    let f = bed::char_filter(clear, &char, 353.15, 353.15, 6.0, t).unwrap();
    balanced(&[clear, &char], &f, t);
    let fine = f.get(Role::Main).unwrap().clone();
    let e = sugar::evaporate(&fine, 0.72, 343.15, 1.0, t).unwrap();
    balanced(&[&fine], &e, t);
    let syrup = e.get(Role::Main).unwrap().clone();
    let cr = sugar::crystallise(&syrup, 0.10, 343.15, 313.15, 6.0, 2.0, t).unwrap();
    balanced(&[&syrup], &cr, t);
    (syrup, e, cr)
}

#[test]
fn the_refinery_makes_granulated_sugar_and_more_black_makes_it_whiter() {
    let t = t();
    let (syrup10, _, _) = refine(10.0, &t);
    let (syrup40, _, cr40) = refine(40.0, &t);
    assert!(
        reading(&syrup40, Test::Colour, &t) < reading(&syrup10, Test::Colour, &t),
        "more black, less colour"
    );
    assert!(view::true_purity(&syrup40, &t).unwrap() > view::true_purity(&syrup10, &t).unwrap());
    let y = cr40.value("yield");
    assert!(y > 0.5 && y < 0.9, "yield {y}");
    assert!(cr40.value("mother_purity") < view::true_purity(&syrup40, &t).unwrap());
    let wet = cr40.get(Role::Main).unwrap();
    let dry = sugar::dry(wet, 333.15, 2.0, &t).unwrap();
    balanced(&[wet], &dry, &t);
    let sugar_lot = dry.get(Role::Main).unwrap();
    assert_eq!(
        view::observe(sugar_lot, &t).unwrap(),
        AppearanceCode::WhiteCrystals
    );
    assert!(reading(sugar_lot, Test::Polarisation, &t) > 0.9975);
    assert!(
        view::spec_check(Product::GranulatedSugar, sugar_lot, &t)
            .unwrap()
            .meets()
    );
    // The raw sugar itself is not granulated sugar.
    let raw = fd::stock(Stock::RawSugar, 5.0, &t).unwrap();
    let report = view::spec_check(Product::GranulatedSugar, &raw, &t).unwrap();
    assert!(report.failed.contains(&SpecItem::Polarisation));
    assert!(report.failed.contains(&SpecItem::Colour));
    // Wet crystals fail the moisture limit.
    assert!(
        view::spec_check(Product::GranulatedSugar, wet, &t)
            .unwrap()
            .failed
            .contains(&SpecItem::Moisture)
    );
    assert!(
        reading(sugar_lot, Test::Moisture, &t) < reading(wet, Test::Moisture, &t),
        "drying takes water"
    );
}

#[test]
fn crystallisation_follows_the_solubility_and_the_wash() {
    let t = t();
    // The saturation curve passes the cleared solubility of sucrose at 20 C (about 67 %).
    assert!((sugar::saturation_fraction(293.15, &t) - 0.6707).abs() < 0.005);
    let (syrup, _, base) = refine(40.0, &t);
    let cooler = sugar::crystallise(&syrup, 0.10, 343.15, 303.15, 6.0, 2.0, &t).unwrap();
    balanced(&[&syrup], &cooler, &t);
    assert!(cooler.value("crystals_kg") > base.value("crystals_kg"));
    let rushed = sugar::crystallise(&syrup, 0.10, 343.15, 313.15, 0.5, 2.0, &t).unwrap();
    assert!(rushed.value("false_grain") > base.value("false_grain"));
    assert!(rushed.value("crystals_kg") < base.value("crystals_kg"));
    // Washing leaves cleaner crystals; unwashed crystals carry the mother liquor.
    let unwashed = sugar::crystallise(&syrup, 0.10, 343.15, 313.15, 6.0, 0.0, &t).unwrap();
    balanced(&[&syrup], &unwashed, &t);
    let pol = |r: &Run| reading(r.get(Role::Main).unwrap(), Test::Polarisation, &t);
    assert!(pol(&base) > pol(&unwashed));
    assert!(
        reading(base.get(Role::Main).unwrap(), Test::Ash, &t)
            < reading(unwashed.get(Role::Main).unwrap(), Test::Ash, &t)
    );
    // The heat: crystallisation heat taken out, water boiled off.
    assert!(base.heat_kj < 0.0);
    assert_eq!(
        code(sugar::crystallise(
            &syrup, 0.10, 313.15, 343.15, 6.0, 2.0, &t
        )),
        "cooling_order"
    );
    assert_eq!(
        code(sugar::crystallise(
            &syrup, 0.10, 343.15, 313.15, 6.0, 200000.0, &t
        )),
        "water_out_of_range"
    );
    assert_eq!(
        code(sugar::crystallise(
            &syrup, 0.10, 343.15, 313.15, 6.0, 60.0, &t
        )),
        "wash_out_of_range"
    );
    assert_eq!(
        code(sugar::crystallise(
            &syrup, 0.9, 343.15, 313.15, 6.0, 2.0, &t
        )),
        "water_fraction_out_of_range"
    );
}

#[test]
fn melting_dissolves_what_the_water_can_hold() {
    let t = t();
    let raw = fd::stock(Stock::RawSugar, 50.0, &t).unwrap();
    let ok = sugar::melt(&raw, 25.0, 353.15, &t).unwrap();
    balanced(&[&raw], &ok, &t);
    assert_eq!(ok.value("undissolved_mol"), 0.0);
    assert!(ok.heat_kj < 0.0, "dissolving takes heat in");
    let short = sugar::melt(&raw, 5.0, 330.0, &t).unwrap();
    balanced(&[&raw], &short, &t);
    assert!(short.value("undissolved_mol") > 0.0);
    assert_eq!(
        view::observe(short.get(Role::Main).unwrap(), &t).unwrap(),
        AppearanceCode::CloudyLiquid
    );
    let bad = fd::stock(Stock::Lime, 1.0, &t).unwrap();
    assert_eq!(code(sugar::melt(&bad, 5.0, 353.15, &t)), "wrong_material");
    assert_eq!(
        code(sugar::melt(&raw, 5.0, 500.0, &t)),
        "temperature_out_of_range"
    );
}

#[test]
fn bicarbonate_is_judged_by_the_pharmacopoeia() {
    let t = t();
    assert!((t.bicarbonate_spec[1] - 0.365).abs() < 1e-9);
    let pure = fd::stock(Stock::BicarbonatePure, 5.0, &t).unwrap();
    let crude = fd::stock(Stock::BicarbonateCrude, 5.0, &t).unwrap();
    let ok = view::spec_check(Product::SodiumBicarbonate, &pure, &t).unwrap();
    assert!(ok.meets(), "{:?}", ok.failed);
    let bad = view::spec_check(Product::SodiumBicarbonate, &crude, &t).unwrap();
    assert!(bad.failed.contains(&SpecItem::Assay));
    assert!(bad.failed.contains(&SpecItem::Carbonate));
    assert!(bad.failed.contains(&SpecItem::Chloride));
    // The ignition loss of the pure salt is the 0.369 of NaHCO3 (CO2 + H2O over two moles).
    let loss = reading(&pure, Test::IgnitionLoss, &t);
    assert!(loss > 0.365 && loss < 0.375, "{loss}");
    let crude_titre = reading(&crude, Test::BicarbonateTitration, &t);
    let pure_titre = reading(&pure, Test::BicarbonateTitration, &t);
    assert!(pure_titre > 11.0 && pure_titre < 12.0, "{pure_titre}");
    assert!(crude_titre != pure_titre);
    let ver = |l: &OrganicLot, test| view::run_test(l, test, &t).unwrap().verdict.unwrap();
    assert_eq!(ver(&crude, Test::Alkalinity), Verdict::PhenolphthaleinRed);
    assert_eq!(
        ver(&pure, Test::Alkalinity),
        Verdict::PhenolphthaleinColourless
    );
    assert_eq!(ver(&crude, Test::Chloride), Verdict::ChlorideTurbid);
    assert_eq!(ver(&pure, Test::Chloride), Verdict::ChlorideClear);
    assert_eq!(
        view::observe(&pure, &t).unwrap(),
        AppearanceCode::WhitePowder
    );
    assert_eq!(
        code(view::spec_check(
            Product::SodiumBicarbonate,
            &pour_juice(&t),
            &t
        )),
        "wrong_material"
    );
}

fn pour_juice(t: &Tables) -> OrganicLot {
    fd::stock(Stock::DiffusionJuice, 1.0, t).unwrap()
}

#[test]
fn input_outside_the_range_is_refused_with_a_code() {
    let t = t();
    let juice = fd::stock(Stock::DiffusionJuice, 100.0, &t).unwrap();
    let lime = fd::stock(Stock::Lime, 1.5, &t).unwrap();
    assert_eq!(
        code(sugar::defecate(&juice, &lime, 300.0, 0.3, &t)),
        "temperature_out_of_range"
    );
    assert_eq!(
        code(sugar::defecate(&juice, &lime, 358.15, 0.0, &t)),
        "hours_out_of_range"
    );
    let huge = fd::stock(Stock::Lime, 20.0, &t).unwrap();
    assert_eq!(
        code(sugar::defecate(&juice, &huge, 358.15, 0.3, &t)),
        "lime_out_of_range"
    );
    assert_eq!(
        code(sugar::defecate(&lime, &juice, 358.15, 0.3, &t)),
        "wrong_material"
    );
    let (_, d) = limed(1.5, 358.15, 0.3, &t);
    let l = d.get(Role::Main).unwrap();
    assert_eq!(
        code(sugar::carbonate(
            l,
            Gas::CarbonDioxide,
            0.0,
            358.15,
            0.3,
            &t
        )),
        "gas_out_of_range"
    );
    assert_eq!(
        code(sugar::carbonate(
            l,
            Gas::CarbonDioxide,
            1.0,
            358.15,
            100.0,
            &t
        )),
        "hours_out_of_range"
    );
    // A cloudy liquor (limed, unfiltered) cannot go through the black or the pan.
    let char = fd::stock(Stock::BoneChar, 30.0, &t).unwrap();
    assert_eq!(
        code(bed::char_filter(l, &char, 353.15, 353.15, 4.0, &t)),
        "not_clear"
    );
    assert_eq!(
        code(bed::char_filter(&juice, &lime, 353.15, 353.15, 4.0, &t)),
        "wrong_material"
    );
    assert_eq!(code(sugar::dry(&juice, 333.15, 1.0, &t)), "wrong_material");
    assert_eq!(
        code(bed::sweeten_off(&char, 0.0, 363.15, &t)),
        "water_out_of_range"
    );
    assert_eq!(
        code(fd::take_kg(&juice, 500.0, &t)),
        "insufficient_material"
    );
    assert_eq!(
        code(view::run_test(&juice, Test::CharActivity, &t)),
        "wrong_material"
    );
}

#[test]
fn the_same_input_gives_the_same_result() {
    let t = t();
    let a = refine(40.0, &t);
    let b = refine(40.0, &t);
    assert_eq!(format!("{:?}", a.2.outputs), format!("{:?}", b.2.outputs));
    assert_eq!(a.2.report, b.2.report);
    assert_eq!(a.2.heat_kj.to_bits(), b.2.heat_kj.to_bits());
    // Pouring a lot onto another keeps the mass.
    let juice = fd::stock(Stock::DiffusionJuice, 10.0, &t).unwrap();
    let (part, rest) = fd::take_kg(&juice, 4.0, &t).unwrap();
    let back = fd::pour_onto(rest.as_ref(), part, &t).unwrap();
    assert!((kg(&back, &t) - 10.0).abs() < 1e-9);
}

#[test]
fn the_model_stays_inside_the_sourced_figures() {
    let t = t();
    // Sucrose in a saturated solution at 15.5 C (the source: 66 %).
    let at_15 = sugar::saturation_fraction(288.65, &t) * 100.0;
    assert!(
        (at_15 - t.sourced.sugar.solubility[0]).abs() < 1.0,
        "{at_15}"
    );
    // The raw sugar of the stock lies in the polarisation range of the raws of 1908-14.
    let raw = fd::stock(Stock::RawSugar, 10.0, &t).unwrap();
    let pol = reading(&raw, Test::Polarisation, &t) * 100.0;
    let r = &t.sourced.refinery.raw_and_washed;
    assert!(pol > r[0] - 0.5 && pol < r[1] + 0.5, "{pol}");
    // One pound of black to a pound of raw sugar takes up about the sourced shares.
    let (_, _, _) = refine(50.0, &t);
    let raw = fd::stock(Stock::RawSugar, 50.0, &t).unwrap();
    let melted = sugar::melt(&raw, 25.0, 353.15, &t).unwrap();
    let lime = fd::stock(Stock::Lime, 0.5, &t).unwrap();
    let d = sugar::defecate(melted.get(Role::Main).unwrap(), &lime, 358.15, 0.3, &t).unwrap();
    let l = d.get(Role::Main).unwrap();
    let g = mol(l, "species.legacy_025") * t.molar("species.legacy_015").unwrap() / 0.92 * 0.94;
    let c = sugar::carbonate(l, Gas::CarbonDioxide, g, 358.15, 0.3, &t).unwrap();
    let char = fd::stock(Stock::BoneChar, 50.0, &t).unwrap();
    let f = bed::char_filter(c.get(Role::Main).unwrap(), &char, 353.15, 353.15, 6.0, &t).unwrap();
    let a = &t.sourced.char.adsorption;
    let colour = f.value("colour_taken");
    let salts = f.value("salts_taken");
    let organic = f.value("organic_taken");
    assert!(
        colour > a[0] - 0.1 && colour < a[1] + 0.1,
        "colour {colour}"
    );
    assert!(salts > a[2] - 0.1 && salts < a[3] + 0.1, "salts {salts}");
    assert!(
        organic > a[4] - 0.1 && organic < a[5] + 0.1,
        "organic {organic}"
    );
}
