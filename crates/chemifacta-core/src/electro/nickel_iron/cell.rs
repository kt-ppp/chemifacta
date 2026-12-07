//! The nickel-iron cell. Discharge: Fe + 2 Ni(OH)3 -> Fe(OH)2 + 2 Ni(OH)2; charge is the reverse,
//! and part of the charging current always makes oxygen at the nickel plate and hydrogen at the
//! iron plate. The electrolyte takes no part overall. Elements, charge and electric charge are kept
//! exactly; the cell is held at the temperature it is run at, and the heat it gives off closes the
//! energy balance.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::{Params, params},
    species::{HYDROXIDE_CAKE, Inv, NEGATIVE, POSITIVE, POTASH_LYE, Sp},
};
use crate::{
    electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT, thermo_298},
    element::ElementTable,
    metallurgy::{lot::Lot, nickel},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NickelIronDirection {
    #[default]
    Discharge,
    Charge,
}

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NickelIronStop {
    /// A plate has nothing left to give at this current.
    Exhausted,
    /// The terminal voltage reached the limit that was set.
    VoltageLimit,
    /// The potash left the range of the model (water lost as gas).
    ElectrolyteRange,
}

impl NickelIronStop {
    pub fn error(self) -> Error {
        match self {
            Self::Exhausted => Error::Range("the plates can give no more at this current"),
            Self::VoltageLimit => Error::Range("the cell is already at the voltage limit"),
            Self::ElectrolyteRange => Error::Range("the potash left the range of the model"),
        }
    }
}

