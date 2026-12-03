//! POLY1a: polymer fragments in the ledger and polymer parts of organic lots
//! (docs/core/POLY1a.md). Test materials: natural rubber, cellulose, casein
//! and a phenolic resin.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    ledger::{
        Kind, Ledger, Permission,
        polymer::{Architecture, Fragment, FragmentRole, Site, SiteKind},
    },
    organic::{
        OrganicComponent, OrganicError, OrganicLot, ReactionCatalogEntry, ReactionRunConditions,
        ReactionScale, RefusalReason, UnidentifiedComposition, VerifiedReactionRegistry,
    },
    organic_still::binary,
    polymer::{ChainPopulation, Link, Measure, PolymerComponent, Topology},
    species::Phase,
};

const RUBBER: &str = "polymer.cis_1_4_polyisoprene";
const CELLULOSE: &str = "polymer.cellulose";
const CASEIN: &str = "polymer.casein";
const RESIN: &str = "polymer.phenol_formaldehyde_resin";
const ISOPRENE: &str = "unit.cis_1_4_isoprene";
const GLUCOSE: &str = "unit.beta_1_4_anhydroglucose";
const PHENOL: &str = "unit.phenol";
const SULFUR_BRIDGE: &str = "link.sulfur_bridge";
const METHYLENE: &str = "link.methylene_bridge";
const METHYLOL: &str = "link.methylol_group";
const DISULFIDE: &str = "link.disulfide_bond";
const WATER: &str = "species.legacy_001";

fn ledger() -> Ledger {
    Ledger::builtin().unwrap()
}

fn els() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} vs {b} (±{tolerance})");
}

fn rel(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() <= tolerance * a.abs().max(b.abs()),
        "{a} vs {b} (±{tolerance} rel)"
    );
}

fn known(m: Measure) -> f64 {
    m.known().unwrap_or_else(|| panic!("unmeasured"))
}

fn atoms(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(e, n)| ((*e).to_owned(), *n)).collect()
}

fn atomic_g(element: &str) -> f64 {
    chemifacta_core::formula::Formula::parse(element, &els())
        .unwrap()
        .molar_mass(&els())
        .unwrap()
        .0
        * 1000.0
}

/// g/mol of a formula.
fn molar_g(formula: &str) -> f64 {
    chemifacta_core::formula::Formula::parse(formula, &els())
        .unwrap()
        .molar_mass(&els())
        .unwrap()
        .0
        * 1000.0
}

fn same_atoms(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
    for e in keys {
        let (x, y) = (
            a.get(e).copied().unwrap_or(0.0),
            b.get(e).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-12),
            "{e}: {x} vs {y}"
        );
    }
}

fn add(into: &mut BTreeMap<String, f64>, from: &BTreeMap<String, f64>) {
    for (e, n) in from {
        *into.entry(e.clone()).or_default() += n;
    }
}

fn elements_of(c: &PolymerComponent) -> BTreeMap<String, f64> {
    c.element_mol(&ledger()).unwrap()
}

fn counts(pairs: &[(&str, u32)]) -> BTreeMap<String, u32> {
    pairs.iter().map(|(u, n)| ((*u).to_owned(), *n)).collect()
}

fn chains(record: &str, populations: &[(f64, &[(&str, u32)])]) -> PolymerComponent {
    let populations: Vec<ChainPopulation> = populations
        .iter()
        .map(|(mol, units)| ChainPopulation {
            mol: *mol,
            units: counts(units),
            links: BTreeMap::new(),
        })
        .collect();
    PolymerComponent::from_chains(record, &populations, &ledger(), &els()).unwrap()
}

fn stats(c: &PolymerComponent) -> chemifacta_core::polymer::ChainStatistics {
    c.chain_statistics(&ledger(), &els()).unwrap().unwrap()
}

fn mass(c: &PolymerComponent) -> f64 {
    c.mass_kg(&ledger(), &els()).unwrap()
}

fn valid(c: &PolymerComponent) -> Result<(), String> {
    c.validate(&ledger(), &els()).map_err(|e| e.to_string())
}

fn refused(c: &PolymerComponent, part: &str) {
    let error = valid(c).unwrap_err();
    assert!(error.contains(part), "{error} (wanted {part})");
}

fn link(record: &str, count: Measure, atoms: BTreeMap<String, f64>, removed: f64) -> Link {
    Link {
        record: record.into(),
        count,
        atoms,
        hydrogen_removed_mol: removed,
    }
}

fn lot(components: &[(&str, Phase, f64)], polymers: Vec<PolymerComponent>) -> OrganicLot {
    let components = components
        .iter()
        .map(|(record, phase, mol)| OrganicComponent {
            record: (*record).into(),
            phase: *phase,
            mol: *mol,
        })
        .collect();
    OrganicLot::new(
        CELLULOSE,
        "poly1a-test",
        components,
        Vec::new(),
        &ledger(),
        &els(),
    )
    .unwrap()
    .with_polymers(polymers, &ledger(), &els())
    .unwrap()
}

// ------------------------------------------------------------- ledger

