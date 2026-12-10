use chemifacta_world::*;

fn world() -> Region {
    Region::generate(0x4348_454d).expect("valid bundled world")
}

fn protocol() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

fn report(id: u64, value: u64, uncertainty: u64) -> SurveyReport {
    SurveyReport {
        id: SurveyId(id),
        target: SurveyTarget::Deposit(DepositId(1)),
        area: SurveyArea {
            center: Position {
                x_m: 5000,
                z_m: 5000,
            },
            radius_m: 500,
        },
        day: id,
        method: SurveyMethod::DrillingEstimate,
        measurements: vec![Measurement {
            property: Property::ResourceMassGrams,
            estimate: Estimate {
                value,
                absolute_uncertainty: uncertainty,
            },
        }],
        surface: None,
    }
}

#[test]
fn same_seed_is_bit_identical_and_different_seed_changes_world() {
    let a = world();
    let b = world();
    let c = Region::generate(2).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    assert_ne!(
        a.truth().terrain().elevations_mm(),
        c.truth().terrain().elevations_mm()
    );
    assert_ne!(a.truth().deposits(), c.truth().deposits());
    assert_eq!(a.truth().terrain().extent_m(), 40_000);
    assert_eq!(a.truth().terrain().elevations_mm().len(), 161 * 161);
}

#[test]
fn all_seeded_basins_are_closed_and_rivers_descend() {
    for seed in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 63, 1024, u64::MAX] {
        let region = Region::generate(seed).unwrap();
        let truth = region.truth();
        let terrain = truth.terrain();
        let lake = &truth.lakes()[0];
        assert_eq!(terrain.minimum().unwrap(), lake.minimum);
        let floor = terrain.elevation_mm(lake.minimum).unwrap();
        assert!(terrain.spill_elevation_mm().unwrap() > floor);
        let geometry = terrain.lake_geometry(lake.stock.water).unwrap();
        assert!(geometry.surface_elevation_mm > floor);
        assert!(geometry.surface_elevation_mm < geometry.spill_elevation_mm);
        assert_eq!(terrain.geology_at(lake.minimum), Some(Geology::Evaporite));
        for cell in terrain.cells() {
            if cell == lake.minimum {
                assert_eq!(terrain.downstream(cell), None);
            } else {
                let next = terrain
                    .downstream(cell)
                    .expect("every nonminimum cell is routed");
                assert!(terrain.elevation_mm(next).unwrap() < terrain.elevation_mm(cell).unwrap());
            }
        }
        for river in truth.rivers() {
            assert_eq!(river.path.last(), Some(&lake.minimum));
            for pair in river.path.windows(2) {
                assert!(
                    terrain.elevation_mm(pair[1]).unwrap() < terrain.elevation_mm(pair[0]).unwrap()
                );
                assert_eq!(terrain.downstream(pair[0]), Some(pair[1]));
            }
        }
    }
}

#[test]
fn deposits_follow_geology_and_have_finite_compositions() {
    let region = world();
    for d in region.truth().deposits() {
        let cell = region.truth().terrain().cell_at(d.position).unwrap();
        let expected = match d.mineral {
            Mineral::Limestone => Geology::CarbonateHills,
            Mineral::Coal => Geology::CoalBearingSediments,
            Mineral::NativeSulfur => Geology::Volcanic,
            Mineral::Hematite | Mineral::Pyrolusite => Geology::Sandstone,
            Mineral::Pyrite => Geology::CoalBearingSediments,
            Mineral::Pumice | Mineral::Atacamite | Mineral::Chalcopyrite | Mineral::Millerite => {
                Geology::Volcanic
            }
            Mineral::Clay
            | Mineral::RiverSand
            | Mineral::Nitratine
            | Mineral::Monazite
            | Mineral::CassiteriteSand => Geology::Alluvium,
            Mineral::Borax => Geology::Evaporite,
            Mineral::Galena | Mineral::Uraninite | Mineral::Bauxite | Mineral::Sphalerite => {
                Geology::CarbonateHills
            }
            Mineral::Cassiterite | Mineral::Pegmatite => Geology::Granite,
            Mineral::Cinnabar | Mineral::Acanthite => Geology::Volcanic,
        };
        assert_eq!(region.truth().terrain().geology_at(cell), Some(expected));
        assert!(d.grade_ppm().unwrap() > 0);
        assert!(d.grade_ppm().unwrap() < 1_000_000);
        assert!(d.remaining().unwrap().0 > 0);
        if d.mineral == Mineral::Coal {
            assert!(d.depth_mm > 0);
        }
    }
}

