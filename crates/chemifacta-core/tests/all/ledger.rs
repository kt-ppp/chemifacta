use chemifacta_core::{
    brine_data::BrineDatabase,
    element::ElementTable,
    high_temperature::HighTemperatureDatabase,
    ledger::{Kind, Ledger, LedgerStamp, Permission},
    thermo::ThermoDatabase,
};
#[test]
fn complete_names_bindings_permissions_and_unchanged_models() {
    let a = Ledger::builtin().unwrap();
    let b = Ledger::builtin().unwrap();
    assert!(a.shares_storage(&b));
    assert_eq!(
        a.records().filter(|r| r.id.starts_with("element.")).count(),
        118
    );
    assert_eq!(
        a.records()
            .filter(|r| r.id.starts_with("candidate."))
            .count(),
        1777
    );
    for r in a.records().filter(|r| r.id.starts_with("candidate.")) {
        assert!(!a.has_properties(&r.id));
        if r.kind == Kind::Alias {
            assert!(a.resolve(&r.id).is_some());
        }
    }
    let thermal = HighTemperatureDatabase::sulfuric_acid().unwrap();
    assert_eq!(thermal.iter().count(), 76);
    for e in thermal.iter() {
        let r = a.binding("thermo", &e.reference.id).unwrap();
        assert_eq!(a.legacy_species(&e.reference.species).unwrap().id, r.id);
    }
    for phase in BrineDatabase::builtin().unwrap().phases() {
        assert!(a.binding("brine_phase", &phase.id).is_some());
    }
    // New values come only from reviewed, cleared sources: the USGS B2131
    // tables, (FAT1b.2, ELEC2b) PHREEQC llnl.dat, (ORG1c) the public-domain
    // coal-tar, ethanol-water and heat tables checked against their page
    // images (docs/core/ORG1c.md), (ORG1e) the 1904 specific-gravity table and
    // (ELEC2b) the public domain ICT vol. VI conductivity tables and Allmand
    // 1912, and (ORG1d) the public-domain dyeing books and the CC BY madder
    // colour and fastness measurements (docs/core/ORG1d-1.md).
    for p in a.properties().filter(|p| !p.legacy) {
        assert_eq!(p.permission, Permission::Cleared);
        assert!(
            [
                "usgs-b2131",
                "usgs-phreeqc-llnl",
                "rayleigh-1902",
                "lunge-1909",
                "gardner-1915",
                "smithsonian-1921",
                // ORG1e: the hydrometer's gravity table.
                "smithsonian-1904",
                "ict-vol6-1929",
                "allmand-1912",
                // ORG1d.
                "hummel-1885",
                "matthews-1920",
                "abouelmaaty-2023",
                "cai-2021",
                "mesrar-2023",
                "sutlovic-2024",
                // HP1b: NASA Glenn coefficients, NBS Circulars 142 and 279
                // and the public domain ICT vols. I, III and VII.
                "nasa-tp-2002-211556",
                "nbs-circular-142",
                "nbs-circular-279",
                "ict-vol1-1926",
                "ict-vol3-1928",
                "ict-vol7-1930",
                // HP1e: the condensed NASA fits, NBS Circular 500 and the
                // nitric acid tables of ICT vol. III.
                "nasa-tp-2002-211556-condensed",
                "nbs-circular-500",
                "ict-vol3-1928-nitric",
                // PET1c: the petroleum yield tables, fire test, treatment,
                // pressing and retorting, checked against their page images
                // (docs/process/PET1c.md).
                "redwood-1913-v2",
                "peckham-1885",
                "bell-1923",
                // POLY1b: the latex analysis, vulcanisation table and
                // ebonites of Weber 1902, checked against their page images
                // (docs/core/POLY1b.md).
                "weber-1902",
                // HP1f: the coal synthesis gas tables of ICT vol. III, the
                // Ordnance Department's CO2 table and Greenwood's water gas,
                // checked against their page images (docs/process/HP1f-1.md).
                "ict-vol3-1928-gases",
                "us-ordnance-nitrogen-1922",
                "greenwood-industrial-gases-1919",
                // HP1f-2a: the oxygen-nitrogen and argon equilibria of ICT
                // vol. III pp.351-352, checked against their page images
                // (docs/process/HP1f-2.md).
                "ict-vol3-1928-air-vle",
                // HP1f-2b: C2H4, C2H6 and H2S critical points, vapour
                // pressures and aqueous Henry constants of ICT vol. III
                // (docs/process/HP1f-2.md).
                "ict-vol3-1928-coke-oven",
                // POLY1e: the washing loss of crude rubber (Pearson 1899),
                // the United States rubber boot industry of 1900 (census)
                // and the hard rubber business (Simpson 1900), checked
                // against their page images (docs/process/POLY1e.md).
                "pearson-1899",
                "us-census-1900-v9-rubber",
                "simpson-1900-rubber",
                // POLY1c: wood distillation, formalin, synthetic phenol,
                // phenolic resin (Bakelite) and casein plastic (Galalith),
                // checked against page images and public domain texts.
                "usda-bull-129",
                "usda-bull-508",
                "thorpe-1913-v5",
                "thorpe-1912-v1-carbolic",
                "rogers-1921",
                "us-tariff-1926",
                "baekeland-1909-942699",
                "baekeland-1909-942700",
                "baekeland-1909-942809",
                "ellis-1923",
                "nbs-tp-216",
                "usda-bull-661",
                "usda-bai-bull-156",
                "spitteler-1900-us646844",
                // POLY1d: sulfite and soda wood pulp, carbon disulfide synthesis
                // and safety, viscose rayon, cellophane and cuprammonium rayon.
                "usda-bull-620",
                "witham-1920",
                "usda-bull-80",
                "thorpe-1912-v1-cs2",
                "niosh-1977-cs2",
                "usgs-wsp-1330d",
                "brandenberger-1925-us1548864",
                "hartmann-1929-us1728565",
                "thorpe-1913-v4-silk",
                "nbs-rp-361",
                "nbs-rp-821",
                // FERM1: sugars, starch, alcoholic and acetic fermentation.
                "wiley-1910-bull130",
                "aoac-1912-bull107",
                "thorpe-1912-v1-ferm",
                "thorpe-1912-v2-ferm",
                "thorpe-1913-v5-sugar",
                "rogers-1921-ferm",
                // FERM2: medicinal chemicals.
                "usp9-1916",
                "thorpe-1912-v1-pharma",
                "thorpe-1912-v2-pharma",
                "thorpe-1912-v4-pharma",
                "barrowcliff-1921",
                // FERM2-2: sugar refining.
                "spencer-meade-1917",
                "thorpe-1913-v5-root-sugar",
                // FERM3: glue and gelatin, tuber starch, salting and pickling.
                "bogue-1922",
                "usp9-1916",
                "usda-chem-bull-58",
                "us-fisheries-1922-salt",
                "usda-farmers-bull-1438",
            ]
            .contains(&p.source.as_str()),
            "{}",
            p.id
        );
    }
    let hem = a.binding("l1", "hematite").unwrap();
    let old = ThermoDatabase::builtin().unwrap();
    let old = old.by_id("Fe2O3(hematite)");
    assert!(old.is_none()); // CH1a supplement owns this value.
    let props: Vec<_> = a
        .properties()
        .filter(|p| p.record == hem.id && p.quantity == "formation_enthalpy")
        .collect();
    assert!(props.len() >= 2);
    let els = ElementTable::builtin().unwrap();
    let species = chemifacta_core::species::Species::parse(
        "Fe2O3",
        chemifacta_core::species::Phase::Solid,
        &els,
    )
    .unwrap();
    let before = thermal
        .get(&species)
        .unwrap()
        .reference
        .enthalpy
        .as_ref()
        .unwrap()
        .value;
    assert_ne!(
        props
            .iter()
            .find(|p| p.source == "usgs-b2131")
            .unwrap()
            .values[0]
            .to_bits(),
        before.to_bits()
    );
}
#[test]
fn compatible_schema_accepts_different_content_but_rejects_future_and_unknown_versions() {
    let mut stamp = LedgerStamp::current();
    stamp.validate().unwrap();
    stamp.content_hash.push('0');
    stamp.validate().unwrap();
    stamp.content_hash = LedgerStamp::current().content_hash;
    for version in ["ledger-2", "ledger-999", "ledger-0", "unknown"] {
        stamp.version = version.into();
        assert!(stamp.validate().is_err(), "{version}");
    }
}

