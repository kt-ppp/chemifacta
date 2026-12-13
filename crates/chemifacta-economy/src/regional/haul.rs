//! MET1d-3 (docs/design/met1d-iron-industry.md decision 1, read as the
//! coordinator's answer Q1 B; docs/process/MET1d-3.md): hauling inside a
//! region. The warehouse keeps the works' items and the lots moved from the
//! mines' yards by the place where they lie: a works' products at the works,
//! a yard's lots at the mine, lots received from other regions at the city
//! (the warehouse's own point). A works takes its materials from the places
//! of the cheapest haul first and pays the cart-road freight from each place
//! to itself; selling at the city market and sending to another region pay
//! the freight from each place to the city. The days on the road are not
//! counted [simplification]: the warehouse moves once a day.
//!
//! The road: the region's public map with the lines the player built, less
//! the links closed today (the network a factory routes over), with each
//! point hung off the public grid by cart roads to its two nearest grid
//! points, as a surveyed resource point is joined (`PublicScenario::
//! hang_points`), at the existing road coefficients and grade factor
//! [provisional]. Every item goes as a bulk solid (the M11 bulk-solid rules
//! of the existing cargo `coal`: load factor 1, no residue) [simplification].
use super::{NodeId, Position, RegionalIndustry, Result, error};
use chemifacta_industry::public::PublicScenario;
use chemifacta_logistics::{Catalog, FreightRequest, Grams, LogisticsError, Network, RouteMetric};
use chemifacta_world::Region;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The M11 cargo the hauled items are routed as (a bulk solid).
pub const HAUL_CARGO: &str = "coal";

/// Mass of a warehouse item lying at one place: `position` None is the
/// warehouse's own point (the city).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldAt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    pub kg: f64,
}

/// A point as a map key (metres east, south).
type PointKey = (u32, u32);

fn key(p: Position) -> PointKey {
    (p.x_m, p.z_m)
}

/// The road of one day (or one quote): the network with the points hung,
/// and the freight per kg between points, memoized.
pub struct Haul {
    network: Network,
    catalog: Catalog,
    nodes: BTreeMap<PointKey, Option<NodeId>>,
    memo: BTreeMap<(PointKey, PointKey), Option<f64>>,
    /// The warehouse's point (the city).
    pub city: Position,
}

impl Haul {
    /// Where `place` lies (None: the city).
    pub fn at(&self, place: Option<Position>) -> Position {
        place.unwrap_or(self.city)
    }
    fn hang(&mut self, region: &Region, points: &[Position]) -> Result<()> {
        let missing: Vec<Position> = points
            .iter()
            .copied()
            .filter(|p| !self.nodes.contains_key(&key(*p)))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let (network, nodes) =
            PublicScenario::hang_points(region, &self.catalog, &self.network, &missing)
                .map_err(error)?;
        self.network = network;
        for (p, n) in missing.into_iter().zip(nodes) {
            self.nodes.insert(key(p), n);
        }
        Ok(())
    }
    /// Silver per kg hauled from `from` to `to` by cart road (None: no
    /// road between them today).
    pub fn per_kg(&mut self, region: &Region, from: Position, to: Position) -> Result<Option<f64>> {
        if from == to {
            return Ok(Some(0.0));
        }
        let k = (key(from), key(to));
        if let Some(v) = self.memo.get(&k) {
            return Ok(*v);
        }
        self.hang(region, &[from, to])?;
        let value = match (self.nodes[&k.0], self.nodes[&k.1]) {
            (Some(a), Some(b)) if a == b => Some(0.0),
            (Some(a), Some(b)) => {
                let request = FreightRequest {
                    from: a,
                    to: b,
                    cargo: HAUL_CARGO.into(),
                    amount: Grams(1_000_000),
                    metric: RouteMetric::Cost,
                };
                match self.network.route(&self.catalog, &request) {
                    // µcredits for one tonne -> silver per kg.
                    Ok(q) => Some(q.cost_microcredits as f64 / 1e9),
                    Err(LogisticsError::NoRoute) => None,
                    Err(e) => return Err(e.into()),
                }
            }
            _ => None,
        };
        self.memo.insert(k, value);
        Ok(value)
    }
    /// PH1b: the seconds on the road from `from` to `to` by the cheapest cart
    /// road (None: no road between them today).
    pub fn seconds(
        &mut self,
        region: &Region,
        from: Position,
        to: Position,
    ) -> Result<Option<u64>> {
        if from == to {
            return Ok(Some(0));
        }
        self.hang(region, &[from, to])?;
        Ok(match (self.nodes[&key(from)], self.nodes[&key(to)]) {
            (Some(a), Some(b)) if a == b => Some(0),
            (Some(a), Some(b)) => {
                let request = FreightRequest {
                    from: a,
                    to: b,
                    cargo: HAUL_CARGO.into(),
                    amount: Grams(1_000_000),
                    metric: RouteMetric::Cost,
                };
                match self.network.route(&self.catalog, &request) {
                    Ok(q) => Some(q.duration_seconds),
                    Err(LogisticsError::NoRoute) => None,
                    Err(e) => return Err(e.into()),
                }
            }
            _ => None,
        })
    }
}

