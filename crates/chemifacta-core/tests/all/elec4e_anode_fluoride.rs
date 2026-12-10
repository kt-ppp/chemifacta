//! ELEC4e: carbon anodes and synthetic fluorides keep every element and the ash, refuse what is
//! outside their ranges, and give the same bits for the same charge.

use std::collections::BTreeMap;

use chemifacta_core::{
    anode::{self, Parts},
    element::ElementTable,
    fluoride::{self, species::Sp},
    metallurgy::lot::{Component, Lot},
};

fn elements() -> ElementTable {
    ElementTable::builtin().unwrap()
}

type Mols = BTreeMap<String, f64>;

fn sum(lots: &[&Lot], e: &ElementTable) -> Mols {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (k, v) in lot.element_mol(e).unwrap() {
            *out.entry(k).or_insert(0.0) += v;
        }
    }
    out
}

fn same(a: &Mols, b: &Mols) {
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

fn matrix(record: &str, kg: f64, fractions: &[(&str, f64)]) -> Component {
    Component::Matrix {
        record: record.into(),
        mass_kg: kg,
        mass_fractions: fractions.iter().map(|(k, x)| ((*k).into(), *x)).collect(),
    }
}

fn petroleum_coke(kg: f64) -> Lot {
    Lot::new(
        anode::PETROLEUM_COKE,
        "",
        vec![matrix(
            anode::PETROLEUM_COKE,
            kg,
            &[("C", 0.95), ("H", 0.05)],
        )],
    )
}

fn oven_coke(kg: f64) -> Lot {
    let oxide = |record: &str, formula: &str, mol: f64| Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: "s".into(),
        mol,
    };
    Lot::new(
        anode::OVEN_COKE,
        "",
        vec![
            matrix(
                anode::OVEN_COKE,
                0.9 * kg,
                &[
                    ("C", 0.975),
                    ("H", 0.008),
                    ("O", 0.004),
                    ("N", 0.004),
                    ("S", 0.009),
                ],
            ),
            oxide("substance.quartz", "SiO2", 0.05 * kg / 0.060_083),
            oxide("species.legacy_072", "Fe2O3", 0.02 * kg / 0.159_687),
            Component::Unresolved {
                record: "material.coal_ash".into(),
                mass_kg: 0.03 * kg,
            },
        ],
    )
}

fn pitch(kg: f64) -> Lot {
    Lot::new(
        anode::PITCH,
        "",
        vec![matrix(
            anode::PITCH,
            kg,
            &[
                ("C", 0.915),
                ("H", 0.047),
                ("O", 0.022),
                ("N", 0.010),
                ("S", 0.006),
            ],
        )],
    )
}

fn green(coke: &Lot, share: f64, e: &ElementTable) -> (Lot, Lot, Lot) {
    let c = anode::calcine(coke, 1473.15, 14_400.0, e).unwrap();
    let filler = c.coke.mass_kg(e).unwrap();
    let p = pitch(filler * share / (1.0 - share));
    let g = anode::mix(&c.coke, &p, e).unwrap();
    (g, c.coke, p)
}

#[test]
fn calcining_drives_off_the_hydrogen_and_keeps_the_ash() {
    let e = elements();
    for coke in [petroleum_coke(10.0), oven_coke(10.0)] {
        let c = anode::calcine(&coke, 1473.15, 14_400.0, &e).unwrap();
        same(&sum(&[&coke], &e), &sum(&[&c.coke, &c.gas], &e));
        let m = c.coke.element_mol(&e).unwrap();
        assert_eq!(m.get("H"), None);
        assert!((c.coke.mass_kg(&e).unwrap() + c.gas.mass_kg(&e).unwrap() - 10.0).abs() < 1e-9);
        assert_eq!(c.coke.unresolved_kg(), coke.unresolved_kg());
        assert!(c.heat.fuel_j > c.heat.charge_j && c.heat.charge_j > 0.0);
    }
    let c = anode::calcine(&petroleum_coke(1.0), 1473.15, 14_400.0, &e).unwrap();
    // 5 % hydrogen leaves as equal atoms in H2 and CH4: about an eighth of the mass.
    assert!(
        (0.11..0.14).contains(&c.loss_fraction),
        "{}",
        c.loss_fraction
    );
}

