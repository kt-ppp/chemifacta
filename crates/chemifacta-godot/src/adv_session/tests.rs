use super::*;

fn run(kind: Kind, steps: &str) -> (AdvFile, Lab) {
    let parsed = parse_steps(steps).expect("steps parse");
    let (_, stages) =
        work_on(kind, AdvFile::default(), None, &parsed).unwrap_or_else(|e| panic!("{e:?}"));
    let (file, lab) = restore(kind, stages.last().expect("a stage")).expect("archive replays");
    (file, lab.expect("a bench"))
}

fn state(kind: Kind, steps: &str) -> Value {
    let (file, lab) = run(kind, steps);
    public_state(kind, &file, Some(&lab))
}

/// The state names readings and looks only: no evaluation, composition or
/// concentration of anything on the bench.
fn closed(value: &Value) {
    let text = value.to_string();
    for word in [
        "formula",
        "mol",
        "Evaluation",
        "composition",
        "components",
        "\"truth\"",
    ] {
        assert!(!text.contains(word), "{word} in {text}");
    }
}

const LEAD: &str = r#"[
  {"kind":"la_acid","specific_gravity":1.25,"grams":900},
  {"kind":"la_paste","grid":"la-lead-sheet","grid_grams":200,"litharge":"la-litharge","litharge_grams":100},
  {"kind":"la_paste","grid":"la-lead-sheet","grid_grams":200,"litharge":"la-litharge","litharge_grams":100},
  {"kind":"la_assemble","negative":"auto:plate","negative_grams":300,"positive":"auto:plate","positive_grams":300,
   "acid":"auto:acid","acid_grams":600,"gap_mm":8},
  {"kind":"la_run","charge":true,"current_a":2,"hours":20,"temperature_c":25,"cutoff_v":0},
  {"kind":"la_run","charge":false,"current_a":2,"hours":20,"temperature_c":25,"cutoff_v":1.8},
  {"kind":"la_hydrometer","target":"auto:cell"},
  {"kind":"observe","target":"auto:cell"},
  {"kind":"disassemble","cell":"auto:cell"},
  {"kind":"la_titrate","lot":"auto:acid","grams":5}
]"#;

#[test]
fn lead_acid_work_runs_from_acid_to_titration() {
    let value = state(Kind::LeadAcid, LEAD);
    closed(&value);
    let batch = &value["bench"]["batches"][0];
    assert_eq!(batch["action"], "adv_charge");
    let entries = batch["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 10);
    let hydrometer = entries[6]["readings"][0]["value"].as_f64().unwrap();
    assert!(hydrometer > 1.1 && hydrometer < 1.35, "{hydrometer}");
}

#[test]
fn the_prepared_acid_reads_the_asked_gravity() {
    let value = state(
        Kind::LeadAcid,
        r#"[{"kind":"la_acid","specific_gravity":1.25,"grams":500},
            {"kind":"la_hydrometer","target":"auto:acid"}]"#,
    );
    let read = value["bench"]["batches"][0]["entries"][1]["readings"][0]["value"]
        .as_f64()
        .unwrap();
    assert!((read - 1.25).abs() < 0.02, "{read}");
}

const DRY: &str = r#"[
  {"kind":"dc_liquid","parts":[["lc-water",200],["lc-sal-ammoniac",50],["lc-zinc-chloride",20]]},
  {"kind":"dc_assemble","zinc":"lc-zinc","zinc_grams":100,"ore":"lc-ore","ore_grams":400,
   "carbon":"lc-carbon","carbon_grams":80,"liquid":"auto:liquid","liquid_grams":250},
  {"kind":"dc_run","load_ohm":10,"hours":2,"temperature_c":20,"cutoff_v":0},
  {"kind":"dc_rest","hours":12,"temperature_c":20},
  {"kind":"observe","target":"auto:cell"},
  {"kind":"dc_assay","lot":"lc-ore","grams":5}
]"#;

#[test]
fn dry_cell_work_runs() {
    let value = state(Kind::DryCell, DRY);
    closed(&value);
    assert_eq!(value["bench"]["batches"][0]["action"], "adv_discharge");
}

