//! PET1d planet-layer tests: the refinery (washes, wax, the lamp oil
//! standard, the sludge's acid, the markets, off-specification kerosene,
//! causticizing its own soda), the shale retort works, the superphosphate
//! works on the won-back acid, and conservation, determinism and saves. The
//! refinery works in region 2 on its paraffinic field, with caustic soda from
//! a salt electrolysis works or causticized from a Solvay factory's soda ash,
//! and acid from a lead chamber with a Glover tower; the retort works is at
//! home on the oil shale bed.
use crate::elec2d_works::{Chains, audits, item_kg, step, supplies, wet_site, works_of};
use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, species_molar_mass_formula},
        thermo::Species,
    },
};
use chemifacta_economy::{
    FertilizerFeedstock, LedgerCategory, Ware,
    regional::{
        FactoryDesign, FactorySize, LeadChamberPilotConditions, RegionalError, ShipmentSource,
        works::{
            self, CausticFinish, ChlorAlkaliInput, CrudeSource, Cut, KilnFuel, PowerHouseInput,
            RefineryInput, RefineryLimit, RefineryRecord, ShaleRetortInput, SuperphosphateInput,
            WorksReason, WorksRefusal,
        },
    },
};
use chemifacta_planet::*;
use chemifacta_world::{BedKind, Charge, KnownHoleState, Position};

pub(crate) fn refused(error: &PlanetError, why: WorksRefusal) -> bool {
    matches!(error, PlanetError::Regional(RegionalError::Works(r)) if *r == why)
}

/// A well on the oil ring of region `n`'s field.
pub(crate) fn well(world: &mut World, chains: &Chains, n: RegionNumber) -> u64 {
    let system = world.petroleum_system(n).unwrap();
    let field = system
        .structures
        .iter()
        .find(|s| s.charge == Charge::Oil)
        .unwrap();
    let ring = (field.gas_cap_radius_m + field.hydrocarbon_radius_m) / 2;
    let position = [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| Position {
            x_m: (i64::from(field.position.x_m) + dx * i64::from(ring)).max(0) as u32,
            z_m: (i64::from(field.position.z_m) + dz * i64::from(ring)).max(0) as u32,
        })
        .find(|&p| world.quote_drill(n, p, 600_000).is_ok())
        .unwrap();
    world.start_drill(n, position, 600_000, 2).unwrap();
    let hole = known_holes(world, n).last().unwrap().0;
    for _ in 0..260 {
        if known_holes(world, n)
            .iter()
            .any(|&(id, reported)| id == hole && reported)
        {
            break;
        }
        step(world, chains);
    }
    world.build_well(n, hole).unwrap()
}

pub(crate) fn known_holes(world: &World, n: RegionNumber) -> Vec<(u32, bool)> {
    world
        .region(n)
        .unwrap()
        .region()
        .petroleum_known()
        .holes
        .iter()
        .map(|h| (h.id, matches!(h.state, KnownHoleState::Reported { .. })))
        .collect()
}

