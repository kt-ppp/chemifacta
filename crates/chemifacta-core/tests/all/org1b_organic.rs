use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    ledger::{
        BondStereo, Evidence, GraphAtom, GraphBond, Kind, Ledger, LedgerStamp, MolecularGraph,
        Permission, Priority,
    },
    metallurgy::lot::{Component as MetComponent, Lot as MetLot},
    organic::{
        AtomMapEntry, ConversionSpec, EnergyAudit, IsolatedYieldSpec, OrganicComponent,
        OrganicError, OrganicLot, PathwaySelectivity, ReactionCatalogEntry, ReactionClass,
        ReactionHypothesis, ReactionObservationScope, ReactionPathway, ReactionResponse,
        ReactionRunConditions, ReactionScale, RefusalReason, ReportedValue, ResponseModelKind,
        SignedStoichiometryTerm, SpeciesRef, UNIDENTIFIED_ORGANIC_RESIDUE_RECORD,
        VerifiedReactionRecord, VerifiedReactionRegistry, YieldBasis, YieldDenominator,
    },
    provenance::Range,
    species::{Phase, Species},
};

const FIRST_TWELVE_ORGANIC_KEYS: [(&str, &str, &str, i32, &str); 12] = [
    ("benzene", "substance.benzene", "C6H6", 0, "CHEBI:16716"),
    ("toluene", "substance.toluene", "C7H8", 0, "CHEBI:17578"),
    (
        "naphthalene",
        "substance.naphthalene",
        "C10H8",
        0,
        "CHEBI:16482",
    ),
    (
        "anthracene",
        "substance.anthracene",
        "C14H10",
        0,
        "CHEBI:35298",
    ),
    ("phenol", "substance.phenol", "C6H6O", 0, "CHEBI:15882"),
    ("methanol", "substance.methanol", "CH4O", 0, "CHEBI:17790"),
    (
        "acetic_acid",
        "substance.acetic_acid",
        "C2H4O2",
        0,
        "CHEBI:15366",
    ),
    ("acetone", "substance.acetone", "C3H6O", 0, "CHEBI:15347"),
    ("aniline", "substance.aniline", "C6H7N", 0, "CHEBI:17296"),
    (
        "nitrobenzene",
        "substance.nitrobenzene",
        "C6H5NO2",
        0,
        "CHEBI:27798",
    ),
    (
        "alizarin",
        "substance.alizarin",
        "C14H8O4",
        0,
        "CHEBI:16866",
    ),
    (
        "indigo",
        "substance.indigo",
        "C16H10N2O2",
        0,
        "CHEBI:749117",
    ),
];

