//! The wet copper tank: a stirred, open tank holding solids (ore, iron,
//! precipitated copper) and an aqueous liquor.
//!
//! Reactions (all balanced in the element and the charge; `NU` below):
//! 1. leaching `Cu2(OH)3Cl + 3 H+ -> 2 Cu2+ + Cl- + 3 H2O`;
//! 2. cementation `Cu2+ + Fe -> Cu + Fe2+`;
//! 3. iron in acid `Fe + 2 H+ -> Fe2+ + H2`;
//! 4. ferric ion on iron `2 Fe3+ + Fe -> 3 Fe2+`;
//! 5. oxygen on iron `Fe + 1/2 O2 + 2 H+ -> Fe2+ + H2O` (open tank);
//! 6. air oxidation `Fe2+ + 1/4 O2 + H+ -> Fe3+ + 1/2 H2O` (open tank);
//! 7. copper in ferric liquor `Cu + 2 Fe3+ -> Cu2+ + 2 Fe2+`;
//! 8. copper in aerated acid `Cu + 1/2 O2 + 2 H+ -> Cu2+ + H2O`.
//!
//! Each runs as `k * f(T) * area * concentration`; the iron consumed by
//! cementation is therefore what the liquor does to it, not a factor
//! (`docs/process/MET2.md`, decision 3). The rate constants are provisional.

use serde::{Deserialize, Serialize};

use super::{
    lots::{Grind, IronForm, cement_copper_area_m2_per_kg},
    params::{Params, params},
    species::{Inv, LIQUOR, Sp, WET_SOLIDS},
};
use crate::{
    electro::{
        ATMOSPHERIC_PRESSURE_PA, Error, check_conservation,
        conductivity::{ConductivityReport, ElectrolyteComposition, evaluate_conductivity},
        params::check_temperature,
        thermo_298,
    },
    element::ElementTable,
    metallurgy::lot::Lot,
};

const R_GAS: f64 = 8.314_462_618;
const REFERENCE_K: f64 = 298.15;

/// Species of the integration: atacamite, copper, iron, water, H+, Cu2+, Cl-,
/// Fe2+, Fe3+, then the gases H2 and O2 (which only leave or enter).
const AT: usize = 0;
const CU: usize = 1;
const FE: usize = 2;
const W: usize = 3;
const H: usize = 4;
const CU2: usize = 5;
const CL: usize = 6;
const FE2: usize = 7;
const FE3: usize = 8;
const H2: usize = 9;
const O2: usize = 10;
const N: usize = 11;
const SOLUTES: usize = 9;

pub const REACTIONS: usize = 8;
pub const R_LEACH: usize = 0;
pub const R_CEMENT: usize = 1;
pub const R_ACID_ON_IRON: usize = 2;
pub const R_FERRIC_ON_IRON: usize = 3;
pub const R_OXYGEN_ON_IRON: usize = 4;
pub const R_FERROUS_AIR: usize = 5;
pub const R_COPPER_FERRIC: usize = 6;
pub const R_COPPER_OXYGEN: usize = 7;

/// Stoichiometric numbers: row = reaction, column = species.
#[rustfmt::skip]
pub const NU: [[f64; N]; REACTIONS] = [
    //  AT    CU    FE    W     H     CU2   CL    FE2   FE3   H2    O2
    [-1.0,  0.0,  0.0,  3.0, -3.0,  2.0,  1.0,  0.0,  0.0,  0.0,  0.0],
    [ 0.0,  1.0, -1.0,  0.0,  0.0, -1.0,  0.0,  1.0,  0.0,  0.0,  0.0],
    [ 0.0,  0.0, -1.0,  0.0, -2.0,  0.0,  0.0,  1.0,  0.0,  1.0,  0.0],
    [ 0.0,  0.0, -1.0,  0.0,  0.0,  0.0,  0.0,  3.0, -2.0,  0.0,  0.0],
    [ 0.0,  0.0, -1.0,  1.0, -2.0,  0.0,  0.0,  1.0,  0.0,  0.0, -0.5],
    [ 0.0,  0.0,  0.0,  0.5, -1.0,  0.0,  0.0, -1.0,  1.0,  0.0, -0.25],
    [ 0.0, -1.0,  0.0,  0.0,  0.0,  1.0,  0.0,  2.0, -2.0,  0.0,  0.0],
    [ 0.0, -1.0,  0.0,  1.0, -2.0,  1.0,  0.0,  0.0,  0.0,  0.0, -0.5],
];

