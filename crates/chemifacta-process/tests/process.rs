use chemifacta_core::{species::Phase, units::Temperature};
use chemifacta_process::{
    flowsheet::Accumulation,
    salt::{SaltSettings, metrics},
    unit::{Balance, Heater},
    *,
};

fn model() -> ProcessModel {
    ProcessModel::builtin().unwrap()
}
fn solve(settings: &SaltSettings) -> (ProcessModel, Flowsheet, SteadyState) {
    let model = model();
    let graph = settings.flowsheet(&model).unwrap();
    let state = graph.solve(&model, SolveOptions::default()).unwrap();
    (model, graph, state)
}
#[test]
fn salt_recycle_converges_and_closes_every_unit_and_boundary() {
    let (m, g, s) = solve(&SaltSettings::default());
    assert!(s.iterations > 1 && s.residual <= 1.0);
    assert!(s.balance.closes(1e-9, 1e-8), "{:?}", s.balance);
    for n in &g.nodes {
        let inputs: Vec<_> = n.inputs.iter().map(|id| s.streams[id].clone()).collect();
        assert!(
            s.units[&n.id]
                .balance(&m, &inputs)
                .unwrap()
                .closes(1e-9, 1e-8),
            "{}",
            n.id
        );
    }
    let x = metrics(&m, &g, &s).unwrap();
    eprintln!(
        "iterations {} purity {} recovery {} product {}",
        s.iterations, x.assay.purity, x.nacl_recovery, x.product.0
    );
    assert!(x.product.0 > 0.0 && x.nacl_recovery > 0.0 && x.nacl_recovery <= 1.0);
    assert!(x.fuel.0 > 0.0 && x.co2.0 > 0.0 && x.bittern.0 > 0.0 && x.equipment_cost > 0.0);
}
#[test]
fn purge_increases_purity_and_decreases_recovery() {
    let mut last = None;
    for purge in [0.4, 0.6, 0.8, 1.0] {
        let (m, g, s) = solve(&SaltSettings {
            purge_fraction: purge,
            ..SaltSettings::default()
        });
        let x = metrics(&m, &g, &s).unwrap();
        eprintln!(
            "purge {purge} purity {} recovery {}",
            x.assay.purity, x.nacl_recovery
        );
        if let Some((purity, recovery)) = last {
            assert!(x.assay.purity > purity);
            assert!(x.nacl_recovery < recovery);
        }
        last = Some((x.assay.purity, x.nacl_recovery));
    }
}
#[test]
fn more_wash_improves_purity_and_increases_dissolution_loss() {
    let mut last = None;
    for wash in [0.0, 0.0000005, 0.000001, 0.000002] {
        let (m, g, s) = solve(&SaltSettings {
            wash_water_kg_s: wash,
            ..SaltSettings::default()
        });
        let x = metrics(&m, &g, &s).unwrap();
        let na = s.streams["wash-effluent"]
            .rates
            .element_amounts()
            .unwrap()
            .get("Na")
            .map_or(0.0, |n| n.0);
        eprintln!(
            "wash {wash} purity {} recovery {} loss {na}",
            x.assay.purity, x.nacl_recovery
        );
        if let Some((purity, recovery, loss)) = last {
            assert!(x.assay.purity > purity);
            assert!(x.nacl_recovery < recovery);
            assert!(na > loss);
        }
        last = Some((x.assay.purity, x.nacl_recovery, na));
    }
}
#[test]
fn geometric_scale_is_heat_transfer_limited() {
    let m = model();
    let mut last = None;
    for scale in [Scale::Lab, Scale::Pilot, Scale::Industry] {
        let dim = Dimensions::preset(scale);
        let ratio = dim.heating_area_m2() / dim.working_volume_m3();
        let fraction = dim.evaporated_fraction(&m, 600.0, 100.0).unwrap();
        if let Some((oldratio, oldfraction)) = last {
            assert!(ratio < oldratio);
            assert!(fraction < oldfraction);
        }
        last = Some((ratio, fraction));
        assert!(dim.liquid_depth_m() > 0.0 && dim.mixing_time_s(0.1).unwrap() > 0.0);
    }
}
#[test]
fn complete_combustion_stoichiometry_and_lhv() {
    let m = model();
    for (id, lhv) in [("wood", 15.6e6), ("charcoal", 29.5e6), ("coal", 25.8e6)] {
        let fuel = m.fuel(id).unwrap();
        let b = fuel.burn(&m, MassFlow(1.0)).unwrap();
        assert_eq!(b.lower_heating_power.0, lhv);
        assert!(
            (b.co2.0
                - fuel.carbon_mass_fraction * m.molar_mass("CO2").unwrap()
                    / m.molar_mass("C").unwrap())
            .abs()
                < 1e-12
        );
        let balance = Balance::between(
            &m,
            &[b.reactants],
            &[b.flue],
            Power(b.chemical_power.0 - b.lower_heating_power.0),
        )
        .unwrap();
        assert!(balance.closes(1e-10, 1e-10), "{balance:?}");
    }
    let b = m
        .fuel("charcoal")
        .unwrap()
        .burn(&m, MassFlow(m.molar_mass("C").unwrap()))
        .unwrap();
    assert!((b.oxygen_from_air.0 - 1.0).abs() < 1e-12);
    assert!(
        (b.flue
            .rates
            .amount(&m.species("CO2", Phase::Gas).unwrap())
            .0
            - 1.0)
            .abs()
            < 1e-12
    );
}
#[test]
fn results_are_bit_identical_and_nonconvergence_is_an_error() {
    let (m, g, a) = solve(&SaltSettings::default());
    let b = g.solve(&m, SolveOptions::default()).unwrap();
    assert_eq!(a, b);
    for (id, s) in &a.streams {
        assert_eq!(
            s.enthalpy_flow(&m).unwrap().0.to_bits(),
            b.streams[id].enthalpy_flow(&m).unwrap().0.to_bits()
        );
        for (species, n) in s.rates.amounts() {
            assert_eq!(
                n.0.to_bits(),
                b.streams[id].rates.amount(species).0.to_bits()
            );
        }
    }
    assert!(matches!(
        g.solve(
            &m,
            SolveOptions {
                max_iterations: 1,
                ..SolveOptions::default()
            }
        ),
        Err(ProcessError::NonConvergence { .. })
    ));
}
#[test]
fn finite_heat_and_zero_heat_both_conserve() {
    let m = model();
    let mut feed = m.empty_stream();
    feed.set_flow(m.species("H2O", Phase::Liquid).unwrap(), MolarFlow(1.0))
        .unwrap();
    for fuel in [0.0, 0.0001, 1.0] {
        let op = Unit::Evaporate {
            heater: Heater {
                fuel_id: "wood".into(),
                fuel_kg_s: fuel,
                efficiency: 0.8,
                hot_side_k: 773.15,
            },
            temperature: Temperature(373.15),
            water_removal_fraction: 0.8,
        };
        let out = op
            .evaluate(
                &m,
                Dimensions::preset(Scale::Lab),
                std::slice::from_ref(&feed),
            )
            .unwrap();
        assert!(
            out.balance(&m, std::slice::from_ref(&feed))
                .unwrap()
                .closes(1e-9, 1e-10)
        );
        if fuel == 0.0 {
            assert_eq!(out.outputs[0], feed);
            assert!(out.outputs[1].rates.amounts().is_empty());
        }
    }
}
#[test]
fn aggregate_preserves_material_and_is_atomic_on_invalid_duration() {
    let (m, _, s) = solve(&SaltSettings::default());
    let mut a = Accumulation::new();
    a.advance(&m, &s, 60.0).unwrap();
    let before = a.clone();
    assert!(a.advance(&m, &s, f64::NAN).is_err());
    assert_eq!(a, before);
    let mut b = Accumulation::new();
    b.advance(&m, &s, 30.0).unwrap();
    b.advance(&m, &s, 30.0).unwrap();
    assert!((a.imported_energy_j + a.net_energy_j - a.exported_energy_j).abs() < 1e-4);
    for (species, n) in a.exported.amounts() {
        assert!((n.0 - b.exported.amount(species).0).abs() < 1e-12);
    }
}
#[test]
fn graph_rejects_missing_duplicate_and_multi_consumer_ports() {
    let m = model();
    let mut g = SaltSettings::default().flowsheet(&m).unwrap();
    g.nodes
        .iter_mut()
        .find(|n| n.id == "recycle-mixer")
        .unwrap()
        .inputs[1] = "absent".into();
    assert!(g.solve(&m, SolveOptions::default()).is_err());
    let mut g = SaltSettings::default().flowsheet(&m).unwrap();
    g.nodes
        .iter_mut()
        .find(|n| n.id == "recycle-mixer")
        .unwrap()
        .inputs[1] = "clarified".into();
    assert!(g.solve(&m, SolveOptions::default()).is_err());
    let mut g = SaltSettings::default().flowsheet(&m).unwrap();
    g.nodes[1].outputs[0] = "fresh".into();
    assert!(g.solve(&m, SolveOptions::default()).is_err());
}

