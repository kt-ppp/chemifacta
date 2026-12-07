//! ADV1f-3: bromine from bittern, potassium bromide, silver bromide emulsion and the gelatin dry
//! plate. Historical statements are compared, never fitted.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    photo::{
        LightSource, Substrate,
        bromine::{displacement_enthalpy_j_per_mol, potassium_bromide, strip, trace_bromide_mol},
        characteristic_curve,
        dry_params::dry_params,
        emulsion::{Emulsion, ksp_agbr},
        params::params,
        process::{mix, solution},
        sheet::PhotoSheet,
        species::{Inv, Sp},
        view::{DryPlateLook, EmulsionTint, view_dry_lot, view_emulsion, view_sheet},
    },
};

const COLD: f64 = 291.15;
const BOILING: f64 = 373.15;

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn sum(parts: &[&Inv]) -> Inv {
    let mut t = Inv::default();
    for p in parts {
        t.merge(p);
    }
    t
}

fn close(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) {
    for k in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(k).copied().unwrap_or(0.0),
            b.get(k).copied().unwrap_or(0.0),
        );
        assert!(
            (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-12),
            "{k}: {x} vs {y}"
        );
    }
}

fn elements_of(inv: &Inv, el: &ElementTable) -> BTreeMap<String, f64> {
    inv.element_mol(el).unwrap()
}

fn water(kg: f64, el: &ElementTable) -> Inv {
    solution(&[], kg, el).unwrap()
}

fn bittern(el: &ElementTable, water_kg: f64) -> Inv {
    solution(
        &[
            (Sp::MgTwo, 3.0),
            (Sp::So4, 0.5),
            (Sp::NaPlus, 0.5),
            (Sp::KPlus, 0.2),
            (Sp::ClMinus, 5.7),
        ],
        water_kg,
        el,
    )
    .unwrap()
}

fn silver_nitrate(el: &ElementTable) -> Inv {
    solution(&[(Sp::AgPlus, 1.0), (Sp::No3, 1.0)], 0.02, el).unwrap()
}

fn bromide(mol: f64) -> Inv {
    Inv(BTreeMap::from([(Sp::KBr, mol)]))
}

fn emulsion(el: &ElementTable) -> Emulsion {
    Emulsion::make(
        0.003,
        &bromide(0.024),
        &silver_nitrate(el),
        &water(0.07, el),
        318.15,
        el,
    )
    .unwrap()
    .0
}

/// Ripened, washed and poured: the usual plate of these tests.
fn plate(el: &ElementTable, ripen_s: f64) -> PhotoSheet {
    let mut em = emulsion(el);
    if ripen_s > 0.0 {
        em.ripen(BOILING, ripen_s).unwrap();
    }
    em.wash(&water(1.0, el), 10800.0, el).unwrap();
    let part = em.take(0.002, el).unwrap();
    PhotoSheet::coat_dry_plate(&part, el).unwrap().0
}

fn developer(el: &ElementTable) -> Inv {
    // Eder: three volumes of potassium oxalate to one of ferrous sulphate.
    let oxalate = solution(&[(Sp::KPlus, 2.4), (Sp::Oxalate, 1.2)], 0.15, el).unwrap();
    let copperas = solution(&[(Sp::Fe2, 0.5), (Sp::So4, 0.5)], 0.05, el).unwrap();
    mix(&[oxalate, copperas], el).unwrap()
}

fn fixer(el: &ElementTable) -> Inv {
    solution(&[(Sp::NaPlus, 2.0), (Sp::S2O3, 1.0)], 0.3, el).unwrap()
}

fn curve(sheet: &PhotoSheet, exposure_ls: &[f64], el: &ElementTable) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = (0..sheet.zones.len())
        .map(|i| {
            (
                exposure_ls[i].log10(),
                sheet.zone_density(i, el, params().unwrap()).unwrap(),
            )
        })
        .collect();
    out.reverse();
    out
}