impl Haul {
    /// MET1d-3 (decision 3): from `from`, the silver per kg and the road km
    /// to each of `to` (None: no road), by one search over the road.
    pub fn rates_from(
        &mut self,
        region: &Region,
        from: Position,
        to: &[Position],
    ) -> Result<Vec<Option<(f64, f64)>>> {
        let mut all = vec![from];
        all.extend_from_slice(to);
        self.hang(region, &all)?;
        let Some(start) = self.nodes[&key(from)] else {
            return Ok(vec![None; to.len()]);
        };
        let costs = self
            .network
            .costs_from(&self.catalog, start, HAUL_CARGO, Grams(1_000_000))?;
        Ok(to
            .iter()
            .map(|p| {
                let node = self.nodes[&key(*p)]?;
                let (micro, mm) = costs.get(&node)?;
                Some((*micro as f64 / 1e9, *mm as f64 / 1e6))
            })
            .collect())
    }
}

impl RegionalIndustry {
    /// The warehouse's point (the city).
    pub fn warehouse_position(&self, region: &Region) -> Result<Position> {
        let node = self.warehouse_node(region)?;
        let topology = self.public_topology(region)?;
        topology
            .network
            .nodes()
            .get(&node)
            .map(|n| n.position)
            .ok_or_else(|| error("warehouse position"))
    }
    /// MET1d-3: the woods and coals this region's kilns and ovens have
    /// carbonized (`wood:<sample>`, `coal:<pilot sample>`).
    pub fn carbonized(&self) -> &std::collections::BTreeSet<String> {
        &self.carbonized
    }
    /// MET1d-3 (decision 3): the factory candidate points of today's map
    /// (the sites every location comparison offers).
    pub fn site_candidates(&self, region: &Region) -> Result<Vec<(NodeId, Position)>> {
        self.check_region(region)?;
        let topology = self.planning_topology(region)?;
        Ok(topology
            .candidates
            .iter()
            .filter_map(|id| topology.network.nodes().get(id).map(|n| (*id, n.position)))
            .collect())
    }
    /// MET1d-3: the road of today (see the module notes).
    pub fn haul(&self, region: &Region) -> Result<Haul> {
        let topology = self.planning_topology(region)?;
        let city = self.warehouse_position(region)?;
        let mut haul = Haul {
            network: topology.network,
            catalog: topology.catalog,
            nodes: BTreeMap::new(),
            memo: BTreeMap::new(),
            city,
        };
        haul.hang(region, &[city])?;
        Ok(haul)
    }
}

/// Order `places` by the freight to `to` (cheapest first, then the city,
/// then by position), leaving out the places without a road; with each
/// place's silver per kg.
pub(super) fn by_freight(
    haul: &mut Haul,
    region: &Region,
    places: &[HeldAt],
    to: Position,
) -> Result<Vec<(HeldAt, f64)>> {
    let mut out = Vec::new();
    for p in places {
        if let Some(rate) = haul.per_kg(region, haul.at(p.position), to)? {
            out.push((*p, rate));
        }
    }
    out.sort_by(|a, b| {
        a.1.total_cmp(&b.1).then_with(|| {
            let ka = a.0.position.map(key);
            let kb = b.0.position.map(key);
            ka.cmp(&kb)
        })
    });
    Ok(out)
}

/// `places` with `kg` taken from the given parts (each part's place loses
/// its kg); places left with (nearly) nothing are dropped.
pub(super) fn without_parts(places: &[HeldAt], parts: &[(Option<Position>, f64)]) -> Vec<HeldAt> {
    let mut out: Vec<HeldAt> = places.to_vec();
    for (place, kg) in parts {
        if let Some(p) = out.iter_mut().find(|p| p.position == *place) {
            p.kg -= kg;
        }
    }
    out.retain(|p| p.kg > 1e-12);
    out
}

/// `places` with `kg` added at `place`.
pub(super) fn with_part(places: &[HeldAt], place: Option<Position>, kg: f64) -> Vec<HeldAt> {
    let mut out: Vec<HeldAt> = places.to_vec();
    match out.iter_mut().find(|p| p.position == place) {
        Some(p) => p.kg += kg,
        None => out.push(HeldAt {
            position: place,
            kg,
        }),
    }
    out.retain(|p| p.kg > 1e-12);
    out.sort_by_key(|p| p.position.map(key));
    out
}

/// `places` scaled so that they hold `total` kg (the lot's own mass; the
/// places follow it through the f64 splits). Empty when `total` is 0.
pub(super) fn normalized(places: &[HeldAt], total: f64) -> Vec<HeldAt> {
    let sum: f64 = places.iter().map(|p| p.kg).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    if sum <= 0.0 {
        return vec![HeldAt {
            position: None,
            kg: total,
        }];
    }
    places
        .iter()
        .map(|p| HeldAt {
            position: p.position,
            kg: p.kg * total / sum,
        })
        .collect()
}