/// `kg` of the acid of a lead chamber in the home region (with or without a
/// Glover tower) shipped to region 2.
pub(crate) fn chamber_acid(world: &mut World, chains: &Chains, glover: bool, kg: f64) {
    let site = crate::support::city_node(world, HOME_REGION);
    let chamber = world
        .build_factory_design(
            HOME_REGION,
            site,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                glover,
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
    let src = ShipmentSource::Warehouse { factory: chamber };
    let route = [RouteKind::Road, RouteKind::Sea]
        .into_iter()
        .find(|&k| world.quote_shipment(HOME_REGION, 2, k, &src, kg).is_ok())
        .unwrap();
    let days = world
        .quote_shipment(HOME_REGION, 2, route, &src, kg)
        .unwrap()
        .days;
    world.send(HOME_REGION, 2, route, src, kg).unwrap();
    // The chamber stops there, so no more of its acid follows.
    world.pause_factory(HOME_REGION, chamber).unwrap();
    for _ in 0..=days {
        step(world, chains);
    }
}

/// A power house, a salt electrolysis works with its chamber and finishing
/// to caustic soda in region `n`.
pub(crate) fn electrolysis(world: &mut World, n: RegionNumber, site: Position) {
    world
        .build_power_house(
            n,
            site,
            PowerHouseInput {
                engine: chemifacta_core::power::Engine::SingleExhaust,
                rated_kw: 30,
                fuel: KilnFuel::Coal,
            },
        )
        .unwrap();
    let cells = world
        .build_chlor_alkali_works(
            n,
            site,
            ChlorAlkaliInput {
                cells: 20,
                anode: chemifacta_core::electro::chlor_alkali::AnodeMaterial::Magnetite,
                draw_centimol_per_l: 200,
                finish: CausticFinish::OpenPan,
            },
        )
        .unwrap();
    world.add_bleach_chamber(n, cells, 200).unwrap();
}

/// The free CaO's share by mass of region `n`'s warehouse quicklime.
fn free_lime_share(world: &World, n: RegionNumber) -> f64 {
    let elements = ElementTable::builtin().unwrap();
    let lot = &world.region(n).unwrap().industry().works_store()[works::QUICKLIME];
    let compound_mol: f64 = lot
        .components
        .iter()
        .map(|c| match c {
            Component::Chemical { formula, mol, .. } if formula == "CaO" => *mol,
            _ => 0.0,
        })
        .sum();
    let free_mol = lot.phase_mol(Species::Lime) + compound_mol;
    free_mol * species_molar_mass_formula("CaO", &elements).unwrap()
        / lot.mass_kg(&elements).unwrap()
}

pub(crate) fn refinery_input(source: CrudeSource) -> RefineryInput {
    RefineryInput {
        source,
        cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
        naphtha_blend_percent: 0,
        burn_naphtha: false,
        press_wax: true,
        recover_acid: false,
    }
}

pub(crate) fn record(world: &World, n: RegionNumber, id: u64) -> RefineryRecord {
    let w = works_of(world, n, id);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    w.last.unwrap().refinery.unwrap()
}

/// Region 2 with an oil well, a Glover lead chamber and caustic soda.
pub(crate) fn refinery_world() -> (World, Chains, u64) {
    let (mut world, chains) = supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "PET1d test capital")
        .unwrap();
    let w = well(&mut world, &chains, 2);
    chamber_acid(&mut world, &chains, true, 600.0);
    let site = wet_site(&world, 2);
    electrolysis(&mut world, 2, site);
    for _ in 0..10 {
        step(&mut world, &chains);
    }
    assert!(item_kg(&world, 2, works::CAUSTIC_SODA) > 1.0);
    (world, chains, w)
}

