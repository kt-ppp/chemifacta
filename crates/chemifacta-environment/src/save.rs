//! Version 2 is a lossless packed JSON archive, not a simulation approximation.
//! IDs in tuple rows reference dictionaries; grid runs are bounded arithmetic
//! progressions. Micrograms remain canonical decimal strings, and all f64s use
//! their 16-digit hexadecimal IEEE-754 bits (including negative zero).
//! Version 3 (W4) is the same archive with its node, land and surface rows
//! stored as columns: arithmetic-progression runs for ids, coordinates and
//! surface fields, and fixed-width codes into small value lists for the
//! downstream offsets, stocks and annual inputs. It is converted back to the
//! version 2 rows on loading, so both versions share every check.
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radon: Option<PackedRadon>,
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
    /// Version 3 archive (W4).
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec(&ColumnSave {
            version: 3,
            state: ColumnState::from_rows(PackedState::pack(self)?)?,
        })
        .map_err(|e| Error::Invalid(e.to_string()))?;
        ensure(bytes.len() <= MAX_SAVE, "save too large")?;
        Ok(bytes)
    }
    /// The version 2 archive of this state, byte for byte as written before
    /// W4 (fixtures that compare with the pre-W4 implementation).
    #[doc(hidden)]
    pub fn save_json_v2(&self) -> Result<Vec<u8>> {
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
            3 => {
                let save: ColumnSave =
                    serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
                ensure(save.version == 3, "column save version")?;
                save.state.into_rows()?.unpack()?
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
        let mut nodes = Vec::with_capacity(env.stocks.len());
        for &slot in &env.routing.by_id_slots {
            let n = &env.routing.meta[slot];
            let stock = &env.stocks[slot];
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
                dictionary.stock(stock)?,
                dictionary.stock(&n.annual_input)?,
            ));
        }
        let mut land = Vec::with_capacity(env.land_stocks.len());
        for (m, stock) in env.routing.land_meta.iter().zip(env.land_stocks.iter()) {
            land.push((
                m.id,
                m.position.x_m,
                m.position.z_m,
                dictionary.stock(stock)?,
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
            radon: PackedRadon::pack(&env.radon, &env.last_radon),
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
        let radon = self.radon.map(|r| r.unpack(self.day)).transpose()?;
        let mut env = Environment::from_parts(
            self.day,
            nodes,
            land,
            Arc::new(surfaces),
            Arc::new(
                self.intakes
                    .into_iter()
                    .map(|(city_id, water_node)| Intake {
                        city_id,
                        water_node,
                    })
                    .collect(),
            ),
            air,
            at(&stocks, self.initial)?.clone(),
            ledger,
            last_plumes,
            world_grid,
        )?;
        if let Some((ledger, last)) = radon {
            env.set_radon(ledger, last)?;
        }
        Ok(env)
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

/// Runs of an arithmetic progression: (count, first value, step).
type Runs<T> = Vec<(u32, T, i64)>;

fn runs<T: Copy + Into<i128>>(values: &[T]) -> Runs<T> {
    let mut result: Runs<T> = Vec::new();
    let mut i = 0;
    while i < values.len() {
        let start = values[i];
        let mut end = i + 1;
        let mut step = 0_i64;
        if let Some(next) = values.get(i + 1)
            && let Ok(d) = i64::try_from((*next).into() - start.into())
        {
            step = d;
            end = i + 2;
            while end < values.len()
                && values[end].into()
                    == start.into() + i128::from(step) * i128::try_from(end - i).unwrap_or(0)
            {
                end += 1;
            }
            // Two values make a run only when a third continues it.
            if end == i + 2 {
                step = 0;
                end = i + 1;
            }
        }
        let count = u32::try_from(end - i).unwrap_or(u32::MAX);
        let end = i + count as usize;
        result.push((count, start, if count == 1 { 0 } else { step }));
        i = end;
    }
    result
}
fn unruns<T: Copy + Into<i128> + TryFrom<i128>>(runs: Runs<T>, limit: usize) -> Result<Vec<T>> {
    let mut values = Vec::new();
    for (count, start, step) in runs {
        ensure(
            count > 0 && count as usize <= limit - values.len(),
            "column run length",
        )?;
        ensure(count > 1 || step == 0, "single-value run step")?;
        for k in 0..count {
            let value = start.into() + i128::from(step) * i128::from(k);
            values.push(T::try_from(value).map_err(|_| Error::Invalid("column run range".into()))?);
        }
    }
    Ok(values)
}

const CODE_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A column of values from a short list: each value's position in the list
/// (first-appearance order), written as `width` base-64 digits.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Codes<T> {
    values: Vec<T>,
    width: u8,
    text: String,
}
impl<T: Clone + Ord> Codes<T> {
    fn encode(column: &[T]) -> Result<Self> {
        let mut index = BTreeMap::new();
        let mut values = Vec::new();
        let mut positions = Vec::with_capacity(column.len());
        for value in column {
            let next = values.len();
            let position = *index.entry(value.clone()).or_insert_with(|| {
                values.push(value.clone());
                next
            });
            positions.push(position);
        }
        let mut width = 1_u8;
        while values.len() > 1_usize << (6 * u32::from(width)) {
            width += 1;
        }
        ensure(width <= 4, "column code width")?;
        let mut text = String::with_capacity(positions.len() * usize::from(width));
        for position in positions {
            for digit in (0..width).rev() {
                text.push(char::from(
                    CODE_ALPHABET[(position >> (6 * u32::from(digit))) & 63],
                ));
            }
        }
        Ok(Self {
            values,
            width,
            text,
        })
    }
    fn decode(self, length: usize) -> Result<Vec<T>> {
        let width = usize::from(self.width);
        ensure(
            (1..=4).contains(&width)
                && self.text.len() == width * length
                && self.values.len() <= 1 << (6 * width),
            "column code shape",
        )?;
        let mut digits = [0_u8; 256];
        for (value, symbol) in CODE_ALPHABET.iter().enumerate() {
            digits[usize::from(*symbol)] = value as u8 + 1;
        }
        let mut column = Vec::with_capacity(length);
        for chunk in self.text.as_bytes().chunks(width) {
            let mut position = 0_usize;
            for symbol in chunk {
                let digit = digits[usize::from(*symbol)];
                ensure(digit != 0, "column code digit")?;
                position = position << 6 | usize::from(digit - 1);
            }
            column.push(
                self.values
                    .get(position)
                    .ok_or_else(|| Error::Invalid("column code value".into()))?
                    .clone(),
            );
        }
        Ok(column)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ColumnSave {
    version: u32,
    state: ColumnState,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeColumns {
    id: Runs<u32>,
    x: Runs<i64>,
    z: Runs<i64>,
    /// Downstream id minus own id; null: no downstream.
    downstream: Codes<Option<i64>>,
    kind: Runs<u32>,
    stock: Codes<u32>,
    annual: Codes<u32>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LandColumns {
    id: Runs<u32>,
    x: Runs<i64>,
    z: Runs<i64>,
    stock: Runs<u32>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceColumns {
    x: Runs<i64>,
    z: Runs<i64>,
    area: Runs<u64>,
    wet: Runs<u8>,
    tag: Runs<u8>,
    target: Runs<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ColumnState {
    day: u64,
    chemicals: Vec<Chemical>,
    /// Each stock as `chemical=micrograms` pairs separated by `;`.
    stocks: Vec<String>,
    kinds: Vec<WaterKind>,
    nodes: NodeColumns,
    land: LandColumns,
    surfaces: SurfaceColumns,
    intakes: Vec<(u32, u32)>,
    air_bits: [String; 11],
    initial: u32,
    ledger: [u32; 5],
    last_plumes: Vec<PlumeRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radon: Option<PackedRadon>,
    world_grid: Option<PackedGrid>,
}

fn stock_text(row: &[(u32, Micrograms)]) -> String {
    row.iter()
        .map(|(id, m)| format!("{id}={}", m.0))
        .collect::<Vec<_>>()
        .join(";")
}
fn stock_row(text: &str) -> Result<Vec<(u32, Micrograms)>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split(';')
        .map(|pair| {
            let (id, mass) = pair
                .split_once('=')
                .ok_or_else(|| Error::Invalid("packed stock pair".into()))?;
            let id: u32 = id
                .parse()
                .map_err(|_| Error::Invalid("packed stock chemical".into()))?;
            let mass: u128 = mass
                .parse()
                .map_err(|_| Error::Invalid("packed stock mass".into()))?;
            ensure(pair == format!("{id}={mass}"), "noncanonical packed stock")?;
            Ok((id, Micrograms(mass)))
        })
        .collect()
}

impl ColumnState {
    fn from_rows(rows: PackedState) -> Result<Self> {
        let n = &rows.nodes;
        let downstream: Vec<Option<i64>> = n
            .iter()
            .map(|r| r.3.map(|d| i64::from(d) - i64::from(r.0)))
            .collect();
        let l = &rows.land;
        let f = &rows.surfaces;
        Ok(Self {
            day: rows.day,
            chemicals: rows.chemicals,
            stocks: rows.stocks.iter().map(|r| stock_text(r)).collect(),
            kinds: rows.kinds,
            nodes: NodeColumns {
                id: runs(&n.iter().map(|r| r.0).collect::<Vec<_>>()),
                x: runs(&n.iter().map(|r| r.1).collect::<Vec<_>>()),
                z: runs(&n.iter().map(|r| r.2).collect::<Vec<_>>()),
                downstream: Codes::encode(&downstream)?,
                kind: runs(&n.iter().map(|r| r.4).collect::<Vec<_>>()),
                stock: Codes::encode(&n.iter().map(|r| r.5).collect::<Vec<_>>())?,
                annual: Codes::encode(&n.iter().map(|r| r.6).collect::<Vec<_>>())?,
            },
            land: LandColumns {
                id: runs(&l.iter().map(|r| r.0).collect::<Vec<_>>()),
                x: runs(&l.iter().map(|r| r.1).collect::<Vec<_>>()),
                z: runs(&l.iter().map(|r| r.2).collect::<Vec<_>>()),
                stock: runs(&l.iter().map(|r| r.3).collect::<Vec<_>>()),
            },
            surfaces: SurfaceColumns {
                x: runs(&f.iter().map(|r| r.0).collect::<Vec<_>>()),
                z: runs(&f.iter().map(|r| r.1).collect::<Vec<_>>()),
                area: runs(&f.iter().map(|r| r.2).collect::<Vec<_>>()),
                wet: runs(&f.iter().map(|r| u8::from(r.3)).collect::<Vec<_>>()),
                tag: runs(&f.iter().map(|r| r.4).collect::<Vec<_>>()),
                target: runs(&f.iter().map(|r| r.5).collect::<Vec<_>>()),
            },
            intakes: rows.intakes,
            air_bits: rows.air_bits,
            initial: rows.initial,
            ledger: rows.ledger,
            last_plumes: rows.last_plumes,
            radon: rows.radon,
            world_grid: rows.world_grid,
        })
    }
    fn into_rows(self) -> Result<PackedState> {
        // Every column of a table has the table's length: the id column's.
        const LIMIT: usize = 16 * 1024 * 1024;
        let n = self.nodes;
        let ids = unruns(n.id, LIMIT)?;
        let count = ids.len();
        let column = |len: usize| ensure(len == count, "node column length");
        let x = unruns(n.x, count)?;
        column(x.len())?;
        let z = unruns(n.z, count)?;
        column(z.len())?;
        let kind = unruns(n.kind, count)?;
        column(kind.len())?;
        let downstream = n.downstream.decode(count)?;
        let stock = n.stock.decode(count)?;
        let annual = n.annual.decode(count)?;
        let mut nodes = Vec::with_capacity(count);
        for i in 0..count {
            let down = downstream[i]
                .map(|d| {
                    u32::try_from(i64::from(ids[i]) + d)
                        .map_err(|_| Error::Invalid("packed downstream".into()))
                })
                .transpose()?;
            nodes.push((ids[i], x[i], z[i], down, kind[i], stock[i], annual[i]));
        }
        let l = self.land;
        let ids = unruns(l.id, LIMIT)?;
        let count = ids.len();
        let (x, z, stock) = (
            unruns(l.x, count)?,
            unruns(l.z, count)?,
            unruns(l.stock, count)?,
        );
        ensure(
            x.len() == count && z.len() == count && stock.len() == count,
            "land column length",
        )?;
        let land = (0..count).map(|i| (ids[i], x[i], z[i], stock[i])).collect();
        let f = self.surfaces;
        let x = unruns(f.x, LIMIT)?;
        let count = x.len();
        let (z, area, wet, tag, target) = (
            unruns(f.z, count)?,
            unruns(f.area, count)?,
            unruns(f.wet, count)?,
            unruns(f.tag, count)?,
            unruns(f.target, count)?,
        );
        ensure(
            [z.len(), area.len(), wet.len(), tag.len(), target.len()]
                .iter()
                .all(|len| *len == count)
                && wet.iter().all(|w| *w <= 1),
            "surface column length",
        )?;
        let surfaces = (0..count)
            .map(|i| (x[i], z[i], area[i], wet[i] == 1, tag[i], target[i]))
            .collect();
        Ok(PackedState {
            day: self.day,
            chemicals: self.chemicals,
            stocks: self
                .stocks
                .iter()
                .map(|t| stock_row(t))
                .collect::<Result<_>>()?,
            kinds: self.kinds,
            nodes,
            land,
            surfaces,
            intakes: self.intakes,
            air_bits: self.air_bits,
            initial: self.initial,
            ledger: self.ledger,
            last_plumes: self.last_plumes,
            radon: self.radon,
            world_grid: self.world_grid,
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
