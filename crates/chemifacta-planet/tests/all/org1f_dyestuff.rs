//! ORG1f planet-layer tests: the tar distillery at region 3's coke ovens and
//! the synthetic alizarin works beside it (acid from a home lead chamber,
//! soda ash from region 2, its own quicklime and limestone), their balances
//! against the research (docs/process/ORG1f.md), the chromium in the river,
//! the dye market, the paste taken for the bench, conservation, determinism
//! and saves.
use crate::elec2d_works::{audits, item_kg, works_of};
use crate::hp1f_coal_ammonia::{Chains, coal_supplies, deposit, send, step, wettest};
use chemifacta_economy::{
    LedgerCategory, Ware,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, RegionalError, ShipmentSource,
        works::{
            self, AlizarinRecord, DyestuffLimit, DyestuffWorksSettings, TarDistilleryRecord,
            WorksKind, WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_planet::*;
use chemifacta_world::Mineral;

fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

/// `kg` of a home lead chamber's acid (with a Glover tower) shipped to region
/// 3; the chamber stops once its acid leaves.
fn chamber_acid_to_3(world: &mut World, chains: &Chains, kg: f64) {
    let site = crate::support::city_node(world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            site,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                glover: true,
                ..Default::default()
            }),
            FactorySize::Pilot,
            0.5,
            None,
        )
        .unwrap();
    for _ in 0..12 {
        step(world, chains);
    }
    let source = ShipmentSource::Warehouse { factory: chamber };
    send(world, chains, HOME_REGION as u8, 3, source, kg);
    world.pause_factory(HOME_REGION, chamber).unwrap();
}

fn tar_record(world: &World, id: u64) -> Option<TarDistilleryRecord> {
    works_of(world, 3, id).last.and_then(|r| r.tar_distillery)
}

fn alizarin_record(world: &World, id: u64) -> Option<AlizarinRecord> {
    works_of(world, 3, id).last.and_then(|r| r.alizarin)
}

/// The share of the warehouse's tar that is tar (the ovens' lot also holds
/// the light oil recovered from the gas, which ORG1c's aggregate does not
/// count as tar).
fn tar_share(world: &World) -> f64 {
    let lot = &world.region(3).unwrap().industry().works_store()[works::TAR];
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    chemifacta_core::organic_still::tar::tar_mass_kg(lot) / lot.mass_kg(&e).unwrap()
}

/// The chromium of region 3's river, kg.
fn river_chromium_kg(world: &World) -> f64 {
    let environment = world.region(3).unwrap().industry().environment();
    let mut kg = 0.0;
    for node in environment.water_nodes().values() {
        for (chemical, mass) in node.stock.entries() {
            let share = match chemical.formula() {
                f if f.contains("Cr2") => {
                    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
                    let formula = chemifacta_core::formula::Formula::parse(f, &e).unwrap();
                    let cr = chemifacta_core::formula::Formula::parse("Cr", &e)
                        .unwrap()
                        .molar_mass(&e)
                        .unwrap()
                        .0;
                    f64::from(formula.composition()["Cr"]) * cr / formula.molar_mass(&e).unwrap().0
                }
                _ => 0.0,
            };
            kg += mass.0 as f64 / 1e9 * share;
        }
    }
    kg
}