#[test]
fn baking_leaves_half_the_binder_and_a_cold_furnace_leaves_it_under_baked() {
    let e = elements();
    let (g, filler, p) = green(&oven_coke(10.0), 0.15, &e);
    same(&sum(&[&filler, &p], &e), &sum(&[&g], &e));
    let hot = anode::bake(&g, 1473.15, 172_800.0, &e).unwrap();
    same(&sum(&[&g], &e), &sum(&[&hot.anode, &hot.volatiles], &e));
    assert_eq!(hot.anode.material, anode::CARBON_ANODE);
    assert_eq!(hot.released, 1.0);
    assert!(anode::assay(&hot.anode, &e).unwrap().volatile < 1e-12);
    // Half the pitch's mass is gone.
    let lost = hot.volatiles.mass_kg(&e).unwrap();
    assert!((lost - 0.5 * p.mass_kg(&e).unwrap()).abs() < 1e-9);
    assert_eq!(hot.anode.unresolved_kg(), g.unresolved_kg());

    let cold = anode::bake(&g, 873.15, 28_800.0, &e).unwrap();
    same(&sum(&[&g], &e), &sum(&[&cold.anode, &cold.volatiles], &e));
    assert_eq!(cold.anode.material, anode::UNDERBAKED_ANODE);
    assert!(anode::assay(&cold.anode, &e).unwrap().volatile > 0.02);
    // A second, hotter firing finishes it.
    let again = anode::bake(&cold.anode, 1473.15, 28_800.0, &e).unwrap();
    assert_eq!(again.anode.material, anode::CARBON_ANODE);
    same(
        &sum(&[&cold.anode], &e),
        &sum(&[&again.anode, &again.volatiles], &e),
    );
    assert!(hot.heat.walls_j > cold.heat.walls_j);
}

#[test]
fn the_furnace_gases_burn_with_air() {
    let e = elements();
    let c = anode::calcine(&oven_coke(5.0), 1473.15, 14_400.0, &e).unwrap();
    let (flue, oxygen) = anode::burn(&c.gas, &e).unwrap();
    let mut want = sum(&[&c.gas], &e);
    *want.entry("O".into()).or_insert(0.0) += 2.0 * oxygen;
    same(&want, &sum(&[&flue], &e));
    assert!(oxygen > 0.0);
}

#[test]
fn the_anode_ranges_are_refused() {
    let e = elements();
    let coke = petroleum_coke(1.0);
    let range = |r: Result<anode::Calcined, anode::Error>| matches!(r, Err(anode::Error::Range(_)));
    assert!(range(anode::calcine(&coke, 1000.0, 14_400.0, &e)));
    assert!(range(anode::calcine(&coke, 1473.15, 60.0, &e)));
    assert!(range(anode::calcine(&coke, f64::NAN, 14_400.0, &e)));
    let c = anode::calcine(&coke, 1473.15, 14_400.0, &e).unwrap();
    let kg = c.coke.mass_kg(&e).unwrap();
    for share in [0.05, 0.30] {
        let p = pitch(kg * share / (1.0 - share));
        assert!(matches!(
            anode::mix(&c.coke, &p, &e),
            Err(anode::Error::Range(_))
        ));
    }
    assert!(anode::mix(&coke, &pitch(0.2), &e).is_err());
    let (g, _, _) = green(&coke, 0.15, &e);
    for (t, s) in [(600.0, 86_400.0), (1800.0, 86_400.0), (1273.15, 60.0)] {
        assert!(matches!(
            anode::bake(&g, t, s, &e),
            Err(anode::Error::Range(_))
        ));
    }
    assert!(anode::bake(&c.coke, 1473.15, 86_400.0, &e).is_err());
    let iron = Lot::new(
        anode::OVEN_COKE,
        "",
        vec![matrix("material.pig_iron", 1.0, &[("Fe", 1.0)])],
    );
    assert!(matches!(
        anode::calcine(&iron, 1473.15, 14_400.0, &e),
        Err(anode::Error::Material)
    ));
}

