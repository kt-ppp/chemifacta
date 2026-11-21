//! MET1d-2b: the slag liquidus interpolated in the measured CaO-Al2O3-SiO2
//! points (PP440-L, Rankin and Wright 1915) and the 10 % MgO plane, its
//! range, and the hearth rule (coordinator's answer on SLAG1a 5, case B-2).

use chemifacta_core::metallurgy::{
    ash,
    lot::{AshAnalysis, Component, Lot, species_molar_mass},
    slag::{self, Liquidus, Magnesia, OutOfRange, judge, liquidus},
    thermo::Species,
};

fn k(c: f64) -> f64 {
    c + 273.15
}

fn ternary(cao: f64, al2o3: f64, sio2: f64) -> Liquidus {
    liquidus(cao, al2o3, sio2, 0.0, 0.0).unwrap()
}

#[test]
fn measured_points_are_returned_as_printed() {
    // Rankin and Wright Table II-IV, VII and PP440-L Table 26 (interior and
    // boundary points): the interpolation passes through them.
    for (cao, al, si, c) in [
        (35.0, 15.0, 50.0, 1330.0),   // Table II column 7 (SLAG1a's example)
        (40.0, 10.0, 50.0, 1416.0),   // Table II
        (25.0, 25.0, 50.0, 1466.0),   // Table III
        (40.0, 30.0, 30.0, 1558.0),   // Table IV
        (50.0, 15.0, 35.0, 1500.0),   // Table VII
        (38.0, 20.0, 42.0, 1265.0),   // D
        (23.25, 14.75, 62.0, 1165.0), // B
        (34.8, 17.6, 47.6, 1307.0),   // b
        (48.27, 0.0, 51.73, 1544.0),  // CaSiO3, Table 8
    ] {
        let got = ternary(cao, al, si).kelvin().unwrap();
        assert!((got - k(c)).abs() < 1e-6, "{cao}/{al}/{si}: {got}");
    }
}

#[test]
fn binary_lime_silica_is_solid_at_1600_k() {
    // CaO-SiO2 (SLAG1a 4): the lowest liquid of the binary is the 1436 C
    // eutectic (1709.15 K); no binary composition melts at 1600 K.
    for cao in [36.1, 40.0, 45.0, 48.27, 50.0, 54.5, 55.5, 60.0] {
        let l = ternary(cao, 0.0, 100.0 - cao).kelvin().unwrap();
        assert!(l >= 1709.15 - 1e-9, "{cao}: {l}");
    }
    // The tridymite side of the eutectic is outside the measured range.
    assert_eq!(
        ternary(30.0, 0.0, 70.0),
        Liquidus::Outside(OutOfRange::Composition)
    );
}

#[test]
fn alumina_brings_the_liquidus_below_1600_k_only_in_part() {
    // E (1310 C) and F (1335 C) at 11.8 % Al2O3: either side of 1600 K.
    let e = ternary(47.2, 11.8, 41.0).kelvin().unwrap();
    let f = ternary(48.3, 11.8, 39.9).kelvin().unwrap();
    assert!(e < 1600.0 && f > 1600.0, "{e} {f}");
    // The IRON1a slags projected on the three oxides (FeO left out): the
    // 19th-century Dowlais and Tipton slags melt below 1600 K, the 1902-1903
    // Edgar Thomson and Bilston ones above it.
    let dowlais = ternary(30.99, 14.73, 41.85).kelvin().unwrap();
    let tipton = ternary(41.26, 13.30, 39.40).kelvin().unwrap();
    let thomson = ternary(42.88, 14.67, 34.58).kelvin().unwrap();
    let bilston = ternary(40.31, 19.94, 29.81).kelvin().unwrap();
    assert!(dowlais < 1600.0 && tipton < 1600.0, "{dowlais} {tipton}");
    assert!(thomson > 1600.0 && bilston > thomson, "{thomson} {bilston}");
    assert!(bilston < 1800.0);
}

#[test]
fn a_boundary_takes_the_higher_field_and_is_continuous() {
    // On the CaSiO3-anorthite boundary between b and D both fields meet.
    let mid = |t: f64| {
        let (b, d) = ([34.8, 17.6, 47.6], [38.0, 20.0, 42.0]);
        let x: Vec<f64> = (0..3).map(|i| b[i] + t * (d[i] - b[i])).collect();
        ternary(x[0], x[1], x[2]).kelvin().unwrap()
    };
    let expected = k(1307.0) + 0.5 * (k(1265.0) - k(1307.0));
    assert!((mid(0.5) - expected).abs() < 1e-6);
    // Small steps across a field boundary change little (no jumps).
    let a = ternary(37.0, 18.0, 45.0).kelvin().unwrap();
    let b = ternary(37.001, 18.0, 44.999).kelvin().unwrap();
    assert!((a - b).abs() < 0.1);
}

