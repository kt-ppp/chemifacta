//! MET2b-1: the copper fire-refining hearth. Historical numbers are compared
//! as ranges and orders, never fitted.

use std::collections::BTreeMap;

use chemifacta_core::{
    copper_fire::{FireHearth, Imp, lots, params::params},
    copper_wet::{self, Grind, IronForm, WetTank},
    electro::copper_refining::{RefiningCell, lots as elec_lots},
    element::ElementTable,
    metallurgy::lot::{Component, Lot, species_molar_mass_formula},
};

const T: f64 = 1473.15;
const HOUR: f64 = 3600.0;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn add_all(maps: &[BTreeMap<String, f64>]) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for m in maps {
        for (k, v) in m {
            *out.entry(k.clone()).or_insert(0.0) += v;
        }
    }
    out
}

fn gas_elements(gas: &BTreeMap<String, f64>, e: &ElementTable) -> BTreeMap<String, f64> {
    chemifacta_core::electro::element_mol_of(gas, e).unwrap()
}

fn assert_elements_equal(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>, what: &str) {
    let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-12),
            "{what}: {k}: {x} vs {y}"
        );
    }
}

fn blister_charge(e: &ElementTable) -> Vec<Lot> {
    vec![
        lots::blister(5.0, e).unwrap(),
        lots::cement_copper(5.0, e).unwrap(),
        lots::flux_sand(0.5, e).unwrap(),
    ]
}

fn charged(e: &ElementTable) -> FireHearth {
    let mut h = FireHearth::new(T).unwrap();
    h.charge(&blister_charge(e), e).unwrap();
    h
}

fn removed_share(h: &FireHearth, imp: Imp) -> f64 {
    let p = h.partition();
    let ix = Imp::ALL.iter().position(|i| *i == imp).unwrap();
    let total = p.imp_metal[ix] + p.imp_slag[ix];
    p.imp_slag[ix] / total
}

#[test]
fn data_loads_and_the_hearth_range_is_inside_the_printed_rows() {
    let p = params().unwrap();
    assert_eq!(p.classification, "provisional");
    assert!(p.thermo.t_k[0] <= p.validity.minimum_k && p.validity.maximum_k <= p.thermo.t_k[1]);
}

/// The printed USGS Bulletin 2131 rows the model uses, at 1400 and 1500 K, checked against the
/// printed pages (copper p.85: T x printed (HT-H298)/T = 1400 x 31.55 and 1500 x 31.63;
/// cuprite p.189; ferrous oxide (fictive) p.191).
#[test]
fn the_held_rows_are_the_printed_usgs_values() {
    let p = params().unwrap();
    let th = &p.thermo;
    assert_eq!(th.t_k, [1400.0, 1500.0]);
    assert_eq!(th.cu2o_df_h_kj, [-191.0, -189.4]);
    assert_eq!(th.cu2o_df_g_kj, [-66.2, -57.4]);
    assert_eq!(th.feo_df_h_kj, [-273.3, -273.0]);
    assert_eq!(th.feo_df_g_kj, [-179.0, -172.3]);
    assert!((th.cu_increment_kj[0] - 1400.0 * 31.55 / 1000.0).abs() < 1e-9);
    assert!((th.cu_increment_kj[1] - 1500.0 * 31.63 / 1000.0).abs() < 1e-9);
}

