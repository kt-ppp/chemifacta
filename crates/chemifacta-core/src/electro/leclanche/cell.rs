//! The Leclanche cell. Discharge: Zn + 2 MnO2 + 2 NH4+ + 2 Cl- -> Mn2O3 + H2O + ZnCl2.2NH3. Beside it,
//! zinc dissolves without giving current (local action): Zn + 2 NH4+ + 2 Cl- -> ZnCl2.2NH3 + H2.
//! The reduced oxide gathers at the surface of the grains under load and spreads inward at rest, so a
//! rested cell recovers. Elements, charge and electric charge are kept exactly; the cell is held at
//! the temperature it is run at, and the heat it gives off closes the energy balance.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::{Params, params},
    species::{CARBON, DEPOLARIZER, Inv, LIQUOR, MANGANESE_ORE, PASTE, Sp, ZINC_CAN},
    thermo::dry_cell_thermo,
};
use crate::{
    electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT, REFERENCE_K},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DryCellStop {
    /// The oxide at the surface of the grains is used up at this load.
    Exhausted,
    /// The sal ammoniac of the paste is used up.
    ElectrolyteSpent,
    /// The zinc of the can is used up.
    ZincConsumed,
    /// The terminal voltage reached the limit that was set.
    VoltageLimit,
}

impl DryCellStop {
    pub fn error(self) -> Error {
        match self {
            Self::Exhausted => Error::Range("the cell can give no more at this load"),
            Self::ElectrolyteSpent => Error::Range("the sal ammoniac of the cell is used up"),
            Self::ZincConsumed => Error::Range("the zinc of the cell is used up"),
            Self::VoltageLimit => Error::Range("the cell is already at the voltage limit"),
        }
    }
}

/// The voltage of the cell at one moment and its parts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DryCellVoltage {
    pub current_a: f64,
    pub terminal_v: f64,
    pub open_circuit_v: f64,
    pub zinc_overpotential_v: f64,
    pub manganese_overpotential_v: f64,
    pub ohmic_v: f64,
    pub exhaustion_v: f64,
    pub resistance_ohm: f64,
}

/// Result of one run or rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryCellRunReport {
    /// External resistance, ohm; `None` is open circuit.
    pub load_ohm: Option<f64>,
    pub run_s: f64,
    pub stopped: Option<DryCellStop>,
    /// Electric charge passed through the load, C.
    pub charge_c: f64,
    pub start_voltage: DryCellVoltage,
    pub end_voltage: DryCellVoltage,
    /// Electrical work delivered to the load, J.
    pub work_j: f64,
    /// Heat given to the surroundings, J: `-enthalpy_change_j - work_j`.
    pub heat_j: f64,
    pub enthalpy_change_j: f64,
    /// Zinc used by the current and by local action, mol.
    pub zinc_current_mol: f64,
    pub zinc_local_action_mol: f64,
    pub hydrogen_mol: f64,
    /// Share of the usable oxide reduced at the surface and in the grains.
    pub surface_reduced: f64,
    pub bulk_reduced: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryCell {
    pub zinc: Inv,
    pub mix: Inv,
    pub paste: Inv,
    /// Manganese(IV) a discharge can reach, mol of electrons.
    pub usable_mol: f64,
    /// Reduced oxide at the surface and in the grains, mol of electrons.
    pub surface_mol: f64,
    pub bulk_mol: f64,
    /// Share of carbon and of iron in the dry mix as it was made, by mass.
    pub carbon_share: f64,
    pub iron_share: f64,
    /// Zinc of the can when it was made, mol.
    pub initial_zinc_mol: f64,
    pub temperature_k: f64,
    pub elapsed_s: f64,
    pub cumulative_charge_c: f64,
    /// Gas came off during the last run.
    pub gassed: bool,
}

const MIX_SPECIES: [Sp; 5] = [Sp::MnO2, Sp::Mn2O3, Sp::Carbon, Sp::Quartz, Sp::Hematite];
const PASTE_SPECIES: [Sp; 5] = [
    Sp::Water,
    Sp::Ammonium,
    Sp::Chloride,
    Sp::ZincIon,
    Sp::Diammine,
];