#[test]
fn first_twelve_substances_and_nitrotoluene_isomers_match_formula_charge_and_chebi_provenance() {
    let ledger = Ledger::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();

    let chebi = ledger.sources().find(|s| s.id == "chebi").unwrap();
    assert_eq!(chebi.permission, Permission::Cleared);
    assert!(chebi.terms_quote.contains("CC BY 4.0"));
    assert_eq!(chebi.terms_url, "https://www.ebi.ac.uk/chebi/about");

    for (binding_key, expected_id, expected_formula_str, expected_charge, expected_chebi) in
        FIRST_TWELVE_ORGANIC_KEYS
    {
        let rec = ledger.binding("org1", binding_key).unwrap();
        assert_eq!(rec.id, expected_id);
        assert_eq!(rec.priority, Priority::One);
        let structure = rec.structure.as_ref().unwrap();
        assert_eq!(structure.formula.as_deref(), Some(expected_formula_str));
        let graph = structure.graph.as_ref().unwrap();
        assert_eq!(graph.source, "chebi");
        assert_eq!(graph.chebi_id.as_deref(), Some(expected_chebi));
        assert!(graph.smiles.as_ref().is_some_and(|s| !s.is_empty()));
        assert!(
            graph
                .inchi
                .as_ref()
                .is_some_and(|s| s.starts_with("InChI=1S/"))
        );
        assert!(graph.inchi_key.as_ref().is_some_and(|s| s.len() == 27));

        let parsed_formula = Formula::parse(expected_formula_str, &elements).unwrap();
        graph.validate(&parsed_formula, &elements).unwrap();
        assert_eq!(&graph.composition().unwrap(), parsed_formula.composition());
        assert_eq!(graph.net_charge().unwrap(), expected_charge);
    }

    // Nitrobenzene carries formal charges +1 on N and -1 on one O, summing to 0.
    let nb = ledger
        .get("substance.nitrobenzene")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    assert!(
        nb.atoms
            .iter()
            .any(|a| a.element == "N" && a.formal_charge == 1)
    );
    assert!(
        nb.atoms
            .iter()
            .any(|a| a.element == "O" && a.formal_charge == -1)
    );
    assert_eq!(nb.net_charge().unwrap(), 0);

    // Indigo carries explicit trans (E) double-bond stereo on its central C=C bond.
    let indigo = ledger
        .get("substance.indigo")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    let stereo_bonds: Vec<_> = indigo
        .bonds
        .iter()
        .filter(|b| b.stereo == Some(BondStereo::E))
        .collect();
    assert_eq!(stereo_bonds.len(), 1);
    assert_eq!(stereo_bonds[0].order, 2);
    assert!(!stereo_bonds[0].aromatic);

    // Legacy aqueous acetic acid (species.legacy_077) and acetate (species.legacy_078)
    // also carry validated ChEBI graphs.
    let aq_acetic = ledger
        .get("species.legacy_077")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    let liquid_acetic = ledger
        .get("substance.acetic_acid")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    assert!(aq_acetic.is_isomorphic_to(liquid_acetic));

    let aq_acetate = ledger
        .get("species.legacy_078")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    assert_eq!(aq_acetate.net_charge().unwrap(), -1);

    // SMILES and InChI are cross-check annotations: changing them to an alternate
    // notation leaves graph identity and canonical ID unchanged.
    let mut alt_toluene = ledger
        .get("substance.toluene")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .clone()
        .unwrap();
    alt_toluene.smiles = Some("c1ccccc1C".into());
    assert!(
        alt_toluene.is_isomorphic_to(
            ledger
                .get("substance.toluene")
                .unwrap()
                .structure
                .as_ref()
                .unwrap()
                .graph
                .as_ref()
                .unwrap()
        )
    );

    // Explicit-H methanol graph is isomorphic to heavy-atom methanol graph and validates.
    let explicit_h_methanol = MolecularGraph {
        source: "chebi".into(),
        chebi_id: Some("CHEBI:17790".into()),
        smiles: Some("CO".into()),
        inchi: None,
        inchi_key: None,
        atoms: vec![
            GraphAtom {
                element: "C".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
            GraphAtom {
                element: "O".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
            GraphAtom {
                element: "H".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
            GraphAtom {
                element: "H".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
            GraphAtom {
                element: "H".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
            GraphAtom {
                element: "H".into(),
                isotope: None,
                formal_charge: 0,
                hydrogens: 0,
                stereo: None,
            },
        ],
        bonds: vec![
            GraphBond {
                atoms: [0, 1],
                order: 1,
                aromatic: false,
                stereo: None,
            },
            GraphBond {
                atoms: [0, 2],
                order: 1,
                aromatic: false,
                stereo: None,
            },
            GraphBond {
                atoms: [0, 3],
                order: 1,
                aromatic: false,
                stereo: None,
            },
            GraphBond {
                atoms: [0, 4],
                order: 1,
                aromatic: false,
                stereo: None,
            },
            GraphBond {
                atoms: [1, 5],
                order: 1,
                aromatic: false,
                stereo: None,
            },
        ],
    };
    let ch4o = Formula::parse("CH4O", &elements).unwrap();
    explicit_h_methanol.validate(&ch4o, &elements).unwrap();
    let ledger_methanol = ledger
        .get("substance.methanol")
        .unwrap()
        .structure
        .as_ref()
        .unwrap()
        .graph
        .as_ref()
        .unwrap();
    assert!(explicit_h_methanol.is_isomorphic_to(ledger_methanol));

    // Isotopically labeled 13C-methanol validates against CH4O and is distinct from unlabeled methanol.
    let mut c13_methanol = ledger_methanol.clone();
    c13_methanol.atoms[0].isotope = Some(13);
    c13_methanol.validate(&ch4o, &elements).unwrap();
    assert!(!c13_methanol.is_isomorphic_to(ledger_methanol));

    // Invalid graphs must be rejected.
    let wrong_formula = Formula::parse("C2H6O", &elements).unwrap();
    assert!(ledger_methanol.validate(&wrong_formula, &elements).is_err());

    let mut wrong_charge = nb.clone();
    wrong_charge.atoms[0].formal_charge = 0; // breaks formal charge balance and O valence
    let c6h5no2 = Formula::parse("C6H5NO2", &elements).unwrap();
    assert!(wrong_charge.validate(&c6h5no2, &elements).is_err());

    let mut bad_isotope = ledger_methanol.clone();
    bad_isotope.atoms[0].isotope = Some(5); // < atomic_number 6 for C
    assert!(bad_isotope.validate(&ch4o, &elements).is_err());

    let mut single_bond_stereo = ledger_methanol.clone();
    single_bond_stereo.bonds[0].stereo = Some(BondStereo::E);
    assert!(single_bond_stereo.validate(&ch4o, &elements).is_err());
}

#[test]
fn positional_isomers_have_distinct_ids_non_isomorphic_graphs_and_never_collide_in_lots() {
    let ledger = Ledger::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();

    // Family slot candidate.c16_058 remains a family record without properties,
    // while o/m/p-nitrotoluene have distinct canonical structure IDs at priority two.
    let family = ledger.get("candidate.c16_058").unwrap();
    assert_eq!(family.kind, Kind::Family);
    assert_eq!(family.priority, Priority::Two);

    let o_rec = ledger.binding("org1", "o_nitrotoluene").unwrap();
    let m_rec = ledger.binding("org1", "m_nitrotoluene").unwrap();
    let p_rec = ledger.binding("org1", "p_nitrotoluene").unwrap();
    assert_ne!(o_rec.id, m_rec.id);
    assert_ne!(o_rec.id, p_rec.id);
    assert_ne!(m_rec.id, p_rec.id);
    for rec in [o_rec, m_rec, p_rec] {
        assert_eq!(rec.priority, Priority::Two);
        assert_eq!(
            rec.structure.as_ref().unwrap().formula.as_deref(),
            Some("C7H7NO2")
        );
    }

    let o_graph = o_rec.structure.as_ref().unwrap().graph.as_ref().unwrap();
    let m_graph = m_rec.structure.as_ref().unwrap().graph.as_ref().unwrap();
    let p_graph = p_rec.structure.as_ref().unwrap().graph.as_ref().unwrap();
    assert!(!o_graph.is_isomorphic_to(m_graph));
    assert!(!o_graph.is_isomorphic_to(p_graph));
    assert!(!m_graph.is_isomorphic_to(p_graph));

    // Reordering atom indices of o-nitrotoluene preserves graph isomorphism.
    let mut permuted_o = o_graph.clone();
    permuted_o.atoms.reverse();
    let n = permuted_o.atoms.len();
    for b in &mut permuted_o.bonds {
        b.atoms = [n - 1 - b.atoms[0], n - 1 - b.atoms[1]];
    }
    assert!(o_graph.is_isomorphic_to(&permuted_o));

    // All three isomers in the SAME phase (Liquid) coexist in an OrganicLot without collision.
    let lot = OrganicLot::new(
        "material.coal_tar",
        "nitrotoluene-isomer-mix",
        vec![
            OrganicComponent {
                record: p_rec.id.clone(),
                phase: Phase::Liquid,
                mol: 0.75,
            },
            OrganicComponent {
                record: o_rec.id.clone(),
                phase: Phase::Liquid,
                mol: 1.50,
            },
            OrganicComponent {
                record: m_rec.id.clone(),
                phase: Phase::Liquid,
                mol: 0.25,
            },
        ],
        Vec::new(),
        &ledger,
        &elements,
    )
    .unwrap();

    assert_eq!(lot.components.len(), 3);
    assert_eq!(lot.mol_of(&o_rec.id, Phase::Liquid), 1.50);
    assert_eq!(lot.mol_of(&m_rec.id, Phase::Liquid), 0.25);
    assert_eq!(lot.mol_of(&p_rec.id, Phase::Liquid), 0.75);

    let (taken, rest) = lot.split(0.4, &ledger, &elements).unwrap();
    assert!((taken.mol_of(&o_rec.id, Phase::Liquid) - 0.60).abs() < 1e-12);
    assert!((taken.mol_of(&m_rec.id, Phase::Liquid) - 0.10).abs() < 1e-12);
    assert!((taken.mol_of(&p_rec.id, Phase::Liquid) - 0.30).abs() < 1e-12);
    let remerged = taken.merged(&rest, &ledger, &elements).unwrap();
    assert!((remerged.mol_of(&o_rec.id, Phase::Liquid) - 1.50).abs() < 1e-12);
    assert!((remerged.mol_of(&m_rec.id, Phase::Liquid) - 0.25).abs() < 1e-12);
    assert!((remerged.mol_of(&p_rec.id, Phase::Liquid) - 0.75).abs() < 1e-12);
    assert!(
        (remerged.mass_kg(&ledger, &elements).unwrap() - lot.mass_kg(&ledger, &elements).unwrap())
            .abs()
            < 1e-12
    );
}

#[test]
fn legacy_species_mapping_links_only_unambiguous_keys_and_leaves_ambiguous_formulas_unidentified() {
    let ledger = Ledger::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();

    // Unambiguous legacy species explicitly bound in `legacy_species`:
    let h2o_l = Species::parse("H2O", Phase::Liquid, &elements).unwrap();
    let h2so4_l = Species::parse("H2SO4", Phase::Liquid, &elements).unwrap();
    let hno3_l = Species::parse("HNO3", Phase::Liquid, &elements).unwrap();
    let ch3cooh_aq = Species::parse("C2H4O2", Phase::Aqueous, &elements).unwrap();
    assert_eq!(
        ledger.legacy_species(&h2o_l).unwrap().id,
        "species.legacy_001"
    );
    assert_eq!(
        ledger.legacy_species(&h2so4_l).unwrap().id,
        "species.legacy_047"
    );
    assert_eq!(
        ledger.legacy_species(&hno3_l).unwrap().id,
        "species.legacy_069"
    );
    assert_eq!(
        ledger.legacy_species(&ch3cooh_aq).unwrap().id,
        "species.legacy_077"
    );

    // Isomer-ambiguous organic (Formula, Phase) keys are NOT bound in `legacy_species`.
    let c7h7no2_l = Species::parse("C7H7NO2", Phase::Liquid, &elements).unwrap();
    let c3h6o_l = Species::parse("C3H6O", Phase::Liquid, &elements).unwrap();
    let c2h4o2_l = Species::parse("C2H4O2", Phase::Liquid, &elements).unwrap();
    assert!(ledger.legacy_species(&c7h7no2_l).is_none());
    assert!(ledger.legacy_species(&c3h6o_l).is_none());
    assert!(ledger.legacy_species(&c2h4o2_l).is_none());

    // Migrating legacy (Species, mol) into an OrganicLot maps only unambiguous
    // bindings and preserves ambiguous organic species in `unidentified`.
    let migrated = OrganicLot::from_legacy_species(
        "material.coal_tar",
        "legacy-archive-sample",
        &[
            (h2o_l, 2.0),
            (ch3cooh_aq, 0.5),
            (c7h7no2_l, 1.25),
            (c3h6o_l, 0.75),
        ],
        &ledger,
        &elements,
    )
    .unwrap();

    assert_eq!(migrated.mol_of("species.legacy_001", Phase::Liquid), 2.0);
    assert_eq!(migrated.mol_of("species.legacy_077", Phase::Aqueous), 0.5);
    assert_eq!(
        migrated.mol_of("substance.o_nitrotoluene", Phase::Liquid),
        0.0
    );
    assert_eq!(
        migrated.mol_of("substance.m_nitrotoluene", Phase::Liquid),
        0.0
    );
    assert_eq!(
        migrated.mol_of("substance.p_nitrotoluene", Phase::Liquid),
        0.0
    );
    assert_eq!(migrated.mol_of("substance.acetone", Phase::Liquid), 0.0);
    assert_eq!(migrated.unidentified.len(), 2);

    let el = migrated.element_mol(&ledger, &elements).unwrap();
    // C = 0.5*2 + 1.25*7 + 0.75*3 = 1.0 + 8.75 + 2.25 = 12.0 mol
    assert!((el["C"] - 12.0).abs() < 1e-12);
    // N = 1.25*1 = 1.25 mol
    assert!((el["N"] - 1.25).abs() < 1e-12);
    // H = 2.0*2 + 0.5*4 + 1.25*7 + 0.75*6 = 4.0 + 2.0 + 8.75 + 4.5 = 19.25 mol
    assert!((el["H"] - 19.25).abs() < 1e-12);
    // O = 2.0*1 + 0.5*2 + 1.25*2 + 0.75*1 = 2.0 + 1.0 + 2.5 + 0.75 = 6.25 mol
    assert!((el["O"] - 6.25).abs() < 1e-12);

    // Converting a MET1b-2 metallurgy Lot preserves identified benzene, tar matrix, and ash.
    let met_lot = MetLot::new(
        "material.tar_and_loss",
        "b510-pilot",
        vec![
            MetComponent::Chemical {
                record: "substance.benzene".into(),
                formula: "C6H6".into(),
                phase: "l".into(),
                mol: 0.4,
            },
            MetComponent::Matrix {
                record: "material.coal_tar".into(),
                mass_kg: 1.0,
                mass_fractions: BTreeMap::from([
                    ("C".into(), 0.85),
                    ("H".into(), 0.07),
                    ("O".into(), 0.05),
                    ("N".into(), 0.02),
                    ("S".into(), 0.01),
                ]),
            },
            MetComponent::Unresolved {
                record: "material.coal_ash".into(),
                mass_kg: 0.05,
            },
        ],
    );
    let org_from_met = OrganicLot::from_metallurgy_lot(&met_lot, &ledger, &elements).unwrap();
    assert_eq!(org_from_met.mol_of("substance.benzene", Phase::Liquid), 0.4);
    assert_eq!(org_from_met.unidentified.len(), 2);
    assert!((org_from_met.unresolved_mass_kg() - 0.05).abs() < 1e-12);
    assert!(
        (org_from_met.mass_kg(&ledger, &elements).unwrap() - met_lot.mass_kg(&elements).unwrap())
            .abs()
            < 1e-11
    );
    for (sym, m_mol) in met_lot.element_mol(&elements).unwrap() {
        let o_mol = org_from_met.element_mol(&ledger, &elements).unwrap()[&sym];
        assert!((m_mol - o_mol).abs() < 1e-11, "element {sym}");
    }

    // Old save compatibility: headerless TOML and prior content_hash under ledger-1 load cleanly.
    let saved_toml = org_from_met.save_toml().unwrap();
    assert!(saved_toml.contains("version = \"ledger-1\""));

    let headerless = saved_toml
        .lines()
        .filter(|l| {
            !l.starts_with("[ledger]")
                && !l.starts_with("version = ")
                && !l.starts_with("content_hash = ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let loaded_headerless = OrganicLot::load_toml(&headerless, &ledger, &elements).unwrap();
    assert_eq!(loaded_headerless.save_toml().unwrap(), saved_toml);

    let old_hash_toml = saved_toml.replace(
        &LedgerStamp::current().content_hash,
        "fnv1a64:0000000000000000",
    );
    let loaded_old_hash = OrganicLot::load_toml(&old_hash_toml, &ledger, &elements).unwrap();
    assert_eq!(loaded_old_hash.save_toml().unwrap(), saved_toml);

    let future_version_toml =
        saved_toml.replace("version = \"ledger-1\"", "version = \"ledger-2\"");
    assert!(OrganicLot::load_toml(&future_version_toml, &ledger, &elements).is_err());
}

pub(super) fn sample_toluene_nitration_record() -> VerifiedReactionRecord {
    // Fixed test fixture (never loaded into builtin game data): toluene mononitration
    // into o-, m-, and p-nitrotoluene pathways with 98% total selectivity to mono-isomers
    // and 2% unmeasured consumed toluene retained in the elemental residue stream.
    let lim = SpeciesRef::new("substance.toluene", Phase::Liquid);
    VerifiedReactionRecord {
        id: "test.org1b.toluene_mononitration.v1".into(),
        version: 1,
        class: ReactionClass::Nitration,
        reactants: vec![
            lim.clone(),
            SpeciesRef::new("species.legacy_069", Phase::Liquid), // HNO3(l)
        ],
        catalysts: vec![SpeciesRef::new("species.legacy_047", Phase::Liquid)], // H2SO4(l)
        media: vec![SpeciesRef::new("species.legacy_001", Phase::Liquid)],     // H2O(l)
        pathways: vec![
            ReactionPathway {
                id: "ortho".into(),
                terms: vec![
                    SignedStoichiometryTerm {
                        record: "substance.toluene".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_069".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "substance.o_nitrotoluene".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_001".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                ],
                atom_mapping: vec![
                    AtomMapEntry {
                        reactant_record: "substance.toluene".into(),
                        reactant_atom: 6, // methyl C
                        product_record: "substance.o_nitrotoluene".into(),
                        product_atom: 5, // methyl C
                    },
                    AtomMapEntry {
                        reactant_record: "substance.toluene".into(),
                        reactant_atom: 4, // ipso ring C
                        product_record: "substance.o_nitrotoluene".into(),
                        product_atom: 4, // ipso ring C
                    },
                ],
                standard_enthalpy_j_per_mol: Some(-128_000.0),
            },
            ReactionPathway {
                id: "meta".into(),
                terms: vec![
                    SignedStoichiometryTerm {
                        record: "substance.toluene".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_069".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "substance.m_nitrotoluene".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_001".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                ],
                atom_mapping: vec![AtomMapEntry {
                    reactant_record: "substance.toluene".into(),
                    reactant_atom: 6,
                    product_record: "substance.m_nitrotoluene".into(),
                    product_atom: 4,
                }],
                standard_enthalpy_j_per_mol: Some(-130_000.0),
            },
            ReactionPathway {
                id: "para".into(),
                terms: vec![
                    SignedStoichiometryTerm {
                        record: "substance.toluene".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_069".into(),
                        phase: Phase::Liquid,
                        coefficient: -1,
                    },
                    SignedStoichiometryTerm {
                        record: "substance.p_nitrotoluene".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                    SignedStoichiometryTerm {
                        record: "species.legacy_001".into(),
                        phase: Phase::Liquid,
                        coefficient: 1,
                    },
                ],
                atom_mapping: vec![AtomMapEntry {
                    reactant_record: "substance.toluene".into(),
                    reactant_atom: 6,
                    product_record: "substance.p_nitrotoluene".into(),
                    product_atom: 6,
                }],
                standard_enthalpy_j_per_mol: Some(-132_000.0),
            },
        ],
        scope: ReactionObservationScope {
            temperature_k: Range {
                min: 293.15,
                max: 323.15,
            },
            pressure_pa: Range {
                min: 95_000.0,
                max: 110_000.0,
            },
            residence_time_s: Some(Range {
                min: 600.0,
                max: 7200.0,
            }),
            composition_range: Some(Range { min: 0.5, max: 1.5 }),
            composition_unit: Some("mol_hno3_per_mol_toluene".into()),
            equipment_kind: "jacketed_nitration_vessel".into(),
            scale: ReactionScale::Lab,
            catalyst_state: Some("mixed_acid_h2so4".into()),
            feed_mixing_notes: "Stirred two-phase mixed-acid addition with cooling jacket".into(),
            measured_lot: Some("fixture-lot-nitration-01".into()),
            analytical_method: "fractional_distillation_and_weighing".into(),
            detection_limit: ReportedValue::Value {
                value: 1.0e-4,
                unit: "mol/kg".into(),
            },
            replicates: Some(3),
            uncertainty: ReportedValue::Value {
                value: 0.01,
                unit: "mol_fraction".into(),
            },
            source: "project-candidates".into(),
            locator: "tests/all/org1b_organic.rs::sample_toluene_nitration_record (test fixture)"
                .into(),
            permission: Permission::Cleared,
        },
        response: ReactionResponse {
            model_kind: ResponseModelKind::MeasuredNode,
            limiting_reactant: lim.clone(),
            conversion: ConversionSpec {
                fraction: 0.90,
                basis: YieldBasis::Mole,
                denominator: YieldDenominator::LimitingReactantFed {
                    record: lim.record.clone(),
                    phase: lim.phase,
                },
                uncertainty: ReportedValue::Value {
                    value: 0.01,
                    unit: "1".into(),
                },
            },
            pathway_selectivities: vec![
                PathwaySelectivity {
                    pathway_id: "ortho".into(),
                    fraction: 0.58,
                    basis: YieldBasis::Mole,
                    denominator: YieldDenominator::LimitingReactantConsumed {
                        record: lim.record.clone(),
                        phase: lim.phase,
                    },
                    uncertainty: ReportedValue::Value {
                        value: 0.01,
                        unit: "1".into(),
                    },
                },
                PathwaySelectivity {
                    pathway_id: "meta".into(),
                    fraction: 0.04,
                    basis: YieldBasis::Mole,
                    denominator: YieldDenominator::LimitingReactantConsumed {
                        record: lim.record.clone(),
                        phase: lim.phase,
                    },
                    uncertainty: ReportedValue::ReportedZero { unit: "1".into() },
                },
                PathwaySelectivity {
                    pathway_id: "para".into(),
                    fraction: 0.36,
                    basis: YieldBasis::Mole,
                    denominator: YieldDenominator::LimitingReactantConsumed {
                        record: lim.record.clone(),
                        phase: lim.phase,
                    },
                    uncertainty: ReportedValue::Unreported,
                },
            ],
            isolated_yields: vec![
                IsolatedYieldSpec {
                    product: SpeciesRef::new("substance.o_nitrotoluene", Phase::Liquid),
                    pathway_id: "ortho".into(),
                    fraction: 0.45, // < 0.90 * 0.58 = 0.522 formed in reactor
                    basis: YieldBasis::Mole,
                    denominator: YieldDenominator::LimitingReactantFed {
                        record: lim.record.clone(),
                        phase: lim.phase,
                    },
                    uncertainty: ReportedValue::Value {
                        value: 0.02,
                        unit: "1".into(),
                    },
                },
                IsolatedYieldSpec {
                    product: SpeciesRef::new("substance.p_nitrotoluene", Phase::Liquid),
                    pathway_id: "para".into(),
                    fraction: 0.28, // < 0.90 * 0.36 = 0.324 formed in reactor
                    basis: YieldBasis::Mole,
                    denominator: YieldDenominator::LimitingReactantFed {
                        record: lim.record.clone(),
                        phase: lim.phase,
                    },
                    uncertainty: ReportedValue::Value {
                        value: 0.02,
                        unit: "1".into(),
                    },
                },
            ],
            unmeasured_retention_record: Some(UNIDENTIFIED_ORGANIC_RESIDUE_RECORD.into()),
        },
        classification: Evidence::Simplification,
        evaluated: false,
        reviewed: true,
    }
}

fn sample_nitrobenzene_reduction_record() -> VerifiedReactionRecord {
    let lim = SpeciesRef::new("substance.nitrobenzene", Phase::Liquid);
    VerifiedReactionRecord {
        id: "test.org1b.nitrobenzene_reduction.v1".into(),
        version: 1,
        class: ReactionClass::ReductionHydrogenation,
        reactants: vec![
            lim.clone(),
            SpeciesRef::new("substance.hydrogen", Phase::Gas),
        ],
        catalysts: vec![SpeciesRef::new("substance.iron", Phase::Solid)],
        media: vec![SpeciesRef::new("species.legacy_001", Phase::Liquid)],
        pathways: vec![ReactionPathway {
            id: "main".into(),
            terms: vec![
                SignedStoichiometryTerm {
                    record: "substance.nitrobenzene".into(),
                    phase: Phase::Liquid,
                    coefficient: -1,
                },
                SignedStoichiometryTerm {
                    record: "substance.hydrogen".into(),
                    phase: Phase::Gas,
                    coefficient: -3,
                },
                SignedStoichiometryTerm {
                    record: "substance.aniline".into(),
                    phase: Phase::Liquid,
                    coefficient: 1,
                },
                SignedStoichiometryTerm {
                    record: "species.legacy_001".into(),
                    phase: Phase::Liquid,
                    coefficient: 2,
                },
            ],
            atom_mapping: Vec::new(),
            standard_enthalpy_j_per_mol: None, // exercise PendingThermochemistry branch
        }],
        scope: ReactionObservationScope {
            temperature_k: Range {
                min: 353.15,
                max: 393.15,
            },
            pressure_pa: Range {
                min: 100_000.0,
                max: 200_000.0,
            },
            residence_time_s: Some(Range {
                min: 1800.0,
                max: 14_400.0,
            }),
            composition_range: None,
            composition_unit: None,
            equipment_kind: "agitated_reduction_kettle".into(),
            scale: ReactionScale::Pilot,
            catalyst_state: Some("iron_turnings".into()),
            feed_mixing_notes: "Agitated iron turnings in aqueous medium".into(),
            measured_lot: None,
            analytical_method: "steam_distillation_and_titration".into(),
            detection_limit: ReportedValue::Unreported,
            replicates: None,
            uncertainty: ReportedValue::Unreported,
            source: "project-candidates".into(),
            locator:
                "tests/all/org1b_organic.rs::sample_nitrobenzene_reduction_record (test fixture)"
                    .into(),
            permission: Permission::Cleared,
        },
        response: ReactionResponse {
            model_kind: ResponseModelKind::IndustrialAggregate,
            limiting_reactant: lim.clone(),
            conversion: ConversionSpec {
                fraction: 0.98,
                basis: YieldBasis::Carbon,
                denominator: YieldDenominator::LimitingReactantFed {
                    record: lim.record.clone(),
                    phase: lim.phase,
                },
                uncertainty: ReportedValue::Unreported,
            },
            pathway_selectivities: vec![PathwaySelectivity {
                pathway_id: "main".into(),
                fraction: 1.0,
                basis: YieldBasis::Carbon,
                denominator: YieldDenominator::LimitingReactantConsumed {
                    record: lim.record.clone(),
                    phase: lim.phase,
                },
                uncertainty: ReportedValue::ReportedZero { unit: "1".into() },
            }],
            isolated_yields: Vec::new(),
            unmeasured_retention_record: None,
        },
        classification: Evidence::Simplification,
        evaluated: false,
        reviewed: true,
    }
}

#[test]
fn verified_reaction_container_executes_only_verified_records_audits_conservation_and_rejects_hypotheses_or_out_of_scope()
 {
    let ledger = Ledger::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();

    // ReportedValue distinguishes Unreported from ReportedZero and Value in TOML.
    let v_unrep: ReportedValue = toml::from_str("status = \"unreported\"\n").unwrap();
    let v_zero: ReportedValue =
        toml::from_str("status = \"reported_zero\"\nunit = \"mol/kg\"\n").unwrap();
    let v_val: ReportedValue =
        toml::from_str("status = \"value\"\nvalue = 0.0\nunit = \"mol/kg\"\n").unwrap();
    assert_eq!(v_unrep, ReportedValue::Unreported);
    assert_ne!(v_unrep, v_zero);
    assert_ne!(v_zero, v_val);

    let nitration = sample_toluene_nitration_record();
    let reduction = sample_nitrobenzene_reduction_record();
    let hypothesis = ReactionHypothesis {
        id: "hyp.org1b.anthracene_direct_to_alizarin".into(),
        class: ReactionClass::Oxidation,
        proposed_reactants: vec![
            SpeciesRef::new("substance.anthracene", Phase::Solid),
            SpeciesRef::new("species.legacy_053", Phase::Gas),
        ],
        candidate_products: vec![SpeciesRef::new("substance.alizarin", Phase::Solid)],
        rationale: "C14 skeleton matches anthracene; direct oxidation without anthraquinone sulfonation intermediate is an untested hypothesis".into(),
        uncertainty_notes: "Pathway, intermediate quinone formation, and over-oxidation unknown".into(),
        verifying_observations: vec![
            "sublime_and_measure_melting_point".into(),
            "alkali_extraction_color_test".into(),
            "mordant_cotton_swatch_comparison".into(),
        ],
    };

    let (registry, hypotheses) = VerifiedReactionRegistry::from_catalog(
        [
            ReactionCatalogEntry::Hypothesis(hypothesis.clone()),
            ReactionCatalogEntry::Verified(Box::new(reduction.clone())),
            ReactionCatalogEntry::Verified(Box::new(nitration.clone())),
        ],
        &ledger,
        &elements,
    )
    .unwrap();

    assert_eq!(registry.records().len(), 2);
    assert_eq!(hypotheses.len(), 1);
    assert!(registry.get(&hypothesis.id).is_none());

    // Having anthracene and O2 in a lot never triggers the hypothesis or any unverified reaction.
    let anthracene_lot = OrganicLot::new(
        "material.coal_tar",
        "anthracene-oxidation-attempt",
        vec![
            OrganicComponent {
                record: "substance.anthracene".into(),
                phase: Phase::Solid,
                mol: 1.0,
            },
            OrganicComponent {
                record: "species.legacy_053".into(),
                phase: Phase::Gas,
                mol: 3.0,
            },
        ],
        Vec::new(),
        &ledger,
        &elements,
    )
    .unwrap();
    assert!(registry.candidate_reactions(&anthracene_lot).is_empty());

    // Feed lot for toluene mononitration: 1.0 mol toluene, 1.2 mol HNO3, 1.5 mol H2SO4, 3.0 mol H2O.
    let nitration_feed = OrganicLot::new(
        "material.coal_tar",
        "toluene-nitration-batch",
        vec![
            OrganicComponent {
                record: "substance.toluene".into(),
                phase: Phase::Liquid,
                mol: 1.0,
            },
            OrganicComponent {
                record: "species.legacy_069".into(),
                phase: Phase::Liquid,
                mol: 1.2,
            },
            OrganicComponent {
                record: "species.legacy_047".into(),
                phase: Phase::Liquid,
                mol: 1.5,
            },
            OrganicComponent {
                record: "species.legacy_001".into(),
                phase: Phase::Liquid,
                mol: 3.0,
            },
        ],
        Vec::new(),
        &ledger,
        &elements,
    )
    .unwrap();

    let candidates = registry.candidate_reactions(&nitration_feed);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].id, nitration.id);

    let run_cond = ReactionRunConditions {
        temperature_k: 308.15,
        pressure_pa: 101_325.0,
        residence_time_s: Some(3600.0),
        composition_value: Some(1.2),
        equipment_kind: "jacketed_nitration_vessel".into(),
        scale: ReactionScale::Lab,
        catalyst_state: Some("mixed_acid_h2so4".into()),
        max_limiting_reactant_mol: None,
        apply_isolation: false,
        require_thermochemistry: true,
    };

    let res = registry
        .execute_reaction(
            &nitration.id,
            &nitration_feed,
            &run_cond,
            &ledger,
            &elements,
        )
        .unwrap();
    assert!((res.limiting_reactant_fed_mol - 1.0).abs() < 1e-12);
    assert!((res.limiting_reactant_consumed_mol - 0.90).abs() < 1e-12);
    assert!(
        (res.product_lot
            .mol_of("substance.o_nitrotoluene", Phase::Liquid)
            - 0.90 * 0.58)
            .abs()
            < 1e-12
    );
    assert!(
        (res.product_lot
            .mol_of("substance.m_nitrotoluene", Phase::Liquid)
            - 0.90 * 0.04)
            .abs()
            < 1e-12
    );
    assert!(
        (res.product_lot
            .mol_of("substance.p_nitrotoluene", Phase::Liquid)
            - 0.90 * 0.36)
            .abs()
            < 1e-12
    );
    assert!((res.unmeasured_limiting_reactant_mol - 0.90 * 0.02).abs() < 1e-12);
    assert_eq!(res.product_lot.unidentified.len(), 1);
    assert!(res.audit.max_element_residual_mol < 1e-12);
    assert!(res.audit.mass_residual_kg < 1e-12);
    assert!(res.audit.charge_residual_mol < 1e-12);
    assert!(matches!(
        res.audit.energy,
        EnergyAudit::Balanced { residual_j, .. } if residual_j.abs() < 1e-12
    ));

    // With apply_isolation = true, isolated o- and p-nitrotoluene are separated from mother liquor,
    // while total elements, mass, and charge across (product_lot + mother_liquor_lot) still close.
    let mut iso_cond = run_cond.clone();
    iso_cond.apply_isolation = true;
    let iso_res = registry
        .execute_reaction(
            &nitration.id,
            &nitration_feed,
            &iso_cond,
            &ledger,
            &elements,
        )
        .unwrap();
    let ml = iso_res.mother_liquor_lot.as_ref().unwrap();
    assert!(
        (iso_res
            .product_lot
            .mol_of("substance.o_nitrotoluene", Phase::Liquid)
            - 0.45)
            .abs()
            < 1e-12
    );
    assert!(
        (iso_res
            .product_lot
            .mol_of("substance.p_nitrotoluene", Phase::Liquid)
            - 0.28)
            .abs()
            < 1e-12
    );
    assert!((ml.mol_of("substance.o_nitrotoluene", Phase::Liquid) - (0.522 - 0.45)).abs() < 1e-12);
    assert!((ml.mol_of("substance.m_nitrotoluene", Phase::Liquid) - 0.036).abs() < 1e-12);
    assert!(iso_res.audit.max_element_residual_mol < 1e-12);
    assert!(iso_res.audit.mass_residual_kg < 1e-12);

    // Outside applicability scope (temperature, equipment, catalyst state) -> refused without fabricating values.
    let mut hot_cond = run_cond.clone();
    hot_cond.temperature_k = 360.0;
    assert!(matches!(
        registry.execute_reaction(
            &nitration.id,
            &nitration_feed,
            &hot_cond,
            &ledger,
            &elements
        ),
        Err(OrganicError::Refused {
            reason: RefusalReason::OutsideTemperatureScope,
            ..
        })
    ));

    // Pending thermochemistry refusal when `require_thermochemistry = true` on a record with `None` enthalpy.
    let reduction_feed = OrganicLot::new(
        "material.coal_tar",
        "nitrobenzene-reduction-batch",
        vec![
            OrganicComponent {
                record: "substance.nitrobenzene".into(),
                phase: Phase::Liquid,
                mol: 1.0,
            },
            OrganicComponent {
                record: "substance.hydrogen".into(),
                phase: Phase::Gas,
                mol: 4.0,
            },
            OrganicComponent {
                record: "substance.iron".into(),
                phase: Phase::Solid,
                mol: 0.5,
            },
            OrganicComponent {
                record: "species.legacy_001".into(),
                phase: Phase::Liquid,
                mol: 5.0,
            },
        ],
        Vec::new(),
        &ledger,
        &elements,
    )
    .unwrap();
    let mut red_cond = ReactionRunConditions {
        temperature_k: 373.15,
        pressure_pa: 120_000.0,
        residence_time_s: Some(3600.0),
        composition_value: None,
        equipment_kind: "agitated_reduction_kettle".into(),
        scale: ReactionScale::Pilot,
        catalyst_state: Some("iron_turnings".into()),
        max_limiting_reactant_mol: None,
        apply_isolation: false,
        require_thermochemistry: true,
    };
    assert!(matches!(
        registry.execute_reaction(
            &reduction.id,
            &reduction_feed,
            &red_cond,
            &ledger,
            &elements
        ),
        Err(OrganicError::Refused {
            reason: RefusalReason::PendingThermochemistry,
            ..
        })
    ));
    red_cond.require_thermochemistry = false;
    let red_res = registry
        .execute_reaction(
            &reduction.id,
            &reduction_feed,
            &red_cond,
            &ledger,
            &elements,
        )
        .unwrap();
    assert_eq!(red_res.audit.energy, EnergyAudit::PendingThermochemistry);
    assert!(
        (red_res
            .product_lot
            .mol_of("substance.aniline", Phase::Liquid)
            - 0.98)
            .abs()
            < 1e-12
    );

    // Un-cleared, unreviewed, unbalanced, or invalid-isolated-yield records must be rejected at registration.
    let mut unreviewed = nitration.clone();
    unreviewed.reviewed = false;
    assert!(VerifiedReactionRegistry::from_records([unreviewed], &ledger, &elements).is_err());

    let mut uncleared = nitration.clone();
    uncleared.scope.permission = Permission::OnHold;
    assert!(VerifiedReactionRegistry::from_records([uncleared], &ledger, &elements).is_err());

    let mut bad_isolated = nitration.clone();
    bad_isolated.response.isolated_yields[0].fraction = 0.70; // > 0.522 formed in reactor
    assert!(VerifiedReactionRegistry::from_records([bad_isolated], &ledger, &elements).is_err());

    let mut unbalanced = nitration;
    unbalanced.pathways[0].terms[3].coefficient = 2; // 2 H2O instead of 1 H2O
    assert!(VerifiedReactionRegistry::from_records([unbalanced], &ledger, &elements).is_err());
}

#[test]
fn determinism_and_scaling_invariance_when_unused_ledger_records_grow() {
    let base_ledger = Ledger::builtin().unwrap();
    let elements = ElementTable::builtin().unwrap();

    let nitration = sample_toluene_nitration_record();
    let reduction = sample_nitrobenzene_reduction_record();

    // Registering records in forward vs reverse order and constructing a lot
    // with components in forward vs reverse order gives identical results and bytes.
    let reg_a = VerifiedReactionRegistry::from_records(
        [nitration.clone(), reduction.clone()],
        &base_ledger,
        &elements,
    )
    .unwrap();
    let reg_b = VerifiedReactionRegistry::from_records(
        [reduction.clone(), nitration.clone()],
        &base_ledger,
        &elements,
    )
    .unwrap();

    let comps_forward = vec![
        OrganicComponent {
            record: "substance.toluene".into(),
            phase: Phase::Liquid,
            mol: 1.0,
        },
        OrganicComponent {
            record: "species.legacy_069".into(),
            phase: Phase::Liquid,
            mol: 1.2,
        },
        OrganicComponent {
            record: "species.legacy_047".into(),
            phase: Phase::Liquid,
            mol: 1.5,
        },
        OrganicComponent {
            record: "species.legacy_001".into(),
            phase: Phase::Liquid,
            mol: 3.0,
        },
    ];
    let mut comps_reverse = comps_forward.clone();
    comps_reverse.reverse();

    let lot_a = OrganicLot::new(
        "material.coal_tar",
        "det-batch",
        comps_forward,
        Vec::new(),
        &base_ledger,
        &elements,
    )
    .unwrap();
    let lot_b = OrganicLot::new(
        "material.coal_tar",
        "det-batch",
        comps_reverse,
        Vec::new(),
        &base_ledger,
        &elements,
    )
    .unwrap();
    assert_eq!(lot_a.save_toml().unwrap(), lot_b.save_toml().unwrap());

    let cond = ReactionRunConditions {
        temperature_k: 308.15,
        pressure_pa: 101_325.0,
        residence_time_s: Some(3600.0),
        composition_value: Some(1.2),
        equipment_kind: "jacketed_nitration_vessel".into(),
        scale: ReactionScale::Lab,
        catalyst_state: Some("mixed_acid_h2so4".into()),
        max_limiting_reactant_mol: None,
        apply_isolation: false,
        require_thermochemistry: false,
    };
    let batch_a = reg_a
        .evaluate_candidates_in_order(&lot_a, &cond, &base_ledger, &elements)
        .unwrap();
    let batch_b = reg_b
        .evaluate_candidates_in_order(&lot_b, &cond, &base_ledger, &elements)
        .unwrap();
    assert_eq!(batch_a, batch_b);
    assert_eq!(
        batch_a.final_lot.save_toml().unwrap(),
        batch_b.final_lot.save_toml().unwrap()
    );

    // Expand the ledger with 500 additional unused canonical organic structure records
    // and verify that for the same active lot:
    // 1) candidate reaction count and IDs do not change,
    // 2) saved lot TOML bytes do not grow by a single byte.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/ledger");
    let mut pack_strings: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    let mut extra_pack = String::from("schema_version = 1\n");
    for i in 0..500 {
        extra_pack.push_str(&format!(
            "[[records]]\n\
             id = \"substance.synthetic_unused_{i:04}\"\n\
             name = \"synthetic unused {i:04}\"\n\
             aliases = []\n\
             kind = \"molecule\"\n\
             priority = \"three\"\n\
             domain = \"f\"\n\
             source = \"chebi\"\n\
             [records.structure]\n\
             formula = \"CH4O\"\n\
             phase = \"l\"\n\
             description = \"Synthetic unused organic record for scaling invariance test.\"\n\
             components = []\n\
             [records.structure.graph]\n\
             source = \"chebi\"\n\
             atoms = [\n\
                 {{ element = \"C\", hydrogens = 3 }},\n\
                 {{ element = \"O\", hydrogens = 1 }},\n\
             ]\n\
             bonds = [\n\
                 {{ atoms = [0, 1], order = 1 }},\n\
             ]\n"
        ));
    }
    pack_strings.push(extra_pack);
    let expanded_ledger = Ledger::from_packs(pack_strings.iter().map(String::as_str)).unwrap();
    assert_eq!(
        expanded_ledger.records().count(),
        base_ledger.records().count() + 500
    );

    let expanded_reg =
        VerifiedReactionRegistry::from_records([nitration, reduction], &expanded_ledger, &elements)
            .unwrap();
    let base_candidates = reg_a.candidate_reactions(&lot_a);
    let expanded_candidates = expanded_reg.candidate_reactions(&lot_a);
    assert_eq!(base_candidates.len(), expanded_candidates.len());
    assert_eq!(base_candidates[0].id, expanded_candidates[0].id);

    let expanded_batch = expanded_reg
        .evaluate_candidates_in_order(&lot_a, &cond, &expanded_ledger, &elements)
        .unwrap();
    assert_eq!(
        batch_a.final_lot.save_toml().unwrap(),
        expanded_batch.final_lot.save_toml().unwrap()
    );
    assert_eq!(LedgerStamp::current().version, "ledger-1");
}
