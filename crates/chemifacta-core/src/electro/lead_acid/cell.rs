//! The lead-acid cell: a negative plate (lead and lead sulphate), a positive plate (lead dioxide
//! and lead sulphate) and sulphuric acid. Discharge turns both plates into lead sulphate and the
//! acid into water; charge reverses it, with hydrogen and oxygen leaving when the plates can
//! take no more. Elements, charge and electric charge are kept exactly; the voltage is the
//! difference of the plates' equilibrium potentials (from the USGS tables and the Pitzer
//! activities of the acid) less the overpotentials and the ohmic drop.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    electrolyte::{AcidState, acid_state, conductivity_s_per_m, thermal_voltage},
    params::{Params, params},
    species::{ACID, Inv, LEAD_SHEET, PASTED_PLATE, Sp},
    thermo::plate_thermo,
};
use crate::{
    electro::{ATMOSPHERIC_PRESSURE_PA, Error, FARADAY_C_PER_MOL, check_conservation},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// The two things a cell is made to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Discharge,
    Charge,
}

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccumulatorStop {
    /// The material a plate could still give at this rate was used up.
    Exhausted,
    /// The terminal voltage reached the limit that was set.
    VoltageLimit,
    /// The acid left the range of the electrolyte model.
    AcidRange,
}

impl AccumulatorStop {
    pub fn error(self) -> Error {
        match self {
            Self::Exhausted => Error::Range("the plates can give no more at this rate"),
            Self::VoltageLimit => Error::Range("the cell is already at the voltage limit"),
            Self::AcidRange => Error::Range("the acid left the range of the model"),
        }
    }
}

/// The voltage of the cell at one moment and its parts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AccumulatorVoltage {
    pub current_a: f64,
    pub direction: Direction,
    pub terminal_v: f64,
    pub open_circuit_v: f64,
    pub positive_equilibrium_v: f64,
    pub negative_equilibrium_v: f64,
    pub positive_overpotential_v: f64,
    pub negative_overpotential_v: f64,
    pub ohmic_v: f64,
    pub exhaustion_v: f64,
    pub resistance_ohm: f64,
    /// Share of the charge that goes into the plates' own reaction, at each plate.
    pub positive_main_share: f64,
    pub negative_main_share: f64,
}

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccumulatorRunReport {
    pub direction: Direction,
    pub run_s: f64,
    pub stopped: Option<AccumulatorStop>,
    /// Electric charge passed, C.
    pub charge_c: f64,
    pub start_voltage: AccumulatorVoltage,
    pub end_voltage: AccumulatorVoltage,
    /// Electrical work put in (positive on charge, negative on discharge), J.
    pub work_j: f64,
    /// What the overpotentials and resistance took, J (never negative).
    pub loss_j: f64,
    /// Enthalpy change of the plates and the ions and water of the acid from their standard
    /// formation enthalpies, J. The heat of dilution of the acid is not in it [simplification].
    pub enthalpy_change_j: f64,
    pub hydrogen_mol: f64,
    pub oxygen_mol: f64,
    /// Share of the charge that went to gas.
    pub gassing_share: f64,
    pub acid_before: AcidTruth,
    pub acid_after: AcidTruth,
}

/// The acid of the cell, as it is (backend truth).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcidTruth {
    pub molality: f64,
    pub mass_fraction: f64,
    /// A hydrometer's reading at the cell's temperature.
    pub hydrometer: f64,
    pub conductivity_s_per_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccumulatorCell {
    pub negative: Inv,
    pub positive: Inv,
    pub acid: Inv,
    pub negative_material: String,
    pub positive_material: String,
    /// Lead in each plate that never takes part (the grid, and the core of a sheet).
    pub negative_inert_pb_mol: f64,
    pub positive_inert_pb_mol: f64,
    pub area_m2: f64,
    pub gap_m: f64,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub cumulative_charge_c: f64,
    pub elapsed_s: f64,
    /// The most material of the plates that has stood charged (mol of the cell reaction):
    /// a discharge reaches a share of this, not of what the plates could ever hold.
    pub charged_peak_xi: f64,
    /// Share of the charge of the last run that went to gas, and its current.
    pub last_gassing_share: f64,
    pub last_current_a: f64,
}