/// ORG1f-2: a point's estimate takes, a kg of alizarin, what the alizarin
/// works' day took (the causticizing aside: the comparison buys caustic soda
/// and the works made its own here).
fn comparison_matches_the_works(world: &World, a: &AlizarinRecord) {
    let study = world.compare_alizarin_sites(3).unwrap();
    assert!(!study.unestimated && !study.no_tar_source);
    let best = study.sites[0].estimate.as_ref().unwrap();
    assert!(best.total_cost_per_kg > 0.0 && best.total_cost_per_kg.is_finite());
    println!(
        "ORG1f-2 best site: {:.0} silver per kg alizarin, crude from region {}: {:?}",
        best.total_cost_per_kg, best.crude_region, best.costs
    );
    // The works neutralised and drew its limestone from region 3's lots.
    let at_home = study
        .sites
        .iter()
        .filter_map(|s| s.estimate.as_ref())
        .find(|e| {
            e.legs
                .iter()
                .any(|l| l.material == "limestone" && l.source.region == 3)
        })
        .expect("an estimate with region 3's limestone");
    let leg = |material: &str| {
        at_home
            .legs
            .iter()
            .find(|l| l.material == material)
            .unwrap_or_else(|| panic!("no {material} leg: {:?}", at_home.legs))
            .kg_per_kg
    };
    let per = |kg: f64| kg / a.alizarin_kg;
    for (name, got, actual, tolerance) in [
        (
            "crude anthracene",
            leg("crude_anthracene"),
            per(a.crude_anthracene_kg),
            0.02,
        ),
        ("caustic soda", leg("caustic_soda"), per(a.naoh_kg), 0.10),
        (
            "soda ash",
            leg("soda_ash"),
            per(a.neutralizing_soda_ash_kg),
            0.05,
        ),
        ("limestone", leg("limestone"), per(a.limestone_kg), 0.05),
        (
            "dichromate",
            leg("potassium_dichromate"),
            per(a.dichromate_kg),
            0.01,
        ),
        (
            "fuming acid",
            leg("fuming_sulfuric_acid"),
            per(a.oleum_kg),
            0.01,
        ),
        (
            "chlorate",
            leg("potassium_chlorate"),
            per(a.chlorate_kg),
            0.01,
        ),
        ("paste", leg("alizarin_paste"), per(a.paste_kg), 0.01),
    ] {
        println!("ORG1f-2 per kg {name}: study {got:.4} works {actual:.4}");
        assert!(
            (got / actual - 1.0).abs() < tolerance,
            "{name}: study {got} works {actual}"
        );
    }
}

/// Without coke ovens or a tar distillery there is no crude to cost.
#[test]
fn the_dye_comparison_needs_a_tar_source() {
    let (world, _) = coal_supplies();
    let study = world.compare_alizarin_sites(3).unwrap();
    assert!(study.unestimated && study.no_tar_source);
    assert!(study.sites.iter().all(|s| s.estimate.is_none()));
}

fn setup() -> (World, Chains, u64) {
    let (mut world, chains) = coal_supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "ORG1f test capital")
        .unwrap();
    let ovens_at = deposit(&world, 3, Mineral::Coal).1;
    let ovens = world
        .build_works(3, WorksKind::CokeOvens, ovens_at, 10_000_000, None, None)
        .unwrap();
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 3, works::TAR) > 100.0);
    (world, chains, ovens)
}