#[test]
fn the_refinery_makes_lamp_oil_wax_and_sells_only_what_meets_the_standard() {
    let (mut world, chains, w) = refinery_world();
    let site = wet_site(&world, 2);
    let input = refinery_input(CrudeSource::Tank(w));
    // Forms and sizes out of range.
    for (grams, bad, why) in [
        (999_999, input.clone(), WorksRefusal::InvalidRefineryRate),
        (
            200_000_001,
            input.clone(),
            WorksRefusal::InvalidRefineryRate,
        ),
        (
            2_000_000,
            RefineryInput {
                cuts: vec![Cut::Naphtha, Cut::Heavy],
                ..input.clone()
            },
            WorksRefusal::InvalidRefinery,
        ),
        (
            2_000_000,
            RefineryInput {
                naphtha_blend_percent: 101,
                ..input.clone()
            },
            WorksRefusal::InvalidRefinery,
        ),
    ] {
        let e = world.quote_refinery(2, site, grams, &bad).unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }
    let quote = world.quote_refinery(2, site, 2_000_000, &input).unwrap();
    assert_eq!(quote.construction_silver, 92_000);
    assert_eq!(quote.crew_count, 6);
    let plant = world.build_refinery(2, site, 2_000_000, &input).unwrap();
    for ware in [Ware::LampOil, Ware::ParaffinWax, Ware::Naphtha] {
        assert!(world.economy().ware_market_started(ware));
    }
    let e = world.set_works_rate(2, plant, 1_000_000).unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRate), "{e:?}");

    let tank_before = world
        .region(2)
        .unwrap()
        .industry()
        .petroleum_works()
        .tanks()[&w]
        .grams;
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    println!("refinery day: {r:?}");
    assert!(r.crude_kg > 0.0 && r.lamp_oil_kg > 0.5 * r.crude_kg);
    assert!(r.wax_kg > 0.0 && r.naphtha_kg > 0.0);
    // Straight kerosene: the base oil's fire test, 125 F.
    let point = r.burning_point_k.unwrap();
    assert!(
        (point - ((125.0 - 32.0) * 5.0 / 9.0 + 273.15)).abs() < 1e-6,
        "{point}"
    );
    assert!(r.lamp_passes);
    assert!(r.acid_kg > 0.0 && r.caustic_kg > 0.0 && r.spent_soda_kg > 0.0);
    assert!(r.sludge_kg > 0.0 && r.recovered_acid_kg == 0.0);
    // Its own coke and oil fire the still; coal drives the chillers.
    assert!(r.own_fuel_kg > 0.0 && r.chiller_coal_kg > 0.0);
    assert!(r.water_t > 0.0);
    assert!((r.lamp_oil_stock_kg - item_kg(&world, 2, works::LAMP_OIL)).abs() < 1e-9);
    let industry = world.region(2).unwrap().industry();
    let taken = tank_before as f64 / 1000.0;
    assert!(industry.petroleum_balanced(world.region(2).unwrap().region()));
    assert!(r.crude_kg <= taken + 1.0);
    assert_eq!(item_kg(&world, 2, works::OFF_SPEC_LAMP_OIL), 0.0);
    // The warehouse's caustic soda serves; nothing is causticized. The
    // washes' acid is the chamber's, strong enough.
    assert!(r.soda_ash_kg == 0.0 && r.quicklime_kg == 0.0 && r.causticizing_mud_kg == 0.0);
    assert!(industry.strongest_acid_fraction().unwrap().unwrap() >= 0.74);

    // The lamp oil, the wax and the naphtha sell at their markets.
    for (ware, item) in [
        (Ware::LampOil, works::LAMP_OIL),
        (Ware::ParaffinWax, works::PARAFFIN_WAX),
        (Ware::Naphtha, works::NAPHTHA),
    ] {
        assert!(item_kg(&world, 2, item) > 0.0, "{item}");
        let quote = world.quote_ware(2, ware).unwrap();
        assert!(quote.demand_price_coefficient > 0.0);
        world.sell_ware(2, ware).unwrap();
        assert_eq!(item_kg(&world, 2, item), 0.0);
        audits(&world);
    }
    for (ware, why) in [
        (Ware::LampOil, WorksRefusal::NoLampOil),
        (Ware::ParaffinWax, WorksRefusal::NoParaffinWax),
        (Ware::Naphtha, WorksRefusal::NoNaphtha),
    ] {
        let e = world.quote_ware(2, ware).unwrap_err();
        assert!(refused(&e, why), "{why:?} {e:?}");
    }

    // All the naphtha blended in: below the standard, so kept apart from the
    // lamp oil, and not sold.
    world
        .set_refinery(
            2,
            plant,
            &RefineryInput {
                naphtha_blend_percent: 100,
                ..input.clone()
            },
        )
        .unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert!(!r.lamp_passes && r.burning_point_k.is_none() && r.naphtha_kg == 0.0);
    assert_eq!(item_kg(&world, 2, works::LAMP_OIL), 0.0);
    let off_spec = item_kg(&world, 2, works::OFF_SPEC_LAMP_OIL);
    assert!((off_spec - r.lamp_oil_kg).abs() < 1e-6, "{off_spec}");
    assert!(r.lamp_oil_stock_kg >= off_spec - 1e-6);
    let e = world.quote_ware(2, Ware::LampOil).unwrap_err();
    assert!(refused(&e, WorksRefusal::NoLampOil), "{e:?}");
    audits(&world);

    // The sludge's acid won back waits in the warehouse; naphtha burns.
    world
        .set_refinery(
            2,
            plant,
            &RefineryInput {
                recover_acid: true,
                burn_naphtha: true,
                naphtha_blend_percent: 10,
                ..input.clone()
            },
        )
        .unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    println!("refinery recovering: {r:?}");
    // The stored off-specification kerosene fires the still before the day's
    // own oil, which is stored instead, and no coal goes to the furnaces.
    assert!(r.off_spec_burnt_kg > 0.0 && r.coal_kg == 0.0, "{r:?}");
    assert!(r.own_fuel_kg >= r.off_spec_burnt_kg);
    assert!(
        (item_kg(&world, 2, works::OFF_SPEC_LAMP_OIL) - (off_spec - r.off_spec_burnt_kg)).abs()
            < 1e-6
    );
    assert!(r.lamp_passes && item_kg(&world, 2, works::LAMP_OIL) > 0.0);
    assert!(r.recovered_acid_kg > 0.0);
    assert!((r.recovered_acid_fraction - 0.645).abs() < 1e-9);
    assert!(item_kg(&world, 2, works::SLUDGE_ACID) > 0.0);
    audits(&world);

    // A superphosphate works takes the won-back acid before any other.
    world
        .set_fertilizer_feed_order(2, FertilizerFeedstock::PhosphateRock, 300.0)
        .unwrap();
    step(&mut world, &chains);
    let sp_site = wet_site(&world, 2);
    let sp = world
        .build_superphosphate_works(
            2,
            sp_site,
            100_000,
            SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 7,
            },
        )
        .unwrap();
    let held = item_kg(&world, 2, works::SLUDGE_ACID);
    step(&mut world, &chains);
    let sp_works = works_of(&world, 2, sp);
    assert_eq!(sp_works.reason, None, "{:?}", sp_works.reason);
    let made = sp_works.last.unwrap().superphosphate.unwrap();
    // All the won-back acid held that morning went in, besides the depot's.
    let after_refinery = record(&world, 2, plant).recovered_acid_kg;
    assert!(
        made.h2so4_kg > 0.645 * held * 0.99,
        "{} {held}",
        made.h2so4_kg
    );
    assert!(made.acid_kg >= held - 1e-6);
    assert!((item_kg(&world, 2, works::SLUDGE_ACID) - after_refinery).abs() < 1e-6);
    audits(&world);

    // Determinism and saves, byte for byte.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());

    // The tank runs low: a smaller day, with the reason.
    world.set_refinery(2, plant, &input).unwrap();
    world
        .with_region(2, |region, industry, _| {
            let held = industry.petroleum_works().tanks()[&w].grams;
            if held > 500_000 {
                industry.issue_crude(region, w, held - 500_000)?;
            }
            Ok(())
        })
        .unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    assert_eq!(r.limit, Some(RefineryLimit::Crude));
    assert!(r.crude_kg < 1_999.0, "{}", r.crude_kg);
}

