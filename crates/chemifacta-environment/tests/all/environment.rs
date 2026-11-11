use chemifacta_environment::*;
use chemifacta_process::{
    ProcessModel, SolveOptions,
    salt::SaltSettings,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::{GenerationConfig, Region};
use std::collections::BTreeMap;

fn c(formula: &str, phase: Phase) -> Chemical {
    Chemical::new(formula, phase).unwrap()
}
fn stock(formula: &str, phase: Phase, ug: u128) -> Stock {
    Stock::new([(c(formula, phase), Micrograms(ug))]).unwrap()
}
fn combine(a: Stock, b: Stock) -> Stock {
    Stock::new(
        a.entries()
            .iter()
            .chain(b.entries())
            .map(|(c, m)| (c.clone(), *m)),
    )
    .unwrap()
}
fn forcing(day: u64, emissions: Vec<Emission>) -> DayForcing {
    DayForcing {
        day,
        emissions,
        rain_mm_day: 0.0,
        withdrawals_liters: BTreeMap::new(),
    }
}
fn emit(day: u64, port: &str, release: Release, s: Stock) -> Emission {
    Emission {
        day,
        facility_id: 1,
        port: port.into(),
        position: Point { x_m: 0, z_m: 0 },
        release,
        stock: s,
    }
}
fn reach(id: u32, next: Option<u32>, water: u64, flow: u64) -> WaterNode {
    WaterNode {
        id,
        position: Point {
            x_m: i64::from(id) * 1000,
            z_m: 0,
        },
        downstream: next,
        kind: WaterKind::Reach,
        stock: Stock::water(water),
        annual_input: Stock::water(flow * 365),
    }
}
fn river(flow: u64) -> Environment {
    Environment::new(
        0,
        vec![reach(1, Some(2), 1000, flow), reach(2, None, 1000, 0)],
        vec![LandCell {
            id: 1,
            position: Point { x_m: 1000, z_m: 0 },
            stock: Stock::default(),
        }],
        vec![],
        vec![Intake {
            city_id: 1,
            water_node: 2,
        }],
        AirModel::bundled().unwrap(),
    )
    .unwrap()
}
fn lake(initial: Stock, capacity: u64, rain: u32, evap: u32) -> Environment {
    Environment::new(
        0,
        vec![WaterNode {
            id: 1,
            position: Point { x_m: 0, z_m: 0 },
            downstream: None,
            kind: WaterKind::Lake {
                area_m2: 365,
                annual_rain_mm: rain,
                annual_evaporation_mm: evap,
                capacity_liters: capacity,
            },
            stock: initial,
            annual_input: Stock::default(),
        }],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap()
}
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 1e-8 * a.abs().max(b.abs()).max(1.0),
        "{a} != {b}"
    );
}