const NICKEL: &str = r#"[
  {"kind":"ni_roast","lot":"ni-ore","grams":1000,"temperature_c":627,"air_percent":70,"minutes":240},
  {"kind":"ni_smelt","calcine":"auto:calcine","grams":900,"minutes":120,
   "fluxes":[["ni-iron-ore",1000],["ni-limestone",450],["ni-charcoal",60]]},
  {"kind":"observe","target":"auto:matte"},
  {"kind":"ni_assay","lot":"auto:matte","grams":5}
]"#;

#[test]
fn nickel_furnace_work_runs() {
    let (file, lab) = run(Kind::Nickel, NICKEL);
    let value = public_state(Kind::Nickel, &file, Some(&lab));
    closed(&value);
    assert_eq!(value["bench"]["batches"][0]["action"], "ni_roast");
}

const IRON_CELL: &str = r#"[
  {"kind":"ni_assemble","hydroxide":"ni-hydroxide","hydroxide_grams":20,"conductor":"ni-graphite",
   "conductor_grams":5,"iron":"ni-iron-powder","iron_grams":30,"liquid":"ni-potash","liquid_grams":200},
  {"kind":"ni_run","charge":true,"current_a":0.3,"hours":20,"temperature_c":25,"limit_v":0},
  {"kind":"ni_run","charge":false,"current_a":0.3,"hours":20,"temperature_c":25,"limit_v":1.0},
  {"kind":"observe","target":"auto:cell"},
  {"kind":"disassemble","cell":"auto:cell"}
]"#;

#[test]
fn nickel_iron_cell_work_runs() {
    closed(&state(Kind::Nickel, IRON_CELL));
}

#[test]
fn a_refused_nickel_temperature_names_its_window() {
    let parsed = parse_steps(
        r#"[{"kind":"ni_roast","lot":"ni-ore","grams":100,"temperature_c":100,"air_percent":70,"minutes":60}]"#,
    )
    .unwrap();
    match work_on(Kind::Nickel, AdvFile::default(), None, &parsed) {
        Err(Fail::Window("nickel_roast_temperature", low, high)) => {
            assert_eq!((low, high), (500.0, 727.0));
        }
        other => panic!("{other:?}"),
    }
}

const PHOTO: &str = r#"[
  {"kind":"ph_dissolve","silver_grams":40,"acid_grams":125},
  {"kind":"ph_mix","parts":[["auto:nitrate",100],["ph-water",100]]},
  {"kind":"ph_coat","substrate":"paper","salt":"ph-salt","salt_grams":0.5,"silver":"auto:mix","silver_grams":2},
  {"kind":"ph_expose","sheet":"auto:paper","light":"shade","distance_m":1,"seconds":2,"wedge":true},
  {"kind":"ph_mix","parts":[["ph-copperas",100],["ph-water",50]]},
  {"kind":"ph_immerse","sheet":"auto:paper","bath":"auto:mix","minutes":5,"temperature_c":20},
  {"kind":"ph_mix","parts":[["ph-thiosulfate",100],["ph-water",50]]},
  {"kind":"ph_immerse","sheet":"auto:paper","bath":"auto:fix","minutes":15,"temperature_c":20},
  {"kind":"ph_density","sheet":"auto:paper","step":1},
  {"kind":"ph_density","sheet":"auto:paper","step":5},
  {"kind":"ph_density","sheet":"auto:paper","step":10},
  {"kind":"ph_weigh","sheet":"auto:paper"},
  {"kind":"observe","target":"auto:paper"}
]"#;

