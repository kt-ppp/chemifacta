use chemifacta_environment::*;
use chemifacta_world::Region;
use std::collections::BTreeMap;

fn chemical(f: &str, p: Phase, mass: u128) -> (Chemical, Micrograms) {
    (Chemical::new(f, p).unwrap(), Micrograms(mass))
}
fn hash(bytes: &[u8]) -> String {
    let mut value = 0xcbf29ce484222325_u64;
    for byte in bytes {
        value = (value ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    format!("{value:016x}")
}
fn report_bytes(report: &DayReport) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "day":report.day,
        "water": report.water.iter().map(|w| (&w.id, &w.before_water, &w.incoming_water, &w.rain_water, &w.evaporated_water, &w.discharged, &w.withdrawn, &w.after_water)).collect::<Vec<_>>(),
        "city": &report.city_indicators,
        "unsupported": &report.unsupported,
    })).unwrap()
}
fn forcing(env: &Environment, day: u64) -> DayForcing {
    let first = *env.water_nodes().keys().next().unwrap();
    let land = *env.land_cells().keys().next().unwrap();
    let mut emissions = Vec::new();
    if day % 3 == 1 {
        for (port, release, stock) in [
            (
                "air",
                Release::Air,
                Stock::new([
                    chemical("HCl", Phase::Gas, 1000000001),
                    chemical("SO2", Phase::Gas, 77777777),
                    chemical("CO2", Phase::Gas, 999999999),
                ])
                .unwrap(),
            ),
            (
                "water",
                Release::Water(first),
                Stock::new([
                    chemical("CaCl2", Phase::Aqueous, 999999999),
                    chemical("HCl", Phase::Aqueous, 1001),
                ])
                .unwrap(),
            ),
            (
                "land",
                Release::Land(land),
                Stock::new([chemical("CaS", Phase::Solid, 1000000001)]).unwrap(),
            ),
        ] {
            emissions.push(Emission {
                day,
                facility_id: 123,
                port: port.into(),
                position: Point { x_m: -1000, z_m: 0 },
                release,
                stock,
            });
        }
    }
    DayForcing {
        day,
        emissions,
        rain_mm_day: f64::from((day % 17) as u32) / 3.0,
        withdrawals_liters: if day.is_multiple_of(5) {
            BTreeMap::from([(first, 1)])
        } else {
            BTreeMap::new()
        },
    }
}
// Golden states/reports were captured from the frozen pre-PERF1 snapshot,
// not from this implementation. JSON serializes every integer and round-trips
// every diagnostic f64, so these comparisons include all observable state bits.
#[test]
fn frozen_small_v1_states_and_reports_remain_bit_identical() {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/perf1-small-v1.json")).unwrap();
    let states = fixture["states"].as_array().unwrap();
    let mut env = Environment::load_json(&serde_json::to_vec(&states[0]).unwrap()).unwrap();
    assert_eq!(env.air_model().wind_z_m_s.to_bits(), (-0.0_f64).to_bits());
    for day in 1..states.len() {
        let report = env.advance_day(forcing(&env, day as u64)).unwrap();
        let expected = Environment::load_json(&serde_json::to_vec(&states[day]).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_vec(&env).unwrap(),
            serde_json::to_vec(&expected).unwrap(),
            "state day {day}"
        );
        assert_eq!(
            report_bytes(&report),
            serde_json::to_vec(&fixture["reports"][day - 1]).unwrap(),
            "report day {day}"
        );
        let packed = env.save_json().unwrap();
        let restored = Environment::load_json(&packed).unwrap();
        assert_eq!(
            serde_json::to_vec(&env).unwrap(),
            serde_json::to_vec(&restored).unwrap()
        );
        assert_eq!(packed, restored.save_json().unwrap());
    }
}
#[test]
fn frozen_full_region_states_and_reports_remain_bit_identical() {
    let expected: Vec<(u64, String, String)> =
        serde_json::from_slice(include_bytes!("../fixtures/perf1-world-v1-hashes.json")).unwrap();
    let region = Region::generate(0x4348454d).unwrap();
    let mut env = Environment::from_region(region.truth()).unwrap();
    for (day, state_hash, report_hash) in expected {
        let report = env.advance_day(forcing(&env, day)).unwrap();
        assert_eq!(
            hash(&serde_json::to_vec(&env).unwrap()),
            state_hash,
            "state day {day}"
        );
        assert_eq!(
            hash(&report_bytes(&report)),
            report_hash,
            "report day {day}"
        );
        assert!(env.conservation_audit().unwrap().balanced);
    }
    let packed = env.save_json().unwrap();
    assert!(packed.len() < 5_000_000, "{} bytes", packed.len());
    let mut restored = Environment::load_json(&packed).unwrap();
    assert_eq!(
        serde_json::to_vec(&env).unwrap(),
        serde_json::to_vec(&restored).unwrap()
    );
    assert_eq!(packed, restored.save_json().unwrap());
    assert_eq!(
        env.advance_day(forcing(&env, 16)).unwrap(),
        restored.advance_day(forcing(&restored, 16)).unwrap()
    );
    assert_eq!(
        serde_json::to_vec(&env).unwrap(),
        serde_json::to_vec(&restored).unwrap()
    );
}