#[test]
fn upstream_cacl2_reaches_downstream_city_and_ca_cl_are_stoichiometric() {
    let mut e = river(1000);
    assert_eq!(e.water_indicators(2).unwrap().chloride.value, Some(0.0));
    let r = e
        .advance_day(forcing(
            1,
            vec![emit(
                1,
                "effluent",
                Release::Water(1),
                stock("CaCl2", Phase::Aqueous, 2_000_000_000),
            )],
        ))
        .unwrap();
    let w = &r.city_indicators[0].water;
    assert!(w.chloride.value.unwrap() > 0.0 && w.calcium.value.unwrap() > 0.0);
    close(
        w.chloride.value.unwrap() / w.calcium.value.unwrap(),
        2.0 * 35.45 / 40.078,
    );
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn higher_flow_dilutes_and_stopping_emissions_flushes_river() {
    let mut low = river(1000);
    let mut high = river(10000);
    let pulse = emit(
        1,
        "effluent",
        Release::Water(1),
        stock("CaCl2", Phase::Aqueous, 1_000_000_000),
    );
    low.advance_day(forcing(1, vec![pulse.clone()])).unwrap();
    high.advance_day(forcing(1, vec![pulse])).unwrap();
    let mut prior = low.water_indicators(2).unwrap().chloride.value.unwrap();
    assert!(prior > high.water_indicators(2).unwrap().chloride.value.unwrap());
    // A two-tank pulse can peak one step later. Thereafter the tail decreases.
    low.advance_day(forcing(2, vec![])).unwrap();
    for day in 3..=40 {
        low.advance_day(forcing(day, vec![])).unwrap();
        let now = low.water_indicators(2).unwrap().chloride.value.unwrap();
        assert!(now <= prior);
        prior = now;
    }
    assert!(prior < 1e-5);
    assert!(low.conservation_audit().unwrap().balanced);
}
#[test]
fn lake_water_mixing_evaporation_and_withdrawal_close_independently() {
    let ca = stock("CaCl2", Phase::Aqueous, 100_000_000);
    let mut e = lake(combine(Stock::water(100), ca), 1000, 10, 20);
    let release = combine(Stock::water(5), stock("CaCl2", Phase::Aqueous, 5_000_000));
    let mut f = forcing(1, vec![emit(1, "water", Release::Water(1), release)]);
    f.withdrawals_liters.insert(1, 15);
    let r = e.advance_day(f).unwrap();
    let w = &r.water[0];
    assert_eq!(
        w.before_water.0 + w.incoming_water.0 + w.rain_water.0
            - w.evaporated_water.0
            - w.discharged.water_mass().0
            - w.withdrawn.water_mass().0,
        w.after_water.0
    );
    close(e.water_nodes()[&1].stock.water_liters(), 80.0);
    // 105 g salt in 95 L after evaporation; withdrawal removes 15/95.
    close(
        e.water_nodes()[&1]
            .stock
            .mass(&c("CaCl2", Phase::Aqueous))
            .0 as f64
            / 1e6,
        105.0 * 80.0 / 95.0,
    );
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn overflow_carries_dissolved_salts_out_and_not_only_water() {
    let mut e = lake(
        combine(Stock::water(90), stock("NaCl", Phase::Aqueous, 90_000_000)),
        100,
        20,
        0,
    );
    let r = e.advance_day(forcing(1, vec![])).unwrap();
    close(r.water[0].discharged.water_liters(), 10.0);
    assert!(r.water[0].discharged.mass(&c("NaCl", Phase::Aqueous)).0 > 0);
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn dry_lake_retains_salt_and_refill_redissolves_equivalents() {
    let mut e = lake(
        combine(Stock::water(1), stock("NaCl", Phase::Aqueous, 1000)),
        100,
        0,
        2,
    );
    e.advance_day(forcing(1, vec![])).unwrap();
    assert_eq!(e.water_nodes()[&1].stock.water_mass().0, 0);
    assert_eq!(e.water_indicators(1).unwrap().chloride.value, None);
    assert_eq!(
        e.water_nodes()[&1].stock.mass(&c("NaCl", Phase::Aqueous)).0,
        1000
    );
    e.advance_day(forcing(
        2,
        vec![emit(2, "refill", Release::Water(1), Stock::water(10))],
    ))
    .unwrap();
    close(e.water_nodes()[&1].stock.water_liters(), 8.0);
    assert!(e.water_indicators(1).unwrap().chloride.value.unwrap() > 0.0);
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn confluences_do_not_duplicate_shared_downstream_flow() {
    // Each reach holds its holdup (one day of its catchment's natural water,
    // BAL3), so no arriving water is kept to restore it.
    let mut e = Environment::new(
        0,
        vec![
            reach(1, Some(3), 100, 100),
            reach(2, Some(3), 200, 200),
            reach(3, None, 300, 0),
        ],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    let r = e.advance_day(forcing(1, vec![])).unwrap();
    close(
        r.water
            .iter()
            .find(|w| w.id == 3)
            .unwrap()
            .discharged
            .water_liters(),
        300.0,
    );
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn plume_ground_concentration_declines_with_distance_and_crosswind() {
    let a = AirModel::bundled().unwrap();
    let p = Plume {
        facility_id: 1,
        source: Point { x_m: 0, z_m: 0 },
        emitted: stock("HCl", Phase::Gas, 1_000_000_000),
        rain_mm_day: 0.0,
    };
    let near = a
        .ground_ug_m3(&p, Point { x_m: 1000, z_m: 0 }, "HCl")
        .unwrap()
        .unwrap();
    let far = a
        .ground_ug_m3(&p, Point { x_m: 2000, z_m: 0 }, "HCl")
        .unwrap()
        .unwrap();
    assert!(near > far && far > 0.0);
    assert!(
        a.ground_ug_m3(
            &p,
            Point {
                x_m: 1000,
                z_m: 1000
            },
            "HCl"
        )
        .unwrap()
        .unwrap()
            < near
    );
    assert_eq!(
        a.ground_ug_m3(&p, Point { x_m: -100, z_m: 0 }, "HCl")
            .unwrap(),
        None
    );
    assert_eq!(
        a.ground_ug_m3(&p, Point { x_m: 10, z_m: 0 }, "HCl")
            .unwrap(),
        None
    );
    assert!(
        a.ground_ug_m3(&p, Point { x_m: 1000, z_m: 0 }, "bad")
            .is_err()
    );
}
fn air_environment() -> Environment {
    Environment::new(
        0,
        vec![reach(1, None, 1000, 0)],
        vec![LandCell {
            id: 1,
            position: Point { x_m: 2000, z_m: 0 },
            stock: Stock::default(),
        }],
        vec![
            Surface {
                position: Point { x_m: 1000, z_m: 0 },
                area_m2: 10000,
                wet: true,
                target: SurfaceTarget::Water(1),
            },
            Surface {
                position: Point { x_m: 2000, z_m: 0 },
                area_m2: 10000,
                wet: false,
                target: SurfaceTarget::Land(1),
            },
        ],
        vec![Intake {
            city_id: 1,
            water_node: 1,
        }],
        AirModel::bundled().unwrap(),
    )
    .unwrap()
}
#[test]
fn rain_deposition_moves_hcl_to_water_and_soil_without_destroying_mass() {
    let mut dry = air_environment();
    let mut wet = dry.clone();
    let e = emit(
        1,
        "gas",
        Release::Air,
        stock("HCl", Phase::Gas, 1_000_000_000),
    );
    dry.advance_day(forcing(1, vec![e.clone()])).unwrap();
    let mut f = forcing(1, vec![e]);
    f.rain_mm_day = 1.0;
    wet.advance_day(f).unwrap();
    let mass = |e: &Environment| {
        e.water_nodes()[&1].stock.mass(&c("HCl", Phase::Aqueous)).0
            + e.land_cells()[&1].stock.mass(&c("HCl", Phase::Aqueous)).0
    };
    assert!(mass(&wet) > mass(&dry) && mass(&dry) > 0);
    assert!(wet.water_indicators(1).unwrap().chloride.value.unwrap() > 0.0);
    assert!(wet.water_indicators(1).unwrap().ph.value.unwrap() < 7.0);
    assert!(wet.land_cells()[&1].stock.total().unwrap().0 > 0);
    assert!(wet.ledger().air_exports.total().unwrap().0 > 0);
    assert!(
        wet.conservation_audit().unwrap().balanced && dry.conservation_audit().unwrap().balanced
    );
}
#[test]
fn so2_deposits_co2_leaves_and_unsupported_water_acidity_is_explicit() {
    let mut e = air_environment();
    let gas = combine(
        stock("SO2", Phase::Gas, 1_000_000_000),
        stock("CO2", Phase::Gas, 1_000_000_000),
    );
    e.advance_day(forcing(1, vec![emit(1, "gas", Release::Air, gas)]))
        .unwrap();
    assert_eq!(
        e.ledger().air_exports.mass(&c("CO2", Phase::Gas)).0,
        1_000_000_000
    );
    assert!(e.water_nodes()[&1].stock.mass(&c("SO2", Phase::Aqueous)).0 > 0);
    assert!(
        e.unsupported_processes()
            .iter()
            .any(|w| w.description.contains("SO2"))
    );
    assert_eq!(e.water_indicators(1).unwrap().ph.value, None);
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn coarse_deposition_grid_never_spends_more_than_emitted() {
    let mut e = Environment::new(
        0,
        vec![reach(1, None, 100, 0)],
        vec![],
        vec![Surface {
            position: Point { x_m: 100, z_m: 0 },
            area_m2: u64::MAX,
            wet: true,
            target: SurfaceTarget::Water(1),
        }],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    e.advance_day(forcing(
        1,
        vec![emit(1, "gas", Release::Air, stock("HCl", Phase::Gas, 101))],
    ))
    .unwrap();
    assert!(e.water_nodes()[&1].stock.mass(&c("HCl", Phase::Aqueous)).0 <= 101);
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn cas_is_accumulated_and_water_acid_h2s_reaction_is_reported() {
    let mut e = river(1000);
    for day in 1..=3 {
        e.advance_day(forcing(
            day,
            vec![emit(
                day,
                "residue",
                Release::Land(1),
                stock("CaS", Phase::Solid, 100),
            )],
        ))
        .unwrap();
    }
    assert_eq!(
        e.land_cells()[&1].stock.mass(&c("CaS", Phase::Solid)).0,
        300
    );
    assert!(
        e.unsupported_processes()
            .iter()
            .any(|p| p.description.contains("H2S"))
    );
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn ph_known_strong_acid_base_and_applicability_limits() {
    let acid = combine(Stock::water(1000), stock("HCl", Phase::Aqueous, 36_458_000));
    close(water_indicators(&acid).unwrap().ph.value.unwrap(), 3.0);
    let base = combine(
        Stock::water(1000),
        stock("NaOH", Phase::Aqueous, 39_997_000),
    );
    close(water_indicators(&base).unwrap().ph.value.unwrap(), 11.0);
    let neutral = combine(acid, stock("NaOH", Phase::Aqueous, 39_997_000));
    close(water_indicators(&neutral).unwrap().ph.value.unwrap(), 7.0);
    let brine = combine(
        Stock::water(1),
        stock("NaCl", Phase::Aqueous, 1_000_000_000),
    );
    assert_eq!(water_indicators(&brine).unwrap().ph.value, None);
    let buffer = combine(Stock::water(1000), stock("Na2CO3", Phase::Aqueous, 1000));
    assert_eq!(water_indicators(&buffer).unwrap().ph.value, None);
    let uncharged = combine(Stock::water(1000), stock("H+", Phase::Aqueous, 1000));
    assert_eq!(water_indicators(&uncharged).unwrap().ph.value, None);
}
#[test]
fn thresholds_have_units_sources_and_do_not_invent_a_calcium_limit() {
    let salty = combine(
        Stock::water(1),
        stock("NaCl", Phase::Aqueous, 1_000_000_000),
    );
    let w = water_indicators(&salty).unwrap();
    assert_eq!(w.chloride.upper_reference, Some(250.0));
    assert_eq!(w.chloride.outside_reference, Some(true));
    assert!(w.chloride.source.contains("who.int"));
    assert_eq!(w.calcium.outside_reference, None);
    assert_eq!(w.calcium.upper_reference, None);
    let e = air_environment();
    let h = e.hcl_air_indicator(Point { x_m: 1000, z_m: 0 }).unwrap();
    assert_eq!(h.upper_reference, Some(20.0));
    assert!(h.interpretation.contains("chronic"));
}
#[test]
fn organochlorine_is_not_reported_as_chloride() {
    let s = combine(Stock::water(1000), stock("CH3Cl", Phase::Aqueous, 1000));
    assert_eq!(water_indicators(&s).unwrap().chloride.value, None);
}
#[test]
fn daily_update_and_water_withdrawal_errors_are_atomic() {
    let mut e = river(1000);
    let before = e.save_json().unwrap();
    assert!(e.advance_day(forcing(2, vec![])).is_err());
    let pulse = emit(
        1,
        "same",
        Release::Water(1),
        stock("CaCl2", Phase::Aqueous, 10),
    );
    assert!(
        e.advance_day(forcing(1, vec![pulse.clone(), pulse]))
            .is_err()
    );
    let mut f = forcing(1, vec![]);
    f.withdrawals_liters.insert(2, 999999);
    assert!(e.advance_day(f).is_err());
    assert_eq!(before, e.save_json().unwrap());
    e.advance_day(forcing(1, vec![])).unwrap();
    let after = e.save_json().unwrap();
    assert!(e.advance_day(forcing(1, vec![])).is_err());
    assert_eq!(after, e.save_json().unwrap());
}
#[test]
fn invalid_graph_intake_and_air_parameters_are_rejected() {
    assert!(
        Environment::new(
            0,
            vec![reach(1, Some(2), 1, 1), reach(2, Some(1), 1, 1)],
            vec![],
            vec![],
            vec![],
            AirModel::bundled().unwrap()
        )
        .is_err()
    );
    assert!(
        Environment::new(
            0,
            vec![reach(1, Some(2), 1, 1)],
            vec![],
            vec![],
            vec![],
            AirModel::bundled().unwrap()
        )
        .is_err()
    );
    let mut air = AirModel::bundled().unwrap();
    air.wind_x_m_s = 0.0;
    air.wind_z_m_s = 0.0;
    assert!(Environment::new(0, vec![reach(1, None, 1, 1)], vec![], vec![], vec![], air).is_err());
}
#[test]
fn tiny_annual_inputs_are_retained_and_sum_exactly_after_a_year() {
    let n = WaterNode {
        annual_input: stock("NaCl", Phase::Aqueous, 1),
        ..reach(1, None, 100, 0)
    };
    let mut e = Environment::new(
        0,
        vec![n],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    for day in 1..=365 {
        e.advance_day(forcing(day, vec![])).unwrap();
    }
    assert_eq!(
        e.water_nodes()[&1].stock.mass(&c("NaCl", Phase::Aqueous)).0,
        1
    );
    assert_eq!(
        e.ledger().natural_inputs.mass(&c("NaCl", Phase::Aqueous)).0,
        1
    );
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn save_restores_future_bytes_and_input_order_is_deterministic() {
    let mut a = air_environment();
    let mut b = a.clone();
    let x = emit(
        1,
        "x",
        Release::Air,
        stock("HCl", Phase::Gas, 1_000_000_000),
    );
    let y = emit(
        1,
        "y",
        Release::Water(1),
        stock("CaCl2", Phase::Aqueous, 1_000_000),
    );
    a.advance_day(forcing(1, vec![x.clone(), y.clone()]))
        .unwrap();
    b.advance_day(forcing(1, vec![y, x])).unwrap();
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    let saved = a.save_json().unwrap();
    let mut restored = Environment::load_json(&saved).unwrap();
    assert_eq!(saved, restored.save_json().unwrap());
    for day in 2..=30 {
        a.advance_day(forcing(day, vec![])).unwrap();
        restored.advance_day(forcing(day, vec![])).unwrap();
    }
    assert_eq!(a.save_json().unwrap(), restored.save_json().unwrap());
}
#[test]
fn corrupt_save_version_references_mass_and_duplicate_stock_are_rejected() {
    // Retain corruption coverage for the migrated version-1 wire format.
    let bytes = serde_json::to_vec(&serde_json::json!({"version":1,"state":river(1000)})).unwrap();
    let original: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let mut v = original.clone();
    // Version 3 is the W4 column archive; the next number is unknown.
    v["version"] = 4.into();
    assert_eq!(
        Environment::load_json(&serde_json::to_vec(&v).unwrap()).unwrap_err(),
        Error::SaveVersion
    );
    let mut v = original.clone();
    v["state"]["nodes"]["1"]["downstream"] = 99.into();
    assert!(Environment::load_json(&serde_json::to_vec(&v).unwrap()).is_err());
    let mut v = original.clone();
    v["state"]["nodes"]["1"]["stock"][0]["mass"] = "1".into();
    assert!(Environment::load_json(&serde_json::to_vec(&v).unwrap()).is_err());
    let mut v = original;
    let extra = v["state"]["nodes"]["1"]["stock"][0].clone();
    v["state"]["nodes"]["1"]["stock"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    assert!(Environment::load_json(&serde_json::to_vec(&v).unwrap()).is_err());
}
#[test]
fn process_soda_boundaries_include_hcl_cas_cacl2_water_and_flue_co2() {
    let model = ProcessModel::soda().unwrap();
    for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
        let (_, _, metrics) = SodaSettings::default().solve(&model, route).unwrap();
        let mut e = river(1000);
        let mut releases = Vec::new();
        for load in metrics.location_loads.iter().filter(|l| {
            !l.incoming
                && (l.port == "hcl-emission"
                    || l.port == "cas-residue"
                    || l.port == "cacl2-effluent"
                    || l.port.ends_with(":flue"))
        }) {
            let dest = if load.port.ends_with(":flue") || load.port == "hcl-emission" {
                Release::Air
            } else if load.port == "cas-residue" {
                Release::Land(1)
            } else {
                Release::Water(1)
            };
            let emission =
                Emission::from_location_load(1, 1, Point { x_m: 0, z_m: 0 }, load, 0.1, dest)
                    .unwrap();
            close(
                emission.stock.total().unwrap().0 as f64 / 1e9,
                load.mass_kg_per_t_product * 0.1,
            );
            releases.push(emission);
        }
        assert!(!releases.is_empty());
        e.advance_day(forcing(1, releases)).unwrap();
        assert!(e.ledger().air_exports.mass(&c("CO2", Phase::Gas)).0 > 0);
        if route == SodaRoute::Leblanc {
            assert!(e.land_cells()[&1].stock.mass(&c("CaS", Phase::Solid)).0 > 0);
            assert!(e.ledger().air_exports.mass(&c("HCl", Phase::Gas)).0 > 0);
        } else {
            assert!(e.water_indicators(2).unwrap().calcium.value.unwrap() > 0.0);
            assert!(e.ledger().emissions.water_liters() > 0.0);
        }
        assert!(e.conservation_audit().unwrap().balanced);
        let incoming = metrics.location_loads.iter().find(|l| l.incoming).unwrap();
        assert!(
            Emission::from_location_load(
                1,
                1,
                Point { x_m: 0, z_m: 0 },
                incoming,
                0.1,
                Release::Air
            )
            .is_err()
        );
    }
}
#[test]
fn salt_bittern_stream_adapter_preserves_all_species_and_operating_time() {
    let model = ProcessModel::builtin().unwrap();
    let graph = SaltSettings::default().flowsheet(&model).unwrap();
    let state = graph.solve(&model, SolveOptions::default()).unwrap();
    let stream = &state.streams["bittern"];
    let emission = Emission::from_boundary_stream(
        1,
        1,
        "bittern",
        Point { x_m: 0, z_m: 0 },
        stream,
        3600.0,
        Release::Water(1),
        &model,
    )
    .unwrap();
    close(
        emission.stock.total().unwrap().0 as f64 / 1e9,
        stream.mass_flow(&model).unwrap().0 * 3600.0,
    );
    for (species, n) in stream.rates.amounts() {
        let expected =
            (n.0 * species.formula().molar_mass(&model.elements).unwrap().0 * 3600.0 * 1e9).round()
                as u128;
        assert_eq!(
            emission
                .stock
                .mass(&Chemical::from_species(species).unwrap())
                .0,
            expected
        );
    }
    let mut e = river(1000);
    e.advance_day(forcing(1, vec![emission])).unwrap();
    assert!(e.water_indicators(2).unwrap().chloride.value.unwrap() > 0.0);
    assert!(e.conservation_audit().unwrap().balanced);
}
#[test]
fn world_drainage_adapter_routes_actual_cells_and_does_not_duplicate_rivers() {
    let config = GenerationConfig {
        noise_amplitude_mm: 0,
        quadratic_slope_mm: 0,
        ..GenerationConfig::bundled().unwrap()
    };
    let region = Region::generate_with(42, &config).unwrap();
    let original = region.save_json().unwrap();
    let mut e = Environment::from_region(region.truth()).unwrap();
    let grid = e.world_grid().unwrap();
    assert_eq!(grid.side(), region.truth().terrain().side());
    let lake_id = *e
        .water_nodes()
        .iter()
        .find(|(_, n)| matches!(n.kind, WaterKind::Lake { .. }))
        .unwrap()
        .0;
    let intake = e.intakes()[0].water_node;
    // Find a real upstream drainage edge into the intake, not a fixed coordinate.
    let upstream = *e
        .water_nodes()
        .iter()
        .find(|(_, n)| n.downstream == Some(intake))
        .unwrap()
        .0;
    let p = e.water_nodes()[&upstream].position;
    let mapped = grid.water_node_at(chemifacta_world::Position {
        x_m: p.x_m as u32,
        z_m: p.z_m as u32,
    });
    assert_eq!(mapped, Some(upstream));
    let before = e.water_indicators(intake).unwrap().chloride.value.unwrap();
    e.advance_day(forcing(
        1,
        vec![emit(
            1,
            "effluent",
            Release::Water(upstream),
            stock("CaCl2", Phase::Aqueous, 1_000_000_000),
        )],
    ))
    .unwrap();
    assert!(e.water_indicators(intake).unwrap().chloride.value.unwrap() > before);
    assert!(e.water_nodes()[&lake_id].stock.water_mass().0 > 0);
    assert!(e.conservation_audit().unwrap().balanced);
    let water_added = e.ledger().natural_inputs.water_liters();
    let expected_runoff: f64 = region
        .truth()
        .rivers()
        .iter()
        .map(|r| {
            r.catchment_area_m2 as f64
                * region.truth().climate().annual_precipitation_mm as f64
                * r.runoff_per_mille as f64
                / 365000.0
        })
        .sum();
    assert!(water_added >= expected_runoff * 0.999);
    assert_eq!(original, region.save_json().unwrap());
    let restored = Environment::load_json(&e.save_json().unwrap()).unwrap();
    assert_eq!(restored, e);
}

#[test]
fn standard_m101_catchments_partition_the_exact_annual_budget() {
    let region = Region::generate(0x4348454d).unwrap();
    let mut env = Environment::from_region(region.truth()).unwrap();
    let annual_water: u128 = env
        .water_nodes()
        .values()
        .map(|n| n.annual_input.water_mass().0)
        .sum();
    let expected: u128 = region
        .truth()
        .rivers()
        .iter()
        .map(|r| {
            u128::from(r.catchment_area_m2)
                * u128::from(region.truth().climate().annual_precipitation_mm)
                * u128::from(r.runoff_per_mille)
                * 1_000_000
        })
        .sum();
    assert_eq!(annual_water, expected);
    // The many additional displayed paths share budgets with these four
    // drainage outlets; their zero areas cannot multiply runoff or salts.
    assert!(region.truth().rivers().len() > 4);
    env.advance_day(forcing(1, vec![])).unwrap();
    assert!(env.conservation_audit().unwrap().balanced);
}

#[test]
fn initial_node_order_and_large_integer_mass_survive_save() {
    let one = reach(1, Some(2), 1000, 1000);
    let two = reach(2, None, 1000, 0);
    let a = Environment::new(
        0,
        vec![one.clone(), two.clone()],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    let b = Environment::new(
        0,
        vec![two, one],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    let huge = stock("CaS", Phase::Solid, u128::from(u64::MAX) + 1);
    let e = Environment::new(
        0,
        vec![reach(1, None, 1, 0)],
        vec![LandCell {
            id: 1,
            position: Point { x_m: 0, z_m: 0 },
            stock: huge,
        }],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    let bytes = e.save_json().unwrap();
    assert_eq!(
        Environment::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}