#[test]
fn a_day_of_the_anode_works_balances_and_repeats() {
    let e = elements();
    let setting = anode::works::Setting::standard().unwrap();
    let coke = oven_coke(100.0);
    let d = anode::works::run_day(&coke, &pitch(1.0), setting, &e).unwrap();
    let used = pitch(d.pitch_kg);
    let mut input = sum(&[&coke, &used], &e);
    *input.entry("O".into()).or_insert(0.0) += 2.0 * d.air_oxygen_mol;
    same(&input, &sum(&[&d.anode, &d.flue], &e));
    assert_eq!(d.anode.material, anode::CARBON_ANODE);
    let ash = Parts::read(&d.anode, &["material.anode_carbon"], &e)
        .unwrap()
        .ash_kg(&e)
        .unwrap();
    assert!((ash - 10.0).abs() < 0.02, "{ash}");
    assert_eq!(
        d,
        anode::works::run_day(&coke, &pitch(1.0), setting, &e).unwrap()
    );
    let mut cold = setting;
    cold.baking_k = 900.0;
    assert!(anode::works::run_day(&coke, &pitch(1.0), cold, &e).is_err());
}

fn water(kg: f64, e: &ElementTable) -> Lot {
    let mut inv = fluoride::species::Inv::default();
    inv.add(Sp::Water, kg / Sp::Water.kg_per_mol(e).unwrap());
    inv.lot("material.water", "")
}

fn of(sp: Sp, kg: f64, e: &ElementTable) -> Lot {
    let mut inv = fluoride::species::Inv::default();
    inv.add(sp, kg / sp.kg_per_mol(e).unwrap());
    inv.lot("material.stock", "")
}

fn retort(e: &ElementTable) -> (Lot, Lot, fluoride::Generation) {
    let spar = fluoride::fluorspar(1.0, e).unwrap();
    let acid = fluoride::sulfuric_acid(1.5, 0.96, e).unwrap();
    let g = fluoride::generate(&spar, &acid, 503.15, 14_400.0, e).unwrap();
    (spar, acid, g)
}

#[test]
fn the_retort_gives_hydrogen_fluoride_and_gypsum() {
    let e = elements();
    let (spar, acid, g) = retort(&e);
    same(&sum(&[&spar, &acid], &e), &sum(&[&g.gas, &g.residue], &e));
    assert!(g.report.decomposed > 0.99);
    assert!(g.report.silicon_tetrafluoride_mol > 0.0);
    // 0.97 kg of CaF2 is 12.4 mol, so about 24 mol of HF.
    assert!((23.0..25.0).contains(&g.report.hydrogen_fluoride_mol));
    // CaF2 + H2SO4 -> CaSO4 + 2 HF takes up about 57 kJ per mole (NBS).
    let per_mole = g.report.reaction_j / (g.report.hydrogen_fluoride_mol / 2.0);
    assert!((40_000.0..75_000.0).contains(&per_mole), "{per_mole}");
    let brief = fluoride::generate(&spar, &acid, 423.15, 900.0, &e).unwrap();
    assert!(brief.report.decomposed < g.report.decomposed);
    assert!(brief.report.fuel_j < g.report.fuel_j);
}

#[test]
fn cryolite_settles_from_the_acid() {
    let e = elements();
    let (_, _, g) = retort(&e);
    let a = fluoride::absorb(&g.gas, &water(3.0, &e), &e).unwrap();
    same(
        &sum(&[&g.gas, &water(3.0, &e)], &e),
        &sum(&[&a.acid, &a.vent], &e),
    );
    assert!((0.05..0.20).contains(&a.strength), "{}", a.strength);
    let hf = g.report.hydrogen_fluoride_mol * 0.95;
    let alumina = of(Sp::Alumina, hf / 12.0 / 0.95 * 0.101_961, &e);
    let soda = of(Sp::SodaAsh, hf / 4.0 * 0.105_988, &e);
    let c = fluoride::precipitate_cryolite(&a.acid, &alumina, &soda, &e).unwrap();
    same(
        &sum(&[&a.acid, &alumina, &soda, &water(c.wash_water_kg, &e)], &e),
        &sum(&[&c.cryolite, &c.liquor, &c.gas], &e),
    );
    assert!(c.report.cryolite_fraction > 0.95);
    assert!(c.report.fluorine_recovered > 0.95);
    let assay = fluoride::assay_solid(&c.cryolite, &e).unwrap();
    assert!((assay.cryolite + assay.alumina - 1.0).abs() < 1e-9);
    assert_eq!(assay.aluminium_fluoride, 0.0);
}

