//! MET3a-2: the lead works and the lead market through the planet: galena,
//! iron ore, limestone and coal mined in region 3, coke made, a lead blast
//! furnace and a reverberatory works fed from the warehouse, the bullion sold
//! on the city's lead market, every audit balanced; and the two lead location
//! comparisons (「鉛（反射炉）」「鉛（溶鉱炉）」).
use chemifacta_economy::regional::{FactoryDesign, FactorySize, LeadChamberPilotConditions};
use chemifacta_economy::{
    Economy, LedgerCategory, Ware,
    regional::{
        mine::MineOutput,
        works::{self, WorksKind},
    },
};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_lab::sulfuric_acid::SulfurSource;
use chemifacta_logistics::NodeId;
use chemifacta_planet::*;
use chemifacta_world::{
    AssayProtocol, DepositId, Estimate, Measurement, Mineral, Position, Property, SurveyArea,
    SurveyId, SurveyMethod, SurveyReport, SurveyTarget,
};

const HILLS: RegionNumber = 3;

fn planet() -> World {
    let mut economy = Economy::new(12).unwrap();
    economy
        .credit(LedgerCategory::Sale, 900_000_000, "MET3a-2 test capital")
        .unwrap();
    let mut world = World::new(PlanetConfig::bundled().unwrap(), 0x4348_454d, economy).unwrap();
    world.send_expedition(HILLS).unwrap();
    while world.knowledge().region(HILLS).unwrap().report.is_none() {
        world.advance_day().unwrap();
    }
    world.establish(HILLS, BaseKind::FactorySite).unwrap();
    let fresh = world.config().generate_region(world.seed(), HILLS).unwrap();
    let knowledge = fully_surveyed_knowledge(&fresh).unwrap();
    world
        .with_region(HILLS, |r, industry, _| {
            for report in knowledge.reports() {
                industry.apply_survey(r, report.clone())?;
            }
            Ok(())
        })
        .unwrap();
    world
}

fn deposit(world: &World, mineral: Mineral) -> DepositId {
    world
        .region(HILLS)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.mineral == mineral)
        .unwrap()
        .id
}

fn city(world: &World) -> Position {
    world.region(HILLS).unwrap().region().truth().cities()[0].position
}

fn audits(world: &World) {
    assert!(world.conservation_audit().unwrap().balanced);
    for s in world.regions().values() {
        let audit = s.industry().works_audit().unwrap();
        assert!(audit.balanced, "works account {}", audit.max_relative_error);
    }
}

/// Mines of galena, iron ore, limestone and coal (lots in the depot) and
/// coke ovens, run until the coke and the lots are there.
fn supplied() -> World {
    let mut world = planet();
    let mut ids = Vec::new();
    for mineral in [
        Mineral::Galena,
        Mineral::Hematite,
        Mineral::Limestone,
        Mineral::Coal,
    ] {
        let id = world
            .build_mine(HILLS, deposit(&world, mineral), 12_000_000)
            .unwrap();
        ids.push((id, mineral));
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, mineral) in &ids {
                if matches!(mineral, Mineral::Limestone | Mineral::Coal) {
                    industry.set_mine_output(*id, MineOutput::Lots)?;
                }
            }
            Ok(())
        })
        .unwrap();
    for _ in 0..2 {
        world.advance_day().unwrap();
    }
    world
        .with_region(HILLS, |_, industry, _| {
            for (id, _) in &ids {
                if industry.mine_yard(*id).is_some() || industry.mine_seam_yard(*id).is_some() {
                    industry.move_mine_yard_to_depot(*id)?;
                }
            }
            Ok(())
        })
        .unwrap();
    let at = city(&world);
    world
        .build_works(HILLS, WorksKind::CokeOvens, at, 3_000_000, None, None)
        .unwrap();
    for _ in 0..3 {
        world.advance_day().unwrap();
    }
    world
}

#[test]
fn the_galena_deposit_is_the_last_of_the_hills_and_a_lots_only_ore() {
    let world = planet();
    let deposits = world.region(HILLS).unwrap().region().truth().deposits();
    // NUC1d added the uraninite after the galena and ADV1f the pyrolusite
    // after that; the galena is the fifth.
    let last = deposits.last().unwrap();
    assert_eq!(last.mineral, Mineral::Pyrolusite);
    assert_eq!((deposits.len(), last.id.0), (7, 7));
    assert_eq!(
        (deposits[5].id.0, deposits[5].mineral),
        (6, Mineral::Uraninite)
    );
    assert_eq!(
        (deposits[4].id.0, deposits[4].mineral),
        (5, Mineral::Galena)
    );
    // The four older deposits keep their numbers and minerals.
    let first: Vec<_> = deposits[..4].iter().map(|d| (d.id.0, d.mineral)).collect();
    assert_eq!(
        first,
        [
            (1, Mineral::Limestone),
            (2, Mineral::Coal),
            (3, Mineral::Hematite),
            (4, Mineral::Pyrite)
        ]
    );
}