#[test]
fn fragments_are_graphs_with_open_bonds_and_checked_sites() {
    let ledger = ledger();
    let fragment = |id: &str| ledger.fragment(id).unwrap().clone();
    for (id, formula) in [
        (ISOPRENE, "C5H8"),
        (GLUCOSE, "C6H10O5"),
        (PHENOL, "C6H6O"),
        ("unit.glycine_residue", "C2H3NO"),
        ("unit.l_tryptophan_residue", "C11H10N2O"),
        ("unit.o_phospho_l_serine_residue", "C3H6NO5P"),
        ("end.hydrogen", "H"),
        ("end.hydroxyl", "HO"),
        (METHYLENE, "CH2"),
        (METHYLOL, "CH3O"),
    ] {
        assert_eq!(fragment(id).formula.as_deref(), Some(formula), "{id}");
    }
    let records: Vec<_> = ledger
        .records()
        .filter(|r| r.kind == Kind::PolymerFragment)
        .collect();
    assert_eq!(records.len(), 33);
    for r in &records {
        let f = ledger.fragment(&r.id).unwrap();
        f.validate(&els()).unwrap();
        if let Some(graph) = &f.graph {
            let source = ledger.sources().find(|s| s.id == graph.source).unwrap();
            assert_eq!(source.permission, Permission::Cleared, "{}", r.id);
        }
    }
    // No two records are the same structure (leucine and isoleucine are
    // isomers; head and tail are told apart).
    for (i, a) in records.iter().enumerate() {
        for b in &records[i + 1..] {
            let (x, y) = (fragment(&a.id), fragment(&b.id));
            if x.graph.is_some() {
                assert!(!x.is_same_structure(&y), "{} = {}", a.id, b.id);
            }
        }
    }

    // The same unit with its atoms listed backwards is the same structure.
    let isoprene = fragment(ISOPRENE);
    let mut backwards = isoprene.clone();
    let graph = backwards.graph.as_mut().unwrap();
    let n = graph.atoms.len();
    graph.atoms.reverse();
    for bond in &mut graph.bonds {
        bond.atoms = [n - 1 - bond.atoms[0], n - 1 - bond.atoms[1]];
    }
    for a in &mut backwards.attachments {
        a.atom = n - 1 - a.atom;
    }
    for s in &mut backwards.sites {
        s.atom = n - 1 - s.atom;
    }
    backwards.validate(&els()).unwrap();
    assert!(isoprene.is_same_structure(&backwards));
    // The trans unit (gutta percha) is another structure, and so is a head
    // swapped with the tail, or another configuration of the same graph.
    let mut trans = isoprene.clone();
    for bond in &mut trans.graph.as_mut().unwrap().bonds {
        if bond.order == 2 {
            bond.stereo = Some(chemifacta_core::ledger::BondStereo::Trans);
        }
    }
    trans.validate(&els()).unwrap();
    assert!(!isoprene.is_same_structure(&trans));
    let mut swapped = isoprene.clone();
    let ports: Vec<_> = swapped.attachments.iter().map(|a| a.port).collect();
    swapped.attachments[0].port = ports[1];
    swapped.attachments[1].port = ports[0];
    assert!(!isoprene.is_same_structure(&swapped));
    let mut alpha = fragment(GLUCOSE);
    alpha.configuration = Some("alpha-D-gluco, (1->4)".into());
    assert!(!fragment(GLUCOSE).is_same_structure(&alpha));

    // Broken fragments are refused.
    let broken = |f: Fragment| f.validate(&els()).is_err();
    let mut wrong_formula = isoprene.clone();
    wrong_formula.formula = Some("C5H10".into());
    assert!(broken(wrong_formula));
    // Without its open bonds the unit's valences do not close.
    let mut closed = isoprene.clone();
    closed.attachments.clear();
    closed.sites.clear();
    assert!(broken(closed));
    let phenol = fragment(PHENOL);
    for (atom, ok) in [
        (0, true),
        (3, true),
        (5, true),
        (1, false),
        (4, false),
        (2, false),
    ] {
        let mut f = phenol.clone();
        f.sites = vec![Site {
            kind: SiteKind::AromaticOrthoPara,
            atom,
        }];
        assert_eq!(f.validate(&els()).is_ok(), ok, "atom {atom}");
    }
    let mut thiol = phenol.clone();
    thiol.sites = vec![Site {
        kind: SiteKind::Thiol,
        atom: 6,
    }];
    assert!(broken(thiol));
    let mut allylic = isoprene.clone();
    allylic.sites = vec![Site {
        kind: SiteKind::Allylic,
        atom: 2,
    }];
    assert!(broken(allylic));
    let mut one_ended = fragment(METHYLENE);
    one_ended.attachments.pop();
    assert!(broken(one_ended));
    assert_eq!(fragment(SULFUR_BRIDGE).role, FragmentRole::Bridge);
    assert!(fragment(DISULFIDE).graph.is_none());
}

#[test]
fn polymer_records_name_their_parts() {
    let ledger = ledger();
    for (id, architecture, units) in [
        (RUBBER, Architecture::Linear, 1),
        (CELLULOSE, Architecture::Linear, 1),
        (CASEIN, Architecture::Protein, 21),
        (RESIN, Architecture::Network, 1),
    ] {
        let p = ledger.polymer(id).unwrap();
        assert_eq!(p.architecture, architecture, "{id}");
        assert_eq!(p.units.len(), units, "{id}");
        assert_eq!(ledger.get(id).unwrap().kind, Kind::Polymer);
    }
    for (key, record) in [
        ("natural_rubber", RUBBER),
        ("cellulose", CELLULOSE),
        ("casein", CASEIN),
        ("phenolic_resin", RESIN),
    ] {
        assert_eq!(ledger.binding("poly1", key).unwrap().id, record);
    }
    // A pack whose polymer names something that is no fragment, or whose
    // fragment sits on a record of another kind, does not load.
    let source = r#"
schema_version = 1
[[sources]]
id = "s"
citation = "c"
url = "u"
retrieved = "r"
revision = "v"
sha256 = "0000000000000000000000000000000000000000000000000000000000000000"
permission = "cleared"
terms_quote = "q"
terms_url = "t"
scope = "x"
"#;
    let record = |id: &str, kind: &str, body: &str| {
        format!(
            "\n[[records]]\nid = \"{id}\"\nname = \"n\"\naliases = []\nkind = \"{kind}\"\npriority = \"one\"\ndomain = \"h\"\nsource = \"s\"\n[records.structure]\ndescription = \"d\"\ncomponents = []\n{body}\n"
        )
    };
    let end = "[records.structure.fragment]\nrole = \"end_group\"\nformula = \"H\"\nattachments = [{ atom = 0, order = 1, port = \"bond\" }]\n[records.structure.fragment.graph]\nsource = \"s\"\natoms = [{ element = \"H\" }]";
    let good = format!("{source}{}", record("end.h", "polymer_fragment", end));
    Ledger::from_packs([good.as_str()]).unwrap();
    let on_material = format!("{source}{}", record("end.h", "material", end));
    assert!(Ledger::from_packs([on_material.as_str()]).is_err());
    let missing = format!(
        "{good}{}",
        record(
            "polymer.x",
            "polymer",
            "[records.structure.polymer]\narchitecture = \"linear\"\nunits = [\"end.h\"]\nends = [{ record = \"end.h\", per_chain = 2 }]"
        )
    );
    assert!(Ledger::from_packs([missing.as_str()]).is_err());
}

// ------------------------------------------------------ natural rubber