fn developed_plate(
    el: &ElementTable,
    ripen_s: f64,
    light_s: f64,
    develop_s: f64,
) -> (PhotoSheet, Vec<(f64, f64)>) {
    let mut sheet = plate(el, ripen_s);
    let r = sheet
        .expose(LightSource::Candle { distance_m: 1.0 }, light_s, true)
        .unwrap();
    let mut dev = developer(el);
    sheet.immerse(&mut dev, develop_s, COLD, el).unwrap();
    sheet.immerse(&mut fixer(el), 900.0, COLD, el).unwrap();
    let c = curve(&sheet, &r.exposure_ls, el);
    (sheet, c)
}

#[test]
fn silver_bromide_solubility_from_the_ledger() {
    let log = ksp_agbr().unwrap().log10();
    assert!((log + 12.32).abs() < 0.01, "{log}");
    let dh = displacement_enthalpy_j_per_mol().unwrap();
    assert!((dh + 91_400.0).abs() < 1.0, "{dh}");
}

#[test]
fn stripping_keeps_every_element_with_the_bromide_entered_from_outside() {
    let el = e();
    let bit = bittern(&el, 4.0);
    let trace = trace_bromide_mol(&bit, &el).unwrap();
    let chlorine_kg = bit.get(Sp::ClMinus) * 35.45e-3;
    let bromine_kg = trace * 79.904e-3;
    assert!((bromine_kg / chlorine_kg - 0.0035).abs() < 1e-5);
    // Too little, exactly enough and too much chlorine.
    for ratio in [0.5, 1.0, 1.4] {
        let cl2 = ratio * trace / 2.0;
        let steam = water(0.8, &el);
        let iron = 0.2;
        let (spent, liquor, r) = strip(&bit, cl2, &steam, iron, &el).unwrap();
        let mut input = elements_of(&sum(&[&bit, &steam]), &el);
        *input.entry("Cl".into()).or_default() += 2.0 * cl2;
        *input.entry("Fe".into()).or_default() += iron;
        for (k, v) in &r.outside_input_mol {
            *input.entry(k.clone()).or_default() += v;
        }
        let output = sum(&[&spent, &liquor]);
        close(&input, &elements_of(&output, &el));
        assert!(output.net_charge().abs() < 1e-9);
        assert!(liquor.net_charge().abs() < 1e-9);
        assert_eq!(r.excess_chlorine_mol > 1e-12, ratio > 1.0);
        assert_eq!(liquor.get(Sp::ClMinus) > 1e-12, ratio > 1.0);
        assert!(r.bromine_taken_mol < r.bromine_freed_mol);
        assert!(r.displacement_enthalpy_j < 0.0);
    }
    // More steam carries more of the bromine over.
    let taken = |steam_kg: f64| {
        strip(&bit, trace / 2.0, &water(steam_kg, &el), 0.2, &el)
            .unwrap()
            .2
            .bromine_taken_mol
    };
    assert!(taken(2.0) > taken(0.2));
}

#[test]
fn stripping_refuses_what_it_does_not_model() {
    let el = e();
    let bit = bittern(&el, 4.0);
    let trace = trace_bromide_mol(&bit, &el).unwrap();
    let ok = water(0.8, &el);
    // No free bromine leaves: without the iron the run does not happen.
    assert!(strip(&bit, trace / 2.0, &ok, 1e-4, &el).is_err());
    assert!(strip(&bit, 2.0 * trace, &ok, 0.5, &el).is_err());
    assert!(strip(&bit, 0.0, &ok, 0.5, &el).is_err());
    assert!(strip(&bit, trace / 2.0, &water(20.0, &el), 0.5, &el).is_err());
    assert!(strip(&bittern(&el, 0.01), 1e-6, &water(0.001, &el), 0.5, &el).is_err());
    let mut other = bit.clone();
    other.add(Sp::AgPlus, 0.1);
    other.add(Sp::No3, 0.1);
    assert!(strip(&other, trace / 2.0, &ok, 0.5, &el).is_err());
}

