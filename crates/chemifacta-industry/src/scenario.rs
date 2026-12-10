//! OMNISCIENT TEST/DEMO FIXTURES ONLY: reads hidden M10 truth for resource
//! anchors, roads and positions. Never expose this topology or metadata to an
//! uninformed player. Production Evaluator accepts an independently supplied
//! known/public network and candidate list and never reads RegionTruth.
use crate::{IndustryError, Material, Origin, Terminal, require};
use chemifacta_logistics::{
    CargoDefinition, CargoState, Catalog, LinkId, LinkPlan, Network, Node, NodeId, TransportMode,
};
use chemifacta_world::{
    Cell, Estimate, Measurement, Mineral, PlayerKnowledge, Position, Property, Region, Substance,
    SurveyArea, SurveyId, SurveyMethod, SurveyReport, SurveyTarget,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone)]
pub struct DemoScenario {
    pub network: Network,
    pub catalog: Catalog,
    pub terminals: Vec<Terminal>,
    pub candidates: Vec<NodeId>,
    pub resource_positions: BTreeMap<String, Position>,
}
fn distance2(a: Position, b: Position) -> u64 {
    u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)
}

/// Grid road corridors retain every intervening M10 terrain sample. Candidate
/// stride controls runtime and resolution. No geography-dependent price changes.
pub fn omniscient_demo_scenario(
    region: &Region,
    stride_cells: u32,
) -> Result<DemoScenario, IndustryError> {
    omniscient_demo_scenario_with_options(region, stride_cells, true)
}

