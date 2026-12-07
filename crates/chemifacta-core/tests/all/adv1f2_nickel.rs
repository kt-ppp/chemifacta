//! ADV1f-2: nickel from the sulfide ore and the nickel-iron cell: conservation of elements, mass,
//! charge and energy, refusals outside the ranges, determinism, and the comparison with Bureau of
//! Standards Circular 92.

use std::collections::BTreeMap;

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL,
        nickel_iron::{
            NickelIronCell, NickelIronDirection as Dir, NickelIronStop, hydroxide, lots,
            params::params,
        },
    },
    element::ElementTable,
    metallurgy::{
        Error,
        lot::Lot,
        nickel::{self, MatteSettings, ReductionSettings, RoastSettings},
    },
};

const T: f64 = 298.15;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn sum(lots: &[&Lot]) -> BTreeMap<String, f64> {
    let e = elements();
    let mut out = BTreeMap::new();
    for lot in lots {
        lot.validate(&e).unwrap();
        for (k, v) in lot.element_mol(&e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

/// What goes in, plus what the room gave, is what comes out; the mass too.
fn conserved(before: &[&Lot], after: &[&Lot], room: &BTreeMap<String, f64>) {
    let (a, b) = (sum(before), sum(after));
    let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).chain(room.keys()).collect();
    for k in keys {
        let get = |m: &BTreeMap<String, f64>| m.get(k).copied().unwrap_or(0.0);
        let miss = get(&a) + get(room) - get(&b);
        assert!(miss.abs() < 1e-9, "{k}: {miss}");
    }
    let e = elements();
    let charge: f64 = after.iter().map(|l| l.charge(&e).unwrap()).sum();
    assert!(charge.abs() < 1e-9, "charge {charge}");
}

fn mass(lot: &Lot) -> f64 {
    lot.mass_kg(&elements()).unwrap()
}

fn ore() -> Lot {
    lots::nickel_ore(1.0, 0.05, 0.20, &elements()).unwrap()
}

fn roast_settings() -> RoastSettings {
    RoastSettings {
        temperature_k: 900.0,
        air_ratio: 0.7,
        hold_s: 14400.0,
    }
}

struct Route {
    calcine: Lot,
    matte: Lot,
    refined: Lot,
    oxide: Lot,
    metal: Lot,
}

/// The whole dry route, checking every step's balance.
fn route() -> Route {
    let e = elements();
    let ore = ore();
    let roast = nickel::roast(&ore, &roast_settings(), &e).unwrap();
    conserved(&[&ore], &[&roast.product], &roast.atmosphere_exchange_mol);
    let iron = lots::iron_flux(1.0, &e).unwrap();
    let lime = lots::limestone(0.45, &e).unwrap();
    let coal = lots::charcoal(0.06, &e).unwrap();
    let fluxes = [&iron, &lime, &coal];
    let smelt = nickel::smelt(
        &roast.product,
        &fluxes,
        &MatteSettings { hold_s: 3600.0 },
        &e,
    )
    .unwrap();
    conserved(
        &[&roast.product, &iron, &lime, &coal],
        &[&smelt.matte, &smelt.slag],
        &smelt.atmosphere_exchange_mol,
    );
    println!(
        "matte {:.4} kg, grade {:.3}, recovery {:.3}; slag {:.3} kg SiO2 {:.3} CaO {:.3}",
        mass(&smelt.matte),
        smelt.matte_grade,
        smelt.nickel_recovery,
        mass(&smelt.slag),
        smelt.slag_sio2,
        smelt.slag_cao
    );
    // Silica for the oxidising fusion: about a third of the iron oxide it makes.
    let sand = lots::silica(0.013, &e).unwrap();
    let refine = nickel::refine(&smelt.matte, &[&sand], &e).unwrap();
    conserved(
        &[&smelt.matte, &sand],
        &[&refine.refined, &refine.slag],
        &refine.atmosphere_exchange_mol,
    );
    println!(
        "refined {:.4} kg, grade {:.3}, recovery {:.3}, slag SiO2 {:.3}",
        mass(&refine.refined),
        refine.matte_grade_out,
        refine.nickel_recovery,
        refine.slag_sio2
    );
    let dead = nickel::dead_roast(
        &refine.refined,
        &RoastSettings {
            temperature_k: 1273.15,
            air_ratio: 1.2,
            hold_s: 28800.0,
        },
        &e,
    )
    .unwrap();
    conserved(
        &[&refine.refined],
        &[&dead.product],
        &dead.atmosphere_exchange_mol,
    );
    assert!(dead.reaction_enthalpy_j < 0.0);
    let reducer = lots::charcoal(0.18 * mass(&dead.product), &e).unwrap();
    let reduced = nickel::reduce(
        &dead.product,
        &reducer,
        &ReductionSettings {
            temperature_k: 1423.15,
            hold_s: 14400.0,
        },
        &e,
    )
    .unwrap();
    conserved(
        &[&dead.product, &reducer],
        &[&reduced.metal],
        &reduced.atmosphere_exchange_mol,
    );
    assert!((reduced.oxide_reduced - 1.0).abs() < 1e-12);
    assert!(reduced.reaction_enthalpy_j > 0.0);
    Route {
        calcine: roast.product,
        matte: smelt.matte,
        refined: refine.refined,
        oxide: dead.product,
        metal: reduced.metal,
    }
}

#[test]
fn heats_at_298_agree_with_the_bulletin() {
    assert!((nickel::enthalpy_298("NiO").unwrap() + 239_300.0).abs() < 1.0);
    assert!((nickel::enthalpy_298("NiS").unwrap() + 91_000.0).abs() < 1.0);
    assert!((nickel::enthalpy_298("Ni3S2").unwrap() + 216_300.0).abs() < 1.0);
    assert!(nickel::enthalpy_298("Ni").unwrap().abs() < 1.0);
}

#[test]
fn the_dry_route_keeps_every_element_and_gives_nickel() {
    let r = route();
    let ni = |l: &Lot| sum(&[l]).get("Ni").copied().unwrap_or(0.0);
    assert!(ni(&r.metal) > 0.0);
    assert!(ni(&r.metal) < ni(&r.calcine));
    // The refined matte is the source's iron-free matte.
    let fe = sum(&[&r.refined])["Fe"] * 0.055845 / mass(&r.refined);
    assert!((fe - 0.005).abs() < 2e-4, "{fe}");
    assert!(mass(&r.matte) > mass(&r.refined));
    assert!(ni(&r.oxide) > 0.0);
    // Same inputs, same bytes.
    assert_eq!(r.metal, route().metal);
}

#[test]
fn the_furnaces_refuse_what_is_outside_the_model() {
    let e = elements();
    let mut s = roast_settings();
    s.temperature_k = 1100.0;
    assert_eq!(
        nickel::roast(&ore(), &s, &e).unwrap_err(),
        Error::Range(nickel::REFUSAL_ROAST_TEMPERATURE)
    );
    // An over-roasted charge has too little sulfur for a matte.
    s = roast_settings();
    s.air_ratio = 1.5;
    let dead = nickel::roast(&ore(), &s, &e).unwrap().product;
    let hold = MatteSettings { hold_s: 0.0 };
    assert_eq!(
        nickel::smelt(&dead, &[], &hold, &e).unwrap_err(),
        Error::Range(nickel::REFUSAL_OVER_ROASTED)
    );
    // Without iron oxide and lime the slag is all silica.
    let calcine = nickel::roast(&ore(), &roast_settings(), &e)
        .unwrap()
        .product;
    assert_eq!(
        nickel::smelt(&calcine, &[], &hold, &e).unwrap_err(),
        Error::Range(nickel::REFUSAL_SLAG_RANGE)
    );
    // Reducing below the source's temperature or time.
    let r = route();
    let c = lots::charcoal(0.1, &e).unwrap();
    for (temperature_k, hold_s) in [(1200.0, 14400.0), (1423.15, 600.0)] {
        let settings = ReductionSettings {
            temperature_k,
            hold_s,
        };
        assert!(matches!(
            nickel::reduce(&r.oxide, &c, &settings, &e),
            Err(Error::Range(_))
        ));
    }
}

fn made_hydroxide() -> Lot {
    let e = elements();
    let r = route();
    let acid = lots::dilute_acid(1.0, 0.2, &e).unwrap();
    let d = hydroxide::dissolve(&r.oxide, &acid, &e).unwrap();
    conserved(
        &[&r.oxide, &acid],
        &[&d.liquor, &d.residue],
        &BTreeMap::new(),
    );
    assert!(d.dissolved_mol > 0.0);
    // NiO + 2 H+ -> Ni2+ + H2O: -100.5 kJ per mole.
    assert!((d.heat_j / d.dissolved_mol - 100_530.0).abs() < 100.0);
    let soda = lots::soda_lye(1.0, 0.2, &e).unwrap();
    let p = hydroxide::precipitate(&d.liquor, &soda, &e).unwrap();
    conserved(
        &[&d.liquor, &soda],
        &[&p.cake, &p.filtrate],
        &BTreeMap::new(),
    );
    assert!((p.nickel_recovery - 1.0).abs() < 1e-12);
    p.cake
}

#[test]
fn the_hydroxide_is_made_from_the_oxide() {
    assert!(mass(&made_hydroxide()) > 0.0);
}

fn lye() -> Lot {
    lots::potash_lye(0.4, 0.1, &elements()).unwrap()
}

/// A bench cell of about 6 Ah.
fn cell_with(conductor: &Lot) -> NickelIronCell {
    let e = elements();
    NickelIronCell::new(
        &lots::nickel_hydroxide(0.1, &e).unwrap(),
        conductor,
        &lots::iron_powder(0.1, &e).unwrap(),
        &lye(),
        T,
        &e,
    )
    .unwrap()
}

fn cell() -> NickelIronCell {
    cell_with(&lots::nickel_flake(0.02, &elements()).unwrap())
}

fn cell_sum(c: &NickelIronCell) -> BTreeMap<String, f64> {
    let l = c.lots();
    sum(&[&l[0], &l[1], &l[2]])
}

/// One run, checking elements, electric charge and energy.
fn run(
    c: &mut NickelIronCell,
    dir: Dir,
    current: f64,
    seconds: f64,
    limit: Option<f64>,
) -> chemifacta_core::electro::nickel_iron::NickelIronRunReport {
    let e = elements();
    let before = cell_sum(c);
    let r = c.run(dir, current, seconds, T, limit, &e).unwrap();
    let after = cell_sum(c);
    for (k, v) in &before {
        let gas = match k.as_str() {
            "H" => 2.0 * r.hydrogen_mol,
            "O" => 2.0 * r.oxygen_mol,
            _ => 0.0,
        };
        assert!((v - after[k] - gas).abs() < 1e-9, "{k}");
    }
    assert!(c.charge(&e).unwrap().abs() < 1e-9);
    assert!((r.charge_c - current * r.run_s).abs() < 1e-6 * r.charge_c + 1e-9);
    assert!((r.heat_j - (r.work_j - r.enthalpy_change_j)).abs() < 1e-6);
    r
}

#[test]
fn the_cell_charges_and_discharges_and_balances() {
    let p = params().unwrap();
    let mut c = cell();
    let capacity = c.capacity_ah().unwrap();
    let normal = capacity / 5.0;
    // A new cell holds no charge: no open-circuit voltage and nothing to give.
    assert!(c.voltage(Dir::Discharge, 0.0, T).is_err());
    let first = run(&mut c.clone(), Dir::Discharge, normal, 3600.0, None);
    assert_eq!(first.stopped, Some(NickelIronStop::Exhausted));
    assert_eq!(first.charge_c, 0.0);
    // The first charge of iron powder makes hydrogen at the iron plate.
    let charge = run(&mut c, Dir::Charge, normal, 7.0 * 3600.0, None);
    assert!(charge.hydrogen_mol > charge.oxygen_mol);
    assert!(charge.work_j > 0.0 && charge.heat_j > 0.0);
    assert!((c.voltage(Dir::Discharge, 0.0, T).unwrap().terminal_v - 1.33).abs() < 1e-12);
    let out = run(&mut c, Dir::Discharge, normal, 10.0 * 3600.0, Some(0.9));
    assert!(out.work_j < 0.0 && out.heat_j > 0.0);
    assert_eq!(out.hydrogen_mol + out.oxygen_mol, 0.0);
    // Fe + 2 Ni(OH)3 -> Fe(OH)2 + 2 Ni(OH)2: -288 kJ for two electrons.
    let per_pair = out.enthalpy_change_j / (out.charge_c / FARADAY_C_PER_MOL / 2.0);
    assert!((per_pair + 287_900.0).abs() < 1500.0, "{per_pair}");
    // A later charge returns most of what it takes in.
    let again = run(&mut c, Dir::Charge, normal, 7.0 * 3600.0, None);
    let out2 = run(&mut c, Dir::Discharge, normal, 10.0 * 3600.0, Some(0.9));
    let ah_efficiency = out2.charge_c / again.charge_c;
    println!(
        "capacity {capacity:.2} Ah; delivered {:.2} Ah to 0.9 V; mean {:.3} V; Ah efficiency {ah_efficiency:.2}; end of charge {:.2} V; R {:.4} ohm",
        out2.charge_c / 3600.0,
        -out2.work_j / out2.charge_c,
        again.end_voltage.terminal_v,
        out2.start_voltage.resistance_ohm
    );
    assert!((0.5..0.9).contains(&ah_efficiency));
    // The utilisation of the source bounds what comes out.
    assert!(out2.charge_c / 3600.0 <= capacity * (1.0 + 1e-9));
    assert!(p.chemistry.usable_nickel_share < 1.0);
}

#[test]
fn a_faster_discharge_gives_a_lower_voltage() {
    let mut full = cell();
    let capacity = full.capacity_ah().unwrap();
    run(&mut full, Dir::Charge, capacity / 5.0, 10.0 * 3600.0, None);
    let mut last = f64::INFINITY;
    for (rate, source_mean, end) in [
        (1.0, 1.14, 0.9),
        (2.0, 1.05, 0.8),
        (3.0, 0.95, 0.7),
        (5.0, 0.75, 0.5),
    ] {
        let mut c = full.clone();
        let r = run(
            &mut c,
            Dir::Discharge,
            rate * capacity / 5.0,
            36000.0,
            Some(end),
        );
        let mean = -r.work_j / r.charge_c;
        println!(
            "rate {rate}: mean {mean:.3} V (C92 {source_mean}), {:.2} of capacity",
            r.charge_c / 3600.0 / capacity
        );
        assert!(mean < last);
        last = mean;
    }
}

#[test]
fn without_a_conductor_the_cell_gives_little() {
    let e = elements();
    let mut good = cell();
    let mut poor = cell_with(&lots::nickel_flake(0.002, &e).unwrap());
    for c in [&mut good, &mut poor] {
        let a = c.capacity_ah().unwrap() / 5.0;
        run(c, Dir::Charge, a, 25_200.0, None);
    }
    let a = good.capacity_ah().unwrap() / 5.0;
    let g = run(&mut good, Dir::Discharge, a, 36000.0, Some(0.9));
    let p = run(&mut poor, Dir::Discharge, a, 36000.0, Some(0.9));
    assert!(p.charge_c < 0.5 * g.charge_c);
}

#[test]
fn the_cell_takes_the_nickel_made_on_the_bench() {
    let e = elements();
    let r = route();
    let c = NickelIronCell::new(
        &made_hydroxide(),
        &r.metal,
        &lots::iron_powder(0.05, &e).unwrap(),
        &lye(),
        T,
        &e,
    )
    .unwrap();
    assert!(c.conductor_share > 0.0);
}

#[test]
fn the_cell_refuses_what_is_outside_the_model() {
    let e = elements();
    let h = lots::nickel_hydroxide(0.1, &e).unwrap();
    let n = lots::nickel_flake(0.02, &e).unwrap();
    let fe = lots::iron_powder(0.1, &e).unwrap();
    let weak = lots::potash_lye(0.4, 0.02, &e).unwrap();
    assert!(NickelIronCell::new(&h, &n, &fe, &weak, T, &e).is_err());
    assert!(NickelIronCell::new(&h, &n, &fe, &lye(), 270.0, &e).is_err());
    let soda = lots::soda_lye(0.4, 0.1, &e).unwrap();
    assert!(NickelIronCell::new(&h, &n, &fe, &soda, T, &e).is_err());
    let mut c = cell();
    let capacity = c.capacity_ah().unwrap();
    assert!(
        c.run(Dir::Discharge, 1.2 * capacity, 60.0, T, None, &e)
            .is_err()
    );
    assert!(
        c.run(Dir::Charge, 0.5 * capacity, 60.0, T, None, &e)
            .is_err()
    );
    assert!(c.run(Dir::Charge, 0.1, 60.0, 330.0, None, &e).is_err());
}