/// Why a run stopped before its time was up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TankStop {
    /// The liquor left the range of the speciation model.
    SolutionRange,
}

impl TankStop {
    pub fn error(self) -> Error {
        match self {
            Self::SolutionRange => Error::Range("the liquor left the range of the model"),
        }
    }
}

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TankRunReport {
    pub run_s: f64,
    pub stopped: Option<TankStop>,
    pub steps: u32,
    /// Extent of each reaction, mol (see the module's list).
    pub extents_mol: [f64; REACTIONS],
    pub hydrogen_mol: f64,
    pub oxygen_taken_mol: f64,
    pub atacamite_dissolved_kg: f64,
    /// Net change of the copper solid, kg (precipitated minus redissolved).
    pub copper_solid_change_kg: f64,
    pub iron_dissolved_kg: f64,
    /// Enthalpy change of the reactions with known formation enthalpies, J
    /// (all but the leaching: atacamite has no thermodynamic value).
    pub enthalpy_change_j: f64,
    /// Heat given to the thermostat: minus the enthalpy change.
    pub heat_j: f64,
    /// Extent of the leaching, whose heat is not modelled [unconfirmed].
    pub unmodelled_leach_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WetTank {
    pub solids: Inv,
    pub liquor: Inv,
    /// Surface of the atacamite grains, m2.
    pub atacamite_area_m2: f64,
    /// Iron in pieces (lump, sheet) and in fines (powder): amount and surface.
    pub iron_coarse_mol: f64,
    pub iron_fine_mol: f64,
    pub iron_coarse_area_m2: f64,
    pub iron_fine_area_m2: f64,
    pub temperature_k: f64,
    pub elapsed_s: f64,
    /// The tank has been open to the air in its last run.
    pub aerated: bool,
    /// Hydrogen was bubbling at the end of the last run.
    pub bubbling: bool,
    /// Largest charge the tank takes, kg (the bench's [validity] limit, or a
    /// plant's tank: MET2a-2).
    #[serde(default = "bench_limit_kg")]
    pub limit_kg: f64,
}

/// The bench tank's largest charge, kg ([validity] of the parameters).
fn bench_limit_kg() -> f64 {
    params().map_or(f64::INFINITY, |p| p.validity.max_tank_kg)
}

/// What a separation gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Separation {
    pub liquor: Lot,
    pub solids: Lot,
    pub iron: Option<Lot>,
}

/// kg per mol of the species, once per run.
struct Masses([f64; 12]);

impl Masses {
    fn new(elements: &ElementTable) -> Result<Self, Error> {
        let mut m = [0.0; 12];
        for (i, s) in Sp::ALL.into_iter().enumerate() {
            m[i] = s.kg_per_mol(elements)?;
        }
        Ok(Self(m))
    }

    fn of(&self, s: Sp) -> f64 {
        self.0[Sp::ALL.iter().position(|x| *x == s).unwrap_or(0)]
    }

    fn mass(&self, inv: &Inv) -> f64 {
        inv.0.iter().map(|(s, n)| n * self.of(*s)).sum()
    }
}

/// The liquor as the speciation model sees it.
#[derive(Debug, Clone, Copy)]
struct Spec {
    /// Free hydrogen ion, mol/m3.
    c_h: f64,
    /// Total copper(II), mol/m3.
    c_cu: f64,
    c_fe3: f64,
}

pub(crate) fn composition_of(liquor: &Inv, m_water: f64) -> ElectrolyteComposition {
    ElectrolyteComposition {
        water_kg: liquor.get(Sp::Water) * m_water,
        h_net_mol: liquor.get(Sp::HPlus),
        na_mol: 0.0,
        k_mol: 0.0,
        cl_mol: liquor.get(Sp::Cl),
        so4_mol: liquor.get(Sp::So4),
        cu_mol: liquor.get(Sp::Cu2Plus),
        // Iron salts are counted with the divalent ion of nearest mobility
        // (Fe3+ as 1.5 of them, for the charge) [simplification].
        zn_mol: liquor.get(Sp::Fe2Plus) + 1.5 * liquor.get(Sp::Fe3Plus),
    }
}

