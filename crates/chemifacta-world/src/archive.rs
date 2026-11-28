//! Compact forms of the large per-cell columns in the region archive (W4).
//! Version 3 stores the terrain's geology and downstream columns and every
//! river path as fixed-width codes into short value lists instead of one JSON
//! object per cell. Lossless: loading accepts both forms and rebuilds the
//! same `Terrain` and `River` values; `Region::save_json_legacy` still writes
//! the version 2 form byte for byte.
use std::{cell::Cell as Flag, collections::BTreeMap};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

use crate::{Cell, Geology, Terrain};

thread_local! {
    /// Set only inside `Region::save_json_legacy` on this thread.
    static LEGACY: Flag<bool> = const { Flag::new(false) };
}

/// Runs `f` with the version 2 (pre-W4) column forms on this thread.
pub(crate) fn legacy<T>(f: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            LEGACY.with(|legacy| legacy.set(false));
        }
    }
    LEGACY.with(|legacy| legacy.set(true));
    let _reset = Reset;
    f()
}
fn is_legacy() -> bool {
    LEGACY.with(Flag::get)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Each value's position in `values` (first-appearance order), written as
/// `width` base-64 digits.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Codes<T> {
    values: Vec<T>,
    width: u8,
    text: String,
}
impl<T: Clone + Ord> Codes<T> {
    fn encode<'a>(column: impl IntoIterator<Item = &'a T>) -> Self
    where
        T: 'a,
    {
        let mut index = BTreeMap::new();
        let mut values = Vec::new();
        let mut positions = Vec::new();
        for value in column {
            let next = values.len();
            positions.push(*index.entry(value.clone()).or_insert_with(|| {
                values.push(value.clone());
                next
            }));
        }
        let mut width = 1_u8;
        while values.len() > 1_usize << (6 * u32::from(width)) {
            width += 1;
        }
        let mut text = String::with_capacity(positions.len() * usize::from(width));
        for position in positions {
            for digit in (0..width).rev() {
                text.push(char::from(
                    ALPHABET[(position >> (6 * u32::from(digit))) & 63],
                ));
            }
        }
        Self {
            values,
            width,
            text,
        }
    }
    fn decode<E: serde::de::Error>(self, length: Option<usize>) -> Result<Vec<T>, E> {
        let width = usize::from(self.width);
        if !(1..=4).contains(&width)
            || !self.text.len().is_multiple_of(width)
            || length.is_some_and(|n| self.text.len() != n * width)
            || self.values.len() > 1 << (6 * width)
        {
            return Err(E::custom("column code shape"));
        }
        let mut digits = [0_u8; 256];
        for (value, symbol) in ALPHABET.iter().enumerate() {
            digits[usize::from(*symbol)] = value as u8 + 1;
        }
        let mut column = Vec::with_capacity(self.text.len() / width);
        for chunk in self.text.as_bytes().chunks(width) {
            let mut position = 0_usize;
            for symbol in chunk {
                let digit = digits[usize::from(*symbol)];
                if digit == 0 {
                    return Err(E::custom("column code digit"));
                }
                position = position << 6 | usize::from(digit - 1);
            }
            column.push(
                self.values
                    .get(position)
                    .ok_or_else(|| E::custom("column code value"))?
                    .clone(),
            );
        }
        Ok(column)
    }
}

#[derive(Serialize)]
struct TerrainV2<'a> {
    side: u32,
    spacing_m: u32,
    elevations_mm: &'a [u32],
    geology: &'a [Geology],
    downstream: &'a [Option<Cell>],
    #[serde(skip_serializing_if = "Option::is_none")]
    sea_level_mm: Option<u32>,
}
#[derive(Serialize)]
struct TerrainV3<'a> {
    side: u32,
    spacing_m: u32,
    elevations_mm: &'a [u32],
    geology: Codes<Geology>,
    /// Step to the downstream cell (dx, dz); null at the basin minimum.
    downstream: Codes<Option<(i64, i64)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sea_level_mm: Option<u32>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum GeologyColumn {
    List(Vec<Geology>),
    Codes(Codes<Geology>),
}
#[derive(Deserialize)]
#[serde(untagged)]
enum DownstreamColumn {
    List(Vec<Option<Cell>>),
    Codes(Codes<Option<(i64, i64)>>),
}
#[derive(Deserialize)]
struct TerrainIn {
    side: u32,
    spacing_m: u32,
    elevations_mm: Vec<u32>,
    geology: GeologyColumn,
    downstream: DownstreamColumn,
    #[serde(default)]
    sea_level_mm: Option<u32>,
}