#[test]
fn natural_rubber_arrives_unmeasured_and_vulcanizes_by_its_amounts() {
    let ledger = ledger();
    let elements = els();
    let one: BTreeMap<String, f64> = [(ISOPRENE.to_owned(), 1.0)].into();
    let rubber = PolymerComponent::from_unit_mass(RUBBER, &one, 1.0, &ledger, &elements).unwrap();
    let n = rubber.units_mol();
    close(n, 1000.0 / molar_g("C5H8"), 1e-9);
    close(mass(&rubber), 1.0, 1e-12);
    same_atoms(
        &elements_of(&rubber),
        &atoms(&[("C", 5.0 * n), ("H", 8.0 * n)]),
    );
    // Nothing about its molecules is filled in.
    let s = stats(&rubber);
    for value in [
        s.number_average_dp,
        s.weight_average_dp,
        s.dispersity,
        s.number_average_molar_mass,
        s.weight_average_molar_mass,
    ] {
        assert_eq!(value, Measure::Unmeasured);
    }
    // The raw material lot also holds the rest that is not the hydrocarbon,
    // unanalysed [test value].
    let raw = OrganicLot::new(
        RUBBER,
        "raw-rubber",
        Vec::new(),
        vec![UnidentifiedComposition::from_unresolved_mass("non_rubber", 0.06).unwrap()],
        &ledger,
        &elements,
    )
    .unwrap()
    .with_polymers(vec![rubber.clone()], &ledger, &elements)
    .unwrap();
    close(raw.mass_kg(&ledger, &elements).unwrap(), 1.06, 1e-12);

    // Compared with Weber's figures (PET1a 3.1), not fitted: ebonite's
    // C10H16S2 holds 32.0 % sulfur, near the measured 32.6-33.1 % combined;
    // C100H160S (his soft vulcanizate) holds 2.30 %.
    let sulfur_share =
        |c: &PolymerComponent| c.added_element_mol("S") * atomic_g("S") / (mass(c) * 1000.0);
    let mut ebonite = rubber.clone();
    ebonite.bound_atoms = atoms(&[("S", n)]);
    valid(&ebonite).unwrap();
    close(sulfur_share(&ebonite), 0.3200, 5e-5);
    let coefficient = ebonite.added_element_mol("S") * atomic_g("S")
        / (ebonite.unit_mass_kg(&ledger, &elements).unwrap() * 1000.0);
    close(coefficient, 0.4707, 5e-4);
    let mut soft = rubber.clone();
    soft.bound_atoms = atoms(&[("S", n / 20.0)]);
    close(sulfur_share(&soft), 0.0230, 5e-5);

    // Vulcanizing by sulfur bridges: a S atoms stay in the rubber, each
    // bridge takes two allylic hydrogens, which leave as H2S.
    let bridges = 0.02 * n;
    let inside = 0.06 * n;
    let mut cured = rubber.clone();
    cured.links = vec![link(
        SULFUR_BRIDGE,
        Measure::Known(bridges),
        atoms(&[("S", inside)]),
        2.0 * bridges,
    )];
    valid(&cured).unwrap();
    let mut out = elements_of(&cured);
    add(&mut out, &atoms(&[("H", 2.0 * bridges), ("S", bridges)])); // H2S
    let mut fed = elements_of(&rubber);
    add(&mut fed, &atoms(&[("S", inside + bridges)]));
    same_atoms(&fed, &out);
    let x = cured.crosslinking(&ledger, &elements).unwrap();
    close(known(x.bridges_per_unit), 0.02, 1e-12);
    rel(
        known(x.molar_mass_between_bridges),
        mass(&cured) / (2.0 * bridges),
        1e-12,
    );
    // When only the combined sulfur was measured, the bridges are not, and
    // neither is the crosslink density.
    let mut unmeasured = cured.clone();
    unmeasured.links[0].count = Measure::Unmeasured;
    valid(&unmeasured).unwrap();
    let x = unmeasured.crosslinking(&ledger, &elements).unwrap();
    assert_eq!(x.bridges_mol, Measure::Unmeasured);
    assert_eq!(x.bridges_per_kg, Measure::Unmeasured);

    // Refusals: a bridge with no sulfur, hydrogen not matching the bridges,
    // more places than the units have (3 allylic carbons each).
    let mut empty = cured.clone();
    empty.links[0].atoms = atoms(&[("S", 0.5 * bridges)]);
    refused(&empty, "at least one S");
    // A sulfur bridge may add instead (POLY1b), taking no hydrogen, but
    // never more than one from each unit it joins.
    let mut added = cured.clone();
    added.links[0].hydrogen_removed_mol = 0.0;
    valid(&added).unwrap();
    let mut mismatched = cured.clone();
    mismatched.links[0].hydrogen_removed_mol = 3.0 * bridges;
    refused(&mismatched, "hydrogen taken");
    let mut crowded = cured.clone();
    crowded.links = vec![link(
        SULFUR_BRIDGE,
        Measure::Known(1.6 * n),
        atoms(&[("S", 1.6 * n)]),
        3.2 * n,
    )];
    refused(&crowded, "Allylic sites exhausted");
    let mut wrong_link = cured.clone();
    wrong_link.links[0].record = METHYLENE.into();
    refused(&wrong_link, "does not join");

    // Gelled: no molecules to count; the sol part is a measurement.
    let mut gel = cured.clone();
    gel.gel(Measure::Unmeasured).unwrap();
    valid(&gel).unwrap();
    assert!(gel.chain_statistics(&ledger, &elements).unwrap().is_none());
    same_atoms(&elements_of(&gel), &elements_of(&cured));
    assert!(gel.gel(Measure::Known(1.5)).is_err());
}

// ----------------------------------------------------------- cellulose

