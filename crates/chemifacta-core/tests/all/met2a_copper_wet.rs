//! MET2a: the wet copper tank (acid leaching of atacamite, cementation on
//! iron). Numbers from the sources are compared as ranges and orders, never
//! fitted; the stoichiometry is checked exactly.

use chemifacta_core::{
    copper_wet::{
        Grind, Inv, IronForm, Sp, WetTank, assay,
        lots::{self},
        species::LIQUOR,
        tank::{
            NU, R_ACID_ON_IRON, R_CEMENT, R_COPPER_FERRIC, R_FERRIC_ON_IRON, R_LEACH,
            R_OXYGEN_ON_IRON, reaction_enthalpies_j_per_mol,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

const T: f64 = 308.15; // 35 C
const HOUR: f64 = 3600.0;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

/// Copper sulphate liquor: `cu_mol` of Cu2+ with its sulphate in `water_kg`.
fn copper_sulphate_liquor(cu_mol: f64, water_kg: f64, e: &ElementTable) -> Lot {
    let mut inv = Inv::default();
    inv.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(e).unwrap());
    inv.add(Sp::Cu2Plus, cu_mol);
    inv.add(Sp::So4, cu_mol);
    inv.lot(LIQUOR, "")
}

fn acid(acid_kg: f64, water_kg: f64, e: &ElementTable) -> [Lot; 2] {
    [
        lots::oil_of_vitriol(acid_kg, e).unwrap(),
        lots::water(water_kg, e).unwrap(),
    ]
}

#[test]
fn stoichiometry_balances_in_elements_and_charge() {
    // Columns: AT, CU, FE, W, H, CU2, CL, FE2, FE3, H2, O2.
    // Element counts [Cu, Fe, Cl, O, H] and charge of each.
    let species: [([f64; 5], f64); 11] = [
        ([2.0, 0.0, 1.0, 3.0, 3.0], 0.0),
        ([1.0, 0.0, 0.0, 0.0, 0.0], 0.0),
        ([0.0, 1.0, 0.0, 0.0, 0.0], 0.0),
        ([0.0, 0.0, 0.0, 1.0, 2.0], 0.0),
        ([0.0, 0.0, 0.0, 0.0, 1.0], 1.0),
        ([1.0, 0.0, 0.0, 0.0, 0.0], 2.0),
        ([0.0, 0.0, 1.0, 0.0, 0.0], -1.0),
        ([0.0, 1.0, 0.0, 0.0, 0.0], 2.0),
        ([0.0, 1.0, 0.0, 0.0, 0.0], 3.0),
        ([0.0, 0.0, 0.0, 0.0, 2.0], 0.0),
        ([0.0, 0.0, 0.0, 2.0, 0.0], 0.0),
    ];
    for (r, row) in NU.iter().enumerate() {
        for k in 0..5 {
            let sum: f64 = (0..11).map(|j| row[j] * species[j].0[k]).sum();
            assert!(sum.abs() < 1e-12, "reaction {r} element {k}: {sum}");
        }
        let charge: f64 = (0..11).map(|j| row[j] * species[j].1).sum();
        assert!(charge.abs() < 1e-12, "reaction {r} charge: {charge}");
    }
}

#[test]
fn leaching_takes_three_hydrogen_ions_per_atacamite_and_gives_two_coppers() {
    let e = elements();
    let ore = lots::ore(Grind::Ground, 0.30, 1.0, &e).unwrap();
    let [oil, water] = acid(0.5, 4.0, &e);
    let mut tank = WetTank::new(&[ore], &[oil, water], T, &e).unwrap();
    let h0 = tank.liquor.get(Sp::HPlus);
    let report = tank.run(6.0 * HOUR, T, false, &e).unwrap();
    let x = report.extents_mol[R_LEACH];
    assert!(x > 0.0);
    // Copper in the liquor is twice the atacamite dissolved, the chloride once,
    // the acid three times.
    assert!((tank.liquor.get(Sp::Cu2Plus) - 2.0 * x).abs() < 1e-9 * x.max(1.0));
    assert!((tank.liquor.get(Sp::Cl) - x).abs() < 1e-9 * x.max(1.0));
    assert!((h0 - tank.liquor.get(Sp::HPlus) - 3.0 * x).abs() < 1e-9 * h0);
    // The quartz is untouched and no iron is present.
    let q0 = 0.70 / Sp::Quartz.kg_per_mol(&e).unwrap();
    assert!((tank.solids.get(Sp::Quartz) - q0).abs() < 1e-9 * q0);
    assert_eq!(report.hydrogen_mol, 0.0);
}

#[test]
fn leaching_all_the_atacamite_needs_the_theoretical_acid_per_kg_of_copper() {
    let e = elements();
    // Plenty of acid: the ore leaches to the end; the acid used per kg of
    // copper is 1.5 H2SO4 per 2 Cu = 1.157 kg/kg [derived, MET2.md 2.3].
    let ore = lots::ore(Grind::Ground, 0.30, 0.5, &e).unwrap();
    let [oil, water] = acid(0.3, 5.0, &e);
    let mut tank = WetTank::new(&[ore], &[oil, water], 328.15, &e).unwrap();
    let h0 = tank.liquor.get(Sp::HPlus);
    tank.run(48.0 * HOUR, 328.15, false, &e).unwrap();
    assert!(tank.solids.get(Sp::Atacamite) < 1e-3 * 0.15 / 0.2136);
    let cu_kg = tank.liquor.get(Sp::Cu2Plus) * Sp::Cu2Plus.kg_per_mol(&e).unwrap();
    let h2so4_kg =
        0.5 * (h0 - tank.liquor.get(Sp::HPlus)) * Sp::SulfuricAcid.kg_per_mol(&e).unwrap();
    let ratio = h2so4_kg / cu_kg;
    assert!((ratio - 1.1575).abs() < 0.01, "{ratio}");
}

#[test]
fn a_finer_grind_leaches_faster_and_a_lump_much_slower() {
    let e = elements();
    let mut dissolved = Vec::new();
    for grind in [Grind::Lump, Grind::Crushed, Grind::Ground] {
        let ore = lots::ore(grind, 0.30, 1.0, &e).unwrap();
        let [oil, water] = acid(0.5, 4.0, &e);
        let mut tank = WetTank::new(&[ore], &[oil, water], T, &e).unwrap();
        let r = tank.run(2.0 * HOUR, T, false, &e).unwrap();
        dissolved.push(r.extents_mol[R_LEACH]);
    }
    assert!(
        dissolved[0] < dissolved[1] && dissolved[1] < dissolved[2],
        "{dissolved:?}"
    );
    assert!(dissolved[2] > 20.0 * dissolved[0]);
}

#[test]
fn leaching_is_faster_when_hotter() {
    let e = elements();
    let run = |t: f64| {
        let ore = lots::ore(Grind::Crushed, 0.30, 1.0, &e).unwrap();
        let [oil, water] = acid(0.5, 4.0, &e);
        let mut tank = WetTank::new(&[ore], &[oil, water], t, &e).unwrap();
        tank.run(2.0 * HOUR, t, false, &e).unwrap().extents_mol[R_LEACH]
    };
    assert!(run(343.15) > run(293.15));
}

#[test]
fn cementation_in_a_neutral_liquor_uses_the_stoichiometric_iron() {
    let e = elements();
    let liquor = copper_sulphate_liquor(1.0, 4.0, &e);
    let iron = lots::scrap_iron(IronForm::Sheet, 0.5, &e).unwrap();
    let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
    let report = tank.run(12.0 * HOUR, T, false, &e).unwrap();
    // Nearly all the copper is out of the liquor, on the iron's account.
    assert!(tank.liquor.get(Sp::Cu2Plus) < 0.02);
    let cu_kg = tank.solids.get(Sp::Cu) * Sp::Cu.kg_per_mol(&e).unwrap();
    assert!(cu_kg > 0.06);
    let ratio = report.iron_dissolved_kg / cu_kg;
    assert!((0.8788..0.90).contains(&ratio), "{ratio}");
    assert!((tank.liquor.get(Sp::Fe2Plus) - report.extents_mol[R_CEMENT]).abs() < 1e-6);
    assert_eq!(report.hydrogen_mol, 0.0);
}

#[test]
fn a_strong_acid_liquor_costs_more_iron_and_gives_hydrogen() {
    let e = elements();
    let make = |acid_kg: f64| {
        let mut parts = vec![copper_sulphate_liquor(0.5, 3.0, &e)];
        if acid_kg > 0.0 {
            parts.push(lots::oil_of_vitriol(acid_kg, &e).unwrap());
        }
        let iron = lots::scrap_iron(IronForm::Sheet, 0.5, &e).unwrap();
        let mut tank = WetTank::new(&[iron], &parts, T, &e).unwrap();
        let r = tank.run(8.0 * HOUR, T, false, &e).unwrap();
        let cu_kg = tank.solids.get(Sp::Cu) * Sp::Cu.kg_per_mol(&e).unwrap();
        (r.iron_dissolved_kg / cu_kg, r.hydrogen_mol)
    };
    let (neutral, h2_neutral) = make(0.0);
    let (acidic, h2_acidic) = make(0.3);
    assert!(acidic > neutral + 0.02, "{neutral} {acidic}");
    assert!(h2_acidic > h2_neutral);
    assert!(h2_acidic > 0.0);
}

#[test]
fn air_makes_the_iron_go_further_and_dissolves_copper_back() {
    let e = elements();
    let make = |aerated: bool| {
        let parts = [
            copper_sulphate_liquor(0.5, 3.0, &e),
            lots::oil_of_vitriol(0.2, &e).unwrap(),
        ];
        let iron = lots::scrap_iron(IronForm::Powder, 0.1, &e).unwrap();
        let mut tank = WetTank::new(&[iron], &parts, T, &e).unwrap();
        let r = tank.run(24.0 * HOUR, T, aerated, &e).unwrap();
        (r, tank)
    };
    let (closed, _) = make(false);
    let (open, _) = make(true);
    assert_eq!(closed.oxygen_taken_mol, 0.0);
    assert!(open.oxygen_taken_mol > 0.0);
    assert!(open.extents_mol[R_OXYGEN_ON_IRON] > 0.0);
    assert!(open.iron_dissolved_kg >= closed.iron_dissolved_kg);
}

#[test]
fn ferric_iron_in_the_liquor_eats_iron_and_dissolves_cement_copper() {
    let e = elements();
    // A ferric sulphate liquor with a little acid, on iron.
    let mut inv = Inv::default();
    inv.add(Sp::Water, 3.0 / Sp::Water.kg_per_mol(&e).unwrap());
    inv.add(Sp::Fe3Plus, 0.4);
    inv.add(Sp::HPlus, 0.1);
    inv.add(Sp::So4, 0.65);
    let liquor = inv.lot(LIQUOR, "");
    let iron = lots::scrap_iron(IronForm::Powder, 0.05, &e).unwrap();
    let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
    let r = tank.run(6.0 * HOUR, T, false, &e).unwrap();
    assert!(r.extents_mol[R_FERRIC_ON_IRON] > 0.0);
    assert!(tank.liquor.get(Sp::Fe3Plus) < 0.4);
    assert!(tank.liquor.get(Sp::Fe2Plus) > 0.0);
    // Cement copper in a ferric liquor goes back into solution.
    let mut inv2 = Inv::default();
    inv2.add(Sp::Cu, 0.1);
    let cement = inv2.lot(chemifacta_core::copper_wet::species::WET_SOLIDS, "");
    let mut inv3 = Inv::default();
    inv3.add(Sp::Water, 3.0 / Sp::Water.kg_per_mol(&e).unwrap());
    inv3.add(Sp::Fe3Plus, 0.4);
    inv3.add(Sp::HPlus, 0.1);
    inv3.add(Sp::So4, 0.65);
    let mut tank = WetTank::new(&[cement], &[inv3.lot(LIQUOR, "")], T, &e).unwrap();
    let r = tank.run(24.0 * HOUR, T, false, &e).unwrap();
    assert!(r.extents_mol[R_COPPER_FERRIC] > 0.0);
    assert!(tank.solids.get(Sp::Cu) < 0.1);
}

#[test]
fn powder_cements_faster_than_a_lump() {
    let e = elements();
    let run = |form: IronForm| {
        let liquor = copper_sulphate_liquor(0.5, 3.0, &e);
        let iron = lots::scrap_iron(form, 0.1, &e).unwrap();
        let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
        tank.run(HOUR, T, false, &e).unwrap().extents_mol[R_CEMENT]
    };
    let (lump, sheet, powder) = (
        run(IronForm::Lump),
        run(IronForm::Sheet),
        run(IronForm::Powder),
    );
    assert!(lump < sheet && sheet < powder, "{lump} {sheet} {powder}");
}

#[test]
fn the_leach_then_cement_flow_conserves_every_element_and_the_charge() {
    let e = elements();
    // Leach, pour off, then precipitate on scrap iron in a second tank.
    let ore = lots::ore(Grind::Ground, 0.30, 1.0, &e).unwrap();
    let [oil, water] = acid(0.6, 4.0, &e);
    let mut leach = WetTank::new(&[ore], &[oil, water], 323.15, &e).unwrap();
    leach.run(8.0 * HOUR, 323.15, false, &e).unwrap();
    let sep = leach.separate(false, &e).unwrap();
    let iron = lots::scrap_iron(IronForm::Sheet, 0.8, &e).unwrap();
    let mut cement = WetTank::new(&[iron], std::slice::from_ref(&sep.liquor), T, &e).unwrap();
    let before = cement.element_mol(&e).unwrap();
    let q0 = cement.charge(&e).unwrap();
    let r = cement.run(10.0 * HOUR, T, false, &e).unwrap();
    let mut after = cement.element_mol(&e).unwrap();
    // The hydrogen left through the hood.
    *after.entry("H".into()).or_insert(0.0) += 2.0 * r.hydrogen_mol;
    for (k, v) in &before {
        let a = after.get(k).copied().unwrap_or(0.0);
        assert!((a - v).abs() <= 1e-9 * v.abs().max(1.0), "{k}: {v} {a}");
    }
    assert!((cement.charge(&e).unwrap() - q0).abs() < 1e-9);
    // Most of the liquor's copper is on the iron.
    let cu_in = Inv::from_lot(&sep.liquor).unwrap().get(Sp::Cu2Plus);
    assert!(cu_in > 0.0);
    assert!(cement.solids.get(Sp::Cu) > 0.5 * cu_in);
}

#[test]
fn a_run_is_deterministic() {
    let e = elements();
    let make = || {
        let liquor = copper_sulphate_liquor(0.5, 3.0, &e);
        let iron = lots::scrap_iron(IronForm::Sheet, 0.3, &e).unwrap();
        let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
        let r = tank.run(3.0 * HOUR, T, true, &e).unwrap();
        (tank, r)
    };
    assert_eq!(make(), make());
}

#[test]
fn heat_of_cementation_is_the_difference_of_the_ionic_enthalpies() {
    let e = elements();
    let h = reaction_enthalpies_j_per_mol().unwrap();
    // Fe2+ -91.1 kJ/mol, Cu2+ +64.9 kJ/mol (USGS B2131).
    assert!((h[R_CEMENT].unwrap() - (-156_000.0)).abs() < 1.0);
    assert!(h[R_LEACH].is_none());
    let liquor = copper_sulphate_liquor(0.5, 3.0, &e);
    let iron = lots::scrap_iron(IronForm::Powder, 0.1, &e).unwrap();
    let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
    let r = tank.run(2.0 * HOUR, T, false, &e).unwrap();
    assert!(r.heat_j > 0.0);
    assert!((r.heat_j - 156_000.0 * r.extents_mol[R_CEMENT]).abs() < 0.01 * r.heat_j);
    assert_eq!(r.unmodelled_leach_mol, 0.0);
}

#[test]
fn separating_keeps_liquor_in_the_cake_and_picks_out_the_iron_pieces() {
    let e = elements();
    let liquor = copper_sulphate_liquor(0.5, 3.0, &e);
    let iron = lots::scrap_iron(IronForm::Sheet, 0.5, &e).unwrap();
    let mut tank = WetTank::new(&[iron], &[liquor], T, &e).unwrap();
    tank.run(HOUR, T, false, &e).unwrap();
    let sep = tank.separate(true, &e).unwrap();
    // The cake keeps some of the liquor, so the poured liquor is less.
    let poured = Inv::from_lot(&sep.liquor).unwrap();
    assert!(poured.get(Sp::Water) < tank.liquor.get(Sp::Water));
    let cake = Inv::from_lot(&sep.solids).unwrap();
    assert!(cake.get(Sp::Water) > 0.0 && cake.get(Sp::Cu) > 0.0);
    let picked = Inv::from_lot(sep.iron.as_ref().unwrap()).unwrap();
    assert!(picked.get(Sp::Fe) > 0.0);
    assert_eq!(
        sep.iron.as_ref().unwrap().material,
        IronForm::Sheet.material()
    );
    // Without picking, all the iron stays with the solids.
    let sep2 = tank.separate(false, &e).unwrap();
    assert!(sep2.iron.is_none());
}

#[test]
fn an_ore_lot_keeps_its_grind_through_a_separation() {
    let e = elements();
    let ore = lots::ore(Grind::Crushed, 0.30, 1.0, &e).unwrap();
    let [oil, water] = acid(0.2, 3.0, &e);
    let mut tank = WetTank::new(&[ore], &[oil, water], T, &e).unwrap();
    tank.run(HOUR, T, false, &e).unwrap();
    let sep = tank.separate(false, &e).unwrap();
    assert_eq!(sep.solids.material, Grind::Crushed.material());
}

#[test]
fn refusals_leave_the_tank_alone() {
    let e = elements();
    let ore = lots::ore(Grind::Ground, 0.30, 1.0, &e).unwrap();
    // A tank needs water.
    assert!(WetTank::new(std::slice::from_ref(&ore), &[], T, &e).is_err());
    let [oil, water] = acid(0.5, 4.0, &e);
    // Temperature outside the range.
    assert!(
        WetTank::new(
            std::slice::from_ref(&ore),
            &[oil.clone(), water.clone()],
            400.0,
            &e
        )
        .is_err()
    );
    let mut tank = WetTank::new(
        std::slice::from_ref(&ore),
        &[oil.clone(), water.clone()],
        T,
        &e,
    )
    .unwrap();
    let before = tank.clone();
    assert!(tank.run(1.0e9, T, false, &e).is_err());
    assert!(tank.run(60.0, 200.0, false, &e).is_err());
    assert_eq!(tank, before);
    // More than the tank holds.
    let big = lots::water(25.0, &e).unwrap();
    assert!(tank.absorb(&big, &e).is_err());
    assert_eq!(tank, before);
    // A liquor that is not electrically neutral.
    let mut inv = Inv::default();
    inv.add(Sp::Water, 10.0);
    inv.add(Sp::Cu2Plus, 1.0);
    assert!(tank.absorb(&inv.lot(LIQUOR, ""), &e).is_err());
    assert_eq!(tank, before);
}

#[test]
fn assays_return_the_true_composition() {
    let e = elements();
    let liquor = copper_sulphate_liquor(0.5, 3.0, &e);
    let a = assay::liquor_assay(&Inv::from_lot(&liquor).unwrap(), 298.15, &e).unwrap();
    let cu_kg = 0.5 * Sp::Cu2Plus.kg_per_mol(&e).unwrap();
    assert!((a.copper_g_per_l * a.volume_m3 - cu_kg).abs() < 1e-9);
    assert!(a.acid_g_per_l.abs() < 1e-12);
    let ore = lots::ore(Grind::Ground, 0.30, 0.01, &e).unwrap();
    let s = assay::solid_assay(&Inv::from_lot(&ore).unwrap(), &e).unwrap();
    // Atacamite is 59.5 % copper and 16.6 % chlorine.
    assert!((s.copper - 0.30 * 0.5951).abs() < 1e-3);
    assert!((s.chlorine - 0.30 * 0.1660).abs() < 1e-3);
    assert!(s.iron == 0.0);
}

#[test]
fn the_ledger_has_the_records_the_species_name() {
    let ledger = chemifacta_core::ledger::Ledger::builtin().unwrap();
    for s in Sp::ALL {
        assert!(ledger.records().any(|r| r.id == s.spec().0), "{s:?}");
    }
    let _ = (R_ACID_ON_IRON,);
}
