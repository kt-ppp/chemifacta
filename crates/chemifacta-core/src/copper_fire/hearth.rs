//! The hearth: totals of the elements in it, the oxygen in it, and the
//! equilibrium partition between a copper phase and an oxide slag that follows
//! from them at the hearth temperature.
//!
//! Model (docs/process/MET2.md 14.2):
//! - Copper phase (liquid): Cu, dissolved Cu2O, Ag, Au and the base metals
//!   Fe, Ni, Pb, As, Sb as ideal solutes (mole fractions, gamma = 1
//!   [simplification]). The activity of Cu2O in it is `x(Cu2O) / x_sat` with
//!   `x_sat` the saturation mole fraction [provisional].
//! - Slag (liquid): SiO2, P2O5, FeO, NiO, PbO, AsO1.5, SbO1.5 and Cu2O as an
//!   ideal solution (gamma = 1 [simplification]), Cu2O at the activity it has
//!   in the metal.
//! - Exchange equilibria `M + nu Cu2O = MOnu + 2 nu Cu`, `K = exp(-dG/RT)`,
//!   `x(MOnu, slag) = K a(Cu2O)^nu x(M, metal)`. dG of Fe and Pb from the
//!   NIST-JANAF rows; of Ni, As, Sb [provisional].
//! - The oxygen of the bath fixes `a(Cu2O)`: the total oxygen held in the
//!   condensed phases (less that of SiO2 and P2O5, which always oxidise) is
//!   a monotone function of `a`, solved by bisection. Oxygen beyond the
//!   saturation of the metal makes a Cu2O-rich slag (the copper in refining
//!   slag, Levy 1912 IX).
//! - Sulphur, carbon, hydrogen and chlorine of the charge leave as SO2, CO2,
//!   H2O and HCl in the hot gas; silicon and phosphorus go to the slag as
//!   SiO2 and P2O5. The arsenic and antimony oxides of the slag leave as
//!   vapour of the trioxides at a first-order rate [provisional].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    SLAG,
    params::{Params, params},
};
use crate::{
    electro::{
        Error,
        copper_refining::species::{CRUDE_ANODE, Inv, Sp},
    },
    element::ElementTable,
    metallurgy::lot::{Component, Lot, species_molar_mass_formula},
};

/// CODATA 2018 molar gas constant, J/(mol K).
const R: f64 = 8.314_462_618_153_24;

/// The base metals that exchange with the copper oxide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Imp {
    Fe,
    Ni,
    Pb,
    As,
    Sb,
}

impl Imp {
    pub const ALL: [Imp; 5] = [Imp::Fe, Imp::Ni, Imp::Pb, Imp::As, Imp::Sb];

    pub fn symbol(self) -> &'static str {
        match self {
            Imp::Fe => "Fe",
            Imp::Ni => "Ni",
            Imp::Pb => "Pb",
            Imp::As => "As",
            Imp::Sb => "Sb",
        }
    }

    /// Oxygen atoms per metal atom in the oxide (AsO1.5 = half As2O3).
    pub fn nu(self) -> f64 {
        match self {
            Imp::Fe | Imp::Ni | Imp::Pb => 1.0,
            Imp::As | Imp::Sb => 1.5,
        }
    }

    fn index(self) -> usize {
        Imp::ALL.iter().position(|x| *x == self).unwrap_or(0)
    }

    fn species(self) -> Sp {
        match self {
            Imp::Fe => Sp::Fe,
            Imp::Ni => Sp::Ni,
            Imp::Pb => Sp::Pb,
            Imp::As => Sp::As,
            Imp::Sb => Sp::Sb,
        }
    }
}

/// How the hearth's contents are divided between metal and slag. Derived from
/// the totals; kept so the state can be read without solving again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Partition {
    /// Activity of Cu2O in the metal (0 to 1).
    pub activity: f64,
    /// mol Cu in the metal as the element.
    pub cu_metal: f64,
    /// mol Cu2O dissolved in the metal and in the slag.
    pub cu2o_metal: f64,
    pub cu2o_slag: f64,
    /// mol of each base metal in the metal and as its oxide in the slag.
    pub imp_metal: [f64; 5],
    pub imp_slag: [f64; 5],
    /// mol SiO2 and P2O5 in the slag.
    pub sio2: f64,
    pub p2o5: f64,
}