/// Lead has no printed row at the hearth temperature (USGS PbO stops at 1000 K), so its
/// exchange constant is [provisional, unconfirmed]. The only thing the model claims for it is
/// the order the books give: iron more easily oxidised than lead, lead more than nickel. The
/// order must hold over the whole hearth range, not at one temperature.
#[test]
fn the_exchange_order_iron_lead_nickel_holds_over_the_hearth_range() {
    let e = elements();
    let p = params().unwrap();
    let ex = &p.exchange;
    let th = &p.thermo;
    for t in [1400.0, 1450.0, 1473.15, 1500.0] {
        let dg_fe = th.at(th.feo_df_g_kj, t) - th.at(th.cu2o_df_g_kj, t);
        assert!(
            dg_fe < ex.lead_dg_kj && ex.lead_dg_kj < ex.nickel_dg_kj,
            "{t} K"
        );
        let mut h = FireHearth::new(t).unwrap();
        h.charge(&blister_charge(&e), &e).unwrap();
        for _ in 0..8 {
            h.run(HOUR, true, &e).unwrap();
        }
        assert!(
            removed_share(&h, Imp::Fe) > removed_share(&h, Imp::Pb),
            "{t} K"
        );
        assert!(
            removed_share(&h, Imp::Pb) > removed_share(&h, Imp::Ni),
            "{t} K"
        );
        h.validate(&e).unwrap();
    }
}

#[test]
fn charge_closes_the_elements_with_the_air_and_the_gas() {
    let e = elements();
    let lots_in = blister_charge(&e);
    let before = add_all(
        &lots_in
            .iter()
            .map(|l| l.element_mol(&e).unwrap())
            .collect::<Vec<_>>(),
    );
    let mut h = FireHearth::new(T).unwrap();
    let r = h.charge(&lots_in, &e).unwrap();
    assert!(
        r.gas_mol["H2O"] > 0.0,
        "the damp of the cement copper leaves as steam"
    );
    let mut after = add_all(&[h.element_mol(), gas_elements(&r.gas_mol, &e)]);
    *after.entry("O".into()).or_insert(0.0) -= r.air_oxygen_mol;
    assert_elements_equal(&before, &after, "charge");
    h.validate(&e).unwrap();
}

#[test]
fn blow_oxidises_iron_first_and_leaves_silver_and_gold() {
    let e = elements();
    let mut h = charged(&e);
    let ag0 = h.element_mol()["Ag"];
    let au0 = h.element_mol()["Au"];
    // Without air nothing is oxidised but what the charge carried.
    assert!(removed_share(&h, Imp::Fe) < 0.5);
    let mut last_a = h.partition().activity;
    for _ in 0..8 {
        h.run(HOUR, true, &e).unwrap();
        assert!(
            h.partition().activity >= last_a,
            "the oxide activity rises with the oxygen"
        );
        last_a = h.partition().activity;
    }
    assert!(removed_share(&h, Imp::Fe) > 0.99, "iron");
    // The order of the exchange constants (iron, then lead, then nickel).
    assert!(removed_share(&h, Imp::Fe) > removed_share(&h, Imp::Pb));
    assert!(removed_share(&h, Imp::Pb) > removed_share(&h, Imp::Ni));
    // Silver and gold have no oxide in the model: all stay with the metal.
    assert_eq!(h.element_mol()["Ag"], ag0);
    assert_eq!(h.element_mol()["Au"], au0);
    h.validate(&e).unwrap();
}