/// Records `fixtures/perf1-world-v1-hashes.json` (BAL3: re-recorded after the
/// reach holdup rule; days 1-5 keep their pre-PERF1 values). Prints the
/// fixture; with PERF1_WORLD_DUMP=<dir> also writes each day's state.
/// Run: cargo test -p chemifacta-environment --test perf1 -- --ignored record
#[test]
#[ignore]
fn record_full_region_hashes() {
    let region = Region::generate(0x4348454d).unwrap();
    let mut env = Environment::from_region(region.truth()).unwrap();
    let dump = std::env::var("PERF1_WORLD_DUMP").ok();
    let mut rows = Vec::new();
    for day in 1..=15u64 {
        let report = env.advance_day(forcing(&env, day)).unwrap();
        let state = serde_json::to_vec(&env).unwrap();
        if let Some(dir) = &dump {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(format!("{dir}/state-{day}.json"), &state).unwrap();
        }
        rows.push((day, hash(&state), hash(&report_bytes(&report))));
    }
    println!("{}", serde_json::to_string(&rows).unwrap());
}

fn packed_small() -> serde_json::Value {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/perf1-small-v1.json")).unwrap();
    let env = Environment::load_json(&serde_json::to_vec(&fixture["states"][1]).unwrap()).unwrap();
    // The version 2 rows (still read; W4 writes version 3 columns).
    serde_json::from_slice(&env.save_json_v2().unwrap()).unwrap()
}
fn columns_small() -> (Environment, serde_json::Value) {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/perf1-small-v1.json")).unwrap();
    let env = Environment::load_json(&serde_json::to_vec(&fixture["states"][1]).unwrap()).unwrap();
    let value = serde_json::from_slice(&env.save_json().unwrap()).unwrap();
    (env, value)
}