#[test]
fn the_tar_distillery_and_the_alizarin_works_run_from_the_coke_ovens_tar() {
    let (mut world, chains, _) = setup();
    let site = wettest(&world, 3).1;
    for (kind, grams, why) in [
        (
            WorksKind::TarDistillery,
            99_999,
            WorksRefusal::InvalidTarDistillery,
        ),
        (
            WorksKind::AlizarinWorks,
            499,
            WorksRefusal::InvalidAlizarinWorks,
        ),
        (
            WorksKind::AlizarinWorks,
            200_001,
            WorksRefusal::InvalidAlizarinWorks,
        ),
    ] {
        let e = world
            .quote_dyestuff_works(3, kind, site, grams)
            .unwrap_err();
        assert!(refused(&e, why), "{e:?}");
    }
    assert!(world.economy().ware_view(Ware::Dye, 3).unwrap().is_none());
    let sizes = DyestuffWorksSettings::bundled().unwrap();
    let quote = world
        .quote_dyestuff_works(3, WorksKind::AlizarinWorks, site, 1_000)
        .unwrap();
    assert_eq!(quote.crew_count, sizes.alizarin_works.min_crew);
    assert_eq!(quote.construction_silver, 20_000);
    let still = world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    let dyeworks = world
        .build_dyestuff_works(3, WorksKind::AlizarinWorks, site, 1_000)
        .unwrap();
    assert!(world.economy().ware_view(Ware::Dye, 3).unwrap().is_some());

    // Without the chambers' acid the dye works stands; the distillery runs.
    let share = tar_share(&world);
    // B510 No. 390: tar 3.9 % and gas light oil 0.78 % of the coal.
    assert!((share - 3.9 / 4.68).abs() < 0.01, "{share}");
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 3, dyeworks).reason,
        Some(WorksReason::NoSulfuricAcid)
    );
    let tar = tar_record(&world, still).unwrap();
    // The 900 C coke tar of the ovens, 1 t a day, or what they have made.
    assert!(
        tar.tar_kg > 100.0 && tar.tar_kg <= 1_000.0 + 1e-6,
        "{tar:?}"
    );
    let per_kg = |kg: f64| kg / (tar.tar_kg * share);
    assert!(
        (per_kg(tar.crude_anthracene_kg) - 0.00825).abs() < 3e-4,
        "{tar:?}"
    );
    assert!((per_kg(tar.pitch_kg) - 0.568).abs() < 0.03, "{tar:?}");
    let made = tar.crude_anthracene_kg
        + tar.mother_liquor_kg
        + tar.light_oil_kg
        + tar.middle_oil_kg
        + tar.heavy_oil_kg
        + tar.pitch_kg;
    // All but the still's measured loss (about 0.6 % of the tar).
    let made_share = made / tar.tar_kg;
    assert!(made_share > 0.99 && made_share < 1.0, "{made} {tar:?}");
    assert!(tar.own_fuel_kg > 0.0 && tar.coal_kg == 0.0 && tar.water_t > 0.0);
    audits(&world);

    chamber_acid_to_3(&mut world, &chains, 400.0);
    let mut full = None;
    for _ in 0..12 {
        step(&mut world, &chains);
        if works_of(&world, 3, dyeworks).reason.is_none()
            && let Some(a) = alizarin_record(&world, dyeworks)
            && a.limit.is_none()
        {
            full = Some(a);
            break;
        }
    }
    let a = full.unwrap_or_else(|| panic!("a full day: {:?}", works_of(&world, 3, dyeworks)));
    assert!((a.alizarin_kg - 1.0).abs() < 1e-3, "{a:?}");
    assert!((a.paste_kg - 5.0 * a.alizarin_kg).abs() < 1e-6);
    let per = |kg: f64| kg / a.alizarin_kg;
    // docs/process/ORG1f.md 2.2 (the precipitation acid 1.96, so H2SO4 5.58
    // with the oxidation's 3.62).
    for (name, got, expected, tolerance) in [
        ("dichromate", per(a.dichromate_kg), 2.41, 0.01),
        ("fuming acid", per(a.oleum_kg), 1.515, 0.01),
        ("chlorate", per(a.chlorate_kg), 0.200, 0.01),
        ("acid H2SO4", per(a.acid_h2so4_kg), 5.58, 0.01),
        // The lye of the soap works' pot proportions: the causticizing is not
        // complete and the mud keeps some of it.
        ("caustic soda", per(a.naoh_kg), 1.429, 0.10),
        ("limestone", per(a.limestone_kg), 1.15, 0.15),
        (
            "neutralizing soda ash",
            per(a.neutralizing_soda_ash_kg),
            0.25,
            0.15,
        ),
        ("chromium", per(a.chromium_kg), 0.853, 0.01),
    ] {
        assert!(
            (got / expected - 1.0).abs() < tolerance,
            "{name}: {got} vs {expected}"
        );
    }
    assert_eq!(a.caustic_kg, 0.0);
    assert!(a.causticizing_soda_ash_kg > 0.0 && a.quicklime_kg > 0.0);
    assert!(a.residue_burned_kg > 1.0 * a.alizarin_kg && a.coal_kg > 0.0);
    // Per kg of alizarin the crude is 3 kg of 40 % cake.
    assert!(
        (per(a.crude_anthracene_kg) / 3.015 - 1.0).abs() < 0.02,
        "{a:?}"
    );
    // The merchants' prices, rounded up per purchase.
    let prices = &sizes.merchant;
    for (silver, kg, price) in [
        (
            a.dichromate_silver,
            a.dichromate_kg,
            prices.potassium_dichromate_silver_per_kg,
        ),
        (
            a.oleum_silver,
            a.oleum_kg,
            prices.fuming_sulfuric_acid_silver_per_kg,
        ),
        (
            a.chlorate_silver,
            a.chlorate_kg,
            prices.potassium_chlorate_silver_per_kg,
        ),
    ] {
        assert_eq!(silver, (kg * price).ceil() as u64);
    }
    assert!(river_chromium_kg(&world) > 0.0);
    audits(&world);
    comparison_matches_the_works(&world, &a);

    // The comparison with the old figures (never fitted): the chemicals a kg
    // of alizarin, silver.
    let chambers = 30.75;
    let soda_price = 70.74;
    let reagents = per(a.reagent_silver() as f64);
    let acid = per(a.acid_h2so4_kg) * chambers;
    let soda = per(a.causticizing_soda_ash_kg + a.neutralizing_soda_ash_kg) * soda_price;
    let wages = works_of(&world, 3, dyeworks).last.unwrap().wages_silver;
    println!(
        "ORG1f per kg alizarin: merchants {reagents:.0}, acid {acid:.0}, soda ash {soda:.0}, total {:.0} silver (research estimate 751, historical sale 961-1102 of 1881-83); wages {wages} a day for {:.2} kg; the ovens' tar {:.0} kg; chromium {:.3} kg; coal {:.1} kg; water {:.2} t",
        reagents + acid + soda,
        a.alizarin_kg,
        per(a.crude_anthracene_kg) * 0.40 / (0.00330 * share),
        per(a.chromium_kg),
        per(a.coal_kg),
        a.water_t / a.alizarin_kg,
    );
    println!(
        "ORG1f tar distillery per t tar (without the gas light oil): crude {:.2} kg, mother liquor {:.0}, light {:.0}, middle {:.0}, heavy {:.0}, pitch {:.0}, own fuel {:.1} kg, water {:.2} t",
        per_kg(tar.crude_anthracene_kg) * 1000.0,
        per_kg(tar.mother_liquor_kg) * 1000.0,
        per_kg(tar.light_oil_kg) * 1000.0,
        per_kg(tar.middle_oil_kg) * 1000.0,
        per_kg(tar.heavy_oil_kg) * 1000.0,
        per_kg(tar.pitch_kg) * 1000.0,
        per_kg(tar.own_fuel_kg) * 1000.0,
        tar.water_t / tar.tar_kg * 1000.0,
    );

    // The paste is sold by its alizarin, and part goes to the bench.
    let paste = item_kg(&world, 3, works::ALIZARIN_PASTE);
    assert!(paste > 4.9, "{paste}");
    let (alizarin_mol, water_mol) = world.issue_alizarin_paste(3, 100).unwrap();
    assert!(
        (alizarin_mol * 240.214 / 20.0 - 1.0).abs() < 1e-3,
        "{alizarin_mol}"
    );
    assert!(
        (water_mol * 18.015 / 80.0 - 1.0).abs() < 1e-3,
        "{water_mol}"
    );
    let e = world.issue_alizarin_paste(3, 1_000_000_000).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoAlizarinPaste), "{e:?}");
    audits(&world);
    let quote = world.quote_ware(3, Ware::Dye).unwrap();
    let held = item_kg(&world, 3, works::ALIZARIN_PASTE);
    assert!((quote.mass_kg.value / (held * 0.20) - 1.0).abs() < 1e-9);
    let sale = world.sell_ware(3, Ware::Dye).unwrap();
    assert!(sale.quote.amount > 0);
    assert_eq!(item_kg(&world, 3, works::ALIZARIN_PASTE), 0.0);
    let e = world.sell_ware(3, Ware::Dye).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoAlizarinPaste), "{e:?}");

    // The still's products are byproducts the player may dump with the tar.
    assert!(item_kg(&world, 3, works::ANTHRACENE_MOTHER_LIQUOR) > 0.0);
    world.dispose_works_byproducts(3).unwrap();
    for item in [
        works::ANTHRACENE_MOTHER_LIQUOR,
        works::TAR_LIGHT_OIL,
        works::PITCH,
        works::TAR,
    ] {
        assert_eq!(item_kg(&world, 3, item), 0.0, "{item}");
    }
    step(&mut world, &chains);
    audits(&world);

    // Sizes may change from the next day.
    world.set_works_rate(3, still, 2_000_000).unwrap();
    let e = world.set_works_rate(3, dyeworks, 400).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidAlizarinWorks), "{e:?}");
    world.set_works_rate(3, dyeworks, 2_000).unwrap();
    step(&mut world, &chains);

    // Determinism and saves.
    let saved = world.save_json().unwrap();
    let mut loaded = World::load_json(&saved).unwrap();
    assert_eq!(loaded.save_json().unwrap(), saved);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(world.save_json().unwrap(), loaded.save_json().unwrap());
}