#[test]
fn potash_makes_the_bromide_salt_and_the_balance_closes() {
    let el = e();
    let bit = bittern(&el, 8.0);
    let trace = trace_bromide_mol(&bit, &el).unwrap();
    let (_, liquor, _) = strip(&bit, 0.65 * trace, &water(1.6, &el), 0.3, &el).unwrap();
    let stock = solution(&[(Sp::KPlus, 6.0), (Sp::Co3, 3.0)], 0.4, &el).unwrap();
    let mut potash = stock.clone();
    let (salt, residue, r) = potassium_bromide(&liquor, &mut potash).unwrap();
    let mut out = sum(&[&salt, &residue, &potash]);
    out.add(Sp::Water, r.evaporated_water_mol);
    close(
        &elements_of(&sum(&[&liquor, &stock]), &el),
        &elements_of(&out, &el),
    );
    // The chlorine that came over shows as chloride in the salt.
    assert!(r.potassium_chloride_mol > 0.0 && r.potassium_bromide_mol > 0.0);
    assert!(
        view_dry_lot(&salt.lot("material.potassium_bromide_salt", ""))
            == Some(DryPlateLook::WhiteCrystals)
    );
    let mut little = solution(&[(Sp::KPlus, 6.0), (Sp::Co3, 3.0)], 0.001, &el).unwrap();
    assert!(potassium_bromide(&liquor, &mut little).is_err());
}

#[test]
fn developer_needs_enough_oxalate() {
    let el = e();
    let dev = developer(&el);
    assert!(dev.get(Sp::FeOx2) > 0.0 && dev.get(Sp::FeC2O4) == 0.0);
    assert!(dev.net_charge().abs() < 1e-9);
    assert_eq!(
        view_dry_lot(&dev.lot("material.photo_solution", "")),
        Some(DryPlateLook::RedLiquid)
    );
    // Too much iron: the yellow ferrous oxalate falls, nothing is lost.
    let oxalate = solution(&[(Sp::KPlus, 2.4), (Sp::Oxalate, 1.2)], 0.02, &el).unwrap();
    let copperas = solution(&[(Sp::Fe2, 0.5), (Sp::So4, 0.5)], 0.1, &el).unwrap();
    let before = elements_of(&sum(&[&oxalate, &copperas]), &el);
    let cloudy = mix(&[oxalate, copperas], &el).unwrap();
    assert!(cloudy.get(Sp::FeC2O4) > 0.0);
    assert!(cloudy.net_charge().abs() < 1e-9);
    close(&before, &elements_of(&cloudy, &el));
    assert_eq!(
        view_dry_lot(&cloudy.lot("material.photo_solution", "")),
        Some(DryPlateLook::YellowPrecipitate)
    );
}

#[test]
fn emulsion_ripens_washes_and_keeps_every_element() {
    let el = e();
    let silver = silver_nitrate(&el);
    let salt = bromide(0.024);
    let w = water(0.07, &el);
    let (mut em, r) = Emulsion::make(0.003, &salt, &silver, &w, 318.15, &el).unwrap();
    close(
        &elements_of(&sum(&[&salt, &silver, &w]), &el),
        &elements_of(&em.inv, &el),
    );
    assert!(em.inv.net_charge().abs() < 1e-9);
    assert!((r.excess_bromide_mol - 0.004).abs() < 1e-12);
    assert_eq!(view_emulsion(&em).unwrap().tint, EmulsionTint::Orange);
    let fresh = em.grain_diameter_um;
    let rep = em.ripen(BOILING, 2700.0).unwrap();
    assert!(em.grain_diameter_um > 3.0 * fresh);
    assert!(rep.sensitisation > 5.0 && rep.fog_share < 0.05);
    assert_eq!(view_emulsion(&em).unwrap().tint, EmulsionTint::Green);
    let wash = water(1.0, &el);
    let before = elements_of(&sum(&[&em.inv, &wash]), &el);
    let (washings, rep) = em.wash(&wash, 10800.0, &el).unwrap();
    close(&before, &elements_of(&sum(&[&em.inv, &washings]), &el));
    assert!(rep.removed_share > 0.9);
    // Kept at the boil far too long, it fogs.
    let mut over = emulsion(&el);
    assert!(over.ripen(BOILING, 14400.0).unwrap().fog_share > 0.5);
}