#[test]
fn a_refinery_waits_for_what_it_lacks() {
    let (mut world, chains) = supplies();
    let w = well(&mut world, &chains, 2);
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let site = wet_site(&world, 2);
    let plant = world
        .build_refinery(2, site, 1_000_000, &refinery_input(CrudeSource::Tank(w)))
        .unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoWashAcid)
    );
    // A chamber without a Glover tower makes acid too weak to wash with.
    chamber_acid(&mut world, &chains, false, 100.0);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoWashAcid)
    );
    let weak = world
        .region(2)
        .unwrap()
        .industry()
        .strongest_acid_fraction()
        .unwrap()
        .unwrap();
    assert!((0.5..0.74).contains(&weak), "{weak}");
    // Depot acids mix: enough strong acid brings the mix to 74 % or more.
    chamber_acid(&mut world, &chains, true, 800.0);
    // No caustic soda, and no soda ash to causticize.
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoSodaAsh)
    );
    world
        .set_refinery(2, plant, &refinery_input(CrudeSource::RetortOil))
        .unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoCrude)
    );
}

#[test]
fn a_refinery_causticizes_its_own_soda_without_an_electrolysis_works() {
    use chemifacta_economy::regional::FactorySize as Size;
    use chemifacta_process::soda::{SodaRoute, SodaSettings};
    let (mut world, chains) = supplies();
    world
        .economy_mut()
        .credit(LedgerCategory::Sale, 800_000_000, "PET1d test capital")
        .unwrap();
    let w = well(&mut world, &chains, 2);
    chamber_acid(&mut world, &chains, true, 800.0);
    let (candidate, _) = crate::fat1d_soapworks::wet_candidate(&world, 2);
    world
        .build_factory(
            2,
            candidate,
            SodaRoute::Solvay,
            SodaSettings::default(),
            Size::Pilot,
            1.0,
        )
        .unwrap();
    for _ in 0..12 {
        step(&mut world, &chains);
    }
    let held = world
        .region(2)
        .unwrap()
        .industry()
        .glassworks_soda_ash_kg()
        .unwrap();
    assert!(held > 5.0, "{held}");
    assert_eq!(item_kg(&world, 2, works::CAUSTIC_SODA), 0.0);
    let quicklime = item_kg(&world, 2, works::QUICKLIME);
    assert!(quicklime > 5.0, "{quicklime}");
    let site = wet_site(&world, 2);
    let plant = world
        .build_refinery(2, site, 2_000_000, &refinery_input(CrudeSource::Tank(w)))
        .unwrap();
    step(&mut world, &chains);
    let r = record(&world, 2, plant);
    println!("refinery causticizing: {r:?}");
    assert_eq!(r.limit, None);
    assert!(r.caustic_kg == 0.0 && r.soda_ash_kg > 0.0 && r.quicklime_kg > 0.0);
    assert!(r.causticizing_mud_kg > 0.0 && r.spent_soda_kg > r.soda_ash_kg);
    assert!(r.lamp_passes);
    // About 1.2 kg of NaOH a day for 1080 kg of lamp oil, at the soap works'
    // proportions: about 1.6 kg of soda ash and 0.9 kg of free CaO. The
    // quicklime is weighed by its free CaO (BUG2), so more of it is drawn.
    assert!((1.2..2.4).contains(&r.soda_ash_kg), "{}", r.soda_ash_kg);
    let free_lime = free_lime_share(&world, 2);
    assert!((0.5..0.95).contains(&free_lime), "{free_lime}");
    let cao_per_soda = r.quicklime_kg * free_lime / r.soda_ash_kg;
    assert!(
        (cao_per_soda - 0.135 / 0.240).abs() < 1e-3,
        "{cao_per_soda}"
    );
    audits(&world);
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());
    audits(&world);
    // No quicklime: the works waits for it.
    world
        .with_region(2, |_, industry, _| {
            if industry.works_item_kg(works::QUICKLIME)? > 0.0 {
                industry.take_item_for_sale(works::QUICKLIME, WorksRefusal::NoQuicklime)?;
            }
            Ok(())
        })
        .unwrap();
    for (id, kind) in world
        .region(2)
        .unwrap()
        .industry()
        .works()
        .iter()
        .map(|(&id, w)| (id, w.kind))
        .collect::<Vec<_>>()
    {
        if kind == works::WorksKind::LimeKiln {
            world.pause_works(2, id).unwrap();
        }
    }
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, 2, plant).reason,
        Some(WorksReason::NoQuicklime)
    );
}

