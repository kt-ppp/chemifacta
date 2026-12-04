//! The copper refining cell: a crude copper anode dissolving into a copper
//! sulphate and sulphuric acid bath and refined copper growing on a cathode
//! sheet. The impurities of the anode go to the slime, the bath or the
//! cathode by the rules of `docs/process/ELEC3b.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::{Params, params},
    species::{BATH, CRUDE_ANODE, Inv, SLIME, STARTER_SHEET, Sp},
};
use crate::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA, Error, FARADAY_C_PER_MOL, check_conservation,
        conductivity::{ConductivityReport, ElectrolyteComposition, evaluate_conductivity},
        kinetics::{
            HalfReactionTerm, anode_terms, cathode_terms, fraction_for, solve_electrode_potential,
        },
        params::{ElectrodeMaterial, HalfReaction, check_temperature},
        thermo::nernst_equilibria,
        thermo_298,
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefiningStop {
    /// The anode was all dissolved.
    AnodeConsumed,
    /// The bath left the range of the conductivity model.
    BathRange,
}

impl RefiningStop {
    pub fn error(self) -> Error {
        match self {
            Self::AnodeConsumed => Error::Range("the anode is used up"),
            Self::BathRange => Error::Range("the bath left the range of the model"),
        }
    }
}

/// The refining bath's own exchange current density for Cu2+/Cu (ELEC3d: the bench's
/// value in `electro.toml` is a provisional one for a stirred 1 M bath at 25 C).
fn set_copper_exchange_current(terms: &mut [HalfReactionTerm], j0_a_per_m2: f64) {
    for t in terms {
        if t.reaction == HalfReaction::CopperRedox {
            t.j0_a_per_m2 = j0_a_per_m2;
        }
    }
}

/// What the bath holds, per litre, at a temperature.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BathConcentrations {
    pub volume_m3: f64,
    /// Copper (II) as copper, g/L.
    pub copper_g_per_l: f64,
    /// Free acid as H2SO4, g/L (all the hydrogen ion counted).
    pub acid_g_per_l: f64,
    pub nickel_g_per_l: f64,
    pub iron_g_per_l: f64,
    /// Arsenious acid as arsenic, g/L.
    pub arsenic_g_per_l: f64,
    pub chloride_g_per_l: f64,
    pub chloride_mol_per_kgw: f64,
}

