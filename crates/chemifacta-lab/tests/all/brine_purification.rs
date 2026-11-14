use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_lab::*;
fn lab(scale: f64) -> Lab {
    let mut b = Bench::default();
    for id in ["raw", "lime", "soda", "water", "mud"] {
        let mut v = Vessel::empty(VesselSpec::beaker(1.0));
        v.spec.maximum_temperature_k = 500.0;
        v.bath_k = Some(298.15);
        let rows = match id {
            "raw" => vec![
                ("H2O", Phase::Liquid, 1.0 / 0.018015),
                ("Na+", Phase::Aqueous, 1.0),
                ("Cl-", Phase::Aqueous, 1.12),
                ("Mg^2+", Phase::Aqueous, 0.05),
                ("Ca^2+", Phase::Aqueous, 0.01),
            ],
            "lime" => vec![("Ca(OH)2", Phase::Solid, 1.0)],
            "soda" => vec![("Na2CO3", Phase::Solid, 1.0)],
            "water" => vec![("H2O", Phase::Liquid, 2.0 / 0.018015)],
            _ => vec![],
        };
        v.inventory = rows
            .into_iter()
            .map(|(formula, phase, mol)| ChemicalAmount {
                formula: formula.into(),
                phase,
                mol: mol * scale,
            })
            .collect();
        b.vessels.insert(id.into(), v);
    }
    Lab::new_brine_purification(b, 42).unwrap()
}
fn operation() -> Operation {
    Operation::PurifyBrine {
        vessel: "raw".into(),
        lime_stock: "lime".into(),
        soda_stock: "soda".into(),
        water_stock: "water".into(),
        sludge_vessel: "mud".into(),
        settings: PurificationSettings::bundled().unwrap(),
    }
}
#[test]
fn finite_lab_and_pilot_share_core_conserve_heat_and_replay() {
    for scale in [1.0, 10.0] {
        let mut l = lab(scale);
        let r = l.execute(operation()).unwrap();
        assert!(r.heat.residual_j.abs() < 1e-6);
        assert!(r.warnings.iter().any(|w| matches!(
            w,
            Warning::EquilibriumEvaluation(e)
                if e.ionic_strength_limit_mol_per_kg
                    == chemifacta_core::pitzer::MAX_IONIC_STRENGTH_MOL_KG
                    && e.temperature_range_k == [298.15, 298.15]
        )));
        assert!(
            l.state().vessels["mud"]
                .inventory
                .iter()
                .any(|a| a.phase == Phase::Solid)
        );
        let record = l.record();
        let replay = Lab::replay(&record).unwrap();
        assert_eq!(replay.state(), l.state());
    }
}
#[test]
fn insufficient_stock_rolls_back_all_material_time_and_history() {
    let mut l = lab(1.0);
    let mut op = operation();
    if let Operation::PurifyBrine { settings, .. } = &mut op {
        settings.lime_stoichiometric_ratio = 10.0;
        settings.soda_stoichiometric_ratio = 10.0;
    }
    let before = l.record();
    assert!(l.execute(op).is_err());
    assert_eq!(l.record(), before);
}
#[test]
fn laboratory_inventory_matches_the_shared_core_and_bypass_is_inert() {
    use chemifacta_core::{
        brine_data::BrineDatabase,
        brine_purification::{self as p, PurificationMethod},
        element::ElementTable,
        mixture::Mixture,
        pitzer::PitzerDatabase,
        species::{Phase as P, Species},
        units::AmountOfSubstance,
    };
    let e = ElementTable::builtin().unwrap();
    let mut raw = Mixture::new();
    let mut l = lab(1.0);
    let phase = |p| match p {
        Phase::Solid => P::Solid,
        Phase::Liquid => P::Liquid,
        Phase::Gas => P::Gas,
        Phase::Aqueous => P::Aqueous,
    };
    for a in &l.state().vessels["raw"].inventory {
        raw.set_amount(
            Species::parse(&a.formula, phase(a.phase), &e).unwrap(),
            AmountOfSubstance(a.mol),
        )
        .unwrap();
    }
    let s = PurificationSettings::bundled().unwrap();
    let expected = p::purify(
        &raw,
        s.charge_for(&raw, &e).unwrap(),
        &s,
        &BrineDatabase::purification().unwrap(),
        &PitzerDatabase::builtin().unwrap(),
        &e,
    )
    .unwrap();
    l.execute(operation()).unwrap();
    for (id, m) in [("raw", expected.clarified), ("mud", expected.sludge)] {
        let expected = p::component_inventory(&m, &e).unwrap();
        let mut actual = Mixture::new();
        for a in &l.state().vessels[id].inventory {
            actual
                .set_amount(
                    Species::parse(&a.formula, phase(a.phase), &e).unwrap(),
                    AmountOfSubstance(a.mol),
                )
                .unwrap();
        }
        assert_eq!(actual, expected);
    }
    let mut l = lab(1.0);
    let before = l.state().vessels.clone();
    let mut op = operation();
    if let Operation::PurifyBrine { settings, .. } = &mut op {
        settings.method = PurificationMethod::Bypass;
    }
    let r = l.execute(op).unwrap();
    assert!(r.heat.residual_j.abs() < 1e-6);
    for id in ["raw", "lime", "soda", "water", "mud"] {
        assert_eq!(before[id].inventory, l.state().vessels[id].inventory);
    }
}
