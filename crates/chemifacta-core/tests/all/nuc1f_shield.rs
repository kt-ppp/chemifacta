//! NUC1f: the dose falls with the square of the distance and behind a shield by
//! the attenuation of Hubbell 1969 with the build-up (1 + mu x).
use chemifacta_core::element::ElementTable;
use chemifacta_core::nuclear::{
    NuclideTable,
    dose::{Shield, ShieldMaterial, gamma_dose_rate_msv_per_h, shielded_dose_rate_msv_per_h},
    ore::OreSeries,
    radiation::RadiationTable,
};

fn shield(material: ShieldMaterial, thickness_cm: f64) -> Option<Shield> {
    Some(Shield {
        material,
        thickness_cm,
    })
}

#[test]
fn the_tables_read_back_and_the_edges_keep_both_sides() {
    // The tabulated points, and the lead K edge at 88 keV.
    for (m, e, mu) in [
        (ShieldMaterial::Lead, 1.0, 0.0690),
        (ShieldMaterial::Water, 1.0, 0.0707),
        (ShieldMaterial::Concrete, 1.0, 0.0637),
        (ShieldMaterial::Lead, 0.088, 1.62),
        (ShieldMaterial::Lead, 0.1, 5.23),
    ] {
        let got = m.mass_attenuation(e).unwrap();
        assert!((got - mu).abs() < 1e-9 * mu, "{m:?} {e}: {got}");
    }
    assert!(ShieldMaterial::Lead.mass_attenuation(0.0881).unwrap() > 7.0);
    assert!(ShieldMaterial::Lead.mass_attenuation(11.0).is_err());
    // 5 cm of lead at 1 MeV: mu x = 0.069 * 11.34 * 5.
    let x: f64 = 0.069 * 11.34 * 5.0;
    let got = shield(ShieldMaterial::Lead, 5.0)
        .unwrap()
        .transmission(1.0)
        .unwrap();
    assert!((got - (1.0 + x) * (-x).exp()).abs() < 1e-12);
}

#[test]
fn the_dose_falls_with_distance_and_thickness() {
    let el = ElementTable::builtin().unwrap();
    let t = NuclideTable::builtin().unwrap();
    let r = RadiationTable::builtin().unwrap();
    let lot = chemifacta_core::metallurgy::lot::Lot::new(
        "material.uraninite_ore",
        "test",
        vec![chemifacta_core::metallurgy::lot::Component::Chemical {
            record: "test.UO2".into(),
            formula: "UO2".into(),
            phase: "s".into(),
            mol: 100.0,
        }],
    )
    .with_series_nuclides(&t, OreSeries::Uranium, &el)
    .unwrap();
    let inv = lot.nuclides.as_deref().unwrap();
    let at = |d: f64, s: Option<Shield>| shielded_dose_rate_msv_per_h(inv, &t, &r, d, s).unwrap();
    let open = at(1.0, None);
    assert!(open > 0.0);
    assert_eq!(open, gamma_dose_rate_msv_per_h(inv, &t, &r, 1.0).unwrap());
    assert!((at(3.0, None) * 9.0 / open - 1.0).abs() < 1e-12);
    for m in ShieldMaterial::ALL {
        assert!((at(1.0, shield(m, 0.0)) / open - 1.0).abs() < 1e-12);
        let mut last = open;
        for cm in [1.0, 5.0, 10.0, 20.0, 50.0] {
            let now = at(1.0, shield(m, cm));
            assert!(now < last, "{m:?} {cm}: {now} {last}");
            last = now;
        }
        assert!((at(2.0, shield(m, 10.0)) * 4.0 / at(1.0, shield(m, 10.0)) - 1.0).abs() < 1e-12);
    }
    // For one thickness lead stops the most, water the least.
    let [lead, water, concrete] = ShieldMaterial::ALL.map(|m| at(1.0, shield(m, 10.0)));
    assert!(lead < concrete && concrete < water);
}