#[test]
fn hot_alumina_takes_the_fluorine_and_too_much_heat_gives_it_back() {
    let e = elements();
    // NBS: dH -431.4 kJ and dG(298) -314.2 kJ.
    let g298 = fluoride::fluorination_gibbs_j(298.15).unwrap();
    assert!((g298 + 314_216.0).abs() < 1.0, "{g298}");
    // Hydrogen fluoride in balance with 1 bar of steam.
    let p_hf =
        |t: f64| (fluoride::fluorination_gibbs_j(t).unwrap() / (8.314_462_618 * t) / 6.0).exp();
    assert!((0.10..0.16).contains(&p_hf(873.15)), "{}", p_hf(873.15));
    assert!((0.6..1.0).contains(&p_hf(1073.15)), "{}", p_hf(1073.15));

    let (_, _, gas) = retort(&e);
    let alumina = of(Sp::Alumina, 0.35, &e);
    let run = |t: f64| fluoride::fluorinate(&alumina, &gas.gas, t, 28_800.0, &e).unwrap();
    let (warm, hot) = (run(873.15), run(1123.15));
    for r in [&warm, &hot] {
        same(
            &sum(&[&alumina, &gas.gas], &e),
            &sum(&[&r.solid, &r.gas], &e),
        );
    }
    assert!(warm.report.converted > 0.8, "{}", warm.report.converted);
    assert!(hot.report.equilibrium_share < warm.report.equilibrium_share);
    assert!(hot.report.converted < warm.report.converted);
    assert!(warm.report.reaction_j < 0.0);

    // Steam over the fluoride at red heat gives alumina and hydrogen fluoride back.
    let fluoride_lot = of(Sp::AluminiumFluoride, 0.5, &e);
    let mut steam = fluoride::species::Inv::default();
    steam.add(Sp::Steam, 100.0);
    let steam = steam.lot("material.steam", "");
    let back = fluoride::fluorinate(&fluoride_lot, &steam, 1123.15, 28_800.0, &e).unwrap();
    same(
        &sum(&[&fluoride_lot, &steam], &e),
        &sum(&[&back.solid, &back.gas], &e),
    );
    assert!(back.report.converted < 0.9);
}

#[test]
fn the_fluoride_ranges_are_refused() {
    let e = elements();
    let (spar, acid, g) = retort(&e);
    let weak = fluoride::sulfuric_acid(2.0, 0.70, &e).unwrap();
    for r in [
        fluoride::generate(&spar, &weak, 503.15, 14_400.0, &e),
        fluoride::generate(&spar, &acid, 700.0, 14_400.0, &e),
        fluoride::generate(&spar, &acid, 503.15, 10.0, &e),
    ] {
        assert!(matches!(r, Err(fluoride::Error::Range(_))));
    }
    assert!(matches!(
        fluoride::absorb(&g.gas, &water(0.1, &e), &e),
        Err(fluoride::Error::Range(_))
    ));
    let alumina = of(Sp::Alumina, 0.3, &e);
    for t in [500.0, 1500.0] {
        assert!(matches!(
            fluoride::fluorinate(&alumina, &g.gas, t, 3600.0, &e),
            Err(fluoride::Error::Range(_))
        ));
    }
    assert!(fluoride::fluorinate(&spar, &g.gas, 873.15, 3600.0, &e).is_err());
    assert!(fluoride::precipitate_cryolite(&acid, &alumina, &alumina, &e).is_err());
}

