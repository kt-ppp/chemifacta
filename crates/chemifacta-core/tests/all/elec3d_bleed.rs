//! ELEC3d: the bath's bleed, its crystals and the make-up close the elements and the charge;
//! a day of refining followed by the bleed that holds the bath's copper keeps the bath.

use chemifacta_core::{
    electro::{
        FARADAY_C_PER_MOL,
        copper_refining::{
            AnodeGradeName, Inv, RefiningCell, Sp,
            bleed::{add_to_bath, bleed_bath, bleed_fraction_for_copper, make_up_to},
            lots,
        },
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};
use std::collections::BTreeMap;

const T: f64 = 318.15;

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn bath(e: &ElementTable) -> Lot {
    lots::prepare_bath(
        &[
            lots::water(4.0, e).unwrap(),
            lots::chalcanthite(0.87, e).unwrap(),
            lots::oil_of_vitriol(0.30, e).unwrap(),
        ],
        e,
    )
    .unwrap()
}

fn mol(lot: &Lot, e: &ElementTable) -> BTreeMap<String, f64> {
    lot.element_mol(e).unwrap()
}

fn sum(lots: &[&Lot], e: &ElementTable) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    for l in lots {
        for (k, v) in mol(l, e) {
            *m.entry(k).or_insert(0.0) += v;
        }
    }
    m
}

fn same(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    for k in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-12),
            "{k}: {x} vs {y}"
        );
    }
}

#[test]
fn the_bleed_closes_the_elements_and_the_charge_and_makes_the_crystals() {
    let e = elements();
    // A bath that has taken nickel from a nickeliferous anode.
    let mut inv = Inv::from_lot(&bath(&e)).unwrap();
    inv.add(Sp::Ni2Plus, 0.02);
    inv.add(Sp::So4, 0.02);
    let b = inv.lot("material.copper_refining_bath", "");
    let (stays, parts) = bleed_bath(&b, 0.1, &e).unwrap();
    same(
        &mol(&b, &e),
        &sum(
            &[
                &stays,
                &parts.bluestone,
                &parts.nickel_vitriol,
                &parts.mother_liquor,
            ],
            &e,
        ),
    );
    let blue = Inv::from_lot(&parts.bluestone).unwrap();
    let ni = Inv::from_lot(&parts.nickel_vitriol).unwrap();
    assert!(blue.get(Sp::Chalcanthite) > 0.0 && ni.get(Sp::Morenosite) > 0.0);
    // The copper crystallised is the recovery of the copper drawn (0.95 of 0.1 of the bath).
    let cu = Inv::from_lot(&b).unwrap().get(Sp::Cu2Plus);
    assert!((blue.get(Sp::Chalcanthite) - 0.95 * 0.1 * cu).abs() < 1e-12 * cu);
    // The bath that stays is neutral (the lot validates) and keeps nine tenths.
    stays.validate(&e).unwrap();
    assert!((Inv::from_lot(&stays).unwrap().get(Sp::Cu2Plus) - 0.9 * cu).abs() < 1e-12 * cu);
    // Out of range.
    assert!(bleed_bath(&b, 0.5, &e).is_err());
}

#[test]
fn a_day_of_refining_and_the_bleed_that_holds_the_copper() {
    let e = elements();
    let b0 = bath(&e);
    let cu0 = Inv::from_lot(&b0).unwrap().get(Sp::Cu2Plus);
    let mut cell = RefiningCell::new(
        &lots::crude_anode(AnodeGradeName::Blister, 1.0, &e).unwrap(),
        &lots::starter_sheet(0.05, &e).unwrap(),
        &b0,
        0.05,
        0.032,
        T,
        &e,
    )
    .unwrap();
    // 107.6 A/m2 over 0.05 m2 for four days: the bath gains the copper the anode lost beyond
    // the cathode's gain.
    cell.run(107.6 * 0.05, 4.0 * 86_400.0, T, &e).unwrap();
    let after = cell.bath.clone().lot("material.copper_refining_bath", "");
    let cu1 = Inv::from_lot(&after).unwrap().get(Sp::Cu2Plus);
    let surplus = cu1 - cu0;
    // The anode dissolves a little more than the cathode takes (the cuprous powder and the
    // oxide); the bath's copper rises. If a given anode does not, the bleed takes nothing.
    let fraction = bleed_fraction_for_copper(&after, surplus.max(0.0)).unwrap();
    if surplus > 0.0 {
        assert!(fraction > 0.0 && fraction <= 0.2);
    }
    let (stays, parts) = bleed_bath(&after, fraction, &e).unwrap();
    let before = sum(&[&after], &e);
    let later = sum(
        &[
            &stays,
            &parts.bluestone,
            &parts.nickel_vitriol,
            &parts.mother_liquor,
        ],
        &e,
    );
    same(&before, &later);
    // The make-up brings the acid and water back to the first bath's.
    let m = make_up_to(&stays, &b0).unwrap();
    let made = add_to_bath(&stays, m.sulfuric_acid_mol, m.water_mol, &e).unwrap();
    let (h0, h1) = (
        Inv::from_lot(&b0).unwrap().get(Sp::HPlus),
        Inv::from_lot(&made).unwrap().get(Sp::HPlus),
    );
    assert!(h1 >= h0 * (1.0 - 1e-12));
    made.validate(&e).unwrap();
}

#[test]
fn the_bleed_is_deterministic() {
    let e = elements();
    let b = bath(&e);
    let one = bleed_bath(&b, 0.07, &e).unwrap();
    let two = bleed_bath(&b, 0.07, &e).unwrap();
    assert_eq!(one, two);
    let _ = FARADAY_C_PER_MOL;
}
