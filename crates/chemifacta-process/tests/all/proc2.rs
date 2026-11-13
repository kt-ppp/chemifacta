//! PROC2 (docs/process/PROC2.md): metered limestone with an unburnt core,
//! the wet bicarbonate cake, back-pressure engines and the works' other
//! machines in the engine house of the ammonia route.
use chemifacta_core::{
    ammonia_recovery::{AbsorberConditions, ContactorDesign, RecoveryConditions},
    species::Phase,
    units::Temperature,
};
use chemifacta_process::{
    ProcessModel, SteadyState, Unit,
    chemical_unit::ChemicalUnit,
    soda::{
        FuelData, FuelModel, METRIC_HORSEPOWER_HOUR_J, SODA_MOLAR_MASS_KG, SodaMetrics, SodaRoute,
        SodaSettings,
    },
};

/// Schreib 1906 p.269: good coal of 7,500 kcal/kg, MJ/kg.
const SCHREIB_COAL: f64 = 7.5 * 4.1868;

fn model() -> ProcessModel {
    ProcessModel::soda().unwrap()
}
/// R2's best conditions at factor 1 (BAL6, PROC1 1 and the example).
fn r2_best() -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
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
fn solve(settings: SodaSettings) -> (Vec<String>, SteadyState, SodaMetrics) {
    let (g, s, k) = settings.solve(&model(), SodaRoute::Solvay).unwrap();
    assert!(s.balance.closes(1e-8, 1e-8));
    (g.nodes.into_iter().map(|n| n.id).collect(), s, k)
}
fn with(conditions: Option<RecoveryConditions>, revision: u8) -> SodaSettings {
    SodaSettings {
        ammonia_recovery_conditions: conditions,
        fuel_model_revision: revision,
        ..SodaSettings::default()
    }
}
fn amount(s: &SteadyState, stream: &str, f: &str, p: Phase) -> f64 {
    let m = model();
    s.streams[stream].rates.amount(&m.species(f, p).unwrap()).0
}

#[test]
fn new_trains_use_proc2_and_the_revision_is_validated() {
    assert_eq!(SodaSettings::default().fuel_model(), FuelModel::Proc2);
    assert_eq!(with(None, 0).fuel_model(), FuelModel::Proc1);
    let m = model();
    for bad in [
        with(None, 1),
        with(None, 4),
        SodaSettings {
            leblanc_furnace_efficiency: 0.45,
            solvay_furnace_efficiency: 0.65,
            ..SodaSettings::default()
        },
    ] {
        assert!(bad.solve(&m, SodaRoute::Solvay).is_err());
    }
    assert!((m.molar_mass("Na2CO3").unwrap() - SODA_MOLAR_MASS_KG).abs() < 1e-6);
}

#[test]
fn same_nodes_and_boundary_ports_as_proc1() {
    for conditions in [None, Some(RecoveryConditions::default()), Some(r2_best())] {
        let (nodes2, _, k2) = solve(with(conditions, 2));
        let (nodes1, _, k1) = solve(with(conditions, 0));
        assert_eq!(nodes1, nodes2);
        let ports = |k: &SodaMetrics| {
            k.location_loads
                .iter()
                .map(|l| (l.port.clone(), l.incoming))
                .collect::<Vec<_>>()
        };
        assert_eq!(ports(&k1), ports(&k2));
        // The product rate is not changed by the fuel rules.
        assert!((k1.product_kg_s - k2.product_kg_s).abs() < 1e-12 * k1.product_kg_s);
    }
}

#[test]
fn limestone_is_metered_from_the_lime_and_co2_demand() {
    let fuel = FuelData::builtin().unwrap();
    let x = fuel.proc2.lime_kiln_decomposed_fraction;
    for (ratio, lime_governs) in [(1.1, true), (0.5, false)] {
        let conditions = RecoveryConditions {
            lime_stoichiometric_ratio: ratio,
            ..r2_best()
        };
        let (_, s, k) = solve(with(Some(conditions), 2));
        let caco3 = amount(&s, "limestone", "CaCO3", Phase::Solid);
        let lime = ratio * 0.5 * amount(&s, "mother-liquor", "NH4+", Phase::Aqueous);
        let gas = (5.0 - amount(&s, "calciner-co2", "CO2", Phase::Gas))
            * (1.0 + chemifacta_process::chemical_unit::CO2_METER_MARGIN);
        assert!((caco3 * x - lime.max(gas)).abs() < 1e-9 * caco3);
        assert_eq!(lime > gas, lime_governs);
        // The kiln always covers the towers: no CO2 is ever bought.
        assert!(
            k.raw_materials_kg_per_t["CO2-makeup"].abs() < 1e-9,
            "{ratio} {}",
            k.raw_materials_kg_per_t["CO2-makeup"]
        );
        // The unburnt core leaves with the still's mud.
        let unburnt = amount(&s, "cacl2-effluent", "CaCO3", Phase::Solid);
        let dissolved_carbon = amount(&s, "mother-liquor", "CO2", Phase::Aqueous)
            + amount(&s, "mother-liquor", "HCO3-", Phase::Aqueous)
            + amount(&s, "mother-liquor", "CO3^2-", Phase::Aqueous);
        assert!((unburnt - caco3 * (1.0 - x) - dissolved_carbon).abs() < 1e-9 * caco3);
    }
    // R2's best: the still's lime governs, 1.1 x NH4+/2 / 0.965.
    let (_, _, before) = solve(with(Some(r2_best()), 0));
    let (_, _, after) = solve(with(Some(r2_best()), 2));
    assert!(after.raw_materials_kg_per_t["CaCO3"] < before.raw_materials_kg_per_t["CaCO3"]);
}