#[test]
fn photo_work_gives_a_curve_from_the_readings() {
    let value = state(Kind::Photo, PHOTO);
    closed(&value);
    let curve = &value["bench"]["curve"];
    assert!(curve["gamma"].is_number(), "{curve}");
    let fix = value["bench"]["lots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["tag"] == "fix")
        .unwrap();
    assert_eq!(fix["parts"], json!(["ph-thiosulfate", "ph-water"]));
    // A lot is named by what went into it, whatever it has since taken up.
    let mixes: Vec<&Value> = value["bench"]["lots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["tag"] == "mix")
        .map(|l| &l["parts"])
        .collect();
    assert!(
        mixes.contains(&&json!(["silver-nitrate", "ph-water"])),
        "{mixes:?}"
    );
    assert!(
        mixes.contains(&&json!(["ph-copperas", "ph-water"])),
        "{mixes:?}"
    );
}

#[test]
fn silver_mirror_and_recovery_work_runs() {
    closed(&state(
        Kind::Photo,
        r#"[
  {"kind":"ph_dissolve","silver_grams":40,"acid_grams":125},
  {"kind":"ph_mix","parts":[["auto:nitrate",40],["ph-ammonia",20],["ph-water",100]]},
  {"kind":"ph_mix","parts":[["auto:mix",100],["ph-formaldehyde",5],["ph-water",20]]},
  {"kind":"ph_mirror","liquid":"auto:mix","reducer":"formaldehyde","minutes":15,"temperature_c":20},
  {"kind":"ph_read_mirror","plate":"auto:glass"},
  {"kind":"ph_recover","bath":"auto:mix","iron_grams":5,"minutes":60,"temperature_c":20}
]"#,
    ));
}

const SILICON: &str = r#"[
  {"kind":"si_furnace","quartz":"si-quartz","quartz_grams":10000,"carbon":"si-coke","carbon_grams":3600,
   "power_kw":60,"hours":3,"temperature_c":1977},
  {"kind":"si_assay","sample":"auto:furnace-metal","grams":5,"lye_grams":500,"minutes":60,"temperature_c":90},
  {"kind":"si_chlorinate","sample":"auto:furnace-metal","grams":600,"chlorine":false,"reagent_grams":2400,
   "temperature_c":327,"minutes":120,"trap_c":0},
  {"kind":"si_rectify","feed":"auto:chloride","stages":15,"reflux":8,"power_kw":0.6,"condenser_c":2,
   "head_limits_c":[31,33],"hours":24},
  {"kind":"si_analyse","lot":"auto:column-cut","grams":5}
]"#;

#[test]
fn silicon_work_reports_how_the_runs_ended() {
    let value = state(Kind::Silicon, SILICON);
    closed(&value);
    let entries = value["bench"]["batches"][0]["entries"].as_array().unwrap();
    assert!(
        entries[0]["ending"]
            .as_str()
            .unwrap()
            .starts_with("furnace_")
    );
    assert!(
        entries[3]["ending"]
            .as_str()
            .unwrap()
            .starts_with("rectify_")
    );
}

#[test]
fn an_archive_of_another_bench_is_refused() {
    let (file, _) = run(Kind::DryCell, r#"[{"kind":"observe","target":"lc-ore"}]"#);
    let archive = serde_json::to_string(&file).unwrap();
    assert!(restore(Kind::Silicon, &archive).is_err());
    assert!(restore(Kind::DryCell, &archive).is_ok());
}

/// ADV1f-3S: bittern to a developed, fixed and read dry plate.
const DRY_PLATE: &str = r#"[
  {"kind":"dp_strip","bittern":"dp-bittern","bittern_grams":10000,"chlorine":"dp-chlorine","chlorine_grams":2.5,
   "water":"ph-water","water_grams":2000,"iron":"ph-iron","iron_grams":6},
  {"kind":"dp_salt","liquor":"auto:strip-liquor","potash":"dp-potash"},
  {"kind":"dp_assay","lot":"auto:kbr-salt","grams":0.5},
  {"kind":"ph_dissolve","silver_grams":20,"acid_grams":65},
  {"kind":"dp_emulsify","gelatin":"dp-gelatin","gelatin_grams":3,"bromide":"auto:kbr-salt","bromide_grams":3,
   "silver":"auto:nitrate","silver_grams":10,"water":"ph-water","water_grams":70,"temperature_c":45},
  {"kind":"dp_ripen","emulsion":"auto:emulsion","temperature_c":100,"hours":0.75},
  {"kind":"observe","target":"auto:emulsion"},
  {"kind":"dp_wash","emulsion":"auto:emulsion","water":"ph-water","water_grams":700,"minutes":150},
  {"kind":"dp_coat","emulsion":"auto:emulsion","grams":2},
  {"kind":"ph_expose","sheet":"auto:dry-plate","light":"candle","distance_m":1,"seconds":100,"wedge":true},
  {"kind":"ph_mix","parts":[["dp-oxalate",75],["ph-copperas",25]]},
  {"kind":"ph_immerse","sheet":"auto:dry-plate","bath":"auto:mix","minutes":5,"temperature_c":18},
  {"kind":"ph_mix","parts":[["ph-thiosulfate",100],["ph-water",50]]},
  {"kind":"ph_immerse","sheet":"auto:dry-plate","bath":"auto:fix","minutes":15,"temperature_c":18},
  {"kind":"ph_density","sheet":"auto:dry-plate","step":1},
  {"kind":"ph_density","sheet":"auto:dry-plate","step":5},
  {"kind":"ph_density","sheet":"auto:dry-plate","step":10},
  {"kind":"observe","target":"dp-bittern"}
]"#;