#[test]
fn a_lead_blast_furnace_makes_bullion_that_sells_on_the_lead_market() {
    // MET3a-2.1: the hills' own iron ore cannot flux the lead slag, so the
    // furnace charges the lead chambers' pyrites cinder.
    let (mut world, _id) = cinder_fluxed();
    let coke = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::COKE)
        .unwrap();
    assert!(coke > 0.0, "the ovens made coke");
    // The first lead works opened the lead market (captured once).
    assert!(world.economy().ware_market_started(Ware::Lead));
    for _ in 0..4 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let held = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::LEAD_BULLION)
        .unwrap();
    assert!(held > 0.0, "bullion made");
    let record = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works()
        .values()
        .find(|w| w.kind == WorksKind::LeadBlastFurnaceWorks)
        .unwrap()
        .last
        .clone()
        .expect("a working day")
        .lead_blast
        .expect("a lead blast day");
    assert!(record.slag_checks.len() == 3 && record.silver_in_bullion_kg > 0.0);
    // Sell it: priced at the city, paid on arrival, the silver goes with it.
    let quote = world.quote_ware(HILLS, Ware::Lead).unwrap();
    assert!(quote.amount > 0 && quote.base_price_per_kg == 15.7);
    let sale = world.sell_ware(HILLS, Ware::Lead).unwrap();
    assert_eq!(sale.quote.mass_kg.value, held);
    assert!(sale.quote.amount > 0);
    // The works keep running: after the day only what was made since is held
    // (less than the sold lot plus a day's output).
    world.advance_day().unwrap();
    let after = world
        .region(HILLS)
        .unwrap()
        .industry()
        .works_item_kg(works::LEAD_BULLION)
        .unwrap();
    assert!(
        after < held,
        "the sold bullion left the warehouse: {after} < {held}"
    );
    audits(&world);
}

#[test]
fn thirty_days_of_both_lead_works_keep_every_audit_balanced_and_repeat() {
    let run = || {
        // The blast furnace charges the kept cinder (MET3a-2.1); both works
        // run beside it.
        let (mut world, _) = cinder_fluxed();
        let at = city(&world);
        world
            .build_works(
                HILLS,
                WorksKind::LeadReverberatoryWorks,
                at,
                100_000,
                None,
                None,
            )
            .unwrap();
        for day in 0..30 {
            world.advance_day().unwrap();
            if day % 10 == 9 {
                audits(&world);
            }
        }
        assert!(
            world
                .region(HILLS)
                .unwrap()
                .industry()
                .works_item_kg(works::LEAD_BULLION)
                .unwrap()
                > 0.0
        );
        world
    };
    let a = run();
    let b = run();
    assert_eq!(a.save_json().unwrap(), b.save_json().unwrap());
    let bytes = a.save_json().unwrap();
    let loaded = World::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
}

#[test]
fn the_reverberatory_comparison_prices_each_surveyed_galena_source() {
    let world = planet();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
        .unwrap();
    assert!(!c.unestimated && c.works == LeadWorks::Reverberatory);
    assert_eq!(c.note, NOTE_REVERBERATORY);
    let mut last = f64::NEG_INFINITY;
    let mut priced = 0;
    for site in &c.sites {
        let Some(e) = &site.estimate else {
            last = f64::INFINITY;
            continue;
        };
        priced += 1;
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
        assert!(e.total_cost_per_t >= last, "not cheapest first");
        last = e.total_cost_per_t;
        for key in [
            "raw:ore",
            "transport:ore",
            "raw:coal",
            "transport:coal",
            "wages",
            "upkeep",
            "capital",
            "power",
        ] {
            assert!(e.costs.contains_key(key), "missing {key}");
        }
        // MET3a-2.3: the source's 46 % of the ore as coal, priced, with its
        // carbon dioxide and ash reported (not priced).
        assert!((e.coal_kg_per_t / e.ore_kg_per_t - 0.46).abs() < 1e-9);
        assert!(e.costs["raw:coal"] > 0.0 && e.coal_source.is_some());
        assert!(e.fuel_co2_kg_per_t > 0.5 * e.coal_kg_per_t, "{e:?}");
        assert!(e.fuel_ash_kg_per_t > 0.0 && e.fuel_ash_kg_per_t < e.coal_kg_per_t);
        assert!(e.ore_kg_per_t > 1000.0 && e.bullion_t_per_day > 0.0);
        assert!(e.so2_kg_per_t > 0.0 && e.dust_kg_per_t > 0.0);
        assert!(e.coke_kg_per_t == 0.0);
    }
    assert!(priced > 0);
    assert_eq!(
        world
            .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
            .unwrap(),
        c
    );
}