#[test]
fn a_blow_conserves_elements_and_the_heat_is_the_held_formation_enthalpy() {
    let e = elements();
    let mut h = charged(&e);
    let before = h.element_mol();
    let r = h.run(4.0 * HOUR, true, &e).unwrap();
    let mut after = add_all(&[h.element_mol(), gas_elements(&r.gas_mol, &e)]);
    *after.entry("O".into()).or_insert(0.0) -= r.oxygen_absorbed_mol;
    assert_elements_equal(&before, &after, "blow");
    h.validate(&e).unwrap();
    assert!(r.oxygen_absorbed_mol > 0.0);
    // Oxidation gives heat; an independent sum over the printed rows.
    let p = params().unwrap();
    let th = &p.thermo;
    let part = h.partition();
    let h_cu2o = th.at(th.cu2o_df_h_kj, T) * 1000.0;
    let h_feo = th.at(th.feo_df_h_kj, T) * 1000.0;
    // PbO is not held (the USGS table stops at 1000 K): its heat is not counted, and its
    // amount is reported with the oxides of unknown formation enthalpy.
    let held = (part.cu2o_metal + part.cu2o_slag) * h_cu2o + part.imp_slag[0] * h_feo;
    assert!(r.heat_released_j > 0.0);
    // The hearth started with no oxide held at all in this charge besides what the
    // blister's Cu2O brought; compare against the difference to that start.
    let start = charged(&e);
    let sp = start.partition();
    let held0 = (sp.cu2o_metal + sp.cu2o_slag) * h_cu2o + sp.imp_slag[0] * h_feo;
    assert!((r.heat_released_j - (held0 - held)).abs() <= 1e-6 * held.abs().max(1.0));
    let at = |imp: Imp| Imp::ALL.iter().position(|i| *i == imp).unwrap();
    let unmodelled = part.imp_slag[at(Imp::Ni)]
        + part.imp_slag[at(Imp::As)]
        + part.imp_slag[at(Imp::Sb)]
        + part.imp_slag[at(Imp::Pb)]
        + part.sio2
        + part.p2o5;
    assert!(part.imp_slag[at(Imp::Pb)] > 0.0);
    assert!((r.unmodelled_oxide_mol - unmodelled).abs() <= 1e-12 * unmodelled.max(1.0));
}

#[test]
fn a_long_blow_raises_the_oxide_activity_and_the_slag_carries_copper() {
    let e = elements();
    let mut h = charged(&e);
    for _ in 0..3 {
        h.run(8.0 * HOUR, true, &e).unwrap();
    }
    h.validate(&e).unwrap();
    let p = h.partition();
    assert!(p.activity > 0.6, "a = {}", p.activity);
    let cu_total = h.element_mol()["Cu"];
    assert!(
        2.0 * p.cu2o_slag > 0.15 * cu_total,
        "copper in the slag {} of {cu_total}",
        2.0 * p.cu2o_slag
    );
}

#[test]
fn skim_takes_the_slag_off_and_closes_the_elements() {
    let e = elements();
    let mut h = charged(&e);
    h.run(6.0 * HOUR, true, &e).unwrap();
    let before = h.element_mol();
    let sk = h.skim(&e).unwrap();
    assert!(sk.slag_kg > 0.0 && sk.copper_kg > 0.0);
    let slag_el = sk.slag.element_mol(&e).unwrap();
    let after = add_all(&[h.element_mol(), slag_el]);
    assert_elements_equal(&before, &after, "skim");
    h.validate(&e).unwrap();
    assert!(h.slag_kg(&e).unwrap() < 0.05 * sk.slag_kg);
    assert!((sk.slag.mass_kg(&e).unwrap() - sk.slag_kg).abs() < 1e-9);
}

