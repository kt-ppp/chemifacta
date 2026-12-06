//! The aluminium cell: a bath of molten fluorides with alumina dissolved in it, a carbon
//! anode that burns away and a pad of liquid metal on the cathode. Alumina is split into
//! aluminium and carbon dioxide by the current; some of the metal dissolves in the bath and
//! is burnt again by the anode gas (which is why not all of the charge makes metal). The
//! voltage is the sum of the reversible voltage (USGS thermodata, activity of the dissolved
//! alumina), the overpotentials at the two electrodes, the drop in the bath (measured
//! conductivity) and in the bubble layer, and the leads. The temperature follows from an
//! enthalpy balance of everything in the cell; the fume carries away a little of the
//! fluorides. Elements, charge and energy are kept.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    bath::{Composition, check_range, composition, conductivity_s_per_m, liquidus_k},
    params::{Params, params},
    species::{ALUMINIUM_INGOT, CARBON_ANODE, Inv, SMELTER_BATH, Sp},
    thermo::{co_enthalpy, co2_enthalpy, reversible_voltage, species_enthalpy},
};
use crate::{
    electro::{Error, FARADAY_C_PER_MOL, GAS_CONSTANT, check_conservation},
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmelterStop {
    /// The dissolved alumina fell below the level at which the anode is still wetted.
    AnodeEffect,
    /// The bath cooled to its liquidus.
    Frozen,
    /// The bath rose above the temperatures the model has data for.
    TooHot,
    /// The anode carbon was used up.
    AnodeConsumed,
    /// The cryolite ratio left the range of the data (the fume raised it).
    RatioRange,
}

impl SmelterStop {
    pub fn error(self) -> Error {
        match self {
            Self::AnodeEffect => Error::Range("the bath has too little dissolved alumina"),
            Self::Frozen => Error::Range("the bath is not molten"),
            Self::TooHot => Error::Range("the bath is above the model's temperature range"),
            Self::AnodeConsumed => Error::Range("the anode is used up"),
            Self::RatioRange => Error::Range("the cryolite ratio left the bath model's range"),
        }
    }
}

/// The voltage of the cell at one moment and its parts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SmelterVoltage {
    pub current_a: f64,
    pub terminal_v: f64,
    pub reversible_v: f64,
    pub anode_overpotential_v: f64,
    pub cathode_overpotential_v: f64,
    pub bubble_v: f64,
    pub bath_ohmic_v: f64,
    pub external_v: f64,
    /// The jump of an anode effect (0 when the cell is running normally).
    pub anode_effect_v: f64,
    pub bath_resistance_ohm: f64,
    pub anode_current_density_a_m2: f64,
    pub alumina_activity: f64,
}

/// The bath as it is (backend truth).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BathTruth {
    pub composition: Composition,
    pub liquidus_k: f64,
    /// Specific conductivity, S/m (`None` when the cell is outside the data's temperatures).
    pub conductivity_s_per_m: Option<f64>,
    pub molten: bool,
}