#[test]
fn the_blast_furnace_comparison_needs_a_carbonized_coal() {
    let world = planet();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(c.unestimated, "no coal has been carbonized");
    assert_eq!(c.note, NOTE_BLAST_FURNACE);
    assert!(c.sites.iter().all(|s| s.estimate.is_none()));
}

// ---- MET3a-2.1: the slag of the blast furnace ----

fn protocol() -> AssayProtocol {
    AssayProtocol {
        grade_resolution_ppm: 1000,
        salinity_resolution_mg_per_water_liter: 100,
    }
}

fn next_survey_id(world: &World) -> u64 {
    world
        .region(HILLS)
        .unwrap()
        .region()
        .knowledge()
        .reports()
        .iter()
        .map(|r| r.id.0)
        .max()
        .unwrap_or(0)
        + 1
}

/// The report a sample analysis of each given mineral's deposit gives
/// (every component of the ore, quantized to the protocol's resolution as
/// `FieldSample::analyse` does). The test builds it from the deposit's
/// initial composition instead of debiting a sample from the deposit.
fn analyse(world: &mut World, minerals: &[Mineral]) {
    for mineral in minerals {
        let id = deposit(world, *mineral);
        let survey = next_survey_id(world);
        let day = world.day();
        let d = world
            .region(HILLS)
            .unwrap()
            .region()
            .truth()
            .deposits()
            .iter()
            .find(|d| d.id == id)
            .unwrap()
            .clone();
        let resolution = u64::from(protocol().grade_resolution_ppm);
        let measurements = d
            .initial_stock
            .components()
            .keys()
            .map(|substance| {
                let ppm = u64::from(d.initial_stock.fraction_ppm(*substance).unwrap());
                Measurement {
                    property: Property::MassFractionPpm(*substance),
                    estimate: Estimate {
                        value: (ppm / resolution * resolution + resolution / 2).min(1_000_000),
                        absolute_uncertainty: resolution / 2 + 1,
                    },
                }
            })
            .collect();
        let report = SurveyReport {
            id: SurveyId(survey),
            target: SurveyTarget::Deposit(id),
            area: SurveyArea {
                center: d.position,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: None,
            measurements,
        };
        world
            .with_region(HILLS, |r, industry, _| {
                industry.apply_survey(r, report)?;
                Ok(())
            })
            .unwrap();
    }
}

fn blast_works(world: &mut World, grams: u64) -> u64 {
    let at = city(world);
    world
        .build_works(
            HILLS,
            WorksKind::LeadBlastFurnaceWorks,
            at,
            grams,
            None,
            None,
        )
        .unwrap()
}

fn reason(world: &World, id: u64) -> Option<works::WorksReason> {
    world.region(HILLS).unwrap().industry().works()[&id].reason
}

fn galena_kg(world: &World) -> f64 {
    world
        .region(HILLS)
        .unwrap()
        .industry()
        .warehouse_lots()
        .iter()
        .filter(|(_, y)| y.lot.material == works::ORE_GALENA)
        .map(|(_, y)| {
            y.stock
                .entries()
                .values()
                .map(|m| m.0 as f64 / 1e9)
                .sum::<f64>()
        })
        .sum()
}

#[test]
fn nothing_is_calculated_for_an_ore_that_was_surveyed_but_not_analysed() {
    let mut world = supplied();
    let id = blast_works(&mut world, 1_000_000);
    let before = galena_kg(&world);
    assert!(before > 0.0);
    world.advance_day().unwrap();
    assert_eq!(
        reason(&world, id),
        Some(works::WorksReason::FluxNotAnalysed)
    );
    assert_eq!(galena_kg(&world), before, "the ore stayed in the warehouse");
    audits(&world);
}

#[test]
fn the_iron_ore_of_the_hills_is_too_siliceous_to_flux_the_lead_slag() {
    let mut world = supplied();
    analyse(
        &mut world,
        &[Mineral::Galena, Mineral::Hematite, Mineral::Limestone],
    );
    let id = blast_works(&mut world, 1_000_000);
    let before = galena_kg(&world);
    world.advance_day().unwrap();
    // No ratio of this iron ore and limestone brings the slag into the printed
    // ranges (the ore's and the iron ore's silica are too much): nothing is
    // smelted, and the warehouse keeps the charge.
    assert_eq!(reason(&world, id), Some(works::WorksReason::FluxOutOfReach));
    assert_eq!(galena_kg(&world), before);
    let industry = world.region(HILLS).unwrap().industry();
    assert_eq!(industry.works_item_kg(works::LEAD_BULLION).unwrap(), 0.0);
    assert!(industry.works()[&id].last.is_none());
    audits(&world);
    // The works' own ratios (the old 0.40 and 0.25): the charge's slag is
    // far from the printed one, and it is not smelted either.
    world
        .with_region(HILLS, |_, industry, _| {
            Ok(industry.set_lead_blast_flux(
                id,
                works::IronFlux::IronOre,
                works::FluxRatios::Fixed {
                    iron_flux_kg_per_kg_ore: 0.40,
                    limestone_kg_per_kg_ore: 0.25,
                },
            )?)
        })
        .unwrap();
    world.advance_day().unwrap();
    assert_eq!(reason(&world, id), Some(works::WorksReason::SlagOutOfRange));
    assert_eq!(galena_kg(&world), before);
    let note = world.region(HILLS).unwrap().industry().works()[&id]
        .lead_blast
        .clone()
        .unwrap()
        .last_slag;
    // SiO2 near 78 % (MET3a-2's finding), far above the printed 30-33 %.
    assert!(note[0].fraction > 0.7 && !note[0].within, "{note:?}");
    audits(&world);
}

fn city_node(world: &World) -> NodeId {
    let state = world.region(HILLS).unwrap();
    let topology = PublicScenario::build(state.region(), state.region().knowledge()).unwrap();
    let city = state.region().truth().cities()[0].position;
    topology
        .network
        .nodes()
        .values()
        .find(|node| node.position == city)
        .unwrap()
        .id
}

/// The pyrite lead chamber, keeping its cinder, run until the depot holds
/// `grams` of it.
fn keep_cinder(world: &mut World, grams: u64) {
    let chamber = world
        .build_factory_design(
            HILLS,
            city_node(world),
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                source: SulfurSource::Pyrite,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.1,
            None,
        )
        .unwrap();
    world
        .with_region(HILLS, |_, industry, _| {
            industry.set_keep_cinder(chamber, true)?;
            Ok(())
        })
        .unwrap();
    for _ in 0..40 {
        world.advance_day().unwrap();
        if world
            .region(HILLS)
            .unwrap()
            .industry()
            .cinder_grams()
            .unwrap()
            >= grams
        {
            return;
        }
    }
    panic!("the chamber kept too little cinder");
}

/// The world of the pyrites cinder flux: supplied, analysed, the chamber's
/// cinder kept, a blast furnace works charging it (calculated ratios).
fn cinder_fluxed() -> (World, u64) {
    let mut world = supplied();
    analyse(&mut world, &[Mineral::Galena, Mineral::Limestone]);
    keep_cinder(&mut world, 100_000);
    let id = blast_works(&mut world, 20_000);
    world
        .with_region(HILLS, |_, industry, _| {
            Ok(industry.set_lead_blast_flux(
                id,
                works::IronFlux::Cinder,
                works::FluxRatios::Calculated,
            )?)
        })
        .unwrap();
    (world, id)
}

#[test]
fn the_pyrites_cinder_fluxes_the_lead_slag_into_the_printed_ranges() {
    let (mut world, id) = cinder_fluxed();
    for _ in 0..3 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let industry = world.region(HILLS).unwrap().industry();
    let record = industry.works()[&id]
        .last
        .clone()
        .expect("a working day")
        .lead_blast
        .expect("a lead blast day");
    assert_eq!(record.iron_flux_kind, works::IronFlux::Cinder);
    assert!(
        record.ratios_calculated && record.iron_flux_kg > 0.0,
        "{record:?}"
    );
    assert!(
        record.slag_checks.iter().all(|c| c.within),
        "the calculated charge gives the printed slag: {:?}",
        record.slag_checks
    );
    assert!(record.silver_in_bullion_kg > 0.0 && record.so2_kg > 0.0);
    // The iron flux was the kept cinder (the chamber keeps adding to it; the
    // audits above close with what the furnace took), the bullion is held.
    assert!(industry.works_item_kg(works::LEAD_BULLION).unwrap() > 0.0);
}

#[test]
fn the_cinder_flux_days_repeat_exactly_and_survive_a_save() {
    let run = || {
        let (mut world, _) = cinder_fluxed();
        for _ in 0..6 {
            world.advance_day().unwrap();
        }
        audits(&world);
        world
    };
    let a = run();
    let b = run();
    let bytes = a.save_json().unwrap();
    assert_eq!(bytes, b.save_json().unwrap());
    assert_eq!(
        World::load_json(&bytes).unwrap().save_json().unwrap(),
        bytes
    );
}

#[test]
fn the_blast_furnace_comparison_takes_its_fluxes_from_the_slag_calculation() {
    let mut world = supplied();
    // Surveyed for their principal grade only: nothing is calculated for
    // ores that were not analysed, and the site says why.
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(!c.unestimated);
    assert!(c.sites.iter().all(|s| s.estimate.is_none()));
    assert!(
        c.sites
            .iter()
            .any(|s| s.reason == Some(REASON_FLUX_NOT_ANALYSED)),
        "a site that reaches the inputs says they were not analysed"
    );
    assert!(
        c.sites
            .iter()
            .all(|s| s.reason.is_none() || s.reason == Some(REASON_FLUX_NOT_ANALYSED))
    );
    // Analysed: the hills' own iron ore is too siliceous; no site can be
    // estimated, and the reason is that the slag cannot be brought in range.
    analyse(
        &mut world,
        &[Mineral::Galena, Mineral::Hematite, Mineral::Limestone],
    );
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(c.sites.iter().all(|s| s.estimate.is_none()));
    assert!(
        c.sites
            .iter()
            .any(|s| s.reason == Some(REASON_FLUX_OUT_OF_REACH))
    );
    assert!(
        c.sites
            .iter()
            .all(|s| s.reason.is_none() || s.reason == Some(REASON_FLUX_OUT_OF_REACH))
    );
    // A pretend analysis (a test input, not the deposit's truth) of a rich
    // iron ore: the slag calculation reaches the ranges and the sites are
    // priced with the calculated fluxes.
    let iron = deposit(&world, Mineral::Hematite);
    let at = world
        .region(HILLS)
        .unwrap()
        .region()
        .truth()
        .deposits()
        .iter()
        .find(|d| d.id == iron)
        .unwrap()
        .position;
    let survey = next_survey_id(&world);
    let day = world.day();
    let report = SurveyReport {
        id: SurveyId(survey),
        target: SurveyTarget::Deposit(iron),
        area: SurveyArea {
            center: at,
            radius_m: 0,
        },
        day,
        method: SurveyMethod::SampleAnalysis,
        surface: None,
        measurements: [
            (chemifacta_world::Substance::Fe2O3, 850_500),
            (chemifacta_world::Substance::SiO2, 148_500),
            (chemifacta_world::Substance::Kaolinite, 0),
        ]
        .into_iter()
        .map(|(s, v)| Measurement {
            property: Property::MassFractionPpm(s),
            estimate: Estimate {
                value: v,
                absolute_uncertainty: 501,
            },
        })
        .collect(),
    };
    world
        .with_region(HILLS, |r, industry, _| {
            industry.apply_survey(r, report)?;
            Ok(())
        })
        .unwrap();
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    let best = c.sites[0].estimate.clone().expect("estimated");
    let sum: f64 = best.costs.values().sum();
    assert!((sum - best.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
    for key in [
        "raw:ore",
        "raw:iron_ore",
        "raw:limestone",
        "raw:coke",
        "transport:coke",
        "wages",
    ] {
        assert!(best.costs.contains_key(key), "missing {key}");
    }
    // The fluxes are the calculated ones: iron ore per kg of ore within the
    // search bound, coke the sourced 12 % of the charge.
    let x = best.iron_ore_kg_per_t / best.ore_kg_per_t;
    let y = best.limestone_kg_per_t / best.ore_kg_per_t;
    assert!(x > 0.0 && x <= 3.0 && (0.0..=3.0).contains(&y), "{x} {y}");
    assert!((best.coke_kg_per_t / best.ore_kg_per_t - 0.12 * (1.0 + x + y)).abs() < 1e-9);
    // The reverberatory works needs no flux or coke.
    let rev = world
        .compare_lead_sites(HILLS, LeadWorks::Reverberatory)
        .unwrap();
    assert_ne!(
        rev.sites[0].estimate.as_ref().unwrap().total_cost_per_t,
        best.total_cost_per_t
    );
    assert_eq!(
        world
            .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
            .unwrap(),
        c
    );
}

/// MET3a-2.2: the pyrites cinder is the comparison's second iron flux, from
/// the player's own lead chamber, hauled from its place and priced by the
/// iron ore's price by its iron; without a chamber keeping its cinder there is
/// no cinder plan.
#[test]
fn the_comparison_offers_the_cinder_of_the_players_own_lead_chamber() {
    let mut world = supplied();
    analyse(&mut world, &[Mineral::Galena, Mineral::Limestone]);
    // No lead chamber: the hills' iron ore cannot flux the slag and there is
    // nothing else to offer.
    let none = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    assert!(none.sites.iter().all(|s| s.estimate.is_none()));
    keep_cinder(&mut world, 100_000);
    let c = world
        .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
        .unwrap();
    let priced: Vec<&LeadSite> = c.sites.iter().filter(|s| s.estimate.is_some()).collect();
    assert!(!priced.is_empty(), "the chamber's cinder is a plan");
    let chamber = world
        .region(HILLS)
        .unwrap()
        .industry()
        .cinder_sources()
        .unwrap();
    assert_eq!(chamber.len(), 1);
    let mut some_haul = false;
    for site in &priced {
        let e = site.estimate.as_ref().unwrap();
        assert_eq!(
            e.iron_flux,
            LeadIronFlux::Cinder {
                factory: chamber[0].factory,
                position: chamber[0].position
            }
        );
        assert!(e.cinder_kg_per_t > 0.0 && e.iron_ore_kg_per_t == 0.0);
        assert!(e.costs.contains_key("raw:cinder") && e.costs.contains_key("transport:cinder"));
        assert!(!e.costs.contains_key("raw:iron_ore"));
        assert!(e.costs["raw:cinder"] > 0.0, "the cinder is priced");
        assert!(e.notes.contains(&NOTE_CINDER_PRICE));
        let sum: f64 = e.costs.values().sum();
        assert!((sum - e.total_cost_per_t).abs() < 1e-6 * sum.max(1.0));
        some_haul |= e.costs["transport:cinder"] > 0.0;
    }
    assert!(some_haul, "a site away from the chamber pays its haul");
    // Deterministic.
    assert_eq!(
        world
            .compare_lead_sites(HILLS, LeadWorks::BlastFurnace)
            .unwrap(),
        c
    );
}

/// MET3a-2.3: in the planet's world the reverberatory works burns the mined
/// coal at the source's 46 % of its ore, and stops when the coal is gone.
#[test]
fn the_reverberatory_works_burns_the_mined_coal_and_every_audit_balances() {
    let mut world = supplied();
    let at = city(&world);
    let id = world
        .build_works(
            HILLS,
            WorksKind::LeadReverberatoryWorks,
            at,
            100_000,
            None,
            None,
        )
        .unwrap();
    let coal_before = coal_kg(&world);
    assert!(coal_before > 0.0);
    for _ in 0..4 {
        world.advance_day().unwrap();
        audits(&world);
    }
    let industry = world.region(HILLS).unwrap().industry();
    let record = industry.works()[&id]
        .last
        .clone()
        .expect("a working day")
        .lead_reverberatory
        .expect("a reverberatory day");
    assert!(
        (record.coal_kg / record.ore_kg - 0.46).abs() < 1e-6,
        "{record:?}"
    );
    assert!(record.fuel_co2_kg > 0.0 && record.fuel_ash_kg > 0.0);
    assert!(coal_kg(&world) < coal_before, "the coal was used");
}

fn coal_kg(world: &World) -> f64 {
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    world
        .region(HILLS)
        .unwrap()
        .industry()
        .warehouse_lots()
        .into_iter()
        .filter(|(_, y)| y.lot.material == "material.coal")
        .map(|(_, y)| y.lot.mass_kg(&e).unwrap())
        .sum()
}