/// `onsite_disposal`: identical local disposal at every candidate; otherwise
/// use the city as a deliberately centralized waste-handling sensitivity case.
pub fn omniscient_demo_scenario_with_options(
    region: &Region,
    stride_cells: u32,
    onsite_disposal: bool,
) -> Result<DemoScenario, IndustryError> {
    require(
        stride_cells > 0 && stride_cells < region.truth().terrain().side(),
        "sampling stride",
    )?;
    let world = region.truth();
    let terrain = world.terrain();
    let mut catalog = Catalog::bundled()?;
    for (id, state, corrosive) in [
        (
            "recovered_hydrochloric_acid",
            CargoState::CorrosiveLiquid,
            true,
        ),
        ("soda_residue", CargoState::BulkSolid, false),
        ("soda_effluent", CargoState::CorrosiveLiquid, true),
    ] {
        catalog.cargo.push(CargoDefinition {
            id: id.into(),
            state,
            corrosive,
            temperature_mk: 298150,
            pressure_pa: 101325,
        });
    }
    let level = world
        .lakes()
        .iter()
        .map(|l| {
            terrain
                .lake_geometry(l.stock.water)
                .map(|g| g.surface_elevation_mm)
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .max()
        .unwrap_or(0);
    let dry = |c| terrain.elevation_mm(c).is_some_and(|h| h >= level);
    let id = |c: Cell| NodeId(c.z * terrain.side() + c.x);
    let mut network = Network::default();
    let mut cells = BTreeMap::new();
    for z in (0..terrain.side()).step_by(stride_cells as usize) {
        for x in (0..terrain.side()).step_by(stride_cells as usize) {
            let cell = Cell { x, z };
            if dry(cell) {
                cells.insert(id(cell), cell);
            }
        }
    }
    let grid = cells.clone();
    let mut positions = BTreeMap::new();
    let mut terminals = Vec::new();
    for deposit in world.deposits() {
        let cell = terrain
            .cell_at(deposit.position)
            .ok_or_else(|| IndustryError::Invalid("deposit cell".into()))?;
        cells.insert(id(cell), cell);
        let materials: &[Material] = match deposit.mineral {
            Mineral::Limestone => {
                positions.insert("limestone".into(), deposit.position);
                &[Material::Limestone]
            }
            Mineral::Coal => {
                positions.insert("coal".into(), deposit.position);
                &[Material::FuelCarbon, Material::ReducingCarbon]
            }
            Mineral::NativeSulfur => {
                positions.insert("sulfur".into(), deposit.position);
                &[Material::Sulfur]
            }
            // No current process uses iron ore or pyrite (pyrite roasting to
            // SO2 for sulfuric acid is not modelled; docs/planet/W1.md).
            Mineral::Hematite | Mineral::Pyrite => &[],
            // W1.2 minerals are not raw materials of any current process
            // (docs/planet/W1_2.md).
            Mineral::Pumice
            | Mineral::Clay
            | Mineral::RiverSand
            | Mineral::Nitratine
            | Mineral::Borax
            | Mineral::Atacamite
            | Mineral::Galena
            | Mineral::Chalcopyrite
            | Mineral::Uraninite
            | Mineral::Monazite
            | Mineral::Pyrolusite
            | Mineral::Millerite
            | Mineral::Bauxite
            | Mineral::Sphalerite
            | Mineral::Cassiterite
            | Mineral::CassiteriteSand
            | Mineral::Cinnabar
            | Mineral::Acanthite
            | Mineral::Pegmatite => &[],
        };
        for &material in materials {
            terminals.push(Terminal {
                material,
                node: id(cell),
                origin: Origin::Deposit(deposit.id),
            });
        }
    }
    let lake = world
        .lakes()
        .first()
        .ok_or_else(|| IndustryError::Invalid("scenario needs a lake".into()))?;
    require(lake.stock.water.0 > 0, "scenario needs a wet lake")?;
    let lake_position = terrain.position(lake.minimum).expect("lake grid position");
    positions.insert("lake".into(), lake_position);
    let shore = terrain
        .cells()
        .filter(|&c| dry(c))
        .min_by_key(|&c| {
            (
                distance2(terrain.position(c).expect("grid position"), lake_position),
                c,
            )
        })
        .ok_or_else(|| IndustryError::Invalid("no shoreline".into()))?;
    cells.insert(id(shore), shore);
    terminals.push(Terminal {
        material: Material::Salt,
        node: id(shore),
        origin: Origin::Lake(lake.id),
    });
    // Standard purified process brine is delivered from a lake intake, not
    // conjured at the factory. Shore saltworks are outside the process boundary.
    terminals.push(Terminal {
        material: Material::Brine,
        node: id(lake.minimum),
        origin: Origin::Lake(lake.id),
    });
    let mut cities = Vec::new();
    for city in world.cities() {
        let cell = terrain
            .cell_at(city.position)
            .ok_or_else(|| IndustryError::Invalid("city cell".into()))?;
        cells.insert(id(cell), cell);
        cities.push(cell);
        positions.insert(format!("city-{}", city.id), city.position);
        for material in [
            Material::Product,
            Material::Ammonia,
            Material::SulfuricAcid,
            Material::CarbonDioxide,
            Material::RecoveredAcid,
        ] {
            terminals.push(Terminal {
                material,
                node: id(cell),
                origin: Origin::Public,
            });
        }
    }
    require(!cities.is_empty(), "scenario needs a city")?;
    if !onsite_disposal {
        for &cell in &cities {
            for material in [Material::SolidWaste, Material::LiquidWaste] {
                terminals.push(Terminal {
                    material,
                    node: id(cell),
                    origin: Origin::Public,
                });
            }
        }
    }
    // Mapped river intake stations near each sampled corridor junction. Water
    // still travels a real route; there is no universally free on-site water.
    let river_cells: BTreeSet<_> = world
        .rivers()
        .iter()
        .flat_map(|r| r.path.iter().copied())
        .filter(|&c| dry(c))
        .collect();
    let mut intakes = BTreeSet::new();
    for &cell in grid.values() {
        if let Some(&intake) = river_cells.iter().min_by_key(|&&c| {
            (
                distance2(
                    terrain.position(c).unwrap(),
                    terrain.position(cell).unwrap(),
                ),
                c,
            )
        }) {
            intakes.insert(intake);
        }
    }
    for cell in intakes {
        cells.insert(id(cell), cell);
        terminals.push(Terminal {
            material: Material::Water,
            node: id(cell),
            origin: Origin::Public,
        });
    }
    for (&node, &cell) in &cells {
        network.add_node(Node {
            id: node,
            position: terrain.position(cell).unwrap(),
        })?;
    }
    let mut next = 0;
    let mut pairs = BTreeSet::new();
    for &cell in grid.values() {
        for other in [
            Cell {
                x: cell.x + stride_cells,
                z: cell.z,
            },
            Cell {
                x: cell.x,
                z: cell.z + stride_cells,
            },
        ] {
            if grid.contains_key(&id(other)) && other.x < terrain.side() && other.z < terrain.side()
            {
                pairs.insert((cell, other));
            }
        }
    }
    for (&node, &cell) in &cells {
        if grid.contains_key(&node) {
            continue;
        }
        // Two independent connectors avoid a single long spur fixing the winner.
        let mut nearest: Vec<_> = grid.values().copied().collect();
        nearest.sort_by_key(|&c| {
            (
                distance2(
                    terrain.position(c).unwrap(),
                    terrain.position(cell).unwrap(),
                ),
                c,
            )
        });
        for other in nearest.into_iter().take(2) {
            pairs.insert((cell.min(other), cell.max(other)));
        }
    }
    for (a, b) in pairs {
        if let Some(path) = land_path(terrain.side(), a, b, dry) {
            match network.add_link(
                world,
                &catalog,
                LinkPlan {
                    id: LinkId(next),
                    a: id(a),
                    b: id(b),
                    mode: TransportMode::Road,
                    path,
                },
            ) {
                Ok(()) => next += 1,
                Err(chemifacta_logistics::LogisticsError::Invalid(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    network.add_node(Node {
        id: id(lake.minimum),
        position: lake_position,
    })?;
    let mut pipe = vec![lake.minimum];
    let mut cursor = lake.minimum;
    while cursor.x != shore.x {
        cursor.x = if cursor.x < shore.x {
            cursor.x + 1
        } else {
            cursor.x - 1
        };
        pipe.push(cursor);
    }
    while cursor.z != shore.z {
        cursor.z = if cursor.z < shore.z {
            cursor.z + 1
        } else {
            cursor.z - 1
        };
        pipe.push(cursor);
    }
    network.add_link(
        world,
        &catalog,
        LinkPlan {
            id: LinkId(next),
            a: id(lake.minimum),
            b: id(shore),
            mode: TransportMode::Pipeline,
            path: pipe,
        },
    )?;
    let mut candidates: BTreeSet<_> = grid.keys().copied().collect();
    // Known resource terminals and public city/shore are also buildable samples.
    candidates.extend(
        terminals
            .iter()
            .filter(|t| t.material != Material::Brine && t.material != Material::Water)
            .map(|t| t.node),
    );
    if onsite_disposal {
        for &node in &candidates {
            for material in [Material::SolidWaste, Material::LiquidWaste] {
                terminals.push(Terminal {
                    material,
                    node,
                    origin: Origin::Public,
                });
            }
        }
    }
    Ok(DemoScenario {
        network,
        catalog,
        terminals,
        candidates: candidates.into_iter().collect(),
        resource_positions: positions,
    })
}

fn land_path(side: u32, from: Cell, to: Cell, dry: impl Fn(Cell) -> bool) -> Option<Vec<Cell>> {
    let mut previous = BTreeMap::from([(from, from)]);
    let mut queue = VecDeque::from([from]);
    while let Some(c) = queue.pop_front() {
        if c == to {
            break;
        }
        for (dx, dz) in [(-1, 0), (0, -1), (0, 1), (1, 0)] {
            let (x, z) = (i64::from(c.x) + dx, i64::from(c.z) + dz);
            if x < 0 || z < 0 || x >= i64::from(side) || z >= i64::from(side) {
                continue;
            }
            let next = Cell {
                x: x as u32,
                z: z as u32,
            };
            if dry(next) && !previous.contains_key(&next) {
                previous.insert(next, c);
                queue.push_back(next);
            }
        }
    }
    if !previous.contains_key(&to) {
        return None;
    }
    let mut path = vec![to];
    while *path.last().unwrap() != from {
        path.push(previous[path.last().unwrap()]);
    }
    path.reverse();
    Some(path)
}

/// Explicit omniscient test/demo fixture. Never invoked by the evaluator and
/// never applied to the real player. Production knowledge comes from surveys.
pub fn fully_surveyed_knowledge(region: &Region) -> Result<PlayerKnowledge, IndustryError> {
    let mut knowledge = PlayerKnowledge::default();
    let mut reports = Vec::new();
    for d in region.truth().deposits() {
        reports.push((
            SurveyTarget::Deposit(d.id),
            d.position,
            vec![Measurement {
                property: Property::MassFractionPpm(d.mineral.principal_component()),
                estimate: Estimate {
                    value: u64::from(d.grade_ppm()?),
                    absolute_uncertainty: u64::from(d.model_uncertainty_ppm),
                },
            }],
        ));
    }
    for lake in region.truth().lakes() {
        reports.push((
            SurveyTarget::Lake(lake.id),
            region.truth().terrain().position(lake.minimum).unwrap(),
            vec![
                Measurement {
                    property: Property::MassFractionPpm(Substance::NaCl),
                    estimate: Estimate {
                        value: (u128::from(lake.stock.salts.amount(Substance::NaCl).0) * 1_000_000
                            / u128::from(lake.stock.total_mass()?.0.max(1)))
                            as u64,
                        absolute_uncertainty: 1_000,
                    },
                },
                Measurement {
                    property: Property::BulkSaltMgPerWaterLiter,
                    estimate: Estimate {
                        value: u64::try_from(
                            u128::from(lake.stock.salts.total()?.0) * 1000
                                / u128::from(lake.stock.water.0.max(1)),
                        )
                        .map_err(|_| IndustryError::Invalid("demo salinity overflow".into()))?,
                        absolute_uncertainty: 100,
                    },
                },
            ],
        ));
    }
    for (i, (target, center, measurements)) in reports.into_iter().enumerate() {
        knowledge.apply(SurveyReport {
            surface: None,
            id: SurveyId(i as u64 + 1),
            target,
            area: SurveyArea {
                center,
                radius_m: 0,
            },
            day: region.truth().day(),
            method: SurveyMethod::FieldMeasurement,
            measurements,
        })?;
    }
    Ok(knowledge)
}