pub(crate) fn speciation(
    liquor: &Inv,
    temperature_k: f64,
    m_water: f64,
) -> Result<ConductivityReport, Error> {
    evaluate_conductivity(
        &composition_of(liquor, m_water),
        temperature_k,
        ATMOSPHERIC_PRESSURE_PA,
    )
}

fn spec_of(liquor: &Inv, temperature_k: f64, m_water: f64) -> Result<Spec, Error> {
    let r = speciation(liquor, temperature_k, m_water)?;
    let water_kg = liquor.get(Sp::Water) * m_water;
    Ok(Spec {
        c_h: r.h_free_molality * water_kg / r.volume_m3,
        c_cu: r.cu_total_molality * water_kg / r.volume_m3,
        c_fe3: liquor.get(Sp::Fe3Plus) / r.volume_m3,
    })
}

fn arrhenius(activation_kj_per_mol: f64, temperature_k: f64) -> f64 {
    (-activation_kj_per_mol * 1000.0 / R_GAS * (1.0 / temperature_k - 1.0 / REFERENCE_K)).exp()
}

fn ledger_scalar(id: &str) -> Result<f64, Error> {
    let ledger = crate::ledger::Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
    ledger
        .property(id)
        .filter(|p| p.values.len() == 1 && p.values[0].is_finite())
        .map(|p| p.values[0])
        .ok_or_else(|| Error::Data(format!("missing ledger property {id}")))
}

/// Enthalpy change per unit extent of each reaction at 298.15 K, J/mol; `None`
/// for the leaching (no thermodynamic value of atacamite).
pub fn reaction_enthalpies_j_per_mol() -> Result<[Option<f64>; REACTIONS], Error> {
    let t = thermo_298()?;
    let h_cu2 = t.cu_2plus.df_h_j;
    let h_w = t.water_liquid.df_h_j;
    let h_fe2 = ledger_scalar("usgs.fe_2plus_ion.formation_enthalpy")?;
    let h_fe3 = ledger_scalar("usgs.fe_3plus_ion.formation_enthalpy")?;
    // Elements, H+ (by convention), H2(g) and O2(g) have zero formation enthalpy.
    Ok([
        None,
        Some(h_fe2 - h_cu2),
        Some(h_fe2),
        Some(3.0 * h_fe2 - 2.0 * h_fe3),
        Some(h_fe2 + h_w),
        Some(h_fe3 + 0.5 * h_w - h_fe2),
        Some(h_cu2 + 2.0 * h_fe2 - 2.0 * h_fe3),
        Some(h_cu2 + h_w),
    ])
}