#[test]
fn column_archive_round_trips_both_versions_and_rejects_corruption() {
    let (env, original) = columns_small();
    assert_eq!(original["version"], 3);
    // v2 -> v3 -> v2 is byte-identical, and both versions load to the same state.
    let v2 = env.save_json_v2().unwrap();
    let from_v2 = Environment::load_json(&v2).unwrap();
    let v3 = from_v2.save_json().unwrap();
    assert_eq!(v3, env.save_json().unwrap());
    let from_v3 = Environment::load_json(&v3).unwrap();
    assert_eq!(from_v3, from_v2);
    assert_eq!(from_v3.save_json_v2().unwrap(), v2);
    let mut v = original.clone();
    v["version"] = 99.into();
    assert_eq!(
        Environment::load_json(&serde_json::to_vec(&v).unwrap()).unwrap_err(),
        Error::SaveVersion
    );
    let text = |v: &serde_json::Value, column: &str| {
        v["state"]["nodes"][column]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    // Code text: a digit outside the alphabet, a missing digit, an extra code.
    for column in ["stock", "annual", "downstream"] {
        let t = text(&original, column);
        for bad in [format!("*{}", &t[1..]), t[1..].to_owned(), format!("{t}A")] {
            let mut v = original.clone();
            v["state"]["nodes"][column]["text"] = bad.into();
            rejected(&v);
        }
        let mut v = original.clone();
        v["state"]["nodes"][column]["width"] = 9.into();
        rejected(&v);
        let mut v = original.clone();
        v["state"]["nodes"][column]["values"] = serde_json::json!([]);
        rejected(&v);
    }
    // A code that points at a missing stock / an out-of-range downstream node.
    let mut v = original.clone();
    v["state"]["nodes"]["stock"]["values"][0] = u32::MAX.into();
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"]["downstream"]["values"][0] = 1_000_000.into();
    rejected(&v);
    // Runs: zero count, longer than the table, a step on a single value,
    // a column of a different length, a duplicate id.
    for (table, column) in [("nodes", "x"), ("land", "stock"), ("surfaces", "area")] {
        for run in [
            serde_json::json!([[0, 0, 0]]),
            serde_json::json!([[u32::MAX, 0, 0]]),
            serde_json::json!([[1, 0, 5]]),
        ] {
            let mut v = original.clone();
            v["state"][table][column] = run;
            rejected(&v);
        }
    }
    let mut v = original.clone();
    let first = v["state"]["land"]["id"][0].clone();
    v["state"]["land"]["id"].as_array_mut().unwrap().push(first);
    rejected(&v);
    let mut v = original.clone();
    v["state"]["surfaces"]["wet"] = serde_json::json!([[1, 2, 0]]);
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"]["kind"] = serde_json::json!([[1, 99, 0]]);
    rejected(&v);
    // Stock text: noncanonical quantity, missing pair separator, bad chemical.
    for bad in ["0=01", "0=0", "0", "99999=5", "0=1;0=1", "0=1;", "x=1"] {
        let mut v = original.clone();
        v["state"]["stocks"][0] = bad.into();
        rejected(&v);
    }
    let mut v = original.clone();
    let row = v["state"]["stocks"][0].clone();
    v["state"]["stocks"].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"]["unexpected"] = true.into();
    rejected(&v);
    // The audited mass balance still guards the column archive.
    let mut v = original;
    v["state"]["ledger"][0] = v["state"]["initial"].clone();
    rejected(&v);
}
fn rejected(value: &serde_json::Value) {
    assert!(Environment::load_json(&serde_json::to_vec(value).unwrap()).is_err());
}

#[test]
fn packed_dictionary_shape_references_quantities_and_bits_are_validated() {
    let original = packed_small();
    assert_eq!(original["version"], 2);
    let mut v = original.clone();
    v["version"] = 99.into();
    assert_eq!(
        Environment::load_json(&serde_json::to_vec(&v).unwrap()).unwrap_err(),
        Error::SaveVersion
    );
    let mut v = original.clone();
    v["state"]["nodes"][0][5] = u32::MAX.into();
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"][0][4] = u32::MAX.into();
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"][0][3] = u32::MAX.into();
    rejected(&v);
    let mut v = original.clone();
    let row = v["state"]["nodes"][0].clone();
    v["state"]["nodes"].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    let row = v["state"]["land"][0].clone();
    v["state"]["land"].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    v["state"]["nodes"][0]
        .as_array_mut()
        .unwrap()
        .push(0.into());
    rejected(&v);
    let mut v = original.clone();
    v["state"]["stocks"][0][0][0] = u32::MAX.into();
    rejected(&v);
    for quantity in ["0", "01", "-1", "340282366920938463463374607431768211456"] {
        let mut v = original.clone();
        v["state"]["stocks"][0][0][1] = quantity.into();
        rejected(&v);
    }
    let mut v = original.clone();
    let row = v["state"]["stocks"][0][0].clone();
    v["state"]["stocks"][0].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    let row = v["state"]["stocks"][0].clone();
    v["state"]["stocks"].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    let row = v["state"]["chemicals"][0].clone();
    v["state"]["chemicals"].as_array_mut().unwrap().push(row);
    rejected(&v);
    let mut v = original.clone();
    v["state"]["chemicals"][0]["formula"] = "OH2".into();
    rejected(&v);
    let mut v = original.clone();
    v["state"]["surfaces"][0][4] = 9.into();
    rejected(&v);
    for bits in [
        "0",
        "xyz",
        "7ff0000000000000",
        "7ff8000000000001",
        "FFFFFFFFFFFFFFFF",
    ] {
        let mut v = original.clone();
        v["state"]["air_bits"][0] = bits.into();
        rejected(&v);
    }
    let mut v = original.clone();
    v["state"]["last_plumes"][0][4] = "7ff0000000000000".into();
    rejected(&v);
    let mut v = original.clone();
    v["state"]["unrecognized"] = true.into();
    rejected(&v);
    let mut v = original.clone();
    v["unexpected"] = true.into();
    rejected(&v);
    let mut v = original;
    v["state"]["ledger"][0] = v["state"]["initial"].clone();
    rejected(&v);
}

#[test]
fn packed_grid_runs_are_bounded_and_validated_before_expansion() {
    let mut original = packed_small();
    original["state"]["world_grid"] =
        serde_json::json!({"side":3,"spacing_m":10,"water":[[9,1,0]],"land":[[9,null,0]]});
    Environment::load_json(&serde_json::to_vec(&original).unwrap()).unwrap();
    for run in [
        serde_json::json!([0, 0, 0]),
        serde_json::json!([u32::MAX, 0, 0]),
        serde_json::json!([9, null, 0]),
        serde_json::json!([9, 0, i64::MAX]),
        serde_json::json!([9, 0, -1]),
        serde_json::json!([9, u32::MAX, 0]),
        serde_json::json!([8, 0, 0]),
    ] {
        let mut v = original.clone();
        v["state"]["world_grid"]["water"] = serde_json::json!([run]);
        rejected(&v);
    }
    let mut v = original.clone();
    v["state"]["world_grid"]["land"] = serde_json::json!([[9, null, 1]]);
    rejected(&v);
    let mut v = original;
    v["state"]["world_grid"]["side"] = u32::MAX.into();
    rejected(&v);
}

#[test]
fn maximum_u128_and_negative_zero_survive_both_formats_and_clone_isolation() {
    let mut model = AirModel::bundled().unwrap();
    model.wind_z_m_s = -0.0;
    let env = Environment::new(
        0,
        vec![WaterNode {
            id: 1,
            position: Point { x_m: 0, z_m: 0 },
            downstream: None,
            kind: WaterKind::Reach,
            stock: Stock::default(),
            annual_input: Stock::default(),
        }],
        vec![LandCell {
            id: 1,
            position: Point { x_m: 0, z_m: 0 },
            stock: Stock::new([chemical("CaS", Phase::Solid, u128::MAX)]).unwrap(),
        }],
        vec![],
        vec![],
        model,
    )
    .unwrap();
    let old = serde_json::to_vec(&serde_json::json!({"version":1,"state":env})).unwrap();
    let mut migrated = Environment::load_json(&old).unwrap();
    let packed = migrated.save_json().unwrap();
    let restored = Environment::load_json(&packed).unwrap();
    assert_eq!(
        restored.land_cells()[&1].stock.total().unwrap().0,
        u128::MAX
    );
    assert_eq!(
        restored.air_model().wind_z_m_s.to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(
        serde_json::to_vec(&env).unwrap(),
        serde_json::to_vec(&restored).unwrap()
    );
    // Materialize public map and fingerprint caches, then mutate the clone.
    assert_eq!(migrated.land_cells()[&1].stock.entries().len(), 1);
    let original = serde_json::to_vec(&migrated).unwrap();
    let mut clone = migrated.clone();
    let bad = DayForcing {
        day: 1,
        emissions: vec![Emission {
            day: 1,
            facility_id: 1,
            port: "overflow".into(),
            position: Point { x_m: 0, z_m: 0 },
            release: Release::Land(1),
            stock: Stock::new([chemical("CaS", Phase::Solid, 1)]).unwrap(),
        }],
        rain_mm_day: 0.0,
        withdrawals_liters: BTreeMap::new(),
    };
    assert_eq!(clone.advance_day(bad).unwrap_err(), Error::Overflow);
    assert_eq!(original, serde_json::to_vec(&clone).unwrap());
    migrated
        .advance_day(DayForcing {
            day: 1,
            emissions: vec![],
            rain_mm_day: -0.0,
            withdrawals_liters: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(clone.day(), 0);
    assert_eq!(migrated.day(), 1);
}

#[test]
fn original_intermediate_overflow_boundaries_remain_atomic() {
    let node = WaterNode {
        id: 1,
        position: Point { x_m: 0, z_m: 0 },
        downstream: None,
        kind: WaterKind::Reach,
        stock: Stock::default(),
        annual_input: Stock::new([chemical("H2O", Phase::Liquid, u128::MAX)]).unwrap(),
    };
    let mut env = Environment::new(
        363,
        vec![node],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    let before = env.save_json().unwrap();
    assert_eq!(
        env.advance_day(DayForcing {
            day: 364,
            emissions: vec![],
            rain_mm_day: 0.0,
            withdrawals_liters: BTreeMap::new()
        })
        .unwrap_err(),
        Error::Overflow
    );
    assert_eq!(before, env.save_json().unwrap());

    let node = WaterNode {
        id: 1,
        position: Point { x_m: 0, z_m: 0 },
        downstream: None,
        kind: WaterKind::Reach,
        stock: Stock::water(u64::MAX),
        annual_input: Stock::default(),
    };
    let mut env = Environment::new(
        0,
        vec![node],
        vec![],
        vec![],
        vec![],
        AirModel::bundled().unwrap(),
    )
    .unwrap();
    let before = env.save_json().unwrap();
    // Taking the entire stock still executes the legacy checked m*water;
    // simplifying this to an unchecked move would change the rejection domain.
    assert_eq!(env.extract_water(1, u64::MAX).unwrap_err(), Error::Overflow);
    assert_eq!(before, env.save_json().unwrap());
}