/// The voltage of the cell at one moment and its parts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RefiningVoltage {
    pub current_a: f64,
    pub current_density_a_per_m2: f64,
    pub terminal_v: f64,
    /// Concentration-difference part: the anode and cathode sit in the same
    /// bath, so zero here [simplification].
    pub reversible_v: f64,
    pub anode_overpotential_v: f64,
    pub cathode_overpotential_v: f64,
    /// Bath between the plates.
    pub bath_ohmic_v: f64,
    /// Contact and slime film.
    pub contact_and_film_v: f64,
    pub bath_conductivity_s_per_m: f64,
}

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefiningRunReport {
    pub run_s: f64,
    pub stopped: Option<RefiningStop>,
    pub charge_c: f64,
    pub start_voltage: RefiningVoltage,
    pub end_voltage: RefiningVoltage,
    pub work_j: f64,
    /// Enthalpy change of the species with known formation enthalpies.
    pub enthalpy_change_j: f64,
    /// Heat given to the thermostat: work minus the enthalpy change.
    pub heat_j: f64,
    /// Mol of impurity species formed or consumed, whose enthalpies are not
    /// in the model.
    pub unmodelled_mol: f64,
    /// Share of the charge that went to copper, hydrogen and each impurity.
    pub cathode_copper_efficiency: f64,
    pub cathode_hydrogen_share: f64,
    pub cathode_impurity_share: f64,
    pub anode_loss_kg: f64,
    pub cathode_gain_kg: f64,
    pub slime_kg: f64,
    pub hydrogen_mol: f64,
    pub oxygen_absorbed_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefiningCell {
    pub anode: Inv,
    pub cathode: Inv,
    pub bath: Inv,
    /// Everything that has fallen from the anode and lies in the bath.
    pub slime: Inv,
    /// The copper of the cathode when it was put in.
    pub cathode_start_cu_mol: f64,
    pub area_m2: f64,
    pub gap_m: f64,
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub cumulative_charge_c: f64,
    pub elapsed_s: f64,
    /// The bath has been short of copper or nearly neutral during a run.
    pub was_short_of_copper: bool,
    pub was_nearly_neutral: bool,
}

/// kg per mol of the species the cell tracks, once per run.
struct Masses {
    cu: f64,
    ni: f64,
    fe: f64,
    as_: f64,
    water: f64,
    h2so4: f64,
    all: BTreeMap<Sp, f64>,
}

impl Masses {
    fn new(elements: &ElementTable) -> Result<Self, Error> {
        let mut all = BTreeMap::new();
        for s in Sp::ALL {
            all.insert(s, s.kg_per_mol(elements)?);
        }
        Ok(Self {
            cu: all[&Sp::Cu],
            ni: all[&Sp::Ni],
            fe: all[&Sp::Fe],
            as_: all[&Sp::As],
            water: all[&Sp::Water],
            h2so4: all[&Sp::SulfuricAcid],
            all,
        })
    }

    fn of(&self, inv: &Inv) -> f64 {
        inv.0.iter().map(|(s, n)| n * self.all[s]).sum()
    }
}

fn aqueous_only(inv: &Inv) -> bool {
    inv.0.iter().all(|(s, n)| {
        *n == 0.0
            || matches!(
                s,
                Sp::Water
                    | Sp::HPlus
                    | Sp::So4
                    | Sp::Cu2Plus
                    | Sp::Cl
                    | Sp::Ni2Plus
                    | Sp::Fe2Plus
                    | Sp::H3AsO3
            )
    })
}

fn solid_only(inv: &Inv) -> bool {
    inv.0.iter().all(|(s, n)| {
        *n == 0.0 || (s.is_solid() && !matches!(s, Sp::Chalcanthite | Sp::Morenosite))
    })
}

fn charge_of(inv: &Inv) -> f64 {
    inv.get(Sp::HPlus) + 2.0 * (inv.get(Sp::Cu2Plus) + inv.get(Sp::Ni2Plus) + inv.get(Sp::Fe2Plus))
        - 2.0 * inv.get(Sp::So4)
        - inv.get(Sp::Cl)
}

fn composition_of(bath: &Inv, m: &Masses) -> ElectrolyteComposition {
    ElectrolyteComposition {
        water_kg: bath.get(Sp::Water) * m.water,
        h_net_mol: bath.get(Sp::HPlus),
        na_mol: 0.0,
        k_mol: 0.0,
        cl_mol: bath.get(Sp::Cl),
        so4_mol: bath.get(Sp::So4),
        cu_mol: bath.get(Sp::Cu2Plus),
        // Nickel and iron sulphates are counted with the ion of nearest
        // mobility in the conductivity model [simplification].
        zn_mol: bath.get(Sp::Ni2Plus) + bath.get(Sp::Fe2Plus),
    }
}

fn concentrations_of(bath: &Inv, m: &Masses, r: &ConductivityReport) -> BathConcentrations {
    let v = r.volume_m3;
    let per_l = |mol: f64, kg_per_mol: f64| mol * kg_per_mol / v;
    let water_kg = bath.get(Sp::Water) * m.water;
    BathConcentrations {
        volume_m3: v,
        copper_g_per_l: per_l(bath.get(Sp::Cu2Plus), m.cu),
        acid_g_per_l: per_l(0.5 * bath.get(Sp::HPlus), m.h2so4),
        nickel_g_per_l: per_l(bath.get(Sp::Ni2Plus), m.ni),
        iron_g_per_l: per_l(bath.get(Sp::Fe2Plus), m.fe),
        arsenic_g_per_l: per_l(bath.get(Sp::H3AsO3), m.as_),
        chloride_g_per_l: per_l(bath.get(Sp::Cl), 0.035453),
        chloride_mol_per_kgw: bath.get(Sp::Cl) / water_kg,
    }
}

/// The concentrations of a bath alone at `temperature_k` (for analysis).
pub fn bath_concentrations_of(
    bath: &Inv,
    temperature_k: f64,
    elements: &ElementTable,
) -> Result<BathConcentrations, Error> {
    check_temperature(temperature_k)?;
    if !aqueous_only(bath) || bath.get(Sp::Water) <= 0.0 {
        return Err(Error::Input("the bath must be an aqueous solution"));
    }
    let m = Masses::new(elements)?;
    let r = evaluate_conductivity(
        &composition_of(bath, &m),
        temperature_k,
        ATMOSPHERIC_PRESSURE_PA,
    )?;
    Ok(concentrations_of(bath, &m, &r))
}

impl RefiningCell {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        anode: &Lot,
        cathode: &Lot,
        bath: &Lot,
        area_m2: f64,
        gap_m: f64,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        let p = params()?;
        for lot in [anode, cathode, bath] {
            lot.validate(elements)?;
        }
        let (anode, cathode, bath) = (
            Inv::from_lot(anode)?,
            Inv::from_lot(cathode)?,
            Inv::from_lot(bath)?,
        );
        if !(solid_only(&anode) && solid_only(&cathode) && anode.get(Sp::Cu) > 0.0) {
            return Err(Error::Input("the anode and cathode must be crude copper"));
        }
        if cathode.get(Sp::Cu) <= 0.0 {
            return Err(Error::Input("the cathode must be a copper sheet"));
        }
        if !aqueous_only(&bath) || bath.get(Sp::Water) <= 0.0 {
            return Err(Error::Input("the bath must be an aqueous solution"));
        }
        if charge_of(&bath).abs() > 1e-9 * (bath.get(Sp::Water) + 1.0) {
            return Err(Error::Balance(
                "the bath is not electrically neutral".into(),
            ));
        }
        if !(area_m2.is_finite() && area_m2 > 0.0) {
            return Err(Error::Input("electrode area must be positive"));
        }
        if !(gap_m.is_finite() && gap_m >= p.bench.minimum_gap_m && gap_m <= p.bench.maximum_gap_m)
        {
            return Err(Error::Range("electrode gap outside the cell's range"));
        }
        check_temperature(temperature_k)?;
        if temperature_k < p.validity.minimum_k || temperature_k > p.validity.maximum_k {
            return Err(Error::Range("bath temperature outside the refining range"));
        }
        let cathode_start_cu_mol = cathode.get(Sp::Cu);
        Ok(Self {
            anode,
            cathode,
            bath,
            slime: Inv::default(),
            cathode_start_cu_mol,
            area_m2,
            gap_m,
            temperature_k,
            pressure_pa: ATMOSPHERIC_PRESSURE_PA,
            cumulative_charge_c: 0.0,
            elapsed_s: 0.0,
            was_short_of_copper: false,
            was_nearly_neutral: false,
        })
    }

    /// Anode, cathode, bath and slime as lots.
    pub fn lots(&self) -> [Lot; 4] {
        [
            self.anode.lot(CRUDE_ANODE, ""),
            self.cathode.lot(STARTER_SHEET, ""),
            self.bath.lot(BATH, ""),
            self.slime.lot(SLIME, ""),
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

    fn composition(&self, m: &Masses) -> ElectrolyteComposition {
        composition_of(&self.bath, m)
    }

    fn report(&self, m: &Masses, temperature_k: f64) -> Result<ConductivityReport, Error> {
        evaluate_conductivity(&self.composition(m), temperature_k, self.pressure_pa)
    }

    fn concentrations_from(&self, m: &Masses, r: &ConductivityReport) -> BathConcentrations {
        concentrations_of(&self.bath, m, r)
    }

    /// The bath's concentrations at `temperature_k` (for analysis).
    pub fn bath_concentrations(
        &self,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<BathConcentrations, Error> {
        let m = Masses::new(elements)?;
        let r = self.report(&m, temperature_k)?;
        Ok(self.concentrations_from(&m, &r))
    }

    fn fault_neutral(p: &Params, c: &BathConcentrations) -> f64 {
        1.0 / (1.0 + (c.acid_g_per_l / p.codeposition.neutral_acid_half_g_per_l).powi(2))
    }

    fn fault_starved(p: &Params, c: &BathConcentrations) -> f64 {
        1.0 / (1.0 + (c.copper_g_per_l / p.codeposition.starved_copper_half_g_per_l).powi(2))
    }

    /// Cuprous share of the copper dissolving at the anode.
    fn cuprous_share(p: &Params, j: f64, acid_g_per_l: f64) -> f64 {
        let a = &p.anode;
        (a.cuprous_share_reference
            * (a.cuprous_reference_current_density_a_per_m2 / j).powf(a.cuprous_current_exponent)
            * (acid_g_per_l / a.cuprous_reference_acid_g_per_l).powf(a.cuprous_acid_exponent))
        .clamp(0.0, a.cuprous_share_maximum)
    }

    /// Terminal voltage and the share of the cathode current that makes
    /// hydrogen, for the bath as it is.
    fn voltage(
        &self,
        m: &Masses,
        r: &ConductivityReport,
        current_a: f64,
        temperature_k: f64,
    ) -> Result<(RefiningVoltage, f64), Error> {
        let p = params()?;
        let j = current_a / self.area_m2;
        let eq = nernst_equilibria(r, self.pressure_pa)?;
        let mut cat = cathode_terms(
            ElectrodeMaterial::Copper,
            r,
            &eq,
            p.validity.stirred,
            true,
            true,
        )?;
        set_copper_exchange_current(&mut cat, p.kinetics.copper_exchange_current_a_per_m2);
        let (e_c, parts_c) = solve_electrode_potential(-j, &cat, temperature_k, eq.e_eq_cu_v)?;
        let mut ano = anode_terms(
            ElectrodeMaterial::Copper,
            &eq,
            self.anode.get(Sp::Cu),
            0.0,
            false,
        )?;
        set_copper_exchange_current(&mut ano, p.kinetics.copper_exchange_current_a_per_m2);
        let (e_a, _) = solve_electrode_potential(j, &ano, temperature_k, eq.e_eq_cu_v)?;
        let f_her = fraction_for(HalfReaction::HydrogenEvolution, &cat, &parts_c);
        let film_kg = p.anode.film_adherent_share * m.of(&self.slime);
        let film_thickness_m = film_kg / (p.anode.film_bulk_density_kg_per_m3 * self.area_m2);
        let film_ohm_m2 = p.anode.film_resistivity_ohm_m * film_thickness_m;
        let bath_ohm = self.gap_m / (r.kappa_s_per_m * self.area_m2);
        let other_ohm = (p.anode.contact_resistance_ohm_m2 + film_ohm_m2) / self.area_m2;
        let eta_a = (e_a - eq.e_eq_cu_v).max(0.0);
        let eta_c = (eq.e_eq_cu_v - e_c).max(0.0);
        let bath_v = current_a * bath_ohm;
        let other_v = current_a * other_ohm;
        Ok((
            RefiningVoltage {
                current_a,
                current_density_a_per_m2: j,
                terminal_v: eta_a + eta_c + bath_v + other_v,
                reversible_v: 0.0,
                anode_overpotential_v: eta_a,
                cathode_overpotential_v: eta_c,
                bath_ohmic_v: bath_v,
                contact_and_film_v: other_v,
                bath_conductivity_s_per_m: r.kappa_s_per_m,
            },
            f_her,
        ))
    }

    /// The voltage the supply would need now at `current_a`.
    pub fn voltage_now(
        &self,
        current_a: f64,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<RefiningVoltage, Error> {
        let m = Masses::new(elements)?;
        let r = self.report(&m, temperature_k)?;
        Ok(self.voltage(&m, &r, current_a, temperature_k)?.0)
    }

    /// One substep of `dt_s` seconds at `current_a`. Returns the seconds that
    /// were run (shorter when the anode ran out) and what happened.
    fn advance(
        &mut self,
        m: &Masses,
        current_a: f64,
        dt_s: f64,
        temperature_k: f64,
        out: &mut RunTotals,
    ) -> Result<Option<RefiningStop>, Error> {
        let p = params()?;
        let r = self.report(m, temperature_k)?;
        let c = self.concentrations_from(m, &r);
        let (v, f_her) = self.voltage(m, &r, current_a, temperature_k)?;
        let j = v.current_density_a_per_m2;
        let neutral = Self::fault_neutral(p, &c);
        let starved = Self::fault_starved(p, &c);
        if neutral > 0.5 {
            self.was_nearly_neutral = true;
        }
        if starved > 0.5 {
            self.was_short_of_copper = true;
        }
        let fault = neutral.max(starved);
        let cd = &p.codeposition;
        let protection = c.chloride_mol_per_kgw
            / (c.chloride_mol_per_kgw + cd.chloride_protection_half_mol_per_kgw);
        let s_ag = cd.silver_dissolving_share_at_full_fault * neutral * (1.0 - protection);
        let x = Self::cuprous_share(p, j, c.acid_g_per_l);

        // Electrons the anode can give before it is all dissolved.
        let n_cu = self.anode.get(Sp::Cu);
        let (n_ni, n_fe, n_as, n_sb, n_pb, n_ag) = (
            self.anode.get(Sp::Ni),
            self.anode.get(Sp::Fe),
            self.anode.get(Sp::As),
            self.anode.get(Sp::Sb),
            self.anode.get(Sp::Pb),
            self.anode.get(Sp::Ag),
        );
        let z_tot =
            n_cu * (2.0 - x) + 2.0 * (n_ni + n_fe + n_pb) + 3.0 * (n_as + n_sb) + s_ag * n_ag;
        if z_tot <= 0.0 {
            return Ok(Some(RefiningStop::AnodeConsumed));
        }
        let mut dt = dt_s;
        let mut stop = None;
        let n_e_full = current_a * dt / FARADAY_C_PER_MOL;
        let n_e = if n_e_full >= z_tot {
            dt *= z_tot / n_e_full;
            stop = Some(RefiningStop::AnodeConsumed);
            z_tot
        } else {
            n_e_full
        };
        let phi = n_e / z_tot;
        let q_c = n_e * FARADAY_C_PER_MOL;

        // Anode: the surface layer dissolves.
        let cu_r = phi * n_cu;
        let (ni_r, fe_r, as_r, sb_r, pb_r, ag_r) = (
            phi * n_ni,
            phi * n_fe,
            phi * n_as,
            phi * n_sb,
            phi * n_pb,
            phi * n_ag,
        );
        let ag_dissolved = s_ag * ag_r;
        self.anode.take(Sp::Cu, cu_r)?;
        self.bath.add(Sp::Cu2Plus, cu_r * (1.0 - 0.5 * x));
        self.slime.add(Sp::Cu, cu_r * 0.5 * x);
        self.anode.take(Sp::Ni, ni_r)?;
        self.bath.add(Sp::Ni2Plus, ni_r);
        self.anode.take(Sp::Fe, fe_r)?;
        self.bath.add(Sp::Fe2Plus, fe_r);
        self.anode.take(Sp::As, as_r)?;
        self.bath.add(Sp::H3AsO3, as_r);
        self.bath.add(Sp::HPlus, 3.0 * as_r);
        self.bath.add(Sp::Water, -3.0 * as_r);
        self.anode.take(Sp::Sb, sb_r)?;
        self.slime.add(Sp::Sb2O3, 0.5 * sb_r);
        self.bath.add(Sp::HPlus, 3.0 * sb_r);
        self.bath.add(Sp::Water, -1.5 * sb_r);
        self.anode.take(Sp::Pb, pb_r)?;
        self.slime.add(Sp::PbSO4, pb_r);
        self.bath.add(Sp::So4, -pb_r);
        self.anode.take(Sp::Ag, ag_r)?;
        self.slime.add(Sp::Ag, ag_r - ag_dissolved);
        self.cathode.add(Sp::Ag, ag_dissolved);
        for sp in [Sp::Au, Sp::Cu2O, Sp::As2O3, Sp::Sb2O3] {
            let n = phi * self.anode.get(sp);
            self.anode.take(sp, n)?;
            self.slime.add(sp, n);
        }

        // Cathode: hydrogen, the metals that go with copper, then copper.
        let f_ag = ag_dissolved / n_e;
        let f_as_wish = cd.arsenic_share_at_full_fault * fault * c.arsenic_g_per_l
            / (c.arsenic_g_per_l + cd.arsenic_half_g_per_l);
        let f_fe_wish = cd.iron_share_at_full_fault * starved * c.iron_g_per_l
            / (c.iron_g_per_l + cd.iron_half_g_per_l);
        let room = (1.0 - f_her - f_ag).max(0.0);
        let wish = f_as_wish + f_fe_wish;
        let scale = if wish > room { room / wish } else { 1.0 };
        let (mut f_as, mut f_fe) = (f_as_wish * scale, f_fe_wish * scale);
        // Not more than the bath holds.
        f_as = f_as.min(3.0 * self.bath.get(Sp::H3AsO3) / n_e * 0.999);
        f_fe = f_fe.min(2.0 * self.bath.get(Sp::Fe2Plus) / n_e * 0.999);
        let f_cu = 1.0 - f_her - f_ag - f_as - f_fe;
        if f_cu < -1e-9 {
            return Err(Error::Range(
                "the cathode current is all taken by other reactions",
            ));
        }
        let f_cu = f_cu.max(0.0);
        let cu_dep = f_cu * n_e / 2.0;
        let h2 = f_her * n_e / 2.0;
        let as_dep = f_as * n_e / 3.0;
        let fe_dep = f_fe * n_e / 2.0;
        self.bath.take(Sp::Cu2Plus, cu_dep)?;
        self.cathode.add(Sp::Cu, cu_dep);
        self.bath.take(Sp::HPlus, 2.0 * h2)?;
        self.bath.take(Sp::H3AsO3, as_dep)?;
        self.bath.take(Sp::HPlus, 3.0 * as_dep)?;
        self.bath.add(Sp::Water, 3.0 * as_dep);
        self.cathode.add(Sp::As, as_dep);
        self.bath.take(Sp::Fe2Plus, fe_dep)?;
        self.cathode.add(Sp::Fe, fe_dep);

        // Slime carried onto the cathode with the copper.
        let slime_kg = m.of(&self.slime);
        if slime_kg > 0.0 && cu_dep > 0.0 {
            let bath_kg = m.of(&self.bath);
            let susp = cd.suspended_slime_share * slime_kg;
            let carried = (cd.mechanical_coefficient
                * (j / cd.mechanical_reference_current_density_a_per_m2)
                    .powf(cd.mechanical_exponent)
                * susp
                / bath_kg
                * cu_dep
                * m.cu)
                .min(cd.mechanical_maximum_share_of_suspended * susp);
            let share = carried / slime_kg;
            let moved: Vec<(Sp, f64)> = self.slime.0.iter().map(|(s, n)| (*s, n * share)).collect();
            for (s, n) in moved {
                self.slime.take(s, n)?;
                self.cathode.add(s, n);
            }
        }

        // The slime changes slowly in the acid.
        let hours = dt / 3600.0;
        let acid_factor = (c.acid_g_per_l / p.slime.reference_acid_g_per_l).max(0.0);
        let approach = |k_per_h: f64| 1.0 - (-k_per_h * acid_factor * hours).exp();
        let mut o2_absorbed = 0.0;
        let d = (self.slime.get(Sp::Cu2O) * approach(p.slime.cuprous_oxide_per_h))
            .min(0.5 * self.bath.get(Sp::HPlus));
        if d > 0.0 {
            self.slime.take(Sp::Cu2O, d)?;
            self.slime.add(Sp::Cu, d);
            self.bath.add(Sp::Cu2Plus, d);
            self.bath.add(Sp::HPlus, -2.0 * d);
            self.bath.add(Sp::Water, d);
        }
        let d = (self.slime.get(Sp::Cu) * approach(p.slime.copper_powder_per_h))
            .min(0.5 * self.bath.get(Sp::HPlus));
        if d > 0.0 {
            self.slime.take(Sp::Cu, d)?;
            self.bath.add(Sp::Cu2Plus, d);
            self.bath.add(Sp::HPlus, -2.0 * d);
            self.bath.add(Sp::Water, d);
            o2_absorbed += 0.5 * d;
        }
        let d = self.slime.get(Sp::As2O3) * approach(p.slime.arsenic_trioxide_per_h);
        if d > 0.0 {
            self.slime.take(Sp::As2O3, d)?;
            self.bath.add(Sp::Water, -3.0 * d);
            self.bath.add(Sp::H3AsO3, 2.0 * d);
        }
        if self.bath.get(Sp::Water) <= 0.0 {
            return Err(Error::Range("the bath dried up"));
        }

        self.cumulative_charge_c += q_c;
        self.elapsed_s += dt;
        out.run_s += dt;
        out.charge_c += q_c;
        out.work_j += v.terminal_v * q_c;
        out.cu_mol += cu_dep;
        out.h2_mol += h2;
        out.o2_absorbed_mol += o2_absorbed;
        out.n_e += n_e;
        out.n_e_hydrogen += f_her * n_e;
        out.n_e_impurity += (f_as + f_fe + f_ag) * n_e;
        Ok(stop)
    }

    /// Pass `current_a` for `duration_s` with the bath held at
    /// `temperature_k`. Elements and charge are checked at the end.
    pub fn run(
        &mut self,
        current_a: f64,
        duration_s: f64,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<RefiningRunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(current_a.is_finite() && current_a > 0.0) {
            return Err(Error::Input("current must be positive"));
        }
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range("run duration outside the model's range"));
        }
        check_temperature(temperature_k)?;
        if temperature_k < v.minimum_k || temperature_k > v.maximum_k {
            return Err(Error::Range("bath temperature outside the refining range"));
        }
        let j = current_a / self.area_m2;
        if j < v.minimum_current_density_a_per_m2 || j > v.maximum_current_density_a_per_m2 {
            return Err(Error::Range(
                "current density outside the range of the refining cell",
            ));
        }
        let m = Masses::new(elements)?;
        let before_lots = self.lots();
        let before = (
            self.anode.clone(),
            self.cathode.clone(),
            self.bath.clone(),
            self.slime.clone(),
        );
        let (anode_kg0, cathode_kg0) = (m.of(&self.anode), m.of(&self.cathode));
        self.temperature_k = temperature_k;
        let r0 = self.report(&m, temperature_k)?;
        let (start_voltage, _) = self.voltage(&m, &r0, current_a, temperature_k)?;
        let steps = ((duration_s / v.max_substep_s).ceil() as usize).clamp(1, 600);
        let dt = duration_s / steps as f64;
        let mut totals = RunTotals::default();
        let mut stopped = None;
        for _ in 0..steps {
            match self.advance(&m, current_a, dt, temperature_k, &mut totals) {
                Ok(None) => {}
                Ok(Some(stop)) => {
                    stopped = Some(stop);
                    break;
                }
                Err(Error::Range(_)) if totals.run_s > 0.0 => {
                    stopped = Some(RefiningStop::BathRange);
                    break;
                }
                Err(e) => {
                    // Leave the cell as it was.
                    (self.anode, self.cathode, self.bath, self.slime) = before;
                    return Err(e);
                }
            }
        }
        let end_voltage = match self.voltage_now(current_a, temperature_k, elements) {
            Ok(v) => v,
            Err(_) => start_voltage,
        };
        let after_lots = self.lots();
        let mut gone = BTreeMap::new();
        if totals.h2_mol > 0.0 {
            gone.insert("H2".to_owned(), totals.h2_mol);
        }
        if totals.o2_absorbed_mol > 0.0 {
            gone.insert("O2".to_owned(), -totals.o2_absorbed_mol);
        }
        check_conservation(
            &before_lots.iter().collect::<Vec<_>>(),
            &after_lots.iter().collect::<Vec<_>>(),
            &gone,
            "copper refining run",
            elements,
        )?;
        // Energy: the formation enthalpies the model has.
        let enthalpy_change_j = {
            let t = thermo_298()?;
            let h = |inv: &Inv| {
                inv.get(Sp::Cu2Plus) * t.cu_2plus.df_h_j
                    + inv.get(Sp::Water) * t.water_liquid.df_h_j
                    + inv.get(Sp::So4) * t.sulfate_ion.df_h_j
                    + inv.get(Sp::Cl) * t.chloride_ion.df_h_j
                    + inv.get(Sp::HPlus) * t.hydrogen_ion.df_h_j
            };
            let h_before = h(&before.0) + h(&before.1) + h(&before.2) + h(&before.3);
            let h_after = h(&self.anode) + h(&self.cathode) + h(&self.bath) + h(&self.slime);
            h_after - h_before
        };
        let unmodelled_mol = [
            Sp::Ni,
            Sp::Fe,
            Sp::Pb,
            Sp::As,
            Sp::Sb,
            Sp::Ag,
            Sp::Au,
            Sp::Cu2O,
            Sp::As2O3,
            Sp::Sb2O3,
            Sp::PbSO4,
            Sp::Ni2Plus,
            Sp::Fe2Plus,
            Sp::H3AsO3,
        ]
        .into_iter()
        .map(|s| {
            let b = before.0.get(s) + before.1.get(s) + before.2.get(s) + before.3.get(s);
            let a = self.anode.get(s) + self.cathode.get(s) + self.bath.get(s) + self.slime.get(s);
            (a - b).abs()
        })
        .sum();
        let n_e = totals.n_e.max(1e-300);
        Ok(RefiningRunReport {
            run_s: totals.run_s,
            stopped,
            charge_c: totals.charge_c,
            start_voltage,
            end_voltage,
            work_j: totals.work_j,
            enthalpy_change_j,
            heat_j: totals.work_j - enthalpy_change_j,
            unmodelled_mol,
            cathode_copper_efficiency: 2.0 * totals.cu_mol / n_e,
            cathode_hydrogen_share: totals.n_e_hydrogen / n_e,
            cathode_impurity_share: totals.n_e_impurity / n_e,
            anode_loss_kg: anode_kg0 - m.of(&self.anode),
            cathode_gain_kg: m.of(&self.cathode) - cathode_kg0,
            slime_kg: m.of(&self.slime),
            hydrogen_mol: totals.h2_mol,
            oxygen_absorbed_mol: totals.o2_absorbed_mol,
        })
    }
}

#[derive(Debug, Default)]
struct RunTotals {
    run_s: f64,
    charge_c: f64,
    work_j: f64,
    cu_mol: f64,
    h2_mol: f64,
    o2_absorbed_mol: f64,
    n_e: f64,
    n_e_hydrogen: f64,
    n_e_impurity: f64,
}