#[test]
fn cellulose_averages_are_exact_through_mixing_and_splitting() {
    let ledger = ledger();
    let elements = els();
    let both = chains(
        CELLULOSE,
        &[(1.0e-3, &[(GLUCOSE, 1000)]), (0.5e-3, &[(GLUCOSE, 3000)])],
    );
    let n = both.units_mol();
    close(n, 2.5, 1e-12);
    // Each chain is (C6H10O5)n with H2O at its ends (CHEBI:18246).
    let chains_mol = 1.5e-3;
    same_atoms(
        &elements_of(&both),
        &atoms(&[
            ("C", 6.0 * n),
            ("H", 10.0 * n + 2.0 * chains_mol),
            ("O", 5.0 * n + chains_mol),
        ]),
    );
    let s = stats(&both);
    rel(known(s.number_average_dp), 2.5 / chains_mol, 1e-12);
    rel(known(s.weight_average_dp), 2200.0, 1e-12);
    rel(known(s.dispersity), 2200.0 / (2.5 / chains_mol), 1e-12);
    // Mn and Mw against the molecules one by one.
    let m = |dp: f64| (dp * molar_g("C6H10O5") + molar_g("H2O")) / 1000.0;
    let (n1, n2, m1, m2) = (1.0e-3, 0.5e-3, m(1000.0), m(3000.0));
    rel(
        known(s.number_average_molar_mass),
        (n1 * m1 + n2 * m2) / (n1 + n2),
        1e-9,
    );
    rel(
        known(s.weight_average_molar_mass),
        (n1 * m1 * m1 + n2 * m2 * m2) / (n1 * m1 + n2 * m2),
        1e-9,
    );

    // Two lots mixed are the two populations together; the averages are the
    // mass-weighted ones (units weigh alike).
    let a = chains(CELLULOSE, &[(1.0e-3, &[(GLUCOSE, 1000)])]);
    let b = chains(CELLULOSE, &[(0.5e-3, &[(GLUCOSE, 3000)])]);
    let mixed = a.merged(&b, &ledger, &elements).unwrap();
    valid(&mixed).unwrap();
    let t = stats(&mixed);
    let (wa, wb) = (a.units_mol() / n, b.units_mol() / n);
    rel(
        known(t.weight_average_dp),
        wa * known(stats(&a).weight_average_dp) + wb * known(stats(&b).weight_average_dp),
        1e-12,
    );
    rel(
        1.0 / known(t.number_average_dp),
        wa / known(stats(&a).number_average_dp) + wb / known(stats(&b).number_average_dp),
        1e-12,
    );
    rel(
        known(t.weight_average_molar_mass),
        known(s.weight_average_molar_mass),
        1e-12,
    );

    // A split keeps the averages; the parts add back to the whole.
    let (taken, rest) = mixed.split(0.3).unwrap();
    for part in [&taken, &rest] {
        valid(part).unwrap();
        rel(
            known(stats(part).weight_average_molar_mass),
            known(t.weight_average_molar_mass),
            1e-12,
        );
        rel(known(stats(part).dispersity), known(t.dispersity), 1e-12);
    }
    let back = taken.merged(&rest, &ledger, &elements).unwrap();
    same_atoms(&elements_of(&back), &elements_of(&mixed));
    rel(mass(&back), mass(&mixed), 1e-12);
    assert!(mixed.split(1.2).is_err());
    // Taking all but a trace leaves a trace with the same averages.
    for fraction in [1.0 - 1e-9, 1.0 - 1e-13, 1e-13] {
        let (a, b) = mixed.split(fraction).unwrap();
        for part in [&a, &b] {
            valid(part).unwrap();
            rel(
                known(stats(part).weight_average_dp),
                known(t.weight_average_dp),
                1e-12,
            );
        }
    }

    // Chains cut by hydrolysis: the units stay, the water joins the ends,
    // and without a measurement N and Q are unmeasured.
    let breaks = 0.4e-3;
    let mut cut = mixed.clone();
    cut.forget_chains();
    *cut.ends.atoms.get_mut("H").unwrap() += 2.0 * breaks;
    *cut.ends.atoms.get_mut("O").unwrap() += breaks;
    valid(&cut).unwrap();
    close(cut.units_mol(), n, 1e-12);
    let mut fed = elements_of(&mixed);
    add(&mut fed, &atoms(&[("H", 2.0 * breaks), ("O", breaks)]));
    same_atoms(&fed, &elements_of(&cut));
    assert_eq!(stats(&cut).number_average_dp, Measure::Unmeasured);
    assert!(!cut.ends.complete);
    // Mixing with a measured lot leaves the mixture unmeasured, both ways.
    for pair in [(&cut, &a), (&a, &cut)] {
        let m = pair.0.merged(pair.1, &ledger, &elements).unwrap();
        assert_eq!(stats(&m).weight_average_dp, Measure::Unmeasured);
        assert!(!m.ends.complete);
    }
    // An end-group count measures N alone.
    let measured = Measure::Known(chains_mol + breaks);
    cut.measure_chains(measured, Measure::Unmeasured, &ledger, &elements)
        .unwrap();
    rel(
        known(stats(&cut).number_average_dp),
        n / (chains_mol + breaks),
        1e-12,
    );
    assert_eq!(stats(&cut).weight_average_dp, Measure::Unmeasured);

    // Impossible moments are refused.
    for (chains_value, squares, part) in [
        (Measure::Known(3.0), Measure::Unmeasured, "chains outside"),
        (Measure::Known(0.0), Measure::Unmeasured, "chains outside"),
        (Measure::Unmeasured, Measure::Known(2.0), "below the units"),
        (
            Measure::Known(1.5e-3),
            Measure::Known(4000.0),
            "below the number",
        ),
        (Measure::Known(f64::NAN), Measure::Unmeasured, "nonnegative"),
    ] {
        let mut bad = both.clone();
        let error = bad
            .measure_chains(chains_value, squares, &ledger, &elements)
            .unwrap_err()
            .to_string();
        assert!(error.contains(part), "{error}");
        assert_eq!(bad, both);
    }
    let mut ends = both.clone();
    *ends.ends.atoms.get_mut("O").unwrap() *= 2.0;
    refused(&ends, "end atoms O");
    let mut foreign = both.clone();
    foreign.units.insert(ISOPRENE.into(), 1.0);
    refused(&foreign, "repeat units");
}

// -------------------------------------------------------------- casein

/// Bovine casein sequences, UniProtKB (CC BY 4.0, https://www.uniprot.org/
/// help/license), retrieved 2026-11-30: precursor sequence, its average
/// molecular weight (Da) as printed there, mature chain (1-based, inclusive)
/// and the phosphoserines of the precursor numbering.
struct Casein {
    accession: &'static str,
    mol_weight: f64,
    sequence: &'static str,
    mature: (usize, usize),
    phosphoserines: &'static [usize],
}

