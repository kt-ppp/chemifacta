//! The first-generation static diaphragm salt cell (Griesheim type): a porous
//! cement box holding a magnetite or carbon anode in brine kept saturated with
//! solid salt, and an iron cathode outside it in a brine that fills with
//! caustic soda.
//!
//! One substep of `n` mol of electrons (constant current):
//! - cathode: `H2O + e- -> OH- + 1/2 H2`;
//! - diaphragm: the current is carried by Na+ (to the cathode side) and by Cl-
//!   and OH- (to the anode side) with the shares of the catholyte in the pores
//!   (ICT conductivity and transport numbers). The OH- flux is the migration
//!   flux `J_m = t_OH j / F` and the diffusion from the catholyte to the
//!   chlorine side together, `J = J_m / (1 - exp(-Pe))` with
//!   `Pe = J_m R / c_OH` and `R = F_d L / D(T)` (the exact steady flux of
//!   migration and diffusion across a layer with OH- consumed at the far face
//!   [simplification: linear transport number]); the diffusive part moves as
//!   NaOH. Without current it is `c_OH / R`;
//! - anode: chlorine `2 Cl- -> Cl2 + 2 e-` competing with oxygen
//!   `2 H2O -> O2 + 4 H+ + 4 e-` at one electrode potential (Butler-Volmer);
//! - anolyte: arriving OH- first neutralises free acid, then takes up the
//!   chlorine: part as chlorate (`3 Cl2 + 6 OH- -> ClO3- + 5 Cl- + 3 H2O`),
//!   the rest as oxygen (`2 Cl2 + 4 OH- -> 4 Cl- + O2 + 2 H2O`). Chlorine
//!   dissolved in the anolyte is not held [simplification];
//! - anode wear: a carbon anode loses carbon to part of the oxygen
//!   (`C + O2 -> CO2`) and crumbles with it; magnetite wears mechanically;
//! - gases leave saturated with water vapour at the cell temperature;
//! - the anolyte dissolves its solid salt to saturation and either chamber
//!   salts out when supersaturated (Pitzer activities, halite).
//!
//! Isothermal: the heat to remove (positive) or supply (negative) is the
//! electrical work less the enthalpy change of everything including the gases
//! that left, at the cell temperature [simplification: aqueous ions without
//! heat capacity or dilution heat]. Water transport with the ions, hydrogen in
//! the pores, chlorate diffusing through the diaphragm and NaCl diffusing back
//! are not modelled [simplification].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ANODE_GAS, ANOLYTE, CARBON_ELECTRODE, CATHODE_GAS, CATHOLYTE, CHLORINE_RECORD, CO2_RECORD,
    IRON_ELECTRODE, IRON_RECORD, MAGNETITE_ELECTRODE, MAGNETITE_RECORD,
    liquor::{Liquor, Sludge, settle_salt},
    params::{AnodeParams, Params, inputs, iron_hydrogen_j0, params},
};
use crate::{
    electro::{
        Error, FARADAY_C_PER_MOL, GAS_CONSTANT, GRAPHITE_RECORD, H2_GAS_RECORD, O2_GAS_RECORD,
        REFERENCE_K, STANDARD_PRESSURE_PA, STEAM_RECORD, check_conservation,
        conductivity::{sodium_solution_volume_m3, water_ion_product, water_viscosity_mpa_s},
        ict::{self, MixedConductivity},
        kinetics::{HalfReactionTerm, solve_electrode_potential},
        params::HalfReaction,
        thermo_298, water_saturation_pressure_pa,
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
    pitzer::PitzerDatabase,
    units::Temperature,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnodeMaterial {
    Carbon,
    Magnetite,
}

impl AnodeMaterial {
    pub fn params(self, p: &Params) -> AnodeParams {
        match self {
            Self::Carbon => p.anode.carbon,
            Self::Magnetite => p.anode.magnetite,
        }
    }

    fn record(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Carbon => (GRAPHITE_RECORD, "C", CARBON_ELECTRODE),
            Self::Magnetite => (MAGNETITE_RECORD, "Fe3O4", MAGNETITE_ELECTRODE),
        }
    }
}

/// Why a run ended before its time (the state is the last one inside the
/// model's range).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiaphragmStop {
    AnodeConsumed,
    /// The anolyte ran out of salt to dissolve.
    SaltExhausted,
    WaterExhausted,
    /// A chamber left the 1-5.5 mol/L range of the conductivity tables.
    ConcentrationRange,
    /// A chamber left the Pitzer activity range.
    ActivityRange,
    /// The liquor would boil.
    Boiling,
}

impl DiaphragmStop {
    /// The refusal for a cell that cannot run for this reason.
    pub fn error(self) -> Error {
        Error::Range(match self {
            Self::AnodeConsumed => "the anode is consumed",
            Self::SaltExhausted => "the anolyte is out of salt",
            Self::WaterExhausted => "a compartment is out of water",
            Self::ConcentrationRange => "a compartment is outside the conductivity tables",
            Self::ActivityRange => "a compartment is outside the Pitzer activity range",
            Self::Boiling => "the liquor boils at this temperature and pressure",
        })
    }
}

