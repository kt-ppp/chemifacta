//! HP1d: the ammonia works' template per mole of electrolysis hydrogen:
//! elements and energy of its steps, its yields, the drives, the ranges and
//! determinism.
use chemifacta_core::{
    element::ElementTable,
    high_pressure::{
        ATM_PA, Gas, Gases, HpError, Refusal,
        compression::Drive,
        eos,
        plant::{
            PlantConditions, carbonated_liquor, fused_catalyst_lot, plant_params, template,
            wash_cell_gas,
        },
        separation::liquid_ammonia_enthalpy,
        thermo::thermo,
    },
    metallurgy::lot::{Component, Lot},
};

fn at(pressure_atm: u32, bed_c: u32) -> PlantConditions {
    PlantConditions {
        pressure_atm,
        bed_c,
    }
}

#[test]
fn the_cell_gas_wash_takes_the_steam_and_heat_within_the_rise() {
    // The ELEC2 cell gas at 85 C holds about 1.3 mol of steam per H2.
    let w = wash_cell_gas(1.0, 1.3, 358.15).unwrap();
    let p = plant_params().unwrap();
    assert!((w.water_out_k - p.cooling_water_k - p.wash_water_rise_k).abs() < 1e-6);
    let water_in = w.water_out_mol - 1.3 + w.gas.amounts.water;
    let t = thermo().unwrap();
    let h_in = eos::enthalpy(
        &Gases::of(&[(Gas::Hydrogen, 1.0), (Gas::Water, 1.3)]),
        358.15,
        ATM_PA,
    )
    .unwrap()
        + water_in * t.liquid_water_enthalpy(p.cooling_water_k).unwrap();
    let h_out = eos::enthalpy(&w.gas.amounts, w.gas.temperature_k, ATM_PA).unwrap()
        + w.water_out_mol * t.liquid_water_enthalpy(w.water_out_k).unwrap();
    assert!(
        (h_in - h_out).abs() < 1e-6 * h_in.abs().max(1.0),
        "{h_in} {h_out}"
    );
}

#[test]
fn templates_close_and_give_liquid_ammonia_across_the_ranges() {
    let e = ElementTable::builtin().unwrap();
    for pressure in [100, 200, 300] {
        for bed in [450, 500, 550] {
            let t = template(at(pressure, bed)).unwrap();
            let h2 = 1.0;
            // Per kg of ammonia the hydrogen between the ideal 0.178 kg and
            // twice that (burnt hydrogen, losses).
            let nh3 = t.ammonia_kg_per_mol(&e).unwrap();
            let h2_per_kg = h2 * 0.002016 / nh3;
            assert!(
                (0.2..0.4).contains(&h2_per_kg),
                "{pressure} {bed}: {h2_per_kg}"
            );
            // The liquid takes almost all the ammonia: little goes to the
            // ammonia water and the air.
            let lost = t.washed_ammonia_mol + t.leak.ammonia + t.purge_vent.ammonia;
            assert!(
                lost < 0.1 * t.liquid_ammonia_mol,
                "{pressure} {bed}: {lost}"
            );
            assert!(t.liquid_water_mol < 1e-2 * t.liquid_ammonia_mol);
            assert!(t.outlet_ammonia_fraction > 0.02 && t.outlet_ammonia_fraction < 0.4);
            assert!(t.carbon_dioxide_mol > 0.0 && t.carbon_dioxide_mol < 1e-3);
            assert!(t.refrigeration_shaft_j > 0.0 && t.compression_indicated_j > 0.0);
            assert!((1_000.0..=200_000.0).contains(&t.space_velocity_per_h));
            // Burnt: 2 H2 per O2 of the air, about a seventh of the hydrogen.
            assert!((t.hydrogen_burnt_mol - 2.0 * t.air.oxygen).abs() < 1e-12);
            assert!((0.12..0.17).contains(&t.hydrogen_burnt_mol));
            // The drives: electricity of the motor, or engine steam.
            let electric = t.drive_energy(Drive::Electric).unwrap();
            let steam = t.drive_energy(Drive::Steam).unwrap();
            assert!(electric.electric_j > 0.0 && electric.steam_kg == 0.0);
            assert!(steam.steam_kg > 0.0 && steam.electric_j == 0.0);
            // HP1a: about 660 kWh of compression a tonne at 200 atm.
            let kwh_per_t = electric.electric_j / 3.6e6 / nh3 * 1000.0;
            assert!(
                (300.0..2000.0).contains(&kwh_per_t),
                "{pressure} {bed}: {kwh_per_t}"
            );
            println!(
                "{pressure} atm {bed} C: outlet {:.1} %, SV {:.0}, H2 {:.3} kg/kg, {:.0} kWh/t, washed {:.3}, leak+purge {:.3}",
                100.0 * t.outlet_ammonia_fraction,
                t.space_velocity_per_h,
                h2_per_kg,
                kwh_per_t,
                t.washed_ammonia_mol / t.liquid_ammonia_mol,
                (t.leak.ammonia + t.purge_vent.ammonia) / t.liquid_ammonia_mol,
            );
        }
    }
}

