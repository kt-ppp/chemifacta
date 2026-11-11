use chemifacta_world::*;
use serde_json::{Value, json};

fn world() -> Region {
    Region::generate(0x4348_454d).unwrap()
}

fn protocol() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

fn sample(region: &mut Region, p: Position, id: u64) -> SurveyReport {
    region
        .sample_surface(p, Grams(1000), WaterLiters(10))
        .unwrap()
        .analyse(SurveyId(id), protocol())
        .unwrap()
}

fn ground(region: &Region, geology: Option<Geology>) -> Position {
    let terrain = region.truth().terrain();
    terrain
        .cells()
        .filter(|&c| geology.is_none_or(|g| terrain.geology_at(c) == Some(g)))
        .filter_map(|c| terrain.position(c))
        .find(|&p| matches!(region.surface_target(p), Ok(SurveyTarget::Surface(_))))
        .unwrap()
}

fn river_position(region: &Region) -> Position {
    region
        .truth()
        .rivers()
        .iter()
        .flat_map(|r| &r.path)
        .filter_map(|&c| region.truth().terrain().position(c))
        .find(|&p| matches!(region.surface_target(p), Ok(SurveyTarget::River(_))))
        .unwrap()
}

#[test]
fn arbitrary_in_region_positions_sample_without_knowledge_or_stock_teleportation() {
    let mut region = world();
    let before = region.truth().deposits().to_vec();
    let extent = region.truth().terrain().extent_m();
    let mut id = 0;
    for x in [0, 123, 4567, 14093, 19999, 26789, 39999, extent] {
        for z in [0, 319, 7654, 18001, 22007, 34567, 39999, extent] {
            id += 1;
            let p = Position { x_m: x, z_m: z };
            let report = sample(&mut region, p, id);
            assert_eq!(report.area.center, p);
            assert_eq!(report.area.radius_m, 0);
            assert!(
                report
                    .measurements
                    .iter()
                    .all(|m| m.estimate.absolute_uncertainty > 0)
            );
            assert!(region.knowledge().reports().is_empty());
        }
    }
    // This fixed arbitrary grid did not visit any of the small ore footprints.
    assert_eq!(region.truth().deposits(), before);
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn every_background_geology_has_observed_composition_but_no_deposit_discovery() {
    let mut region = world();
    let deposits = region.truth().deposits().to_vec();
    for (i, geology) in [
        Geology::Evaporite,
        Geology::Alluvium,
        Geology::CarbonateHills,
        Geology::CoalBearingSediments,
        Geology::Sandstone,
        Geology::Volcanic,
    ]
    .into_iter()
    .enumerate()
    {
        let p = ground(&region, Some(geology));
        let report = sample(&mut region, p, i as u64 + 1);
        assert!(matches!(report.target, SurveyTarget::Surface(_)));
        assert_eq!(report.surface, Some(SurfaceObservation::Ground(geology)));
        assert!(
            report
                .measurements
                .iter()
                .all(|m| matches!(m.property, Property::MassFractionPpm(_)))
        );
        region.apply_survey(report).unwrap();
    }
    assert_eq!(region.truth().deposits(), deposits);
    assert!(
        region
            .knowledge()
            .reports()
            .iter()
            .all(|r| !matches!(r.target, SurveyTarget::Deposit(_)))
    );
    let ledger = region.truth().ledger();
    assert_eq!(ledger.surface_solids_in.total().unwrap(), Grams(6000));
    assert_eq!(ledger.surface_solids_in, ledger.surface_solids_extracted);
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn footprint_boundary_reveals_only_ore_grade_and_preserves_requested_point() {
    let mut region = world();
    let deposit = region.truth().deposits()[0].clone();
    let boundary = Position {
        x_m: deposit.position.x_m + deposit.surface_radius_m,
        z_m: deposit.position.z_m,
    };
    let outside = Position {
        x_m: boundary.x_m + 1,
        z_m: boundary.z_m,
    };
    assert!(deposit.contains_surface(boundary));
    assert!(!deposit.contains_surface(outside));
    assert_eq!(
        region.surface_target(boundary).unwrap(),
        SurveyTarget::Deposit(deposit.id)
    );
    assert!(matches!(
        region.surface_target(outside),
        Ok(SurveyTarget::Surface(_))
    ));
    let report = sample(&mut region, boundary, 1);
    assert_eq!(report.target, SurveyTarget::Deposit(deposit.id));
    assert_eq!(
        report.surface,
        Some(SurfaceObservation::Ore(deposit.mineral))
    );
    assert_eq!(report.area.center, boundary);
    assert!(
        report
            .measurements
            .iter()
            .all(|m| matches!(m.property, Property::MassFractionPpm(_)))
    );
    assert_eq!(
        deposit.remaining().unwrap().0 - region.truth().deposits()[0].remaining().unwrap().0,
        1000
    );
    region.apply_survey(report).unwrap();
    assert!(
        region
            .knowledge()
            .estimate(SurveyTarget::Deposit(deposit.id), Property::DepthMm)
            .is_none()
    );
    assert!(
        region
            .knowledge()
            .estimate(
                SurveyTarget::Deposit(deposit.id),
                Property::ResourceMassGrams
            )
            .is_none()
    );
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn exhausted_footprint_returns_background_and_nearly_exhausted_yields_final_aliquot() {
    let mut region = world();
    let deposit = region.truth().deposits()[0].clone();
    region
        .extract_ore(deposit.id, Grams(deposit.remaining().unwrap().0 - 1))
        .unwrap();
    let last = sample(&mut region, deposit.position, 1);
    assert!(matches!(last.surface, Some(SurfaceObservation::Ore(_))));
    let background = sample(&mut region, deposit.position, 2);
    assert!(matches!(
        background.surface,
        Some(SurfaceObservation::Ground(_))
    ));
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn lake_and_river_report_quantized_dissolved_equivalents_without_duplicate_reservoirs() {
    let mut region = world();
    let p = region
        .truth()
        .terrain()
        .position(region.truth().lakes()[0].minimum)
        .unwrap();
    let lake_before = region.truth().lakes()[0].stock.water;
    let lake_report = sample(&mut region, p, 1);
    assert_eq!(lake_report.surface, Some(SurfaceObservation::Water));
    assert_eq!(lake_report.target, SurveyTarget::Lake(LakeId(1)));
    assert_eq!(region.truth().lakes()[0].stock.water.0, lake_before.0 - 10);
    assert!(
        lake_report
            .measurements
            .iter()
            .any(|m| m.property == Property::DissolvedSaltMgPerWaterLiter)
    );
    assert!(
        lake_report
            .measurements
            .iter()
            .any(|m| matches!(m.property, Property::DissolvedComponentMgPerWaterLiter(_)))
    );
    let p = river_position(&region);
    let current_lake = region.truth().lakes()[0].clone();
    let river_report = sample(&mut region, p, 2);
    assert!(matches!(river_report.target, SurveyTarget::River(_)));
    assert_eq!(river_report.surface, Some(SurfaceObservation::Water));
    assert!(
        river_report
            .measurements
            .iter()
            .any(|m| m.property == Property::DissolvedSaltMgPerWaterLiter)
    );
    assert_eq!(region.truth().lakes()[0], current_lake);
    let ledger = region.truth().ledger();
    assert_eq!(ledger.river_samples_in.water, WaterLiters(10));
    assert_eq!(ledger.river_samples_in, ledger.river_samples_extracted);
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn delegated_water_uses_only_caller_owned_parcel_and_standalone_cannot_extract_it() {
    let mut region = world();
    let lake_p = region
        .truth()
        .terrain()
        .position(region.truth().lakes()[0].minimum)
        .unwrap();
    let river_p = river_position(&region);
    region.delegate_water().unwrap();
    let before = region.save_json().unwrap();
    for p in [lake_p, river_p] {
        assert!(
            region
                .sample_surface(p, Grams(1000), WaterLiters(10))
                .is_err()
        );
        assert_eq!(region.save_json().unwrap(), before);
        let parcel = WaterParcel {
            water: WaterLiters(10),
            salts: MassInventory::new([(Substance::NaCl, Grams(2))]).unwrap(),
        };
        let held = region.surface_water_sample(p, parcel).unwrap();
        let report = held.analyse(SurveyId(1), protocol()).unwrap();
        let m = report
            .measurements
            .iter()
            .find(|m| m.property == Property::DissolvedComponentMgPerWaterLiter(Substance::NaCl))
            .unwrap();
        assert!(m.estimate.interval().0 <= 200 && m.estimate.interval().1 >= 200);
        assert_eq!(region.save_json().unwrap(), before);
    }
    assert!(region.conservation_audit().unwrap().is_balanced());
}

#[test]
fn report_is_only_held_sample_evidence_and_never_hidden_truth() {
    let mut region = world();
    let p = ground(&region, Some(Geology::CarbonateHills));
    let held = region
        .sample_surface(p, Grams(1000), WaterLiters(10))
        .unwrap();
    let report = held.analyse(SurveyId(1), protocol()).unwrap();
    let wire = serde_json::to_value(&report).unwrap();
    let text = wire.to_string();
    for hidden in [
        "stock",
        "initial_stock",
        "depth_mm",
        "model_uncertainty_ppm",
        "surface_radius_m",
        "seed",
        "remaining",
    ] {
        assert!(!text.contains(hidden));
    }
    let mut knowledge = PlayerKnowledge::default();
    assert!(knowledge.reports().is_empty());
    knowledge.apply(report.clone()).unwrap();
    region.advance_day().unwrap();
    assert_eq!(report, held.analyse(SurveyId(1), protocol()).unwrap());
    let mut other_world = Region::generate(17).unwrap();
    // PlayerKnowledge has no world truth input; supplied evidence alone determines it.
    other_world.apply_survey(report).unwrap();
    assert_eq!(&knowledge, other_world.knowledge());
}

#[test]
fn new_and_legacy_v2_saves_roundtrip_and_continue_deterministically() {
    let mut region = world();
    let initial_bytes = region.save_json().unwrap();
    let mut legacy: Value = serde_json::from_slice(&initial_bytes).unwrap();
    let initial_text = std::str::from_utf8(&initial_bytes).unwrap();
    for default_only in [
        "surface_radius_m",
        "surface_solids_in",
        "surface_solids_extracted",
        "river_samples_in",
        "river_samples_extracted",
    ] {
        assert!(!initial_text.contains(default_only));
    }
    for d in legacy["region"]["truth"]["deposits"]
        .as_array_mut()
        .unwrap()
    {
        d.as_object_mut().unwrap().remove("surface_radius_m");
    }
    for key in [
        "surface_solids_in",
        "surface_solids_extracted",
        "river_samples_in",
        "river_samples_extracted",
    ] {
        legacy["region"]["truth"]["ledger"]
            .as_object_mut()
            .unwrap()
            .remove(key);
    }
    let restored = Region::load_json(&serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert_eq!(region, restored);
    assert_eq!(initial_bytes, restored.save_json().unwrap());
    for (id, p) in [
        (1, ground(&region, None)),
        (2, river_position(&region)),
        (3, region.truth().deposits()[0].position),
    ] {
        let held = region
            .sample_surface(p, Grams(1000), WaterLiters(10))
            .unwrap();
        let bytes = serde_json::to_vec(&held).unwrap();
        let restored: FieldSample = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(held, restored);
        region
            .apply_survey(held.analyse(SurveyId(id), protocol()).unwrap())
            .unwrap();
    }
    let bytes = region.save_json().unwrap();
    let mut resumed = Region::load_json(&bytes).unwrap();
    assert_eq!(bytes, resumed.save_json().unwrap());
    for _ in 0..7 {
        assert_eq!(
            region.advance_day().unwrap(),
            resumed.advance_day().unwrap()
        );
    }
    assert_eq!(region.save_json().unwrap(), resumed.save_json().unwrap());
}

#[test]
fn malformed_samples_reports_and_boundary_ledgers_are_rejected() {
    let mut region = world();
    let p = ground(&region, None);
    let held = region
        .sample_surface(p, Grams(1000), WaterLiters(10))
        .unwrap();
    let value = serde_json::to_value(&held).unwrap();
    for (key, bad) in [
        ("ore", json!({})),
        ("water", json!({"water": 1, "salts": {}})),
        ("surface", json!("Water")),
        ("surface", Value::Null),
        ("unexpected", json!(1)),
    ] {
        let mut broken = value.clone();
        broken[key] = bad;
        assert!(
            serde_json::from_value::<FieldSample>(broken).is_err(),
            "accepted {key}"
        );
    }
    let report = held.analyse(SurveyId(1), protocol()).unwrap();
    let mut bad = report.clone();
    bad.surface = Some(SurfaceObservation::Water);
    assert!(bad.validate().is_err());
    let mut bad = report.clone();
    bad.measurements[0].property = Property::DepthMm;
    assert!(bad.validate().is_err());
    let mut bad = report.clone();
    bad.area.center.x_m = region.truth().terrain().extent_m() + 1;
    assert!(region.apply_survey(bad).is_err());
    let mut bad = report;
    bad.target = SurveyTarget::River(u32::MAX);
    bad.surface = Some(SurfaceObservation::Water);
    bad.measurements[0].property = Property::DissolvedSaltMgPerWaterLiter;
    assert!(region.apply_survey(bad).is_err());
    let before = region.save_json().unwrap();
    let base: Value = serde_json::from_slice(&before).unwrap();
    for path in ["solid", "river", "footprint", "report"] {
        let mut malformed = base.clone();
        match path {
            "solid" => {
                malformed["region"]["truth"]["ledger"]["surface_solids_extracted"] =
                    json!({"SiO2": 1})
            }
            "river" => {
                malformed["region"]["truth"]["ledger"]["river_samples_extracted"] =
                    json!({"water": 1, "salts": {}})
            }
            "footprint" => {
                malformed["region"]["truth"]["deposits"][0]["surface_radius_m"] = json!(0)
            }
            "report" => {
                let mut bad = sample(&mut region, p, 55);
                bad.day = u64::MAX;
                malformed["region"]["knowledge"]["reports"] = json!([bad]);
            }
            _ => unreachable!(),
        }
        assert!(
            Region::load_json(&serde_json::to_vec(&malformed).unwrap()).is_err(),
            "accepted {path}"
        );
    }
}

#[test]
fn invalid_sampling_is_atomic_and_cannot_wrap_non_water() {
    let mut region = world();
    let p = ground(&region, None);
    let before = region.save_json().unwrap();
    for (p, solid, water) in [
        (Position { x_m: 40001, z_m: 1 }, 1000, 10),
        (p, 0, 10),
        (p, 1001, 10),
    ] {
        assert!(
            region
                .sample_surface(p, Grams(solid), WaterLiters(water))
                .is_err()
        );
        assert_eq!(region.save_json().unwrap(), before);
    }
    assert!(
        region
            .surface_water_sample(
                p,
                WaterParcel {
                    water: WaterLiters(10),
                    salts: MassInventory::default()
                }
            )
            .is_err()
    );
    let water_p = river_position(&region);
    assert!(
        region
            .sample_surface(water_p, Grams(1000), WaterLiters(0))
            .is_err()
    );
    assert!(
        region
            .surface_water_sample(water_p, WaterParcel::default())
            .is_err()
    );
    assert_eq!(region.save_json().unwrap(), before);
}
