//! PH2a (docs/process/PH2a.md): the phase-3 and phase-4 great works played
//! from a save of the phase before, as `p2` does. Analysis only.
//!
//! ```text
//! cargo run -p chemifacta-planet --release --example ph1f_play -- p34 \
//!     load=<save> work=p3_farmland|p3_dyeworks|p3_telegraph|p4_air_nitrogen|
//!     p4_electric_age|p4_petroleum_polymers key=value...
//! ```
//!
//! The defaults are the settings PH2a measured. A size argument is the t a
//! day of a works' input (its size), not its output.
//! `grant=on`: silver enough for any run. `stop=on|off`: whether the making
//! of a good already met stops. `lines=on`: the last 30 days' ledger lines.
//! `sell=on|off` with `low=2000000 high=4000000`: while the money is under
//! `low`, the daily sending stops and the goods are sold at the city each
//! week, until the money is over `high`.
//! `installments=<silver>`: a what-if of paying that much of the reward in
//! step with the deliveries (the game pays at completion only).
//! `days=2400`, `save=<path>` (on completion), `amounts=item:kg,...` (other
//! amounts than the data's: with huge ones the run only draws the curve of
//! what has been made), `curve=100`, `verbose=on`.

use chemifacta_core::{
    electro::chlor_alkali::AnodeMaterial, nitric::plant::NitricMethod, power::Engine,
    rubber::works::Cure,
};
use chemifacta_economy::{
    FertilizerFeedstock, LedgerCategory,
    regional::{
        LeadChamberPilotConditions,
        works::{
            AdvMake, AmmoniaWorksInput, AmmoniumSulfateInput, CausticFinish, ChlorAlkaliInput,
            CompressorDrive, CrudeSource, Cut, HydrogenSource, NitricWorksInput, PhenolicSetting,
            PowerHouseInput, RefineryInput, ResinState, SuperphosphateInput,
        },
    },
};
use chemifacta_world::Charge;

use super::*;

/// A standing shipment the player wants, made once its source holds a lot.
type Wanted = (RegionNumber, RegionNumber, ShipmentSource, StandingRule);

struct Chain {
    wanted: Vec<Wanted>,
    /// The nitric works whose gauze is replaced when worn.
    nitric: Option<(RegionNumber, u64)>,
}

fn item(code: &str) -> ShipmentSource {
    ShipmentSource::WorksItem { item: code.into() }
}

fn daily(kg: f64) -> StandingRule {
    StandingRule::Daily {
        grams: (kg * 1000.0).round() as u64,
    }
}

/// The candidate point of region `n` with the most river water.
fn wettest(p: &Player, n: RegionNumber) -> (NodeId, Position) {
    let s = p.world.region(n).unwrap();
    let env = s.industry().environment();
    let grid = env.world_grid().unwrap();
    s.industry()
        .site_candidates(s.region())
        .unwrap()
        .into_iter()
        .filter_map(|(id, at)| {
            let node = grid.water_node_at(at)?;
            let water = env.water_nodes().get(&node)?.stock.water_mass().0;
            Some((water, std::cmp::Reverse(id.0), id, at))
        })
        .max_by_key(|x| (x.0, x.1))
        .map(|x| (x.2, x.3))
        .unwrap()
}

/// The region with a base and every deposit known.
fn open(p: &mut Player, n: RegionNumber) {
    if p.world.regions().contains_key(&n) && p.world.knowledge().region(n).unwrap().report.is_some()
    {
        return;
    }
    if n == HOME_REGION {
        return;
    }
    p.expand(n);
}

/// The mine of a mineral (lots into the yard) at `grams` a day, resumed or new.
fn ensure_mine(p: &mut Player, n: RegionNumber, mineral: Mineral, grams: u64) {
    let (deposit, _) = p.deposit(n, mineral);
    let found = p
        .world
        .region(n)
        .unwrap()
        .industry()
        .mines()
        .values()
        .find(|m| m.deposit == deposit)
        .map(|m| (m.id, m.ore_grams_per_day));
    if let Some((id, old)) = found {
        let _ = p.world.resume_mine(n, id);
        if old != grams {
            p.world.set_mine_rate(n, id, grams).unwrap();
        }
        if !p.mines.contains(&(n, id)) {
            p.mines.push((n, id));
        }
    } else {
        assert!(p.mine(n, mineral, grams), "{mineral:?} mine");
    }
}

/// Every mine of the player runs (they stand since the start of the run).
fn pause_mines(p: &mut Player) {
    let mines: Vec<(RegionNumber, u64)> = p
        .world
        .regions()
        .iter()
        .flat_map(|(&n, r)| r.industry().mines().keys().map(move |&id| (n, id)))
        .collect();
    for (n, id) in mines {
        let _ = p.world.pause_mine(n, id);
    }
    p.mines.clear();
}

fn pay(p: &mut Player, what: &str, cost: u64) {
    assert!(p.afford(what, cost), "no money for {what} ({cost})");
}

/// A lead chamber with a Glover tower at region `n`'s city.
fn lead_chamber(p: &mut Player, n: RegionNumber, factor: f64) -> u64 {
    let (city, _) = p.nodes(n);
    let design = FactoryDesign::LeadChamber(LeadChamberPilotConditions {
        glover: true,
        ..Default::default()
    });
    let quote = p
        .world
        .quote_factory_design(n, city, design.clone(), FactorySize::Pilot, factor, None)
        .unwrap();
    pay(
        p,
        &format!("lead chamber x{factor}"),
        quote.construction_silver,
    );
    p.world
        .build_factory_design(n, city, design, FactorySize::Pilot, factor, None)
        .unwrap()
}