const CASEINS: [Casein; 4] = [
    Casein {
        accession: "P02662",
        mol_weight: 24_529.0,
        sequence: "MKLLILTCLVAVALARPKHPIKHQGLPQEVLNENLLRFFVAPFPEVFGKEKVNELSKDIGSESTEDQAMEDIKQMEAESISSSEEIVPNSVEQKHIQKEDVPSERYLGYLEQLLRLKKYKVPQLEIVPNSAEERLHSMKEGIHAQQKEPMIGVNQELAYFYPELFRQFYQLDAYPSGAWYYVPLGTQYTDAPSFSDIPNPIGSENSEKTTMPLW",
        mature: (16, 214),
        phosphoserines: &[56, 61, 63, 79, 81, 82, 83, 90, 130],
    },
    Casein {
        accession: "P02663",
        mol_weight: 26_019.0,
        sequence: "MKFFIFTCLLAVALAKNTMEHVSSSEESIISQETYKQEKNMAINPSKENLCSTFCKEVVRNANEEEYSIGSSSEESAEVATEEVKITVDDKHYQKALNEINQFYQKFPQYLQYLYQGPIVLNPWDQVKRNAVPITPTLNREQLSTSEENSKKTVDMESTEVFTKKTKLTEEEKNRLNFLKKISQRYQKFALPQYLKTVYQHQKAMKPWIQPKTKVIPYVRYL",
        mature: (16, 222),
        phosphoserines: &[23, 24, 25, 28, 46, 71, 72, 73, 76, 144, 146, 150, 158],
    },
    Casein {
        accession: "P02666",
        mol_weight: 25_107.0,
        sequence: "MKVLILACLVALALARELEELNVPGEIVESLSSSEESITRINKKIEKFQSEEQQQTEDELQDKIHPFAQTQSLVYPFPGPIPNSLPQNIPPLTQTPVVVPPFLQPEVMGVSKVKEAMAPKHKEMPFPKYPVEPFTESQSLTLTDVENLHLPLPLLQSWMHQPHQPLPPTVMFPPQSVLSLSQSKVLPVPQKAVPYPQRDMPIQAFLLYQEPVLGPVRGPFPIIV",
        mature: (16, 224),
        phosphoserines: &[30, 32, 33, 34, 50],
    },
    // Kappa casein: only its precursor is used (its pyroglutamate end and
    // sugars have no units here).
    Casein {
        accession: "P02668",
        mol_weight: 21_269.0,
        sequence: "MMKSFFLVVTILALTLPFLGAQEQNQEQPIRCEKDERFFSDKIAKYIPIQYVLSRYPSYGLNYYQQKPVALINNQFLPYPYYAKPAAVRSPAQILQWQVLSNTVPAKSCQAQPTTMARHPHPHLSFMAIPPKKNQDKTEIPTINTIASGEPTSTPTTEAVESTVATLEDSPEVIESPPEINTVQVTSTAV",
        mature: (22, 190),
        phosphoserines: &[],
    },
];

fn residue(letter: char) -> &'static str {
    match letter {
        'A' => "unit.l_alanine_residue",
        'C' => "unit.l_cysteine_residue",
        'D' => "unit.l_aspartic_acid_residue",
        'E' => "unit.l_glutamic_acid_residue",
        'F' => "unit.l_phenylalanine_residue",
        'G' => "unit.glycine_residue",
        'H' => "unit.l_histidine_residue",
        'I' => "unit.l_isoleucine_residue",
        'K' => "unit.l_lysine_residue",
        'L' => "unit.l_leucine_residue",
        'M' => "unit.l_methionine_residue",
        'N' => "unit.l_asparagine_residue",
        'P' => "unit.l_proline_residue",
        'Q' => "unit.l_glutamine_residue",
        'R' => "unit.l_arginine_residue",
        'S' => "unit.l_serine_residue",
        'T' => "unit.l_threonine_residue",
        'V' => "unit.l_valine_residue",
        'W' => "unit.l_tryptophan_residue",
        'Y' => "unit.l_tyrosine_residue",
        other => panic!("residue {other}"),
    }
}

/// One chain of `c` from `range`, with its phosphoserines if `phospho`.
fn protein(c: &Casein, range: (usize, usize), phospho: bool, mol: f64) -> ChainPopulation {
    let mut units: BTreeMap<String, u32> = BTreeMap::new();
    for (i, letter) in c.sequence.chars().enumerate() {
        let position = i + 1;
        if position < range.0 || position > range.1 {
            continue;
        }
        let unit = if phospho && c.phosphoserines.contains(&position) {
            assert_eq!(letter, 'S', "{} {position}", c.accession);
            "unit.o_phospho_l_serine_residue"
        } else {
            residue(letter)
        };
        *units.entry(unit.to_owned()).or_default() += 1;
    }
    ChainPopulation {
        mol,
        units,
        links: BTreeMap::new(),
    }
}