#[test]
fn a_day_of_the_fluoride_works_balances_and_repeats() {
    use fluoride::works::{Product, Setting, needs, run_day};
    let e = elements();
    for product in [Product::Cryolite, Product::AluminiumFluoride] {
        let setting = Setting::standard(product).unwrap();
        let n = needs(100.0, setting, &e).unwrap();
        // The factories' acid is weaker; the works boils it.
        let acid = fluoride::sulfuric_acid(n.sulfuric_acid_kg / 0.78, 0.78, &e).unwrap();
        let alumina = of(Sp::Alumina, n.alumina_kg, &e);
        let soda = (n.soda_kg > 0.0).then(|| of(Sp::SodaAsh, n.soda_kg, &e));
        let d = run_day(100.0, &acid, &alumina, soda.as_ref(), setting, &e).unwrap();
        let spar = fluoride::fluorspar(100.0, &e).unwrap();
        let fresh = water(d.water_kg, &e);
        let mut inputs = vec![&spar, &acid, &alumina, &fresh];
        inputs.extend(soda.as_ref());
        let mut outputs = vec![&d.product];
        outputs.extend(d.wastes.iter().map(|w| &w.lot));
        same(&sum(&inputs, &e), &sum(&outputs, &e));
        assert!(d.fuel_j > 0.0 && d.vented_fluorine_kg > 0.0);
        let kg = d.product.mass_kg(&e).unwrap();
        match product {
            Product::Cryolite => {
                assert!(d.purity > 0.95);
                assert!((65.0..95.0).contains(&kg), "{kg}");
            }
            Product::AluminiumFluoride => {
                assert!(d.purity > 0.75, "{}", d.purity);
                assert!((50.0..75.0).contains(&kg), "{kg}");
            }
        }
        let again = run_day(100.0, &acid, &alumina, soda.as_ref(), setting, &e).unwrap();
        assert_eq!(again.product, d.product);
        assert_eq!(again.fuel_j.to_bits(), d.fuel_j.to_bits());
    }
}

/// ENV2: a day in which part of the retort's gas leaks before the absorber loses
/// nothing and makes nothing: the elements of the day are those of the day without it, the
/// leak goes to the air as a port of its own, and the product is made of what the absorber
/// (or the tubes) got.
#[test]
fn a_leaking_day_of_the_fluoride_works_balances_and_sends_the_gas_to_the_air() {
    use fluoride::works::{LEAK_PORT, Product, Setting, needs, run_day, run_day_leaking};
    let e = elements();
    for product in [Product::Cryolite, Product::AluminiumFluoride] {
        let setting = Setting::standard(product).unwrap();
        let n = needs(100.0, setting, &e).unwrap();
        let acid = fluoride::sulfuric_acid(n.sulfuric_acid_kg / 0.78, 0.78, &e).unwrap();
        let alumina = of(Sp::Alumina, n.alumina_kg, &e);
        let soda = (n.soda_kg > 0.0).then(|| of(Sp::SodaAsh, n.soda_kg, &e));
        let whole = run_day(100.0, &acid, &alumina, soda.as_ref(), setting, &e).unwrap();
        assert!(whole.wastes.iter().all(|w| w.port != LEAK_PORT));
        let same_as_whole =
            run_day_leaking(100.0, &acid, &alumina, soda.as_ref(), setting, 0.0, &e).unwrap();
        assert_eq!(same_as_whole.product, whole.product);
        let leaked =
            run_day_leaking(100.0, &acid, &alumina, soda.as_ref(), setting, 0.25, &e).unwrap();
        let spar = fluoride::fluorspar(100.0, &e).unwrap();
        let fresh = water(leaked.water_kg, &e);
        let mut inputs = vec![&spar, &acid, &alumina, &fresh];
        inputs.extend(soda.as_ref());
        let mut outputs = vec![&leaked.product];
        outputs.extend(leaked.wastes.iter().map(|w| &w.lot));
        same(&sum(&inputs, &e), &sum(&outputs, &e));
        let leak = leaked
            .wastes
            .iter()
            .find(|w| w.port == LEAK_PORT)
            .expect("the leak port");
        assert_eq!(leak.to, chemifacta_core::works_bridge::Waste::Air);
        // A quarter of the retort's gas is a good part of the fluorine.
        assert!(leak.lot.mass_kg(&e).unwrap() > 1.0);
        assert!(leaked.product.mass_kg(&e).unwrap() < whole.product.mass_kg(&e).unwrap());
    }
    let setting = Setting::standard(Product::Cryolite).unwrap();
    let acid = fluoride::sulfuric_acid(10.0, 0.78, &e).unwrap();
    let alumina = of(Sp::Alumina, 1.0, &e);
    let soda = of(Sp::SodaAsh, 1.0, &e);
    for bad in [-0.1, 1.0, f64::NAN] {
        assert!(run_day_leaking(100.0, &acid, &alumina, Some(&soda), setting, bad, &e).is_err());
    }
}