fn step(from: Cell, to: Cell) -> (i64, i64) {
    (
        i64::from(to.x) - i64::from(from.x),
        i64::from(to.z) - i64::from(from.z),
    )
}
fn apply<E: serde::de::Error>(from: Cell, (dx, dz): (i64, i64)) -> Result<Cell, E> {
    let coordinate = |v: u32, d: i64| {
        u32::try_from(i64::from(v) + d).map_err(|_| E::custom("column step range"))
    };
    Ok(Cell {
        x: coordinate(from.x, dx)?,
        z: coordinate(from.z, dz)?,
    })
}

impl Serialize for Terrain {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if is_legacy() {
            return TerrainV2 {
                side: self.side,
                spacing_m: self.spacing_m,
                elevations_mm: &self.elevations_mm,
                geology: &self.geology,
                downstream: &self.downstream,
                sea_level_mm: self.sea_level_mm,
            }
            .serialize(s);
        }
        let side = self.side.max(1);
        let steps: Vec<_> = self
            .downstream
            .iter()
            .enumerate()
            .map(|(i, next)| {
                let cell = Cell {
                    x: (i % side as usize) as u32,
                    z: (i / side as usize) as u32,
                };
                next.map(|next| step(cell, next))
            })
            .collect();
        TerrainV3 {
            side: self.side,
            spacing_m: self.spacing_m,
            elevations_mm: &self.elevations_mm,
            geology: Codes::encode(&*self.geology),
            downstream: Codes::encode(&steps),
            sea_level_mm: self.sea_level_mm,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for Terrain {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = TerrainIn::deserialize(d)?;
        let length = (t.side as usize)
            .checked_mul(t.side as usize)
            .filter(|n| *n <= 513 * 513)
            .ok_or_else(|| D::Error::custom("grid dimensions"))?;
        let geology = match t.geology {
            GeologyColumn::List(list) => list,
            GeologyColumn::Codes(codes) => codes.decode(Some(length))?,
        };
        let downstream = match t.downstream {
            DownstreamColumn::List(list) => list,
            DownstreamColumn::Codes(codes) => codes
                .decode::<D::Error>(Some(length))?
                .into_iter()
                .enumerate()
                .map(|(i, step)| {
                    let cell = Cell {
                        x: (i % t.side as usize) as u32,
                        z: (i / t.side as usize) as u32,
                    };
                    step.map(|step| apply(cell, step)).transpose()
                })
                .collect::<Result<_, _>>()?,
        };
        // Derived caches are rebuilt (and every column checked) on load.
        Ok(Terrain {
            side: t.side,
            spacing_m: t.spacing_m,
            elevations_mm: std::sync::Arc::new(t.elevations_mm),
            geology: std::sync::Arc::new(geology),
            downstream: std::sync::Arc::new(downstream),
            sea_level_mm: t.sea_level_mm,
            sorted_bed_mm: std::sync::Arc::new(Vec::new()),
            sorted_bed_q: std::sync::Arc::new(Vec::new()),
        })
    }
}

/// River paths: version 3 writes the first cell and the step to each next
/// cell; version 2 one object per cell.
pub(crate) mod path {
    use super::*;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Steps {
        start: Option<Cell>,
        steps: Codes<(i64, i64)>,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum PathIn {
        List(Vec<Cell>),
        Steps(Steps),
    }

    pub fn serialize<S: Serializer>(path: &[Cell], s: S) -> Result<S::Ok, S::Error> {
        if is_legacy() {
            return path.serialize(s);
        }
        let steps: Vec<_> = path.windows(2).map(|w| step(w[0], w[1])).collect();
        Steps {
            start: path.first().copied(),
            steps: Codes::encode(&steps),
        }
        .serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Cell>, D::Error> {
        match PathIn::deserialize(d)? {
            PathIn::List(list) => Ok(list),
            PathIn::Steps(Steps { start, steps }) => {
                let steps = steps.decode::<D::Error>(None)?;
                let Some(mut cell) = start else {
                    return if steps.is_empty() {
                        Ok(Vec::new())
                    } else {
                        Err(D::Error::custom("river steps without a start"))
                    };
                };
                let mut path = Vec::with_capacity(steps.len() + 1);
                path.push(cell);
                for step in steps {
                    cell = apply(cell, step)?;
                    path.push(cell);
                }
                Ok(path)
            }
        }
    }
}
