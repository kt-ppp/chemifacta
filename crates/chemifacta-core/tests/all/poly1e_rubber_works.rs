//! POLY1e: a rubber works' charge per kg of crude rubber: every measured
//! cure, the mass and element balance, which cures make goods, ebonite or
//! off-standard rubber, and the ledger's numbers.
use chemifacta_core::{
    ledger::Ledger,
    rubber::{
        RubberError, Tables,
        works::{self, Cure, Grade},
    },
};

fn cure(parts: u32, c: u32, minutes: u32) -> Cure {
    Cure {
        sulphur_parts: parts,
        temperature_c: c,
        minutes,
    }
}

#[test]
fn the_ledger_holds_the_washing_loss_and_the_census_figures() {
    let ledger = Ledger::builtin().unwrap();
    let values = |id: &str| ledger.property(id).unwrap().values.clone();
    let loss = works::settings().unwrap().washing_loss * 100.0;
    let shrinkage = values("poly1e.washing_shrinkage.fine_para");
    assert!(shrinkage[0] <= loss && loss <= shrinkage[1], "{loss}");
    assert!((loss - (shrinkage[0] + shrinkage[1]) / 2.0).abs() < 1e-12);
    assert_eq!(values("poly1e.us_1900.rubber_boots_and_shoes").len(), 11);
    assert_eq!(values("poly1e.us_1900.hard_rubber_business"), [2_500_000.0]);
}

#[test]
fn the_works_runs_every_measured_cure_and_no_other() {
    let options = works::options().unwrap();
    assert_eq!(options.len(), 44);
    assert_eq!(options.iter().filter(|c| c.sulphur_parts == 10).count(), 41);
    let t = Tables::builtin().unwrap();
    for refused in [
        cure(10, 135, 300),
        cure(10, 135, 360),
        cure(10, 127, 450),
        cure(20, 130, 180),
        cure(50, 130, 180),
    ] {
        assert!(
            matches!(works::unit(refused, &t), Err(RubberError::Refused(_))),
            "{refused:?}"
        );
        assert!(!options.contains(&refused));
    }
}

#[test]
fn every_cure_conserves_the_crude_and_the_sulphur() {
    let t = Tables::builtin().unwrap();
    for chosen in works::options().unwrap() {
        let u = works::unit(chosen, &t).unwrap();
        // Mass: crude and sulphur become product and washed-away loss.
        assert!((u.crude.mass_kg(&t).unwrap() - 1.0).abs() < 1e-9);
        assert!((u.product_kg + u.loss_kg - 1.0 - u.sulphur_kg).abs() < 1e-9);
        assert!((u.loss_kg - 0.17).abs() < 1e-12);
        assert!((u.sulphur_kg - 0.83 * f64::from(chosen.sulphur_parts) / 100.0).abs() < 1e-9);
        // Elements: sulphur from the added, carbon and hydrogen kept.
        let s = t.molar_kg("S").unwrap();
        let sulphur_out = u.product.bound_sulphur_mol + u.product.free_sulphur_mol;
        assert!((sulphur_out - u.sulphur_kg / s).abs() < 1e-9);
        assert!((u.product.hydrocarbon_mol - u.crude.hydrocarbon_mol).abs() < 1e-9);
        assert_eq!(u.product.albumen_kg, u.crude.albumen_kg);
        assert_eq!(u.product.resin_kg, u.crude.resin_kg);
        assert!(u.product.free_sulphur_mol > 0.0);
        // The coefficient is the node's share of rubber and sulphur.
        let p = u.node.combined_percent / 100.0;
        assert!((u.coefficient - 100.0 * p / (1.0 - p)).abs() < 1e-9);
        assert!(u.combined_percent < u.node.combined_percent);
    }
}

#[test]
fn twelve_soft_cures_make_goods_and_the_hard_ones_make_ebonite() {
    let t = Tables::builtin().unwrap();
    let mut goods = Vec::new();
    let mut ebonite = 0;
    for chosen in works::options().unwrap() {
        let u = works::unit(chosen, &t).unwrap();
        match u.grade {
            Grade::Goods => goods.push((chosen.temperature_c, chosen.minutes)),
            Grade::Ebonite => {
                assert!(u.node.hard);
                ebonite += 1;
            }
            Grade::OffStandard => assert!(!u.node.hard),
        }
    }
    assert_eq!(ebonite, 3);
    assert_eq!(
        goods,
        [
            (120, 300),
            (120, 360),
            (120, 420),
            (125, 180),
            (125, 240),
            (125, 300),
            (125, 360),
            (130, 90),
            (130, 120),
            (130, 180),
            (135, 60),
            (135, 90),
        ]
    );
    // The default cure: goods, the coefficient nearest Weber's 2.87.
    let default = works::settings().unwrap().default_cure;
    let u = works::unit(default, &t).unwrap();
    assert_eq!(u.grade, Grade::Goods);
    assert!((u.coefficient - 3.03).abs() < 0.01, "{}", u.coefficient);
    // 0.83 kg of washed rubber and 10 parts of sulphur.
    assert!((u.product_kg - 0.913).abs() < 1e-9, "{}", u.product_kg);
    let hard = works::unit(cure(50, 138, 720), &t).unwrap();
    assert!(
        (hard.product_kg - 1.245).abs() < 1e-9,
        "{}",
        hard.product_kg
    );
}