fn simple_works(p: &mut Player, n: RegionNumber, kind: WorksKind, at: Position, grams: u64) -> u64 {
    let quote = p
        .world
        .quote_works(n, kind, at, grams, None, None)
        .unwrap_or_else(|e| panic!("{kind:?}: {e}"));
    pay(p, kind.code(), quote.construction_silver);
    p.world.build_works(n, kind, at, grams, None, None).unwrap()
}

fn lime_kiln(p: &mut Player, n: RegionNumber, grams: u64) {
    let (_, at) = p.deposit(n, Mineral::Limestone);
    let quote = p
        .world
        .quote_kiln_works(
            n,
            WorksKind::LimeKiln,
            at,
            grams,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
    pay(p, "lime_kiln", quote.construction_silver);
    p.world
        .build_kiln_works(
            n,
            WorksKind::LimeKiln,
            at,
            grams,
            None,
            None,
            Some(KilnForm::Lime(KilnFuel::Coal)),
        )
        .unwrap();
}

/// The region's coke ovens at `grams` of coal a day (a standing one of
/// another size is paused: ovens do not change their size).
fn coke_ovens(p: &mut Player, n: RegionNumber, grams: u64) -> u64 {
    let old: Vec<(u64, u64)> = p
        .world
        .region(n)
        .unwrap()
        .industry()
        .works()
        .values()
        .filter(|w| w.kind == WorksKind::CokeOvens)
        .map(|w| (w.id, w.grams_per_day))
        .collect();
    if let Some(&(id, _)) = old.iter().find(|(_, g)| *g == grams) {
        p.world.resume_works(n, id).unwrap();
        return id;
    }
    let at = p.city(n);
    simple_works(p, n, WorksKind::CokeOvens, at, grams)
}

fn power_house(p: &mut Player, n: RegionNumber, at: Position, kw: u32, fuel: KilnFuel) {
    // The engine whose range holds the rating.
    let engine = match kw {
        ..40 => Engine::SingleExhaust,
        40..100 => Engine::Corliss,
        _ => Engine::Compound,
    };
    let input = PowerHouseInput {
        engine,
        rated_kw: kw,
        fuel,
    };
    let quote = p.world.quote_power_house(n, at, input).unwrap();
    pay(
        p,
        &format!("power house {kw} kW"),
        quote.construction_silver,
    );
    p.world.build_power_house(n, at, input).unwrap();
}

fn soda_supply(p: &mut Player, chain: &mut Chain, to: RegionNumber, factor: f64) {
    open(p, 2);
    ensure_mine(p, 2, Mineral::Limestone, 1_000_000);
    let soda = p.soda_factory(2, factor);
    chain.wanted.push((
        2,
        to,
        ShipmentSource::Warehouse { factory: soda },
        daily(40.0),
    ));
}

fn setup(p: &mut Player, work: &str, args: &Args) -> Chain {
    let mut chain = Chain {
        wanted: Vec::new(),
        nitric: None,
    };
    let for_work = StandingRule::GreatWork { work: work.into() };
    match work {
        // 過リン酸石灰と硫安: the port's phosphate rock and the home chamber's
        // acid at home; the coke ovens' liquor in region 3.
        "p3_farmland" => {
            // `farm=1`: the works beside the home chamber (only the rock is
            // shipped). A lead chamber needs sulfur, so it cannot stand at
            // the port.
            let farm: RegionNumber = num(args, "farm", 1.0) as RegionNumber;
            open(p, 2);
            let rock = num(args, "rock", 450.0);
            p.world
                .set_fertilizer_feed_order(2, FertilizerFeedstock::PhosphateRock, rock)
                .unwrap();
            let acid = lead_chamber(p, HOME_REGION, num(args, "chamber", 0.1));
            let at = p.city(farm);
            let input = SuperphosphateInput {
                feed: FertilizerFeedstock::PhosphateRock,
                curing_days: 14,
            };
            let grams = (rock * 1000.0) as u64;
            let quote = p
                .world
                .quote_superphosphate_works(farm, at, grams, input)
                .unwrap();
            pay(p, "superphosphate_works", quote.construction_silver);
            p.world
                .build_superphosphate_works(farm, at, grams, input)
                .unwrap();
            if farm != 2 {
                chain
                    .wanted
                    .push((2, farm, item(works::PHOSPHATE_ROCK), daily(rock)));
            }
            let coke_at: RegionNumber = num(args, "coke_at", 3.0) as RegionNumber;
            open(p, coke_at);
            ensure_mine(p, coke_at, Mineral::Coal, grams_of(args, "coal", 4.0));
            let ovens = coke_ovens(p, coke_at, grams_of(args, "coke", 3.0));
            let cost = p.world.add_scrubber(coke_at, ovens).unwrap();
            p.built.push(format!("scrubber {cost}"));
            let at = p.city(coke_at);
            let input = AmmoniumSulfateInput {
                fuel: KilnFuel::Coal,
                feed: Default::default(),
            };
            let grams = grams_of(args, "as", 1.0);
            let quote = p
                .world
                .quote_ammonium_sulfate_works(coke_at, at, grams, input)
                .unwrap();
            pay(p, "ammonium_sulfate_works", quote.construction_silver);
            p.world
                .build_ammonium_sulfate_works(coke_at, at, grams, input)
                .unwrap();
            // The home chamber's acid to where it is used.
            if farm != HOME_REGION {
                chain.wanted.push((
                    HOME_REGION,
                    farm,
                    ShipmentSource::Warehouse { factory: acid },
                    daily(num(args, "acid_to_farm", 2000.0)),
                ));
            }
            if coke_at != HOME_REGION && coke_at != farm {
                chain.wanted.push((
                    HOME_REGION,
                    coke_at,
                    ShipmentSource::Warehouse { factory: acid },
                    daily(num(args, "acid_to_coke", 100.0)),
                ));
            }
            if coke_at != farm {
                chain
                    .wanted
                    .push((coke_at, farm, item(works::AMMONIUM_SULFATE), for_work));
            }
        }
        // さらし粉 at home; アリザリンのペースト at region 3's tar.
        "p3_dyeworks" => {
            p.saltworks(
                HOME_REGION,
                num(args, "salt", 0.25),
                SaltworksConditions::improved(0.0),
            );
            ensure_mine(p, HOME_REGION, Mineral::Coal, grams_of(args, "coal1", 2.0));
            ensure_mine(
                p,
                HOME_REGION,
                Mineral::Limestone,
                grams_of(args, "lime1", 1.0),
            );
            lime_kiln(p, HOME_REGION, grams_of(args, "kiln1", 1.0));
            let (_, at) = wettest(p, HOME_REGION);
            power_house(
                p,
                HOME_REGION,
                at,
                num(args, "kw", 30.0) as u32,
                KilnFuel::Coal,
            );
            let input = ChlorAlkaliInput {
                cells: num(args, "cells", 27.0) as u32,
                anode: AnodeMaterial::Magnetite,
                draw_centimol_per_l: 150,
                finish: CausticFinish::OpenPan,
            };
            let quote = p
                .world
                .quote_chlor_alkali_works(HOME_REGION, at, input)
                .unwrap();
            pay(p, "chlor_alkali_works", quote.construction_silver);
            let cells = p
                .world
                .build_chlor_alkali_works(HOME_REGION, at, input)
                .unwrap();
            let cost = p
                .world
                .add_bleach_chamber(HOME_REGION, cells, num(args, "floor", 200.0) as u32)
                .unwrap();
            p.built.push(format!("bleach chamber {cost:?}"));
            let acid = lead_chamber(p, HOME_REGION, num(args, "chamber", 0.1));
            ensure_mine(p, 3, Mineral::Coal, grams_of(args, "coal3", 4.0));
            coke_ovens(p, 3, grams_of(args, "coke", 3.0));
            ensure_mine(p, 3, Mineral::Limestone, grams_of(args, "lime3", 1.0));
            lime_kiln(p, 3, grams_of(args, "kiln3", 1.0));
            let (_, at) = wettest(p, 3);
            for (kind, grams) in [
                (WorksKind::TarDistillery, grams_of(args, "tar", 0.2)),
                (WorksKind::AlizarinWorks, grams_of(args, "dye", 0.005)),
            ] {
                let quote = p.world.quote_dyestuff_works(3, kind, at, grams).unwrap();
                pay(p, kind.code(), quote.construction_silver);
                p.world.build_dyestuff_works(3, kind, at, grams).unwrap();
            }
            chain.wanted.push((
                HOME_REGION,
                3,
                ShipmentSource::Warehouse { factory: acid },
                daily(num(args, "acid_to_3", 100.0)),
            ));
            chain.wanted.push((
                HOME_REGION,
                3,
                item(works::CAUSTIC_SODA),
                daily(num(args, "caustic_to_3", 10.0)),
            ));
            soda_supply(p, &mut chain, 3, num(args, "soda", 0.1));
            chain
                .wanted
                .push((3, HOME_REGION, item(works::ALIZARIN_PASTE), for_work));
        }
        // 精製銅 (bought blister) at home; 粗鉛 in region 3.
        "p3_telegraph" => {
            ensure_mine(p, HOME_REGION, Mineral::Coal, grams_of(args, "coal1", 1.0));
            let (_, at) = wettest(p, HOME_REGION);
            power_house(
                p,
                HOME_REGION,
                at,
                num(args, "kw", 10.0) as u32,
                KilnFuel::Coal,
            );
            let grams = grams_of(args, "copper", 0.07);
            let id = simple_works(p, HOME_REGION, WorksKind::ElectrolyticRefinery, at, grams);
            p.world
                .set_electrolytic_blister_purchase(HOME_REGION, id, true)
                .unwrap();
            ensure_mine(p, 3, Mineral::Coal, grams_of(args, "coal3", 2.0));
            ensure_mine(p, 3, Mineral::Galena, grams_of(args, "ore", 1.0));
            let at = p.city(3);
            let kind = if arg(args, "furnace", "reverb") == "blast" {
                WorksKind::LeadBlastFurnaceWorks
            } else {
                WorksKind::LeadReverberatoryWorks
            };
            simple_works(p, 3, kind, at, grams_of(args, "lead", 1.0));
            chain
                .wanted
                .push((3, HOME_REGION, item(works::LEAD_BULLION), for_work));
        }
        // 液体アンモニア from coal in region 3, 硝酸 from it by the gauze.
        "p4_air_nitrogen" => {
            soda_supply(p, &mut chain, 3, num(args, "soda", 0.1));
            ensure_mine(p, 3, Mineral::Coal, grams_of(args, "coal3", 25.0));
            coke_ovens(p, 3, grams_of(args, "coke", 3.0));
            ensure_mine(p, 3, Mineral::Limestone, grams_of(args, "lime3", 1.0));
            lime_kiln(p, 3, grams_of(args, "kiln3", 0.5));
            let (_, at) = wettest(p, 3);
            let input = AmmoniaWorksInput {
                pressure_atm: 200,
                bed_c: 500,
                drive: CompressorDrive::Steam,
                source: HydrogenSource::Coal,
                nitrogen_source: Default::default(),
            };
            let grams = grams_of(args, "nh3", 0.2);
            let quote = p.world.quote_ammonia_works(3, at, grams, input).unwrap();
            pay(p, "ammonia_works", quote.construction_silver);
            p.world.build_ammonia_works(3, at, grams, input).unwrap();
            let input = NitricWorksInput {
                method: NitricMethod::Oxidation,
                towers: 6,
                water_c: 15,
                soda_tower: false,
            };
            let grams = grams_of(args, "nitric", 0.2);
            let quote = p.world.quote_nitric_works(3, at, grams, input).unwrap();
            pay(p, "nitric_works", quote.construction_silver);
            let id = p.world.build_nitric_works(3, at, grams, input).unwrap();
            chain.nitric = Some((3, id));
            // Nitric acid is not shipped between regions: the great work is
            // in region 3, so both goods go to it where they are made.
        }
        // アルミニウム in region 3 (merchants' chemicals), ケイ素 in region 5.
        "p4_electric_age" => {
            let al_region: RegionNumber = num(args, "al_region", 3.0) as RegionNumber;
            open(p, al_region);
            if al_region != 2 {
                ensure_mine(p, al_region, Mineral::Coal, grams_of(args, "coal_al", 2.0));
            }
            let (_, at) = wettest(p, al_region);
            for _ in 0..num(args, "houses", 1.0) as u32 {
                power_house(
                    p,
                    al_region,
                    at,
                    num(args, "kw", 50.0) as u32,
                    KilnFuel::Coal,
                );
            }
            let grams = grams_of(args, "al", 0.02);
            let state = FermState::adv(AdvMake::Aluminium);
            let quote = p
                .world
                .quote_ferm_works(al_region, WorksKind::AluminiumWorks, at, grams, state)
                .unwrap();
            pay(p, "aluminium_works", quote.construction_silver);
            p.world
                .build_ferm_works(al_region, WorksKind::AluminiumWorks, at, grams, state)
                .unwrap();
            // Neither good is shipped between regions, so both are made in
            // the great work's region: the second is electrolytic copper from
            // bought blister.
            let copper = grams_of(args, "copper", 0.07);
            if copper > 0 {
                let quote = p
                    .world
                    .quote_works(
                        al_region,
                        WorksKind::ElectrolyticRefinery,
                        at,
                        copper,
                        None,
                        None,
                    )
                    .unwrap();
                pay(p, "electrolytic_refinery", quote.construction_silver);
                let id = p
                    .world
                    .build_works(
                        al_region,
                        WorksKind::ElectrolyticRefinery,
                        at,
                        copper,
                        None,
                        None,
                    )
                    .unwrap();
                p.world
                    .set_electrolytic_blister_purchase(al_region, id, true)
                    .unwrap();
            }
            // `silicon=on`: the silicon furnace of region 5, kept to show the
            // finding of PH2a (it takes no carbon the game can make).
            if arg(args, "silicon", "off") != "on" {
                return chain;
            }
            open(p, 5);
            ensure_mine(p, 5, Mineral::RiverSand, grams_of(args, "sand", 1.0));
            let forest = p.woodland(5, grams_of(args, "camp", 4.0) * 30);
            let camp = grams_of(args, "camp", 4.0);
            simple_works(p, 5, WorksKind::LoggingCamp, forest, camp);
            let at_kiln = forest;
            let quote = p
                .world
                .quote_works(
                    5,
                    WorksKind::CharcoalKiln,
                    at_kiln,
                    grams_of(args, "charcoal", 1.0),
                    Some(400),
                    None,
                )
                .unwrap();
            pay(p, "charcoal_kiln", quote.construction_silver);
            p.world
                .build_works(
                    5,
                    WorksKind::CharcoalKiln,
                    at_kiln,
                    grams_of(args, "charcoal", 1.0),
                    Some(400),
                    None,
                )
                .unwrap();
            let (_, at) = wettest(p, 5);
            power_house(p, 5, at, num(args, "kw_si", 100.0) as u32, KilnFuel::Wood);
            let grams = grams_of(args, "si", 0.5);
            let state = FermState::adv(AdvMake::SiliconMetal);
            let quote = p
                .world
                .quote_ferm_works(5, WorksKind::SiliconFurnaceWorks, at, grams, state)
                .unwrap();
            pay(p, "silicon_furnace_works", quote.construction_silver);
            p.world
                .build_ferm_works(5, WorksKind::SiliconFurnaceWorks, at, grams, state)
                .unwrap();
            // `si_coke=<kg a day>`: the furnace fed with the ovens' coke of
            // region 3, through the port (no route from 3 to 5).
            if let Some(kg) = args.get("si_coke") {
                let kg: f64 = kg.parse().unwrap();
                chain.wanted.push((3, 2, item(works::COKE), daily(kg)));
                chain
                    .wanted
                    .push((2, 5, item(works::COKE), StandingRule::Above { grams: 0 }));
            }
        }
        // 灯りの油・ゴム製品 in region 2, フェノール樹脂 in region 3.
        "p4_petroleum_polymers" => {
            open(p, 2);
            // The well.
            let system = p.world.petroleum_system(2).unwrap();
            let field = system
                .structures
                .iter()
                .find(|s| s.charge == Charge::Oil)
                .expect("an oil field");
            let ring = (field.gas_cap_radius_m + field.hydrocarbon_radius_m) / 2;
            let position = [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .map(|(dx, dz)| Position {
                    x_m: (i64::from(field.position.x_m) + dx * i64::from(ring)).max(0) as u32,
                    z_m: (i64::from(field.position.z_m) + dz * i64::from(ring)).max(0) as u32,
                })
                .find(|&at| p.world.quote_drill(2, at, 600_000).is_ok())
                .expect("a drill site");
            let wells = num(args, "wells", 1.0) as usize;
            let mut well_ids = Vec::new();
            for _ in 0..wells {
                p.world.start_drill(2, position, 600_000, 2).unwrap();
                let hole = p
                    .world
                    .region(2)
                    .unwrap()
                    .region()
                    .petroleum_known()
                    .holes
                    .last()
                    .unwrap()
                    .id;
                for _ in 0..300 {
                    if let Ok(id) = p.world.build_well(2, hole) {
                        well_ids.push(id);
                        break;
                    }
                    p.advance();
                }
            }
            let well = *well_ids.first().expect("a well");
            p.built.push(format!(
                "{} well(s) drilled by day {}",
                well_ids.len(),
                p.day()
            ));
            // Acid from the home chamber; soda ash for its own caustic from a
            // Solvay factory in the region, causticized with its lime.
            let acid = lead_chamber(p, HOME_REGION, num(args, "chamber", 0.1));
            chain.wanted.push((
                HOME_REGION,
                2,
                ShipmentSource::Warehouse { factory: acid },
                daily(num(args, "acid_to_2", 100.0)),
            ));
            ensure_mine(p, 2, Mineral::Coal, grams_of(args, "coal2", 8.0));
            ensure_mine(p, 2, Mineral::Limestone, grams_of(args, "lime2", 2.0));
            lime_kiln(p, 2, grams_of(args, "kiln2", 1.0));
            p.soda_factory(2, num(args, "soda", 0.1));
            let (_, site) = wettest(p, 2);
            let input = RefineryInput {
                source: CrudeSource::Tank(well),
                cuts: vec![Cut::Naphtha, Cut::Kerosene, Cut::Heavy],
                naphtha_blend_percent: 0,
                burn_naphtha: false,
                press_wax: false,
                recover_acid: false,
                cracking: false,
            };
            let grams = grams_of(args, "refinery", 1.0);
            let quote = p.world.quote_refinery(2, site, grams, &input).unwrap();
            pay(p, "refinery", quote.construction_silver);
            p.world.build_refinery(2, site, grams, &input).unwrap();
            chain
                .wanted
                .push((2, HOME_REGION, item(works::LAMP_OIL), for_work.clone()));
            // Rubber at the port.
            let cure = Cure {
                sulphur_parts: 10,
                temperature_c: 130,
                minutes: 180,
            };
            let grams = grams_of(args, "rubber", 0.02);
            let quote = p.world.quote_rubber_works(2, site, grams, cure).unwrap();
            pay(p, "rubber_works", quote.construction_silver);
            p.world.build_rubber_works(2, site, grams, cure).unwrap();
            p.world
                .set_rubber_order(2, num(args, "rubber_order", 25.0))
                .unwrap();
            chain
                .wanted
                .push((2, HOME_REGION, item(works::RUBBER_GOODS), for_work.clone()));
            // The resin chain from region 3's coal and pine.
            ensure_mine(p, 3, Mineral::Coal, grams_of(args, "coal3", 8.0));
            coke_ovens(p, 3, grams_of(args, "coke", 6.0));
            let (_, at) = wettest(p, 3);
            let grams = grams_of(args, "tar", 1.0);
            let quote = p
                .world
                .quote_dyestuff_works(3, WorksKind::TarDistillery, at, grams)
                .unwrap();
            pay(p, "tar_distillery", quote.construction_silver);
            p.world
                .build_dyestuff_works(3, WorksKind::TarDistillery, at, grams)
                .unwrap();
            let camp = grams_of(args, "camp", 3.0);
            let forest = p.woodland(3, camp * 30);
            simple_works(p, 3, WorksKind::LoggingCamp, forest, camp);
            for (kind, key, default) in [
                (WorksKind::WoodDistillery, "wood", 3.0),
                (WorksKind::FormalinWorks, "formalin", 0.03),
                (WorksKind::SyntheticPhenolWorks, "synth", 0.05),
                (WorksKind::TarPhenolWorks, "tar_phenol", 0.2),
                (WorksKind::PhenolicResinWorks, "resin", 0.01),
            ] {
                let state = ResinState {
                    phenolic: (kind == WorksKind::PhenolicResinWorks).then_some(PhenolicSetting {
                        method: chemifacta_core::resin::works::PhenolicMethod::Resol,
                        filled: arg(args, "filled", "off") == "on",
                    }),
                };
                let grams = grams_of(args, key, default);
                if grams == 0 {
                    continue;
                }
                let quote = p
                    .world
                    .quote_resin_works(3, kind, at, grams, state)
                    .unwrap();
                pay(p, kind.code(), quote.construction_silver);
                p.world
                    .build_resin_works(3, kind, at, grams, state)
                    .unwrap();
            }
            chain
                .wanted
                .push((3, HOME_REGION, item(works::PHENOLIC_RESIN), for_work));
        }
        other => panic!("unknown work {other}"),
    }
    chain
}

/// Grams a day of `key` in tonnes a day.
fn grams_of(args: &Args, key: &str, tonnes: f64) -> u64 {
    grams(args, key, tonnes, 1e6)
}

/// Sells what region `n` holds of a good at its city (a refusal for want of
/// stock is nothing to sell).
fn sell_good(p: &mut Player, n: RegionNumber, good: &str) -> u64 {
    use chemifacta_economy::Ware;
    let before = p.world.economy().funds();
    let ware = match good {
        "bleaching_powder" => Some(Ware::BleachingPowder),
        "alizarin_paste" => Some(Ware::Dye),
        "refined_copper" => Some(Ware::RefinedCopper),
        "lead_bullion" => Some(Ware::Lead),
        "aluminium" => Some(Ware::Aluminium),
        "silicon_metal" => Some(Ware::SiliconMetal),
        "lamp_oil" => Some(Ware::LampOil),
        "rubber_goods" => Some(Ware::RubberGoods),
        "phenolic_resin" => Some(Ware::PhenolicResin),
        _ => None,
    };
    if let Some(ware) = ware {
        let _ = p.world.sell_ware(n, ware);
    } else {
        match good {
            "superphosphate" | "ammonium_sulfate" => {
                let _ = p.world.sell_fertilizer_for(n, good);
            }
            "liquid_ammonia" => {
                let _ = p.world.sell_ammonia(n);
            }
            "nitric_acid" => {
                let _ = p.world.sell_nitric_acid(n);
            }
            "caustic_soda" => {
                let _ = p.world.sell_caustic(n, works::CAUSTIC_SODA);
            }
            other => panic!("no sale of {other}"),
        }
    }
    let gained = p.world.economy().funds().saturating_sub(before);
    if gained > 0 {
        *p.sold.entry(good.into()).or_default() += gained;
    }
    gained
}

/// Stops what goes on making a good the great work no longer lacks (and
/// buying its materials).
fn stop_met(p: &mut Player, work: &str, good: &str) {
    let (n, codes): (RegionNumber, &[&str]) = match (work, good) {
        ("p3_farmland", "superphosphate") => (HOME_REGION, &["superphosphate_works"]),
        ("p4_air_nitrogen", "nitric_acid") => (3, &["nitric_works"]),
        ("p3_telegraph", "refined_copper") => (HOME_REGION, &["electrolytic_refinery"]),
        ("p3_telegraph", "lead_bullion") => (3, &["lead_reverberatory_works"]),
        ("p4_electric_age", "aluminium") => (3, &["aluminium_works"]),
        ("p4_electric_age", "refined_copper") => (3, &["electrolytic_refinery"]),
        ("p4_petroleum_polymers", "lamp_oil") => (2, &["refinery"]),
        ("p4_petroleum_polymers", "rubber_goods") => (2, &["rubber_works"]),
        ("p4_petroleum_polymers", "phenolic_resin") => (3, &[]),
        _ => return,
    };
    let ids: Vec<u64> = p
        .world
        .region(n)
        .unwrap()
        .industry()
        .works()
        .values()
        .filter(|w| w.enabled && (codes.is_empty() || codes.contains(&w.kind.code())))
        .map(|w| w.id)
        .collect();
    for id in ids {
        p.world.pause_works(n, id).unwrap();
    }
    if good == "rubber_goods" {
        p.world.set_rubber_order(n, 0.0).unwrap();
    }
    if good == "superphosphate" {
        let rock: Vec<u64> = p
            .world
            .standing_shipments()
            .values()
            .filter(|s| s.cargo == works::PHOSPHATE_ROCK)
            .map(|s| s.id)
            .collect();
        for id in rock {
            p.world.remove_standing_shipment(id).unwrap();
        }
    }
    println!("  day {:4}: {good} met, its making stopped", p.day());
}

/// As `Player::stand`, but the route is chosen by the price of one tonne:
/// a heap larger than a day's road capacity (the ovens' coke) still gets its
/// standing shipment.
fn stand_one(
    p: &mut Player,
    from: RegionNumber,
    to: RegionNumber,
    source: &ShipmentSource,
    rule: &StandingRule,
) -> bool {
    let held = p
        .world
        .region(from)
        .unwrap()
        .industry()
        .shipment_micrograms(source)
        .map_or(0, |(_, ug)| ug);
    if held < 1_000_000_000 {
        return false;
    }
    let kg = (held as f64 / 1e9).min(1000.0);
    let kind = [RouteKind::Sea, RouteKind::Road]
        .into_iter()
        .filter_map(|kind| {
            let q = p.world.quote_shipment(from, to, kind, source, kg).ok()?;
            Some((q.cost_silver, kind))
        })
        .min_by_key(|&(cost, _)| cost)
        .map(|(_, kind)| kind);
    let Some(kind) = kind else {
        return false;
    };
    p.world
        .add_standing_shipment(from, to, kind, source, rule.clone())
        .unwrap();
    println!(
        "  day {:4}: standing {source:?} {from} -> {to} by {kind:?}, {rule:?}",
        p.day()
    );
    true
}

/// kg of a good delivered, on its way and held in any region.
fn made_all(p: &Player, work: &str, good: &str) -> f64 {
    let state = p.world.great_works().unwrap();
    let held: u64 = p
        .world
        .regions()
        .values()
        .map(|r| {
            r.industry()
                .city_stock(CityGood::from_code(good).unwrap(), None)
                .unwrap()
                .held_ug
        })
        .sum();
    (state.delivered_ug(work, good) + state.in_transit_ug(work, good) + held) as f64 / 1e9
}

fn line(p: &Player, work: &str, items: &[String]) -> String {
    items
        .iter()
        .map(|i| format!("{i} {:.0}", made_all(p, work, i)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why each enabled works stands or runs short today.
fn states(p: &Player) -> String {
    let mut out = Vec::new();
    for (&n, r) in p.world.regions() {
        for w in r.industry().works().values().filter(|w| w.enabled) {
            let last = w.last.as_ref().filter(|l| l.day + 1 >= p.world.day());
            let outputs = last.map(|l| {
                l.outputs_kg
                    .iter()
                    .map(|(k, v)| format!("{k} {v:.1}"))
                    .collect::<Vec<_>>()
                    .join(",")
            });
            let limit = last.and_then(|l| {
                let text = format!("{l:?}");
                text.find("limit: Some(").map(|at| {
                    let rest = &text[at + "limit: Some(".len()..];
                    rest[..rest.find(')').unwrap_or(0)].to_owned()
                })
            });
            out.push(format!(
                "{n}:{} {:?} limit {:?} [{}]",
                w.kind.code(),
                w.reason,
                limit,
                outputs.unwrap_or_default()
            ));
        }
    }
    out.join("\n    ")
}

pub(super) fn run(args: &Args) {
    let work = arg(args, "work", "p3_farmland").to_owned();
    let days = num(args, "days", 2400.0) as u64;
    let bytes = std::fs::read(arg(args, "load", "")).expect("load=<path>");
    let world = World::load_json(&bytes).unwrap();
    let mut p = Player::new(world, args);
    p.issue_every = num(args, "issue", 1.0) as u64;
    // `grant=on`: silver enough for any run, to read the chain's own rates and
    // costs apart from the money the player has (a measuring device only).
    if arg(args, "grant", "off") == "on" {
        p.world
            .economy_mut()
            .credit(LedgerCategory::Sale, 500_000_000, "PH2a measurement")
            .unwrap();
    }
    pause_phase1(&mut p, args);
    let old: Vec<u64> = p.world.standing_shipments().keys().copied().collect();
    for id in old {
        p.world.remove_standing_shipment(id).unwrap();
    }
    pause_mines(&mut p);
    p.world.select_great_work(&work).unwrap();
    p.world.set_great_work_daily(true).unwrap();
    set_amounts(&mut p.world, &work, args);
    let items: Vec<String> = p
        .world
        .great_work_data()
        .work(&work)
        .unwrap()
        .goods
        .iter()
        .map(|g| g.item.clone())
        .collect();
    println!(
        "== {work} {args:?}; funds at start {}",
        p.world.economy().funds()
    );
    let ledger_before = p.ledger_totals();
    let funds_before = p.world.economy().funds();
    let loans_before = p.world.economy().player_view().loans.len();
    let mut chain = setup(&mut p, &work, args);
    let every = num(args, "curve", 100.0) as u64;
    let (low, high) = (
        num(args, "low", 2_000_000.0) as u64,
        num(args, "high", 4_000_000.0) as u64,
    );
    let sells = arg(args, "sell", "on") == "on";
    let mut selling = false;
    let mut selling_days = 0;
    let region = p.world.great_work_data().work(&work).unwrap().region;
    let installments = num(args, "installments", 0.0);
    let mut paid = 0.0;
    let stops = arg(args, "stop", "on") == "on";
    let mut stopped: Vec<String> = Vec::new();
    let mut done = None;
    while p.day() < days {
        if stops && p.day().is_multiple_of(7) {
            let statuses = p.world.great_work_statuses().unwrap();
            let met: Vec<String> = statuses
                .iter()
                .find(|s| s.key == work)
                .unwrap()
                .goods
                .iter()
                .filter(|g| g.delivered_ug + g.in_transit_ug >= g.required_ug)
                .map(|g| g.item.clone())
                .filter(|g| !stopped.contains(g))
                .collect();
            for good in met {
                stop_met(&mut p, &work, &good);
                stopped.push(good);
            }
        }
        chain
            .wanted
            .retain(|(from, to, source, rule)| !stand_one(&mut p, *from, *to, source, rule));
        let funds = p.world.economy().funds();
        if sells && !selling && funds < low {
            selling = true;
            p.world.set_great_work_daily(false).unwrap();
        } else if selling && funds > high {
            selling = false;
            p.world.set_great_work_daily(true).unwrap();
        }
        if selling {
            selling_days += 1;
            if p.day().is_multiple_of(7) {
                for good in &items {
                    sell_good(&mut p, region, good);
                }
            }
        }
        // The lye the chlor-alkali works makes beyond what the dye takes.
        if work == "p3_dyeworks" && p.day().is_multiple_of(7) {
            sell_good(&mut p, HOME_REGION, "caustic_soda");
        }
        if installments > 0.0 {
            let statuses = p.world.great_work_statuses().unwrap();
            let goods = &statuses.iter().find(|s| s.key == work).unwrap().goods;
            let share = goods
                .iter()
                .map(|g| (g.delivered_ug as f64 / g.required_ug as f64).min(1.0))
                .sum::<f64>()
                / goods.len() as f64;
            let due = (installments * share - paid).floor();
            if due >= 10_000.0 {
                p.world
                    .economy_mut()
                    .credit(LedgerCategory::OrderReward, due as u64, "PH2a installment")
                    .unwrap();
                paid += due;
            }
        }
        // The smallest synthetic-phenol works makes several times what the
        // resin takes: it stops at `phenol_stock` kg in the warehouse.
        if work == "p4_petroleum_polymers" && p.day().is_multiple_of(7) {
            let held = p
                .world
                .region(3)
                .unwrap()
                .industry()
                .shipment_micrograms(&item(works::PHENOL))
                .map_or(0, |(_, ug)| ug);
            if held as f64 / 1e9 >= num(args, "phenol_stock", 5000.0) {
                let synth: Vec<u64> = p
                    .world
                    .region(3)
                    .unwrap()
                    .industry()
                    .works()
                    .values()
                    .filter(|w| w.enabled && w.kind.code() == "synthetic_phenol_works")
                    .map(|w| w.id)
                    .collect();
                for id in synth {
                    p.world.pause_works(3, id).unwrap();
                    println!("  day {:4}: phenol stocked, its making stopped", p.day());
                }
            }
        }
        // The refinery's naphtha is sold as it comes. With naphtha and lamp
        // oil both in store a refinery fire fails the day (PH2a finding), so
        // the run keeps the store clear of it.
        if work == "p4_petroleum_polymers" && arg(args, "naphtha", "sell") == "sell" {
            let before = p.world.economy().funds();
            let _ = p.world.sell_ware(2, chemifacta_economy::Ware::Naphtha);
            let gained = p.world.economy().funds().saturating_sub(before);
            *p.sold.entry("naphtha".into()).or_default() += gained;
        }
        p.advance();
        relocate_camps(&mut p);
        // 「陽極の泥を売る」: the slime carries the blister's gold and silver.
        if (work == "p3_telegraph" || work == "p4_electric_age") && p.day().is_multiple_of(7) {
            let before = p.world.economy().funds();
            let _ = p.world.sell_anode_slime(region, f64::MAX);
            let gained = p.world.economy().funds().saturating_sub(before);
            *p.sold.entry("anode_slime".into()).or_default() += gained;
        }
        let spent: Vec<(RegionNumber, u64)> = p
            .world
            .regions()
            .iter()
            .flat_map(|(&n, state)| {
                state
                    .industry()
                    .works()
                    .values()
                    .filter(|w| w.enabled && w.reason.is_some_and(|r| r.code() == "catalyst_spent"))
                    .map(move |w| (n, w.id))
            })
            .collect();
        for (n, id) in spent {
            if p.world.replace_ammonia_catalyst(n, id).is_ok() {
                p.built.push(format!("catalyst (day {})", p.day()));
            }
        }
        if let Some((n, id)) = chain.nitric {
            let worn = p.world.region(n).unwrap().industry().works()[&id]
                .nitric
                .as_ref()
                .is_some_and(|s| s.gauze_days_left == 0);
            if worn && p.world.replace_nitric_gauze(n, id).is_ok() {
                p.built.push(format!("gauze (day {})", p.day()));
            }
        }
        let d = p.day();
        if d.is_multiple_of(every) || d == 30 {
            println!(
                "  day {d:4}: {}; funds {}",
                line(&p, &work, &items),
                p.world.economy().funds()
            );
            if p.verbose {
                println!("    {}", states(&p));
            }
        }
        if p.world
            .great_works()
            .unwrap()
            .completed_day(&work)
            .is_some()
        {
            done = Some(p.day());
            break;
        }
    }
    p.report(&work, done);
    println!("    {}", states(&p));
    println!("made: {}", line(&p, &work, &items));
    println!("standing not made: {}", chain.wanted.len());
    for (from, to, source, rule) in &chain.wanted {
        println!("  not made: {source:?} {from} -> {to} {rule:?}");
    }
    if arg(args, "lines", "off") == "on" {
        for s in p.world.standing_shipments().values() {
            println!("  standing {s:?}");
        }
        for (n, r) in p.world.regions() {
            for item in ["charcoal", "coke", "nitric_acid", "liquid_ammonia"] {
                let ug = r
                    .industry()
                    .shipment_micrograms(&ShipmentSource::WorksItem { item: item.into() })
                    .map_or(0, |(_, ug)| ug);
                println!("  held region {n} {item} {:.0} kg", ug as f64 / 1e9);
            }
        }
    }
    println!("days selling instead of sending: {selling_days}");
    let after = p.ledger_totals();
    let spent: BTreeMap<&String, i64> = after
        .iter()
        .map(|(k, v)| (k, v - ledger_before.get(k).copied().unwrap_or(0)))
        .filter(|(_, v)| *v != 0)
        .collect();
    println!(
        "money of this run: {spent:?}; funds {funds_before} -> {}; loans open at start {loans_before}",
        p.world.economy().funds()
    );
    // Where the last 30 days' money went, by region and ledger line.
    if arg(args, "lines", "off") == "on" {
        let today = p.world.economy().player_view().day;
        let mut lines: BTreeMap<String, i64> = BTreeMap::new();
        for e in &p.world.economy().player_view().ledger {
            if e.day + 30 > today && e.summary.is_none() {
                *lines
                    .entry(format!("{:?} {:?} {}", e.region, e.category, e.description))
                    .or_default() += e.amount;
            }
        }
        for (k, v) in lines {
            println!("  30 days: {v:>9} {k}");
        }
    }
    assert!(p.world.conservation_audit().unwrap().balanced);
    for r in p.world.regions().values() {
        assert!(r.industry().works_audit().unwrap().balanced);
    }
    if let Some(path) = args.get("save")
        && done.is_some()
    {
        std::fs::write(path, p.world.save_json().unwrap()).unwrap();
        println!("saved {path}");
    }
}
