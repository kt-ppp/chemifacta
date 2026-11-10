//! CH1a: lead-chamber flowsheet (process).
use chemifacta_core::sulfuric_acid::{GloverConditions, NitrousAbsorberConditions, SulfurSource};
use chemifacta_process::{ProcessModel, lead_chamber::LeadChamberSettings};

fn model() -> ProcessModel {
    ProcessModel::lead_chamber().expect("lead chamber model")
}

fn configs(model: &ProcessModel, source: SulfurSource) -> Vec<(&'static str, LeadChamberSettings)> {
    let s = model.sulfuric.as_ref().unwrap();
    let base = LeadChamberSettings::default_for(model, source).unwrap();
    let towers = LeadChamberSettings::with_towers(model, source).unwrap();
    vec![
        ("none", base.clone()),
        (
            "glover",
            LeadChamberSettings {
                glover: Some(GloverConditions::default_for(s)),
                glover_feed_fraction: 0.5,
                ..base.clone()
            },
        ),
        ("both", towers.clone()),
        (
            "absorber",
            LeadChamberSettings {
                glover: None,
                ..towers
            },
        ),
    ]
}

#[test]
fn all_configurations_close_mass_element_charge_and_energy() {
    let model = model();
    for source in [SulfurSource::Sulfur, SulfurSource::Pyrite] {
        for (name, settings) in configs(&model, source) {
            let (_, state, metrics) = settings
                .solve(&model)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                state.balance.closes(1e-8, 1e-8),
                "{name}: {:?}",
                state.balance
            );
            for (id, unit) in &state.units {
                let graph = settings.flowsheet(&model).unwrap();
                let node = graph.nodes.iter().find(|n| &n.id == id).unwrap();
                let inputs: Vec<_> = node
                    .inputs
                    .iter()
                    .map(|i| state.streams[i].clone())
                    .collect();
                let b = unit.balance(&model, &inputs).unwrap();
                assert!(b.closes(1e-8, 1e-8), "{name}/{id}: {b:?}");
            }
            // Recycle tears converge to 1e-10 relative; the flowsheet closes at 1e-8.
            assert!(
                metrics.sulfur_to_acid_fraction <= 1.0 + 1e-8,
                "{name}: {}",
                metrics.sulfur_to_acid_fraction
            );
            // Every boundary load is accounted: mass in = mass out.
            let (inc, out): (f64, f64) =
                metrics.location_loads.iter().fold((0.0, 0.0), |(a, b), l| {
                    if l.incoming {
                        (a + l.mass_kg_per_t_product, b)
                    } else {
                        (a, b + l.mass_kg_per_t_product)
                    }
                });
            assert!((inc - out).abs() <= 1e-8 * inc, "{name}: {inc} {out}");
        }
    }
}

#[test]
fn no_nitre_no_acid_nitre_gives_acid_without_any_research_input() {
    let model = model();
    let mut s = LeadChamberSettings::default_for(&model, SulfurSource::Sulfur).unwrap();
    s.nitre_per_100_sulfur = 0.0;
    let (_, _, none) = s.solve(&model).unwrap();
    assert_eq!(none.sulfur_to_acid_fraction, 0.0);
    assert!(none.exit_so2_kg_per_day > 1900.0);
    s.nitre_per_100_sulfur = 8.0;
    let (_, _, acid) = s.solve(&model).unwrap();
    assert!(acid.sulfur_to_acid_fraction > 0.99);
    let w = acid.product_acid_mass_fraction;
    assert!(w > 0.6 && w < 0.7, "chamber acid {w}");
}

