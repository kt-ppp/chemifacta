//! PROC3 (docs/core/PROC3.md): the ammonia still's lime first precipitates
//! the mother liquor's carbonate as calcite, then frees the ammonium.
use chemifacta_core::{
    ammonia_recovery::{
        AbsorberConditions, AmmoniaRecoveryModel, ContactorDesign, LimeChemistry,
        RecoveryConditions, lime_stoichiometric_mol,
    },
    species::Phase,
    units::AmountOfSubstance,
};
use chemifacta_process::{
    ProcessModel, SteadyState,
    soda::{FuelData, FuelModel, SodaMetrics, SodaRoute, SodaSettings},
};

fn model() -> ProcessModel {
    ProcessModel::soda().unwrap()
}
fn r2_best() -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        contactor: packed,
        lime_stoichiometric_ratio: 1.1,
        temperature_k: 373.15,
        stages: 0,
        stage_efficiency: 0.65,
        steam_ratio_kg_per_kg_water: 0.3,
        contact_time_s: 1800.0,
        absorber: AbsorberConditions {
            contactor: packed,
            stages: 0,
            ..AbsorberConditions::default()
        },
        preheater_stages: 0,
    }
}
fn ratio(ratio: f64) -> RecoveryConditions {
    RecoveryConditions {
        lime_stoichiometric_ratio: ratio,
        ..r2_best()
    }
}
fn with(conditions: Option<RecoveryConditions>, revision: u8) -> SodaSettings {
    SodaSettings {
        ammonia_recovery_conditions: conditions,
        fuel_model_revision: revision,
        ..SodaSettings::default()
    }
}
fn solve(settings: SodaSettings) -> (Vec<String>, SteadyState, SodaMetrics) {
    let (g, s, k) = settings.solve(&model(), SodaRoute::Solvay).unwrap();
    assert!(s.balance.closes(1e-8, 1e-8));
    (g.nodes.into_iter().map(|n| n.id).collect(), s, k)
}
fn amount(s: &SteadyState, stream: &str, f: &str, p: Phase) -> f64 {
    s.streams[stream]
        .rates
        .amount(&model().species(f, p).unwrap())
        .0
}
/// Dissolved carbon of a stream, mol/s.
fn carbon(s: &SteadyState, stream: &str) -> f64 {
    [
        ("CO2", Phase::Aqueous),
        ("HCO3-", Phase::Aqueous),
        ("CO3^2-", Phase::Aqueous),
    ]
    .into_iter()
    .map(|(f, p)| amount(s, stream, f, p))
    .sum()
}

#[test]
fn new_trains_use_proc3_and_old_saves_keep_the_legacy_lime_rule() {
    let new = SodaSettings::default();
    assert_eq!(new.fuel_model_revision, 3);
    assert_eq!(new.lime_chemistry(), LimeChemistry::CarbonateFirst);
    // PROC3 keeps PROC2's fuel model.
    assert_eq!(new.fuel_model(), FuelModel::Proc2);
    for revision in [0, 2] {
        assert_eq!(with(None, revision).lime_chemistry(), LimeChemistry::Legacy);
    }
    assert_eq!(with(None, 2).fuel_model(), FuelModel::Proc2);
    // Revision 3 needs the PROC1/PROC2 efficiency fields at 0.
    let bad = SodaSettings {
        leblanc_furnace_efficiency: 0.45,
        solvay_furnace_efficiency: 0.65,
        ..SodaSettings::default()
    };
    assert!(bad.solve(&model(), SodaRoute::Solvay).is_err());
}

