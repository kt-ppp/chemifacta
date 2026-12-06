//! ADV1c: photographic silver chloride and the silver mirror. Historical numbers are compared as
//! ranges, never fitted.

use chemifacta_core::{
    element::ElementTable,
    photo::{
        LightSource, Substrate, characteristic_curve,
        chem::{development_log10_k_from_gibbs, development_thermo, ksp_agcl_log10_from_gibbs},
        mirror::{Reducer, silver_mirror},
        params::params,
        process::{dissolve_silver, mix, recover_silver, solution},
        sheet::PhotoSheet,
        species::{Inv, Sp},
    },
};

const T: f64 = 298.15;

fn e() -> ElementTable {
    ElementTable::builtin().unwrap()
}

fn elements_of(inv: &Inv, el: &ElementTable) -> std::collections::BTreeMap<String, f64> {
    inv.element_mol(el).unwrap()
}

fn close(a: &std::collections::BTreeMap<String, f64>, b: &std::collections::BTreeMap<String, f64>) {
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

fn salt(el: &ElementTable) -> Inv {
    solution(&[(Sp::NaPlus, 1.0), (Sp::ClMinus, 1.0)], 0.0008, el).unwrap()
}

fn nitrate(el: &ElementTable, per_kg: f64) -> Inv {
    solution(&[(Sp::AgPlus, per_kg), (Sp::No3, per_kg)], 0.0008, el).unwrap()
}

#[test]
fn development_constant_from_the_ledger() {
    let t = development_thermo().unwrap();
    let k = t.k(T);
    assert!((3.0..7.0).contains(&k), "K = {k}");
    let k2 = 10f64.powf(development_log10_k_from_gibbs().unwrap());
    assert!((k / k2 - 1.0).abs() < 0.05, "{k} vs {k2}");
}

#[test]
fn ksp_setting_agrees_with_the_ledger_gibbs_rows() {
    let v = ksp_agcl_log10_from_gibbs().unwrap();
    assert!(
        (v - params().unwrap().equilibrium.ksp_agcl_log10).abs() < 0.1,
        "{v}"
    );
}

#[test]
fn coating_expose_develop_fix_keep_every_element() {
    let el = e();
    let p = params().unwrap();
    let (mut sheet, rep) =
        PhotoSheet::coat(Substrate::Paper, &salt(&el), &nitrate(&el, 1.0), &el).unwrap();
    assert!(rep.silver_chloride_mol > 0.0 && rep.free_silver_mol >= 0.0);
    let before = elements_of(&sheet.total(), &el);
    let r = sheet.expose(LightSource::Sun, 20.0, true).unwrap();
    // Chlorine leaves: add it back for the balance.
    let mut after = elements_of(&sheet.total(), &el);
    *after.entry("Cl".into()).or_insert(0.0) += r.chlorine_mol * 2.0;
    close(&before, &after);
    let mut bath = solution(&[(Sp::Fe2, 0.1), (Sp::So4, 0.1)], 0.5, &el).unwrap();
    let mut total_before = bath.clone();
    total_before.merge(&sheet.total());
    let b0 = elements_of(&total_before, &el);
    let c0 = total_before.net_charge();
    let rep = sheet.immerse(&mut bath, 120.0, T, &el).unwrap();
    assert!(rep.developed_mol.iter().sum::<f64>() >= 0.0);
    let mut total_after = bath.clone();
    total_after.merge(&sheet.total());
    close(&b0, &elements_of(&total_after, &el));
    assert!((total_after.net_charge() - c0).abs() < 1e-9);
    let _ = p;
}

#[test]
fn fixing_removes_the_salt_and_the_silver_stays_accounted_for() {
    let el = e();
    let (mut sheet, _) =
        PhotoSheet::coat(Substrate::Paper, &salt(&el), &nitrate(&el, 1.0), &el).unwrap();
    sheet.expose(LightSource::Sun, 10.0, true).unwrap();
    let mut fix = solution(&[(Sp::NaPlus, 0.4), (Sp::S2O3, 0.2)], 0.5, &el).unwrap();
    fix.add(Sp::NaPlus, 0.0);
    let mut all = fix.clone();
    all.merge(&sheet.total());
    let ag0 = all.element_mol(&el).unwrap()["Ag"];
    let b0 = elements_of(&all, &el);
    let rep = sheet.immerse(&mut fix, 600.0, T, &el).unwrap();
    assert!(rep.dissolved_mol.iter().sum::<f64>() > 0.0);
    let mut all2 = fix.clone();
    all2.merge(&sheet.total());
    close(&b0, &elements_of(&all2, &el));
    assert!((all2.element_mol(&el).unwrap()["Ag"] - ag0).abs() < 1e-12);
    let left: f64 = sheet.zones.iter().map(|z| z.inv.get(Sp::AgCl)).sum();
    assert!(
        left < 0.5 * sheet.zones.iter().map(|z| z.agcl_initial_mol).sum::<f64>(),
        "{left}"
    );
}

#[test]
fn dissolving_silver_in_nitric_acid_balances() {
    let el = e();
    let mut acid = Inv::default();
    acid.add(Sp::Hno3, 1.0);
    acid.add(Sp::Water, 3.0);
    let (sol, gas, rep) = dissolve_silver(0.3, &acid, &el).unwrap();
    assert!((rep.dissolved_mol - 0.3).abs() < 1e-9);
    let mut before = acid.clone();
    before.add(Sp::Ag, 0.3);
    let mut after = sol.clone();
    for (g, n) in &gas {
        let f = chemifacta_core::formula::Formula::parse(g, &el).unwrap();
        for (x, k) in f.composition() {
            *after.0.entry(Sp::Water).or_insert(0.0) += 0.0;
            let _ = (x, k, n);
        }
    }
    let mut ea = after.element_mol(&el).unwrap();
    for (g, n) in &gas {
        let f = chemifacta_core::formula::Formula::parse(g, &el).unwrap();
        for (x, k) in f.composition() {
            *ea.entry(x.to_string()).or_insert(0.0) += f64::from(*k) * n;
        }
    }
    close(&elements_of(&before, &el), &ea);
}

#[test]
fn ammoniacal_silver_speciates_and_balances() {
    let el = e();
    let a = nitrate(&el, 0.5);
    let n = solution(&[(Sp::Nh3, 3.0)], 0.0008, &el).unwrap();
    let before = {
        let mut t = a.clone();
        t.merge(&n);
        t
    };
    let m = mix(&[a, n], &el).unwrap();
    assert!(m.get(Sp::AgNh3Two) > 0.0);
    close(&elements_of(&before, &el), &elements_of(&m, &el));
    assert!(m.net_charge().abs() < 1e-9);
}

#[test]
fn silver_mirror_forms_a_film_and_keeps_silver() {
    let el = e();
    let a = nitrate(&el, 0.5);
    let n = solution(&[(Sp::Nh3, 3.0)], 0.0008, &el).unwrap();
    let r = solution(&[(Sp::Formaldehyde, 1.0)], 0.0008, &el).unwrap();
    let mut liquid = mix(&[a, n, r], &el).unwrap();
    let mut plate = PhotoSheet::plate(params().unwrap());
    let mut total = liquid.clone();
    total.merge(&plate.total());
    let b0 = elements_of(&total, &el);
    let rep = silver_mirror(
        &mut plate,
        &mut liquid,
        Reducer::Formaldehyde,
        600.0,
        T,
        &el,
    )
    .unwrap();
    assert!(rep.on_glass_mol > 0.0);
    let mut t2 = liquid.clone();
    t2.merge(&plate.total());
    close(&b0, &elements_of(&t2, &el));
    assert!(rep.thickness_nm > 0.0);
}

#[test]
fn iron_takes_silver_out_of_a_used_fixing_bath() {
    let el = e();
    let mut bath = solution(&[(Sp::NaPlus, 0.4), (Sp::S2O3, 0.2)], 0.5, &el).unwrap();
    bath.add(Sp::AgS2O3Two, 0.01);
    bath.add(Sp::NaPlus, 0.03);
    bath.add(Sp::S2O3, -0.0);
    assert!(bath.net_charge().abs() < 1e-9);
    let mut iron = 0.2;
    let b0 = {
        let mut t = bath.clone();
        t.add(Sp::Iron, iron);
        elements_of(&t, &el)
    };
    let rep = recover_silver(&mut bath, &mut iron, 3600.0, T, &el).unwrap();
    assert!(rep.silver_mol > 0.0);
    let mut t = bath.clone();
    t.add(Sp::Iron, iron);
    close(&b0, &elements_of(&t, &el));
}

#[test]
fn refuses_out_of_range_input() {
    let el = e();
    let (mut sheet, _) =
        PhotoSheet::coat(Substrate::Paper, &salt(&el), &nitrate(&el, 1.0), &el).unwrap();
    assert!(sheet.expose(LightSource::Sun, -1.0, true).is_err());
    assert!(
        sheet
            .expose(LightSource::Candle { distance_m: 0.0 }, 10.0, true)
            .is_err()
    );
    let mut bath = solution(&[(Sp::Fe2, 0.1), (Sp::So4, 0.1)], 0.5, &el).unwrap();
    assert!(sheet.immerse(&mut bath, 60.0, 500.0, &el).is_err());
}

#[test]
fn characteristic_curve_rises_with_exposure_and_is_deterministic() {
    let el = e();
    let run = || {
        let (mut sheet, _) =
            PhotoSheet::coat(Substrate::Paper, &salt(&el), &nitrate(&el, 0.6), &el).unwrap();
        sheet.expose(LightSource::Shade, 30.0, true).unwrap();
        let mut bath = solution(&[(Sp::Fe2, 0.2), (Sp::So4, 0.2)], 0.5, &el).unwrap();
        bath.add(Sp::AgPlus, 0.0);
        sheet.immerse(&mut bath, 300.0, T, &el).unwrap();
        (0..sheet.zones.len())
            .map(|i| sheet.zone_density(i, &el, params().unwrap()).unwrap())
            .collect::<Vec<_>>()
    };
    let a = run();
    assert_eq!(a, run());
    assert!(a[0] >= a[a.len() - 1], "{a:?}");
    let pts: Vec<(f64, f64)> = a
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| (i as f64 * 0.3, *d))
        .collect();
    assert!(characteristic_curve(&pts).is_some());
}

