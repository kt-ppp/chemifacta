//! The electric furnace (submerged-arc, Acheson 1893 for the carbide) as an aggregate: element balance, energy by Hess's law,
//! and empirical closures for what the data cannot give. See `docs/process/ADV1d.md` (Q1 = A).
//!
//! Energy is a state function: the electricity goes into (i) the change from the cold charge (298.15 K) to the products that
//! leave — liquid silicon at the highest temperature the USGS rows reach (1800 K), carbon monoxide and SiO gas at the gas exit
//! temperature, the carbide, slag and impurity metals cooled to 298.15 K — computed from the USGS and NBS rows only; (ii) the
//! heat of the lining and the cold charge; (iii) a loss that grows with the operating temperature [provisional]; and (iv) a
//! surplus when the charge is used up before the time or power is. No equilibrium is computed and nothing is extrapolated
//! beyond 1800 K: the operating temperature the player sets (1900–2300 K) acts only on the SiO loss, the carbide share and the
//! loss, with the closures marked provisional in `data/silicon/silicon.toml`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    params::{Furnace, params},
    species::{Inv, Sp},
    thermo::{co_enthalpy_j, furnace_enthalpy_j, sio_enthalpy_j},
};
use crate::{electro::Error, element::ElementTable};

/// What limited the conversion of the silica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    /// The furnace never got hot: the electricity went to the lining and the loss.
    NotHot,
    Carbon,
    Quartz,
    Energy,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FurnaceSettings {
    pub power_w: f64,
    pub duration_s: f64,
    pub operating_k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FurnaceReport {
    pub limit: Limit,
    /// Silica converted (to silicon, carbide or SiO), mol.
    pub converted_mol: f64,
    pub silicon_mol: f64,
    pub carbide_mol: f64,
    pub sio_mol: f64,
    /// Carbon monoxide that left (it burns at the furnace mouth), mol.
    pub co_mol: f64,
    /// Carbon from the wear of the graphite electrodes, mol (it came from outside the lots).
    pub electrode_carbon_mol: f64,
    pub sio_fraction: f64,
    pub carbide_fraction: f64,
    pub carbon_ratio: f64,
    pub electricity_j: f64,
    pub reaction_j: f64,
    pub lining_j: f64,
    pub loss_j: f64,
    pub surplus_j: f64,
    /// Electricity per kg of silicon in the metal, kWh/kg (None when no silicon was made).
    pub specific_kwh_per_kg: Option<f64>,
    /// Silicon in the metal over the silicon of the quartz.
    pub silicon_yield: f64,
    /// Oxides of the impurities reduced into the metal, mol.
    pub reduced_mol: BTreeMap<Sp, f64>,
}

impl FurnaceReport {
    /// Elements that left the bench (negative) or entered it (positive): the carbon monoxide leaves, the SiO takes oxygen from
    /// the air to become fume, the electrodes give carbon.
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        let mut m = BTreeMap::new();
        if self.co_mol > 0.0 {
            m.insert("C".to_owned(), -self.co_mol);
            m.insert("O".to_owned(), -self.co_mol);
        }
        if self.electrode_carbon_mol > 0.0 {
            *m.entry("C".to_owned()).or_insert(0.0) += self.electrode_carbon_mol;
        }
        if self.sio_mol > 0.0 {
            *m.entry("O".to_owned()).or_insert(0.0) += self.sio_mol;
        }
        m
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FurnaceRun {
    pub metal: Inv,
    pub carbide: Inv,
    pub residue: Inv,
    pub fume: Inv,
    pub report: FurnaceReport,
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Fraction of the converted silicon that leaves as SiO.
pub fn sio_fraction(f: &Furnace, operating_k: f64) -> f64 {
    (f.sio_loss_at_1900 + f.sio_loss_per_100k * (operating_k - 1900.0) / 100.0)
        .clamp(0.0, f.sio_loss_max)
}

/// Share of the silicon that is carbide for a carbon ratio R = C/(2 SiO2) and an operating temperature.
pub fn carbide_fraction(f: &Furnace, ratio: f64, operating_k: f64) -> f64 {
    let h =
        clamp01((ratio - f.carbide_ratio_start) / (f.carbide_ratio_full - f.carbide_ratio_start));
    let logistic =
        1.0 / (1.0 + ((operating_k - f.carbide_change_k) / f.carbide_change_width_k).exp());
    h * logistic
}

struct Enthalpies {
    quartz: f64,
    si_tap: f64,
    co: f64,
    sio: f64,
    sic: f64,
}

fn enthalpies(f: &Furnace) -> Result<Enthalpies, Error> {
    Ok(Enthalpies {
        quartz: furnace_enthalpy_j(Sp::Quartz, 298.15)?,
        si_tap: furnace_enthalpy_j(Sp::Si, f.tap_k)?,
        co: co_enthalpy_j(f.gas_exit_k)?,
        sio: sio_enthalpy_j(f.gas_exit_k)?,
        sic: furnace_enthalpy_j(Sp::SiC, 298.15)?,
    })
}

/// Run the furnace on a charge of quartz, carbon and the oxides of the impurities.
pub fn run(
    charge: &Inv,
    settings: FurnaceSettings,
    elements: &ElementTable,
) -> Result<FurnaceRun, Error> {
    let p = params()?;
    let v = &p.validity;
    let f = &p.furnace;
    let finite = |x: f64| x.is_finite();
    if !(finite(settings.power_w)
        && settings.power_w >= v.power_min_w
        && settings.power_w <= v.power_max_w)
    {
        return Err(Error::Range("furnace power outside the bench furnace"));
    }
    if !(finite(settings.duration_s)
        && settings.duration_s > 0.0
        && settings.duration_s <= v.run_max_s)
    {
        return Err(Error::Range("furnace run time outside the supported range"));
    }
    if !(finite(settings.operating_k)
        && settings.operating_k >= v.operating_min_k
        && settings.operating_k <= v.operating_max_k)
    {
        return Err(Error::Range(
            "operating temperature outside the range of the furnace model",
        ));
    }
    for (sp, mol) in &charge.0 {
        if !(finite(*mol) && *mol >= 0.0) {
            return Err(Error::Input("charge amount must be nonnegative"));
        }
        if !matches!(
            sp,
            Sp::Quartz | Sp::Carbon | Sp::Fe2O3 | Sp::Al2O3 | Sp::CaO | Sp::B2O3 | Sp::P2O5
        ) {
            return Err(Error::Input(
                "the furnace takes quartz, carbon and their ash only",
            ));
        }
    }
    let mass = charge.mass_kg(elements)?;
    if mass < v.charge_min_kg || mass > v.charge_max_kg {
        return Err(Error::Range("charge mass outside the bench furnace"));
    }
    let n_q = charge.get(Sp::Quartz);
    if n_q <= 0.0 {
        return Err(Error::Input("the charge has no quartz"));
    }
    let kg_c = Sp::Carbon.kg_per_mol(elements)?;
    let t = settings.operating_k;
    let electricity_j = settings.power_w * settings.duration_s;
    let loss_w = f.loss_w + f.loss_w_per_k * (t - 1900.0);
    let lining_j = f.lining_j_per_k * (t - 298.15);
    let chem_j = electricity_j - loss_w * settings.duration_s - lining_j;

    let mut report = FurnaceReport {
        limit: Limit::NotHot,
        converted_mol: 0.0,
        silicon_mol: 0.0,
        carbide_mol: 0.0,
        sio_mol: 0.0,
        co_mol: 0.0,
        electrode_carbon_mol: 0.0,
        sio_fraction: sio_fraction(f, t),
        carbide_fraction: 0.0,
        carbon_ratio: 0.0,
        electricity_j,
        reaction_j: 0.0,
        lining_j: 0.0,
        loss_j: electricity_j,
        surplus_j: 0.0,
        specific_kwh_per_kg: None,
        silicon_yield: 0.0,
        reduced_mol: BTreeMap::new(),
    };
    if chem_j <= 0.0 {
        // Never hot: the whole charge is as it was, the electricity warmed the furnace and was lost.
        return Ok(FurnaceRun {
            metal: Inv::default(),
            carbide: Inv::default(),
            residue: charge.clone(),
            fume: Inv::default(),
            report,
        });
    }

    let n_c = charge.get(Sp::Carbon) + f.electrode_kg_per_kwh * (electricity_j / 3.6e6) / kg_c;
    report.electrode_carbon_mol = f.electrode_kg_per_kwh * (electricity_j / 3.6e6) / kg_c;

    // The impurity oxides first (iron oxide entirely, the rest by share), in the order the stoichiometry needs carbon.
    let h = enthalpies(f)?;
    let imp = |sp: Sp,
               share: f64,
               carbon: f64,
               metal: Sp,
               metal_per: f64|
     -> Result<(Sp, f64, f64, Sp, f64, f64), Error> {
        let n = charge.get(sp) * share;
        // Reaction enthalpy per mol of oxide, J: products (metal at 298.15 K, CO at the gas exit) minus the oxide at 298.15 K.
        // The oxides of boron and phosphorus have no checked row: their heat is left out (ppm amounts) [simplification].
        let dh = match sp {
            Sp::B2O3 | Sp::P2O5 => 0.0,
            _ => {
                metal_per * furnace_enthalpy_j(metal, 298.15)? + carbon * h.co
                    - furnace_enthalpy_j(sp, 298.15)?
            }
        };
        Ok((sp, n, carbon, metal, metal_per, dh))
    };
    let imps = [
        imp(Sp::Fe2O3, f.reduced_fe2o3, 3.0, Sp::Fe, 2.0)?,
        imp(Sp::Al2O3, f.reduced_al2o3, 3.0, Sp::Al, 2.0)?,
        imp(Sp::CaO, f.reduced_cao, 1.0, Sp::Ca, 1.0)?,
        imp(Sp::B2O3, f.reduced_b2o3, 3.0, Sp::B, 2.0)?,
        imp(Sp::P2O5, f.reduced_p2o5, 5.0, Sp::P, 2.0)?,
    ];
    let carbon_imp: f64 = imps.iter().map(|i| i.1 * i.2).sum();
    let energy_imp: f64 = imps.iter().map(|i| i.1 * i.5).sum();
    let mut scale = 1.0_f64;
    if carbon_imp > n_c {
        scale = scale.min(n_c / carbon_imp);
    }
    if energy_imp > chem_j {
        scale = scale.min(chem_j / energy_imp);
    }
    let carbon_left = n_c - carbon_imp * scale;
    let energy_left = chem_j - energy_imp * scale;

    // The silica: SiO escapes, the rest is silicon or carbide.
    let sigma = report.sio_fraction;
    let ratio = carbon_left / (2.0 * n_q);
    let phi = carbide_fraction(f, ratio, t);
    report.carbon_ratio = ratio;
    report.carbide_fraction = phi;
    let a_u = (1.0 - sigma) * (1.0 - phi);
    let b_u = (1.0 - sigma) * phi;
    let c_u = sigma;
    let carbon_u = c_u + 2.0 * a_u + 3.0 * b_u;
    let energy_u = a_u * (h.si_tap + 2.0 * h.co - h.quartz)
        + b_u * (h.sic + 2.0 * h.co - h.quartz)
        + c_u * (h.sio + h.co - h.quartz);
    if energy_u <= 0.0 {
        return Err(Error::Data(
            "furnace reaction enthalpy is not positive".into(),
        ));
    }
    let x_carbon = carbon_left / carbon_u;
    let x_energy = energy_left / energy_u;
    let x = n_q.min(x_carbon).min(x_energy).max(0.0);
    report.limit = if x >= n_q {
        Limit::Quartz
    } else if x_carbon <= x_energy {
        Limit::Carbon
    } else {
        Limit::Energy
    };
    let a = x * a_u;
    let b = x * b_u;
    let c = x * c_u;

    let mut metal = Inv::default();
    metal.add(Sp::Si, a);
    let mut residue = Inv::default();
    residue.add(Sp::Quartz, n_q - x);
    residue.add(Sp::Carbon, carbon_left - x * carbon_u);
    let mut co = c + 2.0 * a + 2.0 * b;
    for (sp, n, carbon, metal_sp, per, _) in imps {
        let r = n * scale;
        co += carbon * r;
        metal.add(metal_sp, per * r);
        residue.add(sp, charge.get(sp) - r);
        report.reduced_mol.insert(sp, r);
    }
    let mut carbide = Inv::default();
    carbide.add(Sp::SiC, b);
    let mut fume = Inv::default();
    fume.add(Sp::Quartz, c);

    report.converted_mol = x;
    report.silicon_mol = a;
    report.carbide_mol = b;
    report.sio_mol = c;
    report.co_mol = co;
    report.reaction_j = energy_imp * scale + x * energy_u;
    report.lining_j = lining_j;
    report.loss_j = loss_w * settings.duration_s;
    report.surplus_j = (chem_j - report.reaction_j).max(0.0);
    let si_kg = a * Sp::Si.kg_per_mol(elements)?;
    if si_kg > 0.0 {
        report.specific_kwh_per_kg = Some(electricity_j / 3.6e6 / si_kg);
    }
    report.silicon_yield = a / n_q;
    // Drop empty amounts so the lots carry only what is there.
    for inv in [&mut metal, &mut residue] {
        inv.0.retain(|_, n| *n > 0.0);
    }
    Ok(FurnaceRun {
        metal,
        carbide,
        residue,
        fume,
        report,
    })
}

/// Oxide-free stock lots of the bench: mass fractions to amounts.
pub fn stock_inv(kg: f64, fractions: &[(Sp, f64)], elements: &ElementTable) -> Result<Inv, Error> {
    let mut inv = Inv::default();
    for (sp, w) in fractions {
        inv.add(*sp, kg * w / sp.kg_per_mol(elements)?);
    }
    Ok(inv)
}