#[test]
fn the_shale_retort_works_makes_oil_and_liquor_with_its_own_gas_first() {
    let (mut world, mut chains) = supplies();
    let system = world.petroleum_system(HOME_REGION).unwrap();
    let bed = system.beds[0].clone();
    world
        .observe_petroleum(HOME_REGION, bed.position, 2)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let pit = world.build_pit(HOME_REGION, bed.id, 40_000_000).unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let site = wet_site(&world, HOME_REGION);
    let input = ShaleRetortInput {
        rock: BedKind::OilShale,
    };
    let e = world
        .quote_shale_retort(HOME_REGION, site, 9_999_999, input)
        .unwrap_err();
    assert!(refused(&e, WorksRefusal::InvalidRetortRate), "{e:?}");
    let quote = world
        .quote_shale_retort(HOME_REGION, site, 20_000_000, input)
        .unwrap();
    assert_eq!(quote.construction_silver, 2_000_000);
    assert_eq!(quote.crew_count, 10);
    let plant = world
        .build_shale_retort(HOME_REGION, site, 20_000_000, input)
        .unwrap();
    // No coal at home yet: the gas alone is not enough.
    step(&mut world, &chains);
    let w = works_of(&world, HOME_REGION, plant);
    assert!(
        w.reason == Some(WorksReason::NoFuel)
            || w.last.as_ref().is_some_and(|l| l.shale_retort.is_some()),
        "{w:?}"
    );
    let coal = {
        let region = world.region(HOME_REGION).unwrap().region();
        region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == chemifacta_world::Mineral::Coal)
            .unwrap()
            .id
    };
    let mine = world.build_mine(HOME_REGION, coal, 8_000_000).unwrap();
    world
        .with_region(HOME_REGION, |_, industry, _| {
            industry.set_mine_output(mine, chemifacta_economy::regional::mine::MineOutput::Lots)?;
            Ok(())
        })
        .unwrap();
    chains.add_mine(HOME_REGION, mine);
    for _ in 0..15 {
        step(&mut world, &chains);
    }
    let w = works_of(&world, HOME_REGION, plant);
    assert_eq!(w.reason, None, "{:?}", w.reason);
    let r = w.last.unwrap().shale_retort.unwrap();
    println!("retort day: {r:?}");
    assert!((r.rock_kg - 20_000.0).abs() < 1e-6);
    assert!(r.oil_kg > 0.0 && r.liquor_kg > 0.0 && r.spent_kg > 0.0);
    // The gas heats the retorts first; coal makes up the rest.
    assert!(r.gas_burnt_kg > 0.0 && r.gas_flared_kg.abs() < 1e-9 && r.coal_kg > 0.0);
    // For comparison, the sources' retorts burned 1 to 3 cwt of coal a ton
    // of shale (0.05 to 0.15 kg a kg).
    let per_kg = r.coal_kg / r.rock_kg;
    // The home coal is poor (about 21 MJ/kg), so it takes more than that.
    assert!((0.05..0.25).contains(&per_kg), "{per_kg}");
    assert!(r.water_t > 0.0);
    assert!(item_kg(&world, HOME_REGION, works::SHALE_CRUDE) > 0.0);
    assert!(item_kg(&world, HOME_REGION, works::LIQUOR) > 0.0);
    assert!(
        world
            .region(HOME_REGION)
            .unwrap()
            .industry()
            .liquor_free_nh3_mol()
            > 0.0
    );

    // Saves keep it byte for byte and go on alike.
    let bytes = world.save_json().unwrap();
    let mut loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    for _ in 0..3 {
        step(&mut world, &chains);
        step(&mut loaded, &chains);
    }
    assert_eq!(loaded.save_json().unwrap(), world.save_json().unwrap());

    // The pit gone and its rock taken: the works waits.
    world.remove_pit(HOME_REGION, pit).unwrap();
    world
        .with_region(HOME_REGION, |region, industry, _| {
            let held = industry.petroleum_works().piles()[&pit].grams;
            industry.issue_bed_rock(region, pit, held)?;
            Ok(())
        })
        .unwrap();
    step(&mut world, &chains);
    assert_eq!(
        works_of(&world, HOME_REGION, plant).reason,
        Some(WorksReason::NoRock)
    );
}