impl WetTank {
    /// A tank charged with `solids` and `liquids` (lots of any of the bench's
    /// materials; liquids may include oil of vitriol).
    pub fn new(
        solids: &[Lot],
        liquids: &[Lot],
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<Self, Error> {
        Self::with_limit(solids, liquids, temperature_k, elements, bench_limit_kg())
    }

    /// `new` for a plant's tank: the same model, with the charge limit
    /// `limit_kg` instead of the bench's [validity] (MET2a-2).
    pub fn with_limit(
        solids: &[Lot],
        liquids: &[Lot],
        temperature_k: f64,
        elements: &ElementTable,
        limit_kg: f64,
    ) -> Result<Self, Error> {
        let p = params()?;
        if !(limit_kg.is_finite() && limit_kg > 0.0) {
            return Err(Error::Input("tank limit must be positive"));
        }
        check_temperature(temperature_k)?;
        if temperature_k < p.validity.minimum_k || temperature_k > p.validity.maximum_k {
            return Err(Error::Range("tank temperature outside the model's range"));
        }
        let mut tank = Self {
            solids: Inv::default(),
            liquor: Inv::default(),
            atacamite_area_m2: 0.0,
            iron_coarse_mol: 0.0,
            iron_fine_mol: 0.0,
            iron_coarse_area_m2: 0.0,
            iron_fine_area_m2: 0.0,
            temperature_k,
            elapsed_s: 0.0,
            aerated: false,
            bubbling: false,
            limit_kg,
        };
        for lot in solids.iter().chain(liquids) {
            tank.absorb(lot, elements)?;
        }
        if tank.liquor.get(Sp::Water) <= 0.0 {
            return Err(Error::Input("a tank needs water"));
        }
        Ok(tank)
    }

    /// Put a lot into the tank: solids take the grind or form of their
    /// material, liquids join the liquor.
    pub fn absorb(&mut self, lot: &Lot, elements: &ElementTable) -> Result<(), Error> {
        lot.validate(elements)?;
        let inv = Inv::from_lot(lot)?;
        let kg = |sp: Sp| sp.kg_per_mol(elements);
        let grind = Grind::of_material(&lot.material).unwrap_or(Grind::Ground);
        let form = IronForm::of_material(&lot.material).unwrap_or(IronForm::Powder);
        let mut next = self.clone();
        for (sp, mol) in &inv.0 {
            let mol = *mol;
            if mol <= 0.0 {
                continue;
            }
            match sp {
                Sp::SulfuricAcid => {
                    next.liquor.add(Sp::HPlus, 2.0 * mol);
                    next.liquor.add(Sp::So4, mol);
                }
                Sp::Atacamite => {
                    next.solids.add(*sp, mol);
                    next.atacamite_area_m2 += grind.specific_area_m2_per_kg()? * mol * kg(*sp)?;
                }
                Sp::Fe => {
                    next.solids.add(*sp, mol);
                    let area = form.specific_area_m2_per_kg()? * mol * kg(*sp)?;
                    if form.is_coarse() {
                        next.iron_coarse_mol += mol;
                        next.iron_coarse_area_m2 += area;
                    } else {
                        next.iron_fine_mol += mol;
                        next.iron_fine_area_m2 += area;
                    }
                }
                s if s.is_solid() => next.solids.add(*s, mol),
                s => next.liquor.add(*s, mol),
            }
        }
        let water = next.liquor.get(Sp::Water);
        if next.liquor.charge().abs() > 1e-9 * (water + 1.0) {
            return Err(Error::Balance(
                "the liquor is not electrically neutral".into(),
            ));
        }
        let m = Masses::new(elements)?;
        let total = m.mass(&next.solids) + m.mass(&next.liquor);
        if total > self.limit_kg {
            return Err(Error::Range("the tank cannot hold that much"));
        }
        *self = next;
        Ok(())
    }

    /// Solids and liquor as lots.
    pub fn lots(&self) -> [Lot; 2] {
        [self.solids.lot(WET_SOLIDS, ""), self.liquor.lot(LIQUOR, "")]
    }

    pub fn validate(&self, elements: &ElementTable) -> Result<(), Error> {
        for l in self.lots() {
            l.validate(elements)?;
        }
        Ok(())
    }

    pub fn element_mol(
        &self,
        elements: &ElementTable,
    ) -> Result<std::collections::BTreeMap<String, f64>, Error> {
        let mut out = std::collections::BTreeMap::new();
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

    fn iron_area_m2(&self) -> f64 {
        self.iron_coarse_area_m2 + self.iron_fine_area_m2
    }

    fn amounts(&self) -> [f64; SOLUTES] {
        [
            self.solids.get(Sp::Atacamite),
            self.solids.get(Sp::Cu),
            self.solids.get(Sp::Fe),
            self.liquor.get(Sp::Water),
            self.liquor.get(Sp::HPlus),
            self.liquor.get(Sp::Cu2Plus),
            self.liquor.get(Sp::Cl),
            self.liquor.get(Sp::Fe2Plus),
            self.liquor.get(Sp::Fe3Plus),
        ]
    }

    /// Extent rate of each reaction, mol/s.
    fn rates(
        &self,
        spec: &Spec,
        n: &[f64; SOLUTES],
        aerated: bool,
        masses: &Masses,
        p: &Params,
    ) -> Result<[f64; REACTIONS], Error> {
        let t = self.temperature_k;
        let c = &p.cementation;
        let a_at = self.atacamite_area_m2;
        let a_fe = self.iron_area_m2();
        let a_cu = cement_copper_area_m2_per_kg()? * n[CU] * masses.of(Sp::Cu);
        let c_o2 = if aerated {
            c.dissolved_oxygen_mol_per_m3
        } else {
            0.0
        };
        let have = |x: f64| x > 0.0;
        let mut r = [0.0; REACTIONS];
        if have(n[AT]) {
            r[R_LEACH] = p.leach.rate_m_per_s
                * arrhenius(p.leach.activation_kj_per_mol, t)
                * a_at
                * spec.c_h;
        }
        if have(n[FE]) {
            r[R_CEMENT] =
                c.cu2_rate_m_per_s * arrhenius(c.cu2_activation_kj_per_mol, t) * a_fe * spec.c_cu;
            r[R_ACID_ON_IRON] =
                c.acid_rate_m_per_s * arrhenius(c.acid_activation_kj_per_mol, t) * a_fe * spec.c_h;
            // The rate of Fe3+ is per Fe3+; the extent of 2 Fe3+ + Fe is half of it.
            r[R_FERRIC_ON_IRON] = 0.5
                * c.ferric_rate_m_per_s
                * arrhenius(c.ferric_activation_kj_per_mol, t)
                * a_fe
                * spec.c_fe3;
            // The rate of O2 is per O2; the extent (per Fe) is twice it.
            r[R_OXYGEN_ON_IRON] = 2.0
                * c.oxygen_rate_m_per_s
                * arrhenius(c.oxygen_activation_kj_per_mol, t)
                * a_fe
                * c_o2;
        }
        if aerated {
            r[R_FERROUS_AIR] = c.ferrous_oxidation_per_s
                * arrhenius(c.ferrous_oxidation_activation_kj_per_mol, t)
                * n[FE2];
        }
        if have(n[CU]) {
            let f = arrhenius(c.copper_activation_kj_per_mol, t);
            r[R_COPPER_FERRIC] = 0.5 * c.copper_ferric_rate_m_per_s * f * a_cu * spec.c_fe3;
            r[R_COPPER_OXYGEN] = 2.0 * c.copper_oxygen_rate_m_per_s * f * a_cu * c_o2;
        }
        for x in &mut r {
            if !x.is_finite() || *x < 0.0 {
                *x = 0.0;
            }
        }
        Ok(r)
    }

    /// Hold the tank at `temperature_k` and let it react for `duration_s`,
    /// open to the air if `aerated`. The tank is left as it was on an error.
    pub fn run(
        &mut self,
        duration_s: f64,
        temperature_k: f64,
        aerated: bool,
        elements: &ElementTable,
    ) -> Result<TankRunReport, Error> {
        let p = params()?;
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= p.validity.max_run_s) {
            return Err(Error::Range("run duration outside the model's range"));
        }
        check_temperature(temperature_k)?;
        if temperature_k < p.validity.minimum_k || temperature_k > p.validity.maximum_k {
            return Err(Error::Range("tank temperature outside the model's range"));
        }
        let before = self.clone();
        let before_lots = before.lots();
        let masses = Masses::new(elements)?;
        self.temperature_k = temperature_k;
        let mut totals = RunTotals::default();
        let mut stopped = None;
        let mut spec_key = [f64::NAN; 6];
        let mut spec = Spec {
            c_h: 0.0,
            c_cu: 0.0,
            c_fe3: 0.0,
        };
        let v = &p.validity;
        let result = (|| -> Result<(), Error> {
            let mut remaining = duration_s;
            while remaining > 1e-9 {
                // Solve the speciation again when a major species moved.
                let key = [
                    self.liquor.get(Sp::HPlus),
                    self.liquor.get(Sp::Cu2Plus),
                    self.liquor.get(Sp::Fe2Plus),
                    self.liquor.get(Sp::Fe3Plus),
                    self.liquor.get(Sp::Cl),
                    self.liquor.get(Sp::Water),
                ];
                let moved = spec_key.iter().zip(key).any(|(a, b)| {
                    a.is_nan() || (a - b).abs() > v.respeciate_share * a.abs().max(b.abs())
                });
                if moved {
                    match spec_of(&self.liquor, temperature_k, masses.of(Sp::Water)) {
                        Ok(s) => {
                            spec = s;
                            spec_key = key;
                        }
                        Err(Error::Range(_)) if totals.run_s > 0.0 => {
                            stopped = Some(TankStop::SolutionRange);
                            return Ok(());
                        }
                        Err(e) => return Err(e),
                    }
                }
                let n = self.amounts();
                let rates = self.rates(&spec, &n, aerated, &masses, p)?;
                // Demand rate of each consumed species, and the step.
                let mut dt = remaining.min(v.max_substep_s);
                for j in 0..SOLUTES {
                    let demand: f64 = (0..REACTIONS)
                        .map(|r| (-NU[r][j]).max(0.0) * rates[r])
                        .sum();
                    if demand > 0.0 {
                        dt = dt.min(v.step_fraction * n[j] / demand);
                    }
                }
                let dt = dt.max(v.min_substep_s).min(remaining);
                let mut xi: [f64; REACTIONS] = std::array::from_fn(|r| rates[r] * dt);
                // Never take more of a species than there is.
                for _ in 0..4 {
                    let mut again = false;
                    for j in 0..SOLUTES {
                        let used: f64 = (0..REACTIONS).map(|r| (-NU[r][j]).max(0.0) * xi[r]).sum();
                        if used > n[j] {
                            let scale = if used > 0.0 { n[j] / used } else { 0.0 };
                            for r in 0..REACTIONS {
                                if NU[r][j] < 0.0 {
                                    xi[r] *= scale;
                                }
                            }
                            again = true;
                        }
                    }
                    if !again {
                        break;
                    }
                }
                let mut next = n;
                for j in 0..SOLUTES {
                    let delta: f64 = (0..REACTIONS).map(|r| NU[r][j] * xi[r]).sum();
                    next[j] = (n[j] + delta).max(0.0);
                }
                for r in 0..REACTIONS {
                    totals.extents[r] += xi[r];
                    totals.h2 += NU[r][H2] * xi[r];
                    totals.o2 += -NU[r][O2] * xi[r];
                }
                self.apply(&n, &next);
                totals.run_s += dt;
                remaining -= dt;
                totals.steps += 1;
                if totals.steps > 5_000_000 {
                    return Err(Error::Range("the run needs too many steps"));
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            *self = before;
            return Err(e);
        }
        self.elapsed_s += totals.run_s;
        self.aerated = aerated;
        self.bubbling = totals.h2 > 0.0;
        let after_lots = self.lots();
        let mut gone = std::collections::BTreeMap::new();
        if totals.h2 > 0.0 {
            gone.insert("H2".to_owned(), totals.h2);
        }
        if totals.o2 > 0.0 {
            gone.insert("O2".to_owned(), -totals.o2);
        }
        if let Err(e) = check_conservation(
            &before_lots.iter().collect::<Vec<_>>(),
            &after_lots.iter().collect::<Vec<_>>(),
            &gone,
            "wet copper tank run",
            elements,
        ) {
            *self = before;
            return Err(e);
        }
        let enthalpies = reaction_enthalpies_j_per_mol()?;
        let enthalpy_change_j: f64 = (0..REACTIONS)
            .filter_map(|r| enthalpies[r].map(|h| h * totals.extents[r]))
            .sum();
        let kg = |s: Sp| masses.of(s);
        Ok(TankRunReport {
            run_s: totals.run_s,
            stopped,
            steps: totals.steps,
            extents_mol: totals.extents,
            hydrogen_mol: totals.h2,
            oxygen_taken_mol: totals.o2,
            atacamite_dissolved_kg: totals.extents[R_LEACH] * kg(Sp::Atacamite),
            copper_solid_change_kg: (self.solids.get(Sp::Cu) - before.solids.get(Sp::Cu))
                * kg(Sp::Cu),
            iron_dissolved_kg: (before.solids.get(Sp::Fe) - self.solids.get(Sp::Fe)) * kg(Sp::Fe),
            enthalpy_change_j,
            heat_j: -enthalpy_change_j,
            unmodelled_leach_mol: totals.extents[R_LEACH],
        })
    }

    /// Store the new amounts and shrink the surfaces.
    fn apply(&mut self, old: &[f64; SOLUTES], new: &[f64; SOLUTES]) {
        let set = |inv: &mut Inv, s: Sp, v: f64| inv.set(s, v);
        set(&mut self.solids, Sp::Atacamite, new[AT]);
        set(&mut self.solids, Sp::Cu, new[CU]);
        set(&mut self.solids, Sp::Fe, new[FE]);
        set(&mut self.liquor, Sp::Water, new[W]);
        set(&mut self.liquor, Sp::HPlus, new[H]);
        set(&mut self.liquor, Sp::Cu2Plus, new[CU2]);
        set(&mut self.liquor, Sp::Cl, new[CL]);
        set(&mut self.liquor, Sp::Fe2Plus, new[FE2]);
        set(&mut self.liquor, Sp::Fe3Plus, new[FE3]);
        // A shrinking sphere or plate keeps (n / n0)^(2/3) of its surface.
        let shrink = |area: f64, before: f64, after: f64| -> f64 {
            if before <= 0.0 || after <= 0.0 {
                0.0
            } else {
                area * (after / before).powf(2.0 / 3.0)
            }
        };
        self.atacamite_area_m2 = shrink(self.atacamite_area_m2, old[AT], new[AT]);
        let used = (old[FE] - new[FE]).max(0.0);
        if used > 0.0 {
            let a = self.iron_area_m2();
            let share_coarse = if a > 0.0 {
                self.iron_coarse_area_m2 / a
            } else {
                0.0
            };
            let from_coarse = (used * share_coarse).min(self.iron_coarse_mol);
            let from_fine = (used - from_coarse).min(self.iron_fine_mol);
            let coarse = self.iron_coarse_mol - from_coarse;
            let fine = self.iron_fine_mol - from_fine;
            self.iron_coarse_area_m2 =
                shrink(self.iron_coarse_area_m2, self.iron_coarse_mol, coarse);
            self.iron_fine_area_m2 = shrink(self.iron_fine_area_m2, self.iron_fine_mol, fine);
            self.iron_coarse_mol = coarse;
            self.iron_fine_mol = fine;
        }
        // The two groups account for all the iron.
        self.solids
            .set(Sp::Fe, self.iron_coarse_mol + self.iron_fine_mol);
    }

    /// Take the tank apart: the liquor poured off, the wet solids (which keep
    /// part of the liquor) and, if asked, the iron pieces picked out.
    pub fn separate(&self, pick_iron: bool, elements: &ElementTable) -> Result<Separation, Error> {
        let p = params()?;
        let m = Masses::new(elements)?;
        let solid_kg = m.mass(&self.solids);
        let liquor_kg = m.mass(&self.liquor);
        let kept_kg = if liquor_kg > 0.0 {
            (p.separation.retained_liquor_kg_per_kg * solid_kg)
                .min(p.separation.retained_liquor_maximum_share * liquor_kg)
        } else {
            0.0
        };
        let kept = if liquor_kg > 0.0 {
            kept_kg / liquor_kg
        } else {
            0.0
        };
        let mut liquor_out = Inv::default();
        let mut solids_out = self.solids.clone();
        for (sp, mol) in &self.liquor.0 {
            liquor_out.add(*sp, mol * (1.0 - kept));
            solids_out.add(*sp, mol * kept);
        }
        let mut iron_out = None;
        let mut iron_material = None;
        if pick_iron && self.iron_coarse_mol > 0.0 {
            let picked = self.iron_coarse_mol * (1.0 - p.iron.coarse_fines_share);
            let per_kg = self.iron_coarse_area_m2 / (self.iron_coarse_mol * m.of(Sp::Fe));
            let form = IronForm::nearest(per_kg)?;
            let mut inv = Inv::default();
            inv.add(Sp::Fe, picked);
            solids_out.set(Sp::Fe, (self.solids.get(Sp::Fe) - picked).max(0.0));
            iron_material = Some(form.material());
            iron_out = Some(inv);
        }
        let solids_material = if solids_out.get(Sp::Atacamite) > 0.0 {
            let per_kg =
                self.atacamite_area_m2 / (self.solids.get(Sp::Atacamite) * m.of(Sp::Atacamite));
            Grind::nearest(per_kg)?.material()
        } else {
            WET_SOLIDS
        };
        let out = Separation {
            liquor: liquor_out.lot(LIQUOR, ""),
            solids: solids_out.lot(solids_material, ""),
            iron: iron_out.map(|inv| inv.lot(iron_material.unwrap_or(WET_SOLIDS), "")),
        };
        let before = self.lots();
        let mut after: Vec<&Lot> = vec![&out.liquor, &out.solids];
        if let Some(i) = &out.iron {
            after.push(i);
        }
        check_conservation(
            &before.iter().collect::<Vec<_>>(),
            &after,
            &std::collections::BTreeMap::new(),
            "wet copper tank separation",
            elements,
        )?;
        Ok(out)
    }

    /// Concentrations of the liquor at `temperature_k` (for analysis).
    pub fn liquor_concentrations(
        &self,
        temperature_k: f64,
        elements: &ElementTable,
    ) -> Result<super::assay::LiquorAssay, Error> {
        super::assay::liquor_assay(&self.liquor, temperature_k, elements)
    }
}

#[derive(Debug, Default)]
struct RunTotals {
    run_s: f64,
    steps: u32,
    extents: [f64; REACTIONS],
    h2: f64,
    o2: f64,
}