#[test]
fn poling_takes_the_oxygen_out_and_the_cast_anode_runs_in_the_refining_cell() {
    let e = elements();
    let mut h = charged(&e);
    h.run(6.0 * HOUR, true, &e).unwrap();
    h.skim(&e).unwrap();
    let o_before = h.partition().cu2o_metal;
    let a_before = h.partition().activity;
    assert!(o_before > 0.0);
    // Green wood poles, a few of them.
    let before = add_all(&[h.element_mol()]);
    let wood = lots::wood_pole(1.5).unwrap();
    let r = h.pole(&wood, &e).unwrap();
    assert!(r.oxygen_removed_mol > 0.0);
    assert!(h.partition().cu2o_metal < o_before);
    assert!(h.partition().activity < a_before);
    // Bath oxygen out with the gas, the reductant gone.
    let wood_el = wood.element_mol(&e).unwrap();
    let mut gas = gas_elements(&r.gas_mol, &e);
    *gas.entry("O".into()).or_insert(0.0) -= r.air_oxygen_mol;
    let lhs = add_all(&[before, wood_el]);
    let rhs = add_all(&[h.element_mol(), gas]);
    assert_elements_equal(&lhs, &rhs, "pole");
    h.validate(&e).unwrap();
    // Pole until the bath is reduced, then cast.
    for _ in 0..4 {
        h.pole(&lots::charcoal(0.3, &e).unwrap(), &e).unwrap();
    }
    // The metal may have formed a little slag again.
    if h.slag_kg(&e).unwrap() > 0.0 {
        h.skim(&e).unwrap();
    }
    let metal_kg_before = h.mass_kg(&e).unwrap();
    let anode = h.cast_anode().unwrap();
    assert!((anode.mass_kg(&e).unwrap() - metal_kg_before).abs() < 1e-6 * metal_kg_before);
    assert!(h.is_empty());
    // Range check against Ulke's anodes (96-99.9 % Cu): a range, not a fit.
    let cu = anode.element_mol(&e).unwrap()["Cu"] * 63.546e-3 / anode.mass_kg(&e).unwrap();
    assert!((0.96..=0.9995).contains(&cu), "copper share {cu}");
    // ELEC3b takes the lot as it is: a plate with anode, starter sheet and a bath.
    let bath = elec_lots::prepare_bath(
        &[
            elec_lots::water(4.0, &e).unwrap(),
            elec_lots::chalcanthite(0.6, &e).unwrap(),
            elec_lots::oil_of_vitriol(0.2, &e).unwrap(),
        ],
        &e,
    )
    .unwrap();
    let mut cell = RefiningCell::new(
        &anode,
        &elec_lots::starter_sheet(0.02, &e).unwrap(),
        &bath,
        0.01,
        0.04,
        318.15,
        &e,
    )
    .unwrap();
    let r = cell.run(1.5, 2.0 * 86_400.0, 318.15, &e).unwrap();
    assert!(r.charge_c > 0.0);
    cell.validate(&e).unwrap();
}

#[test]
fn the_cast_refuses_slag_and_leaves_the_hearth_as_it_was() {
    let e = elements();
    let mut h = charged(&e);
    h.run(6.0 * HOUR, true, &e).unwrap();
    let copy = h.clone();
    assert!(h.cast_anode().is_err());
    assert_eq!(h, copy);
}