/// Result of heating the cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmelterHeatReport {
    pub start_k: f64,
    pub end_k: f64,
    pub reached: bool,
    pub elapsed_s: f64,
    pub furnace_j: f64,
    pub loss_j: f64,
    pub enthalpy_change_j: f64,
    pub energy_residual_j: f64,
}

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmelterRunReport {
    pub run_s: f64,
    pub stopped: Option<SmelterStop>,
    pub current_a: f64,
    /// Electric charge passed, C.
    pub charge_c: f64,
    pub start_voltage: Option<SmelterVoltage>,
    pub end_voltage: Option<SmelterVoltage>,
    pub start_k: f64,
    pub end_k: f64,
    /// Electrical work, J; furnace heat, J; heat lost to the room, J.
    pub work_j: f64,
    pub furnace_j: f64,
    pub loss_j: f64,
    /// Change of the enthalpy of the cell's contents plus the enthalpy of what left as gas
    /// and fume, J.
    pub enthalpy_change_j: f64,
    /// Work and furnace heat less loss less the enthalpy change: zero up to the temperature solver.
    pub energy_residual_j: f64,
    /// Metal made net, mol; metal burnt again, mol.
    pub aluminium_mol: f64,
    pub reoxidised_mol: f64,
    pub carbon_dioxide_mol: f64,
    pub carbon_monoxide_mol: f64,
    pub carbon_mol: f64,
    pub alumina_mol: f64,
    pub fume_mol: f64,
    /// Share of the charge that made metal.
    pub current_efficiency: f64,
    /// Electrical work per kilogram of metal, kWh/kg (None when no metal was made).
    pub specific_energy_kwh_per_kg: Option<f64>,
    pub bath_before: BathTruth,
    pub bath_after: BathTruth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmelterCell {
    /// NaF, AlF3, CaF2 and Al2O3 (cryolite is held as 3 NaF + AlF3).
    pub bath: Inv,
    pub metal_mol: f64,
    pub anode_mol: f64,
    /// The carbon of the crucible: it warms with the cell and takes no part otherwise.
    pub crucible_mol: f64,
    pub gap_m: f64,
    pub temperature_k: f64,
    pub cumulative_charge_c: f64,
    pub elapsed_s: f64,
    pub last_current_a: f64,
    pub last_anode_effect: bool,
}

#[derive(Debug, Default)]
struct RunState {
    run_s: f64,
    charge_c: f64,
    work_j: f64,
    furnace_j: f64,
    loss_j: f64,
    gone_h_j: f64,
    al_mol: f64,
    reox_mol: f64,
    co2_mol: f64,
    co_mol: f64,
    c_mol: f64,
    alumina_mol: f64,
    fume_mol: f64,
}

fn bisect_t(lo: f64, hi: f64, f: impl Fn(f64) -> Result<f64, Error>) -> Result<f64, Error> {
    let (mut lo, mut hi) = (lo, hi);
    if f(lo)? > 0.0 || f(hi)? < 0.0 {
        return Err(Error::Range("the temperature left the range of the tables"));
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid)? > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

impl SmelterCell {
    pub fn new(
        bath: &Lot,
        anode: &Lot,
        gap_m: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        let p = params()?;
        for lot in [bath, anode] {
            lot.validate(elements)?;
        }
        if bath.material != SMELTER_BATH {
            return Err(Error::Input("the bath is a mixed smelter bath"));
        }
        if anode.material != CARBON_ANODE {
            return Err(Error::Input("the anode is a carbon anode"));
        }
        let mut inv = Inv::from_lot(bath)?;
        if inv.get(Sp::Carbon) > 0.0 || inv.get(Sp::Al) > 0.0 {
            return Err(Error::Input("the bath is made from fluorides and alumina"));
        }
        let cryolite = inv.get(Sp::Cryolite);
        inv.0.remove(&Sp::Cryolite);
        inv.add(Sp::NaF, 3.0 * cryolite);
        inv.add(Sp::AlF3, cryolite);
        check_range(&composition(&inv, elements)?)?;
        let anode_inv = Inv::from_lot(anode)?;
        if anode_inv
            .0
            .iter()
            .any(|(s, n)| *s != Sp::Carbon && *n > 0.0)
        {
            return Err(Error::Input("an anode is carbon"));
        }
        let anode_mol = anode_inv.get(Sp::Carbon);
        if anode_mol * Sp::Carbon.kg_per_mol(elements)? < p.bench.minimum_anode_kg {
            return Err(Error::Range("the anode is too small"));
        }
        if !(gap_m.is_finite() && gap_m >= p.bench.minimum_gap_m && gap_m <= p.bench.maximum_gap_m)
        {
            return Err(Error::Range("anode gap outside the cell's range"));
        }
        Ok(Self {
            bath: inv,
            metal_mol: 0.0,
            anode_mol,
            crucible_mol: p.thermal.crucible_carbon_kg / Sp::Carbon.kg_per_mol(elements)?,
            gap_m,
            temperature_k: p.thermal.ambient_k,
            cumulative_charge_c: 0.0,
            elapsed_s: 0.0,
            last_current_a: 0.0,
            last_anode_effect: false,
        })
    }

    pub fn composition(&self, elements: &ElementTable) -> Result<Composition, Error> {
        composition(&self.bath, elements)
    }

    /// The bath is molten (at or above its liquidus plus the margin).
    pub fn is_molten(&self, elements: &ElementTable) -> Result<bool, Error> {
        let c = composition(&self.bath, elements)?;
        Ok(self.temperature_k >= liquidus_k(&c)? + params()?.bath.molten_margin_k)
    }

    pub fn bath_truth(&self, elements: &ElementTable) -> Result<BathTruth, Error> {
        let c = composition(&self.bath, elements)?;
        let t_liq = liquidus_k(&c)?;
        Ok(BathTruth {
            composition: c,
            liquidus_k: t_liq,
            conductivity_s_per_m: conductivity_s_per_m(&c, self.temperature_k).ok(),
            molten: self.temperature_k >= t_liq + params()?.bath.molten_margin_k,
        })
    }

    /// Bath, metal and anode as lots.
    pub fn lots(&self, elements: &ElementTable) -> Result<[Lot; 3], Error> {
        let t = self.bath_truth(elements)?;
        let metal = Inv(BTreeMap::from([(Sp::Al, self.metal_mol)]));
        let anode = Inv(BTreeMap::from([(Sp::Carbon, self.anode_mol)]));
        Ok([
            self.bath.lot(SMELTER_BATH, "", t.molten),
            metal.lot(ALUMINIUM_INGOT, "", self.temperature_k >= 933.5),
            anode.lot(CARBON_ANODE, "", false),
        ])
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), Error> {
        for l in self.lots(elements)? {
            l.validate(elements)?;
        }
        Ok(())
    }

    pub fn element_mol(&self, elements: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        let mut out = BTreeMap::new();
        for lot in self.lots(elements)? {
            for (k, v) in lot.element_mol(elements)? {
                *out.entry(k).or_insert(0.0) += v;
            }
        }
        Ok(out)
    }

    pub fn charge(&self, elements: &ElementTable) -> Result<f64, Error> {
        let mut q = 0.0;
        for lot in self.lots(elements)? {
            q += lot.charge(elements)?;
        }
        Ok(q)
    }

    /// Enthalpy of the contents of the cell at `k` with the bath's liquidus `t_liq`, J.
    fn enthalpy(&self, k: f64, t_liq: f64) -> Result<f64, Error> {
        let mut h = 0.0;
        for (sp, n) in &self.bath.0 {
            h += n * species_enthalpy(*sp, k, t_liq)?;
        }
        h += self.metal_mol * species_enthalpy(Sp::Al, k, t_liq)?;
        h += (self.anode_mol + self.crucible_mol) * species_enthalpy(Sp::Carbon, k, t_liq)?;
        Ok(h)
    }

    fn t_liq(&self, elements: &ElementTable) -> Result<f64, Error> {
        liquidus_k(&composition(&self.bath, elements)?)
    }

    /// The temperature at which the enthalpy of the cell is `target_j` (the contents as they are).
    fn solve_temperature(
        &self,
        around_k: f64,
        target_j: f64,
        elements: &ElementTable,
    ) -> Result<f64, Error> {
        let t_liq = self.t_liq(elements)?;
        bisect_t(
            (around_k - 250.0).max(300.0),
            (around_k + 400.0).min(1799.0),
            |k| Ok(self.enthalpy(k, t_liq)? - target_j),
        )
    }

    /// Terminal voltage at `current_a` and temperature `k` for the cell as it is.
    pub fn voltage_at(
        &self,
        current_a: f64,
        k: f64,
        elements: &ElementTable,
    ) -> Result<SmelterVoltage, Error> {
        let p = params()?;
        let e = &p.electrode;
        if !(current_a.is_finite() && current_a >= 0.0) {
            return Err(Error::Input("current must be nonnegative"));
        }
        let c = composition(&self.bath, elements)?;
        check_range(&c)?;
        let kappa = conductivity_s_per_m(&c, k)?;
        let a_anode = p.bench.anode_face_m2;
        let a_pad = p.bench.cathode_pad_m2;
        let (j_a, j_c) = (current_a / a_anode, current_a / a_pad);
        let tafel = |b_dec: f64, j0: f64, j: f64| {
            b_dec / std::f64::consts::LN_10 * (j / (2.0 * j0)).asinh()
        };
        let threshold = e.anode_effect_threshold_wt;
        let effect = c.alumina_wt < threshold;
        let a_al2o3 = (c.alumina_wt.max(threshold) / p.bath.saturation_alumina_wt).min(1.0);
        let reversible = reversible_voltage(k, a_al2o3, 1.0)?;
        let r_bath = self.gap_m / (kappa * a_anode);
        let anode = tafel(e.anode_tafel_v_per_decade, e.anode_exchange_a_m2, j_a);
        let cathode = tafel(e.cathode_tafel_v_per_decade, e.cathode_exchange_a_m2, j_c);
        let bubble = current_a * e.bubble_ohm_m2 / a_anode;
        let ohmic = current_a * r_bath;
        let external = current_a * e.external_resistance_ohm;
        let jump = if effect { e.anode_effect_extra_v } else { 0.0 };
        Ok(SmelterVoltage {
            current_a,
            terminal_v: reversible + anode + cathode + bubble + ohmic + external + jump,
            reversible_v: reversible,
            anode_overpotential_v: anode,
            cathode_overpotential_v: cathode,
            bubble_v: bubble,
            bath_ohmic_v: ohmic,
            external_v: external,
            anode_effect_v: jump,
            bath_resistance_ohm: r_bath,
            anode_current_density_a_m2: j_a,
            alumina_activity: a_al2o3,
        })
    }

    /// Aluminium dissolved in the bath is burnt by the anode gas at this rate, mol/s.
    fn reoxidation_rate(&self, p: &Params, k: f64) -> f64 {
        let ef = &p.efficiency;
        let c = ef.metal_solubility_mol_m3
            * (-ef.solubility_activation_j_per_mol / GAS_CONSTANT
                * (1.0 / k - 1.0 / ef.solubility_reference_k))
                .exp();
        ef.mass_transfer_m_s * p.bench.cathode_pad_m2 * c
    }

    /// Heat the cell with the furnace at full power until it reaches `target_k`.
    pub fn heat_to(
        &mut self,
        target_k: f64,
        elements: &ElementTable,
    ) -> Result<SmelterHeatReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(target_k.is_finite() && target_k > self.temperature_k && target_k <= v.maximum_k) {
            return Err(Error::Range("target temperature outside the cell's range"));
        }
        let before = self.lots(elements)?;
        let t_liq = self.t_liq(elements)?;
        let start_k = self.temperature_k;
        let h_start = self.enthalpy(start_k, t_liq)?;
        let (mut elapsed, mut furnace_j, mut loss_j) = (0.0, 0.0, 0.0);
        let mut reached = false;
        let t_amb = p.thermal.ambient_k;
        let ua = p.thermal.wall_conductance_w_per_k;
        let f_w = p.thermal.furnace_max_w;
        let h_target = self.enthalpy(target_k, t_liq)?;
        while elapsed < v.max_run_s {
            let k = self.temperature_k;
            let net = f_w - ua * (k - t_amb);
            if net <= 0.0 {
                if elapsed == 0.0 {
                    return Err(Error::Range("the furnace cannot overcome the heat loss"));
                }
                break;
            }
            let h0 = self.enthalpy(k, t_liq)?;
            let mut dt = v.max_substep_s;
            let last = h0 + net * dt >= h_target;
            if last {
                dt = (h_target - h0) / net;
            }
            furnace_j += f_w * dt;
            loss_j += ua * (k - t_amb) * dt;
            elapsed += dt;
            self.elapsed_s += dt;
            self.temperature_k = if last {
                target_k
            } else {
                self.solve_temperature(k, h0 + net * dt, elements)?
            };
            if last {
                reached = true;
                break;
            }
        }
        let h_end = self.enthalpy(self.temperature_k, t_liq)?;
        let after = self.lots(elements)?;
        check_conservation(
            &before.iter().collect::<Vec<_>>(),
            &after.iter().collect::<Vec<_>>(),
            &BTreeMap::new(),
            "smelter heating",
            elements,
        )?;
        let dh = h_end - h_start;
        Ok(SmelterHeatReport {
            start_k,
            end_k: self.temperature_k,
            reached,
            elapsed_s: elapsed,
            furnace_j,
            loss_j,
            enthalpy_change_j: dh,
            energy_residual_j: furnace_j - loss_j - dh,
        })
    }

    /// One substep. Returns the stop, if any.
    fn advance(
        &mut self,
        run: &mut RunState,
        current_a: f64,
        furnace_w: f64,
        dt: f64,
        elements: &ElementTable,
    ) -> Result<Option<SmelterStop>, Error> {
        let p = params()?;
        let k = self.temperature_k;
        let f = FARADAY_C_PER_MOL;
        let c = composition(&self.bath, elements)?;
        let t_liq = liquidus_k(&c)?;
        let mut v_terminal = 0.0;
        let (mut n_e, mut l_mol) = (0.0, 0.0);
        if current_a > 0.0 {
            if k < t_liq + p.bath.molten_margin_k {
                return Ok(Some(SmelterStop::Frozen));
            }
            if k > p.validity.maximum_k {
                return Ok(Some(SmelterStop::TooHot));
            }
            if check_range(&c).is_err() {
                return Ok(Some(SmelterStop::RatioRange));
            }
            if self.anode_mol <= 1e-12 {
                return Ok(Some(SmelterStop::AnodeConsumed));
            }
            if c.alumina_wt < p.electrode.anode_effect_threshold_wt {
                return Ok(Some(SmelterStop::AnodeEffect));
            }
            v_terminal = self.voltage_at(current_a, k, elements)?.terminal_v;
            n_e = current_a * dt / f;
            l_mol = (self.reoxidation_rate(p, k) * dt).min(n_e / 6.0);
        }
        // Material changes of the step.
        let al_net = n_e / 3.0 - l_mol;
        let co2 = n_e / 4.0 - 1.5 * l_mol;
        let co = 1.5 * l_mol;
        let c_used = n_e / 4.0;
        let alumina_used = n_e / 6.0 - 0.5 * l_mol;
        if c_used > self.anode_mol * (1.0 + 1e-12) {
            return Ok(Some(SmelterStop::AnodeConsumed));
        }
        if alumina_used > self.bath.get(Sp::Alumina) * (1.0 + 1e-12) {
            return Ok(Some(SmelterStop::AnodeEffect));
        }
        let al_kg = al_net * Sp::Al.kg_per_mol(elements)?;
        let m_fume = Sp::NaF.kg_per_mol(elements)? + Sp::AlF3.kg_per_mol(elements)?;
        let fume = (p.efficiency.fluoride_loss_kg_per_kg_al * al_kg / m_fume)
            .min(self.bath.get(Sp::NaF))
            .min(self.bath.get(Sp::AlF3));
        // Energy: enthalpy before, work and furnace heat in, loss and what leaves out.
        let h0 = self.enthalpy(k, t_liq)?;
        let work = v_terminal * current_a * dt;
        let furnace = furnace_w * dt;
        let loss = p.thermal.wall_conductance_w_per_k * (k - p.thermal.ambient_k) * dt;
        let h_fume =
            fume * (species_enthalpy(Sp::NaF, k, t_liq)? + species_enthalpy(Sp::AlF3, k, t_liq)?);
        let h_gone = if current_a > 0.0 {
            co2 * co2_enthalpy(k)? + co * co_enthalpy(k)? + h_fume
        } else {
            0.0
        };
        self.bath
            .take(Sp::Alumina, alumina_used.min(self.bath.get(Sp::Alumina)))?;
        self.anode_mol = (self.anode_mol - c_used).max(0.0);
        self.metal_mol += al_net;
        self.bath.take(Sp::NaF, fume)?;
        self.bath.take(Sp::AlF3, fume)?;
        let target = h0 + work + furnace - loss - h_gone;
        self.temperature_k = self.solve_temperature(k, target, elements)?;
        let q = current_a * dt;
        self.cumulative_charge_c += q;
        self.elapsed_s += dt;
        run.run_s += dt;
        run.charge_c += q;
        run.work_j += work;
        run.furnace_j += furnace;
        run.loss_j += loss;
        run.gone_h_j += h_gone;
        run.al_mol += al_net;
        run.reox_mol += l_mol;
        run.co2_mol += co2;
        run.co_mol += co;
        run.c_mol += c_used;
        run.alumina_mol += alumina_used;
        run.fume_mol += fume;
        Ok(None)
    }

    /// Pass `current_a` for `duration_s` with the furnace giving `furnace_w` (a current of 0
    /// holds or lets the cell cool). Elements, charge and energy are checked at the end.
    pub fn run(
        &mut self,
        current_a: f64,
        duration_s: f64,
        furnace_w: f64,
        elements: &ElementTable,
    ) -> Result<SmelterRunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(current_a.is_finite() && current_a >= 0.0 && current_a <= v.max_current_a) {
            return Err(Error::Range("current outside the model's range"));
        }
        if current_a / p.bench.anode_face_m2 > v.max_current_density_a_m2 {
            return Err(Error::Range("current density on the anode too high"));
        }
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range("run duration outside the model's range"));
        }
        if !(furnace_w.is_finite() && furnace_w >= 0.0 && furnace_w <= p.thermal.furnace_max_w) {
            return Err(Error::Range("furnace power outside the cell's range"));
        }
        let before_lots = self.lots(elements)?;
        let backup = self.clone();
        let bath_before = self.bath_truth(elements)?;
        let t_liq0 = bath_before.liquidus_k;
        let h_start = self.enthalpy(self.temperature_k, t_liq0)?;
        let start_k = self.temperature_k;
        let start_voltage = if current_a > 0.0 {
            self.voltage_at(current_a, start_k, elements).ok()
        } else {
            None
        };
        let mut run = RunState::default();
        let steps = ((duration_s / v.max_substep_s).ceil() as usize).clamp(1, v.max_steps);
        let dt = duration_s / steps as f64;
        let mut stopped = None;
        for _ in 0..steps {
            match self.advance(&mut run, current_a, furnace_w, dt, elements) {
                Ok(None) => {}
                Ok(Some(stop)) => {
                    stopped = Some(stop);
                    break;
                }
                Err(e) => {
                    *self = backup;
                    return Err(e);
                }
            }
        }
        if let Some(stop) = stopped
            && run.run_s == 0.0
        {
            *self = backup;
            return Err(stop.error());
        }
        self.last_current_a = if run.run_s > 0.0 { current_a } else { 0.0 };
        self.last_anode_effect = stopped == Some(SmelterStop::AnodeEffect);
        let end_voltage = if current_a > 0.0 {
            self.voltage_at(current_a, self.temperature_k, elements)
                .ok()
        } else {
            None
        };
        let bath_after = self.bath_truth(elements)?;
        let after_lots = self.lots(elements)?;
        let mut gone = BTreeMap::new();
        for (formula, mol) in [
            ("CO2", run.co2_mol),
            ("CO", run.co_mol),
            ("NaAlF4", run.fume_mol),
        ] {
            if mol > 0.0 {
                gone.insert(formula.to_owned(), mol);
            }
        }
        if let Err(e) = check_conservation(
            &before_lots.iter().collect::<Vec<_>>(),
            &after_lots.iter().collect::<Vec<_>>(),
            &gone,
            "aluminium run",
            elements,
        ) {
            *self = backup;
            return Err(e);
        }
        let h_end = self.enthalpy(self.temperature_k, bath_after.liquidus_k)?;
        let enthalpy_change = h_end - h_start + run.gone_h_j;
        let al_kg = run.al_mol * Sp::Al.kg_per_mol(elements)?;
        let efficiency = if run.charge_c > 0.0 {
            3.0 * run.al_mol * FARADAY_C_PER_MOL / run.charge_c
        } else {
            0.0
        };
        Ok(SmelterRunReport {
            run_s: run.run_s,
            stopped,
            current_a,
            charge_c: run.charge_c,
            start_voltage,
            end_voltage,
            start_k,
            end_k: self.temperature_k,
            work_j: run.work_j,
            furnace_j: run.furnace_j,
            loss_j: run.loss_j,
            enthalpy_change_j: enthalpy_change,
            energy_residual_j: run.work_j + run.furnace_j - run.loss_j - enthalpy_change,
            aluminium_mol: run.al_mol,
            reoxidised_mol: run.reox_mol,
            carbon_dioxide_mol: run.co2_mol,
            carbon_monoxide_mol: run.co_mol,
            carbon_mol: run.c_mol,
            alumina_mol: run.alumina_mol,
            fume_mol: run.fume_mol,
            current_efficiency: efficiency,
            specific_energy_kwh_per_kg: (al_kg > 0.0).then(|| run.work_j / 3.6e6 / al_kg),
            bath_before,
            bath_after,
        })
    }

    /// Add a lot of fluorides or alumina (at room temperature) to the bath. The bath must
    /// stay inside the model's range; the cell cools by what it takes to warm the addition.
    pub fn feed(&mut self, lot: &Lot, elements: &ElementTable) -> Result<(), Error> {
        let p = params()?;
        lot.validate(elements)?;
        let mut add = Inv::from_lot(lot)?;
        if add.get(Sp::Carbon) > 0.0 || add.get(Sp::Al) > 0.0 {
            return Err(Error::Input(
                "only fluorides and alumina are fed to the bath",
            ));
        }
        let cryolite = add.get(Sp::Cryolite);
        add.0.remove(&Sp::Cryolite);
        add.add(Sp::NaF, 3.0 * cryolite);
        add.add(Sp::AlF3, cryolite);
        let mut trial = self.bath.clone();
        for (sp, n) in &add.0 {
            trial.add(*sp, *n);
        }
        check_range(&composition(&trial, elements)?)?;
        let t_liq_old = self.t_liq(elements)?;
        let h0 = self.enthalpy(self.temperature_k, t_liq_old)?;
        // The addition comes at room temperature.
        let mut h_add = 0.0;
        for (sp, n) in &add.0 {
            h_add += n * species_enthalpy(*sp, p.thermal.ambient_k, t_liq_old)?;
        }
        let before = self.lots(elements)?;
        let backup = self.clone();
        self.bath = trial;
        let k = self.temperature_k;
        match self.solve_temperature(k, h0 + h_add, elements) {
            Ok(t) => self.temperature_k = t,
            Err(e) => {
                *self = backup;
                return Err(e);
            }
        }
        let after = self.lots(elements)?;
        let mut all_before: Vec<&Lot> = before.iter().collect();
        all_before.push(lot);
        if let Err(e) = check_conservation(
            &all_before,
            &after.iter().collect::<Vec<_>>(),
            &BTreeMap::new(),
            "smelter feed",
            elements,
        ) {
            *self = backup;
            return Err(e);
        }
        Ok(())
    }

    /// Take the metal pad out as a lot of aluminium.
    pub fn tap_metal(&mut self) -> Result<Lot, Error> {
        if self.metal_mol <= 0.0 {
            return Err(Error::Range("there is no metal in the cell"));
        }
        let lot = Inv(BTreeMap::from([(Sp::Al, self.metal_mol)])).lot(ALUMINIUM_INGOT, "", false);
        self.metal_mol = 0.0;
        Ok(lot)
    }

    /// Take a sample of `kg` of the bath (cooled) from the cell: a proportional part.
    pub fn sample_bath(&mut self, kg: f64, elements: &ElementTable) -> Result<Lot, Error> {
        let total = self.bath.mass_kg(elements)?;
        if !(kg.is_finite() && kg > 0.0 && kg <= 0.5 * total) {
            return Err(Error::Range("the sample must be a part of the bath"));
        }
        let share = kg / total;
        let mut taken = Inv::default();
        for (sp, n) in self.bath.0.clone() {
            taken.add(sp, n * share);
            self.bath.0.insert(sp, n * (1.0 - share));
        }
        Ok(taken.lot(SMELTER_BATH, "", false))
    }
}

/// What an analysis of a (cooled) bath lot finds, as the truth behind the readings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BathAssayTruth {
    /// All the alumina of the sample, mass fraction.
    pub alumina_fraction: f64,
    pub cryolite_ratio: f64,
    pub calcium_fluoride_fraction: f64,
}

pub fn assay_bath(lot: &Lot, elements: &ElementTable) -> Result<BathAssayTruth, Error> {
    if lot.material != SMELTER_BATH {
        return Err(Error::Input("only a smelter bath is assayed here"));
    }
    let inv = Inv::from_lot(lot)?;
    let total = inv.mass_kg(elements)?;
    if total <= 0.0 {
        return Err(Error::Input("the sample is empty"));
    }
    let (naf, alf3) = super::bath::naf_alf3(&inv);
    if !(naf > 0.0 && alf3 > 0.0) {
        return Err(Error::Input("the sample has no fluoride bath in it"));
    }
    Ok(BathAssayTruth {
        alumina_fraction: inv.get(Sp::Alumina) * Sp::Alumina.kg_per_mol(elements)? / total,
        cryolite_ratio: naf / alf3,
        calcium_fluoride_fraction: inv.get(Sp::CaF2) * Sp::CaF2.kg_per_mol(elements)? / total,
    })
}