#[test]
fn unconfirmed_new_data_and_duplicate_ids_are_rejected() {
    let minimal = "schema_version = 1\n[[records]]\nid='x'\nname='x'\naliases=[]\nkind='family'\npriority='one'\ndomain='x'\nsource='missing'\n";
    assert!(Ledger::from_packs([minimal]).is_err());
    let packs: Vec<_> =
        std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/ledger"))
            .unwrap()
            .map(|p| std::fs::read_to_string(p.unwrap().path()).unwrap())
            .collect();
    let bad: Vec<_> = packs
        .iter()
        .map(|p| p.replace("permission = \"cleared\"", "permission = \"unconfirmed\""))
        .collect();
    assert!(Ledger::from_packs(bad.iter().map(String::as_str)).is_err());
    let double: Vec<_> = packs
        .iter()
        .chain(packs.iter())
        .map(String::as_str)
        .collect();
    assert!(Ledger::from_packs(double).is_err());
}

#[test]
fn candidates_match_the_reviewed_table_and_alias_cycles_fail() {
    let db = Ledger::builtin().unwrap();
    for line in include_str!("../../../../docs/core/LEDGER1a-classes.md").lines() {
        let fields: Vec<_> = line.split('|').collect();
        if fields.len() != 7 || !fields[1].starts_with(['C', 'A']) || !fields[1].contains('-') {
            continue;
        }
        let id = format!(
            "candidate.{}",
            fields[1].to_ascii_lowercase().replace('-', "_")
        );
        let r = db.get(&id).unwrap();
        assert_eq!(r.name, fields[2]);
        assert!(!r.domain.is_empty());
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/ledger/");
    let packs: Vec<_> = std::fs::read_dir(path)
        .unwrap()
        .map(|p| std::fs::read_to_string(p.unwrap().path()).unwrap())
        .collect();
    // Explicit self-cycle independent of which duplicate happens to be in a pack.
    let mut corrupt = packs.clone();
    corrupt.push("schema_version=1\n[[records]]\nid='cycle'\nname='cycle'\naliases=[]\nkind='alias'\npriority='duplicate'\ndomain='a'\nsource='project-candidates'\nduplicate_of='cycle'\n".into());
    assert!(Ledger::from_packs(corrupt.iter().map(String::as_str)).is_err());
}

#[test]
fn usgs_table_samples_respect_phase_ranges_and_never_invent_interpolation() {
    let ledger = Ledger::builtin().unwrap();
    let prop = ledger
        .properties()
        .find(|p| p.id == "usgs.quartz.enthalpy_increment")
        .unwrap();
    let mut conditions = chemifacta_core::provenance::Conditions::standard();
    conditions.temperature = chemifacta_core::units::Temperature(800.0);
    assert_eq!(prop.tabulated_at(conditions).unwrap(), Some(800.0 * 38.58));
    conditions.temperature = chemifacta_core::units::Temperature(750.0);
    assert_eq!(prop.tabulated_at(conditions).unwrap(), None);
    conditions.temperature = chemifacta_core::units::Temperature(900.0);
    assert!(prop.tabulated_at(conditions).is_err());
}