#[test]
fn the_potline_takes_its_own_goods_and_the_ash_ends_in_the_metal() {
    use chemifacta_core::electro::aluminium::works::{
        self as pots, OwnGoods, ingot_aluminium_share, own_share, run_potline, run_potline_with,
    };
    let e = elements();
    let metal = 200.0;
    let bought = run_potline(metal, &e).unwrap();
    let need = |code: &str| bought.merchants.iter().find(|(c, _)| *c == code).unwrap().1;

    let setting = anode::works::Setting::standard().unwrap();
    let make = |coke: Lot| {
        anode::works::run_day(&coke, &pitch(1.0), setting, &e)
            .unwrap()
            .anode
    };
    let (clean, ashy) = (make(petroleum_coke(100.0)), make(oven_coke(100.0)));
    let take = |lot: &Lot, code: &str| {
        let kg = need(code) / own_share(code, lot, &e).unwrap();
        lot.scaled(kg / lot.mass_kg(&e).unwrap())
    };
    let cryolite = of(Sp::Cryolite, 50.0, &e);
    let alf3 = of(Sp::AluminiumFluoride, 50.0, &e);
    let (cryolite, alf3) = (
        take(&cryolite, pots::CRYOLITE_CODE),
        take(&alf3, pots::ALUMINIUM_FLUORIDE_CODE),
    );
    for (anode_lot, meets) in [(&clean, true), (&ashy, false)] {
        let used = take(anode_lot, pots::CARBON_ANODE_CODE);
        let own = OwnGoods {
            anode: Some(&used),
            cryolite: Some(&cryolite),
            aluminium_fluoride: Some(&alf3),
        };
        let b = run_potline_with(metal, own, &e).unwrap();
        let left = |code: &str| b.merchants.iter().find(|(c, _)| *c == code).unwrap().1;
        for code in [
            pots::CARBON_ANODE_CODE,
            pots::CRYOLITE_CODE,
            pots::ALUMINIUM_FLUORIDE_CODE,
        ] {
            assert!(left(code) < 1e-6 * need(code), "{code}: {}", left(code));
        }
        // Every metal and fluorine of the goods bought and used is in the metal, the fume or the
        // sludge (oxygen and carbon cross the air).
        let mut inputs = sum(&[&used, &cryolite, &alf3], &e);
        *inputs.entry("Al".into()).or_insert(0.0) += 2.0 * left(pots::ALUMINA_CODE) / 0.101_961_28;
        let mut outputs: Vec<&Lot> = b.products.iter().map(|(_, l)| l).collect();
        outputs.extend(b.wastes.iter().map(|w| &w.lot));
        let out = sum(&outputs, &e);
        for k in ["Al", "Fe", "Si", "Ti", "Na", "F", "S"] {
            let (x, y) = (
                inputs.get(k).copied().unwrap_or(0.0),
                out.get(k).copied().unwrap_or(0.0),
            );
            assert!(
                (x - y).abs() <= 2e-3 * x.max(y).max(1e-6),
                "{k}: {x} against {y}"
            );
        }
        let share = ingot_aluminium_share(&b.products[0].1, &e).unwrap();
        assert_eq!(share >= pots::INGOT_AL_MIN, meets, "{share}");
    }
    // Without own goods the day is the one of ELEC4-3.
    let plain = run_potline_with(metal, OwnGoods::default(), &e).unwrap();
    assert_eq!(plain.products, bought.products);
    assert_eq!(plain.merchants, bought.merchants);
    assert_eq!(
        ingot_aluminium_share(&bought.products[0].1, &e).unwrap(),
        1.0
    );
    // An under-baked block does not go into a pot.
    let (g, _, _) = green(&petroleum_coke(1.0), 0.15, &e);
    let cold = anode::bake(&g, 873.15, 28_800.0, &e).unwrap().anode;
    let own = OwnGoods {
        anode: Some(&cold),
        ..OwnGoods::default()
    };
    assert!(run_potline_with(metal, own, &e).is_err());
}