fn aqueous_only(inv: &Inv) -> bool {
    inv.0
        .iter()
        .all(|(s, n)| *n == 0.0 || matches!(s, Sp::Water | Sp::HPlus | Sp::So4))
}

fn plate_only(inv: &Inv) -> bool {
    inv.0
        .iter()
        .all(|(s, n)| *n == 0.0 || matches!(s, Sp::Pb | Sp::PbO | Sp::PbSO4 | Sp::PbO2))
}

fn charge_of(acid: &Inv) -> f64 {
    acid.get(Sp::HPlus) - 2.0 * acid.get(Sp::So4)
}

/// Solve `f(x) = 0` for increasing `f` on `[lo, hi]` by bisection.
fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// What a plate can still do, mol of the cell reaction.
#[derive(Debug, Clone, Copy)]
struct Reserves {
    neg_pb: f64,
    neg_so4: f64,
    pos_pb: f64,
    pos_o2: f64,
    pos_so4: f64,
}

/// How the current divides at the plates in one substep (A).
#[derive(Debug, Clone, Copy, Default)]
struct Split {
    positive_main: f64,
    positive_gas: f64,
    negative_main: f64,
    negative_gas: f64,
    /// The positive plate is turning its lead into sulphate (formation), not lead dioxide.
    positive_forming: bool,
}