fn developed_wedge(el: &ElementTable, src: LightSource, secs: f64) -> (Vec<f64>, f64, f64) {
    let sal = solution(&[(Sp::NaPlus, 0.7), (Sp::ClMinus, 0.7)], 0.0008, el).unwrap();
    let (mut sheet, _) = PhotoSheet::coat(Substrate::Paper, &sal, &nitrate(el, 1.0), el).unwrap();
    sheet.expose(src, secs, true).unwrap();
    let mut bath = solution(&[(Sp::Fe2, 0.2), (Sp::So4, 0.2)], 0.5, el).unwrap();
    let r = sheet.immerse(&mut bath, 300.0, T, el).unwrap();
    let d = (0..sheet.zones.len())
        .map(|i| sheet.zone_density(i, el, params().unwrap()).unwrap())
        .collect();
    (d, r.developed_mol.iter().sum(), r.development_enthalpy_j)
}

#[test]
fn development_gives_an_s_shaped_curve_and_gives_off_the_ledger_heat() {
    let el = e();
    let (d, mol, dh) = developed_wedge(&el, LightSource::Shade, 2.0);
    // Darkest under the most light, falling monotonically down the wedge.
    assert!(d.windows(2).all(|w| w[0] >= w[1] - 1e-12), "{d:?}");
    assert!(d[0] > 1.0 && d[d.len() - 1] < 0.1, "{d:?}");
    // Toe, straight part and shoulder: the slope peaks inside the wedge, not at its ends.
    let slopes: Vec<f64> = d.windows(2).map(|w| w[0] - w[1]).collect();
    let peak = slopes.iter().cloned().fold(0.0, f64::max);
    assert!(
        peak > slopes[0] && peak > slopes[slopes.len() - 1],
        "{slopes:?}"
    );
    // Heat: the reaction enthalpy of the ledger times the silver laid down.
    let h = development_thermo().unwrap().dh_j_per_mol;
    assert!(h < 0.0 && ((dh - h * mol) / dh).abs() < 1e-9);
    // Light unseen by the eye: a short exposure leaves no image before development.
    let el2 = e();
    let sal = solution(&[(Sp::NaPlus, 0.7), (Sp::ClMinus, 0.7)], 0.0008, &el2).unwrap();
    let (mut sheet, _) =
        PhotoSheet::coat(Substrate::Paper, &sal, &nitrate(&el2, 1.0), &el2).unwrap();
    sheet.expose(LightSource::Shade, 2.0, true).unwrap();
    assert!(sheet.zone_density(0, &el2, params().unwrap()).unwrap() < 0.01);
}