#[test]
fn dry_plate_work_runs_from_bittern_to_the_curve() {
    let value = state(Kind::Photo, DRY_PLATE);
    closed(&value);
    let bench = &value["bench"];
    assert_eq!(bench["curve"]["dry_plate"], true, "{}", bench["curve"]);
    let developer = bench["lots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["parts"] == json!(["dp-oxalate", "ph-copperas"]));
    assert!(developer.is_some(), "{}", bench["lots"]);
    let cells: Vec<&str> = bench["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert!(cells.contains(&"dry-plate") && cells.contains(&"emulsion"));
    // The salt's bromine and chlorine are named by the analysis only.
    let entries = bench["batches"][0]["entries"].as_array().unwrap();
    assert_eq!(entries[2]["readings"].as_array().unwrap().len(), 3);
    assert_eq!(entries[1]["readings"].as_array().unwrap().len(), 1);
}

/// The photographic bench of a save from before the dry-plate work.
fn older_photo_archive() -> String {
    let mut file = AdvFile::default();
    let mut live = Some(chemifacta_lab::photo::photo_lab(1).unwrap());
    file.experiment = live.as_ref().map(Lab::record);
    for step in parse_steps(PHOTO).unwrap() {
        run_step(Kind::Photo, &mut file, &mut live, &step).unwrap();
    }
    serde_json::to_string(&file).unwrap()
}

#[test]
fn an_older_photo_bench_stays_as_it_was_until_the_dry_plate_work_is_used() {
    let archive = older_photo_archive();
    let (file, lab) = restore(Kind::Photo, &archive).unwrap();
    assert_eq!(serde_json::to_string(&file).unwrap(), archive);
    let lab = lab.unwrap();
    assert!(!lab.has_dry_plate_work());
    // The supplies are offered although the bench does not hold them yet.
    let shown = public_state(Kind::Photo, &file, Some(&lab));
    assert!(
        shown["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["id"] == "dp-bittern")
    );
    // Paper work leaves it the ADV1c bench.
    let paper = parse_steps(r#"[{"kind":"observe","target":"auto:paper"}]"#).unwrap();
    let (_, stages) = work_on(Kind::Photo, file.clone(), Some(lab.clone()), &paper).unwrap();
    assert!(!stages[0].contains("\"earlier\""));

    let plate = parse_steps(DRY_PLATE).unwrap();
    let (before, stages) = work_on(Kind::Photo, file, Some(lab), &plate).unwrap();
    assert_eq!(before, archive);
    let (after, lab) = restore(Kind::Photo, stages.last().unwrap()).unwrap();
    assert!(lab.unwrap().has_dry_plate_work());
    let old: AdvFile = serde_json::from_str(&archive).unwrap();
    assert_eq!(after.earlier, old.experiment);
    // The research queue counts the new operations only, stage by stage.
    let checkpoints = chemifacta_research::work::checkpoints(&before, stages).unwrap();
    let counts: Vec<usize> = checkpoints.iter().map(|c| c.operations).collect();
    assert_eq!(counts, (1..=plate.len()).collect::<Vec<_>>());
}

#[test]
fn a_new_and_an_older_photo_bench_make_the_same_work_twice() {
    for start in [String::new(), older_photo_archive()] {
        let run = || {
            let (file, lab) = if start.is_empty() {
                (AdvFile::default(), None)
            } else {
                restore(Kind::Photo, &start).unwrap()
            };
            work_on(Kind::Photo, file, lab, &parse_steps(DRY_PLATE).unwrap())
                .unwrap()
                .1
        };
        assert_eq!(run(), run());
    }
}

#[test]
fn dry_plate_refusals_use_the_sentences_of_their_meaning() {
    let refused = |steps: &str| {
        let parsed = parse_steps(steps).unwrap();
        match work_on(Kind::Photo, AdvFile::default(), None, &parsed) {
            Err(Fail::Code(code)) => code,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        refused(
            r#"[{"kind":"ph_dissolve","silver_grams":20,"acid_grams":65},
               {"kind":"ph_mix","parts":[["auto:nitrate",10],["dp-oxalate",50]]}]"#
        ),
        "silver_oxalate"
    );
    assert_eq!(
        refused(
            r#"[{"kind":"dp_strip","bittern":"dp-bittern","bittern_grams":10000,"chlorine":"dp-chlorine",
                "chlorine_grams":2.5,"water":"ph-water","water_grams":2000,"iron":"ph-iron","iron_grams":0.1}]"#
        ),
        "short"
    );
    assert_eq!(
        refused(
            r#"[{"kind":"dp_strip","bittern":"dp-bittern","bittern_grams":100,"chlorine":"dp-chlorine",
                "chlorine_grams":0.02,"water":"ph-water","water_grams":20,"iron":"ph-iron","iron_grams":1}]"#
        ),
        "invalid_setting"
    );
}