#[test]
fn casein_is_a_composition_of_residues_with_a_distribution() {
    let ledger = ledger();
    let elements = els();
    let build = |populations: &[ChainPopulation]| {
        PolymerComponent::from_chains(CASEIN, populations, &ledger, &elements).unwrap()
    };
    // The residue units with H and OH at the ends weigh what UniProt prints
    // for each whole precursor (an outside check of units and ends).
    for c in &CASEINS {
        let one = build(&[protein(c, (1, c.sequence.len()), false, 1.0)]);
        let da = mass(&one) * 1000.0;
        close(da, c.mol_weight, 1.0);
    }
    // Mature alpha-s1, alpha-s2 and beta casein with their phosphates, mixed
    // 4 : 1 : 4 by moles [test value].
    let parts: Vec<ChainPopulation> = CASEINS[..3]
        .iter()
        .zip([4.0e-3, 1.0e-3, 4.0e-3])
        .map(|(c, mol)| protein(c, c.mature, true, mol))
        .collect();
    let mix = build(&parts);
    let lengths: Vec<f64> = parts
        .iter()
        .map(|p| p.units.values().sum::<u32>().into())
        .collect();
    assert_eq!(lengths, [199.0, 207.0, 209.0]);
    let p = elements_of(&mix)["P"];
    close(p, 4.0e-3 * 9.0 + 1.0e-3 * 13.0 + 4.0e-3 * 5.0, 1e-12);
    let s = stats(&mix);
    let total_chains = 9.0e-3;
    let dp_sum: f64 = parts.iter().zip(&lengths).map(|(p, d)| p.mol * d).sum();
    rel(known(s.number_average_dp), dp_sum / total_chains, 1e-12);
    assert!(known(s.dispersity) > 1.0 && known(s.dispersity) < 1.001);
    // Mn is exact; Mw takes the mean residue mass [simplification], close to
    // the molecules one by one.
    let ones: Vec<(f64, f64)> = parts
        .iter()
        .map(|p| {
            let single = ChainPopulation {
                mol: 1.0,
                units: p.units.clone(),
                links: BTreeMap::new(),
            };
            (p.mol, mass(&build(&[single])))
        })
        .collect();
    let first: f64 = ones.iter().map(|(n, m)| n * m).sum();
    let second: f64 = ones.iter().map(|(n, m)| n * m * m).sum();
    rel(
        known(s.number_average_molar_mass),
        first / total_chains,
        1e-9,
    );
    rel(known(s.weight_average_molar_mass), second / first, 3e-4);
    // Nitrogen near the figure for casein (not fitted).
    let nitrogen = elements_of(&mix)["N"] * atomic_g("N") / (mass(&mix) * 1000.0);
    assert!(nitrogen > 0.150 && nitrogen < 0.160, "{nitrogen}");

    // Mixing the three single lots gives the same component.
    let singles: Vec<PolymerComponent> = parts
        .iter()
        .map(|p| build(std::slice::from_ref(p)))
        .collect();
    let merged = singles[0]
        .merged(&singles[1], &ledger, &elements)
        .unwrap()
        .merged(&singles[2], &ledger, &elements)
        .unwrap();
    same_atoms(&elements_of(&merged), &elements_of(&mix));
    rel(
        known(stats(&merged).weight_average_molar_mass),
        known(s.weight_average_molar_mass),
        1e-12,
    );

    // A disulfide inside each alpha-s2 chain (two cysteines): two S-H
    // hydrogens leave each; a second would have no thiol.
    let mut s2 = singles[1].clone();
    let before = elements_of(&s2);
    s2.links = vec![link(
        DISULFIDE,
        Measure::Known(1.0e-3),
        BTreeMap::new(),
        2.0e-3,
    )];
    s2.ends.complete = false;
    valid(&s2).unwrap();
    close(before["H"] - elements_of(&s2)["H"], 2.0e-3, 1e-15);
    close(before["S"], elements_of(&s2)["S"], 1e-15);
    let mut twice = s2.clone();
    twice.links[0] = link(DISULFIDE, Measure::Known(2.0e-3), BTreeMap::new(), 4.0e-3);
    refused(&twice, "Thiol sites exhausted");
    let mut uncounted = s2.clone();
    uncounted.links[0].count = Measure::Unmeasured;
    refused(&uncounted, "a fixed link is counted");

    // Casein as it arrives from milk: its composition measured, its
    // molecules not.
    let total = mix.units_mol();
    let fractions: BTreeMap<String, f64> = mix
        .units
        .iter()
        .map(|(u, n)| (u.clone(), n / total))
        .collect();
    let technical =
        PolymerComponent::from_unit_mass(CASEIN, &fractions, 2.0, &ledger, &elements).unwrap();
    close(mass(&technical), 2.0, 1e-9);
    assert_eq!(stats(&technical).number_average_dp, Measure::Unmeasured);
    let both = technical.merged(&mix, &ledger, &elements).unwrap();
    assert_eq!(stats(&both).number_average_molar_mass, Measure::Unmeasured);
    let mut wrong: BTreeMap<String, f64> = fractions.clone();
    *wrong.values_mut().next().unwrap() += 0.1;
    assert!(PolymerComponent::from_unit_mass(CASEIN, &wrong, 1.0, &ledger, &elements).is_err());

    // Formalin-hardened casein forms peptide methylene bridges across side-chain amines (POLY1c Q7).
    let bridges = 0.05 * technical.units_mol();
    let mut hardened = technical.clone();
    let before = elements_of(&hardened);
    hardened.links.push(link(
        "link.peptide_methylene_bridge",
        Measure::Known(bridges),
        atoms(&[("C", bridges), ("H", 2.0 * bridges)]),
        2.0 * bridges,
    ));
    hardened.gel(Measure::Unmeasured).unwrap();
    valid(&hardened).unwrap();
    close(elements_of(&hardened)["C"] - before["C"], bridges, 1e-12);
    close(elements_of(&hardened)["H"], before["H"], 1e-12);
}

// ------------------------------------------------------ phenolic resin

fn resin(phenol: f64, links: Vec<Link>, topology: Topology) -> PolymerComponent {
    PolymerComponent {
        record: RESIN.into(),
        units: [(PHENOL.to_owned(), phenol)].into(),
        topology,
        ends: Default::default(),
        links,
        bound_atoms: BTreeMap::new(),
    }
}

fn methylene(bridges: f64) -> Link {
    link(
        METHYLENE,
        Measure::Known(bridges),
        atoms(&[("C", bridges), ("H", 2.0 * bridges)]),
        2.0 * bridges,
    )
}

fn methylol(groups: f64) -> Link {
    link(
        METHYLOL,
        Measure::Known(groups),
        atoms(&[("C", groups), ("H", 3.0 * groups), ("O", groups)]),
        groups,
    )
}