/// Voltage of the cell at one state. The anode terms are against the chlorine
/// equilibrium (oxygen's is listed beside it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DiaphragmVoltage {
    pub current_density_a_per_m2: f64,
    pub anode_reversible_v: f64,
    pub cathode_reversible_v: f64,
    pub oxygen_reversible_v: f64,
    pub anode_overpotential_v: f64,
    pub cathode_overpotential_v: f64,
    pub anolyte_drop_v: f64,
    pub catholyte_drop_v: f64,
    pub diaphragm_drop_v: f64,
    pub contact_drop_v: f64,
    pub anode_body_drop_v: f64,
    pub terminal_v: f64,
    /// Share of the anodic current making oxygen directly.
    pub anode_oxygen_share: f64,
}

impl DiaphragmVoltage {
    pub fn reversible_v(&self) -> f64 {
        self.anode_reversible_v - self.cathode_reversible_v
    }
}

/// Concentration, conductivity and activities of one compartment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CompartmentState {
    /// Liquor volume without the solids, m3.
    pub volume_m3: f64,
    /// Sodium (and free acid) per litre of liquor.
    pub electrolyte_mol_per_l: f64,
    pub hydroxide_mol_per_l: f64,
    pub conductivity: MixedConductivity,
    pub chloride_activity: f64,
    pub hydroxide_activity: f64,
    pub hydrogen_activity: f64,
    pub water_activity: f64,
    pub water_vapor_pa: f64,
}