const COPPER_WET: &str = r#"[
  {"kind":"cx_reduce","vitriol_ml":50,"rochelle_ml":20,"lye_ml":20,"sugar_ml":10,"temperature_c":95,"minutes":30},
  {"kind":"cx_filter","slurry":"auto:red"},
  {"kind":"observe","target":"auto:filter-solid"},
  {"kind":"cx_test","sample":"auto:filter-solid","reagent":"cx-hydrochloric","water_ml":60},
  {"kind":"cx_hydrogen","sample":"auto:filter-solid","grams":0.5,"temperature_c":450}
]"#;

#[test]
fn the_wet_way_ends_in_a_tube_test_and_a_weight_loss() {
    let value = state(Kind::Cuprous, COPPER_WET);
    closed(&value);
    let batch = &value["bench"]["batches"][0];
    assert_eq!(batch["action"], "cx_reduce");
    let entries = batch["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[2]["seen"][0]["view"]["CuprousLot"]["solid"], "Red");
    let signs = &entries[3]["seen"][0]["view"]["CopperTest"]["signs"];
    assert!(
        signs
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "WhiteOnDilution"),
        "{signs}"
    );
    let weights = entries[4]["readings"].as_array().unwrap();
    let (before, after) = (
        weights[0]["value"].as_f64().unwrap(),
        weights[1]["value"].as_f64().unwrap(),
    );
    let loss = 1.0 - after / before;
    assert!((loss - 0.112).abs() < 0.02, "{loss}");
}

#[test]
fn the_dry_way_fires_polishes_and_weighs_the_skin() {
    let value = state(
        Kind::Cuprous,
        r#"[{"kind":"cx_oxidize","plate":"cx-plate","temperature_c":1000,"minutes":10,"quench":true},
            {"kind":"observe","target":"cx-plate"},
            {"kind":"cx_polish","plate":"cx-plate"},
            {"kind":"cx_weigh","lot":"auto:skin"}]"#,
    );
    closed(&value);
    let batch = &value["bench"]["batches"][0];
    assert_eq!(batch["action"], "cx_oxidize");
    assert_eq!(
        batch["entries"][1]["seen"][0]["view"]["CuprousLot"]["solid"],
        "Black"
    );
}