#[test]
fn the_comparisons_need_an_analysis_and_favour_the_oil_field() {
    let (mut world, chains) = supplies();
    // Nothing analysed yet.
    let lamp = world.compare_lamp_oil_sites(2).unwrap();
    assert_eq!(lamp.unestimated, Some(PetroleumUnestimated::NoCrudeAssay));
    let shale = world.compare_shale_oil_sites(HOME_REGION).unwrap();
    assert_eq!(shale.unestimated, Some(PetroleumUnestimated::NoRockAssay));

    let w = well(&mut world, &chains, 2);
    let lamp = world.compare_lamp_oil_sites(2).unwrap();
    assert_eq!(lamp.unestimated, None);
    let best = lamp.sites[0].estimate.clone().unwrap();
    println!("lamp oil: best {best:?}");
    let tank = world
        .region(2)
        .unwrap()
        .industry()
        .petroleum_works()
        .wells()[&w]
        .position;
    let city = world.region(2).unwrap().region().truth().cities()[0].position;
    let distance = |a: Position, b: Position| {
        (f64::from(a.x_m) - f64::from(b.x_m)).hypot(f64::from(a.z_m) - f64::from(b.z_m))
    };
    // The crude is heavier than the lamp oil it gives, so the cheapest
    // place is nearer the well than the city is.
    assert!(distance(lamp.sites[0].position, tank) < distance(city, tank));
    let at = |position: Position| {
        lamp.sites
            .iter()
            .filter(|s| s.estimate.is_some())
            .min_by(|a, b| {
                distance(a.position, position).total_cmp(&distance(b.position, position))
            })
            .unwrap()
            .estimate
            .clone()
            .unwrap()
    };
    let (near_field, near_city) = (at(tank), at(city));
    println!(
        "near the field {} near the city {}",
        near_field.total_cost_per_t, near_city.total_cost_per_t
    );
    assert!(near_field.total_cost_per_t < near_city.total_cost_per_t);
    let crude_leg = |e: &chemifacta_planet::PetroleumEstimate| e.costs["transport:crude_oil"];
    assert!(crude_leg(&near_field) < crude_leg(&near_city));

    // The shale: an outcrop's assay gives the estimate.
    let bed = world.petroleum_system(HOME_REGION).unwrap().beds[0].clone();
    world
        .observe_petroleum(HOME_REGION, bed.position, 2)
        .unwrap();
    for _ in 0..3 {
        step(&mut world, &chains);
    }
    let shale = world.compare_shale_oil_sites(HOME_REGION).unwrap();
    assert_eq!(shale.unestimated, None, "{:?}", shale.unestimated);
    let best = shale.sites[0].estimate.clone().unwrap();
    println!("shale oil: best {best:?}");
    assert!(best.costs["fuel:coal"] > 0.0 && best.costs["transport:oil_shale"] >= 0.0);
}