#[test]
fn same_operations_same_result_and_the_state_round_trips() {
    let e = elements();
    let run = || {
        let mut h = charged(&e);
        h.run(3.0 * HOUR, true, &e).unwrap();
        h.skim(&e).unwrap();
        h.pole(&lots::wood_pole(0.5).unwrap(), &e).unwrap();
        h
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    let json = serde_json::to_string(&a).unwrap();
    let back: FireHearth = serde_json::from_str(&json).unwrap();
    assert_eq!(a, back);
}

#[test]
fn out_of_range_requests_are_refused_without_a_change() {
    let e = elements();
    assert!(FireHearth::new(1300.0).is_err());
    assert!(FireHearth::new(1600.0).is_err());
    let mut empty = FireHearth::new(T).unwrap();
    assert!(empty.run(HOUR, true, &e).is_err());
    let mut h = charged(&e);
    let copy = h.clone();
    assert!(h.run(0.0, true, &e).is_err());
    assert!(h.run(1.0e9, true, &e).is_err());
    let sodium = Lot::new(
        "x",
        "",
        vec![Component::Matrix {
            record: "x".into(),
            mass_kg: 1.0,
            mass_fractions: BTreeMap::from([("Na".to_owned(), 1.0)]),
        }],
    );
    assert!(h.charge(&[sodium], &e).is_err());
    assert!(
        h.charge(&[lots::cement_copper(500.0, &e).unwrap()], &e)
            .is_err()
    );
    assert!(h.pole(&lots::flux_sand(0.1, &e).unwrap(), &e).is_err());
    assert_eq!(h, copy);
}

#[test]
fn damp_cement_copper_from_the_wet_tank_is_charged_as_it_comes() {
    let e = elements();
    // Leach and cement as in MET2a, take the damp solids of the second tank.
    let ore = copper_wet::lots::ore(Grind::Ground, 0.10, 0.5, &e).unwrap();
    let acid = copper_wet::lots::oil_of_vitriol(0.12, &e).unwrap();
    let water = copper_wet::lots::water(2.0, &e).unwrap();
    let mut leach = WetTank::new(&[ore], &[acid, water], 333.15, &e).unwrap();
    leach.run(8.0 * HOUR, 333.15, false, &e).unwrap();
    let pls = leach.separate(false, &e).unwrap();
    let iron = copper_wet::lots::scrap_iron(IronForm::Powder, 0.12, &e).unwrap();
    let mut cem = WetTank::new(&[iron], &[pls.liquor], 333.15, &e).unwrap();
    cem.run(4.0 * HOUR, 333.15, false, &e).unwrap();
    let sep = cem.separate(false, &e).unwrap();
    let cake = sep.solids;
    let before = cake.element_mol(&e).unwrap();
    assert!(
        before.contains_key("Cl") && before.contains_key("S"),
        "the cake keeps liquor"
    );
    let mut h = FireHearth::new(T).unwrap();
    let r = h
        .charge(&[cake, lots::flux_sand(0.05, &e).unwrap()], &e)
        .unwrap();
    assert!(r.gas_mol.contains_key("HCl") && r.gas_mol.contains_key("SO2"));
    h.validate(&e).unwrap();
    let kg = species_molar_mass_formula("Cu", &e).unwrap() * h.element_mol()["Cu"];
    assert!(kg > 0.01, "copper {kg} kg");
}

#[test]
fn a_sample_of_the_metal_is_the_metal_and_the_rest_stays_closed() {
    let e = elements();
    let mut h = charged(&e);
    h.run(4.0 * HOUR, true, &e).unwrap();
    let before = h.element_mol();
    let lot = h.sample_metal(0.05, &e).unwrap();
    assert!((lot.mass_kg(&e).unwrap() - 0.05).abs() < 1e-12);
    let after = add_all(&[h.element_mol(), lot.element_mol(&e).unwrap()]);
    assert_elements_equal(&before, &after, "sample");
    h.validate(&e).unwrap();
    // The slag is not sampled, and a sample as big as the metal is refused.
    assert!(h.sample_metal(1.0e3, &e).is_err());
    assert!(h.sample_metal(-1.0, &e).is_err());
}

/// Fire-refined copper against the books: Ulke 1903 p.145 gives a good
/// fire-refined blister (Cu 99.57 %, Fe 0.009 %, Pb 0.027 %, As 0.038 %).
/// Only a range check; the model is not tuned to it, and the numbers the
/// hearth makes are printed in docs/process/MET2.md 14.5.
#[test]
fn a_refined_anode_is_in_the_range_the_books_give_for_the_main_metals() {
    let e = elements();
    let mut h = charged(&e);
    for _ in 0..3 {
        h.run(2.0 * HOUR, true, &e).unwrap();
    }
    h.skim(&e).unwrap();
    for _ in 0..4 {
        h.pole(&lots::charcoal(0.3, &e).unwrap(), &e).unwrap();
    }
    if h.slag_kg(&e).unwrap() > 0.0 {
        h.skim(&e).unwrap();
    }
    let anode = h.cast_anode().unwrap();
    let a = chemifacta_core::copper_fire::assay::sample_assay(&anode, &e).unwrap();
    assert!((0.96..=0.9995).contains(&a.copper), "Cu {}", a.copper);
    assert!(a.iron < 0.007, "Fe {}", a.iron); // Kalakent anodes: up to 0.7 % Fe
    // Silver and gold stay with the copper: more than the blister had.
    assert!(a.silver > 0.002);
    assert!(a.oxygen < 0.03);
}