#[test]
fn copper_refusals_name_their_reason() {
    let refuse = |steps: &str| match work_on(
        Kind::Cuprous,
        AdvFile::default(),
        None,
        &parse_steps(steps).unwrap(),
    ) {
        Err(Fail::Code(code)) => (code, None),
        Err(Fail::Window(code, low, high)) => (code, Some((low, high))),
        other => panic!("{:?}", other.map(|_| "worked")),
    };
    let fire = |celsius: f64, minutes: f64| {
        format!(
            r#"[{{"kind":"cx_oxidize","plate":"cx-plate","temperature_c":{celsius},"minutes":{minutes},"quench":true}}]"#
        )
    };
    assert_eq!(
        refuse(&fire(400.0, 10.0)),
        ("copper_temperature", Some((500.0, 1082.0)))
    );
    assert_eq!(refuse(&fire(1000.0, 300.0)), ("copper_time", None));
    assert_eq!(
        refuse(r#"[{"kind":"cx_polish","plate":"cx-plate"}]"#),
        ("copper_no_oxide", None)
    );
    assert_eq!(
        refuse(
            r#"[{"kind":"cx_reduce","vitriol_ml":50,"rochelle_ml":20,"lye_ml":20,"sugar_ml":10,"temperature_c":110,"minutes":10}]"#
        ),
        ("copper_temperature", Some((10.0, 100.0)))
    );
    assert_eq!(
        refuse(
            r#"[{"kind":"cx_reduce","vitriol_ml":0,"rochelle_ml":20,"lye_ml":20,"sugar_ml":10,"temperature_c":80,"minutes":10}]"#
        ),
        ("short", None)
    );
}

/// FIX5: salted hide to packed photographic gelatin on the glue bench.
const HOME_GELATIN: &str = r#"[
  {"kind":"pv_wash","stock":"pv-hide","water_grams":200000},
  {"kind":"pv_lime","stock":"pv-hide","lime":"pv-lime","lime_grams":2000,"water_grams":60000,"temperature_c":10,"days":60},
  {"kind":"pv_delime","stock":"pv-hide","acid":"pv-acid","acid_grams":4000,"water_grams":400000},
  {"kind":"pv_wash","stock":"pv-hide","water_grams":400000},
  {"kind":"pv_boil","stock":"pv-hide","water_grams":50000,"temperature_c":60,"hours":6},
  {"kind":"pv_clarify","liquor":"auto:liquor","acid":"pv-phosphoric","acid_grams":0},
  {"kind":"pv_clarify","liquor":"auto:liquor","acid":"pv-phosphoric","acid_grams":0},
  {"kind":"pv_evaporate","liquor":"auto:liquor","solids_percent":30,"temperature_c":55},
  {"kind":"pv_dry_gelatin","jelly":"auto:liquor","temperature_c":18},
  {"kind":"pv_pack","sheets":"auto:liquor"}
]"#;

#[test]
fn home_made_gelatin_is_carried_to_the_plate_bench_and_used() {
    let (mut file, lab) = run(Kind::Provisions, HOME_GELATIN);
    let mut lab = Some(lab);
    let id = steps::lot_id(Kind::Provisions, lab.as_ref().unwrap(), "auto:gelatin").unwrap();
    let lot = lab.as_ref().unwrap().state().lots[&id].clone();
    let (mut photo, mut photo_lab) = (AdvFile::default(), None);
    let refused = |result: Result<Carried, Fail>| match result {
        Err(Fail::Code(code)) => code,
        _ => panic!("carried"),
    };
    // A bench whose model does not have it, and a supply jar.
    assert_eq!(
        refused(carry(
            (Kind::Provisions, &mut file, &mut lab),
            (Kind::Silicon, &mut AdvFile::default(), &mut None),
            &id,
        )),
        "unsupported"
    );
    assert_eq!(
        refused(carry(
            (Kind::Provisions, &mut file, &mut lab),
            (Kind::Photo, &mut photo, &mut photo_lab),
            "pv-lime",
        )),
        "invalid_setting"
    );
    let carried = carry(
        (Kind::Provisions, &mut file, &mut lab),
        (Kind::Photo, &mut photo, &mut photo_lab),
        &id,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    // Nothing is changed until the work is delivered.
    assert_eq!(carried.before, serde_json::to_string(&file).unwrap());
    assert_eq!(carried.peer_before, serde_json::to_string(&photo).unwrap());
    let (_, gone) = restore(Kind::Provisions, &carried.after).unwrap();
    assert!(!gone.unwrap().state().lots.contains_key(&id));
    let (arrived_file, arrived) = restore(Kind::Photo, &carried.peer_after).unwrap();
    let arrived = arrived.unwrap();
    let moved = steps::lot_id(Kind::Photo, &arrived, "auto:moved").unwrap();
    assert_eq!(arrived.state().lots[&moved], lot);
    // The emulsion is made in it.
    let emulsion = DRY_PLATE.replace(
        "\"gelatin\":\"dp-gelatin\"",
        &format!("\"gelatin\":\"{moved}\""),
    );
    let steps = parse_steps(&emulsion).unwrap();
    let (_, stages) = work_on(Kind::Photo, arrived_file, Some(arrived), &steps[..5])
        .unwrap_or_else(|e| panic!("{e:?}"));
    let (_, used) = restore(Kind::Photo, stages.last().unwrap()).unwrap();
    let used = used.unwrap();
    let left = used.state().lots[&moved].mass_kg(elements()).unwrap();
    let whole = lot.mass_kg(elements()).unwrap();
    assert!((whole - left - 0.003).abs() < 1e-9, "{whole} {left}");
}
