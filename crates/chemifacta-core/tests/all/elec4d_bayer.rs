//! ELEC4d: the Bayer process keeps every element through the digestion, the washing, the
//! precipitation and the kiln; saturation is PHREEQC's; the ranges are refused.

use std::collections::BTreeMap;

use chemifacta_core::{
    bayer::{self, Error, params::params, species::Sp, works},
    element::ElementTable,
    metallurgy::lot::Lot,
};

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn sum(lots: &[&Lot], e: &ElementTable) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (k, v) in lot.element_mol(e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

fn same(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    for k in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-8 * x.abs().max(y.abs()).max(1.0),
            "{k}: {x} against {y}"
        );
    }
}

fn water(kg: f64, e: &ElementTable) -> Lot {
    let mut inv = bayer::species::Inv::default();
    inv.add(Sp::Water, kg / Sp::Water.kg_per_mol(e).unwrap());
    inv.lot("material.water", "")
}

fn kg_of(lot: &Lot, sp: Sp, e: &ElementTable) -> f64 {
    bayer::species::Inv::from_lot(lot).unwrap().get(sp) * sp.kg_per_mol(e).unwrap()
}

/// The constants are the ones printed in the repository's PHREEQC database.
#[test]
fn the_solubility_constants_are_those_of_the_phreeqc_database() {
    let db = String::from_utf8_lossy(include_bytes!("../../../../data/brine-phreeqc.dat"))
        .replace('\r', "");
    let after = |head: &str| -> &str {
        let at = db.find(head).unwrap_or_else(|| panic!("{head}"));
        &db[at..at + 400]
    };
    let s = &params().unwrap().solubility;
    let numbers = |line: &str| -> Vec<f64> {
        line.split_whitespace()
            .filter_map(|w| w.trim_end_matches(';').parse().ok())
            .collect()
    };
    let line = |block: &str, key: &str| -> Vec<f64> {
        numbers(
            block
                .lines()
                .find(|l| l.trim_start().starts_with(key))
                .unwrap(),
        )
    };
    let gibbsite = after("\nGibbsite\n");
    assert_eq!(line(gibbsite, "-log_k")[0], s.gibbsite_log_k);
    assert_eq!(line(gibbsite, "-delta_h")[0], s.gibbsite_delta_h_kcal);
    let aluminate = after("Al+3 + 4 H2O = Al(OH)4- + 4 H+");
    assert_eq!(line(aluminate, "-analytic"), s.aluminate_analytic);
    let w = after("\nH2O = OH- + H+\n");
    assert_eq!(line(w, "-analytic"), s.water_analytic);
}

#[test]
fn saturation_rises_with_temperature_and_matches_the_table_of_the_study() {
    let x = |c: f64| bayer::saturation_ratio(273.15 + c).unwrap();
    // docs/process/ELEC4-4.md 2: 0.22 at 25 C, 0.47 at 60 C, 0.89 at 145 C.
    assert!((x(25.0) - 0.22).abs() < 0.02, "{}", x(25.0));
    assert!((x(60.0) - 0.47).abs() < 0.02, "{}", x(60.0));
    assert!((x(145.0) - 0.89).abs() < 0.02, "{}", x(145.0));
    assert!(x(25.0) < x(60.0) && x(60.0) < x(105.0) && x(105.0) < x(165.0));
}