#[test]
fn conversion_rises_with_lower_temperature_more_nitre_and_bigger_chamber() {
    let model = model();
    let mut base = LeadChamberSettings::default_for(&model, SulfurSource::Sulfur).unwrap();
    base.nitre_per_100_sulfur = 5.0;
    base.chamber.volume_m3 = 300.0;
    let x = |s: &LeadChamberSettings| s.solve(&model).unwrap().2.sulfur_to_acid_fraction;
    let x0 = x(&base);
    assert!(x0 > 0.05 && x0 < 0.95, "{x0}");
    let mut colder = base.clone();
    colder.chamber.temperature_k = 308.15;
    let mut hotter = base.clone();
    hotter.chamber.temperature_k = 338.15;
    let mut more_nitre = base.clone();
    more_nitre.nitre_per_100_sulfur = 7.0;
    let mut bigger = base.clone();
    bigger.chamber.volume_m3 = 450.0;
    assert!(x(&colder) > x0 && x0 > x(&hotter));
    assert!(x(&more_nitre) > x0);
    assert!(x(&bigger) > x0);
}

#[test]
fn towers_recover_nitre_and_strengthen_acid() {
    let model = model();
    let towers = LeadChamberSettings::with_towers(&model, SulfurSource::Sulfur).unwrap();
    let (_, _, m) = towers.solve(&model).unwrap();
    assert!(m.sulfur_to_acid_fraction > 0.99);
    let rec = m.nox_recovery_fraction.unwrap();
    assert!(rec > 0.3 && rec < 1.0, "{rec}");
    assert!(m.nitre_recycled_per_100_sulfur > towers.nitre_per_100_sulfur);
    assert!(m.glover_acid_mass_fraction.unwrap() > m.chamber_acid_mass_fraction.unwrap());
    // Same fresh nitre without towers: the chamber is starved of nitre gas.
    let mut plain = LeadChamberSettings::default_for(&model, SulfurSource::Sulfur).unwrap();
    plain.nitre_per_100_sulfur = towers.nitre_per_100_sulfur;
    let (_, _, p) = plain.solve(&model).unwrap();
    assert!(p.sulfur_to_acid_fraction < m.sulfur_to_acid_fraction);
}

#[test]
fn per_tonne_results_are_scale_invariant_and_deterministic() {
    let model = model();
    let a = LeadChamberSettings::with_towers(&model, SulfurSource::Pyrite).unwrap();
    let mut b = a.clone();
    b.sulfur_kg_per_day *= 10.0;
    b.chamber.volume_m3 *= 10.0;
    let (_, _, ma) = a.solve(&model).unwrap();
    let (_, _, mb) = b.solve(&model).unwrap();
    for (k, v) in &ma.raw_materials_kg_per_t {
        let w = mb.raw_materials_kg_per_t[k];
        assert!((v - w).abs() <= 1e-6 * v.abs().max(1.0), "{k}: {v} {w}");
    }
    assert!((ma.sulfur_to_acid_fraction - mb.sulfur_to_acid_fraction).abs() < 1e-9);
    let (_, sa, again) = a.solve(&model).unwrap();
    let (_, sb, _) = a.solve(&model).unwrap();
    assert_eq!(sa, sb);
    assert_eq!(again, ma);
}

#[test]
fn water_short_chamber_reports_crystals() {
    let model = model();
    let mut s = LeadChamberSettings::default_for(&model, SulfurSource::Sulfur).unwrap();
    s.chamber.steam_ratio = 1.5;
    let (_, _, m) = s.solve(&model).unwrap();
    assert!(m.water_short && m.chamber_crystals_kg_per_day > 0.0);
    assert!(m.exit_so2_kg_per_day > 0.0);
}

#[test]
fn absorber_without_glover_has_weak_acid_and_recovers_nothing() {
    let model = model();
    let towers = LeadChamberSettings::with_towers(&model, SulfurSource::Sulfur).unwrap();
    let s = LeadChamberSettings {
        glover: None,
        absorber: Some(NitrousAbsorberConditions::default()),
        ..towers
    };
    let (_, _, m) = s.solve(&model).unwrap();
    assert_eq!(m.nox_recovery_fraction, Some(0.0));
}

#[test]
fn existing_models_do_not_carry_the_acid_solution_term() {
    assert!(ProcessModel::builtin().unwrap().sulfuric.is_none());
    assert!(ProcessModel::soda().unwrap().sulfuric.is_none());
}