#[test]
fn same_nodes_ports_and_product_as_proc2() {
    // R3c.1: up to ratio 1.0 the meter's CO2 shortfall wins in both
    // revisions, so the metered limestone is the same.
    for conditions in [None, Some(RecoveryConditions::default()), Some(ratio(1.0))] {
        let (n2, s2, k2) = solve(with(conditions, 2));
        let (n3, s3, k3) = solve(with(conditions, 3));
        assert_eq!(n2, n3);
        let ports = |k: &SodaMetrics| {
            k.location_loads
                .iter()
                .map(|l| (l.port.clone(), l.incoming))
                .collect::<Vec<_>>()
        };
        assert_eq!(ports(&k2), ports(&k3));
        assert!((k2.product_kg_s - k3.product_kg_s).abs() < 1e-12);
        // The liquor and the metered limestone do not change: only the
        // still's own lime chemistry does.
        for stream in ["mother-liquor", "limestone"] {
            assert_eq!(s2.streams[stream], s3.streams[stream], "{stream}");
        }
        // The liquor's carbonate leaves as calcite, not dissolved beside Ca2+.
        assert!(carbon(&s2, "mother-liquor") > 0.4);
        assert!(carbon(&s2, "cacl2-effluent") > 0.4);
        assert_eq!(carbon(&s3, "cacl2-effluent"), 0.0);
        let calcite = |s: &SteadyState| amount(s, "cacl2-effluent", "CaCO3", Phase::Solid);
        assert!(
            (calcite(&s3) - calcite(&s2) - carbon(&s2, "mother-liquor")).abs() < 1e-9,
            "{conditions:?}"
        );
    }
    // R3c.1: at ratio 1.1 the PROC3 meter's lime term (1.1 x the liquor's
    // stoichiometric lime) wins; the legacy rule meters over NH4+/2.
    let x = FuelData::builtin()
        .unwrap()
        .proc2
        .lime_kiln_decomposed_fraction;
    let (n2, s2, k2) = solve(with(Some(r2_best()), 2));
    let (n3, s3, k3) = solve(with(Some(r2_best()), 3));
    assert_eq!(n2, n3);
    assert!((k2.product_kg_s - k3.product_kg_s).abs() < 1e-12);
    assert_eq!(s2.streams["mother-liquor"], s3.streams["mother-liquor"]);
    let liquor = &s3.streams["mother-liquor"].rates;
    let stoichiometric = lime_stoichiometric_mol(liquor, &model().elements).unwrap();
    let limestone = |s: &SteadyState| amount(s, "limestone", "CaCO3", Phase::Solid);
    assert!((limestone(&s3) * x - 1.1 * stoichiometric).abs() < 1e-12 * stoichiometric);
    assert!(limestone(&s3) > limestone(&s2) * 1.05);
}

#[test]
fn metered_lime_is_exactly_the_need_up_to_ratio_1() {
    // The towers absorb all CO2, so the CO2 shortfall the limestone meter
    // covers is NaHCO3/2 + the liquor's carbon: exactly the lime the
    // carbonate-first still needs to free every NH4+ (Ca and C close).
    // R3c.1: that need is the stoichiometric lime the ratio is over, so up to
    // ratio 1.0 the meter charges exactly the need (PROC3's threshold 1.089
    // was the need over NH4+/2).
    let x = FuelData::builtin()
        .unwrap()
        .proc2
        .lime_kiln_decomposed_fraction;
    let mut at_1 = 0.0;
    for r in [0.5, 1.0] {
        let (_, s, k) = solve(with(Some(ratio(r)), 3));
        let nh4 = amount(&s, "mother-liquor", "NH4+", Phase::Aqueous);
        let need = 0.5
            * (nh4
                + amount(&s, "mother-liquor", "HCO3-", Phase::Aqueous)
                + 2.0 * amount(&s, "mother-liquor", "CO2", Phase::Aqueous));
        let lime = amount(&s, "limestone", "CaCO3", Phase::Solid) * x;
        assert!(
            lime >= need && lime - need < 1e-5 * need,
            "{r} {lime} {need}"
        );
        // No NH4+ stays fixed; the effluent keeps only unstripped NH3(aq).
        assert!(amount(&s, "cacl2-effluent", "NH4+", Phase::Aqueous) < 1e-9 * nh4);
        assert!(k.ammonia_recovery_fraction.unwrap() > 0.94, "{r}");
        assert!(k.raw_materials_kg_per_t["CO2-makeup"].abs() < 1e-9);
        assert!(
            (need
                - lime_stoichiometric_mol(&s.streams["mother-liquor"].rates, &model().elements)
                    .unwrap())
            .abs()
                < 1e-6 * need
        );
        at_1 = k.ammonia_recovery_fraction.unwrap();
    }
    // Above 1.0 the lime term wins: ratio x the need, 5 or 10 % surplus that
    // frees nothing more (the recovery moves only by the lime milk's water).
    for r in [1.05, 1.1] {
        let (_, s, k) = solve(with(Some(ratio(r)), 3));
        let need =
            lime_stoichiometric_mol(&s.streams["mother-liquor"].rates, &model().elements).unwrap();
        let lime = amount(&s, "limestone", "CaCO3", Phase::Solid) * x;
        assert!((lime - r * need).abs() < 1e-12 * need, "{r} {lime} {need}");
        assert!(
            (k.ammonia_recovery_fraction.unwrap() - at_1).abs() < 1e-4,
            "{r}"
        );
    }
}