#[test]
fn phenolic_resin_is_phenol_units_and_bridges_up_to_a_network() {
    let ledger = ledger();
    let elements = els();
    let network = |sol| Topology::Network {
        soluble_fraction: sol,
    };
    // The ideal fully cured resin: 1.5 bridges a phenol, C7.5H6O each
    // (PET1a 3.4). One kg takes 0.839 kg phenol and 0.402 kg formaldehyde and
    // gives off 0.241 kg water.
    let phenol = 1000.0 / molar_g("C15H12O2") * 2.0;
    let cured = resin(
        phenol,
        vec![methylene(1.5 * phenol)],
        network(Measure::Unmeasured),
    );
    valid(&cured).unwrap();
    close(mass(&cured), 1.0, 1e-9);
    same_atoms(
        &elements_of(&cured),
        &atoms(&[("C", 7.5 * phenol), ("H", 6.0 * phenol), ("O", phenol)]),
    );
    let phenol_kg = phenol * molar_g("C6H6O") / 1000.0;
    let formaldehyde_kg = 1.5 * phenol * molar_g("CH2O") / 1000.0;
    let water_kg = 1.5 * phenol * molar_g("H2O") / 1000.0;
    close(phenol_kg, 0.839, 5e-4);
    close(formaldehyde_kg, 0.402, 5e-4);
    close(water_kg, 0.241, 5e-4);
    close(phenol_kg + formaldehyde_kg, mass(&cured) + water_kg, 1e-12);
    let mut fed = atoms(&[("C", 6.0 * phenol), ("H", 6.0 * phenol), ("O", phenol)]);
    add(
        &mut fed,
        &atoms(&[
            ("C", 1.5 * phenol),
            ("H", 3.0 * phenol),
            ("O", 1.5 * phenol),
        ]),
    );
    let mut out = elements_of(&cured);
    add(
        &mut out,
        &atoms(&[("H", 3.0 * phenol), ("O", 1.5 * phenol)]),
    );
    same_atoms(&fed, &out);
    let x = cured.crosslinking(&ledger, &elements).unwrap();
    close(known(x.bridges_per_unit), 1.5, 1e-12);
    rel(
        known(x.molar_mass_between_bridges),
        1.0 / (3.0 * phenol),
        1e-9,
    );
    assert!(
        cured
            .chain_statistics(&ledger, &elements)
            .unwrap()
            .is_none()
    );

    // Every ortho and para place is taken: not one more group fits.
    let mut over = cured.clone();
    over.links.push(methylol(0.01 * phenol));
    over.links.sort_by(|a, b| a.record.cmp(&b.record));
    refused(&over, "AromaticOrthoPara sites exhausted");

    // A resole: molecules not measured, with methylol groups left on them.
    let resole = |p: f64| {
        resin(
            p,
            vec![methylene(0.4 * p), methylol(0.9 * p)],
            Topology::UNMEASURED_CHAINS,
        )
    };
    let (first, second) = (resole(2.0), resole(3.0));
    valid(&first).unwrap();
    // Methylol groups hang on one ring: they are not crosslinks.
    close(
        known(first.crosslinking(&ledger, &elements).unwrap().bridges_mol),
        0.8,
        1e-12,
    );
    let together = first.merged(&second, &ledger, &elements).unwrap();
    valid(&together).unwrap();
    same_atoms(&elements_of(&together), &elements_of(&resole(5.0)));
    let mut cure = together.clone();
    cure.gel(Measure::Known(0.2)).unwrap();
    valid(&cure).unwrap();
    // A novolac of known molecules: linear trimers and pentamers of rings,
    // each held by one bridge fewer than its rings (C20H18O3, C34H30O5).
    let oligomer = |mol: f64, rings: u32, bridges: u32| ChainPopulation {
        mol,
        units: counts(&[(PHENOL, rings)]),
        links: counts(&[(METHYLENE, bridges)]),
    };
    let build = |p: &[ChainPopulation]| PolymerComponent::from_chains(RESIN, p, &ledger, &elements);
    let novolac = build(&[oligomer(0.1, 3, 2), oligomer(0.05, 5, 4)]).unwrap();
    assert!(novolac.ends.atoms.is_empty() && !novolac.ends.complete);
    same_atoms(
        &elements_of(&novolac),
        &atoms(&[
            ("C", 0.1 * 20.0 + 0.05 * 34.0),
            ("H", 0.1 * 18.0 + 0.05 * 30.0),
            ("O", 0.1 * 3.0 + 0.05 * 5.0),
        ]),
    );
    // Rings with too few bridges are not those molecules.
    for bridges in [0, 1] {
        let error = build(&[oligomer(0.1, 3, bridges)]).unwrap_err().to_string();
        assert!(error.contains("too few bridges"), "{error}");
    }
    let mut loose = novolac.clone();
    loose.links.clear();
    refused(&loose, "too few bridges");
    // A varying bridge is not built from a count.
    let error = PolymerComponent::from_chains(
        RUBBER,
        &[ChainPopulation {
            mol: 0.1,
            units: counts(&[(ISOPRENE, 100)]),
            links: counts(&[(SULFUR_BRIDGE, 1)]),
        }],
        &ledger,
        &elements,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("not counted"), "{error}");
    rel(
        known(stats(&novolac).weight_average_dp),
        (0.1 * 9.0 + 0.05 * 25.0) / 0.55,
        1e-12,
    );

    // Two gels mixed: the soluble part is the mass-weighted mean, unmeasured
    // if either is; molecules and gel do not combine.
    let a = resin(1.0, vec![methylene(1.4)], network(Measure::Known(0.1)));
    let b = resin(3.0, vec![methylene(3.9)], network(Measure::Known(0.3)));
    let ab = a.merged(&b, &ledger, &elements).unwrap();
    let Topology::Network { soluble_fraction } = ab.topology else {
        panic!("not a network");
    };
    rel(
        known(soluble_fraction),
        (0.1 * mass(&a) + 0.3 * mass(&b)) / (mass(&a) + mass(&b)),
        1e-12,
    );
    let c = resin(1.0, vec![methylene(1.2)], network(Measure::Unmeasured));
    let ac = a.merged(&c, &ledger, &elements).unwrap();
    assert_eq!(ac.topology, network(Measure::Unmeasured));
    assert!(a.merged(&first, &ledger, &elements).is_err());
}

// ---------------------------------------------------------------- lots

