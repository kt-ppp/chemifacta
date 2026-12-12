//! FIX13 [provisional game settings, simplification]: what a field party sees
//! of nearby deposits at a sampling point — outcrops, and float carried down a
//! river. A pure function of the point, the saved deposit positions and the
//! mapped river paths (integer arithmetic only); nothing is stored and no
//! state changes. The reaches are not survey data (docs/process/FIX13.md).
use crate::{Deposit, Mineral, Position, Region, River, SurveyTarget, Terrain};

/// Straight-line reach of an outcrop, seen and marked, m [provisional].
const OUTCROP_M: u64 = 1_000;
/// Straight-line reach of a near sign, m [provisional].
const NEAR_M: u64 = 3_000;
/// Straight-line reach of a far sign, m [provisional].
const FAR_M: u64 = 8_000;
/// A sample this close to a mapped channel sees its float, m [provisional].
const FLOAT_BANK_M: u64 = 400;
/// A deposit this close to a channel sheds float into it, m [provisional].
const FLOAT_SOURCE_M: u64 = 2_500;
/// Reach of float along the channel below the deposit, m [provisional].
const FLOAT_REACH_M: u64 = 16_000;
/// The upstream bearing looks this far back along the channel, m.
const FLOAT_LOOK_BACK_M: u64 = 1_500;

/// Strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignLevel {
    Outcrop,
    Near,
    River,
    Far,
}

impl SignLevel {
    /// Stable code for the screens (no display text).
    pub fn code(self) -> &'static str {
        match self {
            Self::Outcrop => "outcrop",
            Self::Near => "near",
            Self::River => "river",
            Self::Far => "far",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProspectSign {
    pub mineral: Mineral,
    pub level: SignLevel,
    /// Eight-point bearing to follow, clockwise from north (−z): 0 = N,
    /// 2 = E (+x), 4 = S, 6 = W. For river float it points upstream.
    pub bearing: u8,
    /// Outcrop only: distance to the deposit to the nearest 100 m.
    pub distance_m: Option<u32>,
    /// Outcrop only: a point on dry ground where a sample takes this deposit.
    pub outcrop: Option<Position>,
}

fn distance_m(a: Position, b: Position) -> u64 {
    (u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)).isqrt()
}

fn bearing(from: Position, to: Position) -> u8 {
    let dx = i64::from(to.x_m) - i64::from(from.x_m);
    let dz = i64::from(to.z_m) - i64::from(from.z_m);
    let (ax, az) = (dx.unsigned_abs(), dz.unsigned_abs());
    // tan 22.5° = 0.414214
    if az * 1_000_000 <= ax * 414_214 {
        if dx < 0 { 6 } else { 2 }
    } else if ax * 1_000_000 <= az * 414_214 {
        if dz > 0 { 4 } else { 0 }
    } else {
        match (dx > 0, dz > 0) {
            (true, false) => 1,
            (true, true) => 3,
            (false, true) => 5,
            (false, false) => 7,
        }
    }
}

/// Index of the path point nearest to `at` and its distance (first on ties).
fn nearest(terrain: &Terrain, river: &River, at: Position) -> Option<(usize, u64)> {
    river
        .path
        .iter()
        .enumerate()
        .filter_map(|(i, &cell)| Some((i, distance_m(terrain.position(cell)?, at))))
        .min_by_key(|&(i, d)| (d, i))
}

/// The point upstream to walk towards when float of `deposit` reaches `at`.
fn float_upstream(
    terrain: &Terrain,
    rivers: &[River],
    deposit: &Deposit,
    at: Position,
) -> Option<Position> {
    let deposit_height = terrain.elevation_mm(terrain.cell_at(deposit.position)?)?;
    let mut best: Option<(u64, Position)> = None;
    for river in rivers {
        let (Some((from, off_source)), Some((here, off_bank))) = (
            nearest(terrain, river, deposit.position),
            nearest(terrain, river, at),
        ) else {
            continue;
        };
        // Paths run from the source down to the sink: float moves to higher
        // indices, and only from ground at or above the channel.
        if off_source > FLOAT_SOURCE_M
            || off_bank > FLOAT_BANK_M
            || here <= from
            || terrain.elevation_mm(river.path[from])? > deposit_height
        {
            continue;
        }
        let mut along = off_source;
        let mut back = 0;
        let mut upstream = None;
        for i in (from..here).rev() {
            let step = distance_m(
                terrain.position(river.path[i])?,
                terrain.position(river.path[i + 1])?,
            );
            along += step;
            if back < FLOAT_LOOK_BACK_M {
                back += step;
                upstream = terrain.position(river.path[i]);
            }
        }
        let Some(upstream) = upstream else { continue };
        if along <= FLOAT_REACH_M && best.is_none_or(|(d, _)| along < d) {
            best = Some((along, upstream));
        }
    }
    best.map(|(_, p)| p)
}

impl Region {
    /// The deposit's centre, or a nearby point of its surface footprint that
    /// is neither lake nor channel; `None` if no sample would take it.
    fn outcrop_point(&self, deposit: &Deposit) -> Option<Position> {
        const OFFSETS: [(i64, i64); 9] = [
            (0, 0),
            (0, -90),
            (90, 0),
            (0, 90),
            (-90, 0),
            (64, -64),
            (64, 64),
            (-64, 64),
            (-64, -64),
        ];
        OFFSETS.iter().find_map(|&(dx, dz)| {
            let position = Position {
                x_m: u32::try_from(i64::from(deposit.position.x_m) + dx).ok()?,
                z_m: u32::try_from(i64::from(deposit.position.z_m) + dz).ok()?,
            };
            (self.surface_target(position).ok()? == SurveyTarget::Deposit(deposit.id))
                .then_some(position)
        })
    }

    /// Signs of the region's deposits seen from a sampling point, strongest
    /// first (then nearest). The deposit sampled at the point itself is left
    /// out: its mineral is in the report already. A worked deposit keeps its
    /// signs (outcrops and float remain) [simplification].
    pub fn prospect_signs(&self, at: Position) -> Vec<ProspectSign> {
        let truth = self.truth();
        let terrain = truth.terrain();
        if terrain.cell_at(at).is_none() {
            return Vec::new();
        }
        let sampled = self.surface_target(at).ok();
        let mut found = Vec::new();
        for deposit in truth.deposits() {
            if deposit.initial_stock.components().is_empty()
                || sampled == Some(SurveyTarget::Deposit(deposit.id))
            {
                continue;
            }
            let distance = distance_m(at, deposit.position);
            let straight = bearing(at, deposit.position);
            let (level, bearing) = if distance <= OUTCROP_M {
                (SignLevel::Outcrop, straight)
            } else if distance <= NEAR_M {
                (SignLevel::Near, straight)
            } else if let Some(upstream) = float_upstream(terrain, truth.rivers(), deposit, at) {
                (SignLevel::River, bearing(at, upstream))
            } else if distance <= FAR_M {
                (SignLevel::Far, straight)
            } else {
                continue;
            };
            let outcrop = level == SignLevel::Outcrop;
            found.push((
                (level, distance, deposit.id),
                ProspectSign {
                    mineral: deposit.mineral,
                    level,
                    bearing,
                    distance_m: outcrop.then(|| ((distance + 50) / 100 * 100).max(100) as u32),
                    outcrop: outcrop.then(|| self.outcrop_point(deposit)).flatten(),
                },
            ));
        }
        found.sort_by_key(|(key, _)| *key);
        found.into_iter().map(|(_, sign)| sign).collect()
    }
}
