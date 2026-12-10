//! ENV2 (docs/process/ENV2.md): leaks of the chlorosilane works and the fluoride works.
//!
//! - The chlorosilane works keeps trichlorosilane and silicon tetrachloride in the
//!   warehouse. A day's roll (`daily_uniform` of the seed, the day, the works' id) says
//!   whether a leak happens; the chance follows the stock. The leaked share is taken
//!   from the stock: the part that meets the moist air hydrolyses (SiHCl3 + 2 H2O =
//!   SiO2 + 3 HCl + H2, SiCl4 + 2 H2O = SiO2 + 4 HCl; the water is the air's, booked
//!   as an input), the HCl and the hydrogen go to the region's air and the silica to
//!   the land; the rest lies on the ground as the liquid it was.
//! - The fluoride works has no stock of hydrogen fluoride: a roll before its day says
//!   whether the retort's gas leaks before the absorber; the share of the gas goes to
//!   the air (`fluoride_works::run_day_leaking`) and the rest of the day goes on.
//!
//! The works that leaks is damaged (it stands until repaired, as after ACID2e's
//! accidents). The record carries the daily-average concentration of the gas in the
//! city's air where it lies downwind in the air model's range. No injury is modelled.
//! A works without `FermState::leak` (the works of an older save) has no leak.
//!
//! [provisional] Every figure of `data/economy/leaks.toml` is a game setting, not a
//! real frequency.

use super::explosives::{
    AccidentCause, DamageLevel, IncidentAdvice, IncidentKind, IncidentRecord, daily_uniform,
    pick_cause,
};
use super::ferm::LeakSafety;
use super::*;
use chemifacta_core::metallurgy::lot::{Component, Lot};
use chemifacta_core::{fluoride::works as fluoride_works, formula::Formula};
use serde::Deserialize;
use std::sync::OnceLock;

const CHLOROSILANE_TAG: u64 = 0x454e_5632_4c43_0001;
const CHLOROSILANE_KIND_TAG: u64 = 0x454e_5632_4c43_0002;
const FLUORIDE_TAG: u64 = 0x454e_5632_4c46_0001;
const FLUORIDE_KIND_TAG: u64 = 0x454e_5632_4c46_0002;

/// Port of the gas a chlorosilane leak sends up, and of its silica to the land.
pub const CHLOROSILANE_LEAK_PORT: &str = "chlorosilane-leak";
pub const CHLOROSILANE_SILICA_PORT: &str = "chlorosilane-leak-silica";
pub const CHLOROSILANE_POOL_PORT: &str = "chlorosilane-leak-pool";