#[test]
fn the_recipes_of_the_time_ripen_by_a_like_amount() {
    // Calibrated (docs/process/ADV1f.md): the three recipes Britannica gives.
    let el = e();
    let done = |t_k: f64, s: f64| emulsion(&el).ripen(t_k, s).unwrap().reference_s;
    for s in [
        done(305.15, 7.0 * 86400.0),
        done(339.15, 6.0 * 3600.0),
        done(BOILING, 2700.0),
    ] {
        assert!((1500.0..4000.0).contains(&s), "{s}");
    }
}

#[test]
fn emulsion_refuses_what_it_does_not_model() {
    let el = e();
    let silver = silver_nitrate(&el);
    let w = water(0.07, &el);
    let make = |g: f64, salt: f64, t: f64| Emulsion::make(g, &bromide(salt), &silver, &w, t, &el);
    assert!(make(0.003, 0.019, 318.15).is_err(), "bromide not in excess");
    assert!(make(0.003, 0.1, 318.15).is_err());
    assert!(make(0.00001, 0.024, 318.15).is_err());
    assert!(make(0.003, 0.024, 290.0).is_err());
    let mut em = emulsion(&el);
    assert!(em.ripen(400.0, 100.0).is_err());
    assert!(em.ripen(310.0, 1e7).is_err());
    assert!(em.wash(&developer(&el), 100.0, &el).is_err());
    assert!(PhotoSheet::coat_dry_plate(&em.clone().take(0.05, &el).unwrap(), &el).is_err());
}

#[test]
fn a_plate_is_poured_developed_and_fixed_with_the_balance_closed() {
    let el = e();
    let mut em = emulsion(&el);
    em.ripen(BOILING, 2700.0).unwrap();
    em.wash(&water(1.0, &el), 10800.0, &el).unwrap();
    let part = em.take(0.002, &el).unwrap();
    let (mut sheet, r) = PhotoSheet::coat_dry_plate(&part, &el).unwrap();
    let mut coated = sheet.total();
    coated.add(Sp::Water, r.evaporated_water_mol);
    close(&elements_of(&part.inv, &el), &elements_of(&coated, &el));
    assert_eq!(sheet.substrate, Substrate::Glass);
    assert!(r.silver_g_per_m2 > 1.0 && r.silver_g_per_m2 < 10.0);
    let seen = view_sheet(&sheet, &el).unwrap();
    assert!(!seen.wet && seen.has_pale_salt && !seen.mirror_like);

    let before_light = sheet.total();
    sheet
        .expose(LightSource::Candle { distance_m: 1.0 }, 100.0, true)
        .unwrap();
    assert_eq!(sheet.total(), before_light, "only the latent image");
    for mut bath in [developer(&el), fixer(&el)] {
        let before = sum(&[&bath, &sheet.total()]);
        let rep = sheet.immerse(&mut bath, 600.0, COLD, &el).unwrap();
        let after = sum(&[&bath, &sheet.total()]);
        close(&elements_of(&before, &el), &elements_of(&after, &el));
        assert!(after.net_charge().abs() < 1e-9);
        assert!(
            rep.developed_mol
                .iter()
                .chain(&rep.dissolved_mol)
                .sum::<f64>()
                > 0.0
        );
    }
    assert!(sheet.total().get(Sp::AgBr) < 0.01 * r.silver_bromide_mol);
    assert!(sheet.total().get(Sp::Ag) > 0.0);
}