#[test]
fn the_same_evaporator_model_loses_capacity_at_larger_scale() {
    let m = model();
    let seconds = 600.0;
    let target_fraction = 0.05;
    let mut previous = f64::INFINITY;
    for scale in [Scale::Lab, Scale::Pilot, Scale::Industry] {
        let d = Dimensions::preset(scale);
        let water = d.working_volume_m3() * m.parameters.water_density_kg_m3 / seconds;
        let mut input = m.empty_stream();
        input
            .set_flow(
                m.species("H2O", Phase::Liquid).unwrap(),
                MolarFlow(water / m.molar_mass("H2O").unwrap()),
            )
            .unwrap();
        let op = Unit::Evaporate {
            heater: Heater {
                fuel_id: "wood".into(),
                fuel_kg_s: water * m.parameters.latent_heat_j_kg
                    / m.fuel("wood").unwrap().lower_heating_value_j_kg,
                efficiency: 1.0,
                hot_side_k: 398.15,
            },
            temperature: Temperature(298.15),
            water_removal_fraction: target_fraction,
        };
        let r = op.evaluate(&m, d, &[input.clone()]).unwrap();
        let vapor = r.outputs[1]
            .rates
            .amount(&m.species("H2O", Phase::Gas).unwrap())
            .0
            * m.molar_mass("H2O").unwrap();
        let evaporated = vapor / water;
        assert!(evaporated < previous);
        previous = evaporated;
        if scale == Scale::Lab {
            assert!((evaporated - target_fraction).abs() < 1e-12);
        } else {
            assert!(evaporated < target_fraction);
        }
        assert!(r.balance(&m, &[input]).unwrap().closes(1e-8, 1e-9));
    }
}
#[test]
fn clarifier_removes_solids_by_residence_and_preserves_all_flows() {
    let m = model();
    let mut input = m.empty_stream();
    input
        .set_flow(m.species("H2O", Phase::Liquid).unwrap(), MolarFlow(1.0))
        .unwrap();
    input
        .set_flow(m.species("SiO2", Phase::Solid).unwrap(), MolarFlow(0.001))
        .unwrap();
    let mut previous = 0.0;
    for scale in [Scale::Lab, Scale::Pilot] {
        let unit = Unit::Clarify {
            settling_velocity_m_s: 0.0001,
            sludge_liquid_fraction: 0.02,
        };
        let r = unit
            .evaluate(&m, Dimensions::preset(scale), &[input.clone()])
            .unwrap();
        let captured = r.outputs[1]
            .rates
            .amount(&m.species("SiO2", Phase::Solid).unwrap())
            .0;
        assert!(captured > previous);
        previous = captured;
        assert!(
            r.balance(&m, &[input.clone()])
                .unwrap()
                .closes(1e-10, 1e-10)
        );
        assert!(r.residence_time_s.unwrap() > 0.0);
    }
}
#[test]
fn different_temperature_mixing_closes_without_hidden_heat() {
    let m = model();
    let mut a = m.empty_stream();
    let mut b = m.empty_stream();
    a.set_flow(m.species("H2O", Phase::Liquid).unwrap(), MolarFlow(1.0))
        .unwrap();
    b.set_flow(m.species("H2O", Phase::Liquid).unwrap(), MolarFlow(2.0))
        .unwrap();
    a.temperature = Temperature(288.15);
    b.temperature = Temperature(318.15);
    let r = Unit::Mix
        .evaluate(&m, Dimensions::preset(Scale::Lab), &[a, b])
        .unwrap();
    assert!((r.outputs[0].temperature.0 - 308.15).abs() < 1e-12);
    assert!(r.external_heat.0.abs() < 1e-8);
}
#[test]
fn accumulating_closed_recycle_cannot_report_steady_success() {
    let m = model();
    let d = Dimensions::preset(Scale::Pilot);
    let mut feed = m.empty_stream();
    feed.set_flow(m.species("H2O", Phase::Liquid).unwrap(), MolarFlow(1.0))
        .unwrap();
    let g = Flowsheet {
        nodes: vec![
            Node {
                id: "feed".into(),
                unit: Unit::Intake(feed),
                dimensions: d,
                inputs: vec![],
                outputs: vec!["fresh".into()],
            },
            Node {
                id: "mix".into(),
                unit: Unit::Mix,
                dimensions: d,
                inputs: vec!["fresh".into(), "recycle".into()],
                outputs: vec!["combined".into()],
            },
            Node {
                id: "split".into(),
                unit: Unit::Split {
                    purge_fraction: 0.0,
                },
                dimensions: d,
                inputs: vec!["combined".into()],
                outputs: vec!["purge".into(), "recycle".into()],
            },
        ],
    };
    assert!(matches!(
        g.solve(
            &m,
            SolveOptions {
                max_iterations: 30,
                ..SolveOptions::default()
            }
        ),
        Err(ProcessError::NonConvergence { .. })
    ));
}
#[test]
fn invalid_operating_conditions_return_errors_without_mutation() {
    let m = model();
    let d = Dimensions::preset(Scale::Pilot);
    let feed = salt::reference_brine(&m, MassFlow(0.001)).unwrap();
    let before = feed.clone();
    for fraction in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
        assert!(
            Unit::Split {
                purge_fraction: fraction
            }
            .evaluate(&m, d, std::slice::from_ref(&feed))
            .is_err()
        );
        assert!(
            Unit::Separate {
                retained_liquid_fraction: fraction
            }
            .evaluate(&m, d, std::slice::from_ref(&feed))
            .is_err()
        );
    }
    assert_eq!(feed, before);
    assert!(m.fuel("missing").is_err());
    assert!(m.fuel("wood").unwrap().burn(&m, MassFlow(-1.0)).is_err());
    assert!(d.evaporated_fraction(&m, f64::INFINITY, 1.0).is_err());
    let mut pressurized = feed.clone();
    pressurized.pressure.0 = 200000.0;
    assert!(m.equilibrate(&pressurized).is_err());
    let mut out_of_range = feed;
    out_of_range.temperature.0 = 400.0;
    assert!(m.equilibrate(&out_of_range).is_err());
}
#[test]
fn low_drying_heat_leaves_wet_residue_and_metrics_rejects_it() {
    let (m, g, s) = solve(&SaltSettings {
        dryer_heater: Heater {
            fuel_id: "wood".into(),
            fuel_kg_s: 0.0,
            efficiency: 0.8,
            hot_side_k: 473.15,
        },
        ..SaltSettings::default()
    });
    assert!(s.streams["product"].water_kg_s(&m).unwrap() > 0.0);
    assert!(metrics(&m, &g, &s).is_err());
}

#[test]
fn improved_separation_and_wash_can_meet_the_client_quality() {
    let (m, g, s) = solve(&SaltSettings {
        retained_liquid_fraction: 0.02,
        wash_water_kg_s: 0.000001,
        ..SaltSettings::default()
    });
    let x = metrics(&m, &g, &s).unwrap();
    assert!(x.assay.purity >= 0.97, "{}", x.assay.purity);
    assert!(x.nacl_recovery > 0.0 && x.nacl_recovery < 1.0);
    assert!(s.balance.closes(1e-9, 1e-8));
}
#[test]
fn equilibrium_flow_basis_is_scale_equivariant() {
    let m = model();
    let mut a = salt::reference_brine(&m, MassFlow(1.0)).unwrap();
    let water = m.species("H2O", Phase::Liquid).unwrap();
    a.set_flow(water, MolarFlow(0.1 / m.molar_mass("H2O").unwrap()))
        .unwrap();
    let (large, _) = m.equilibrate(&a).unwrap();
    let (small, _) = m.equilibrate(&a.scaled(0.001).unwrap()).unwrap();
    for (species, n) in large.rates.amounts() {
        assert!((n.0 * 0.001 - small.rates.amount(species).0).abs() < 1e-10);
    }
}
