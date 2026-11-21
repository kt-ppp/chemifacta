//! CER1b-2: the strength of lime mortars, only inside the public-domain
//! series of data/lime/lime-strength.toml (LIME1a decisions 1 and 2). A
//! specimen takes a series' value when it matches the series in binder,
//! mix, water, specimen, curing and age within the provisional tolerances
//! of data/lime/lime.toml; the value is the series' mean (the spread of
//! its briquettes is kept with the data, not drawn). Outside every usable
//! series the strength is not evaluated, which is not a zero strength.
//! CER1c-2: the testing machine reads that value with the spread of the
//! same series ([`spread`]).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::{Error, params::params, slake::BinderForm, source_cleared};

pub const LBF_N: f64 = 4.448_221_615_260_5;
pub const PSI_MPA: f64 = 0.006_894_757;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrengthMode {
    Tension,
    Compression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeriesBinder {
    LimePaste,
    DryHydrate,
    HydraulicLime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    LoadLbf,
    StressPsi,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeriesPoint {
    pub row: u32,
    pub age_days: f64,
    /// The age was printed in months ("3 mos"); matched within the month
    /// band.
    #[serde(default)]
    pub months: bool,
    pub mean: f64,
    pub highest: Option<f64>,
    pub lowest: Option<f64>,
    pub count: Option<u32>,
    pub mould_hours: Option<f64>,
    pub paste_g: Option<f64>,
    pub lime_g: Option<f64>,
    pub paste_water_g: Option<f64>,
    pub sand_g: Option<f64>,
    pub added_water_cm3: Option<f64>,
    pub sand_per_lime: Option<f64>,
    pub lime_percent: Option<f64>,
    pub sand_percent: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub id: String,
    pub source: String,
    pub cross_check: String,
    pub locator: String,
    pub usable: bool,
    pub reason: String,
    pub binder: SeriesBinder,
    pub sand: String,
    pub specimen: String,
    pub test: StrengthMode,
    pub quantity: Quantity,
    pub curing: String,
    pub points: Vec<SeriesPoint>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    series: Vec<Series>,
}

pub const SOURCE: &str = include_str!("../../../../data/lime/lime-strength.toml");

/// The series, validated once: every source cleared in the ledger; a usable
/// series is a briquette tension test of a paste or dry hydrate, moulded
/// then kept in air, with the mix of each point stated.
pub fn series() -> Result<&'static [Series], Error> {
    static S: OnceLock<Result<Vec<Series>, Error>> = OnceLock::new();
    S.get_or_init(|| {
        let f: File = toml::from_str(SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        let bad = |what: String| Error::Data(format!("strength data: {what}"));
        if f.schema_version != 1 {
            return Err(bad("header".into()));
        }
        for s in &f.series {
            for id in [&s.source, &s.cross_check] {
                if !id.is_empty() && !source_cleared(id)? {
                    return Err(bad(format!("{}: source {id} not cleared", s.id)));
                }
            }
            if s.points.is_empty()
                || s.points
                    .iter()
                    .any(|p| !(p.age_days > 0.0 && p.mean.is_finite() && p.mean > 0.0))
            {
                return Err(bad(format!("{}: points", s.id)));
            }
            if s.usable != s.reason.is_empty() {
                return Err(bad(format!("{}: reason", s.id)));
            }
            if s.usable {
                let ok = s.specimen == "briquette"
                    && s.test == StrengthMode::Tension
                    && s.curing == "mould_then_air"
                    && s.points.iter().all(|p| {
                        p.mould_hours.is_some()
                            && match s.binder {
                                SeriesBinder::LimePaste => {
                                    p.paste_g.is_some()
                                        && p.lime_g.is_some()
                                        && p.paste_water_g.is_some()
                                        && p.sand_g.is_some()
                                        && p.added_water_cm3.is_some()
                                }
                                SeriesBinder::DryHydrate => {
                                    p.lime_percent.is_some() && p.sand_percent.is_some()
                                }
                                SeriesBinder::HydraulicLime => false,
                            }
                    });
                if !ok {
                    return Err(bad(format!("{}: usable series incomplete", s.id)));
                }
            }
        }
        Ok(f.series)
    })
    .as_deref()
    .map_err(Clone::clone)
}

/// What a strength test reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StrengthReading {
    /// A breaking load, N (the series printed a load).
    Load {
        newtons: f64,
        series: String,
        row: u32,
    },
    /// A breaking stress, MPa.
    Stress {
        megapascals: f64,
        series: String,
        row: u32,
    },
    Unevaluated(Unevaluated),
}

/// CER1c-2 (cer1c-screens.md 追加): the testing machine's reading of a
/// series value, SI (N for a printed load, Pa for a printed stress): the
/// value, the lowest and highest of the same series (the point's own
/// briquettes when the table prints them, as Sabin's; else the lowest and
/// highest of the series' points, as NBS T308 prints one value per age)
/// [provisional, adopted by the coordinator], and the printed resolution (Sabin's whole pounds,
/// NBS's tenths of a psi) [estimate: from the printed digits].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub value: f64,
    pub lowest: f64,
    pub highest: f64,
    pub resolution: f64,
    /// The series printed a load (N), not a stress (Pa).
    pub load: bool,
}

