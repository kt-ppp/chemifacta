//! Version 2 is a lossless packed JSON archive, not a simulation approximation.
//! IDs in tuple rows reference dictionaries; grid runs are bounded arithmetic
//! progressions. Micrograms remain canonical decimal strings, and all f64s use
//! their 16-digit hexadecimal IEEE-754 bits (including negative zero).
use crate::*;
use serde::{Deserialize, Serialize};

const MAX_SAVE: usize = 64 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySave {
    version: u32,
    state: Environment,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackedSave {
    version: u32,
    state: PackedState,
}

type NodeRow = (u32, i64, i64, Option<u32>, u32, u32, u32);
type LandRow = (u32, i64, i64, u32);
type SurfaceRow = (i64, i64, u64, bool, u8, u32);
type PlumeRow = (u64, i64, i64, u32, String);
type GridRun = (u32, Option<u32>, i64);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackedState {
    day: u64,
    chemicals: Vec<Chemical>,
    stocks: Vec<Vec<(u32, Micrograms)>>,
    kinds: Vec<WaterKind>,
    nodes: Vec<NodeRow>,
    land: Vec<LandRow>,
    surfaces: Vec<SurfaceRow>,
    intakes: Vec<(u32, u32)>,
    air_bits: [String; 11],
    initial: u32,
    ledger: [u32; 5],
    last_plumes: Vec<PlumeRow>,
    world_grid: Option<PackedGrid>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackedGrid {
    side: u32,
    spacing_m: u32,
    water: Vec<GridRun>,
    land: Vec<GridRun>,
}

#[derive(Default)]
struct Dictionary {
    chemicals: BTreeMap<Chemical, u32>,
    stocks: BTreeMap<Stock, u32>,
    rows: Vec<Vec<(u32, Micrograms)>>,
}
impl Dictionary {
    fn stock(&mut self, stock: &Stock) -> Result<u32> {
        if let Some(id) = self.stocks.get(stock) {
            return Ok(*id);
        }
        let id = u32::try_from(self.rows.len()).map_err(|_| Error::Overflow)?;
        let mut row = Vec::with_capacity(stock.iter().len());
        for (chemical, mass) in stock.iter() {
            let next = u32::try_from(self.chemicals.len()).map_err(|_| Error::Overflow)?;
            let index = *self.chemicals.entry(chemical.clone()).or_insert(next);
            row.push((index, *mass));
        }
        self.stocks.insert(stock.clone(), id);
        self.rows.push(row);
        Ok(id)
    }
    fn finish(self) -> (Vec<Chemical>, Vec<Vec<(u32, Micrograms)>>) {
        let mut chemicals: Vec<_> = self.chemicals.into_iter().collect();
        chemicals.sort_by_key(|(_, id)| *id);
        (chemicals.into_iter().map(|(c, _)| c).collect(), self.rows)
    }
}

fn bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}
fn float(text: &str) -> Result<f64> {
    let value = u64::from_str_radix(text, 16).map_err(|e| Error::Invalid(e.to_string()))?;
    ensure(format!("{value:016x}") == text, "noncanonical float bits")?;
    Ok(f64::from_bits(value))
}
fn at<T>(dictionary: &[T], id: u32) -> Result<&T> {
    dictionary
        .get(id as usize)
        .ok_or_else(|| Error::Invalid("missing packed dictionary entry".into()))
}

impl Environment {
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec(&PackedSave {
            version: 2,
            state: PackedState::pack(self)?,
        })
        .map_err(|e| Error::Invalid(e.to_string()))?;
        ensure(bytes.len() <= MAX_SAVE, "save too large")?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self> {
        ensure(bytes.len() <= MAX_SAVE, "save too large")?;
        #[derive(Deserialize)]
        struct Header {
            version: u32,
        }
        let header: Header =
            serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        let mut state = match header.version {
            1 => {
                let save: LegacySave =
                    serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
                ensure(save.version == 1, "legacy save version")?;
                save.state
            }
            2 => {
                let save: PackedSave =
                    serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
                ensure(save.version == 2, "packed save version")?;
                save.state.unpack()?
            }
            _ => return Err(Error::SaveVersion),
        };
        state.rebuild()?;
        state.validate()?;
        Ok(state)
    }
}

impl PackedState {
    fn pack(env: &Environment) -> Result<Self> {
        let mut dictionary = Dictionary::default();
        let mut kinds = Vec::new();
        let mut nodes = Vec::with_capacity(env.nodes.len());
        for n in env.nodes.values() {
            let kind = if let Some(id) = kinds.iter().position(|k| *k == n.kind) {
                id
            } else {
                kinds.push(n.kind.clone());
                kinds.len() - 1
            };
            nodes.push((
                n.id,
                n.position.x_m,
                n.position.z_m,
                n.downstream,
                u32::try_from(kind).map_err(|_| Error::Overflow)?,
                dictionary.stock(&n.stock)?,
                dictionary.stock(&n.annual_input)?,
            ));
        }
        let mut land = Vec::with_capacity(env.land.len());
        for cell in env.land.values() {
            land.push((
                cell.id,
                cell.position.x_m,
                cell.position.z_m,
                dictionary.stock(&cell.stock)?,
            ));
        }
        let surfaces = env
            .surfaces
            .iter()
            .map(|s| {
                let (tag, id) = match s.target {
                    SurfaceTarget::Water(id) => (0, id),
                    SurfaceTarget::Land(id) => (1, id),
                };
                (s.position.x_m, s.position.z_m, s.area_m2, s.wet, tag, id)
            })
            .collect();
        let intakes = env
            .intakes
            .iter()
            .map(|i| (i.city_id, i.water_node))
            .collect();
        let a = &env.air;
        let air_bits = [
            a.wind_x_m_s,
            a.wind_z_m_s,
            a.minimum_distance_m,
            a.maximum_distance_m,
            a.sigma_y_intercept_m,
            a.sigma_y_slope,
            a.sigma_z_intercept_m,
            a.sigma_z_slope,
            a.hcl_dry_removal_s,
            a.so2_dry_removal_s,
            a.wet_removal_per_mm_day_s,
        ]
        .map(bits);
        let initial = dictionary.stock(&env.initial)?;
        let l = &env.ledger;
        let ledger = [
            dictionary.stock(&l.emissions)?,
            dictionary.stock(&l.natural_inputs)?,
            dictionary.stock(&l.water_exports)?,
            dictionary.stock(&l.evaporated)?,
            dictionary.stock(&l.air_exports)?,
        ];
        let mut last_plumes = Vec::with_capacity(env.last_plumes.len());
        for p in &env.last_plumes {
            last_plumes.push((
                p.facility_id,
                p.source.x_m,
                p.source.z_m,
                dictionary.stock(&p.emitted)?,
                bits(p.rain_mm_day),
            ));
        }
        let world_grid = env.world_grid.as_ref().map(|g| PackedGrid {
            side: g.side,
            spacing_m: g.spacing_m,
            water: pack_runs(g.water_nodes.iter().copied().map(Some)),
            land: pack_runs(g.land_cells.iter().copied()),
        });
        let (chemicals, stocks) = dictionary.finish();
        Ok(Self {
            day: env.day,
            chemicals,
            stocks,
            kinds,
            nodes,
            land,
            surfaces,
            intakes,
            air_bits,
            initial,
            ledger,
            last_plumes,
            world_grid,
        })
    }
    fn unpack(self) -> Result<Environment> {
        let mut seen = BTreeSet::new();
        for c in &self.chemicals {
            ensure(seen.insert(c), "duplicate packed chemical")?;
        }
        let mut stocks = Vec::with_capacity(self.stocks.len());
        #[allow(clippy::mutable_key_type)] // Stock caches are excluded from Ord.
        let mut seen_stocks = BTreeSet::new();
        for row in self.stocks {
            let mut materials = Vec::with_capacity(row.len());
            for (id, mass) in row {
                materials.push(Material {
                    chemical: at(&self.chemicals, id)?.clone(),
                    mass,
                });
            }
            let stock = Stock::try_from(materials).map_err(Error::Invalid)?;
            ensure(seen_stocks.insert(stock.clone()), "duplicate packed stock")?;
            stocks.push(stock);
        }
        let mut nodes = BTreeMap::new();
        for (id, x_m, z_m, downstream, kind, stock, annual) in self.nodes {
            let node = WaterNode {
                id,
                position: Point { x_m, z_m },
                downstream,
                kind: at(&self.kinds, kind)?.clone(),
                stock: at(&stocks, stock)?.clone(),
                annual_input: at(&stocks, annual)?.clone(),
            };
            ensure(
                nodes.insert(id, node).is_none(),
                "duplicate packed water node",
            )?;
        }
        let mut land = BTreeMap::new();
        for (id, x_m, z_m, stock) in self.land {
            let cell = LandCell {
                id,
                position: Point { x_m, z_m },
                stock: at(&stocks, stock)?.clone(),
            };
            ensure(
                land.insert(id, cell).is_none(),
                "duplicate packed land cell",
            )?;
        }
        let mut surfaces = Vec::with_capacity(self.surfaces.len());
        for (x_m, z_m, area_m2, wet, tag, id) in self.surfaces {
            let target = match tag {
                0 => SurfaceTarget::Water(id),
                1 => SurfaceTarget::Land(id),
                _ => return Err(Error::Invalid("unknown packed surface target".into())),
            };
            surfaces.push(Surface {
                position: Point { x_m, z_m },
                area_m2,
                wet,
                target,
            });
        }
        let a = self
            .air_bits
            .iter()
            .map(|v| float(v))
            .collect::<Result<Vec<_>>>()?;
        let air = AirModel {
            wind_x_m_s: a[0],
            wind_z_m_s: a[1],
            minimum_distance_m: a[2],
            maximum_distance_m: a[3],
            sigma_y_intercept_m: a[4],
            sigma_y_slope: a[5],
            sigma_z_intercept_m: a[6],
            sigma_z_slope: a[7],
            hcl_dry_removal_s: a[8],
            so2_dry_removal_s: a[9],
            wet_removal_per_mm_day_s: a[10],
        };
        let l = self.ledger;
        let ledger = BoundaryLedger {
            emissions: at(&stocks, l[0])?.clone(),
            natural_inputs: at(&stocks, l[1])?.clone(),
            water_exports: at(&stocks, l[2])?.clone(),
            evaporated: at(&stocks, l[3])?.clone(),
            air_exports: at(&stocks, l[4])?.clone(),
        };
        let mut last_plumes = Vec::with_capacity(self.last_plumes.len());
        for (facility_id, x_m, z_m, stock, rain) in self.last_plumes {
            last_plumes.push(Plume {
                facility_id,
                source: Point { x_m, z_m },
                emitted: at(&stocks, stock)?.clone(),
                rain_mm_day: float(&rain)?,
            });
        }
        let world_grid = self.world_grid.map(PackedGrid::unpack).transpose()?;
        Ok(Environment {
            day: self.day,
            nodes: Arc::new(nodes),
            land: Arc::new(land),
            surfaces: Arc::new(surfaces),
            intakes: Arc::new(
                self.intakes
                    .into_iter()
                    .map(|(city_id, water_node)| Intake {
                        city_id,
                        water_node,
                    })
                    .collect(),
            ),
            air,
            initial: at(&stocks, self.initial)?.clone(),
            ledger,
            last_plumes,
            world_grid,
            order: Arc::default(),
            routing: Arc::default(),
            audit: AuditCache::default(),
            deposits: DepositCache::default(),
        })
    }
}

fn pack_runs(values: impl Iterator<Item = Option<u32>>) -> Vec<GridRun> {
    let values: Vec<_> = values.collect();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < values.len() {
        let start = values[i];
        let stride = match (start, values.get(i + 1).copied().flatten()) {
            (Some(a), Some(b)) => i64::from(b) - i64::from(a),
            _ => 0,
        };
        let mut end = i + 1;
        while end < values.len() {
            let predicted = match start {
                Some(v) => match u32::try_from(i64::from(v) + stride * (end - i) as i64) {
                    Ok(value) => Some(value),
                    Err(_) => break,
                },
                None => None,
            };
            if values[end] != predicted {
                break;
            }
            end += 1;
        }
        runs.push((
            (end - i) as u32,
            start,
            if end - i == 1 { 0 } else { stride },
        ));
        i = end;
    }
    runs
}
fn unpack_runs(runs: Vec<GridRun>, length: usize) -> Result<Vec<Option<u32>>> {
    let mut result = Vec::with_capacity(length);
    for (count, start, stride) in runs {
        ensure(
            count > 0 && count as usize <= length - result.len(),
            "packed grid run length",
        )?;
        ensure(start.is_some() || stride == 0, "null grid run stride")?;
        for i in 0..count {
            let value = start
                .map(|v| {
                    u32::try_from(i128::from(v) + i128::from(stride) * i128::from(i))
                        .map_err(|_| Error::Invalid("packed grid run range".into()))
                })
                .transpose()?;
            result.push(value);
        }
    }
    ensure(result.len() == length, "packed grid length")?;
    Ok(result)
}
impl PackedGrid {
    fn unpack(self) -> Result<WorldGrid> {
        ensure((3..=513).contains(&self.side), "packed grid side")?;
        let length = self.side as usize * self.side as usize;
        let water_nodes = unpack_runs(self.water, length)?
            .into_iter()
            .map(|v| v.ok_or_else(|| Error::Invalid("null packed water node".into())))
            .collect::<Result<Vec<_>>>()?;
        let land_cells = unpack_runs(self.land, length)?;
        Ok(WorldGrid {
            side: self.side,
            spacing_m: self.spacing_m,
            water_nodes: Arc::new(water_nodes),
            land_cells: Arc::new(land_cells),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_progressions_do_not_consume_null_after_a_numeric_overflow() {
        for values in [
            vec![Some(2), Some(1), Some(0), None],
            vec![Some(u32::MAX - 1), Some(u32::MAX), None],
        ] {
            let runs = pack_runs(values.iter().copied());
            assert_eq!(unpack_runs(runs, values.len()).unwrap(), values);
        }
    }
}