#[test]
fn magnesia_other_oxides_and_the_range() {
    // Up to 10 % MgO, linear between the planes of the same field (melilite
    // = gehlenite on the 10 % plane): a gehlenite-field slag near D/E.
    let base = ternary(40.0, 20.0, 40.0);
    let Liquidus::Within {
        kelvin: t0, field, ..
    } = &base
    else {
        panic!("{base:?}")
    };
    assert_eq!(field, "geh");
    let at = |m: f64| liquidus(40.0, 20.0, 40.0, m * 100.0 / (100.0 - m), 0.0).unwrap();
    let t10 = match at(10.0) {
        Liquidus::Within {
            kelvin,
            magnesia: Magnesia::Interpolated,
            ..
        } => kelvin,
        other => panic!("{other:?}"),
    };
    let t5 = at(5.0).kelvin().unwrap();
    assert!((t5 - 0.5 * (t0 + t10)).abs() < 1e-6, "{t0} {t5} {t10}");
    // Here the 10 % plane lies higher (MET1d-2b.2: the higher value wins).
    assert!(t10 > *t0 + 0.5, "the 10 % plane is higher here: {t0} {t10}");
    assert_eq!(at(10.5), Liquidus::Outside(OutOfRange::Magnesia));
    // Where the 10 % plane lies lower (the anorthite field), the ternary value
    // as it is (MgO lowers the liquidus: conservative).
    let an = ternary(20.0, 25.0, 55.0).kelvin().unwrap();
    match liquidus(20.0, 25.0, 55.0, 100.0 / 9.0, 0.0).unwrap() {
        Liquidus::Within {
            magnesia: Magnesia::Ternary,
            kelvin,
            field,
        } => assert!(field == "an" && kelvin == an, "{field} {kelvin} {an}"),
        other => panic!("{other:?}"),
    }
    // The CaSiO3 field has no triangle on the 10 % plane: up to 10 % MgO the
    // ternary value (rich-ore charcoal slags), more is outside the range.
    for mgo in [0.5, 3.0, 11.0] {
        match liquidus(35.0, 5.0, 60.0, mgo, 0.0).unwrap() {
            Liquidus::Within {
                magnesia: Magnesia::Ternary,
                kelvin,
                ..
            } => assert!((kelvin - k(1408.0)).abs() < 1e-6),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        liquidus(35.0, 5.0, 60.0, 11.2, 0.0).unwrap(),
        Liquidus::Outside(OutOfRange::Magnesia)
    );
    // The other oxides (FeO, alkalis, the unresolved ash ...) up to 10 % of
    // the slag (MET1d-2b.1), with the ternary value unchanged.
    assert_eq!(
        liquidus(35.0, 5.0, 60.0, 0.0, 11.0).unwrap().kelvin(),
        ternary(35.0, 5.0, 60.0).kelvin()
    );
    assert_eq!(
        liquidus(35.0, 5.0, 60.0, 0.0, 11.2).unwrap(),
        Liquidus::Outside(OutOfRange::OtherOxides)
    );
    // MgO has its own 10 % (it no longer adds to the other oxides).
    assert!(
        liquidus(35.0, 5.0, 60.0, 5.0, 11.0)
            .unwrap()
            .kelvin()
            .is_some()
    );
    assert_eq!(
        liquidus(0.0, 0.0, 0.0, 0.0, 3.0).unwrap(),
        Liquidus::Outside(OutOfRange::NoSlag)
    );
    assert!(liquidus(-1.0, 0.0, 1.0, 0.0, 0.0).is_err());
}

#[test]
fn the_hearth_follows_the_slag_within_the_data() {
    let (floor, cap) = (1600.0, 1800.0);
    // Below the floor: the hearth stays at 1600 K and the slag flows.
    let j = judge(ternary(38.0, 20.0, 42.0), floor, cap, 0.0);
    assert!(j.flows && j.hearth_k == floor);
    // Above the floor: the hearth is the liquidus (plus the superheat).
    let l = ternary(40.0, 5.0, 55.0);
    let j = judge(l.clone(), floor, cap, 0.0);
    assert!(j.flows && (j.hearth_k - k(1449.0)).abs() < 1e-6);
    let j = judge(l, floor, cap, 25.0);
    assert!((j.hearth_k - k(1449.0) - 25.0).abs() < 1e-6);
    // Above the data: not flowing, the hearth at the top.
    let j = judge(ternary(55.0, 5.0, 40.0), floor, cap, 0.0);
    assert!(!j.flows && j.hearth_k == cap);
    // Outside the measured range: not flowing, the hearth at the floor.
    let j = judge(ternary(20.0, 0.0, 80.0), floor, cap, 0.0);
    assert!(!j.flows && j.hearth_k == floor);
    // MET1d-2b.1: outside the range only through the other oxides or MgO,
    // the slag does not flow but the hearth stays at the ternary liquidus
    // (more ash over the limit must not make the hearth cheaper); without a
    // ternary value the hearth is at the floor.
    let j = slag::judge_slag([40.0, 5.0, 55.0, 0.0, 12.0], floor, cap, 0.0).unwrap();
    assert_eq!(j.liquidus, Liquidus::Outside(OutOfRange::OtherOxides));
    assert!(!j.flows && (j.hearth_k - k(1449.0)).abs() < 1e-6);
    let j = slag::judge_slag([35.0, 5.0, 60.0, 12.0, 0.0], floor, cap, 0.0).unwrap();
    assert_eq!(j.liquidus, Liquidus::Outside(OutOfRange::Magnesia));
    assert!(!j.flows && (j.hearth_k - k(1408.0)).abs() < 1e-6);
    let j = slag::judge_slag([55.0, 5.0, 40.0, 0.0, 20.0], floor, cap, 0.0).unwrap();
    assert!(!j.flows && j.hearth_k == cap);
    let j = slag::judge_slag([20.0, 0.0, 80.0, 0.0, 0.0], floor, cap, 0.0).unwrap();
    assert!(!j.flows && j.hearth_k == floor);
    // Within the range, the same as `judge`.
    let j = slag::judge_slag([40.0, 5.0, 55.0, 0.0, 1.0], floor, cap, 0.0).unwrap();
    assert_eq!(j, judge(ternary(40.0, 5.0, 55.0), floor, cap, 0.0));
    // Deterministic.
    assert_eq!(
        format!("{:?}", ternary(37.3, 12.1, 50.6)),
        format!("{:?}", slag::liquidus(37.3, 12.1, 50.6, 0.0, 0.0).unwrap())
    );
}

#[test]
fn ash_analyses_split_the_ash_and_conserve_its_mass() {
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    let rows = ash::rows().unwrap();
    // The 12 COALQUAL rows of regions 1-3, the B510 No.390 and pine
    // stand-ins; SO3 never becomes a component.
    assert_eq!(rows.len(), 14);
    for r in rows {
        let a = r.analysis();
        a.validate().unwrap();
        let lot = Lot::new(
            "material.coal",
            "test",
            vec![Component::Unresolved {
                record: if r.material == "coal" {
                    "material.coal_ash".into()
                } else {
                    "material.wood_ash".into()
                },
                mass_kg: 2.0,
            }],
        )
        .with_ash(&a, &e)
        .unwrap();
        assert!((lot.mass_kg(&e).unwrap() - 2.0).abs() < 1e-12);
        assert!(
            lot.components
                .iter()
                .all(|c| !matches!(c, Component::Chemical { formula, .. } if formula == "SO3"))
        );
        let rest: f64 = lot.unresolved_kg().values().sum();
        assert!((rest - 2.0 * (1.0 - a.component_percent() / 100.0)).abs() < 1e-12);
    }
    // The stand-ins are marked and keep the unknown part.
    let coke = ash::for_sample("usbm-b510-390").unwrap().unwrap();
    assert!(coke.proxy && (coke.component_percent() - 88.53).abs() < 1e-9);
    let pine = ash::for_sample("usgs-sir2004-5292-pine").unwrap().unwrap();
    assert!(pine.proxy && pine.percent["P2O5"] == 15.31);
    assert!(
        ash::for_sample("usgs-sir2004-5292-poplar")
            .unwrap()
            .is_none()
    );
    // A mixture of two seams by ash mass; a seam without one adds to the rest.
    let a = ash::for_sample("W214796").unwrap().unwrap();
    let m = AshAnalysis::mixed(&[(1.0, Some(&a)), (1.0, None)]).unwrap();
    assert!((m.percent["SiO2"] - a.percent["SiO2"] / 2.0).abs() < 1e-12);
    // A lot without unanalysed ash cannot take an analysis.
    let quartz = Lot::new(
        "material.hematite_ore",
        "t",
        vec![Component::Phase {
            species: Species::Quartz,
            mol: 1.0 / species_molar_mass(Species::Quartz, &e).unwrap(),
        }],
    );
    assert!(quartz.with_ash(&a, &e).is_err());
}