#[test]
fn a_brighter_light_moves_the_curve_to_the_left() {
    let el = e();
    let (dim, ..) = developed_wedge(&el, LightSource::Candle { distance_m: 0.3 }, 30.0);
    let (bright, ..) = developed_wedge(&el, LightSource::Shade, 2.0);
    assert!(
        bright.iter().zip(&dim).all(|(b, d)| b >= d),
        "{bright:?} {dim:?}"
    );
}

#[test]
fn printing_out_in_the_sun_takes_minutes() {
    let el = e();
    let sal = solution(&[(Sp::NaPlus, 0.7), (Sp::ClMinus, 0.7)], 0.0008, &el).unwrap();
    let dens = |secs: f64| {
        let (mut sheet, _) =
            PhotoSheet::coat(Substrate::Paper, &sal, &nitrate(&el, 1.0), &el).unwrap();
        sheet.expose(LightSource::Sun, secs, false).unwrap();
        sheet.zone_density(0, &el, params().unwrap()).unwrap()
    };
    assert!(dens(10.0) < 0.05);
    assert!(dens(1800.0) > 0.5);
}

#[test]
fn a_mirror_is_thin_and_reflects_and_sugar_is_slower_than_formaldehyde() {
    let el = e();
    let p = params().unwrap();
    let a = nitrate(&el, 0.1);
    let n = solution(&[(Sp::Nh3, 1.0)], 0.0008, &el).unwrap();
    let run = |red: Reducer, sp: Sp, secs: f64| {
        let r = solution(&[(sp, 0.5)], 0.0008, &el).unwrap();
        let mut liquid = mix(&[a.clone(), n.clone(), r], &el).unwrap();
        let mut plate = PhotoSheet::plate(p);
        silver_mirror(&mut plate, &mut liquid, red, secs, T, &el).unwrap()
    };
    let f = run(Reducer::Formaldehyde, Sp::Formaldehyde, 60.0);
    let g = run(Reducer::InvertSugar, Sp::Sugar, 60.0);
    assert!(f.thickness_nm > g.thickness_nm);
    let done = run(Reducer::Formaldehyde, Sp::Formaldehyde, 3600.0);
    assert!(done.reflectance > 0.9 && done.transmittance < 0.1);
    // Silver is split between the glass and the sludge: all of it is accounted for.
    let ag_total = 0.1 * 0.0008;
    assert!((done.on_glass_mol + done.sludge_mol - ag_total).abs() < 1e-12 + 0.02 * ag_total);
}

#[test]
fn a_sheet_survives_save_and_load_and_a_too_strong_bath_is_refused() {
    let el = e();
    let sal = solution(&[(Sp::NaPlus, 0.7), (Sp::ClMinus, 0.7)], 0.0008, &el).unwrap();
    let (mut sheet, _) = PhotoSheet::coat(Substrate::Paper, &sal, &nitrate(&el, 1.0), &el).unwrap();
    sheet.expose(LightSource::Shade, 2.0, true).unwrap();
    let text = serde_json::to_string(&sheet).unwrap();
    let back: PhotoSheet = serde_json::from_str(&text).unwrap();
    assert_eq!(back, sheet);
    let mut strong = solution(&[(Sp::Fe2, 3.0), (Sp::So4, 3.0)], 0.5, &el).unwrap();
    assert!(back.clone().immerse(&mut strong, 60.0, T, &el).is_err());
    // A bath of a few grams, or none at all.
    let mut tiny = solution(&[(Sp::Fe2, 0.2), (Sp::So4, 0.2)], 0.001, &el).unwrap();
    assert!(back.clone().immerse(&mut tiny, 60.0, T, &el).is_err());
}
