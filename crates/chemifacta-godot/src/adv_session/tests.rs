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