#[test]
fn initial_salts_depend_on_catchment_and_evaporation() {
    let c = GenerationConfig::bundled().unwrap();
    let a = Region::generate_with(7, &c).unwrap();
    let b = Region::generate_with(
        7,
        &GenerationConfig {
            annual_evaporation_mm: 2000,
            ..c.clone()
        },
    )
    .unwrap();
    let c = Region::generate_with(
        7,
        &GenerationConfig {
            annual_precipitation_mm: 400,
            ..c
        },
    )
    .unwrap();
    assert_eq!(a.truth().terrain(), b.truth().terrain());
    assert!(
        b.truth().lakes()[0].stock.salts.total().unwrap().0
            > a.truth().lakes()[0].stock.salts.total().unwrap().0
    );
    assert!(
        c.truth().lakes()[0].stock.salts.total().unwrap().0
            < a.truth().lakes()[0].stock.salts.total().unwrap().0
    );
    assert!(
        a.truth().rivers()[0]
            .weathering_mg_per_liter
            .contains_key(&Substance::CaCl2)
    );
}

#[test]
fn every_ore_gram_and_component_is_conserved_even_for_tiny_withdrawals() {
    let mut region = world();
    let id = region.truth().deposits()[0].id;
    let initial = region.truth().deposits()[0].stock.clone();
    let mut removed = std::collections::BTreeMap::<Substance, u64>::new();
    for amount in [1, 2, 3, 7, 1000, 999_999] {
        let taken = region.extract_ore(id, Grams(amount)).unwrap();
        assert_eq!(taken.total().unwrap(), Grams(amount));
        for (&s, m) in taken.components() {
            *removed.entry(s).or_default() += m.0;
        }
    }
    let remaining = &region.truth().deposits()[0].stock;
    for (&s, m) in initial.components() {
        assert_eq!(
            m.0,
            remaining.amount(s).0 + removed.get(&s).copied().unwrap_or(0)
        );
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
    let all = region.truth().deposits()[0].remaining().unwrap();
    assert_eq!(region.extract_ore(id, all).unwrap().total().unwrap(), all);
    assert_eq!(region.truth().deposits()[0].remaining().unwrap(), Grams(0));
    assert_eq!(
        region.extract_ore(id, Grams(1)),
        Err(WorldError::Insufficient)
    );
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn brine_extraction_preserves_solvent_and_each_salt() {
    let mut region = world();
    let id = region.truth().lakes()[0].id;
    let initial = region.truth().lakes()[0].stock.clone();
    let parcel = region.extract_brine(id, WaterLiters(123_457)).unwrap();
    let after = &region.truth().lakes()[0].stock;
    assert_eq!(initial.water.0, after.water.0 + parcel.water.0);
    assert_eq!(
        initial.total_mass().unwrap().0,
        after.total_mass().unwrap().0 + parcel.total_mass().unwrap().0
    );
    for (&s, m) in initial.salts.components() {
        assert_eq!(m.0, after.salts.amount(s).0 + parcel.salts.amount(s).0);
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn invalid_extractions_are_atomic_and_zero_is_noop() {
    let mut region = world();
    let original = region.save_json().unwrap();
    assert!(region.extract_ore(DepositId(1), Grams(u64::MAX)).is_err());
    assert!(
        region
            .extract_brine(LakeId(1), WaterLiters(u64::MAX))
            .is_err()
    );
    assert!(region.sample_ore(DepositId(1), Grams(0)).is_err());
    assert!(region.sample_brine(LakeId(1), WaterLiters(0)).is_err());
    assert!(region.extract_ore(DepositId(99), Grams(1)).is_err());
    region.extract_ore(DepositId(1), Grams(0)).unwrap();
    region.extract_brine(LakeId(1), WaterLiters(0)).unwrap();
    assert_eq!(original, region.save_json().unwrap());
}

#[test]
fn lake_day_balance_is_exact_and_evaporation_retains_salts() {
    let mut region = world();
    for _ in 0..40 {
        let report = region.advance_day().unwrap();
        let b = &report.lakes[0];
        assert_eq!(
            b.before.water.0 + b.runoff.water.0 + b.precipitation.0,
            b.after.water.0 + b.evaporation.0 + b.spill.water.0
        );
        for (&s, m) in b.before.salts.components() {
            assert_eq!(
                m.0 + b.runoff.salts.amount(s).0,
                b.after.salts.amount(s).0 + b.spill.salts.amount(s).0
            );
        }
        assert!(b.evaporation.0 > 0);
        assert!(region.conservation_audit().unwrap().is_balanced());
    }
}

#[test]
fn annual_runoff_and_solute_rounding_remainders_are_retained() {
    let mut region = world();
    let annual_rain = region.truth().climate().annual_precipitation_mm;
    let mut water = vec![0_u64; region.truth().rivers().len()];
    let mut salts = vec![0_u64; region.truth().rivers().len()];
    for _ in 0..365 {
        region.advance_day().unwrap();
        for (i, r) in region.truth().rivers().iter().enumerate() {
            water[i] += r.last_daily_flow.water.0;
            salts[i] += r.last_daily_flow.salts.amount(Substance::NaCl).0;
        }
    }
    for (i, r) in region.truth().rivers().iter().enumerate() {
        assert_eq!(
            water[i],
            (u128::from(r.catchment_area_m2)
                * u128::from(annual_rain)
                * u128::from(r.runoff_per_mille)
                / 1000) as u64
        );
        assert_eq!(
            salts[i],
            water[i] * u64::from(r.weathering_mg_per_liter[&Substance::NaCl]) / 1000
        );
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn dry_lake_never_goes_negative_or_loses_salts() {
    let mut region = world();
    let id = region.truth().lakes()[0].id;
    let amount = region.truth().lakes()[0].stock.water;
    region.extract_brine(id, WaterLiters(amount.0 - 1)).unwrap();
    for _ in 0..50 {
        region.advance_day().unwrap();
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
    // Force a completely dry starting lake; zero-area evaporation still permits
    // new upstream runoff, so a lake can refill independently of being viewed.
    let amount = region.truth().lakes()[0].stock.water;
    region.extract_brine(id, amount).unwrap();
    let day = region.advance_day().unwrap();
    assert_eq!(day.lakes[0].before.water, WaterLiters(0));
    assert!(day.lakes[0].after.water.0 > 0);
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn spill_exports_water_and_salts_without_creation() {
    // Conservation-consistent near-full fixture; a wet day overtops the rim.
    let mut region = world();
    let geometry = region
        .truth()
        .terrain()
        .lake_geometry(WaterLiters(0))
        .unwrap();
    let capacity = geometry.capacity.0;
    let area = region
        .truth()
        .terrain()
        .lake_geometry(WaterLiters(capacity))
        .unwrap()
        .surface_area_m2;
    let catchment = u64::from(region.truth().terrain().extent_m()).pow(2) - area;
    let mut json: serde_json::Value = serde_json::from_slice(&region.save_json().unwrap()).unwrap();
    json["region"]["truth"]["lakes"][0]["stock"]["water"] = capacity.into();
    json["region"]["truth"]["lakes"][0]["initial_stock"]["water"] = capacity.into();
    json["region"]["truth"]["climate"]["annual_precipitation_mm"] = 5000.into();
    json["region"]["truth"]["climate"]["annual_evaporation_mm"] = 0.into();
    for i in 0..region.truth().rivers().len() {
        json["region"]["truth"]["rivers"][i]["catchment_area_m2"] =
            (catchment / region.truth().rivers().len() as u64).into();
    }
    region = Region::load_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    let day = region.advance_day().unwrap();
    let balance = &day.lakes[0];
    assert!(balance.spill.water.0 > 0);
    assert_eq!(
        balance.before.water.0 + balance.precipitation.0 + balance.runoff.water.0,
        balance.after.water.0 + balance.spill.water.0 + balance.evaporation.0
    );
    assert!(region.truth().ledger().water_spilled.0 > 0);
    assert!(region.truth().ledger().salts_spilled.total().unwrap().0 > 0);
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn knowledge_changes_only_from_reports_and_never_learns_true_reserves() {
    let mut a = world();
    let mut b = Region::generate(99).unwrap();
    assert_eq!(a.knowledge(), b.knowledge());
    assert!(a.knowledge().reports().is_empty());
    let property = Property::ResourceMassGrams;
    let target = SurveyTarget::Deposit(DepositId(1));
    assert!(a.knowledge().estimate(target, property).is_none());
    let made_up = report(1, 123_000, 90_000);
    a.apply_survey(made_up.clone()).unwrap();
    b.apply_survey(made_up).unwrap();
    assert_eq!(a.knowledge(), b.knowledge());
    assert_eq!(
        a.knowledge().estimate(target, property).unwrap().value,
        123_000
    );
    assert_ne!(a.truth().deposits()[0].remaining().unwrap().0, 123_000);
    let knowledge = a.knowledge().clone();
    a.extract_ore(DepositId(1), Grams(500_000)).unwrap();
    a.advance_day().unwrap();
    assert_eq!(&knowledge, a.knowledge());
    a.apply_survey(report(2, 120_000, 10_000)).unwrap();
    assert_eq!(
        a.knowledge()
            .estimate(target, property)
            .unwrap()
            .absolute_uncertainty,
        10_000
    );
    assert_eq!(a.knowledge().reports().len(), 2);
    assert_eq!(a.knowledge().surveyed_areas().count(), 2);
}

#[test]
fn sampling_debits_stocks_but_analysis_only_reveals_sample_measurements() {
    let mut region = world();
    let id = region.truth().deposits()[0].id;
    let before = region.truth().deposits()[0].remaining().unwrap();
    let grade = u64::from(region.truth().deposits()[0].grade_ppm().unwrap());
    let sample = region.sample_ore(id, Grams(1_000_000)).unwrap();
    assert_eq!(
        before.0 - region.truth().deposits()[0].remaining().unwrap().0,
        1_000_000
    );
    assert!(region.knowledge().reports().is_empty());
    let assay = sample.analyse(SurveyId(7), protocol()).unwrap();
    assert!(
        assay
            .measurements
            .iter()
            .all(|m| m.property != Property::ResourceMassGrams && m.property != Property::DepthMm)
    );
    region.apply_survey(assay).unwrap();
    let interval = region
        .knowledge()
        .estimate(
            SurveyTarget::Deposit(id),
            Property::MassFractionPpm(Substance::CaCO3),
        )
        .unwrap()
        .interval();
    assert!(grade >= interval.0 && grade <= interval.1);
    let sample = region.sample_brine(LakeId(1), WaterLiters(1000)).unwrap();
    region
        .apply_survey(sample.analyse(SurveyId(8), protocol()).unwrap())
        .unwrap();
    assert!(
        region
            .knowledge()
            .estimate(
                SurveyTarget::Lake(LakeId(1)),
                Property::BulkSaltMgPerWaterLiter
            )
            .is_some()
    );
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn invalid_surveys_do_not_change_knowledge() {
    let mut knowledge = PlayerKnowledge::default();
    knowledge.apply(report(1, 100, 10)).unwrap();
    let before = knowledge.clone();
    assert!(knowledge.apply(report(1, 200, 10)).is_err());
    assert!(knowledge.apply(report(2, u64::MAX, 1)).is_err());
    let mut invalid = report(3, 100, 10);
    invalid.measurements.clear();
    assert!(knowledge.apply(invalid).is_err());
    assert_eq!(knowledge, before);
    knowledge.apply(report(3, 300, 10)).unwrap();
    knowledge.apply(report(2, 200, 10)).unwrap();
    assert_eq!(
        knowledge
            .estimate(
                SurveyTarget::Deposit(DepositId(1)),
                Property::ResourceMassGrams
            )
            .unwrap()
            .value,
        300
    );
}

#[test]
fn save_restore_continues_bit_identically_with_remainders_and_knowledge() {
    let mut a = world();
    a.extract_brine(LakeId(1), WaterLiters(123)).unwrap();
    a.extract_ore(DepositId(2), Grams(456)).unwrap();
    a.apply_survey(report(1, 123_000, 5000)).unwrap();
    for _ in 0..17 {
        a.advance_day().unwrap();
    }
    let bytes = a.save_json().unwrap();
    let mut b = Region::load_json(&bytes).unwrap();
    assert_eq!(a, b);
    assert_eq!(bytes, b.save_json().unwrap());
    for _ in 0..100 {
        assert_eq!(a.advance_day().unwrap(), b.advance_day().unwrap());
    }
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
}

#[test]
fn malformed_saves_are_errors_and_version_is_checked() {
    let region = world();
    let bytes = region.save_json().unwrap();
    for cutoff in [0, 1, 2, 50, bytes.len() / 2, bytes.len() - 1] {
        assert!(Region::load_json(&bytes[..cutoff]).is_err());
    }
    for replacement in [serde_json::json!(0), serde_json::json!(u32::MAX)] {
        let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        json["region"]["truth"]["terrain"]["side"] = replacement;
        assert!(Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err());
    }
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["version"] = 999.into();
    assert_eq!(
        Region::load_json(&serde_json::to_vec(&json).unwrap()),
        Err(WorldError::SaveVersion)
    );
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["region"]["truth"]["lakes"][0]["stock"]["water"] = 1.into();
    assert!(Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err());
    // Version 2 (pre-W4) cell list: a downstream cell outside the grid.
    let mut json: serde_json::Value =
        serde_json::from_slice(&region.save_json_legacy().unwrap()).unwrap();
    json["region"]["truth"]["terrain"]["downstream"][0] =
        serde_json::json!({"x":u32::MAX,"z":u32::MAX});
    assert!(Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err());
    // Version 3 codes: a step off the grid, a nonadjacent step, a code
    // outside the alphabet, a missing code, a wrong geology column length.
    for (column, path, value) in [
        ("downstream", "values", serde_json::json!([[-1, -1]])),
        ("downstream", "values", serde_json::json!([[2, 0]])),
        ("downstream", "text", serde_json::json!("*")),
        ("downstream", "text", serde_json::json!("")),
        ("geology", "text", serde_json::json!("AAA")),
    ] {
        let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let codes = &mut json["region"]["truth"]["terrain"][column];
        if path == "values" {
            codes["values"] = value;
            codes["text"] = serde_json::json!("A".repeat(161 * 161));
        } else {
            codes[path] = value;
        }
        assert!(
            Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err(),
            "{column} {path}"
        );
    }
    // A river step that leaves its channel.
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["region"]["truth"]["rivers"][0]["path"]["steps"]["values"][0] = serde_json::json!([5, 5]);
    assert!(Region::load_json(&serde_json::to_vec(&json).unwrap()).is_err());
}

#[test]
fn exhausted_day_counter_is_atomic() {
    let mut json: serde_json::Value =
        serde_json::from_slice(&world().save_json().unwrap()).unwrap();
    json["region"]["truth"]["day"] = u64::MAX.into();
    let mut region = Region::load_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    let before = region.save_json().unwrap();
    assert_eq!(region.advance_day(), Err(WorldError::Overflow));
    assert_eq!(before, region.save_json().unwrap());
}

#[test]
fn sites_and_facilities_have_valid_persistent_positions() {
    let mut region = world();
    let position = region.truth().cities()[0].position;
    region
        .place_site(Site {
            id: SiteId(2),
            position,
            kind: SiteKind::PilotPlant,
            facility_ids: vec![],
        })
        .unwrap();
    region
        .place_facility(Facility {
            id: 44,
            site: SiteId(2),
            position,
        })
        .unwrap();
    assert_eq!(region.truth().sites()[1].facility_ids, vec![44]);
    let before = region.save_json().unwrap();
    assert!(
        region
            .place_facility(Facility {
                id: 45,
                site: SiteId(99),
                position
            })
            .is_err()
    );
    assert!(
        region
            .place_facility(Facility {
                id: 44,
                site: SiteId(2),
                position
            })
            .is_err()
    );
    assert!(
        region
            .place_site(Site {
                id: SiteId(3),
                position: Position { x_m: 40001, z_m: 0 },
                kind: SiteKind::IndustrialPlant,
                facility_ids: vec![]
            })
            .is_err()
    );
    let underwater = region
        .truth()
        .terrain()
        .position(region.truth().lakes()[0].minimum)
        .unwrap();
    assert!(
        region
            .place_site(Site {
                id: SiteId(3),
                position: underwater,
                kind: SiteKind::FieldStation,
                facility_ids: vec![]
            })
            .is_err()
    );
    assert_eq!(before, region.save_json().unwrap());
    assert_eq!(region, Region::load_json(&before).unwrap());
}

#[test]
fn invalid_generation_parameters_return_errors_without_panics() {
    let base = GenerationConfig::bundled().unwrap();
    for side in [0, 1, 96, 98, 258, u32::MAX] {
        assert!(
            Region::generate_with(
                1,
                &GenerationConfig {
                    side,
                    ..base.clone()
                }
            )
            .is_err()
        );
    }
    assert!(GenerationConfig::from_toml("side=0").is_err());
    assert!(
        Region::generate_with(
            1,
            &GenerationConfig {
                annual_precipitation_mm: 0,
                ..base.clone()
            }
        )
        .is_err()
    );
    assert!(
        Region::generate_with(
            1,
            &GenerationConfig {
                noise_amplitude_mm: u32::MAX,
                ..base
            }
        )
        .is_err()
    );
}

#[test]
fn supported_parameter_extremes_are_checked_and_deterministic() {
    let c = GenerationConfig {
        side: 257,
        spacing_m: 1000,
        floor_elevation_mm: 2_000_000,
        ring_slope_mm: 20_000,
        quadratic_slope_mm: 100,
        noise_amplitude_mm: 19999,
        initial_lake_depth_mm: 70_000,
        annual_precipitation_mm: 50,
        annual_evaporation_mm: 2500,
        runoff_per_mille: 100,
        ..GenerationConfig::bundled().unwrap()
    };
    let mut region = Region::generate_with(u64::MAX, &c).unwrap();
    region.advance_day().unwrap();
    assert!(region.conservation_audit().unwrap().is_balanced());
    assert_eq!(
        region,
        Region::load_json(&region.save_json().unwrap()).unwrap()
    );
}

#[test]
fn seasonal_temperature_is_periodic_and_bounded() {
    let region = world();
    let c = region.truth().climate();
    for day in 0..364 {
        let t = c.temperature_millikelvin(day);
        assert!(t >= c.mean_temperature_millikelvin - c.seasonal_temperature_amplitude_millikelvin);
        assert!(t <= c.mean_temperature_millikelvin + c.seasonal_temperature_amplitude_millikelvin);
        assert_eq!(t, c.temperature_millikelvin(day + 364));
    }
}

#[test]
fn inventory_overflow_is_reported() {
    assert!(
        MassInventory::new([(Substance::C, Grams(u64::MAX)), (Substance::C, Grams(1))]).is_err()
    );
    assert!(
        MassInventory::new([(Substance::C, Grams(u64::MAX)), (Substance::S, Grams(1))]).is_err()
    );
    assert!(
        WaterParcel {
            water: WaterLiters(u64::MAX),
            salts: MassInventory::default()
        }
        .total_mass()
        .is_err()
    );
}

#[test]
fn catchments_partition_the_geographic_drainage_tree() {
    let region = world();
    let terrain = region.truth().terrain();
    let lake = &region.truth().lakes()[0];
    let surface = terrain.lake_geometry(lake.initial_stock.water).unwrap();
    let rivers = region.truth().rivers();
    let mut areas = vec![0_u64; rivers.len()];
    for cell in terrain
        .cells()
        .filter(|&c| terrain.elevation_mm(c).unwrap() >= surface.surface_elevation_mm)
    {
        let mut cursor = cell;
        while let Some(next) = terrain.downstream(cursor) {
            if next == lake.minimum {
                break;
            }
            cursor = next;
        }
        let branch = rivers
            .iter()
            .position(|r| r.catchment_outlet == cursor)
            .unwrap();
        let x_weight = if cell.x == 0 || cell.x + 1 == terrain.side() {
            1
        } else {
            2
        };
        let z_weight = if cell.z == 0 || cell.z + 1 == terrain.side() {
            1
        } else {
            2
        };
        areas[branch] += u64::from(terrain.spacing_m()).pow(2) * x_weight * z_weight;
    }
    for (i, river) in rivers.iter().enumerate() {
        assert!(river.catchment_area_m2.abs_diff(areas[i] / 4) <= 1);
    }
    assert_eq!(
        rivers.iter().map(|r| r.catchment_area_m2).sum::<u64>() + surface.surface_area_m2,
        u64::from(terrain.extent_m()).pow(2)
    );
}

#[test]
fn complete_evaporation_preserves_nonvolatile_salts() {
    let mut region = world();
    let stock = region.truth().lakes()[0].stock.clone();
    region
        .extract_brine(LakeId(1), WaterLiters(stock.water.0 - 1))
        .unwrap();
    let salts = region.truth().lakes()[0].stock.salts.clone();
    assert!(salts.total().unwrap().0 > 0);
    let mut json: serde_json::Value = serde_json::from_slice(&region.save_json().unwrap()).unwrap();
    json["region"]["truth"]["climate"]["annual_precipitation_mm"] = 0.into();
    for i in 0..region.truth().rivers().len() {
        json["region"]["truth"]["rivers"][i]["runoff_per_mille"] = 0.into();
    }
    region = Region::load_json(&serde_json::to_vec(&json).unwrap()).unwrap();
    let balance = region.advance_day().unwrap().lakes.remove(0);
    assert_eq!(balance.evaporation, WaterLiters(1));
    assert_eq!(balance.after.water, WaterLiters(0));
    assert_eq!(balance.after.salts, salts);
    assert_eq!(
        region.extract_brine(LakeId(1), WaterLiters(1)),
        Err(WorldError::Insufficient)
    );
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn landscape_has_fault_relief_branching_channels_and_a_wide_dry_playa() {
    let region = Region::generate(8141).unwrap();
    let t = region.truth().terrain();
    let min = *t.elevations_mm().iter().min().unwrap();
    let max = *t.elevations_mm().iter().max().unwrap();
    assert!((1_000_000..3_000_000).contains(&(max - min)));
    let lake = t
        .lake_geometry(region.truth().lakes()[0].stock.water)
        .unwrap();
    let dry_playa = t
        .cells()
        .filter(|&c| {
            t.geology_at(c) == Some(Geology::Evaporite)
                && t.elevation_mm(c).unwrap() >= lake.surface_elevation_mm
        })
        .count() as u64
        * u64::from(t.spacing_m()).pow(2);
    assert!(dry_playa > lake.surface_area_m2 * 10);
    let edges: std::collections::BTreeSet<_> = region
        .truth()
        .rivers()
        .iter()
        .flat_map(|r| r.path.windows(2).map(|p| (p[0], p[1])))
        .collect();
    assert!(edges.len() as u64 * u64::from(t.spacing_m()) > 300_000);
    let mut junctions = std::collections::BTreeMap::<Cell, u32>::new();
    for (_, to) in edges {
        *junctions.entry(to).or_default() += 1;
    }
    assert!(junctions.values().filter(|&&n| n > 1).count() >= 10);
    // At least one hundred model cells have >20% slopes: broad visible relief,
    // rather than only a distant high point and display-only noise.
    let scarps = t
        .cells()
        .filter(|&c| {
            t.downstream(c).is_some_and(|n| {
                t.elevation_mm(c).unwrap() - t.elevation_mm(n).unwrap() > t.spacing_m() * 200
            })
        })
        .count();
    assert!(scarps > 100);
    let city = region.truth().cities()[0].position;
    let nearest_river = region
        .truth()
        .rivers()
        .iter()
        .flat_map(|r| &r.path)
        .map(|&c| t.position(c).unwrap())
        .map(|p| {
            u64::from(p.x_m.abs_diff(city.x_m)).pow(2) + u64::from(p.z_m.abs_diff(city.z_m)).pow(2)
        })
        .min()
        .unwrap();
    assert!(
        nearest_river <= 1500 * 1500,
        "aggregated town centre must remain near a real river"
    );
}

#[test]
fn initial_lake_footprint_matches_the_annual_water_budget() {
    let mut region = Region::generate(8141).unwrap();
    let t = region.truth().terrain();
    let area = t
        .lake_geometry(region.truth().lakes()[0].stock.water)
        .unwrap()
        .surface_area_m2;
    let climate = region.truth().climate();
    let p = u64::from(climate.annual_precipitation_mm);
    let e = u64::from(climate.annual_evaporation_mm);
    let r = u64::from(GenerationConfig::bundled().unwrap().runoff_per_mille);
    let equilibrium = u64::from(t.extent_m()).pow(2) * p * r / ((e - p) * 1000 + p * r);
    assert!(area.abs_diff(equilibrium) <= 4 * u64::from(t.spacing_m()).pow(2));
    let initial = region.truth().lakes()[0].stock.water.0;
    for _ in 0..365 {
        region.advance_day().unwrap();
    }
    let after = region.truth().lakes()[0].stock.water.0;
    assert!(
        after.abs_diff(initial) < initial / 20,
        "initial={initial}, after={after}"
    );
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn v1_regions_are_rejected_without_implicitly_regenerating() {
    let region = world();
    let mut saved: serde_json::Value =
        serde_json::from_slice(&region.save_json().unwrap()).unwrap();
    assert_eq!(saved["version"], 3);
    saved["version"] = 1.into();
    assert_eq!(
        Region::load_json(&serde_json::to_vec(&saved).unwrap()),
        Err(WorldError::SaveVersion)
    );
    // Version 2 (pre-W4 columns) still loads to the same region.
    let legacy = region.save_json_legacy().unwrap();
    let mut legacy_json: serde_json::Value = serde_json::from_slice(&legacy).unwrap();
    assert_eq!(legacy_json["version"], 2);
    let loaded = Region::load_json(&legacy).unwrap();
    assert_eq!(loaded, region);
    assert_eq!(loaded.save_json().unwrap(), region.save_json().unwrap());
    assert_eq!(loaded.save_json_legacy().unwrap(), legacy);
    legacy_json["version"] = 1.into();
    assert_eq!(
        Region::load_json(&serde_json::to_vec(&legacy_json).unwrap()),
        Err(WorldError::SaveVersion)
    );
}

#[test]
fn optional_125_m_sampling_keeps_the_same_extent_and_basin_location() {
    let coarse = Region::generate(8141).unwrap();
    let config = GenerationConfig {
        side: 321,
        spacing_m: 125,
        ..GenerationConfig::bundled().unwrap()
    };
    let fine = Region::generate_with(8141, &config).unwrap();
    let a = coarse.truth().terrain();
    let b = fine.truth().terrain();
    assert_eq!(a.extent_m(), b.extent_m());
    assert_eq!(
        a.position(a.minimum().unwrap()),
        b.position(b.minimum().unwrap())
    );
    assert!(
        a.elevations_mm()
            .iter()
            .max()
            .unwrap()
            .abs_diff(*b.elevations_mm().iter().max().unwrap())
            < 150_000
    );
    assert!(fine.conservation_audit().unwrap().is_balanced());
}