/// data/economy/leaks.toml
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeakSettings {
    pub schema_version: u32,
    pub classification: String,
    pub source: String,
    pub limitations: String,
    pub safeguards: LeakSafeguards,
    pub chlorosilane: ChlorosilaneLeak,
    pub fluoride: FluorideLeak,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeakSafeguards {
    pub ventilation_silver: u64,
    pub sealing_silver: u64,
    /// The factor of the chance of an equipment failure or a handling accident
    /// when the joints are sealed.
    pub sealing_prob_factor: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChlorosilaneLeak {
    pub base_daily_probability: f64,
    pub reference_stock_kg: f64,
    pub max_stock_factor: f64,
    pub loss_share_plain: f64,
    pub loss_share_ventilated: f64,
    /// Share of the leaked liquid that meets the moist air and hydrolyses.
    pub hydrolysed_share: f64,
    pub minor_share_plain: f64,
    pub minor_share_ventilated: f64,
    pub spread_m_plain: u32,
    pub spread_m_ventilated: u32,
    pub city_radius_m: u32,
    pub city_compensation_base_silver: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FluorideLeak {
    pub base_daily_probability: f64,
    /// Share of the retort's gas that leaks.
    pub gas_share_plain: f64,
    pub gas_share_ventilated: f64,
    pub minor_share_plain: f64,
    pub minor_share_ventilated: f64,
    pub spread_m_plain: u32,
    pub spread_m_ventilated: u32,
    pub city_radius_m: u32,
    pub city_compensation_base_silver: u64,
}

impl LeakSettings {
    pub fn bundled() -> Result<&'static Self> {
        static SETTINGS: OnceLock<std::result::Result<LeakSettings, String>> = OnceLock::new();
        SETTINGS
            .get_or_init(|| {
                let s: LeakSettings =
                    toml::from_str(include_str!("../../../../../data/economy/leaks.toml"))
                        .map_err(|e| e.to_string())?;
                s.validate().map_err(|e| e.to_string())?;
                Ok(s)
            })
            .as_ref()
            .map_err(|e| error(e.clone()))
    }

    fn validate(&self) -> Result<()> {
        let share = |x: f64| x.is_finite() && (0.0..1.0).contains(&x);
        let prob = |x: f64| x.is_finite() && x > 0.0 && x < 0.5;
        let c = &self.chlorosilane;
        let f = &self.fluoride;
        ensure(
            self.schema_version == 1
                && !self.source.trim().is_empty()
                && !self.limitations.trim().is_empty()
                && share(self.safeguards.sealing_prob_factor)
                && prob(c.base_daily_probability)
                && c.reference_stock_kg.is_finite()
                && c.reference_stock_kg > 0.0
                && c.max_stock_factor.is_finite()
                && c.max_stock_factor >= 1.0
                && share(c.loss_share_plain)
                && share(c.loss_share_ventilated)
                && c.loss_share_ventilated <= c.loss_share_plain
                && (0.0..=1.0).contains(&c.hydrolysed_share)
                && share(c.minor_share_plain)
                && share(c.minor_share_ventilated)
                && prob(f.base_daily_probability)
                && share(f.gas_share_plain)
                && share(f.gas_share_ventilated)
                && f.gas_share_ventilated <= f.gas_share_plain
                && share(f.minor_share_plain)
                && share(f.minor_share_ventilated),
            "invalid leak settings",
        )
    }
}

/// A leak of the fluoride works' retort gas that a day's roll found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HfLeak {
    pub cause: AccidentCause,
    pub damage: DamageLevel,
    /// Share of the retort's gas that leaks.
    pub gas_share: f64,
}

/// The fluoride works' roll of a day: None when nothing happens. A pure function of
/// the seed, the day, the works' id and its safeguards.
pub fn fluoride_leak_roll(
    seed: u64,
    day: u64,
    works: u64,
    safety: LeakSafety,
) -> Result<Option<HfLeak>> {
    let s = LeakSettings::bundled()?;
    let f = &s.fluoride;
    let w0 = f.base_daily_probability / 3.0;
    let sealed = if safety.sealing {
        s.safeguards.sealing_prob_factor
    } else {
        1.0
    };
    let (equip_w, fire_w, trans_w) = (w0 * sealed, w0, w0 * sealed);
    let prob = equip_w + fire_w + trans_w;
    let u = daily_uniform(seed, day, FLUORIDE_TAG, works);
    if u >= prob {
        return Ok(None);
    }
    let cause = pick_cause(u / prob, equip_w, fire_w, trans_w);
    let v = daily_uniform(seed, day, FLUORIDE_KIND_TAG, works);
    let (minor, gas_share) = if safety.ventilation {
        (f.minor_share_ventilated, f.gas_share_ventilated)
    } else {
        (f.minor_share_plain, f.gas_share_plain)
    };
    Ok(Some(HfLeak {
        cause,
        damage: if v < minor {
            DamageLevel::Minor
        } else {
            DamageLevel::Major
        },
        gas_share,
    }))
}

/// A leak of the chlorosilane works that a day's roll found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChlorosilaneLeakEvent {
    pub cause: AccidentCause,
    pub damage: DamageLevel,
    /// Share of the stock that leaks.
    pub loss_share: f64,
    pub spread_m: u32,
}

