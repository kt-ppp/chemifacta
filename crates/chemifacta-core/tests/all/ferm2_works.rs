//! FERM2-3: the pharmaceutical and solvent works' chemistry.

use chemifacta_core::{
    metallurgy::lot::{Component, Lot},
    pharma::{
        Tables,
        works::{self as w, PharmaMake, SolventMake},
    },
};

fn t() -> Tables {
    Tables::builtin().unwrap()
}

fn chem(record: &str, formula: &str, phase: &str, kg: f64, molar: f64) -> Component {
    Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar,
    }
}

fn phenol(kg: f64) -> Lot {
    Lot::new(
        "material.phenol",
        "test",
        vec![chem("substance.phenol", "C6H5OH", "l", kg, 0.094_11)],
    )
}

fn acetic(kg: f64) -> Lot {
    Lot::new(
        "material.acetic",
        "test",
        vec![chem("substance.acetic_acid", "CH3COOH", "l", kg, 0.060_05)],
    )
}

fn ethanol(kg: f64) -> Lot {
    Lot::new(
        "material.ethanol",
        "test",
        vec![
            chem("substance.ethanol", "C2H5OH", "l", kg, 0.046_07),
            Component::Chemical {
                record: "species.legacy_001".into(),
                formula: "H2O".into(),
                phase: "l".into(),
                mol: kg * 0.1 / 0.018_015,
            },
        ],
    )
}

fn show(name: &str, b: &chemifacta_core::works_bridge::Batch, t: &Tables) {
    println!(
        "{name}: product {} kg merchants {:?} heat {:.3e} cool {} water {}",
        b.product.mass_kg(&t.elements).unwrap(),
        b.merchants,
        b.heat_j,
        b.cooling_water_kg,
        b.kept_water_kg
    );
    for o in &b.wastes {
        println!(
            "  waste {} {:?} {}",
            o.port,
            o.to,
            o.lot.mass_kg(&t.elements).unwrap()
        );
    }
}

#[test]
fn explore() {
    let t = t();
    for make in PharmaMake::ALL {
        let feed = match make {
            PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => phenol(100.0),
            PharmaMake::Acetanilide => acetic(100.0),
            PharmaMake::Aspirin => {
                let b = w::run_pharma(PharmaMake::SalicylicSchmitt, &phenol(100.0), &t).unwrap();
                b.product
            }
        };
        match w::run_pharma(make, &feed, &t) {
            Ok(b) => {
                show(make.code(), &b, &t);
                if make == PharmaMake::Aspirin {
                    for c in &b.product.components {
                        println!("ASPIRIN {c:?}");
                    }
                }
                println!(
                    "fails {:?}",
                    w::spec_failures(make.product(), &b.product, &t)
                );
            }
            Err(e) => println!("{make:?}: ERR {e}"),
        }
    }
    for make in SolventMake::ALL {
        match w::run_solvent(make, &ethanol(100.0), &t) {
            Ok(b) => {
                show(make.code(), &b, &t);
                println!(
                    "fails {:?}",
                    w::spec_failures(make.product(), &b.product, &t)
                );
            }
            Err(e) => println!("{make:?}: ERR {e}"),
        }
    }
}

#[test]
fn refinery_explore() {
    use chemifacta_core::food::{self, works as fw};
    let t = food::Tables::builtin().unwrap();
    // 1000 kg of syrup of 40 % sucrose in water.
    let syrup = Lot::new(
        "material.sugar_syrup",
        "test",
        vec![
            chem("species.legacy_001", "H2O", "l", 600.0, 0.018_015),
            chem(food::SUCROSE, "C12H22O11", "aq", 400.0, 0.342_30),
        ],
    );
    let b = fw::run_refinery(&syrup, None, &t).unwrap();
    println!(
        "refinery: sugar {} kg, sucrose in {} out {}, merchants {:?}, heat {:.3e}, cool {}, water {}",
        b.batch.product.mass_kg(&t.elements).unwrap(),
        b.sucrose_in_kg,
        b.sucrose_out_kg,
        b.batch.merchants,
        b.batch.heat_j,
        b.batch.cooling_water_kg,
        b.batch.kept_water_kg
    );
    for o in &b.batch.wastes {
        println!(
            "  waste {} {:?} {}",
            o.port,
            o.to,
            o.lot.mass_kg(&t.elements).unwrap()
        );
    }
    println!(
        "meets {:?}",
        fw::meets_spec(food::view::Product::GranulatedSugar, &b.batch.product, &t)
    );
    println!("char back {} kg", b.char_back.mass_kg(&t.elements).unwrap());
    let b2 = fw::run_refinery(&syrup, Some(&b.char_back), &t).unwrap();
    println!(
        "second day: taken {} merchants {:?}",
        b2.char_taken_kg, b2.batch.merchants
    );
}

#[test]
fn tune() {
    use chemifacta_core::pharma::{
        Parts, Role, Stock, process,
        process::Solvent,
        stock,
        view::{self, Product},
    };
    let t = t();
    let phenol = stock(Stock::Phenol, 9.41, &t).unwrap();
    let cake = process::carboxylate(
        &phenol,
        4.0,
        process::Route::Schmitt,
        403.15,
        500_000.0,
        6.0,
        &t,
    )
    .unwrap()
    .get(Role::Main)
    .unwrap()
    .clone();
    let c = process::acidify(&cake, process::Acid::Hydrochloric, 3.65, 60.0, 288.15, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let w = process::recrystallise(&c, Solvent::Water, 250.0, 368.15, 278.15, 0.5, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let sa = process::dry(&w, 333.15, 12.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let skg = t.mass_kg(&sa).unwrap();
    let anh = stock(Stock::AceticAnhydride, skg * 120.0 / 138.12 * 1.5, &t).unwrap();
    let mix = process::acetylate_salicylic(&sa, &anh, 0.003 * skg, false, 323.15, 8.0, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let crude = process::drown(&mix, 25.0 * skg, 278.15, &t)
        .unwrap()
        .get(Role::Main)
        .unwrap()
        .clone();
    let free = |l: &chemifacta_core::organic::OrganicLot| {
        let q = Parts::of(l);
        q.mol("substance.salicylic_acid") * 0.13812 / t.mass_kg(l).unwrap()
    };
    let ck = t.mass_kg(&crude).unwrap();
    for a1 in [1.5, 2.0, 3.0] {
        let r1 =
            process::recrystallise(&crude, Solvent::Ethanol90, a1 * ck, 323.15, 273.15, 1.0, &t)
                .unwrap();
        let m1 = r1.get(Role::Main).unwrap().clone();
        for (k, h) in [(303.15, 16.0), (298.15, 24.0)] {
            let d = process::dry(&m1, k, h, &t)
                .unwrap()
                .get(Role::Main)
                .unwrap()
                .clone();
            println!(
                "  single {a1} dry {k} {h}: yield {} free {} {:?}",
                t.mass_kg(&d).unwrap(),
                free(&d),
                view::spec_check(Product::Aspirin, &d, &t).unwrap().failed
            );
        }
    }
}