#[test]
fn lots_keep_polymers_through_mixing_splitting_saving_and_loading() {
    let ledger = ledger();
    let elements = els();
    let cellulose = chains(CELLULOSE, &[(1.0e-3, &[(GLUCOSE, 1500)])]);
    let one: BTreeMap<String, f64> = [(ISOPRENE.to_owned(), 1.0)].into();
    let mut rubber =
        PolymerComponent::from_unit_mass(RUBBER, &one, 0.5, &ledger, &elements).unwrap();
    rubber.links = vec![link(
        SULFUR_BRIDGE,
        Measure::Unmeasured,
        atoms(&[("S", 0.2)]),
        0.05,
    )];
    rubber.gel(Measure::Known(0.04)).unwrap();
    let resole = resin(1.0, vec![methylol(0.5)], Topology::UNMEASURED_CHAINS);
    let gel = resin(
        1.0,
        vec![methylene(1.3)],
        Topology::Network {
            soluble_fraction: Measure::Unmeasured,
        },
    );
    let parts = vec![
        cellulose.clone(),
        rubber.clone(),
        resole.clone(),
        gel.clone(),
    ];
    let mixture = lot(&[(WATER, Phase::Liquid, 2.0)], parts.clone());
    // One part per polymer and form: a resin's molecules and its gel stay
    // apart.
    assert_eq!(mixture.polymers.len(), 4);
    let mut expected = atoms(&[("H", 4.0), ("O", 2.0)]);
    let mut expected_kg = 2.0 * molar_g("H2O") / 1000.0;
    for p in &parts {
        add(&mut expected, &elements_of(p));
        expected_kg += mass(p);
    }
    same_atoms(&mixture.element_mol(&ledger, &elements).unwrap(), &expected);
    close(
        mixture.mass_kg(&ledger, &elements).unwrap(),
        expected_kg,
        1e-12,
    );
    assert_eq!(mixture.charge_mol(&ledger, &elements).unwrap(), 0.0);

    // The order the parts are given in does not show.
    let reversed = lot(
        &[(WATER, Phase::Liquid, 2.0)],
        parts.iter().rev().cloned().collect(),
    );
    let text = mixture.save_toml().unwrap();
    assert_eq!(reversed.save_toml().unwrap(), text);
    // TOML and JSON give the same lot back, and saving again the same bytes.
    let loaded = OrganicLot::load_toml(&text, &ledger, &elements).unwrap();
    assert_eq!(loaded, mixture);
    assert_eq!(loaded.save_toml().unwrap(), text);
    let json = serde_json::to_string(&mixture).unwrap();
    let from_json: OrganicLot = serde_json::from_str(&json).unwrap();
    assert_eq!(from_json, mixture);
    from_json.validate(&ledger, &elements).unwrap();

    // Splitting and pouring back.
    let (taken, rest) = mixture.split(0.25, &ledger, &elements).unwrap();
    close(
        taken.mass_kg(&ledger, &elements).unwrap(),
        0.25 * expected_kg,
        1e-12,
    );
    let back = taken.merged(&rest, &ledger, &elements).unwrap();
    assert_eq!(back.polymers.len(), 4);
    same_atoms(&back.element_mol(&ledger, &elements).unwrap(), &expected);
    let (all, nothing) = mixture.split(1.0, &ledger, &elements).unwrap();
    assert_eq!(all.polymers.len(), 4);
    assert!(nothing.polymers.is_empty());

    // Two lots each holding cellulose pour into one part.
    let more = lot(&[], vec![cellulose.clone()]);
    let poured = mixture.merged(&more, &ledger, &elements).unwrap();
    assert_eq!(poured.polymers.len(), 4);
    let part = poured
        .polymers
        .iter()
        .find(|p| p.record == CELLULOSE)
        .unwrap();
    close(part.units_mol(), 3.0, 1e-12);
    rel(known(stats(part).weight_average_dp), 1500.0, 1e-12);

    // A lot written with an unordered or repeated part is refused or put
    // right on loading.
    let mut unordered = mixture.clone();
    unordered.polymers.swap(0, 1);
    assert!(unordered.validate(&ledger, &elements).is_err());
    unordered.normalize().unwrap();
    assert_eq!(unordered, mixture);
    let mut unknown = text.replace(GLUCOSE, "unit.unknown");
    assert!(OrganicLot::load_toml(&unknown, &ledger, &elements).is_err());
    unknown = text.replace("dp_square_sum = { known = ", "dp_square_sum = { known = -");
    assert!(OrganicLot::load_toml(&unknown, &ledger, &elements).is_err());
    unknown = text.replace("form = \"chains\"", "form = \"chains\"\nextra = 1");
    assert!(OrganicLot::load_toml(&unknown, &ledger, &elements).is_err());

    // A bare disulfide bond (no atoms of its own) writes and reads back.
    let mut s_s = PolymerComponent::from_unit_mass(
        CASEIN,
        &[("unit.l_cysteine_residue".to_owned(), 1.0)].into(),
        0.1,
        &ledger,
        &elements,
    )
    .unwrap();
    s_s.links = vec![link(DISULFIDE, Measure::Known(0.1), BTreeMap::new(), 0.2)];
    let bonded = self::lot(&[], vec![s_s]);
    let written = bonded.save_toml().unwrap();
    assert_eq!(
        OrganicLot::load_toml(&written, &ledger, &elements).unwrap(),
        bonded
    );
}

#[test]
fn lots_saved_before_polymers_keep_their_bytes() {
    let ledger = ledger();
    let elements = els();
    let old = "material = \"substance.toluene\"\norigin = \"before-poly1a\"\n\n[ledger]\nversion = \"ledger-1\"\ncontent_hash = \"fnv1a64:0123456789abcdef\"\n\n[[components]]\nrecord = \"substance.toluene\"\nphase = \"l\"\nmol = 1.25\n";
    let lot = OrganicLot::load_toml(old, &ledger, &elements).unwrap();
    assert!(lot.polymers.is_empty());
    let saved = lot.save_toml().unwrap();
    let current = chemifacta_core::ledger::LedgerStamp::current().content_hash;
    assert_eq!(saved, old.replace("fnv1a64:0123456789abcdef", &current));
    let json = serde_json::to_string(&lot).unwrap();
    assert!(!json.contains("polymers"), "{json}");
}

#[test]
fn nothing_drops_polymers_silently() {
    let ledger = ledger();
    let elements = els();
    let cellulose = chains(CELLULOSE, &[(1.0e-4, &[(GLUCOSE, 100)])]);
    // The reaction runner has no record for what a polymer does.
    let nitration = super::org1b_organic::sample_toluene_nitration_record();
    let (registry, _) = VerifiedReactionRegistry::from_catalog(
        [ReactionCatalogEntry::Verified(Box::new(nitration.clone()))],
        &ledger,
        &elements,
    )
    .unwrap();
    let feed = lot(
        &[
            ("substance.toluene", Phase::Liquid, 1.0),
            ("species.legacy_069", Phase::Liquid, 1.2),
            ("species.legacy_047", Phase::Liquid, 1.5),
            (WATER, Phase::Liquid, 3.0),
        ],
        Vec::new(),
    );
    let conditions = ReactionRunConditions {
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
    registry
        .execute_reaction(&nitration.id, &feed, &conditions, &ledger, &elements)
        .unwrap();
    let with_cellulose = feed
        .with_polymers(vec![cellulose.clone()], &ledger, &elements)
        .unwrap();
    let error = registry
        .execute_reaction(
            &nitration.id,
            &with_cellulose,
            &conditions,
            &ledger,
            &elements,
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            OrganicError::Refused {
                reason: RefusalReason::PolymerInFeed,
                ..
            }
        ),
        "{error}"
    );
    // The bench still's data cover spirits only: a polymer is not one.
    let spirit = lot(&[(WATER, Phase::Liquid, 3.0)], Vec::new());
    binary::spirit_of(&spirit, &ledger, &elements).unwrap();
    let thickened = spirit
        .with_polymers(vec![cellulose], &ledger, &elements)
        .unwrap();
    assert!(binary::spirit_of(&thickened, &ledger, &elements).is_err());
}