/// The whole train's energy, from the enthalpies of what goes in and out:
/// gas in at the cooling water's temperature and 1 atm, the work on the gas
/// and the loop's heating of its recycle in; the condensed waters, the CO2,
/// the cold liquid, the purge and leak, and the heat to the cooling water
/// out.
#[test]
fn the_train_closes_its_energy() {
    let p = plant_params().unwrap();
    let water_k = p.cooling_water_k;
    let t = thermo().unwrap();
    for conditions in [at(100, 500), at(200, 500), at(300, 450)] {
        let m = template(conditions).unwrap();
        let pressure = f64::from(conditions.pressure_atm) * ATM_PA;
        let h = |g: &Gases, k: f64, pa: f64| eos::enthalpy(g, k, pa).unwrap();
        // The washed gas that goes on (the recovery's loss leaves before).
        let kept = Gases {
            hydrogen: 1.0 - m.vented.hydrogen,
            water: m.washed_water_mol - m.vented.water,
            ..Gases::default()
        };
        let into = h(&kept, water_k, ATM_PA)
            + h(&m.air, water_k, ATM_PA)
            + m.compression_indicated_j
            + m.recycle_indicated_j
            + m.feed_heating_j;
        // The purge as it left the separator (its water went to the liquid).
        let mut purge = m.purge_vent;
        purge.ammonia += m.washed_ammonia_mol;
        purge.water = 0.0;
        let out = (m.burner_water_mol + m.compression_drain_mol)
            * t.liquid_water_enthalpy(water_k).unwrap()
            + h(
                &Gases::of(&[(Gas::CarbonDioxide, m.carbon_dioxide_mol)]),
                water_k,
                ATM_PA,
            )
            + m.liquid_ammonia_mol * liquid_ammonia_enthalpy(p.condenser_k).unwrap()
            + m.liquid_water_mol * t.liquid_water_enthalpy(p.condenser_k).unwrap()
            + h(&purge, p.condenser_k, pressure)
            + h(&m.leak, p.condenser_k, pressure)
            + m.heat_to_cooling_j;
        let scale = m.heat_to_cooling_j.abs().max(1.0);
        assert!(
            (into - out).abs() < 1e-4 * scale,
            "{conditions:?}: {into} {out} {}",
            into - out
        );
    }
}

#[test]
fn the_template_is_the_same_every_time_and_refused_outside_the_ranges() {
    let a = template(at(200, 500)).unwrap();
    let b = template(at(200, 500)).unwrap();
    assert_eq!(*a, *b);
    for (c, code) in [
        (at(99, 500), Refusal::PressureRange),
        (at(301, 500), Refusal::PressureRange),
        (at(200, 449), Refusal::TemperatureRange),
        (at(200, 551), Refusal::TemperatureRange),
    ] {
        assert_eq!(template(c).unwrap_err(), HpError::Refused(code));
    }
}

#[test]
fn the_catalyst_and_the_caustic_take_their_elements() {
    let e = ElementTable::builtin().unwrap();
    let catalyst = fused_catalyst_lot(2.0, &e).unwrap();
    assert!((catalyst.mass_kg(&e).unwrap() - 2.0).abs() < 1e-9);
    // A catholyte-like liquor: NaOH 3 mol in water.
    let part = |record: &str, formula: &str, phase: &str, mol: f64| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol,
    };
    let liquor = Lot::new(
        "material.caustic_soda_50",
        "test",
        vec![
            part("species.legacy_001", "H2O", "l", 10.0),
            part("species.legacy_005", "Na+", "aq", 3.0),
            part("species.legacy_004", "OH-", "aq", 3.0),
        ],
    );
    let spent = carbonated_liquor(&liquor, 0.5).unwrap();
    let before = liquor.element_mol(&e).unwrap();
    let after = spent.element_mol(&e).unwrap();
    for (element, mol) in &after {
        let added = match element.as_str() {
            "C" => 0.5,
            "O" => 1.0,
            _ => 0.0,
        };
        let expected = before.get(element).copied().unwrap_or(0.0) + added;
        assert!((mol - expected).abs() < 1e-9, "{element}: {mol} {expected}");
    }
    assert!(carbonated_liquor(&liquor, 2.0).is_err());
}