#[test]
fn the_dry_plate_is_far_faster_than_the_chloride_paper() {
    let el = e();
    // The ripened plate under a candle at 1 m for 100 s.
    let (_, plate_curve) = developed_plate(&el, 2700.0, 100.0, 300.0);
    let dry = characteristic_curve(&plate_curve).unwrap();
    // Unripened emulsion under 100 times the light.
    let (_, fresh_curve) = developed_plate(&el, 0.0, 10000.0, 300.0);
    let fresh = characteristic_curve(&fresh_curve).unwrap();
    // The chloride paper of ADV1c, physically developed, in the shade for 2 s.
    let salt = solution(&[(Sp::NaPlus, 0.7), (Sp::ClMinus, 0.7)], 0.0008, &el).unwrap();
    let nitrate = solution(&[(Sp::AgPlus, 1.0), (Sp::No3, 1.0)], 0.0008, &el).unwrap();
    let (mut paper, _) = PhotoSheet::coat(Substrate::Paper, &salt, &nitrate, &el).unwrap();
    let r = paper.expose(LightSource::Shade, 2.0, true).unwrap();
    let mut iron = solution(&[(Sp::Fe2, 0.2), (Sp::So4, 0.2)], 0.5, &el).unwrap();
    paper.immerse(&mut iron, 300.0, 298.15, &el).unwrap();
    let chloride = characteristic_curve(&curve(&paper, &r.exposure_ls, &el)).unwrap();

    println!("dry    {dry:?}\nfresh  {fresh:?}\npaper  {chloride:?}");
    println!("dry curve {plate_curve:?}");
    let (d, f, c) = (
        dry.speed_log_e.unwrap(),
        fresh.speed_log_e.unwrap(),
        chloride.speed_log_e.unwrap(),
    );
    assert!(c - d > 1.0, "plate {d} paper {c}");
    assert!(f - d > 1.0, "ripening: {f} to {d}");
    assert!(dry.d_max > 1.0 && dry.fog < 0.3);
}

#[test]
fn bromide_restrains_and_the_same_steps_give_the_same_plate() {
    let el = e();
    let develop = |extra_bromide: f64| {
        let mut sheet = plate(&el, 2700.0);
        sheet
            .expose(LightSource::Candle { distance_m: 1.0 }, 100.0, true)
            .unwrap();
        let mut dev = developer(&el);
        dev.add(Sp::BrMinus, extra_bromide);
        dev.add(Sp::KPlus, extra_bromide);
        sheet.immerse(&mut dev, 120.0, COLD, &el).unwrap();
        sheet
    };
    let a = develop(0.0);
    assert_eq!(a, develop(0.0));
    assert!(develop(0.05).total().get(Sp::Ag) < a.total().get(Sp::Ag));
    let json = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<PhotoSheet>(&json).unwrap(), a);
}

#[test]
fn plate_baths_outside_the_model_are_refused() {
    let el = e();
    let mut sheet = plate(&el, 2700.0);
    let untouched = sheet.clone();
    // Warm baths melt the gelatin; silver baths and acid are not modelled.
    assert!(
        sheet
            .immerse(&mut developer(&el), 60.0, 320.0, &el)
            .is_err()
    );
    assert!(sheet.immerse(&mut developer(&el), 1e6, COLD, &el).is_err());
    let mut silver = silver_nitrate(&el);
    silver.add(Sp::Water, 5.0);
    assert!(sheet.immerse(&mut silver, 60.0, COLD, &el).is_err());
    assert_eq!(sheet, untouched);
    assert!(dry_params().is_ok());
    // And a chloride paper is not put in a bromide bath.
    let salt = solution(&[(Sp::NaPlus, 1.0), (Sp::ClMinus, 1.0)], 0.0008, &el).unwrap();
    let nitrate = solution(&[(Sp::AgPlus, 1.0), (Sp::No3, 1.0)], 0.0008, &el).unwrap();
    let (mut paper, _) = PhotoSheet::coat(Substrate::Paper, &salt, &nitrate, &el).unwrap();
    let mut br = solution(&[(Sp::KPlus, 0.1), (Sp::BrMinus, 0.1)], 0.5, &el).unwrap();
    assert!(paper.immerse(&mut br, 60.0, COLD, &el).is_err());
}
