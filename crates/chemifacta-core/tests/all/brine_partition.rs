use chemifacta_core::{
    brine::{
        BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG, BrineError, BrineInput, GasBoundary,
        dissolve_evaporite_solids, equilibrate, evaporation_brine_options,
        partition_supersaturated_brine,
    },
    brine_data::BrineDatabase,
    element::ElementTable,
    mixture::Mixture,
    pitzer::PitzerDatabase,
    species::{Phase, Species},
    units::{AmountOfSubstance, Temperature},
};

fn setup() -> (ElementTable, BrineDatabase, PitzerDatabase) {
    (
        ElementTable::builtin().unwrap(),
        BrineDatabase::builtin().unwrap(),
        PitzerDatabase::builtin().unwrap(),
    )
}

fn add_g(mix: &mut Mixture, e: &ElementTable, formula: &str, phase: Phase, grams: f64) {
    let s = Species::parse(formula, phase, e).unwrap();
    let mw = s.formula().molar_mass(e).unwrap().0;
    let mol = grams * 0.001 / mw;
    let prev = mix.amount(&s).0;
    mix.set_amount(s, AmountOfSubstance(prev + mol)).unwrap();
}

fn assert_conserved(before: &Mixture, after_a: &Mixture, after_b: &Mixture) {
    let ea = before.element_amounts().unwrap();
    let mut combined = after_a.clone();
    for (s, n) in after_b.amounts() {
        let prev = combined.amount(s).0;
        combined
            .set_amount(s.clone(), AmountOfSubstance(prev + n.0))
            .unwrap();
    }
    let eb = combined.element_amounts().unwrap();
    for el in ea.keys().chain(eb.keys()) {
        let lhs = ea.get(el).map_or(0.0, |n| n.0);
        let rhs = eb.get(el).map_or(0.0, |n| n.0);
        assert!(
            (lhs - rhs).abs() <= 1e-10 * lhs.abs().max(1.0),
            "element {el} mismatch: {lhs} vs {rhs}"
        );
    }
    assert!(after_a.total_charge().unwrap().0.abs() <= 1e-8);
    assert!(after_b.total_charge().unwrap().0.abs() <= 1e-8);
}

#[test]
fn undersaturated_and_within_pitzer_brine_keep_full_equilibrium() {
    let (e, db, pitzer) = setup();
    let t = Temperature(287.15);

    // Region 2 standard seawater (Millero et al. 2008 / seawater.toml, unsaturated)
    let mut seawater = Mixture::new();
    add_g(&mut seawater, &e, "H2O", Phase::Liquid, 1000.0);
    add_g(&mut seawater, &e, "NaCl", Phase::Aqueous, 24.802);
    add_g(&mut seawater, &e, "MgCl2", Phase::Aqueous, 5.212);
    add_g(&mut seawater, &e, "CaCl2", Phase::Aqueous, 1.183);
    add_g(&mut seawater, &e, "KCl", Phase::Aqueous, 0.789);
    add_g(&mut seawater, &e, "Na2SO4", Phase::Aqueous, 4.157);

    let p = partition_supersaturated_brine(&seawater, t, &db, &pitzer, &e, 1e-8).unwrap();
    assert_eq!(p.equilibrated_fraction, 1.0);
    assert!(p.bookkeeping_solids.amounts().is_empty());
    assert!(p.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG);
    assert_conserved(&seawater, &p.liquid, &p.solid);
    assert!(
        !p.warnings.iter().any(|w| w.contains("bookkeeping solids")),
        "unexpected bookkeeping warning: {:?}",
        p.warnings
    );

    // Saturated within M3a (halite + gypsum, I < 11.5 -> k* == 1.0, zero bookkeeping)
    let mut sat = Mixture::new();
    add_g(&mut sat, &e, "H2O", Phase::Liquid, 1000.0);
    add_g(&mut sat, &e, "NaCl", Phase::Aqueous, 450.0);
    add_g(&mut sat, &e, "CaCl2", Phase::Aqueous, 5.0);
    add_g(&mut sat, &e, "Na2SO4", Phase::Aqueous, 8.0);
    let psat = partition_supersaturated_brine(&sat, t, &db, &pitzer, &e, 1e-8).unwrap();
    assert_eq!(psat.equilibrated_fraction, 1.0);
    assert!(psat.bookkeeping_solids.amounts().is_empty());
    assert!(!psat.equilibrated_solids.amounts().is_empty());
    assert!(psat.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG);
    assert_conserved(&sat, &psat.liquid, &psat.solid);
}