pub(crate) fn compartment(
    liq: &Liquor,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<CompartmentState, DiaphragmStop> {
    let water_kg = liq.water_kg();
    if water_kg.is_nan() || water_kg <= 1e-6 {
        return Err(DiaphragmStop::WaterExhausted);
    }
    let volume_m3 = sodium_solution_volume_m3(
        water_kg,
        liq.na_mol,
        liq.cl_mol + liq.chlorate_mol,
        liq.oh_mol,
        liq.h_mol,
        temperature_k,
        pressure_pa,
    )
    .map_err(|_| DiaphragmStop::ConcentrationRange)?;
    let cations = liq.na_mol + liq.h_mol;
    let c = cations / (volume_m3 * 1000.0);
    let share = if cations > 0.0 {
        (liq.oh_mol / cations).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let tables = ict::tables().map_err(|_| DiaphragmStop::ConcentrationRange)?;
    let conductivity = tables
        .mixed(c, share, temperature_k)
        .map_err(|_| DiaphragmStop::ConcentrationRange)?;

    let mut molalities = BTreeMap::new();
    let m_cl = (liq.cl_mol + liq.chlorate_mol) / water_kg;
    let m_oh = liq.oh_mol / water_kg;
    let m_h = liq.h_mol / water_kg;
    molalities.insert("Na+".to_owned(), liq.na_mol / water_kg);
    molalities.insert("Cl-".to_owned(), m_cl);
    molalities.insert("OH-".to_owned(), m_oh);
    if m_h > 0.0 {
        molalities.insert("H+".to_owned(), m_h);
    }
    let pitzer = PitzerDatabase::builtin().map_err(|_| DiaphragmStop::ActivityRange)?;
    let r = pitzer
        .evaluate_without_missing(&molalities, Temperature(temperature_k))
        .map_err(|_| DiaphragmStop::ActivityRange)?;
    let gamma = |s: &str| 10.0_f64.powf(r.log10_gammas.get(s).copied().unwrap_or(0.0));
    let kw = water_ion_product(temperature_k).map_err(|_| DiaphragmStop::ActivityRange)?;
    // Below the autoionisation of water the hydroxide is set by it.
    let hydroxide_activity = (m_oh * gamma("OH-")).max(kw.sqrt());
    let hydrogen_activity = if m_h > 0.0 {
        m_h * gamma("H+")
    } else {
        kw * r.water_activity / hydroxide_activity
    };
    let p_sat = water_saturation_pressure_pa(temperature_k)
        .map_err(|_| DiaphragmStop::ConcentrationRange)?;
    Ok(CompartmentState {
        volume_m3,
        electrolyte_mol_per_l: c,
        hydroxide_mol_per_l: liq.oh_mol / (volume_m3 * 1000.0),
        conductivity,
        chloride_activity: m_cl * gamma("Cl-"),
        hydroxide_activity,
        hydrogen_activity,
        water_activity: r.water_activity,
        water_vapor_pa: r.water_activity * p_sat,
    })
}

/// Diffusion coefficient of NaOH at `t`, m2/s (Stokes-Einstein from 298.15 K).
fn naoh_diffusivity(t: f64, pressure_pa: f64, p: &Params) -> f64 {
    p.diaphragm.naoh_diffusivity_298_m2_per_s
        * (t / REFERENCE_K)
        * water_viscosity_mpa_s(REFERENCE_K, pressure_pa)
        / water_viscosity_mpa_s(t, pressure_pa)
}

/// OH- through the diaphragm, mol per m2 and s: `(total, by migration)`.
pub(crate) fn hydroxide_flux(
    migration: f64,
    hydroxide_mol_per_m3: f64,
    resistance_s_per_m: f64,
) -> (f64, f64) {
    if hydroxide_mol_per_m3 <= 0.0 {
        return (0.0, 0.0);
    }
    let peclet = migration * resistance_s_per_m / hydroxide_mol_per_m3;
    let total = if peclet > 1e-9 {
        migration / -(-peclet).exp_m1()
    } else {
        hydroxide_mol_per_m3 / resistance_s_per_m
    };
    (total, migration)
}

/// Gases and water leaving one substep, mol.
#[derive(Debug, Clone, Copy, Default)]
struct Gases {
    h2: f64,
    cl2: f64,
    o2: f64,
    co2: f64,
    anode_steam: f64,
    cathode_steam: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct StepTally {
    gases: Gases,
    oh_migrated: f64,
    oh_diffused: f64,
    chlorate: f64,
    anode_used: f64,
    carbon_sludge: f64,
    salt_dissolved: f64,
    salt_out: f64,
    oxygen_direct_electrons: f64,
}

/// The state and report of one run of the cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiaphragmRunReport {
    pub requested_s: f64,
    pub run_s: f64,
    pub current_a: f64,
    pub temperature_k: f64,
    pub charge_c: f64,
    pub electrons_mol: f64,
    pub electric_energy_j: f64,
    pub mean_voltage_v: f64,
    pub start_voltage: DiaphragmVoltage,
    pub end_voltage: DiaphragmVoltage,
    /// Caustic soda gained by the catholyte, mol.
    pub naoh_gain_mol: f64,
    /// `naoh_gain_mol / electrons_mol`.
    pub cathode_current_efficiency: f64,
    /// Share of the last substep's current whose OH- stayed.
    pub end_instant_efficiency: f64,
    pub hydroxide_migrated_mol: f64,
    pub hydroxide_diffused_mol: f64,
    pub direct_oxygen_current_share: f64,
    pub h2_mol: f64,
    pub cl2_mol: f64,
    pub o2_mol: f64,
    pub co2_mol: f64,
    pub anode_steam_mol: f64,
    pub cathode_steam_mol: f64,
    pub chlorate_formed_mol: f64,
    /// Anode material used up (burnt, crumbled or worn), mol of C or Fe3O4.
    pub anode_used_mol: f64,
    pub carbon_sludge_mol: f64,
    pub salt_dissolved_mol: f64,
    pub salt_out_mol: f64,
    pub enthalpy_change_j: f64,
    /// Heat to take out of the cell to keep its temperature (negative: to be
    /// supplied).
    pub heat_released_j: f64,
    pub stopped: Option<DiaphragmStop>,
    pub anode_gas: Lot,
    pub cathode_gas: Lot,
}

impl DiaphragmRunReport {
    /// Direct current energy per kg of caustic soda gained, J/kg.
    pub fn energy_per_naoh_kg(&self) -> Option<f64> {
        let molar = super::params::molar_mass("NaOH").ok()?;
        (self.naoh_gain_mol > 0.0).then(|| self.electric_energy_j / (self.naoh_gain_mol * molar))
    }
}

/// A charged static diaphragm cell on the bench or in a works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiaphragmCell {
    pub anode_material: AnodeMaterial,
    /// Mol of C or Fe3O4 left in the anode.
    pub anode_mol: f64,
    pub cathode_iron_mol: f64,
    pub anolyte: Liquor,
    pub catholyte: Liquor,
    /// Anode crumbs in the anode box.
    pub sludge: Sludge,
    /// Diaphragm (and each electrode face) area, m2.
    pub area_m2: f64,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub cumulative_charge_c: f64,
}

/// One pure solid lot: `(record, formula)`.
fn pure_solid(lot: &Lot, elements: &ElementTable) -> Result<(String, String, f64), Error> {
    lot.validate(elements)?;
    let mut present = lot.components.iter().filter(|c| match c {
        Component::Chemical { mol, .. } => *mol > 0.0,
        _ => true,
    });
    match (present.next(), present.next()) {
        (
            Some(Component::Chemical {
                record,
                formula,
                phase,
                mol,
            }),
            None,
        ) if phase == "s" => Ok((record.clone(), formula.clone(), *mol)),
        _ => Err(Error::Input("an electrode must be one pure solid")),
    }
}

impl DiaphragmCell {
    /// Charge a cell. `catholyte` and `anolyte` must be sodium chloride brine
    /// (the catholyte may already hold caustic soda); `anolyte_salt` is the
    /// solid salt put into the anode box.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        anode: &Lot,
        cathode: &Lot,
        catholyte: &Lot,
        anolyte: &Lot,
        anolyte_salt: Option<&Lot>,
        area_m2: f64,
        temperature_k: f64,
        pressure_pa: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        check_settings(area_m2, temperature_k, pressure_pa)?;
        let (record, formula, anode_mol) = pure_solid(anode, elements)?;
        let anode_material = match (record.as_str(), formula.as_str()) {
            (GRAPHITE_RECORD, "C") => AnodeMaterial::Carbon,
            (MAGNETITE_RECORD, "Fe3O4") => AnodeMaterial::Magnetite,
            _ => {
                return Err(Error::Input(
                    "the diaphragm cell's anode is carbon or magnetite",
                ));
            }
        };
        let (record, formula, cathode_iron_mol) = pure_solid(cathode, elements)?;
        if record != IRON_RECORD || formula != "Fe" {
            return Err(Error::Input("the diaphragm cell's cathode is iron"));
        }
        let (catholyte, catholyte_sludge) = Liquor::from_lot(catholyte, elements)?;
        let (mut anolyte, mut sludge) = Liquor::from_lot(anolyte, elements)?;
        if !catholyte_sludge.is_empty() {
            return Err(Error::Input("anode crumbs belong in the anode box"));
        }
        if let Some(salt) = anolyte_salt {
            let (salt, salt_sludge) = Liquor::from_lot(salt, elements)?;
            if !salt_sludge.is_empty() || salt.water_mol > 0.0 || salt.na_mol > 0.0 {
                return Err(Error::Input("the anode box is topped up with solid salt"));
            }
            anolyte.salt_solid_mol += salt.salt_solid_mol;
        }
        if !(anolyte.water_mol > 0.0 && catholyte.water_mol > 0.0) {
            return Err(Error::Input("both compartments need liquor"));
        }
        sludge.compact();
        Ok(Self {
            anode_material,
            anode_mol,
            cathode_iron_mol,
            anolyte,
            catholyte,
            sludge,
            area_m2,
            temperature_k,
            pressure_pa,
            cumulative_charge_c: 0.0,
        })
    }

    /// The cell's contents as lots: anode, cathode, anolyte (with the solid
    /// salt and anode crumbs) and catholyte.
    pub fn lots(&self) -> [Lot; 4] {
        let (record, formula, material) = self.anode_material.record();
        let solid = |record: &str, formula: &str, mol: f64| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "s".into(),
            mol,
        };
        [
            Lot::new(material, "", vec![solid(record, formula, self.anode_mol)]),
            Lot::new(
                IRON_ELECTRODE,
                "",
                vec![solid(IRON_RECORD, "Fe", self.cathode_iron_mol)],
            ),
            self.anolyte.lot(ANOLYTE, "", &self.sludge),
            self.catholyte.lot(CATHOLYTE, "", &Sludge::default()),
        ]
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
        self.lots()
            .iter()
            .map(|l| l.charge(elements))
            .sum::<Result<f64, Error>>()
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), Error> {
        check_settings(self.area_m2, self.temperature_k, self.pressure_pa)?;
        for lot in self.lots() {
            lot.validate(elements)?;
        }
        if !(self.cumulative_charge_c.is_finite() && self.cumulative_charge_c >= 0.0) {
            return Err(Error::Input("charge passed must be nonnegative"));
        }
        Ok(())
    }

    pub fn anolyte_state(&self) -> Result<CompartmentState, Error> {
        compartment(&self.anolyte, self.temperature_k, self.pressure_pa)
            .map_err(DiaphragmStop::error)
    }

    pub fn catholyte_state(&self) -> Result<CompartmentState, Error> {
        compartment(&self.catholyte, self.temperature_k, self.pressure_pa)
            .map_err(DiaphragmStop::error)
    }

    /// Terminal voltage and its parts at the current `current_a > 0`.
    pub fn voltage(&self, current_a: f64) -> Result<DiaphragmVoltage, Error> {
        if !(current_a.is_finite() && current_a > 0.0) {
            return Err(Error::Input("current must be positive"));
        }
        let a = self.anolyte_state()?;
        let c = self.catholyte_state()?;
        self.voltage_from(&a, &c, current_a)
    }

    fn voltage_from(
        &self,
        anolyte: &CompartmentState,
        catholyte: &CompartmentState,
        current_a: f64,
    ) -> Result<DiaphragmVoltage, Error> {
        let p = params()?;
        let data = inputs()?;
        let t = self.temperature_k;
        let k = &p.kinetics;
        let rt_f = GAS_CONSTANT * t / FARADAY_C_PER_MOL;
        let th = thermo_298()?;
        let missing = || Error::Data("missing standard Gibbs energy or entropy".into());
        // Cl2 + 2 e- -> 2 Cl- (against the hydrogen electrode).
        let dg_cl = 2.0 * th.chloride_ion.df_g_j.ok_or_else(missing)?;
        let s_h2 = th.hydrogen_gas.s_j_k.ok_or_else(missing)?;
        let ds_cl = 2.0 * th.chloride_ion.s_j_k.ok_or_else(missing)? - data.s_chlorine - s_h2;
        let e0_cl = (-dg_cl + ds_cl * (t - REFERENCE_K)) / (2.0 * FARADAY_C_PER_MOL);
        // O2 + 4 H+ + 4 e- -> 2 H2O.
        let dg_o2 = 2.0 * th.water_liquid.df_g_j.ok_or_else(missing)?;
        let ds_o2 = 2.0 * th.water_liquid.s_j_k.ok_or_else(missing)?
            - th.oxygen_gas.s_j_k.ok_or_else(missing)?
            - 2.0 * s_h2;
        let e0_o2 = (-dg_o2 + ds_o2 * (t - REFERENCE_K)) / (4.0 * FARADAY_C_PER_MOL);

        let gas_p = |vapor: f64| ((self.pressure_pa - vapor) / STANDARD_PRESSURE_PA).max(1e-6);
        let e_cl = e0_cl - rt_f * anolyte.chloride_activity.ln()
            + 0.5 * rt_f * gas_p(anolyte.water_vapor_pa).ln();
        // The chlorine-saturated anolyte stays acid unless caustic has built up.
        let a_h_anode = if self.anolyte.oh_mol > 0.0 {
            anolyte.hydrogen_activity
        } else {
            let from_ph = 10.0_f64.powf(-k.anolyte_ph);
            if self.anolyte.h_mol > 0.0 {
                anolyte.hydrogen_activity.max(from_ph)
            } else {
                from_ph
            }
        };
        let e_o2 = e0_o2 + rt_f * a_h_anode.ln() + 0.25 * rt_f * gas_p(anolyte.water_vapor_pa).ln()
            - 0.5 * rt_f * anolyte.water_activity.ln();
        let e_h2 = rt_f * catholyte.hydrogen_activity.ln()
            - 0.5 * rt_f * gas_p(catholyte.water_vapor_pa).ln();

        let anode = self.anode_material;
        let (j0_cl, j0_o2) = match anode {
            AnodeMaterial::Carbon => (
                k.chlorine_j0_graphite_a_per_m2,
                k.oxygen_j0_graphite_a_per_m2,
            ),
            AnodeMaterial::Magnetite => (
                k.chlorine_j0_magnetite_a_per_m2,
                k.oxygen_j0_magnetite_a_per_m2,
            ),
        };
        let chloride_mol_per_m3 = self.anolyte.cl_mol / anolyte.volume_m3;
        let term = |reaction, e_eq_v, j0, j_lim_a, j_lim_c| HalfReactionTerm {
            reaction,
            e_eq_v,
            j0_a_per_m2: j0,
            alpha_a: k.alpha,
            alpha_c: k.alpha,
            j_lim_a_per_m2: j_lim_a,
            j_lim_c_per_m2: j_lim_c,
        };
        let j = current_a / self.area_m2;
        let anode_terms = [
            term(
                HalfReaction::ChlorineEvolution,
                e_cl,
                k.j0_at(j0_cl, k.reference_k, t),
                Some(
                    (FARADAY_C_PER_MOL * k.chloride_mass_transfer_m_per_s * chloride_mol_per_m3)
                        .max(1e-9),
                ),
                Some(0.0),
            ),
            term(
                HalfReaction::OxygenEvolution,
                e_o2,
                k.j0_at(j0_o2, k.reference_k, t),
                None,
                Some(0.0),
            ),
        ];
        let (e_anode, parts) = solve_electrode_potential(j, &anode_terms, t, e_cl)?;
        let total: f64 = parts.iter().sum();
        let oxygen_share = if total > 0.0 {
            (parts[1] / total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (j0_fe, fe_k) = iron_hydrogen_j0()?;
        let cathode_terms = [term(
            HalfReaction::HydrogenEvolution,
            e_h2,
            k.j0_at(j0_fe, fe_k, t),
            Some(0.0),
            None,
        )];
        let (e_cathode, _) = solve_electrode_potential(-j, &cathode_terms, t, e_h2)?;

        let g = &p.first_generation;
        let anolyte_drop = j * g.anode_gap_m / anolyte.conductivity.kappa_s_per_m;
        let catholyte_drop = j * g.cathode_gap_m / catholyte.conductivity.kappa_s_per_m;
        let diaphragm_drop = j * p.diaphragm.formation_factor * data.diaphragm_thickness_m
            / catholyte.conductivity.kappa_s_per_m;
        let contact_drop = j * g.contact_resistance_ohm_m2;
        let body_drop = j * anode.params(p).body_resistance_ohm_m2;
        Ok(DiaphragmVoltage {
            current_density_a_per_m2: j,
            anode_reversible_v: e_cl,
            cathode_reversible_v: e_h2,
            oxygen_reversible_v: e_o2,
            anode_overpotential_v: e_anode - e_cl,
            cathode_overpotential_v: e_h2 - e_cathode,
            anolyte_drop_v: anolyte_drop,
            catholyte_drop_v: catholyte_drop,
            diaphragm_drop_v: diaphragm_drop,
            contact_drop_v: contact_drop,
            anode_body_drop_v: body_drop,
            terminal_v: e_anode - e_cathode
                + anolyte_drop
                + catholyte_drop
                + diaphragm_drop
                + contact_drop
                + body_drop,
            anode_oxygen_share: oxygen_share,
        })
    }

    /// Enthalpy of everything in the cell at its temperature, J.
    fn contents_enthalpy_j(&self) -> Result<f64, Error> {
        let h = Enthalpy::at(self.temperature_k)?;
        Ok(h.liquor(&self.anolyte)
            + h.liquor(&self.catholyte)
            + h.carbon * (self.sludge.carbon_mol + self.carbon_anode_mol()))
    }

    fn carbon_anode_mol(&self) -> f64 {
        match self.anode_material {
            AnodeMaterial::Carbon => self.anode_mol,
            AnodeMaterial::Magnetite => 0.0,
        }
    }

    /// One substep of `electrons` mol over `dt` seconds.
    fn substep(
        &mut self,
        electrons: f64,
        dt: f64,
        current_a: f64,
    ) -> Result<(DiaphragmVoltage, StepTally), DiaphragmStop> {
        let t = self.temperature_k;
        let p = params().map_err(|_| DiaphragmStop::ConcentrationRange)?;
        let data = inputs().map_err(|_| DiaphragmStop::ConcentrationRange)?;
        let an = compartment(&self.anolyte, t, self.pressure_pa)?;
        let cat = compartment(&self.catholyte, t, self.pressure_pa)?;
        let vapor_limit = p.validity.max_vapor_share * self.pressure_pa;
        if an.water_vapor_pa >= vapor_limit || cat.water_vapor_pa >= vapor_limit {
            return Err(DiaphragmStop::Boiling);
        }
        let voltage = self
            .voltage_from(&an, &cat, current_a)
            .map_err(|_| DiaphragmStop::ActivityRange)?;
        let mut tally = StepTally::default();
        let c = cat.conductivity;
        let faradays_per_s = electrons / dt;
        let migration = c.t_oh * faradays_per_s / self.area_m2;
        let resistance = p.diaphragm.formation_factor * data.diaphragm_thickness_m
            / naoh_diffusivity(t, self.pressure_pa, p);
        let (flux, by_migration) =
            hydroxide_flux(migration, cat.hydroxide_mol_per_l * 1000.0, resistance);
        // The migrating share is t_OH n, so each compartment stays neutral;
        // diffusion cannot take more than the catholyte holds.
        let oh_migrated = by_migration * self.area_m2 * dt;
        let oh_available = self.catholyte.oh_mol + electrons - oh_migrated;
        if oh_available < 0.0 {
            return Err(DiaphragmStop::ConcentrationRange);
        }
        let oh_diffused = ((flux - by_migration) * self.area_m2 * dt).min(oh_available);
        let na_migrated = c.t_na * electrons;
        let cl_migrated = c.t_cl * electrons;

        // Cathode and diaphragm.
        self.catholyte.water_mol -= electrons;
        self.catholyte.oh_mol += electrons;
        tally.gases.h2 = 0.5 * electrons;
        self.catholyte.na_mol += na_migrated - oh_diffused;
        self.anolyte.na_mol -= na_migrated - oh_diffused;
        self.catholyte.cl_mol -= cl_migrated;
        self.anolyte.cl_mol += cl_migrated;
        self.catholyte.oh_mol -= oh_migrated + oh_diffused;
        self.anolyte.oh_mol += oh_migrated + oh_diffused;
        tally.oh_migrated = oh_migrated;
        tally.oh_diffused = oh_diffused;

        // Anode.
        let oxygen_electrons = voltage.anode_oxygen_share * electrons;
        let chlorine_electrons = electrons - oxygen_electrons;
        tally.oxygen_direct_electrons = oxygen_electrons;
        self.anolyte.cl_mol -= chlorine_electrons;
        let mut cl2 = 0.5 * chlorine_electrons;
        self.anolyte.water_mol -= 0.5 * oxygen_electrons;
        self.anolyte.h_mol += oxygen_electrons;
        let mut oxygen = 0.25 * oxygen_electrons;

        // Anolyte: neutralisation, then the caustic takes up chlorine.
        let neutral = self.anolyte.h_mol.min(self.anolyte.oh_mol);
        self.anolyte.h_mol -= neutral;
        self.anolyte.oh_mol -= neutral;
        self.anolyte.water_mol += neutral;
        let anode = self.anode_material.params(p);
        let taken = self.anolyte.oh_mol.min(2.0 * cl2);
        let to_chlorate = anode.chlorate_share * taken;
        let to_oxygen = taken - to_chlorate;
        cl2 -= 0.5 * taken;
        self.anolyte.oh_mol -= taken;
        self.anolyte.chlorate_mol += to_chlorate / 6.0;
        self.anolyte.cl_mol += 5.0 / 6.0 * to_chlorate + to_oxygen;
        self.anolyte.water_mol += 0.5 * taken;
        oxygen += 0.25 * to_oxygen;
        tally.chlorate = to_chlorate / 6.0;

        // Anode wear.
        let mut co2 = 0.0;
        match self.anode_material {
            AnodeMaterial::Carbon => {
                let per_burnt = 1.0 + anode.crumble_per_burnt;
                co2 = (anode.oxygen_burn_share * oxygen).min(self.anode_mol / per_burnt);
                oxygen -= co2;
                let used = co2 * per_burnt;
                self.anode_mol = (self.anode_mol - used).max(0.0);
                self.sludge.carbon_mol += co2 * anode.crumble_per_burnt;
                tally.anode_used = used;
                tally.carbon_sludge = co2 * anode.crumble_per_burnt;
            }
            AnodeMaterial::Magnetite => {
                let worn = (anode.wear_mol_per_faraday * electrons).min(self.anode_mol);
                self.anode_mol -= worn;
                self.sludge.magnetite_mol += worn;
                tally.anode_used = worn;
            }
        }
        tally.gases.cl2 = cl2;
        tally.gases.o2 = oxygen;
        tally.gases.co2 = co2;

        // Water vapour leaving with the gases.
        let ratio = |vapor: f64| vapor / (self.pressure_pa - vapor);
        tally.gases.cathode_steam = ratio(cat.water_vapor_pa) * tally.gases.h2;
        tally.gases.anode_steam = ratio(an.water_vapor_pa) * (cl2 + oxygen + co2);
        self.catholyte.water_mol -= tally.gases.cathode_steam;
        self.anolyte.water_mol -= tally.gases.anode_steam;

        if self.catholyte.water_mol <= 0.0 || self.anolyte.water_mol <= 0.0 {
            return Err(DiaphragmStop::WaterExhausted);
        }
        if self.anolyte.na_mol < 0.0 || self.anolyte.cl_mol < 0.0 {
            return Err(DiaphragmStop::SaltExhausted);
        }
        if self.catholyte.cl_mol < 0.0 || self.catholyte.na_mol < 0.0 {
            return Err(DiaphragmStop::ConcentrationRange);
        }

        // Salt: the anode box dissolves its solid; either side salts out.
        let before = self.anolyte.salt_solid_mol;
        settle_salt(&mut self.anolyte, t).map_err(|_| DiaphragmStop::ActivityRange)?;
        tally.salt_dissolved = before - self.anolyte.salt_solid_mol;
        let before = self.catholyte.salt_solid_mol;
        settle_salt(&mut self.catholyte, t).map_err(|_| DiaphragmStop::ActivityRange)?;
        tally.salt_out = self.catholyte.salt_solid_mol - before;
        Ok((voltage, tally))
    }

    /// Pass the constant current `current_a` for `duration_s` with the cell
    /// held at `temperature_k`. Refused when the charged cell is outside the
    /// model's range at the start; stops early (see
    /// [`DiaphragmRunReport::stopped`]) when it would leave it.
    pub fn run(
        &mut self,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<DiaphragmRunReport, Error> {
        let p = params()?;
        if !(current_a.is_finite() && current_a > 0.0) {
            return Err(Error::Input("current must be positive"));
        }
        if !(duration_s.is_finite() && duration_s >= 0.0 && duration_s <= p.validity.max_run_s) {
            return Err(Error::Input("run duration outside 0 to 30 days"));
        }
        check_settings(self.area_m2, temperature_k, self.pressure_pa)?;
        let before_lots = self.lots();
        let mut state = self.clone();
        state.temperature_k = temperature_k;
        // Bring the compartments to saturation at the run temperature.
        settle_salt(&mut state.anolyte, temperature_k)
            .map_err(|_| DiaphragmStop::ActivityRange.error())?;
        settle_salt(&mut state.catholyte, temperature_k)
            .map_err(|_| DiaphragmStop::ActivityRange.error())?;
        let start_voltage = state.voltage(current_a)?;
        let boiling = p.validity.max_vapor_share * state.pressure_pa;
        if state.anolyte_state()?.water_vapor_pa >= boiling
            || state.catholyte_state()?.water_vapor_pa >= boiling
        {
            return Err(DiaphragmStop::Boiling.error());
        }
        let enthalpy_before = state.contents_enthalpy_j()?;
        let hydroxide_before = state.catholyte.oh_mol;

        let steps = (duration_s / p.validity.max_substep_s).ceil().max(1.0);
        let dt = duration_s / steps;
        let mut total = StepTally::default();
        let mut run_s = 0.0;
        let mut volt_seconds = 0.0;
        let mut end_voltage = start_voltage;
        let mut end_efficiency = 0.0;
        let mut stopped = None;
        if duration_s > 0.0 {
            for _ in 0..steps as u64 {
                if state.anode_mol <= 1e-12 {
                    stopped = Some(DiaphragmStop::AnodeConsumed);
                    break;
                }
                let electrons = current_a * dt / FARADAY_C_PER_MOL;
                let mut next = state.clone();
                match next.substep(electrons, dt, current_a) {
                    Ok((voltage, t)) => {
                        // A step that leaves the range is not taken.
                        let anolyte =
                            compartment(&next.anolyte, temperature_k, next.pressure_pa).err();
                        let outside = anolyte
                            .map(|reason| {
                                // An anode box without solid salt runs short.
                                if next.anolyte.salt_solid_mol <= 0.0 {
                                    DiaphragmStop::SaltExhausted
                                } else {
                                    reason
                                }
                            })
                            .or_else(|| {
                                compartment(&next.catholyte, temperature_k, next.pressure_pa).err()
                            });
                        if let Some(reason) = outside {
                            stopped = Some(reason);
                            break;
                        }
                        state = next;
                        run_s += dt;
                        volt_seconds += voltage.terminal_v * dt;
                        end_voltage = voltage;
                        end_efficiency = (electrons - t.oh_migrated - t.oh_diffused) / electrons;
                        total.add(&t);
                    }
                    Err(reason) => {
                        stopped = Some(reason);
                        break;
                    }
                }
            }
        }
        let charge_c = current_a * run_s;
        state.cumulative_charge_c += charge_c;
        let electrons = charge_c / FARADAY_C_PER_MOL;
        let electric_energy_j = volt_seconds * current_a;
        let gases = total.gases;
        let gas = |record: &str, formula: &str, mol: f64| Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "g".into(),
            mol,
        };
        let keep = |list: Vec<Component>| {
            list.into_iter()
                .filter(|c| !matches!(c, Component::Chemical { mol, .. } if *mol <= 0.0))
                .collect()
        };
        let anode_gas = Lot::new(
            ANODE_GAS,
            "",
            keep(vec![
                gas(CHLORINE_RECORD, "Cl2", gases.cl2),
                gas(O2_GAS_RECORD, "O2", gases.o2),
                gas(CO2_RECORD, "CO2", gases.co2),
                gas(STEAM_RECORD, "H2O", gases.anode_steam),
            ]),
        );
        let cathode_gas = Lot::new(
            CATHODE_GAS,
            "",
            keep(vec![
                gas(H2_GAS_RECORD, "H2", gases.h2),
                gas(STEAM_RECORD, "H2O", gases.cathode_steam),
            ]),
        );
        let after = state.lots();
        let mut all_after: Vec<&Lot> = after.iter().collect();
        all_after.push(&anode_gas);
        all_after.push(&cathode_gas);
        check_conservation(
            &before_lots.iter().collect::<Vec<_>>(),
            &all_after,
            &BTreeMap::new(),
            "diaphragm cell",
            elements,
        )?;
        let h = Enthalpy::at(temperature_k)?;
        let gas_enthalpy = gases.h2 * h.h2
            + gases.cl2 * h.cl2
            + gases.o2 * h.o2
            + gases.co2 * h.co2
            + (gases.anode_steam + gases.cathode_steam) * h.steam;
        let enthalpy_change_j = state.contents_enthalpy_j()? + gas_enthalpy - enthalpy_before;
        let naoh_gain_mol = state.catholyte.oh_mol - hydroxide_before;
        let report = DiaphragmRunReport {
            requested_s: duration_s,
            run_s,
            current_a,
            temperature_k,
            charge_c,
            electrons_mol: electrons,
            electric_energy_j,
            mean_voltage_v: if run_s > 0.0 {
                volt_seconds / run_s
            } else {
                start_voltage.terminal_v
            },
            start_voltage,
            end_voltage,
            naoh_gain_mol,
            cathode_current_efficiency: if electrons > 0.0 {
                naoh_gain_mol / electrons
            } else {
                0.0
            },
            end_instant_efficiency: end_efficiency,
            hydroxide_migrated_mol: total.oh_migrated,
            hydroxide_diffused_mol: total.oh_diffused,
            direct_oxygen_current_share: if electrons > 0.0 {
                total.oxygen_direct_electrons / electrons
            } else {
                0.0
            },
            h2_mol: gases.h2,
            cl2_mol: gases.cl2,
            o2_mol: gases.o2,
            co2_mol: gases.co2,
            anode_steam_mol: gases.anode_steam,
            cathode_steam_mol: gases.cathode_steam,
            chlorate_formed_mol: total.chlorate,
            anode_used_mol: total.anode_used,
            carbon_sludge_mol: total.carbon_sludge,
            salt_dissolved_mol: total.salt_dissolved,
            salt_out_mol: total.salt_out,
            enthalpy_change_j,
            heat_released_j: electric_energy_j - enthalpy_change_j,
            stopped,
            anode_gas,
            cathode_gas,
        };
        *self = state;
        Ok(report)
    }
}

impl StepTally {
    fn add(&mut self, o: &Self) {
        let g = &mut self.gases;
        g.h2 += o.gases.h2;
        g.cl2 += o.gases.cl2;
        g.o2 += o.gases.o2;
        g.co2 += o.gases.co2;
        g.anode_steam += o.gases.anode_steam;
        g.cathode_steam += o.gases.cathode_steam;
        self.oh_migrated += o.oh_migrated;
        self.oh_diffused += o.oh_diffused;
        self.chlorate += o.chlorate;
        self.anode_used += o.anode_used;
        self.carbon_sludge += o.carbon_sludge;
        self.salt_dissolved += o.salt_dissolved;
        self.salt_out += o.salt_out;
        self.oxygen_direct_electrons += o.oxygen_direct_electrons;
    }
}

fn check_settings(area_m2: f64, temperature_k: f64, pressure_pa: f64) -> Result<(), Error> {
    let v = params()?.validity;
    if !(area_m2.is_finite() && area_m2 > 0.0) {
        return Err(Error::Input("electrode area must be positive"));
    }
    if !(temperature_k.is_finite() && (ict::MIN_K..=ict::MAX_K).contains(&temperature_k)) {
        return Err(Error::Range("temperature outside the conductivity tables"));
    }
    if !(pressure_pa.is_finite() && (v.minimum_pa..=v.maximum_pa).contains(&pressure_pa)) {
        return Err(Error::Range("pressure outside the diaphragm cell range"));
    }
    Ok(())
}

/// Molar enthalpies at one temperature, J/mol.
struct Enthalpy {
    water: f64,
    steam: f64,
    na: f64,
    cl: f64,
    oh: f64,
    chlorate: f64,
    halite: f64,
    carbon: f64,
    h2: f64,
    o2: f64,
    cl2: f64,
    co2: f64,
}

impl Enthalpy {
    fn at(t: f64) -> Result<Self, Error> {
        let d = inputs()?;
        let thermal = &crate::electro::params::params()?.thermal;
        let dt = t - REFERENCE_K;
        let water_cp = thermal.solution_cp_j_per_kg_k * super::params::molar_mass("H2O")?;
        let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        let cp_298 = |id: &str| -> Result<f64, Error> {
            ledger
                .property(id)
                .and_then(|p| {
                    p.values
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .find(|r| (r[0] - REFERENCE_K).abs() < 1e-6)
                        .map(|r| r[1])
                })
                .ok_or_else(|| Error::Data(format!("missing 298.15 K row in {id}")))
        };
        Ok(Self {
            water: d.dfh_water + water_cp * dt,
            steam: d.dfh_steam + cp_298("usgs.steam.heat_capacity")? * dt,
            na: d.dfh_na_ion,
            cl: d.dfh_cl_ion,
            oh: d.dfh_oh_ion,
            chlorate: d.dfh_chlorate_ion,
            halite: d.dfh_halite,
            carbon: thermal.graphite_cp_j_per_mol_k * dt,
            h2: thermal.h2_cp_j_per_mol_k * dt,
            o2: thermal.o2_cp_j_per_mol_k * dt,
            cl2: d.cp_chlorine * dt,
            co2: d.dfh_co2 + cp_298("usgs.carbon_dioxide.heat_capacity")? * dt,
        })
    }

    fn liquor(&self, l: &Liquor) -> f64 {
        l.water_mol * self.water
            + l.na_mol * self.na
            + l.cl_mol * self.cl
            + l.oh_mol * self.oh
            + l.chlorate_mol * self.chlorate
            + l.salt_solid_mol * self.halite
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hydroxide_flux_joins_diffusion_and_migration() {
        // No current: pure diffusion c/R.
        let (j, m) = hydroxide_flux(0.0, 2000.0, 1.0e7);
        assert!((j - 2.0e-4).abs() < 1e-12 && m == 0.0);
        // Strong migration: the diffusive part vanishes.
        let (j, m) = hydroxide_flux(1.0e-2, 2000.0, 1.0e7);
        assert!((j - m) / m < 1e-12);
        // Between: above both, below their sum.
        let (j, m) = hydroxide_flux(2.0e-4, 2000.0, 1.0e7);
        assert!(j > m && j > 2.0e-4 && j < m + 2.0e-4);
        // No hydroxide, no flux.
        assert_eq!(hydroxide_flux(1.0e-3, 0.0, 1.0e7), (0.0, 0.0));
    }
}