#[test]
fn the_dye_works_stops_for_its_feeds_and_cuts_its_day() {
    let (mut world, chains, ovens) = setup();
    let site = wettest(&world, 3).1;
    let dyeworks = world
        .build_dyestuff_works(3, WorksKind::AlizarinWorks, site, 20_000)
        .unwrap();
    // No crude anthracene without a distillery.
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 3, dyeworks).reason,
        Some(WorksReason::NoCrudeAnthracene)
    );
    // No tar: the distillery says so once its tar is gone.
    let still = world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 200_000_000)
        .unwrap();
    world.pause_works(3, ovens).unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    assert_eq!(works_of(&world, 3, still).reason, Some(WorksReason::NoTar));
    chamber_acid_to_3(&mut world, &chains, 400.0);
    // A day of 20 kg is cut to what the cake held allows.
    step(&mut world, &chains);
    let works = works_of(&world, 3, dyeworks);
    let a = works.last.as_ref().and_then(|r| r.alizarin.clone());
    let a = a.unwrap_or_else(|| panic!("{works:?}"));
    assert!(a.alizarin_kg < 20.0 && a.alizarin_kg > 0.0, "{a:?}");
    assert!(
        matches!(
            a.limit,
            Some(DyestuffLimit::CrudeAnthracene | DyestuffLimit::Acid | DyestuffLimit::SodaAsh)
        ),
        "{a:?}"
    );
    audits(&world);
}

