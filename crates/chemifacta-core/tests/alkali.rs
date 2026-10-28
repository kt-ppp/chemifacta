use chemifacta_core::{
    alkali::AqueousElectrolyte,
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};

#[test]
fn aqueous_formula_units_map_to_existing_ions_without_losing_atoms_or_charge() {
    let elements = ElementTable::builtin().unwrap();
    for feed in [
        AqueousElectrolyte::HydrogenChloride,
        AqueousElectrolyte::CalciumChloride,
        AqueousElectrolyte::AmmoniumChloride,
        AqueousElectrolyte::SulfuricAcid,
    ] {
        let mut formula_units = Mixture::new();
        formula_units
            .set_amount(
                Species::parse(feed.formula(), Phase::Aqueous, &elements).unwrap(),
                AmountOfSubstance(0.125),
            )
            .unwrap();
        let ions = feed
            .components(AmountOfSubstance(0.125), &elements)
            .unwrap();
        assert_eq!(
            ions.element_amounts().unwrap(),
            formula_units.element_amounts().unwrap()
        );
        assert_eq!(ions.total_charge().unwrap().0, 0.0);
        assert!(
            (ions.total_mass(&elements).unwrap().0
                - formula_units.total_mass(&elements).unwrap().0)
                .abs()
                < 1e-15
        );
        assert!(
            ions.amounts()
                .keys()
                .all(|s| s.phase() == Phase::Aqueous && s.formula().charge_number() != 0)
        );
    }
}

#[test]
fn feed_conversion_validates_amounts_and_does_not_supply_solvent() {
    let elements = ElementTable::builtin().unwrap();
    let feed = AqueousElectrolyte::CalciumChloride;
    for n in [-1.0, f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(feed.components(AmountOfSubstance(n), &elements).is_err());
    }
    assert!(
        feed.components(AmountOfSubstance(0.0), &elements)
            .unwrap()
            .amounts()
            .is_empty()
    );
    let ions = feed.components(AmountOfSubstance(1.0), &elements).unwrap();
    assert_eq!(
        ions.amount(&Species::parse("H2O", Phase::Liquid, &elements).unwrap())
            .0,
        0.0
    );
    assert_eq!(
        ions.amount(&Species::parse("Cl-", Phase::Aqueous, &elements).unwrap())
            .0,
        2.0
    );
}

#[test]
fn total_electrolyte_and_ionic_reference_rounding_offsets_are_explicit() {
    let elements = ElementTable::builtin().unwrap();
    let db = chemifacta_core::high_temperature::HighTemperatureDatabase::builtin().unwrap();
    // NBS independently rounded total-electrolyte and individual-ion rows.
    // Signed differences are ionic sum minus total formula-unit reference.
    for (feed, h_offset, s_offset) in [
        (AqueousElectrolyte::HydrogenChloride, 0.0, 0.0),
        (AqueousElectrolyte::CalciumChloride, -18.0, 0.1),
        (AqueousElectrolyte::AmmoniumChloride, -9.0, 0.0),
        (AqueousElectrolyte::SulfuricAcid, 0.0, 0.0),
    ] {
        let entry = db.by_id(&format!("{}(aq)", feed.formula())).unwrap();
        let formula = db
            .state(
                &entry.reference.species,
                chemifacta_core::units::Temperature(298.15),
            )
            .unwrap();
        let ions = feed.components(AmountOfSubstance(1.0), &elements).unwrap();
        let (mut h, mut s) = (0.0, 0.0);
        for (species, n) in ions.amounts() {
            let x = db
                .state(species, chemifacta_core::units::Temperature(298.15))
                .unwrap();
            h += n.0 * x.h_j_per_mol;
            s += n.0 * x.s_j_per_mol_k;
        }
        assert!((h - formula.h_j_per_mol - h_offset).abs() < 1e-8);
        assert!((s - formula.s_j_per_mol_k - s_offset).abs() < 1e-10);
    }
}