impl Partition {
    /// mol of oxide units in the slag (all species, Cu2O included).
    pub fn slag_mol(&self) -> f64 {
        self.cu2o_slag + self.imp_slag.iter().sum::<f64>() + self.sio2 + self.p2o5
    }

    /// Oxygen (mol O) held in the condensed phases besides SiO2 and P2O5.
    fn free_oxygen(&self) -> f64 {
        self.cu2o_metal
            + self.cu2o_slag
            + Imp::ALL
                .iter()
                .map(|i| i.nu() * self.imp_slag[i.index()])
                .sum::<f64>()
    }
}

/// What the charge gave off and took from the air.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChargeReport {
    /// Gases leaving, mol by formula (HCl, H2O, SO2, CO2).
    pub gas_mol: BTreeMap<String, f64>,
    /// Oxygen taken from the furnace air, mol O.
    pub air_oxygen_mol: f64,
    /// Heat to bring the copper of the charge from 298.15 K to the hearth
    /// temperature, melting it, J (only copper is counted [simplification]).
    pub copper_heating_j: f64,
}

/// A blow or a hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunReport {
    pub run_s: f64,
    /// Oxygen the bath took from the blast, mol O.
    pub oxygen_absorbed_mol: f64,
    /// Vapour that left, mol by formula (As2O3, Sb2O3); its oxygen is counted.
    pub gas_mol: BTreeMap<String, f64>,
    /// Heat released by the changes of the condensed phases whose formation
    /// enthalpy is held (Cu2O, FeO, PbO), J.
    pub heat_released_j: f64,
    /// Oxide formed whose formation enthalpy is not held (NiO, AsO1.5, SbO1.5,
    /// SiO2, P2O5), mol of oxide units now in the hearth [unmodelled].
    pub unmodelled_oxide_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoleReport {
    /// Oxygen taken out of the bath, mol O.
    pub oxygen_removed_mol: f64,
    /// Oxygen taken from the furnace air by the part of the reductant that
    /// burned there, mol O.
    pub air_oxygen_mol: f64,
    pub gas_mol: BTreeMap<String, f64>,
    pub heat_released_j: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkimReport {
    pub slag: Lot,
    pub slag_kg: f64,
    /// Copper that went with the slag, kg.
    pub copper_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FireHearth {
    pub temperature_k: f64,
    cu: f64,
    ag: f64,
    au: f64,
    si: f64,
    p: f64,
    imp: [f64; 5],
    /// All the oxygen in the condensed phases, mol O.
    o_total: f64,
    partition: Partition,
    pub elapsed_s: f64,
}

const ALLOWED: [&str; 15] = [
    "Cu", "Fe", "Ni", "Pb", "As", "Sb", "Ag", "Au", "Si", "P", "S", "C", "H", "O", "Cl",
];

fn kg_per_mol(symbol: &str, e: &ElementTable) -> Result<f64, Error> {
    species_molar_mass_formula(symbol, e)
}

fn gas_o_per_atom(gas: &str) -> f64 {
    match gas {
        "SO2" | "CO2" => 2.0,
        _ => 0.0,
    }
}

/// Exchange equilibrium constants, in the order of [`Imp::ALL`].
fn constants(t: f64, p: &Params) -> [f64; 5] {
    let th = &p.thermo;
    let rt = R * t;
    let dg_fe = th.at(th.feo_df_g_kj, t) - th.at(th.cu2o_df_g_kj, t);
    let dg_pb = th.at(th.pbo_df_g_kj, t) - th.at(th.cu2o_df_g_kj, t);
    let ex = &p.exchange;
    [
        dg_fe,
        ex.nickel_dg_kj,
        dg_pb,
        ex.arsenic_dg_kj,
        ex.antimony_dg_kj,
    ]
    .map(|dg_kj| (-dg_kj * 1000.0 / rt).exp())
}

struct State {
    a: f64,
    n_s: f64,
    s: [f64; 5],
    c_s: f64,
    c_m: f64,
    n_cu: f64,
}

impl State {
    fn omega(&self) -> f64 {
        let mut o = self.c_m + self.c_s;
        for i in Imp::ALL {
            o += i.nu() * self.s[i.index()];
        }
        o
    }
}

impl FireHearth {
    pub fn new(temperature_k: f64) -> Result<Self, Error> {
        let v = &params()?.validity;
        if !(temperature_k.is_finite() && (v.minimum_k..=v.maximum_k).contains(&temperature_k)) {
            return Err(Error::Range(
                "hearth temperature outside the fire-refining range",
            ));
        }
        Ok(Self {
            temperature_k,
            cu: 0.0,
            ag: 0.0,
            au: 0.0,
            si: 0.0,
            p: 0.0,
            imp: [0.0; 5],
            o_total: 0.0,
            partition: Partition::default(),
            elapsed_s: 0.0,
        })
    }

    pub fn partition(&self) -> &Partition {
        &self.partition
    }

    pub fn is_empty(&self) -> bool {
        self.cu <= 0.0
    }

    /// Elements held in the condensed phases, mol.
    pub fn element_mol(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let mut put = |k: &str, v: f64| {
            if v > 0.0 {
                out.insert(k.to_owned(), v);
            }
        };
        put("Cu", self.cu);
        put("Ag", self.ag);
        put("Au", self.au);
        put("Si", self.si);
        put("P", self.p);
        for i in Imp::ALL {
            put(i.symbol(), self.imp[i.index()]);
        }
        put("O", self.o_total);
        out
    }

    pub fn mass_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        let mut kg = 0.0;
        for (k, v) in self.element_mol() {
            kg += v * kg_per_mol(&k, e)?;
        }
        Ok(kg)
    }

    // --- equilibrium -----------------------------------------------------

    fn solve_slag(&self, a: f64, k: &[f64; 5], n_m: f64) -> f64 {
        let s_fixed = self.si + self.p / 2.0;
        let sum_m: f64 = self.imp.iter().sum();
        let s_of = |n: f64| -> f64 {
            Imp::ALL
                .iter()
                .map(|i| {
                    let ix = i.index();
                    let f = k[ix] * a.powf(i.nu()) * n / n_m.max(1e-300);
                    self.imp[ix] * f / (1.0 + f)
                })
                .sum()
        };
        let g = |n: f64| s_fixed + s_of(n) + a * n - n;
        let mut hi = (s_fixed + sum_m) / (1.0 - a) + 1e-30;
        let mut lo = 0.0;
        if s_fixed <= 0.0 {
            lo = hi * 1e-14;
            if g(lo) <= 0.0 {
                return 0.0;
            }
        }
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            if g(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    /// The partition at oxide activity `a`, or `None` if the copper cannot
    /// carry the oxide that activity needs.
    fn state_at(&self, a: f64, k: &[f64; 5], x_sat: f64) -> Option<State> {
        let sum_m: f64 = self.imp.iter().sum();
        let mut n_m = self.cu + self.ag + self.au + sum_m;
        let mut last = None;
        for _ in 0..80 {
            let n_s = self.solve_slag(a, k, n_m);
            let mut s = [0.0; 5];
            for i in Imp::ALL {
                let ix = i.index();
                let f = k[ix] * a.powf(i.nu()) * n_s / n_m.max(1e-300);
                s[ix] = self.imp[ix] * f / (1.0 + f);
            }
            let c_s = a * n_s;
            let rest: f64 =
                self.imp.iter().zip(&s).map(|(m, s)| m - s).sum::<f64>() + self.ag + self.au;
            let c_m = a * x_sat * (self.cu - 2.0 * c_s + rest) / (1.0 + a * x_sat);
            let n_cu = self.cu - 2.0 * c_m - 2.0 * c_s;
            if n_cu < 0.0 {
                return None;
            }
            let next = n_cu + c_m + rest;
            let done = (next - n_m).abs() <= 1e-14 * next.max(1e-300);
            n_m = next;
            last = Some(State {
                a,
                n_s,
                s,
                c_s,
                c_m,
                n_cu,
            });
            if done {
                break;
            }
        }
        last
    }

    fn equilibrate(&mut self) -> Result<(), Error> {
        let p = params()?;
        let committed = 2.0 * self.si + 2.5 * self.p;
        let b = self.o_total - committed;
        if b < -1e-9 * (self.o_total + 1.0) {
            return Err(Error::Balance(
                "the hearth holds less oxygen than its silica".into(),
            ));
        }
        let b = b.max(0.0);
        let k = constants(self.temperature_k, p);
        let x_sat = p.copper_oxygen.saturation_mole_fraction;
        let a_max = 1.0 - 1e-9;
        let st = if b <= 1e-15 * (self.cu + 1.0) {
            self.state_at(0.0, &k, x_sat)
        } else {
            let (mut lo, mut hi) = (0.0_f64, a_max);
            for _ in 0..70 {
                let mid = 0.5 * (lo + hi);
                match self.state_at(mid, &k, x_sat) {
                    Some(s) if s.omega() < b => lo = mid,
                    _ => hi = mid,
                }
            }
            let mut st = self
                .state_at(lo, &k, x_sat)
                .ok_or(Error::Solve("hearth equilibrium"))?;
            if lo >= a_max * (1.0 - 1e-12) && st.omega() < b {
                // The metal is saturated: the rest is a Cu2O melt.
                let extra = b - st.omega();
                st.c_s += extra;
                st.n_cu -= 2.0 * extra;
                if st.n_cu < 0.0 {
                    return Err(Error::Range("not enough copper for that much oxygen"));
                }
            }
            Some(st)
        };
        let st = st.ok_or(Error::Solve("hearth equilibrium"))?;
        let mut part = Partition {
            activity: st.a,
            cu_metal: st.n_cu,
            cu2o_metal: st.c_m,
            cu2o_slag: st.c_s,
            sio2: self.si,
            p2o5: self.p / 2.0,
            ..Partition::default()
        };
        for i in Imp::ALL {
            let ix = i.index();
            part.imp_slag[ix] = st.s[ix];
            part.imp_metal[ix] = self.imp[ix] - st.s[ix];
        }
        let _ = st.n_s;
        self.partition = part;
        Ok(())
    }

    // --- heat ------------------------------------------------------------

    /// Formation enthalpy of the condensed phases whose values are held, J.
    fn held_formation_enthalpy_j(&self, part: &Partition) -> Result<f64, Error> {
        let p = params()?;
        let th = &p.thermo;
        let t = self.temperature_k;
        let h_cu2o = th.at(th.cu2o_df_h_kj, t) * 1000.0;
        let h_feo = th.at(th.feo_df_h_kj, t) * 1000.0;
        let h_pbo = th.at(th.pbo_df_h_kj, t) * 1000.0;
        Ok((part.cu2o_metal + part.cu2o_slag) * h_cu2o
            + part.imp_slag[Imp::Fe.index()] * h_feo
            + part.imp_slag[Imp::Pb.index()] * h_pbo)
    }

    fn unmodelled_oxide_mol(&self) -> f64 {
        let p = &self.partition;
        p.imp_slag[Imp::Ni.index()]
            + p.imp_slag[Imp::As.index()]
            + p.imp_slag[Imp::Sb.index()]
            + p.sio2
            + p.p2o5
    }

    // --- operations ------------------------------------------------------

    /// Put lots into the hearth. Everything is taken as its elements: the
    /// metals join the bath, silicon and phosphorus go to the slag, sulphur,
    /// carbon, hydrogen and chlorine leave as gas. Oxygen the charge lacks
    /// for that is taken from the furnace air.
    pub fn charge(&mut self, lots: &[Lot], e: &ElementTable) -> Result<ChargeReport, Error> {
        let p = params()?;
        let mut el: BTreeMap<String, f64> = BTreeMap::new();
        let mut q = 0.0;
        for lot in lots {
            lot.validate(e)?;
            q += lot.charge(e)?;
            for (k, v) in lot.element_mol(e)? {
                if !ALLOWED.contains(&k.as_str()) {
                    return Err(Error::Input("a component outside the fire-refining model"));
                }
                *el.entry(k).or_insert(0.0) += v;
            }
        }
        if el.is_empty() || q.abs() > 1e-9 * (el.get("O").copied().unwrap_or(0.0) + 1.0) {
            return Err(Error::Input("the charge must be a neutral material"));
        }
        let get = |k: &str| el.get(k).copied().unwrap_or(0.0);
        let (h, cl, s, c, si, ph, o) = (
            get("H"),
            get("Cl"),
            get("S"),
            get("C"),
            get("Si"),
            get("P"),
            get("O"),
        );
        if h < cl - 1e-12 {
            return Err(Error::Input(
                "chlorine without the hydrogen to leave as HCl",
            ));
        }
        let mut next = self.clone();
        let mut kg = next.mass_kg(e)?;
        for (k, v) in &el {
            kg += v * kg_per_mol(k, e)?;
        }
        if kg > p.validity.max_charge_kg {
            return Err(Error::Range("the hearth cannot hold that much"));
        }
        let mut gas = BTreeMap::new();
        let h2o = (h - cl) / 2.0;
        for (name, mol) in [("HCl", cl), ("H2O", h2o), ("SO2", s), ("CO2", c)] {
            if mol > 0.0 {
                gas.insert(name.to_owned(), mol);
            }
        }
        let gas_o = h2o + s * gas_o_per_atom("SO2") + c * gas_o_per_atom("CO2");
        let committed = 2.0 * si + 2.5 * ph;
        let from_charge = o.min(gas_o);
        let air_gas = gas_o - from_charge;
        let rest = o - from_charge;
        let air_commit = (committed - rest).max(0.0);
        let o_add = rest + air_commit;
        next.cu += get("Cu");
        next.ag += get("Ag");
        next.au += get("Au");
        next.si += si;
        next.p += ph;
        for i in Imp::ALL {
            next.imp[i.index()] += get(i.symbol());
        }
        next.o_total += o_add;
        next.equilibrate()?;
        *self = next;
        let cu_inc = p.thermo.at(p.thermo.cu_increment_kj, self.temperature_k) * 1000.0;
        Ok(ChargeReport {
            gas_mol: gas,
            air_oxygen_mol: air_gas + air_commit,
            copper_heating_j: get("Cu") * cu_inc,
        })
    }

    /// Blow air through the bath (`air`) or hold it as it is, for `duration_s`.
    pub fn run(
        &mut self,
        duration_s: f64,
        air: bool,
        e: &ElementTable,
    ) -> Result<RunReport, Error> {
        let p = params()?;
        let v = &p.validity;
        if !(duration_s.is_finite() && duration_s > 0.0 && duration_s <= v.max_run_s) {
            return Err(Error::Range("run duration outside the hearth's range"));
        }
        if self.is_empty() {
            return Err(Error::Input("the hearth is empty"));
        }
        let before = self.partition.clone();
        let h_before = self.held_formation_enthalpy_j(&before)?;
        let mut left = duration_s;
        let mut absorbed = 0.0;
        let mut gas: BTreeMap<String, f64> = BTreeMap::new();
        while left > 1e-9 {
            let dt = left.min(v.max_substep_s);
            left -= dt;
            if air {
                let kg = self.mass_kg(e)?;
                let o = p.blow.absorbed_o2_mol_per_s_per_kg * 2.0 * kg * dt;
                self.o_total += o;
                absorbed += o;
                self.equilibrate()?;
            }
            let mut moved = false;
            for (imp, per_h, gas_name) in [
                (Imp::As, p.volatility.arsenic_per_h, "As2O3"),
                (Imp::Sb, p.volatility.antimony_per_h, "Sb2O3"),
            ] {
                let ix = imp.index();
                let oxide = self.partition.imp_slag[ix];
                if oxide > 0.0 {
                    let gone = oxide * (1.0 - (-per_h * dt / 3600.0).exp());
                    self.imp[ix] -= gone;
                    self.o_total -= imp.nu() * gone;
                    *gas.entry(gas_name.to_owned()).or_insert(0.0) += gone / 2.0;
                    moved = true;
                }
            }
            if moved {
                self.equilibrate()?;
            }
        }
        self.elapsed_s += duration_s;
        let h_after = self.held_formation_enthalpy_j(&self.partition)?;
        Ok(RunReport {
            run_s: duration_s,
            oxygen_absorbed_mol: absorbed,
            gas_mol: gas,
            heat_released_j: h_before - h_after,
            unmodelled_oxide_mol: self.unmodelled_oxide_mol(),
        })
    }

    /// Push a reductant (carbon, hydrogen and oxygen only) into the bath.
    pub fn pole(&mut self, reductant: &Lot, e: &ElementTable) -> Result<PoleReport, Error> {
        let p = params()?;
        reductant.validate(e)?;
        let el = reductant.element_mol(e)?;
        if el.keys().any(|k| !matches!(k.as_str(), "C" | "H" | "O")) {
            return Err(Error::Input(
                "a reductant is made of carbon, hydrogen and oxygen",
            ));
        }
        if self.is_empty() {
            return Err(Error::Input("the hearth is empty"));
        }
        let get = |k: &str| el.get(k).copied().unwrap_or(0.0);
        let (c, h, o) = (get("C"), get("H"), get("O"));
        if c + h <= 0.0 {
            return Err(Error::Input("a reductant needs carbon or hydrogen"));
        }
        let need = 2.0 * c + 0.5 * h;
        let own = o.min(need);
        let surplus = o - own;
        let available = (self.o_total - 2.0 * self.si - 2.5 * self.p).max(0.0);
        let removed = (p.poling.oxygen_share_from_bath * (need - own)).min(available);
        let air = need - own - removed;
        let before = self.partition.clone();
        let h_before = self.held_formation_enthalpy_j(&before)?;
        self.o_total += surplus - removed;
        self.equilibrate()?;
        let h_after = self.held_formation_enthalpy_j(&self.partition)?;
        let mut gas = BTreeMap::new();
        if c > 0.0 {
            gas.insert("CO2".to_owned(), c);
        }
        if h > 0.0 {
            gas.insert("H2O".to_owned(), h / 2.0);
        }
        Ok(PoleReport {
            oxygen_removed_mol: removed,
            air_oxygen_mol: air,
            gas_mol: gas,
            heat_released_j: h_before - h_after,
        })
    }

    /// Take the slag off. The metal is equilibrated again without it.
    pub fn skim(&mut self, e: &ElementTable) -> Result<SkimReport, Error> {
        let part = self.partition.clone();
        let mut mol: BTreeMap<&'static str, f64> = BTreeMap::new();
        let mut o_out = part.cu2o_slag + 2.0 * part.sio2 + 2.5 * part.p2o5;
        mol.insert("Cu", 2.0 * part.cu2o_slag);
        mol.insert("Si", part.sio2);
        mol.insert("P", 2.0 * part.p2o5);
        for i in Imp::ALL {
            let s = part.imp_slag[i.index()];
            mol.insert(i.symbol(), s);
            o_out += i.nu() * s;
        }
        mol.insert("O", o_out);
        let mut total = 0.0;
        let mut masses = BTreeMap::new();
        for (k, v) in &mol {
            let m = v * kg_per_mol(k, e)?;
            total += m;
            masses.insert((*k).to_owned(), m);
        }
        if total <= 0.0 {
            return Err(Error::Input("there is no slag to skim"));
        }
        let fractions: BTreeMap<String, f64> = masses
            .iter()
            .filter(|(_, m)| **m > 0.0)
            .map(|(k, m)| (k.clone(), m / total))
            .collect();
        let slag = Lot::new(
            SLAG,
            "",
            vec![Component::Matrix {
                record: SLAG.into(),
                mass_kg: total,
                mass_fractions: fractions,
            }],
        );
        let copper_kg = masses.get("Cu").copied().unwrap_or(0.0);
        self.cu -= mol["Cu"];
        self.si -= mol["Si"];
        self.p -= mol["P"];
        for i in Imp::ALL {
            self.imp[i.index()] -= mol[i.symbol()];
        }
        self.o_total -= o_out;
        self.cu = self.cu.max(0.0);
        self.si = self.si.max(0.0);
        self.p = self.p.max(0.0);
        self.o_total = self.o_total.max(0.0);
        self.equilibrate()?;
        Ok(SkimReport {
            slag,
            slag_kg: total,
            copper_kg,
        })
    }

    /// Cast the metal as an anode of the ELEC3b refining cell. The slag must
    /// have been skimmed; the oxygen left is Cu2O of the casting, the base
    /// metals stay as metals. The hearth is emptied.
    pub fn cast_anode(&mut self) -> Result<Lot, Error> {
        let slag = self.partition.slag_mol();
        if slag > 1e-6 * self.cu.max(1e-300) {
            return Err(Error::Range(
                "slag lies on the metal: skim it, and pole the bath if it forms again",
            ));
        }
        let c_m = self.o_total;
        if self.cu - 2.0 * c_m <= 0.0 {
            return Err(Error::Range("the metal is more oxide than copper"));
        }
        let mut inv = Inv::default();
        inv.add(Sp::Cu, self.cu - 2.0 * c_m);
        inv.add(Sp::Cu2O, c_m);
        inv.add(Sp::Ag, self.ag);
        inv.add(Sp::Au, self.au);
        for i in Imp::ALL {
            inv.add(i.species(), self.imp[i.index()]);
        }
        let lot = inv.lot(CRUDE_ANODE, "");
        let t = self.temperature_k;
        *self = Self::new(t)?;
        Ok(lot)
    }

    /// Dip out `kg` of the metal (not the slag), as a lot of the metal's own
    /// composition. The rest is equilibrated again.
    pub fn sample_metal(&mut self, kg: f64, e: &ElementTable) -> Result<Lot, Error> {
        let metal = self.metal_lot();
        let metal_kg = metal.mass_kg(e)?;
        if !(kg.is_finite() && kg > 0.0) || kg >= metal_kg {
            return Err(Error::Range(
                "the sample must be less than the metal in the hearth",
            ));
        }
        let f = kg / metal_kg;
        let part = self.partition.clone();
        let sample = metal.scaled(f);
        let mut next = self.clone();
        next.cu -= f * (part.cu_metal + 2.0 * part.cu2o_metal);
        next.ag -= f * self.ag;
        next.au -= f * self.au;
        next.o_total -= f * part.cu2o_metal;
        for i in Imp::ALL {
            next.imp[i.index()] -= f * part.imp_metal[i.index()];
        }
        next.equilibrate()?;
        *self = next;
        Ok(sample)
    }

    /// The metal now in the hearth as a lot (what a sample of it is made of).
    pub fn metal_lot(&self) -> Lot {
        let part = &self.partition;
        let mut inv = Inv::default();
        inv.add(Sp::Cu, part.cu_metal);
        inv.add(Sp::Cu2O, part.cu2o_metal);
        inv.add(Sp::Ag, self.ag);
        inv.add(Sp::Au, self.au);
        for i in Imp::ALL {
            inv.add(i.species(), part.imp_metal[i.index()]);
        }
        inv.lot(CRUDE_ANODE, "")
    }

    pub fn slag_kg(&self, e: &ElementTable) -> Result<f64, Error> {
        let part = &self.partition;
        let mut mol = BTreeMap::new();
        mol.insert("Cu", 2.0 * part.cu2o_slag);
        mol.insert("Si", part.sio2);
        mol.insert("P", 2.0 * part.p2o5);
        let mut o = part.cu2o_slag + 2.0 * part.sio2 + 2.5 * part.p2o5;
        for i in Imp::ALL {
            mol.insert(i.symbol(), part.imp_slag[i.index()]);
            o += i.nu() * part.imp_slag[i.index()];
        }
        mol.insert("O", o);
        let mut kg = 0.0;
        for (k, v) in mol {
            kg += v * kg_per_mol(k, e)?;
        }
        Ok(kg)
    }

    /// Elements of the partition (metal lot plus slag), to compare with the
    /// totals.
    pub fn partition_element_mol(&self, e: &ElementTable) -> Result<BTreeMap<String, f64>, Error> {
        let mut out = self.metal_lot().element_mol(e)?;
        let part = &self.partition;
        let mut add = |k: &str, v: f64| {
            if v > 0.0 {
                *out.entry(k.to_owned()).or_insert(0.0) += v;
            }
        };
        add("Cu", 2.0 * part.cu2o_slag);
        add("Si", part.sio2);
        add("P", 2.0 * part.p2o5);
        let mut o = part.cu2o_slag + 2.0 * part.sio2 + 2.5 * part.p2o5;
        for i in Imp::ALL {
            add(i.symbol(), part.imp_slag[i.index()]);
            o += i.nu() * part.imp_slag[i.index()];
        }
        add("O", o);
        Ok(out)
    }

    pub fn validate(&self, e: &ElementTable) -> Result<(), Error> {
        let part = self.partition_element_mol(e)?;
        for (k, v) in self.element_mol() {
            let w = part.get(&k).copied().unwrap_or(0.0);
            if (v - w).abs() > 1e-9 * v.abs().max(1e-12) {
                return Err(Error::Balance(format!(
                    "hearth {k}: totals {v}, partition {w}"
                )));
            }
        }
        Ok(())
    }

    #[allow(dead_code)]
    fn free_oxygen(&self) -> f64 {
        self.partition.free_oxygen()
    }
}