/// With caustic soda in the warehouse (made by region 2's electrolysis works
/// and shipped), the works fuses the recipe's soda from it and does not
/// causticize.
#[test]
fn the_dye_works_fuses_with_shipped_electrolytic_caustic_soda() {
    let (mut world, chains, _) = setup();
    // The home saltworks' salt to region 2, then the cells there.
    let saltworks = *world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .factories()
        .keys()
        .next()
        .unwrap();
    let salt = ShipmentSource::Warehouse { factory: saltworks };
    let held = world
        .region(HOME_REGION)
        .unwrap()
        .industry()
        .shipment_micrograms(&salt)
        .unwrap()
        .1 as f64
        / 1e9;
    send(&mut world, &chains, HOME_REGION as u8, 2, salt, held * 0.99);
    let wet2 = wettest(&world, 2).1;
    crate::pet1d_refinery::electrolysis(&mut world, 2, wet2);
    for _ in 0..8 {
        step(&mut world, &chains);
    }
    let caustic = item_kg(&world, 2, works::CAUSTIC_SODA);
    assert!(caustic > 10.0, "{caustic}");
    let source = ShipmentSource::WorksItem {
        item: works::CAUSTIC_SODA.into(),
    };
    send(&mut world, &chains, 2, 3, source, 10.0);

    let site = wettest(&world, 3).1;
    world
        .build_dyestuff_works(3, WorksKind::TarDistillery, site, 1_000_000)
        .unwrap();
    let dyeworks = world
        .build_dyestuff_works(3, WorksKind::AlizarinWorks, site, 1_000)
        .unwrap();
    for _ in 0..4 {
        step(&mut world, &chains);
    }
    chamber_acid_to_3(&mut world, &chains, 400.0);
    let mut full = None;
    for _ in 0..12 {
        step(&mut world, &chains);
        if works_of(&world, 3, dyeworks).reason.is_none()
            && let Some(a) = alizarin_record(&world, dyeworks)
            && a.limit.is_none()
            && a.caustic_kg > 0.0
        {
            full = Some(a);
            break;
        }
    }
    let a = full.unwrap_or_else(|| panic!("{:?}", works_of(&world, 3, dyeworks)));
    assert_eq!(a.quicklime_kg, 0.0, "{a:?}");
    assert_eq!(a.causticizing_soda_ash_kg, 0.0, "{a:?}");
    assert!(
        (a.naoh_kg / a.alizarin_kg / 1.429 - 1.0).abs() < 0.01,
        "{a:?}"
    );
    // The pans' 50 % soda, with a little salt.
    let strength = a.naoh_kg / a.caustic_kg;
    assert!(strength > 0.4 && strength < 0.55, "{a:?}");
    audits(&world);

    // The cake and the paste travel between the regions (the distillery may
    // stand at the ovens and the dye works elsewhere): sent together.
    let sent = [(works::CRUDE_ANTHRACENE, 2.0), (works::ALIZARIN_PASTE, 3.0)];
    let mut days = 0;
    for (item, kg) in sent {
        assert!(item_kg(&world, 3, item) > kg, "{item}");
        let source = ShipmentSource::WorksItem { item: item.into() };
        let (route, quote) = [RouteKind::Road, RouteKind::Sea]
            .into_iter()
            .find_map(|k| {
                world
                    .quote_shipment(3, 2, k, &source, kg)
                    .ok()
                    .map(|q| (k, q))
            })
            .unwrap();
        days = days.max(quote.days);
        world.send(3, 2, route, source, kg).unwrap();
    }
    for _ in 0..=days {
        step(&mut world, &chains);
    }
    for (item, kg) in sent {
        let arrived = item_kg(&world, 2, item);
        assert!((arrived - kg).abs() < 1e-6, "{item}: {arrived}");
    }
    audits(&world);
}