/// The reading's [`Spread`] (`None` when the strength is not evaluated).
pub fn spread(reading: &StrengthReading) -> Result<Option<Spread>, Error> {
    let (id, row) = match reading {
        StrengthReading::Load { series, row, .. } | StrengthReading::Stress { series, row, .. } => {
            (series, *row)
        }
        StrengthReading::Unevaluated(_) => return Ok(None),
    };
    let s = series()?
        .iter()
        .find(|s| s.id == *id)
        .ok_or_else(|| Error::Data(format!("strength series {id}")))?;
    let p = s
        .points
        .iter()
        .find(|p| p.row == row)
        .ok_or_else(|| Error::Data(format!("strength series {id} row {row}")))?;
    let (lowest, highest) = match (p.lowest, p.highest) {
        (Some(low), Some(high)) => (low, high),
        _ => s
            .points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), q| {
                (low.min(q.mean), high.max(q.mean))
            }),
    };
    let (factor, step, load) = match s.quantity {
        Quantity::LoadLbf => (LBF_N, 1.0, true),
        Quantity::StressPsi => (PSI_MPA * 1e6, 0.1, false),
    };
    if !(lowest <= p.mean && p.mean <= highest) {
        return Err(Error::Data(format!(
            "strength series {id} row {row} spread"
        )));
    }
    Ok(Some(Spread {
        value: p.mean * factor,
        lowest: lowest * factor,
        highest: highest * factor,
        resolution: step * factor,
        load,
    }))
}

/// Why a strength is not evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unevaluated {
    /// No usable series for this test and specimen (e.g. compression).
    NoSeries,
    /// Hydraulic or mixed binder, or lime left unslaked.
    Binder,
    /// The specimen cracked (lime slaking after moulding).
    Cracked,
    /// Cured otherwise than moulded then kept in air.
    Curing,
    /// Mix, water, mould time or age outside every series point.
    OutsideSeries,
}

/// A specimen as the series see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecimenKey {
    pub mode: StrengthMode,
    pub briquette: bool,
    pub binder_form: Option<BinderForm>,
    /// Lime as quicklime (CaO of its Ca(OH)2 and CaO), kg.
    pub lime_cao_kg: f64,
    /// The binder lots weighed in, kg, and their solids (no free water).
    pub binder_kg: f64,
    pub binder_solids_kg: f64,
    pub binder_free_water_kg: f64,
    pub sand_kg: f64,
    pub water_added_kg: f64,
    pub hydraulic_share: f64,
    pub unslaked_share: f64,
    pub cracked: bool,
    pub air_only: bool,
    pub mould_hours: f64,
    pub age_days: f64,
}

fn within(x: f64, target: f64, relative: f64) -> bool {
    (x - target).abs() <= relative * target.abs()
}

/// The reading a specimen gets from the series.
pub fn read(key: &SpecimenKey) -> Result<StrengthReading, Error> {
    let m = &params()?.matching;
    let usable: Vec<&Series> = series()?
        .iter()
        .filter(|s| s.usable && s.test == key.mode)
        .collect();
    if usable.is_empty() || !key.briquette {
        return Ok(StrengthReading::Unevaluated(Unevaluated::NoSeries));
    }
    if key.hydraulic_share > m.hydraulic_maximum || key.unslaked_share > m.unslaked_maximum {
        return Ok(StrengthReading::Unevaluated(Unevaluated::Binder));
    }
    if key.cracked {
        return Ok(StrengthReading::Unevaluated(Unevaluated::Cracked));
    }
    if !key.air_only {
        return Ok(StrengthReading::Unevaluated(Unevaluated::Curing));
    }
    for s in usable {
        for p in &s.points {
            let age_band = if p.months {
                m.month_age_days_band
            } else {
                m.age_days_band
            };
            let mould = p.mould_hours.unwrap_or(f64::NAN);
            if (key.age_days - p.age_days).abs() > age_band
                || (key.mould_hours - mould).abs() > m.mould_hours_band
            {
                continue;
            }
            let fits = match s.binder {
                SeriesBinder::LimePaste => {
                    let (paste, lime, water, sand, added) = (
                        p.paste_g.unwrap_or(f64::NAN),
                        p.lime_g.unwrap_or(f64::NAN),
                        p.paste_water_g.unwrap_or(f64::NAN),
                        p.sand_g.unwrap_or(f64::NAN),
                        p.added_water_cm3.unwrap_or(f64::NAN),
                    );
                    key.binder_form == Some(BinderForm::Putty)
                        && key.lime_cao_kg > 0.0
                        && (key.lime_cao_kg / key.binder_kg - lime / paste).abs()
                            <= m.paste_lime_share_band
                        && within(
                            key.sand_kg / key.lime_cao_kg,
                            sand / lime,
                            m.sand_ratio_relative,
                        )
                        && within(
                            (key.binder_kg - key.lime_cao_kg + key.water_added_kg)
                                / key.lime_cao_kg,
                            (water + added) / lime,
                            m.water_relative,
                        )
                }
                SeriesBinder::DryHydrate => {
                    let dry = key.binder_solids_kg + key.sand_kg;
                    let water = key.binder_free_water_kg + key.water_added_kg;
                    key.binder_form == Some(BinderForm::Dry)
                        && dry > 0.0
                        && (100.0 * key.binder_solids_kg / dry - p.lime_percent.unwrap_or(f64::NAN))
                            .abs()
                            <= m.hydrate_percent_band
                        && (m.dry_mix_water_minimum..=m.dry_mix_water_maximum)
                            .contains(&(water / dry))
                }
                SeriesBinder::HydraulicLime => false,
            };
            if !fits {
                continue;
            }
            return Ok(match s.quantity {
                Quantity::LoadLbf => StrengthReading::Load {
                    newtons: p.mean * LBF_N,
                    series: s.id.clone(),
                    row: p.row,
                },
                Quantity::StressPsi => StrengthReading::Stress {
                    megapascals: p.mean * PSI_MPA,
                    series: s.id.clone(),
                    row: p.row,
                },
            });
        }
    }
    Ok(StrengthReading::Unevaluated(Unevaluated::OutsideSeries))
}