/// Solve `f(x) = 0` for decreasing `f` on `[lo, hi]` by bisection.
fn bisect_down(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

impl DryCell {
    /// Pack a cell: the zinc can, the ore (or a used mix) with carbon, and the liquid.
    pub fn new(
        zinc: &Lot,
        ore: &Lot,
        carbon: &Lot,
        liquid: &Lot,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        let p = params()?;
        for lot in [zinc, ore, carbon, liquid] {
            lot.validate(elements)?;
        }
        if zinc.material != ZINC_CAN {
            return Err(Error::Input("the can is made of zinc"));
        }
        if ore.material != MANGANESE_ORE && ore.material != DEPOLARIZER {
            return Err(Error::Input("the mix is made from a manganese ore"));
        }
        if carbon.material != CARBON {
            return Err(Error::Input("the mix needs ground carbon"));
        }
        if liquid.material != LIQUOR && liquid.material != PASTE {
            return Err(Error::Input("the cell needs a sal ammoniac liquid"));
        }
        let zinc_inv = Inv::from_lot(zinc)?;
        if !zinc_inv.only(&[Sp::Zn]) || zinc_inv.get(Sp::Zn) <= 0.0 {
            return Err(Error::Input("the can is made of zinc"));
        }
        let mut mix = Inv::from_lot(ore)?;
        for (sp, mol) in Inv::from_lot(carbon)?.0 {
            mix.add(sp, mol);
        }
        if !mix.only(&MIX_SPECIES) || mix.get(Sp::MnO2) <= 0.0 {
            return Err(Error::Input("the mix needs manganese dioxide"));
        }
        let paste = Inv::from_lot(liquid)?;
        if !paste.only(&PASTE_SPECIES) || paste.get(Sp::Water) <= 0.0 {
            return Err(Error::Input("the cell needs a sal ammoniac liquid"));
        }
        let charge =
            paste.get(Sp::Ammonium) + 2.0 * paste.get(Sp::ZincIon) - paste.get(Sp::Chloride);
        if charge.abs() > 1e-9 * (paste.get(Sp::Water) + 1.0) {
            return Err(Error::Balance(
                "the liquid is not electrically neutral".into(),
            ));
        }
        let v = &p.validity;
        if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
            return Err(Error::Range("temperature outside the dry cell's range"));
        }
        let water_kg = paste.kg_of(Sp::Water, elements)?;
        let ammonium = paste.get(Sp::Ammonium) / water_kg;
        if !(ammonium >= v.minimum_ammonium_molality && ammonium <= v.maximum_ammonium_molality) {
            return Err(Error::Range("sal ammoniac outside the model's range"));
        }
        if paste.get(Sp::ZincIon) / water_kg > v.maximum_zinc_molality {
            return Err(Error::Range("zinc chloride outside the model's range"));
        }
        let dry_kg = mix.mass_kg(elements)?;
        if water_kg < v.minimum_water_per_dry_mix * dry_kg {
            return Err(Error::Range("there is not enough liquid to wet the mix"));
        }
        let carbon_share = mix.kg_of(Sp::Carbon, elements)? / dry_kg;
        // Iron of the hematite, by mass of the dry mix.
        let iron_share = 2.0 * mix.get(Sp::Hematite) * crate::electro::fm("Fe", elements)? / dry_kg;
        // A used mix keeps the reduction it already has.
        let reduced = 2.0 * mix.get(Sp::Mn2O3);
        let usable = p.electrodes.usable_manganese_share * (mix.get(Sp::MnO2) + reduced);
        let reduced = reduced.min(usable);
        let surface = p.electrodes.surface_share * reduced;
        Ok(Self {
            initial_zinc_mol: zinc_inv.get(Sp::Zn),
            zinc: zinc_inv,
            mix,
            paste,
            usable_mol: usable,
            surface_mol: surface,
            bulk_mol: reduced - surface,
            carbon_share,
            iron_share,
            temperature_k,
            elapsed_s: 0.0,
            cumulative_charge_c: 0.0,
            gassed: false,
        })
    }

    /// The can, the mix and the paste as lots.
    pub fn lots(&self) -> [Lot; 3] {
        [
            self.zinc.lot(ZINC_CAN, ""),
            self.mix.lot(DEPOLARIZER, ""),
            self.paste.lot(PASTE, ""),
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

    fn water_kg(&self, elements: &ElementTable) -> Result<f64, Error> {
        self.paste.kg_of(Sp::Water, elements)
    }

    /// Share of the usable oxide reduced at the surface of the grains.
    pub fn surface_reduced(&self, p: &Params) -> f64 {
        self.surface_mol / (p.electrodes.surface_share * self.usable_mol)
    }

    /// Share of the usable oxide reduced inside the grains.
    pub fn bulk_reduced(&self, p: &Params) -> f64 {
        self.bulk_mol / ((1.0 - p.electrodes.surface_share) * self.usable_mol)
    }

    /// Ohmic resistance of the lining and the mix, ohm.
    fn resistance(&self, p: &Params, ammonium_molality: f64) -> f64 {
        let e = &p.electrodes;
        let kappa = e.paste_conductivity_s_per_m * ammonium_molality
            / p.chemistry.paste_ph_reference_ammonium_molality;
        let conducting = (self.carbon_share - e.carbon_threshold_share).max(1e-3);
        let resistivity = e.mix_resistivity_ohm_m
            * ((e.carbon_reference_share - e.carbon_threshold_share) / conducting)
                .powf(e.carbon_exponent);
        (e.lining_thickness_m / kappa.max(1e-3) + resistivity * e.mix_thickness_m) / e.zinc_area_m2
    }

    /// Open-circuit voltage, V.
    pub fn open_circuit_voltage(
        &self,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<f64, Error> {
        let p = params()?;
        let c = &p.chemistry;
        let water = self.water_kg(elements)?;
        let ammonium = (self.paste.get(Sp::Ammonium) / water).max(1e-6);
        let zinc = (self.paste.get(Sp::ZincIon) / water).max(c.zinc_activity_floor);
        let ph = c.paste_ph - 0.5 * (ammonium / c.paste_ph_reference_ammonium_molality).log10();
        let vt = GAS_CONSTANT * temperature_k / FARADAY_C_PER_MOL;
        Ok(dry_cell_thermo()?.e0_at(temperature_k)
            - 0.5 * vt * zinc.ln()
            - vt * std::f64::consts::LN_10 * ph
            - p.electrodes.reduced_surface_drop_v * self.surface_reduced(p).min(1.0))
    }

    /// Voltage and current into `load_ohm` (`None`: open circuit).
    pub fn voltage(
        &self,
        load_ohm: Option<f64>,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<DryCellVoltage, Error> {
        let p = params()?;
        let e = &p.electrodes;
        let open = self.open_circuit_voltage(temperature_k, elements)?;
        let ammonium = self.paste.get(Sp::Ammonium) / self.water_kg(elements)?;
        let r = self.resistance(p, ammonium);
        let vt = GAS_CONSTANT * temperature_k / FARADAY_C_PER_MOL;
        let surface = self.surface_reduced(p).min(1.0 - 1e-9);
        let exhaustion = -e.exhaustion_scale_v * (1.0 - surface).ln();
        let at = |current: f64| {
            let i0_zn = e.zinc_exchange_current_a_per_m2 * e.zinc_area_m2;
            let i0_mn = e.manganese_exchange_current_a_per_m2
                * e.zinc_area_m2
                * (1.0 - surface).max(e.minimum_area_share);
            let zn = 2.0 * vt * (current / (2.0 * i0_zn)).asinh();
            let mn = 2.0 * vt * (current / (2.0 * i0_mn)).asinh();
            (zn, mn, open - zn - mn - current * r - exhaustion)
        };
        let Some(load) = load_ohm else {
            return Ok(DryCellVoltage {
                current_a: 0.0,
                terminal_v: open,
                open_circuit_v: open,
                zinc_overpotential_v: 0.0,
                manganese_overpotential_v: 0.0,
                ohmic_v: 0.0,
                exhaustion_v: 0.0,
                resistance_ohm: r,
            });
        };
        let current = if open - exhaustion > 0.0 {
            bisect_down(0.0, open / load, |i| at(i).2 - i * load)
        } else {
            0.0
        };
        let (zn, mn, _) = at(current);
        Ok(DryCellVoltage {
            current_a: current,
            terminal_v: current * load,
            open_circuit_v: open,
            zinc_overpotential_v: zn,
            manganese_overpotential_v: mn,
            ohmic_v: current * r,
            exhaustion_v: exhaustion,
            resistance_ohm: r,
        })
    }

    /// Zinc lost to local action per second, mol.
    fn local_action_rate(&self, p: &Params, temperature_k: f64) -> f64 {
        let a = &p.local_action;
        let arrhenius = (-a.activation_j_per_mol / GAS_CONSTANT
            * (1.0 / temperature_k - 1.0 / REFERENCE_K))
            .exp();
        a.base_mol_per_m2_s
            * p.electrodes.zinc_area_m2
            * (1.0 + a.iron_factor_per_mass_fraction * self.iron_share)
            * arrhenius
    }

    /// Zinc dissolved without current in `dt`, within what the can and the paste hold.
    fn apply_local_action(
        &mut self,
        p: &Params,
        dt: f64,
        temperature_k: f64,
    ) -> Result<f64, Error> {
        let mol = (self.local_action_rate(p, temperature_k) * dt)
            .min(self.zinc.get(Sp::Zn))
            .min(0.5 * self.paste.get(Sp::Ammonium))
            .max(0.0);
        self.zinc.take(Sp::Zn, mol)?;
        self.paste.take(Sp::Ammonium, 2.0 * mol)?;
        self.paste.take(Sp::Chloride, 2.0 * mol)?;
        self.paste.add(Sp::Diammine, mol);
        Ok(mol)
    }

    /// The cell reaction to the extent `xi` (mol of zinc).
    fn apply_discharge(&mut self, xi: f64) -> Result<(), Error> {
        self.zinc.take(Sp::Zn, xi)?;
        self.mix.take(Sp::MnO2, 2.0 * xi)?;
        self.mix.add(Sp::Mn2O3, xi);
        self.paste.take(Sp::Ammonium, 2.0 * xi)?;
        self.paste.take(Sp::Chloride, 2.0 * xi)?;
        self.paste.add(Sp::Water, xi);
        self.paste.add(Sp::Diammine, xi);
        Ok(())
    }

    /// Take `electrons` (mol) into the grain surfaces at a steady rate over `dt` and let the
    /// surface and the inside even out (the exact solution for a steady current).
    fn spread(&mut self, p: &Params, electrons: f64, dt: f64) {
        let fs = p.electrodes.surface_share;
        let tau = p.electrodes.recovery_time_s;
        let difference = self.surface_reduced(p) - self.bulk_reduced(p);
        let decay = (-dt / tau).exp();
        let mean = (self.surface_mol + self.bulk_mol + electrons) / self.usable_mol;
        let driven = if dt > 0.0 {
            electrons / (fs * self.usable_mol) * tau / dt * (1.0 - decay)
        } else {
            0.0
        };
        let difference = difference * decay + driven;
        let total = self.surface_mol + self.bulk_mol + electrons;
        self.surface_mol =
            (fs * self.usable_mol * (mean + (1.0 - fs) * difference)).clamp(0.0, total);
        self.bulk_mol = total - self.surface_mol;
    }

    /// Discharge through `load_ohm`, or rest on open circuit (`None`), for `duration_s` at
    /// `temperature_k`. A run stops early at the cut-off voltage or when the cell can give no more.
    pub fn run(
        &mut self,
        load_ohm: Option<f64>,
        duration_s: f64,
        temperature_k: f64,
        cutoff_v: Option<f64>,
        elements: &ElementTable,
    ) -> Result<DryCellRunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(temperature_k >= v.minimum_k && temperature_k <= v.maximum_k) {
            return Err(Error::Range("temperature outside the dry cell's range"));
        }
        if !(duration_s.is_finite() && duration_s >= 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range("duration outside the dry cell's range"));
        }
        if let Some(load) = load_ohm {
            if !(load >= v.minimum_load_ohm && load <= v.maximum_load_ohm) {
                return Err(Error::Range("load outside the dry cell's range"));
            }
            if duration_s <= 0.0 {
                return Err(Error::Input("a discharge needs a duration"));
            }
        }
        if let Some(cut) = cutoff_v
            && (load_ohm.is_none() || !(cut.is_finite() && cut >= 0.0))
        {
            return Err(Error::Input("a cut-off voltage belongs to a discharge"));
        }
        let thermo = dry_cell_thermo()?;
        self.temperature_k = temperature_k;
        let start = self.voltage(load_ohm, temperature_k, elements)?;
        let (mut t, mut charge, mut work, mut zinc_current, mut zinc_local) =
            (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut stopped = None;
        if let Some(load) = load_ohm {
            let substep = v.max_substep_s.max(duration_s / 20_000.0);
            let mut steps = 0;
            while duration_s - t > 1e-9 {
                let now = self.voltage(Some(load), temperature_k, elements)?;
                let ammonium = self.paste.get(Sp::Ammonium) / self.water_kg(elements)?;
                let usable_left = self.usable_mol - self.surface_mol - self.bulk_mol;
                stopped = if cutoff_v.is_some_and(|cut| now.terminal_v <= cut) {
                    Some(DryCellStop::VoltageLimit)
                } else if self.zinc.get(Sp::Zn) <= 1e-6 * self.initial_zinc_mol {
                    Some(DryCellStop::ZincConsumed)
                } else if ammonium <= v.spent_ammonium_molality {
                    Some(DryCellStop::ElectrolyteSpent)
                } else if self.surface_reduced(p) >= p.electrodes.exhaustion_limit
                    || usable_left <= 1e-9 * self.usable_mol
                    || now.current_a <= 1e-9
                {
                    Some(DryCellStop::Exhausted)
                } else {
                    None
                };
                if stopped.is_some() {
                    break;
                }
                steps += 1;
                if steps > v.max_steps {
                    return Err(Error::Range("the run is too long for one operation"));
                }
                let current = now.current_a;
                // At most 1 % of the surface's oxide per step, and no more than what is left.
                let dt = substep
                    .min(duration_s - t)
                    .min(
                        0.01 * p.electrodes.surface_share * self.usable_mol * FARADAY_C_PER_MOL
                            / current,
                    )
                    .min(usable_left * FARADAY_C_PER_MOL / current)
                    .min(2.0 * FARADAY_C_PER_MOL * self.zinc.get(Sp::Zn) / current)
                    .min(FARADAY_C_PER_MOL * self.paste.get(Sp::Ammonium) / current)
                    .min(FARADAY_C_PER_MOL * self.mix.get(Sp::MnO2) / current);
                let xi = (current * dt / (2.0 * FARADAY_C_PER_MOL))
                    .min(self.zinc.get(Sp::Zn))
                    .min(0.5 * self.paste.get(Sp::Ammonium))
                    .min(0.5 * self.mix.get(Sp::MnO2));
                self.apply_discharge(xi)?;
                self.spread(p, 2.0 * xi, dt);
                zinc_current += xi;
                zinc_local += self.apply_local_action(p, dt, temperature_k)?;
                charge += 2.0 * xi * FARADAY_C_PER_MOL;
                work += now.terminal_v * 2.0 * xi * FARADAY_C_PER_MOL;
                t += dt;
            }
        } else {
            zinc_local = self.apply_local_action(p, duration_s, temperature_k)?;
            self.spread(p, 0.0, duration_s);
            t = duration_s;
        }
        self.elapsed_s += t;
        self.cumulative_charge_c += charge;
        self.gassed = zinc_local > 1e-6;
        let end = self.voltage(load_ohm, temperature_k, elements)?;
        let enthalpy = zinc_current * thermo.cell_reaction_j + zinc_local * thermo.local_action_j;
        Ok(DryCellRunReport {
            load_ohm,
            run_s: t,
            stopped,
            charge_c: charge,
            start_voltage: start,
            end_voltage: end,
            work_j: work,
            heat_j: -enthalpy - work,
            enthalpy_change_j: enthalpy,
            zinc_current_mol: zinc_current,
            zinc_local_action_mol: zinc_local,
            hydrogen_mol: zinc_local,
            surface_reduced: self.surface_reduced(p),
            bulk_reduced: self.bulk_reduced(p),
        })
    }
}
