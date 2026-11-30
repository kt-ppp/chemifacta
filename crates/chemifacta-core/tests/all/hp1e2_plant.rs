//! HP1e-2: the nitric acid works' chemistry per kg of acid
//! (`nitric::plant`), on HP1e's core (whose steps refuse out-of-range
//! conditions and keep the elements; the works' solve checks them again).

use chemifacta_core::{
    element::ElementTable,
    nitric::{
        NitricError, Refusal, SulfuricAcid, absorption::strength_limit, molar_mass_kg, plant::*,
    },
};

fn solve(method: NitricMethod, towers: u32, water_c: u32) -> NitricTemplate {
    (*template(PlantConditions {
        method,
        towers,
        water_c,
    })
    .unwrap())
    .clone()
}

/// Every method, tower count and a cold, the cooling and a warm water.
#[test]
fn the_works_templates_keep_the_elements_and_the_strength() {
    let el = ElementTable::builtin().unwrap();
    for method in NitricMethod::ALL {
        for towers in 1..=8 {
            for water_c in [1, 10, 15, 25, 40] {
                // The solve itself checks the elements, with and without the
                // soda tower.
                let t = solve(method, towers, water_c);
                let m = |f: &str| molar_mass_kg(f, &el).unwrap();
                assert!((t.product.nitric_acid * m("HNO3") - 1.0).abs() < 1e-9);
                let limit = strength_limit(f64::from(water_c) + 273.15).unwrap();
                let strength = t.product_strength(&el).unwrap();
                match method {
                    // The retort's distillate is stronger than the towers'.
                    NitricMethod::Retort => {
                        assert!(strength > 0.8, "{towers} {water_c}: {strength}")
                    }
                    NitricMethod::Oxidation => {
                        assert!(strength <= limit + 1e-9, "{towers} {water_c}: {strength}");
                        // River water is added up to the limit; with few
                        // towers the gas's own water alone may leave the
                        // acid weaker.
                        assert!(
                            strength > limit - 1e-3 || t.tower_water_mol == 0.0,
                            "{towers} {water_c}: {strength} {limit}"
                        );
                    }
                }
                assert!(t.cooling_heat_j > 0.0);
                assert_eq!(t.chiller_heat_j > 0.0, water_c < 15, "{water_c}");
                let soda = t.soda.as_ref().expect("the tail has oxides");
                assert!(soda.carbonate_mol > soda.liquor.sodium_carbonate);
                let oxides = NitricTemplate::oxides_kg(&t.tail, &el).unwrap();
                assert!(oxides > NitricTemplate::oxides_kg(&soda.gas, &el).unwrap());
            }
        }
    }
}

#[test]
fn the_retort_takes_the_gretna_ratio_and_the_oxidation_the_yield() {
    let el = ElementTable::builtin().unwrap();
    let m = |f: &str| molar_mass_kg(f, &el).unwrap();
    let r = solve(NitricMethod::Retort, 4, 15);
    let nitre = r.nitre_mol * m("NaNO3");
    let acid = r.sulfuric_acid_mol * m("H2SO4");
    assert!((1.33..1.40).contains(&nitre), "{nitre}");
    assert!((1.29..1.35).contains(&acid), "{acid}");
    assert!((r.sulfuric_acid_mol / r.nitre_mol - 0.838).abs() < 1e-9);
    assert!(
        (1.6..1.8).contains(&(r.pot_heat_j / 1e6)),
        "{}",
        r.pot_heat_j
    );
    assert!(r.spill.nitric_acid > 0.0);
    // HP1e's comparison with Gretna: about 31 % free acid in the cake.
    let free = r.cake.free_acid_fraction(&el).unwrap();
    assert!((0.28..0.35).contains(&free), "{free}");
    assert!((oxidation_yield().unwrap() - 0.92).abs() < 5e-3);
    let one = solve(NitricMethod::Oxidation, 1, 15);
    let eight = solve(NitricMethod::Oxidation, 8, 15);
    // More towers: less ammonia and fewer oxides to the air.
    assert!(eight.ammonia_mol < one.ammonia_mol);
    assert!(eight.tail.nitrogen_oxide_n() < 0.1 * one.tail.nitrogen_oxide_n());
    let per_kg = eight.ammonia_mol * m("NH3");
    assert!((0.29..0.32).contains(&per_kg), "{per_kg}");
    assert!(eight.gauze_k.unwrap() > 1050.0);
    assert_eq!(eight.pot_heat_j, 0.0);
}

#[test]
fn the_chamber_acid_is_boiled_down_to_92_percent() {
    let el = ElementTable::builtin().unwrap();
    let m = |f: &str| molar_mass_kg(f, &el).unwrap();
    // 62.3 % chamber acid.
    let feed = SulfuricAcid {
        sulfuric_acid: 1.0 / m("H2SO4"),
        water: (0.377 / 0.623) / m("H2O"),
    };
    let c = concentrate(&feed, &el).unwrap();
    let strength = c.acid.mass_fraction(&el).unwrap();
    assert!((strength - 0.92).abs() < 1e-9, "{strength}");
    assert!((c.acid.water + c.evaporated_water_mol - feed.water).abs() < 1e-9);
    // About 1.9 MJ for the water of each kg of H2SO4 (its latent heat and
    // the heat of dilution).
    assert!((1.0e6..2.5e6).contains(&c.heat_j), "{}", c.heat_j);
    let strong = SulfuricAcid {
        sulfuric_acid: 1.0,
        water: 0.1,
    };
    let kept = concentrate(&strong, &el).unwrap();
    assert_eq!((kept.acid, kept.heat_j), (strong, 0.0));
    assert!(concentrate(&SulfuricAcid::default(), &el).is_err());
}

#[test]
fn the_works_refuses_outside_the_model() {
    for (towers, water_c, why) in [
        (0, 15, Refusal::TowersRange),
        (9, 15, Refusal::TowersRange),
        (4, 0, Refusal::TemperatureRange),
        (4, 41, Refusal::TemperatureRange),
    ] {
        for method in NitricMethod::ALL {
            let e = template(PlantConditions {
                method,
                towers,
                water_c,
            })
            .unwrap_err();
            assert!(
                matches!(&e, NitricError::Refused(r) if *r == why),
                "{towers} {water_c}: {e:?}"
            );
        }
    }
}