#[test]
fn every_step_keeps_every_element() {
    let e = elements();
    let ore = works::reference_ore(&e).unwrap().scaled(0.001); // 1 kg
    let liquor = bayer::make_liquor(1.2, 5.0, &e).unwrap();
    let d = bayer::digest(&ore, &liquor, 418.15, 5400.0, &e).unwrap();
    same(
        &sum(&[&ore, &liquor], &e),
        &sum(&[&d.liquor, &d.residue], &e),
    );
    assert!(d.report.gibbsite_dissolved > 0.99, "{:?}", d.report);
    assert!(d.report.boehmite_dissolved < 0.05, "{:?}", d.report);
    assert!(d.report.clay_reacted > 0.99, "{:?}", d.report);
    assert!(d.report.ratio_end < d.report.ratio_saturation);
    assert!(d.report.heat_j > 0.0);
    // 8 NaOH to 6 SiO2: 0.89 kg of caustic soda a kg of reactive silica.
    let silica = bayer::assay_solid(&ore, &e).unwrap().reactive_silica;
    let soda_kg = d.report.soda_in_silicate_mol * 0.039_997;
    assert!(
        (soda_kg / silica - 0.888).abs() < 0.01,
        "{soda_kg} {silica}"
    );

    let w = bayer::separate_and_wash(&d.liquor, &d.residue, 3, &e).unwrap();
    same(
        &sum(&[&d.liquor, &d.residue, &water(w.wash_water_kg, &e)], &e),
        &sum(&[&w.liquor, &w.mud], &e),
    );
    // One more washing loses less soda and takes more water.
    let more = bayer::separate_and_wash(&d.liquor, &d.residue, 4, &e).unwrap();
    assert!(more.caustic_lost_mol < w.caustic_lost_mol);
    assert!(more.wash_water_kg > w.wash_water_kg);

    // A strong cooled liquor on seed gives hydrate back, to saturation at most.
    let strong = bayer::digest(
        &ore.scaled(3.0),
        &bayer::make_liquor(1.2, 5.0, &e).unwrap(),
        418.15,
        5400.0,
        &e,
    )
    .unwrap();
    let mut seed = bayer::species::Inv::default();
    seed.add(Sp::Gibbsite, 1.0 / Sp::Gibbsite.kg_per_mol(&e).unwrap());
    let seed = seed.lot(bayer::HYDRATE, "");
    let p = bayer::precipitate(&strong.liquor, Some(&seed), 308.15, 172_800.0, &e).unwrap();
    same(
        &sum(&[&strong.liquor, &seed], &e),
        &sum(&[&p.liquor, &p.hydrate], &e),
    );
    assert!(p.report.precipitated_mol > 0.0, "{:?}", p.report);
    assert!(p.report.ratio_end >= p.report.ratio_saturation - 1e-12);
    // Without seed, nothing.
    let bare = bayer::precipitate(&strong.liquor, None, 308.15, 172_800.0, &e).unwrap();
    assert_eq!(bare.report.precipitated_mol, 0.0);

    let c = bayer::calcine(&p.hydrate, 1373.15, 3600.0, &e).unwrap();
    same(&sum(&[&p.hydrate], &e), &sum(&[&c.alumina, &c.vapour], &e));
    assert_eq!(c.converted, 1.0);
    assert!(kg_of(&c.alumina, Sp::Alumina, &e) > 0.6);
    // A cool kiln leaves hydrate.
    let cool = bayer::calcine(&p.hydrate, 573.15, 600.0, &e).unwrap();
    assert!(cool.converted < 0.1);
    same(
        &sum(&[&p.hydrate], &e),
        &sum(&[&cool.alumina, &cool.vapour], &e),
    );
}

/// The kiln's heat is the enthalpy of its products less that of its charge.
#[test]
fn the_kiln_takes_about_two_gigajoules_a_tonne() {
    let e = elements();
    let mut cake = bayer::species::Inv::default();
    cake.add(Sp::Gibbsite, 2.0);
    let c = bayer::calcine(&cake.lot(bayer::HYDRATE, ""), 1373.15, 3600.0, &e).unwrap();
    // 1 mol of Al2O3: 185 kJ of reaction at 298 K and the warming of the products.
    assert!(c.heat_j > 185_000.0 && c.heat_j < 450_000.0, "{}", c.heat_j);
}