/// The voltage of the cell at one moment and its parts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NickelIronVoltage {
    pub current_a: f64,
    pub direction: NickelIronDirection,
    pub terminal_v: f64,
    pub open_circuit_v: f64,
    pub nickel_overpotential_v: f64,
    pub iron_overpotential_v: f64,
    pub ohmic_v: f64,
    pub exhaustion_v: f64,
    pub gassing_v: f64,
    pub resistance_ohm: f64,
    /// Share of the charging current that goes into each plate's own reaction.
    pub nickel_main_share: f64,
    pub iron_main_share: f64,
}

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NickelIronRunReport {
    pub direction: NickelIronDirection,
    pub run_s: f64,
    pub stopped: Option<NickelIronStop>,
    /// Electric charge passed, C.
    pub charge_c: f64,
    pub start_voltage: NickelIronVoltage,
    pub end_voltage: NickelIronVoltage,
    /// Electrical work put in (positive on charge, negative on discharge), J.
    pub work_j: f64,
    /// Heat given to the surroundings, J: `work_j - enthalpy_change_j`.
    pub heat_j: f64,
    pub enthalpy_change_j: f64,
    pub hydrogen_mol: f64,
    pub oxygen_mol: f64,
    /// Share of the capacity of each plate that stands charged.
    pub nickel_filled: f64,
    pub iron_filled: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NickelIronCell {
    pub positive: Inv,
    pub negative: Inv,
    pub electrolyte: Inv,
    /// Share of metal and graphite in the positive solids, by mass, as it was made.
    pub conductor_share: f64,
    pub temperature_k: f64,
    pub elapsed_s: f64,
    pub cumulative_charge_c: f64,
    /// Gas came off during the last run.
    pub gassed: bool,
}

/// What may stand in the positive pockets: the hydroxides, the conductors and what a furnace
/// product brings with it (which takes no part [simplification]).
const POSITIVE_SPECIES: [Sp; 11] = [
    Sp::NickelHydroxide,
    Sp::NickelicHydroxide,
    Sp::Nickel,
    Sp::Graphite,
    Sp::NickelOxide,
    Sp::Heazlewoodite,
    Sp::Millerite,
    Sp::Troilite,
    Sp::Iron,
    Sp::Hematite,
    Sp::Quartz,
];
const NEGATIVE_SPECIES: [Sp; 2] = [Sp::Iron, Sp::FerrousHydroxide];
const ELECTROLYTE_SPECIES: [Sp; 3] = [Sp::Water, Sp::Potassium, Sp::Hydroxide];

/// Mass fraction of potash in the electrolyte.
fn potash_fraction(electrolyte: &Inv, elements: &ElementTable) -> Result<f64, Error> {
    let potash =
        electrolyte.kg_of(Sp::Potassium, elements)? + electrolyte.kg_of(Sp::Hydroxide, elements)?;
    Ok(potash / (potash + electrolyte.kg_of(Sp::Water, elements)?))
}

impl NickelIronCell {
    /// Fill the pockets: nickel hydroxide (or a used positive) with a conductor, iron, potash.
    pub fn new(
        hydroxide: &Lot,
        conductor: &Lot,
        iron: &Lot,
        electrolyte: &Lot,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        let p = params()?;
        for lot in [hydroxide, conductor, iron, electrolyte] {
            lot.validate(elements)?;
        }
        if hydroxide.material != HYDROXIDE_CAKE && hydroxide.material != POSITIVE {
            return Err(Error::Input("the positive is filled with nickel hydroxide"));
        }
        let metal = conductor.material == nickel::METAL_RECORD;
        if !metal && conductor.material != crate::electro::leclanche::species::CARBON {
            return Err(Error::Input("the conductor is nickel or graphite"));
        }
        if iron.material != NEGATIVE {
            return Err(Error::Input("the negative is filled with iron"));
        }
        if electrolyte.material != POTASH_LYE {
            return Err(Error::Input("the cell is filled with caustic potash"));
        }
        let mut positive = Inv::from_lot(hydroxide)?;
        for (sp, mol) in Inv::from_lot(conductor)?.0 {
            positive.add(sp, mol);
        }
        let nickel_active = positive.get(Sp::NickelHydroxide) + positive.get(Sp::NickelicHydroxide);
        if !positive.only(&POSITIVE_SPECIES) || nickel_active <= 0.0 {
            return Err(Error::Input("the positive is filled with nickel hydroxide"));
        }
        let negative = Inv::from_lot(iron)?;
        if !negative.only(&NEGATIVE_SPECIES)
            || negative.get(Sp::Iron) + negative.get(Sp::FerrousHydroxide) <= 0.0
        {
            return Err(Error::Input("the negative is filled with iron"));
        }
        let lye = Inv::from_lot(electrolyte)?;
        if !lye.only(&ELECTROLYTE_SPECIES) || lye.get(Sp::Water) <= 0.0 {
            return Err(Error::Input("the cell is filled with caustic potash"));
        }
        let (k, oh) = (lye.get(Sp::Potassium), lye.get(Sp::Hydroxide));
        if (k - oh).abs() > 1e-9 * (lye.get(Sp::Water) + 1.0) {
            return Err(Error::Balance(
                "the electrolyte is not electrically neutral".into(),
            ));
        }
        let v = &p.validity;
        if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
            return Err(Error::Range(
                "temperature outside the nickel-iron cell's range",
            ));
        }
        let potash = potash_fraction(&lye, elements)?;
        if !(potash >= v.minimum_potash_mass_fraction && potash <= v.maximum_potash_mass_fraction) {
            return Err(Error::Range("potash outside the model's range"));
        }
        let positive_kg = positive.mass_kg(elements)?;
        if lye.kg_of(Sp::Water, elements)? < v.minimum_water_per_positive * positive_kg {
            return Err(Error::Range(
                "there is not enough liquid to cover the plates",
            ));
        }
        let conductor_kg =
            positive.kg_of(Sp::Nickel, elements)? + positive.kg_of(Sp::Graphite, elements)?;
        Ok(Self {
            conductor_share: conductor_kg / positive_kg,
            positive,
            negative,
            electrolyte: lye,
            temperature_k,
            elapsed_s: 0.0,
            cumulative_charge_c: 0.0,
            gassed: false,
        })
    }

    /// The positive, the negative and the electrolyte as lots.
    pub fn lots(&self) -> [Lot; 3] {
        [
            self.positive.lot(POSITIVE, ""),
            self.negative.lot(NEGATIVE, ""),
            self.electrolyte.lot(POTASH_LYE, ""),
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

    /// Electrons the nickel plate can hold, mol.
    fn nickel_room(&self, p: &Params) -> f64 {
        p.chemistry.usable_nickel_share
            * (self.positive.get(Sp::NickelHydroxide) + self.positive.get(Sp::NickelicHydroxide))
    }

    /// Electrons the iron plate can hold, mol.
    fn iron_room(&self, p: &Params) -> f64 {
        2.0 * p.chemistry.usable_iron_share
            * (self.negative.get(Sp::Iron) + self.negative.get(Sp::FerrousHydroxide))
    }

    /// Electrons each plate can give now, mol: (nickel, iron).
    fn available(&self, p: &Params) -> (f64, f64) {
        let ni = self
            .positive
            .get(Sp::NickelicHydroxide)
            .min(self.nickel_room(p));
        let fe = (self.iron_room(p) - 2.0 * self.negative.get(Sp::FerrousHydroxide))
            .min(2.0 * self.negative.get(Sp::Iron))
            .max(0.0);
        (ni, fe)
    }

    /// Share of each plate's capacity that stands charged: (nickel, iron).
    pub fn filled(&self, p: &Params) -> (f64, f64) {
        let (ni, fe) = self.available(p);
        (ni / self.nickel_room(p), fe / self.iron_room(p))
    }

    /// Capacity of the cell (the smaller plate), ampere-hours.
    pub fn capacity_ah(&self) -> Result<f64, Error> {
        let p = params()?;
        Ok(self.nickel_room(p).min(self.iron_room(p)) * FARADAY_C_PER_MOL / 3600.0)
    }

    fn resistance(&self, p: &Params, capacity_ah: f64) -> f64 {
        let e = &p.electrodes;
        let conducting = (self.conductor_share - e.conductor_threshold_share).max(1e-3);
        e.resistance_ohm_ah / capacity_ah
            * ((e.conductor_reference_share - e.conductor_threshold_share) / conducting)
                .powf(e.conductor_exponent)
    }

    /// Voltage at `current_a` in `direction`; with no current, the open-circuit voltage, which the
    /// model has only while both plates hold a charge.
    pub fn voltage(
        &self,
        direction: NickelIronDirection,
        current_a: f64,
        temperature_k: f64,
    ) -> Result<NickelIronVoltage, Error> {
        let p = params()?;
        let e = &p.electrodes;
        let capacity = self.capacity_ah()?;
        let r = self.resistance(p, capacity);
        let emf = p.chemistry.emf_v;
        let (ni, fe) = self.filled(p);
        let mut out = NickelIronVoltage {
            current_a,
            direction,
            terminal_v: emf,
            open_circuit_v: emf,
            nickel_overpotential_v: 0.0,
            iron_overpotential_v: 0.0,
            ohmic_v: 0.0,
            exhaustion_v: 0.0,
            gassing_v: 0.0,
            resistance_ohm: r,
            nickel_main_share: 1.0,
            iron_main_share: 1.0,
        };
        if current_a <= 0.0 {
            if ni <= e.exhaustion_limit || fe <= e.exhaustion_limit {
                return Err(Error::Range(
                    "the model has no voltage for a cell that holds no charge",
                ));
            }
            return Ok(out);
        }
        let vt = GAS_CONSTANT * temperature_k / FARADAY_C_PER_MOL;
        let i0 = e.exchange_current_a_per_ah * capacity;
        let eta = 2.0 * vt * (current_a / (2.0 * i0)).asinh();
        out.nickel_overpotential_v = eta;
        out.iron_overpotential_v = eta;
        out.ohmic_v = current_a * r;
        match direction {
            NickelIronDirection::Discharge => {
                out.exhaustion_v =
                    -e.exhaustion_scale_v * ni.min(fe).clamp(e.exhaustion_limit, 1.0).ln();
                out.terminal_v = emf - 2.0 * eta - out.ohmic_v - out.exhaustion_v;
            }
            NickelIronDirection::Charge => {
                let share = |filled: f64| {
                    e.charge_share * (1.0 - filled.clamp(0.0, 1.0).powf(e.charge_share_exponent))
                };
                out.nickel_main_share = share(ni);
                out.iron_main_share = share(fe);
                out.gassing_v = e.gassing_rise_v
                    * (1.0 - 0.5 * (out.nickel_main_share + out.iron_main_share) / e.charge_share);
                out.terminal_v = emf + 2.0 * eta + out.ohmic_v + out.gassing_v;
            }
        }
        Ok(out)
    }

    /// Enthalpy of the cell's materials from their heats of formation, J.
    fn enthalpy(&self) -> Result<f64, Error> {
        let c = &params()?.chemistry;
        let t = thermo_298()?;
        Ok(
            self.positive.get(Sp::NickelHydroxide)
                * c.nickel_hydroxide_formation_enthalpy_j_per_mol
                + self.positive.get(Sp::NickelicHydroxide)
                    * c.nickelic_hydroxide_formation_enthalpy_j_per_mol
                + self.negative.get(Sp::FerrousHydroxide)
                    * c.ferrous_hydroxide_formation_enthalpy_j_per_mol
                + self.electrolyte.get(Sp::Water) * t.water_liquid.df_h_j
                + self.electrolyte.get(Sp::Hydroxide) * t.hydroxide_ion.df_h_j,
        )
    }

    /// Pass `q` mol of electrons out of the cell. Returns the electrons passed.
    fn discharge_by(&mut self, p: &Params, q: f64) -> Result<f64, Error> {
        let (ni, fe) = self.available(p);
        let q = q.min(ni).min(fe);
        self.positive.take(Sp::NickelicHydroxide, q)?;
        self.positive.add(Sp::NickelHydroxide, q);
        self.negative.take(Sp::Iron, 0.5 * q)?;
        self.negative.add(Sp::FerrousHydroxide, 0.5 * q);
        Ok(q)
    }

    /// Pass `q` mol of electrons into the cell. Returns (hydrogen, oxygen) given off, mol.
    fn charge_by(&mut self, p: &Params, q: f64, ni: f64, fe: f64) -> Result<(f64, f64), Error> {
        let to_nickel = (ni * q)
            .min(self.nickel_room(p) - self.positive.get(Sp::NickelicHydroxide))
            .min(self.positive.get(Sp::NickelHydroxide))
            .max(0.0);
        let to_iron = (fe * q)
            .min(2.0 * self.negative.get(Sp::FerrousHydroxide))
            .max(0.0);
        // Nickel plate: Ni(OH)2 + OH- -> Ni(OH)3 + e-; beside it 4 OH- -> O2 + 2 H2O + 4 e-.
        let oxygen_electrons = q - to_nickel;
        self.positive.take(Sp::NickelHydroxide, to_nickel)?;
        self.positive.add(Sp::NickelicHydroxide, to_nickel);
        // Iron plate: Fe(OH)2 + 2 e- -> Fe + 2 OH-; beside it 2 H2O + 2 e- -> H2 + 2 OH-.
        let hydrogen_electrons = q - to_iron;
        self.negative.take(Sp::FerrousHydroxide, 0.5 * to_iron)?;
        self.negative.add(Sp::Iron, 0.5 * to_iron);
        // The hydroxide ions made at the iron plate are used at the nickel plate.
        self.electrolyte.add(Sp::Water, 0.5 * oxygen_electrons);
        self.electrolyte.take(Sp::Water, hydrogen_electrons)?;
        Ok((0.5 * hydrogen_electrons, 0.25 * oxygen_electrons))
    }

    /// Charge or discharge at `current_a` for `duration_s` at `temperature_k`. A run stops early at
    /// the voltage limit, or when the plates or the potash allow no more.
    pub fn run(
        &mut self,
        direction: NickelIronDirection,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        limit_v: Option<f64>,
        elements: &ElementTable,
    ) -> Result<NickelIronRunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
            return Err(Error::Range(
                "temperature outside the nickel-iron cell's range",
            ));
        }
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range(
                "duration outside the nickel-iron cell's range",
            ));
        }
        let capacity = self.capacity_ah()?;
        let per_hour = match direction {
            NickelIronDirection::Discharge => v.maximum_discharge_per_hour,
            NickelIronDirection::Charge => v.maximum_charge_per_hour,
        };
        if !(current_a.is_finite()
            && current_a > 0.0
            && current_a <= per_hour * capacity * (1.0 + 1e-9))
        {
            return Err(Error::Range("current outside the nickel-iron cell's range"));
        }
        if let Some(limit) = limit_v
            && !(limit.is_finite() && limit >= 0.0)
        {
            return Err(Error::Input("the voltage limit must be a number"));
        }
        self.temperature_k = temperature_k;
        let start = self.voltage(direction, current_a, temperature_k)?;
        let before = self.enthalpy()?;
        let capacity_electrons = capacity * 3600.0 / FARADAY_C_PER_MOL;
        // At most 1 % of the capacity per step.
        let step = v
            .max_substep_s
            .min(0.01 * capacity_electrons * FARADAY_C_PER_MOL / current_a);
        let (mut t, mut charge, mut work, mut hydrogen, mut oxygen) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut stopped = None;
        while duration_s - t > 1e-9 {
            let now = self.voltage(direction, current_a, temperature_k)?;
            let potash = potash_fraction(&self.electrolyte, elements)?;
            stopped = match direction {
                NickelIronDirection::Discharge => {
                    let (ni, fe) = self.filled(p);
                    if limit_v.is_some_and(|limit| now.terminal_v <= limit) {
                        Some(NickelIronStop::VoltageLimit)
                    } else if ni.min(fe) <= p.electrodes.exhaustion_limit || now.terminal_v <= 0.0 {
                        Some(NickelIronStop::Exhausted)
                    } else {
                        None
                    }
                }
                NickelIronDirection::Charge => {
                    if limit_v.is_some_and(|limit| now.terminal_v >= limit) {
                        Some(NickelIronStop::VoltageLimit)
                    } else if potash > v.maximum_potash_mass_fraction {
                        Some(NickelIronStop::ElectrolyteRange)
                    } else {
                        None
                    }
                }
            };
            if stopped.is_some() {
                break;
            }
            let dt = step.min(duration_s - t);
            let q = current_a * dt / FARADAY_C_PER_MOL;
            let passed = match direction {
                NickelIronDirection::Discharge => self.discharge_by(p, q)?,
                NickelIronDirection::Charge => {
                    let (h2, o2) =
                        self.charge_by(p, q, now.nickel_main_share, now.iron_main_share)?;
                    hydrogen += h2;
                    oxygen += o2;
                    q
                }
            };
            let coulombs = passed * FARADAY_C_PER_MOL;
            charge += coulombs;
            work += match direction {
                NickelIronDirection::Discharge => -now.terminal_v * coulombs,
                NickelIronDirection::Charge => now.terminal_v * coulombs,
            };
            t += coulombs / current_a;
            if passed < q * (1.0 - 1e-9) {
                stopped = Some(NickelIronStop::Exhausted);
                break;
            }
        }
        self.elapsed_s += t;
        self.cumulative_charge_c += charge;
        self.gassed = hydrogen + oxygen > 1e-6;
        let enthalpy = self.enthalpy()? - before;
        let end = self.voltage(direction, current_a, temperature_k)?;
        let (ni, fe) = self.filled(p);
        Ok(NickelIronRunReport {
            direction,
            run_s: t,
            stopped,
            charge_c: charge,
            start_voltage: start,
            end_voltage: end,
            work_j: work,
            heat_j: work - enthalpy,
            enthalpy_change_j: enthalpy,
            hydrogen_mol: hydrogen,
            oxygen_mol: oxygen,
            nickel_filled: ni,
            iron_filled: fe,
        })
    }
}