/// The chlorosilane works' roll of a day for a stock of `stock_kg`: None when nothing
/// happens (or there is no stock). A pure function of its arguments.
pub fn chlorosilane_leak_roll(
    seed: u64,
    day: u64,
    works: u64,
    stock_kg: f64,
    safety: LeakSafety,
) -> Result<Option<ChlorosilaneLeakEvent>> {
    if stock_kg <= 1e-6 {
        return Ok(None);
    }
    let s = LeakSettings::bundled()?;
    let c = &s.chlorosilane;
    let factor = (stock_kg / c.reference_stock_kg).min(c.max_stock_factor);
    let w0 = (c.base_daily_probability / 3.0) * factor;
    let sealed = if safety.sealing {
        s.safeguards.sealing_prob_factor
    } else {
        1.0
    };
    let (equip_w, fire_w, trans_w) = (w0 * sealed, w0, w0 * sealed);
    let prob = (equip_w + fire_w + trans_w).min(0.95);
    let u = daily_uniform(seed, day, CHLOROSILANE_TAG, works);
    if u >= prob {
        return Ok(None);
    }
    let cause = pick_cause(u / prob.max(1e-15), equip_w, fire_w, trans_w);
    let v = daily_uniform(seed, day, CHLOROSILANE_KIND_TAG, works);
    let (minor, loss_share, spread_m) = if safety.ventilation {
        (
            c.minor_share_ventilated,
            c.loss_share_ventilated,
            c.spread_m_ventilated,
        )
    } else {
        (c.minor_share_plain, c.loss_share_plain, c.spread_m_plain)
    };
    Ok(Some(ChlorosilaneLeakEvent {
        cause,
        damage: if v < minor {
            DamageLevel::Minor
        } else {
            DamageLevel::Major
        },
        loss_share,
        spread_m,
    }))
}

/// What the player can fit to a chlorosilane or fluoride works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeakSafeguard {
    Ventilation,
    Sealing,
}