#[test]
fn a_works_day_closes_and_a_hot_digestion_takes_the_boehmite() {
    let e = elements();
    let ore = works::reference_ore(&e).unwrap();
    let setting = works::Setting::standard().unwrap();
    let d = works::run_day(&ore, &[], setting, &e).unwrap();
    let naoh = d.merchant_naoh_kg / 0.039_997;
    let mut inn = sum(&[&ore, &water(d.wash_water_kg, &e)], &e);
    for k in ["Na", "O", "H"] {
        *inn.entry(k.into()).or_default() += naoh;
    }
    // NaOH by its own atomic masses: allow for the rounding of 39.997.
    let out = sum(&[&d.alumina, &d.mud, &d.vapour], &e);
    for k in inn.keys() {
        let (x, y) = (inn[k], out.get(k).copied().unwrap_or(0.0));
        assert!((x - y).abs() <= 1e-5 * x.max(1.0), "{k}: {x} against {y}");
    }
    println!(
        "alumina {:.1} kg, mud {:.1} kg, NaOH {:.1} kg ({:.1} silicate, {:.1} mud), wash {:.0} kg, cooling {:.0} kg, {:?}",
        kg_of(&d.alumina, Sp::Alumina, &e),
        d.mud.mass_kg(&e).unwrap(),
        d.need_naoh_kg,
        d.report.soda_in_silicate_kg,
        d.report.soda_with_mud_kg,
        d.wash_water_kg,
        d.cooling_water_kg,
        d.report
    );
    assert_eq!(d.merchant_naoh_kg, d.need_naoh_kg);
    // The gibbsite less what the mud holds; USGS WSP 1330-C: 80 to 85 % for high-grade ore.
    assert!(
        d.report.recovery > 0.75 && d.report.recovery < 0.85,
        "{:?}",
        d.report
    );
    assert!(d.report.energy.fuel_j > d.report.energy.warming_j + d.report.energy.kiln_j);

    let hot = works::run_day(
        &ore,
        &[],
        works::Setting {
            digestion_k: 513.15,
            ..setting
        },
        &e,
    )
    .unwrap();
    assert!(
        hot.report.recovery > d.report.recovery + 0.05,
        "{:?}",
        hot.report
    );
    assert!(hot.report.energy.warming_j > d.report.energy.warming_j);

    // The works' own caustic first: the merchants bring the rest, none when there is plenty,
    // and its salt leaves with the mud.
    let half = bayer::make_liquor(d.need_naoh_kg / 2.0, 100.0, &e).unwrap();
    let h = works::run_day(&ore, &[&half], setting, &e).unwrap();
    assert!((h.merchant_naoh_kg - d.need_naoh_kg / 2.0).abs() < 1e-6);
    let plenty = bayer::make_liquor(d.need_naoh_kg * 2.0, 100.0, &e).unwrap();
    let q = works::run_day(&ore, &[&plenty], setting, &e).unwrap();
    assert_eq!(q.merchant_naoh_kg, 0.0);
    assert!(q.mud.mass_kg(&e).unwrap() > d.mud.mass_kg(&e).unwrap());

    // The same inputs, the same bits.
    assert_eq!(d, works::run_day(&ore, &[], setting, &e).unwrap());
}

#[test]
fn outside_the_ranges_nothing_is_done() {
    let e = elements();
    let ore = works::reference_ore(&e).unwrap().scaled(0.001);
    let liquor = bayer::make_liquor(1.2, 5.0, &e).unwrap();
    let refused = |r: Result<bayer::Digestion, Error>| matches!(r, Err(Error::Range(_)));
    assert!(refused(bayer::digest(&ore, &liquor, 320.0, 3600.0, &e)));
    assert!(refused(bayer::digest(&ore, &liquor, 600.0, 3600.0, &e)));
    assert!(refused(bayer::digest(&ore, &liquor, 418.15, 0.0, &e)));
    let weak = bayer::make_liquor(0.01, 5.0, &e).unwrap();
    assert!(refused(bayer::digest(&ore, &weak, 418.15, 3600.0, &e)));
    // An ore the model does not know, a liquor with solids.
    assert!(bayer::digest(&liquor, &liquor, 418.15, 3600.0, &e).is_err());
    assert!(bayer::digest(&ore, &ore, 418.15, 3600.0, &e).is_err());
    assert!(bayer::precipitate(&liquor, None, 280.0, 3600.0, &e).is_err());
    assert!(bayer::calcine(&ore, 1373.15, 3600.0, &e).is_err());
    assert!(
        works::Setting {
            digestion_k: 340.0,
            wash_stages: 3
        }
        .check()
        .is_err()
    );
    assert!(
        works::Setting {
            digestion_k: 418.15,
            wash_stages: 0
        }
        .check()
        .is_err()
    );
}