#[test]
fn an_unmetered_still_loses_ammonium_when_lime_is_short_of_the_carbonate() {
    // The factory liquor charged with exactly ratio x NH4+/2 of lime.
    let (_, s, _) = solve(with(Some(r2_best()), 3));
    let m = model();
    let mut feed = s.streams["mother-liquor"].rates.clone();
    let nh4 = feed.amount(&m.species("NH4+", Phase::Aqueous).unwrap()).0;
    let need_ratio = 1.0
        + (amount(&s, "mother-liquor", "HCO3-", Phase::Aqueous)
            + 2.0 * amount(&s, "mother-liquor", "CO2", Phase::Aqueous))
            / nh4;
    assert!((need_ratio - 1.089).abs() < 0.001, "{need_ratio}");
    let core = AmmoniaRecoveryModel::builtin().unwrap();
    let legacy = core.clone().with_lime_chemistry(LimeChemistry::Legacy);
    let mut recovery = |r: f64, model: &AmmoniaRecoveryModel| {
        feed.set_amount(
            m.species("Ca(OH)2", Phase::Solid).unwrap(),
            AmountOfSubstance(r * 0.5 * nh4),
        )
        .unwrap();
        model.recover(&feed, &ratio(r)).unwrap().recovery_fraction
    };
    let full = recovery(need_ratio, &core);
    let at_1 = recovery(1.0, &core);
    // About 9 % of the NH4+ stays fixed at ratio 1.
    assert!(at_1 < 0.92 * full && at_1 > 0.9 * full, "{at_1} {full}");
    assert!(recovery(1.05, &core) > at_1);
    // Beyond the need, more lime changes nothing.
    assert!((recovery(1.35, &core) - full).abs() < 1e-6);
    // The legacy rule credited the lime to every NH4+ (no carbonate).
    assert!((recovery(1.0, &legacy) - full).abs() < 1e-3);
}

#[test]
fn r2_best_recovery_moves_only_by_the_water_of_neutralisation() {
    // Neutralising the carbonate releases water (HCO3- + OH- -> CO3 + H2O,
    // CO2 + Ca(OH)2 -> CaCO3 + H2O): the still liquor is ~0.8 % more dilute.
    // R3c.1: at ratio 1.0, where both revisions meter the same limestone.
    let (_, s2, k2) = solve(with(Some(ratio(1.0)), 2));
    let (_, s3, k3) = solve(with(Some(ratio(1.0)), 3));
    let (a, b) = (
        k2.ammonia_recovery_fraction.unwrap(),
        k3.ammonia_recovery_fraction.unwrap(),
    );
    assert!(b < a && a - b < 1e-3, "{a} {b}");
    let water = |s: &SteadyState| amount(s, "cacl2-effluent", "H2O", Phase::Liquid);
    let extra = amount(&s2, "mother-liquor", "HCO3-", Phase::Aqueous)
        + amount(&s2, "mother-liquor", "CO2", Phase::Aqueous);
    // Effluent water rises by the neutralisation water, less the change in
    // the steam (proportional to the feed water, unchanged).
    assert!(
        (water(&s3) - water(&s2) - extra).abs() < 0.02 * extra,
        "{} {extra}",
        water(&s3) - water(&s2)
    );
}