impl RegionalIndustry {
    /// ENV2 「換気と洗浄塔を付ける」「継ぎ目の密閉と乾燥ガスを整える」: fits a safeguard
    /// to a chlorosilane or fluoride works that has leak safeguards. Returns the silver
    /// paid (booked as construction).
    pub fn add_leak_safeguard(
        &mut self,
        id: u64,
        safeguard: LeakSafeguard,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let s = LeakSettings::bundled()?;
        let mut next = self.clone();
        let works = next.works_mut(id)?;
        let state = works
            .ferm
            .as_mut()
            .and_then(|f| f.leak.as_mut())
            .filter(|l| match safeguard {
                LeakSafeguard::Ventilation => !l.ventilation,
                LeakSafeguard::Sealing => !l.sealing,
            })
            .ok_or_else(|| refusal(WorksRefusal::InvalidFermSafeguard))?;
        let cost = match safeguard {
            LeakSafeguard::Ventilation => {
                state.ventilation = true;
                s.safeguards.ventilation_silver
            }
            LeakSafeguard::Sealing => {
                state.sealing = true;
                s.safeguards.sealing_silver
            }
        };
        works.construction_silver = works
            .construction_silver
            .checked_add(cost)
            .ok_or_else(|| error("construction overflow"))?;
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ENV2: the day's leaks of the chlorosilane works (from the stock) and the
    /// records of the fluoride works' leaks (rolled in their day).
    pub(in crate::regional) fn run_leak_accidents(
        &mut self,
        region: &Region,
        day: u64,
        funds: &mut u64,
        charges: &mut Vec<(LedgerCategory, u64, String)>,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<Vec<IncidentRecord>> {
        let mut today = Vec::new();
        let ids: Vec<u64> = self
            .works
            .values()
            .filter(|w| w.ferm.is_some_and(|f| f.leak.is_some()))
            .map(|w| w.id)
            .collect();
        if ids.is_empty() {
            return Ok(today);
        }
        let s = LeakSettings::bundled()?;
        let city_pos = region
            .truth()
            .cities()
            .first()
            .ok_or_else(|| error("region city"))?
            .position;
        for id in ids {
            let Some(w) = self.works.get(&id).cloned() else {
                continue;
            };
            let Some(safety) = w.ferm.and_then(|f| f.leak) else {
                continue;
            };
            match w.kind {
                WorksKind::FluorideWorks => {
                    // The leak the day's roll found (the gas went to the vent port).
                    let leaked_kg = w
                        .last
                        .as_ref()
                        .filter(|r| r.day == day)
                        .and_then(|r| r.ferm.as_ref())
                        .and_then(|f| f.released_kg.get(fluoride_works::LEAK_PORT))
                        .copied()
                        .unwrap_or(0.0);
                    if leaked_kg <= 0.0 || w.damaged.is_some() {
                        continue;
                    }
                    let Some(event) = fluoride_leak_roll(self.seed, day, id, safety)? else {
                        continue;
                    };
                    let f = &s.fluoride;
                    let record = self.close_leak(
                        &w,
                        day,
                        IncidentKind::FluorideLeak,
                        event.cause,
                        event.damage,
                        leaked_kg,
                        (leaked_kg, 0.0),
                        if safety.ventilation {
                            (f.spread_m_ventilated, f.city_radius_m)
                        } else {
                            (f.spread_m_plain, f.city_radius_m)
                        },
                        f.city_compensation_base_silver,
                        safety,
                        city_pos,
                        "HF",
                        None,
                        (funds, charges),
                    )?;
                    today.push(record);
                }
                WorksKind::ChlorosilaneWorks => {
                    if w.damaged.is_some() {
                        continue;
                    }
                    let c = &s.chlorosilane;
                    let stock_kg = self.works_item_kg(CHLOROSILANE)?;
                    let Some(event) = chlorosilane_leak_roll(self.seed, day, id, stock_kg, safety)?
                    else {
                        continue;
                    };
                    let (cause, damage, share, spread) =
                        (event.cause, event.damage, event.loss_share, event.spread_m);
                    let _ = c;
                    let Some(lot) = self.store_take_even(CHLOROSILANE, stock_kg * share)? else {
                        continue;
                    };
                    let lost_kg = lot_kg(&lot)?;
                    let (air_stock, land_kg) = self.hydrolyse_leak(&w, lot, day, emissions)?;
                    let air_kg = mass(&air_stock)? as f64 / 1e9;
                    let record = self.close_leak(
                        &w,
                        day,
                        IncidentKind::ChlorosilaneLeak,
                        cause,
                        damage,
                        lost_kg,
                        (air_kg, land_kg),
                        (spread, c.city_radius_m),
                        c.city_compensation_base_silver,
                        safety,
                        city_pos,
                        "HCl",
                        Some(air_stock),
                        (funds, charges),
                    )?;
                    today.push(record);
                }
                _ => {}
            }
        }
        if !today.is_empty() {
            self.incidents.extend(today.iter().cloned());
        }
        Ok(today)
    }

    /// The leaked chlorosilane: the part that meets moist air hydrolyses (HCl and
    /// hydrogen to the air, silica to the land; the water is the air's), the rest lies
    /// on the ground. Returns the gas stock that went up and the kg that went to the land.
    fn hydrolyse_leak(
        &mut self,
        works: &Works,
        lot: Lot,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<(Stock, f64)> {
        let c = &LeakSettings::bundled()?.chlorosilane;
        let e = elements()?;
        let (reacting, liquid) = lot.split(c.hydrolysed_share).map_err(error)?;
        // What hydrolyses is the Si-H-Cl part; any other component lies with the liquid.
        let mut sihcl = Vec::new();
        let mut other = Vec::new();
        for comp in reacting.components {
            let hydrolysable = match &comp {
                Component::Chemical { formula, mol, .. } if *mol > 0.0 => {
                    let f = Formula::parse(formula, e).map_err(error)?;
                    f.composition()
                        .iter()
                        .all(|(el, _)| matches!(el.as_str(), "Si" | "H" | "Cl"))
                }
                _ => false,
            };
            if hydrolysable {
                sihcl.push(comp);
            } else {
                other.push(comp);
            }
        }
        let (mut si, mut h, mut cl) = (0.0, 0.0, 0.0);
        for comp in &sihcl {
            if let Component::Chemical { formula, mol, .. } = comp {
                let f = Formula::parse(formula, e).map_err(error)?;
                for (el, n) in f.composition() {
                    let add = f64::from(*n) * mol;
                    match el.as_str() {
                        "Si" => si += add,
                        "H" => h += add,
                        _ => cl += add,
                    }
                }
            }
        }
        // Hydrolysis: Si to SiO2 (2 H2O), Cl to HCl, the rest of the hydrogen to H2.
        let h2 = (h + 4.0 * si - cl) / 2.0;
        ensure(
            h2 >= -1e-12 * (h + cl + 1.0),
            "chlorosilane hydrolysis hydrogen",
        )?;
        let h2 = h2.max(0.0);
        let kg = |f: &str, n: f64| -> Result<f64> {
            Ok(n * Formula::parse(f, e)
                .map_err(error)?
                .molar_mass(e)
                .map_err(error)?
                .0)
        };
        let mut gases = Vec::new();
        for (f, n) in [("HCl", cl), ("H2", h2)] {
            if n > 0.0 {
                gases.push((Chemical::new(f, Phase::Gas)?, kg(f, n)?));
            }
        }
        let air_stock = kg_stock(gases.clone())?;
        if si > 0.0 || cl > 0.0 {
            // The water of the moist air.
            self.works_account.inputs.add_elements(&BTreeMap::from([
                ("H".to_owned(), 4.0 * si),
                ("O".to_owned(), 2.0 * si),
            ]));
        }
        if mass(&air_stock)? > 0 {
            self.emit_flue(works, CHLOROSILANE_LEAK_PORT, gases, day, emissions)?;
        }
        let mut land_kg = 0.0;
        if si > 0.0 {
            let silica = vec![(Chemical::new("SiO2", Phase::Solid)?, kg("SiO2", si)?)];
            land_kg += kg("SiO2", si)?;
            self.emit_flue(works, CHLOROSILANE_SILICA_PORT, silica, day, emissions)?;
        }
        let mut pool = liquid;
        pool.components.extend(other);
        if !pool.components.is_empty() {
            land_kg += lot_kg(&pool)?;
            self.release_lot(
                works.id,
                CHLOROSILANE_POOL_PORT,
                ReleaseTo::Land,
                works.position,
                pool,
                day,
            )?;
        }
        Ok((air_stock, land_kg))
    }

    /// Damage the works, spread to its neighbours, pay the city and write the record.
    #[allow(clippy::too_many_arguments)]
    fn close_leak(
        &mut self,
        works: &Works,
        day: u64,
        kind: IncidentKind,
        cause: AccidentCause,
        damage: DamageLevel,
        lost_kg: f64,
        (air_kg, land_kg): (f64, f64),
        (spread_m, city_radius_m): (u32, u32),
        compensation_base: u64,
        safety: LeakSafety,
        city_pos: Position,
        formula: &str,
        air_stock: Option<Stock>,
        (funds, charges): (&mut u64, &mut Vec<(LedgerCategory, u64, String)>),
    ) -> Result<IncidentRecord> {
        let id = works.id;
        let w = self.works.get_mut(&id).expect("works that leaked");
        w.damaged = Some(damage);
        w.reason = Some(WorksReason::Damaged);
        let (radius, comp) = match damage {
            DamageLevel::Minor => (0, 0),
            DamageLevel::Major => (
                spread_m,
                ((compensation_base as f64) * (lost_kg / 500.0).clamp(0.5, 6.0)).round() as u64,
            ),
        };
        let (nearby_damaged, city_compensation_silver) = self.apply_spread_damage(
            Some(id),
            None,
            works.position,
            radius,
            city_pos,
            city_radius_m,
            comp,
            funds,
            charges,
        );
        // The daily-average concentration in the city's air, where it lies downwind.
        let air = self.environment.air_model();
        let source = chemifacta_environment::Point {
            x_m: i64::from(works.position.x_m),
            z_m: i64::from(works.position.z_m),
        };
        let ground = match air_stock {
            Some(stock) => Some(stock),
            None => {
                // The fluoride works' leak left through the day's vent port: its HF is
                // what the leak lot held; the concentration is of the leak's mass as HF.
                kg_stock([(Chemical::new("HF", Phase::Gas)?, air_kg)]).ok()
            }
        }
        .map(|emitted| chemifacta_environment::Plume {
            facility_id: id,
            source,
            emitted,
            rain_mm_day: 0.0,
        })
        .map(|plume| {
            air.ground_ug_m3(
                &plume,
                chemifacta_environment::Point {
                    x_m: i64::from(city_pos.x_m),
                    z_m: i64::from(city_pos.z_m),
                },
                formula,
            )
        })
        .transpose()?
        .flatten();
        let mut advice = Vec::new();
        if !safety.ventilation {
            advice.push(IncidentAdvice::InstallVentilationIsolation);
        }
        if !safety.sealing {
            advice.push(IncidentAdvice::SealJoints);
        }
        Ok(IncidentRecord {
            day,
            kind,
            facility_id: id,
            mineral: None,
            cause,
            lost_kg,
            damage,
            nearby_damaged,
            city_compensation_silver,
            air_emitted_kg: air_kg,
            land_emitted_kg: land_kg,
            river_emitted_kg: 0.0,
            advice,
            activity_bq: None,
            ground_ug_m3: ground,
        })
    }
}