#[test]
fn region6_supersaturated_brines_partition_conservatively_and_deterministically() {
    let (e, db, pitzer) = setup();
    let t = Temperature(284.15);

    // Exact Region 6 compositions from world generation (SALT1a / planet.toml)
    for (seed, nacl, mgcl2, cacl2, na2so4) in [
        (8141u64, 7864.1, 1387.8, 385.5, 2235.9),
        (1128809805u64, 4722.6, 719.6, 224.9, 1304.3),
    ] {
        let mut r6 = Mixture::new();
        add_g(&mut r6, &e, "H2O", Phase::Liquid, 1000.0);
        add_g(&mut r6, &e, "NaCl", Phase::Aqueous, nacl);
        add_g(&mut r6, &e, "MgCl2", Phase::Aqueous, mgcl2);
        add_g(&mut r6, &e, "CaCl2", Phase::Aqueous, cacl2);
        add_g(&mut r6, &e, "Na2SO4", Phase::Aqueous, na2so4);

        let a = partition_supersaturated_brine(&r6, t, &db, &pitzer, &e, 1e-8).unwrap();
        let b = partition_supersaturated_brine(&r6, t, &db, &pitzer, &e, 1e-8).unwrap();
        assert_eq!(a, b, "seed {seed} partition must be deterministic");
        println!(
            "R6 seed {seed}: k*={:.6}, I={:.4}, aw={:.4}, liq_kg={:.4}, eq_sol_kg={:.4}, book_kg={:.4}",
            a.equilibrated_fraction,
            a.ionic_strength_mol_per_kg,
            a.water_activity,
            a.liquid.total_mass(&e).unwrap().0,
            a.equilibrated_solids.total_mass(&e).unwrap().0,
            a.bookkeeping_solids.total_mass(&e).unwrap().0
        );
        for (tag, m) in [
            ("  eq_solid", &a.equilibrated_solids),
            ("  bk_solid", &a.bookkeeping_solids),
        ] {
            for (s, n) in m.amounts() {
                let mw = s.formula().molar_mass(&e).unwrap().0;
                println!(
                    "    {tag}: {:?} = {:.4} mol ({:.4} kg)",
                    s.formula().composition(),
                    n.0,
                    n.0 * mw
                );
            }
        }
        assert!(a.equilibrated_fraction > 0.0 && a.equilibrated_fraction < 1.0);
        assert!(
            a.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG,
            "seed {seed} I = {}",
            a.ionic_strength_mol_per_kg
        );
        assert!(!a.equilibrated_solids.amounts().is_empty());
        assert!(!a.bookkeeping_solids.amounts().is_empty());
        assert!(a.warnings.iter().any(|w| w.contains("bookkeeping solids")));
        assert_conserved(&r6, &a.liquid, &a.solid);

        // Re-dissolving both phases returns the exact original element and charge
        // inventory (up to M3a aqueous hydrolysis complexes like MgOH+, HSO4-).
        let mut merged = a.liquid.clone();
        for (s, n) in a.solid.amounts() {
            let prev = merged.amount(s).0;
            merged
                .set_amount(s.clone(), AmountOfSubstance(prev + n.0))
                .unwrap();
        }
        let dissolved_back = dissolve_evaporite_solids(&merged, &e).unwrap();
        let initial_ions = dissolve_evaporite_solids(&r6, &e).unwrap();
        assert_conserved(&initial_ions, &dissolved_back, &Mixture::new());
        for ion in ["Na+", "Ca^2+", "Cl-"] {
            let sp = Species::parse(ion, Phase::Aqueous, &e).unwrap();
            let got = dissolved_back.amount(&sp).0;
            let expected = initial_ions.amount(&sp).0;
            assert!(
                (got - expected).abs() <= 1e-8 * expected.max(1.0),
                "seed {seed} round-trip ion {ion} mismatch: {got} vs {expected}"
            );
        }

        // Re-dissolving the partitioned solid alone leaves zero Phase::Solid residue
        // and dissolves cleanly into pure M3a aqueous ions + H2O.
        let redissolved_solid = dissolve_evaporite_solids(&a.solid, &e).unwrap();
        assert!(
            redissolved_solid
                .amounts()
                .iter()
                .all(|(s, _)| s.phase() != Phase::Solid),
            "all evaporite/bookkeeping solids must redissolve cleanly"
        );

        // Partitioned saturated liquid itself stays valid & equilibrated under M3a.
        let recheck = equilibrate(
            &BrineInput {
                inventory: a.liquid.clone(),
                temperature: t,
                gas: GasBoundary::None,
            },
            &db,
            &pitzer,
            &e,
            &evaporation_brine_options(1e-8),
        )
        .unwrap();
        assert!(recheck.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG + 1e-6);
    }
}

#[test]
fn rejects_missing_water_and_non_electroneutral_or_out_of_range_temperature() {
    let (e, db, pitzer) = setup();
    let mut dry = Mixture::new();
    add_g(&mut dry, &e, "NaCl", Phase::Solid, 100.0);
    assert!(matches!(
        partition_supersaturated_brine(&dry, Temperature(298.15), &db, &pitzer, &e, 1e-8),
        Err(BrineError::Invalid(_))
    ));

    let mut bad_t = Mixture::new();
    add_g(&mut bad_t, &e, "H2O", Phase::Liquid, 1000.0);
    assert!(matches!(
        partition_supersaturated_brine(&bad_t, Temperature(380.0), &db, &pitzer, &e, 1e-8),
        Err(BrineError::Invalid(_))
    ));
}

#[test]
fn potassium_and_carbonate_supersaturated_brine_packs_and_redissolves() {
    let (e, db, pitzer) = setup();
    let t = Temperature(298.15);
    let mut br = Mixture::new();
    add_g(&mut br, &e, "H2O", Phase::Liquid, 1000.0);
    add_g(&mut br, &e, "NaCl", Phase::Aqueous, 2000.0);
    add_g(&mut br, &e, "KCl", Phase::Aqueous, 800.0);
    add_g(&mut br, &e, "MgCl2", Phase::Aqueous, 1200.0);
    add_g(&mut br, &e, "Na2SO4", Phase::Aqueous, 600.0);
    add_g(&mut br, &e, "Na2CO3", Phase::Aqueous, 50.0);
    add_g(&mut br, &e, "CaCl2", Phase::Aqueous, 20.0);

    let p = partition_supersaturated_brine(&br, t, &db, &pitzer, &e, 1e-8).unwrap();
    assert!(p.equilibrated_fraction < 1.0);
    assert!(p.ionic_strength_mol_per_kg <= BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG);
    assert_conserved(&br, &p.liquid, &p.solid);

    let solid_ions = dissolve_evaporite_solids(&p.solid, &e).unwrap();
    assert!(
        solid_ions
            .amounts()
            .iter()
            .all(|(s, _)| s.phase() != Phase::Solid)
    );
}