#[test]
fn wet_cake_and_calciner_efficiency_follow_from_schreib() {
    let m = model();
    let fuel = FuelData::builtin().unwrap();
    let (_, s, k) = solve(with(Some(r2_best()), 2));
    // Cake: 53 kg water per 159 kg NaHCO3 (Schreib pp.268-269).
    let nahco3 =
        amount(&s, "bicarbonate-cake", "NaHCO3", Phase::Solid) * m.molar_mass("NaHCO3").unwrap();
    let water = amount(&s, "bicarbonate-cake", "H2O", Phase::Liquid) * m.molar_mass("H2O").unwrap();
    assert!((water / nahco3 - fuel.proc2.bicarbonate_cake_water_kg_per_kg).abs() < 1e-12);
    assert!((53.0 / 159.0 - fuel.proc2.bicarbonate_cake_water_kg_per_kg).abs() < 1e-4);
    // Efficiency = model duty / 19 kg good coal per 100 kg soda (p.269).
    let burn = s.units["bicarbonate-kiln"].combustion.as_ref().unwrap();
    let duty_gj_t =
        burn.lower_heating_power.0 * fuel.proc2.bicarbonate_kiln_efficiency / k.product_kg_s / 1e6;
    let derived = duty_gj_t / (190.0 * SCHREIB_COAL / 1000.0);
    assert!(
        (derived - fuel.proc2.bicarbonate_kiln_efficiency).abs() < 1e-4,
        "{derived}"
    );
    // The range 18-20 kg.
    let range = [200.0, 180.0].map(|kg| duty_gj_t / (kg * SCHREIB_COAL / 1000.0));
    assert!(range[0] < derived && derived < range[1], "{range:?}");
}

#[test]
fn engine_house_drives_every_machine_with_back_pressure_engines() {
    let m = model();
    let fuel = FuelData::builtin().unwrap();
    let settings = with(Some(r2_best()), 2);
    let graph = settings.flowsheet(&m, SodaRoute::Solvay).unwrap();
    let (_, s, k) = solve(settings);
    let node = graph
        .nodes
        .iter()
        .find(|n| n.id == "ammonia-stripper")
        .unwrap();
    let Unit::Chemical(
        unit @ ChemicalUnit::EngineHouse {
            engine, auxiliary, ..
        },
    ) = &node.unit
    else {
        panic!("engine house")
    };
    let inputs: Vec<_> = node.inputs.iter().map(|i| s.streams[i].clone()).collect();
    let work = unit.indicated_work_w(&m, &inputs).unwrap();
    // 25 kg of steam per metric horse-power hour (Schreib p.330).
    assert!((engine.steam_kg_per_indicated_j * METRIC_HORSEPOWER_HOUR_J - 25.0).abs() < 1e-9);
    // 120 horse-power hours per t soda of the other machines (pp.358-360).
    let aux = auxiliary.unwrap().indicated_j_per_mol_co2
        * amount(&s, "calciner-co2-metered", "CO2", Phase::Gas);
    let per_t = |w: f64| w / k.product_kg_s * 1000.0 / METRIC_HORSEPOWER_HOUR_J;
    assert!((per_t(aux) - 120.0).abs() < 1e-6, "{}", per_t(aux));
    // The rest is the PROC1 physics of the compressors and the liquor pump.
    let mut without = unit.clone();
    if let ChemicalUnit::EngineHouse { auxiliary, .. } = &mut without {
        *auxiliary = None;
    }
    let base = without.indicated_work_w(&m, &inputs).unwrap();
    assert!((work - base - aux).abs() < 1e-9 * work);
    // The boiler raises the engines' steam (298.15 K water to 373.15 K
    // steam); it exceeds the still's heat, so the exhaust covers the still.
    let db = m.thermochemistry.as_ref().unwrap();
    let h = |p| {
        db.state(
            &m.species("H2O", p).unwrap(),
            Temperature(if p == Phase::Gas { 373.15 } else { 298.15 }),
        )
        .unwrap()
        .h_j_per_mol
    };
    let steam_h = (h(Phase::Gas) - h(Phase::Liquid)) / m.molar_mass("H2O").unwrap();
    let engine_heat = work * engine.steam_kg_per_indicated_j * steam_h;
    let burn = s.units["ammonia-stripper"].combustion.as_ref().unwrap();
    let boiler = burn.lower_heating_power.0 * fuel.ammonia.boiler_efficiency;
    assert!(
        (boiler / engine_heat - 1.0).abs() < 1e-9,
        "{}",
        boiler / engine_heat
    );
}

#[test]
fn per_t_rules_are_the_same_at_every_scale() {
    let reference = solve(with(Some(r2_best()), 2)).2;
    for scale in [0.001, 100.0] {
        let k = solve(SodaSettings {
            flow_scale: scale,
            ..with(Some(r2_best()), 2)
        })
        .2;
        for key in ["CaCO3", "fuel-carbon", "water"] {
            let (a, b) = (
                reference.raw_materials_kg_per_t[key],
                k.raw_materials_kg_per_t[key],
            );
            assert!((a - b).abs() <= 1e-6 * a, "{key} {a} {b}");
        }
    }
}