impl AccumulatorCell {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        negative: &Lot,
        positive: &Lot,
        acid: &Lot,
        area_m2: f64,
        gap_m: f64,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        let p = params()?;
        for lot in [negative, positive, acid] {
            lot.validate(elements)?;
        }
        let plate = |lot: &Lot| -> Result<(Inv, f64), Error> {
            if lot.material != LEAD_SHEET && lot.material != PASTED_PLATE {
                return Err(Error::Input("a plate is a lead sheet or a pasted plate"));
            }
            let inv = Inv::from_lot(lot)?;
            if !plate_only(&inv) || inv.get(Sp::Pb) <= 0.0 {
                return Err(Error::Input("a plate is lead with its oxides and sulphate"));
            }
            let inert = if lot.material == LEAD_SHEET {
                (1.0 - p.plates.sheet_active_fraction) * inv.get(Sp::Pb)
            } else {
                inv.get(Sp::Pb)
            };
            Ok((inv, inert))
        };
        let ((mut negative_inv, neg_inert), (mut positive_inv, pos_inert)) =
            (plate(negative)?, plate(positive)?);
        let mut acid_inv = Inv::from_lot(acid)?;
        // Liquid sulphuric acid counts as its ions in the electrolyte.
        let liquid = acid_inv.get(Sp::SulfuricAcid);
        if liquid > 0.0 {
            return Err(Error::Input("the electrolyte must be an aqueous solution"));
        }
        if !aqueous_only(&acid_inv) || acid_inv.get(Sp::Water) <= 0.0 {
            return Err(Error::Input("the electrolyte must be an aqueous solution"));
        }
        if charge_of(&acid_inv).abs() > 1e-9 * (acid_inv.get(Sp::Water) + 1.0) {
            return Err(Error::Balance(
                "the acid is not electrically neutral".into(),
            ));
        }
        if !(area_m2.is_finite() && area_m2 > 0.0) {
            return Err(Error::Input("plate area must be positive"));
        }
        if !(gap_m.is_finite() && gap_m >= p.bench.minimum_gap_m && gap_m <= p.bench.maximum_gap_m)
        {
            return Err(Error::Range("plate gap outside the cell's range"));
        }
        if !(temperature_k >= p.validity.minimum_k && temperature_k <= p.validity.maximum_k) {
            return Err(Error::Range("temperature outside the accumulator's range"));
        }
        // Litharge in a paste meets the acid and turns to lead sulphate: PbO + H2SO4 = PbSO4 + H2O.
        let wet = negative_inv.get(Sp::PbO) + positive_inv.get(Sp::PbO);
        if wet > 0.0 {
            if acid_inv.get(Sp::So4) < wet * (1.0 + 1e-12) {
                return Err(Error::Range("there is not enough acid to wet the paste"));
            }
            acid_inv.take(Sp::So4, wet)?;
            acid_inv.take(Sp::HPlus, 2.0 * wet)?;
            acid_inv.add(Sp::Water, wet);
            for inv in [&mut negative_inv, &mut positive_inv] {
                let oxide = inv.get(Sp::PbO);
                inv.take(Sp::PbO, oxide)?;
                inv.add(Sp::PbSO4, oxide);
            }
        }
        let cell = Self {
            negative: negative_inv,
            positive: positive_inv,
            acid: acid_inv,
            negative_material: negative.material.clone(),
            positive_material: positive.material.clone(),
            negative_inert_pb_mol: neg_inert,
            positive_inert_pb_mol: pos_inert,
            area_m2,
            gap_m,
            temperature_k,
            pressure_pa: ATMOSPHERIC_PRESSURE_PA,
            cumulative_charge_c: 0.0,
            elapsed_s: 0.0,
            charged_peak_xi: 0.0,
            last_gassing_share: 0.0,
            last_current_a: 0.0,
        };
        // The acid must be inside the model's range from the start.
        cell.acid_state(temperature_k)?;
        let mut cell = cell;
        cell.charged_peak_xi = cell.remaining_xi();
        Ok(cell)
    }

    /// Negative plate, positive plate and acid as lots.
    pub fn lots(&self) -> [Lot; 3] {
        [
            self.negative.lot(&self.negative_material, ""),
            self.positive.lot(&self.positive_material, ""),
            self.acid.lot(ACID, ""),
        ]
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), Error> {
        for l in self.lots() {
            l.validate(elements)?;
        }
        Ok(())
    }

    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        let mut out = BTreeMap::new();
        for lot in self.lots() {
            for (k, v) in lot.element_mol(elements)? {
                *out.entry(k).or_insert(0.0) += v;
            }
        }
        Ok(out)
    }

    pub fn charge(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut q = 0.0;
        for lot in self.lots() {
            q += lot.charge(elements)?;
        }
        Ok(q)
    }

    pub fn acid_state(&self, temperature_k: f64) -> Result<AcidState, Error> {
        acid_state(
            self.acid.get(Sp::So4),
            self.acid.get(Sp::Water),
            temperature_k,
        )
    }

    /// The acid as it is, for the analyses and the reports.
    pub fn acid_truth(&self, temperature_k: f64) -> Result<AcidTruth, Error> {
        let s = self.acid_state(temperature_k)?;
        Ok(AcidTruth {
            molality: s.molality,
            mass_fraction: s.mass_fraction,
            hydrometer: super::electrolyte::hydrometer_reading(s.mass_fraction, temperature_k)?,
            conductivity_s_per_m: conductivity_s_per_m(
                self.acid.get(Sp::So4),
                self.acid.get(Sp::Water),
                temperature_k,
            )?,
        })
    }

    fn neg_pb_active(&self) -> f64 {
        (self.negative.get(Sp::Pb) - self.negative_inert_pb_mol).max(0.0)
    }

    fn pos_pb_active(&self) -> f64 {
        (self.positive.get(Sp::Pb) - self.positive_inert_pb_mol).max(0.0)
    }

    fn reserves(&self) -> Reserves {
        Reserves {
            neg_pb: self.neg_pb_active(),
            neg_so4: self.negative.get(Sp::PbSO4),
            pos_pb: self.pos_pb_active(),
            pos_o2: self.positive.get(Sp::PbO2),
            pos_so4: self.positive.get(Sp::PbSO4),
        }
    }

    /// Mol of the cell reaction the plates could give from full charge.
    fn theoretical_xi(&self) -> f64 {
        let r = self.reserves();
        (r.neg_pb + r.neg_so4).min(r.pos_o2 + r.pos_so4 + r.pos_pb)
    }

    /// Mol of the cell reaction a discharge could still take.
    fn remaining_xi(&self) -> f64 {
        let r = self.reserves();
        r.neg_pb.min(r.pos_o2)
    }

    /// The 5-hour rate current of these plates, A.
    pub fn five_hour_rate_a(&self) -> Result<f64, Error> {
        let u5 = params()?.plates.utilisation_at_five_hour_rate;
        Ok(u5 * 2.0 * FARADAY_C_PER_MOL * self.theoretical_xi() / (5.0 * 3600.0))
    }

    /// Share of the plates' material that a discharge at `current_a` can reach.
    fn utilisation(&self, p: &Params, current_a: f64) -> Result<f64, Error> {
        let i5 = self.five_hour_rate_a()?;
        if i5 <= 0.0 {
            return Ok(0.0);
        }
        let pl = &p.plates;
        Ok(
            (pl.utilisation_at_five_hour_rate * (i5 / current_a).powf(pl.rate_exponent - 1.0))
                .min(pl.maximum_utilisation),
        )
    }

    /// Ohmic resistance of acid, separator and plates, ohm.
    fn resistance(&self, p: &Params, temperature_k: f64) -> Result<f64, Error> {
        let kappa = conductivity_s_per_m(
            self.acid.get(Sp::So4),
            self.acid.get(Sp::Water),
            temperature_k,
        )?;
        Ok(
            self.gap_m * p.plates.separator_factor / (kappa * self.area_m2)
                + p.plates.plate_resistance_ohm_m2 / self.area_m2,
        )
    }

    /// Equilibrium potentials of the plates (V against the hydrogen electrode) and of the
    /// side reactions, in the acid as it is.
    fn potentials(&self, temperature_k: f64) -> Result<Potentials, Error> {
        let s = self.acid_state(temperature_k)?;
        let th = plate_thermo()?;
        let vt = thermal_voltage(temperature_k);
        let negative = th.negative.at(temperature_k) - 0.5 * vt * s.a_so4.ln();
        let positive = th.positive.at(temperature_k)
            + 0.5 * vt * (s.a_so4 * s.a_h.powi(4) / s.a_water.powi(2)).ln();
        let hydrogen = vt * s.a_h.ln();
        let oxygen = th.oxygen.at(temperature_k) + vt * s.a_h.ln() - 0.5 * vt * s.a_water.ln();
        Ok(Potentials {
            negative,
            positive,
            hydrogen,
            oxygen,
        })
    }

    /// Open-circuit voltage, V.
    pub fn open_circuit_voltage(&self, temperature_k: f64) -> Result<f64, Error> {
        let e = self.potentials(temperature_k)?;
        Ok(e.positive - e.negative)
    }

    /// Terminal voltage at `current_a` in `direction`, with `exhaustion` of the reachable
    /// material used (0 to 1), and how the current divides at the plates.
    fn voltage(
        &self,
        current_a: f64,
        direction: Direction,
        exhaustion: f64,
        temperature_k: f64,
    ) -> Result<(AccumulatorVoltage, Split), Error> {
        let p = params()?;
        let pl = &p.plates;
        let sr = &p.side_reactions;
        let e = self.potentials(temperature_k)?;
        let vt = thermal_voltage(temperature_k);
        // RT/(alpha F): the slope of the side reactions' Tafel lines per e-fold.
        let b = vt / sr.charge_transfer_coefficient;
        let r = self.resistance(p, temperature_k)?;
        let res = self.reserves();
        let share = |reactive: f64, other: f64| -> f64 {
            let total = reactive + other;
            if total <= 0.0 {
                pl.minimum_area_share
            } else {
                (reactive / total).max(pl.minimum_area_share)
            }
        };
        let rough = |material: &str| {
            if material == PASTED_PLATE {
                pl.pasted_plate_roughness
            } else {
                1.0
            }
        };
        let a_pos = self.area_m2 * rough(&self.positive_material);
        let a_neg = self.area_m2 * rough(&self.negative_material);
        let mut split = Split::default();
        let (eta_p, eta_n, exhaustion_v);
        match direction {
            Direction::Discharge => {
                let pos_total = res.pos_o2 + res.pos_so4 + res.pos_pb;
                let neg_total = res.neg_pb + res.neg_so4;
                let i0_p = pl.positive_exchange_current_a_per_m2
                    * a_pos
                    * share(res.pos_o2, pos_total - res.pos_o2);
                let i0_n = pl.negative_exchange_current_a_per_m2
                    * a_neg
                    * share(res.neg_pb, neg_total - res.neg_pb);
                eta_p = 2.0 * vt * (current_a / (2.0 * i0_p)).asinh();
                eta_n = 2.0 * vt * (current_a / (2.0 * i0_n)).asinh();
                exhaustion_v = if exhaustion > 0.0 {
                    -pl.exhaustion_scale_v * (1.0 - exhaustion.min(1.0 - 1e-9)).ln()
                } else {
                    0.0
                };
                split.positive_main = current_a;
                split.negative_main = current_a;
            }
            Direction::Charge => {
                exhaustion_v = 0.0;
                // Positive plate: lead first turns to sulphate; then sulphate to dioxide.
                let forming = res.pos_pb > 1e-12;
                split.positive_forming = forming;
                let neg_total = res.neg_pb + res.neg_so4;
                let pos_total = res.pos_o2 + res.pos_so4 + res.pos_pb;
                let i0_n = pl.negative_exchange_current_a_per_m2
                    * a_neg
                    * share(res.neg_so4, neg_total - res.neg_so4);
                let i0_p = if forming {
                    pl.negative_exchange_current_a_per_m2
                        * a_pos
                        * share(res.pos_pb, pos_total - res.pos_pb)
                } else {
                    pl.positive_exchange_current_a_per_m2
                        * a_pos
                        * share(res.pos_so4, pos_total - res.pos_so4)
                };
                // Positive: I = main(eta) + oxygen(E - E_O2) unless forming.
                if forming {
                    eta_p = 2.0 * vt * (current_a / (2.0 * i0_p)).asinh();
                    split.positive_main = current_a;
                } else {
                    let e_p_eq = e.positive;
                    let main = |eta: f64| 2.0 * i0_p * (eta / (2.0 * vt)).sinh();
                    let gas = |eta: f64| {
                        sr.oxygen_exchange_current_a_per_m2
                            * a_pos
                            * ((e_p_eq + eta - e.oxygen) / b).exp()
                    };
                    eta_p = bisect(0.0, 3.0, |eta| main(eta) + gas(eta) - current_a);
                    split.positive_main = main(eta_p);
                    split.positive_gas = gas(eta_p);
                }
                // Negative: I = main(eta) + hydrogen(E_H2 - E).
                if res.neg_so4 > 1e-12 {
                    let e_n_eq = e.negative;
                    let main = |eta: f64| 2.0 * i0_n * (eta / (2.0 * vt)).sinh();
                    let gas = |eta: f64| {
                        sr.hydrogen_exchange_current_a_per_m2
                            * a_neg
                            * ((e.hydrogen - e_n_eq + eta) / b).exp()
                    };
                    eta_n = bisect(0.0, 3.0, |eta| main(eta) + gas(eta) - current_a);
                    split.negative_main = main(eta_n);
                    split.negative_gas = gas(eta_n);
                } else {
                    // Nothing to reduce: all hydrogen. E_n falls until the hydrogen takes the current.
                    let gas = |eta: f64| {
                        sr.hydrogen_exchange_current_a_per_m2
                            * a_neg
                            * ((e.hydrogen - e.negative + eta) / b).exp()
                    };
                    eta_n = bisect(0.0, 3.0, |eta| gas(eta) - current_a);
                    split.negative_gas = gas(eta_n);
                }
            }
        }
        let ohmic = current_a * r;
        let open = e.positive - e.negative;
        let terminal = match direction {
            Direction::Discharge => open - eta_p - eta_n - ohmic - exhaustion_v,
            Direction::Charge => {
                // While the positive plate is forming, its potential follows the lead/sulphate line.
                let e_p = if split.positive_forming {
                    e.negative + eta_p
                } else {
                    e.positive + eta_p
                };
                e_p - (e.negative - eta_n) + ohmic
            }
        };
        let main_share = |main: f64| {
            if current_a > 0.0 {
                main / current_a
            } else {
                1.0
            }
        };
        Ok((
            AccumulatorVoltage {
                current_a,
                direction,
                terminal_v: terminal,
                open_circuit_v: open,
                positive_equilibrium_v: e.positive,
                negative_equilibrium_v: e.negative,
                positive_overpotential_v: eta_p,
                negative_overpotential_v: eta_n,
                ohmic_v: ohmic,
                exhaustion_v,
                resistance_ohm: r,
                positive_main_share: main_share(split.positive_main),
                negative_main_share: main_share(split.negative_main),
            },
            split,
        ))
    }

    /// The terminal voltage at `current_a` for the cell as it is (no exhaustion).
    pub fn voltage_now(
        &self,
        current_a: f64,
        direction: Direction,
        temperature_k: f64,
    ) -> Result<AccumulatorVoltage, Error> {
        Ok(self.voltage(current_a, direction, 0.0, temperature_k)?.0)
    }

    /// One substep of `dt_s` seconds. Returns the seconds run and the stop, if any.
    fn advance(&mut self, run: &mut RunState, dt_s: f64) -> Result<Option<AccumulatorStop>, Error> {
        let (current_a, direction, t) = (run.current_a, run.direction, run.temperature_k);
        let f = FARADAY_C_PER_MOL;
        let x = if run.accessible_xi > 0.0 {
            run.consumed_xi / run.accessible_xi
        } else {
            1.0
        };
        let (v, split) = self.voltage(current_a, direction, x, t)?;
        if let Some(limit) = run.limit_v {
            let over = match direction {
                Direction::Discharge => v.terminal_v < limit,
                Direction::Charge => v.terminal_v > limit,
            };
            if over {
                return Ok(Some(AccumulatorStop::VoltageLimit));
            }
        }
        let mut dt = dt_s;
        let (xi_neg, xi_pos, charge_main_neg, charge_main_pos): (f64, f64, f64, f64);
        match direction {
            Direction::Discharge => {
                let remaining = self.remaining_xi();
                let allowed = (run.accessible_xi - run.consumed_xi).min(remaining);
                if allowed <= 1e-15 {
                    return Ok(Some(AccumulatorStop::Exhausted));
                }
                let xi = current_a * dt / (2.0 * f);
                if xi > allowed {
                    dt *= allowed / xi;
                }
                let xi = current_a * dt / (2.0 * f);
                (xi_neg, xi_pos) = (xi, xi);
                (charge_main_neg, charge_main_pos) = (2.0 * f * xi, 2.0 * f * xi);
            }
            Direction::Charge => {
                let res = self.reserves();
                let q = current_a * dt;
                let q_pos_main = (q * split.positive_main / current_a).min(
                    2.0 * f
                        * if split.positive_forming {
                            res.pos_pb
                        } else {
                            res.pos_so4
                        },
                );
                let q_neg_main = (q * split.negative_main / current_a).min(2.0 * f * res.neg_so4);
                xi_pos = q_pos_main / (2.0 * f);
                xi_neg = q_neg_main / (2.0 * f);
                (charge_main_neg, charge_main_pos) = (q_neg_main, q_pos_main);
            }
        }
        let q = current_a * dt;
        match direction {
            Direction::Discharge => {
                // Negative: Pb + SO4 -> PbSO4. Positive: PbO2 + SO4 + 4H+ -> PbSO4 + 2 H2O.
                self.negative.take(Sp::Pb, xi_neg)?;
                self.negative.add(Sp::PbSO4, xi_neg);
                self.positive.take(Sp::PbO2, xi_pos)?;
                self.positive.add(Sp::PbSO4, xi_pos);
                self.acid.take(Sp::So4, xi_neg + xi_pos)?;
                self.acid.take(Sp::HPlus, 4.0 * xi_pos)?;
                self.acid.add(Sp::Water, 2.0 * xi_pos);
                // The negative plate's sulphate leaves 2 H+ behind in the acid per mol: charge.
                self.acid.add(Sp::HPlus, 0.0);
                run.consumed_xi += xi_pos;
                run.main_charge_c += charge_main_pos;
            }
            Direction::Charge => {
                // Positive: forming turns lead to sulphate, else PbSO4 + 2 H2O -> PbO2 + SO4 + 4H+.
                if split.positive_forming {
                    self.positive.take(Sp::Pb, xi_pos)?;
                    self.positive.add(Sp::PbSO4, xi_pos);
                    self.acid.take(Sp::So4, xi_pos)?;
                } else {
                    self.positive.take(Sp::PbSO4, xi_pos)?;
                    self.positive.add(Sp::PbO2, xi_pos);
                    self.acid.add(Sp::So4, xi_pos);
                    self.acid.add(Sp::HPlus, 4.0 * xi_pos);
                    self.acid.take(Sp::Water, 2.0 * xi_pos)?;
                }
                // Negative: PbSO4 + 2e- -> Pb + SO4^2-.
                self.negative.take(Sp::PbSO4, xi_neg)?;
                self.negative.add(Sp::Pb, xi_neg);
                self.acid.add(Sp::So4, xi_neg);
                // The rest of the charge makes gas: at the positive plate 2 H2O -> O2 + 4H+ + 4e-,
                // at the negative 2 H+ + 2e- -> H2.
                let q_o2 = q - charge_main_pos;
                let q_h2 = q - charge_main_neg;
                let o2 = q_o2 / (4.0 * f);
                let h2 = q_h2 / (2.0 * f);
                self.acid.add(Sp::HPlus, 4.0 * o2 - 2.0 * h2);
                self.acid.take(Sp::Water, 2.0 * o2)?;
                run.oxygen_mol += o2;
                run.hydrogen_mol += h2;
                run.main_charge_c += 0.5 * (charge_main_pos + charge_main_neg);
            }
        }
        // The two plates' electrons are the same charge: the acid stays neutral when the charge
        // each plate passes is the same. Round the small float residue away.
        let residue = charge_of(&self.acid);
        if residue.abs() > 1e-9 * (self.acid.get(Sp::Water) + 1.0) {
            return Err(Error::Balance("the acid lost its neutrality".into()));
        }
        self.cumulative_charge_c += q;
        self.elapsed_s += dt;
        run.run_s += dt;
        run.charge_c += q;
        let sign = match direction {
            Direction::Charge => 1.0,
            Direction::Discharge => -1.0,
        };
        run.work_j += sign * v.terminal_v * q;
        run.loss_j += match direction {
            Direction::Charge => (v.terminal_v - v.open_circuit_v).max(0.0) * q,
            Direction::Discharge => (v.open_circuit_v - v.terminal_v).max(0.0) * q,
        };
        if dt < dt_s {
            return Ok(Some(AccumulatorStop::Exhausted));
        }
        Ok(None)
    }

    /// Pass `current_a` for `duration_s` in `direction` with the cell held at
    /// `temperature_k`; stop at `limit_v` (a floor on discharge, a ceiling on charge) if
    /// one is given. Elements and charge are checked at the end.
    pub fn run(
        &mut self,
        direction: Direction,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        limit_v: Option<f64>,
        elements: &ElementTable,
    ) -> Result<AccumulatorRunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(current_a.is_finite() && current_a > 0.0 && current_a <= v.max_current_a) {
            return Err(Error::Range("current outside the model's range"));
        }
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range("run duration outside the model's range"));
        }
        if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
            return Err(Error::Range("temperature outside the accumulator's range"));
        }
        if let Some(l) = limit_v
            && !(l.is_finite() && l > 0.0 && l < 4.0)
        {
            return Err(Error::Input("voltage limit must be a cell voltage"));
        }
        let before_lots = self.lots();
        let before = (
            self.negative.clone(),
            self.positive.clone(),
            self.acid.clone(),
        );
        self.temperature_k = temperature_k;
        let acid_before = self.acid_truth(temperature_k)?;
        // What a discharge at this current can reach in all, and how much of the plates'
        // material is already spent (the cell's depth of discharge).
        let (accessible_xi, spent_xi) = match direction {
            Direction::Discharge => {
                let remaining = self.remaining_xi();
                let peak = self.charged_peak_xi.max(remaining);
                let u = self.utilisation(p, current_a)?;
                (u * peak, (peak - remaining).max(0.0))
            }
            Direction::Charge => (0.0, 0.0),
        };
        let x0 = if accessible_xi > 0.0 {
            (spent_xi / accessible_xi).min(1.0)
        } else {
            0.0
        };
        let start_voltage = self
            .voltage(current_a, direction, x0, temperature_k)
            .map(|x| x.0)?;
        let mut run = RunState {
            current_a,
            direction,
            temperature_k,
            limit_v,
            accessible_xi,
            consumed_xi: spent_xi,
            ..RunState::default()
        };
        let steps = ((duration_s / v.max_substep_s).ceil() as usize).clamp(1, v.max_steps);
        let dt = duration_s / steps as f64;
        let mut stopped = None;
        for _ in 0..steps {
            match self.advance(&mut run, dt) {
                Ok(None) => {}
                Ok(Some(stop)) => {
                    stopped = Some(stop);
                    break;
                }
                Err(Error::Range(_)) if run.run_s > 0.0 => {
                    stopped = Some(AccumulatorStop::AcidRange);
                    break;
                }
                Err(e) => {
                    (self.negative, self.positive, self.acid) = before;
                    return Err(e);
                }
            }
        }
        let end_voltage = {
            let x = if run.accessible_xi > 0.0 {
                run.consumed_xi / run.accessible_xi
            } else {
                0.0
            };
            self.voltage(current_a, direction, x, temperature_k)
                .map(|x| x.0)
                .unwrap_or(start_voltage)
        };
        let after_lots = self.lots();
        let mut gone = BTreeMap::new();
        if run.hydrogen_mol > 0.0 {
            gone.insert("H2".to_owned(), run.hydrogen_mol);
        }
        if run.oxygen_mol > 0.0 {
            gone.insert("O2".to_owned(), run.oxygen_mol);
        }
        check_conservation(
            &before_lots.iter().collect::<Vec<_>>(),
            &after_lots.iter().collect::<Vec<_>>(),
            &gone,
            "lead-acid run",
            elements,
        )?;
        let th = plate_thermo()?;
        let enthalpy = |inv: &Inv| {
            inv.get(Sp::PbSO4) * th.h_pbso4
                + inv.get(Sp::PbO2) * th.h_pbo2
                + inv.get(Sp::PbO) * th.h_pbo
                + inv.get(Sp::Water) * th.h_water
                + inv.get(Sp::So4) * th.h_so4
        };
        let h_before = enthalpy(&before.0) + enthalpy(&before.1) + enthalpy(&before.2);
        let h_after = enthalpy(&self.negative) + enthalpy(&self.positive) + enthalpy(&self.acid);
        let enthalpy_change_j = h_after - h_before;
        let gas_c = run.charge_c - run.main_charge_c;
        self.charged_peak_xi = self.charged_peak_xi.max(self.remaining_xi());
        self.last_gassing_share = if run.charge_c > 0.0 {
            gas_c.max(0.0) / run.charge_c
        } else {
            0.0
        };
        self.last_current_a = if run.run_s > 0.0 { current_a } else { 0.0 };
        Ok(AccumulatorRunReport {
            direction,
            run_s: run.run_s,
            stopped,
            charge_c: run.charge_c,
            start_voltage,
            end_voltage,
            work_j: run.work_j,
            loss_j: run.loss_j,
            enthalpy_change_j,
            hydrogen_mol: run.hydrogen_mol,
            oxygen_mol: run.oxygen_mol,
            gassing_share: self.last_gassing_share,
            acid_before,
            acid_after: self.acid_truth(temperature_k)?,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Potentials {
    negative: f64,
    positive: f64,
    hydrogen: f64,
    oxygen: f64,
}

#[derive(Debug, Default)]
struct RunState {
    current_a: f64,
    direction: Direction,
    temperature_k: f64,
    limit_v: Option<f64>,
    accessible_xi: f64,
    consumed_xi: f64,
    run_s: f64,
    charge_c: f64,
    main_charge_c: f64,
    work_j: f64,
    loss_j: f64,
    hydrogen_mol: f64,
    oxygen_mol: f64,
}
