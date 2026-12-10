//! Standard states at 1 bar from USGS Bulletin 2131 (ledger pack
//! `usgs-b2131.toml`). Every species is split into the structural branches the
//! source prints (alpha/gamma/delta iron, the 950 K hematite and 845.5 K
//! magnetite transitions, alpha/beta quartz). A transition is never smoothed:
//! each branch is evaluated only inside its own printed rows, and the two sides
//! of a transition are separate points. Outside the printed rows nothing is
//! returned. Values between printed rows are linear interpolations of H and S
//! (and Cp) and are flagged `estimated`; so are the quartz 844 K endpoints,
//! which are CHEMIFACTA integrations of the printed Cp equation.
//!
//! Source choice: these USGS values are the ones the metallurgy models use.
//! The ledger keeps the older CH1a/NBS evaluations as well (e.g. Fe2O3
//! formation enthalpy -824.2 kJ/mol against USGS -826.2 kJ/mol); see
//! [`Thermochemistry::legacy_formation_enthalpy`]. Existing CH1a models keep
//! their own values; nothing here overwrites them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ledger::Ledger;

use super::Error;

pub const REFERENCE_K: f64 = 298.15;
pub const STANDARD_PA: f64 = 100_000.0;
/// CODATA 2018 molar gas constant (exact), J/(mol K).
pub const R: f64 = 8.314_462_618_153_24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Species {
    Iron,
    /// Stoichiometric FeO, the source's "FERROUS OXIDE (Fictive)": a
    /// theoretical end member, not natural wustite Fe0.947O.
    FerrousOxide,
    /// Natural wustite Fe0.947O (USGS p.190), the iron monoxide phase the
    /// equilibrium uses. Nonstoichiometric: per formula unit 0.947 Fe + 1 O.
    Wustite,
    Magnetite,
    Hematite,
    /// Graphite. Amorphous carbon (charcoal, coke) is represented by graphite
    /// [simplification: its formation enthalpy differs slightly].
    Carbon,
    CarbonMonoxide,
    CarbonDioxide,
    Oxygen,
    Nitrogen,
    Hydrogen,
    Steam,
    Lime,
    Calcite,
    Quartz,
    /// MET1d-2: crystalline silicon (reduced into pig iron).
    Silicon,
    /// MET1d-2: pseudowollastonite CaSiO3, the thermal stand-in of the
    /// CaO-SiO2 part of blast-furnace slag (with its printed heat of fusion).
    Pseudowollastonite,
    /// MET1d-2b: corundum Al2O3 (burden clay and fuel ash alumina).
    Corundum,
    /// MET1d-2b: periclase MgO (fuel ash magnesia).
    Periclase,
    /// MET1d-2b: kaolinite Al2Si2O5(OH)4, the clay of the hematite ore
    /// gangue (printed rows 298.15-800 K).
    Kaolinite,
    /// MET1d-2b: cristobalite SiO2, the free silica of the slag at a hearth
    /// above 1700 K (the last printed quartz row). Not an equilibrium phase.
    Cristobalite,
    /// GEO1d: microcline KAlSi3O8, the potash feldspar of granite (printed
    /// rows 298.15-1400 K).
    Microcline,
    /// GEO1d: albite NaAlSi3O8 (298.15-1400 K).
    Albite,
    /// GEO1d: muscovite KAl3Si3O12H2, the Al/Si disordered row
    /// (298.15-1000 K).
    Muscovite,
    /// GEO1d: mullite Al6Si2O13, the needle phase of fired porcelain
    /// (298.15-1800 K).
    Mullite,
}

/// (element, atoms) per formula unit.
type Composition = &'static [(&'static str, f64)];

impl Species {
    pub const ALL: [Self; 25] = [
        Self::Iron,
        Self::FerrousOxide,
        Self::Wustite,
        Self::Magnetite,
        Self::Hematite,
        Self::Carbon,
        Self::CarbonMonoxide,
        Self::CarbonDioxide,
        Self::Oxygen,
        Self::Nitrogen,
        Self::Hydrogen,
        Self::Steam,
        Self::Lime,
        Self::Calcite,
        Self::Quartz,
        Self::Silicon,
        Self::Pseudowollastonite,
        Self::Corundum,
        Self::Periclase,
        Self::Kaolinite,
        Self::Cristobalite,
        Self::Microcline,
        Self::Albite,
        Self::Muscovite,
        Self::Mullite,
    ];

    /// The species the equilibrium may form. The stoichiometric FeO (Fictive)
    /// end member is excluded: as a pure phase it would be stable against
    /// Fe3O4 + Fe down to room temperature, while real wustite decomposes
    /// below about 843 K. It stays available for comparison reactions.
    pub const EQUILIBRIUM: [Self; 14] = [
        Self::Iron,
        Self::Wustite,
        Self::Magnetite,
        Self::Hematite,
        Self::Carbon,
        Self::CarbonMonoxide,
        Self::CarbonDioxide,
        Self::Oxygen,
        Self::Nitrogen,
        Self::Hydrogen,
        Self::Steam,
        Self::Lime,
        Self::Calcite,
        Self::Quartz,
    ];

    pub const fn formula(self) -> &'static str {
        match self {
            Self::Iron => "Fe",
            Self::FerrousOxide => "FeO",
            Self::Wustite => "Fe0.947O",
            Self::Magnetite => "Fe3O4",
            Self::Hematite => "Fe2O3",
            Self::Carbon => "C",
            Self::CarbonMonoxide => "CO",
            Self::CarbonDioxide => "CO2",
            Self::Oxygen => "O2",
            Self::Nitrogen => "N2",
            Self::Hydrogen => "H2",
            Self::Steam => "H2O",
            Self::Lime => "CaO",
            Self::Calcite => "CaCO3",
            Self::Quartz => "SiO2",
            Self::Silicon => "Si",
            Self::Pseudowollastonite => "CaSiO3",
            Self::Corundum => "Al2O3",
            Self::Periclase => "MgO",
            Self::Kaolinite => "Al2Si2O9H4",
            Self::Cristobalite => "SiO2",
            Self::Microcline => "KAlSi3O8",
            Self::Albite => "NaAlSi3O8",
            Self::Muscovite => "KAl3Si3O12H2",
            Self::Mullite => "Al6Si2O13",
        }
    }

    pub const fn is_gas(self) -> bool {
        matches!(
            self,
            Self::CarbonMonoxide
                | Self::CarbonDioxide
                | Self::Oxygen
                | Self::Nitrogen
                | Self::Hydrogen
                | Self::Steam
        )
    }

    pub const fn composition(self) -> Composition {
        match self {
            Self::Iron => &[("Fe", 1.0)],
            Self::FerrousOxide => &[("Fe", 1.0), ("O", 1.0)],
            Self::Wustite => &[("Fe", 0.947), ("O", 1.0)],
            Self::Magnetite => &[("Fe", 3.0), ("O", 4.0)],
            Self::Hematite => &[("Fe", 2.0), ("O", 3.0)],
            Self::Carbon => &[("C", 1.0)],
            Self::CarbonMonoxide => &[("C", 1.0), ("O", 1.0)],
            Self::CarbonDioxide => &[("C", 1.0), ("O", 2.0)],
            Self::Oxygen => &[("O", 2.0)],
            Self::Nitrogen => &[("N", 2.0)],
            Self::Hydrogen => &[("H", 2.0)],
            Self::Steam => &[("H", 2.0), ("O", 1.0)],
            Self::Lime => &[("Ca", 1.0), ("O", 1.0)],
            Self::Calcite => &[("Ca", 1.0), ("C", 1.0), ("O", 3.0)],
            Self::Quartz => &[("Si", 1.0), ("O", 2.0)],
            Self::Silicon => &[("Si", 1.0)],
            Self::Pseudowollastonite => &[("Ca", 1.0), ("Si", 1.0), ("O", 3.0)],
            Self::Corundum => &[("Al", 2.0), ("O", 3.0)],
            Self::Periclase => &[("Mg", 1.0), ("O", 1.0)],
            Self::Kaolinite => &[("Al", 2.0), ("Si", 2.0), ("O", 9.0), ("H", 4.0)],
            Self::Cristobalite => &[("Si", 1.0), ("O", 2.0)],
            Self::Microcline => &[("K", 1.0), ("Al", 1.0), ("Si", 3.0), ("O", 8.0)],
            Self::Albite => &[("Na", 1.0), ("Al", 1.0), ("Si", 3.0), ("O", 8.0)],
            Self::Muscovite => &[
                ("K", 1.0),
                ("Al", 3.0),
                ("Si", 3.0),
                ("O", 12.0),
                ("H", 2.0),
            ],
            Self::Mullite => &[("Al", 6.0), ("Si", 2.0), ("O", 13.0)],
        }
    }

    pub fn atoms(self, element: &str) -> f64 {
        self.composition()
            .iter()
            .find(|(e, _)| *e == element)
            .map_or(0.0, |(_, n)| *n)
    }

    /// Ledger record of the low-temperature (reference) branch.
    pub const fn record(self) -> &'static str {
        match self {
            Self::Iron => "substance.iron",
            Self::FerrousOxide => "substance.ferrous_oxide",
            Self::Wustite => "phase.wustite",
            Self::Magnetite => "substance.magnetite",
            Self::Hematite => "species.legacy_072",
            Self::Carbon => "species.legacy_056",
            Self::CarbonMonoxide => "species.legacy_052",
            Self::CarbonDioxide => "species.legacy_015",
            Self::Oxygen => "species.legacy_053",
            Self::Nitrogen => "species.legacy_054",
            Self::Hydrogen => "substance.hydrogen",
            Self::Steam => "species.legacy_002",
            Self::Lime => "species.legacy_024",
            Self::Calcite => "species.legacy_023",
            Self::Quartz => "substance.quartz",
            Self::Silicon => "substance.silicon",
            Self::Pseudowollastonite => "phase.pseudowollastonite",
            Self::Corundum => "substance.alumina",
            Self::Periclase => "substance.magnesia",
            Self::Kaolinite => "substance.kaolinite",
            Self::Cristobalite => "phase.cristobalite",
            Self::Microcline => "substance.microcline",
            Self::Albite => "substance.albite",
            Self::Muscovite => "substance.muscovite",
            Self::Mullite => "substance.mullite",
        }
    }

    /// Ledger property keys of the printed branches, low to high temperature.
    const fn branch_keys(self) -> &'static [&'static str] {
        match self {
            Self::Iron => &["iron", "iron_gamma", "iron_delta"],
            Self::FerrousOxide => &["ferrous_oxide"],
            Self::Wustite => &["wustite"],
            Self::Magnetite => &["magnetite", "magnetite_high"],
            Self::Hematite => &["hematite", "hematite_high"],
            Self::Carbon => &["graphite"],
            Self::CarbonMonoxide => &["carbon_monoxide"],
            Self::CarbonDioxide => &["carbon_dioxide"],
            Self::Oxygen => &["oxygen"],
            Self::Nitrogen => &["nitrogen"],
            Self::Hydrogen => &["hydrogen"],
            Self::Steam => &["steam"],
            Self::Lime => &["lime"],
            Self::Calcite => &["calcite"],
            Self::Quartz => &["quartz", "quartz_beta"],
            Self::Silicon => &["silicon", "silicon_liquid"],
            Self::Pseudowollastonite => &["pseudowollastonite"],
            Self::Corundum => &["corundum"],
            Self::Periclase => &["periclase"],
            Self::Kaolinite => &["kaolinite"],
            Self::Cristobalite => &["cristobalite"],
            Self::Microcline => &["microcline"],
            Self::Albite => &["albite"],
            Self::Muscovite => &["muscovite"],
            Self::Mullite => &["mullite"],
        }
    }
}

/// One evaluated state of one phase at one temperature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// Ledger record of the structural branch (e.g. `phase.iron_gamma`).
    pub phase_record: String,
    /// Formation enthalpy at 298.15 K plus the enthalpy increment, J/mol.
    pub enthalpy_j_per_mol: f64,
    pub entropy_j_per_mol_k: f64,
    pub heat_capacity_j_per_mol_k: f64,
    /// True between printed rows (linear interpolation) or at a computed
    /// transition endpoint: an estimate, not a printed datum.
    pub estimated: bool,
}

impl Point {
    pub fn gibbs_j_per_mol(&self, kelvin: f64) -> f64 {
        self.enthalpy_j_per_mol - kelvin * self.entropy_j_per_mol_k
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Row {
    t: f64,
    cp: f64,
    s: f64,
    h: f64,
    estimated: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Branch {
    record: String,
    rows: Vec<Row>,
}

impl Branch {
    fn min(&self) -> f64 {
        self.rows[0].t
    }
    fn max(&self) -> f64 {
        self.rows[self.rows.len() - 1].t
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Data {
    formation_h: f64,
    branches: Vec<Branch>,
    /// Printed heat of fusion at the melting point (K, J/mol), if imported.
    fusion: Option<(f64, f64)>,
}

/// A structural or magnetic transition between printed branches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kelvin: f64,
    pub from_record: String,
    pub to_record: String,
    /// H(high side) - H(low side), J/mol. Zero for the continuous magnetic
    /// transition of magnetite; carries the source rounding of (H-H298)/T.
    pub latent_heat_j_per_mol: f64,
    pub estimated: bool,
}

#[derive(Debug, Clone)]
pub struct Thermochemistry {
    data: BTreeMap<Species, Data>,
}

impl Thermochemistry {
    pub fn builtin() -> Result<Self, Error> {
        let ledger = Ledger::builtin().map_err(|e| Error::Data(e.to_string()))?;
        Self::from_ledger(&ledger)
    }

    pub fn from_ledger(ledger: &Ledger) -> Result<Self, Error> {
        let mut data = BTreeMap::new();
        for species in Species::ALL {
            let keys = species.branch_keys();
            let formation = ledger
                .property(&format!("usgs.{}.formation_enthalpy", keys[0]))
                .ok_or_else(|| Error::Data(format!("missing {} formation enthalpy", keys[0])))?;
            let mut branches = Vec::new();
            for key in keys {
                let table = |quantity: &str| -> Result<Vec<[f64; 2]>, Error> {
                    let p = ledger
                        .property(&format!("usgs.{key}.{quantity}"))
                        .ok_or_else(|| Error::Data(format!("missing {key}/{quantity}")))?;
                    if p.model != "table" {
                        return Err(Error::Data(format!("{key}/{quantity} is not a table")));
                    }
                    Ok(p.values.as_chunks::<2>().0.to_vec())
                };
                let (cp, s, h) = (
                    table("heat_capacity")?,
                    table("entropy")?,
                    table("enthalpy_increment")?,
                );
                if cp.len() != s.len() || s.len() != h.len() {
                    return Err(Error::Data(format!("{key}: row mismatch")));
                }
                let mut rows = Vec::new();
                for ((a, b), c) in cp.iter().zip(&s).zip(&h) {
                    if a[0] != b[0] || b[0] != c[0] {
                        return Err(Error::Data(format!("{key}: temperature mismatch")));
                    }
                    rows.push(Row {
                        t: a[0],
                        cp: a[1],
                        s: b[1],
                        h: c[1],
                        estimated: false,
                    });
                }
                let record = ledger
                    .property(&format!("usgs.{key}.heat_capacity"))
                    .map(|p| p.record.clone())
                    .unwrap_or_default();
                branches.push(Branch { record, rows });
            }
            if species == Species::Quartz {
                // Computed 844 K endpoints close the gap between the last
                // printed alpha row (800 K) and the first beta row (900 K).
                for (branch, side) in branches.iter_mut().zip(["alpha", "beta"]) {
                    let get = |q: &str| -> Result<f64, Error> {
                        ledger
                            .property(&format!("usgs.quartz_transition_844.{side}_{q}"))
                            .map(|p| p.values[0])
                            .ok_or_else(|| Error::Data(format!("missing quartz {side} {q}")))
                    };
                    let row = Row {
                        t: 844.0,
                        cp: get("heat_capacity")?,
                        s: get("entropy")?,
                        h: get("enthalpy_increment")?,
                        estimated: true,
                    };
                    if side == "alpha" {
                        branch.rows.push(row);
                    } else {
                        branch.rows.insert(0, row);
                    }
                }
            }
            for pair in branches.windows(2) {
                if pair[0].max() != pair[1].min() {
                    return Err(Error::Data(format!("{species:?}: branches do not meet")));
                }
            }
            let fusion = ledger
                .property(&format!("usgs.{}.fusion_enthalpy", keys[0]))
                .map(|p| {
                    let k = p.validity.temperature_k.map(|r| r.min).ok_or_else(|| {
                        Error::Data(format!("{}: fusion without its temperature", keys[0]))
                    })?;
                    Ok::<_, Error>((k, p.values[0]))
                })
                .transpose()?;
            data.insert(
                species,
                Data {
                    formation_h: formation.values[0],
                    branches,
                    fusion,
                },
            );
        }
        Ok(Self { data })
    }

    /// Printed range of the species (all branches together), K.
    pub fn range(&self, species: Species) -> (f64, f64) {
        let d = &self.data[&species];
        (d.branches[0].min(), d.branches[d.branches.len() - 1].max())
    }

    /// The highest temperature at which every listed species has data.
    pub fn common_maximum(&self, species: impl IntoIterator<Item = Species>) -> f64 {
        species
            .into_iter()
            .map(|s| self.range(s).1)
            .fold(f64::INFINITY, f64::min)
    }

    /// The printed heat of fusion and its melting point (J/mol, K), where
    /// the source prints one and the ledger imports it (MET1d-2: iron,
    /// pseudowollastonite).
    pub fn fusion(&self, species: Species) -> Option<(f64, f64)> {
        self.data[&species].fusion.map(|(k, h)| (h, k))
    }

    /// At a transition temperature returns the high-temperature branch.
    pub fn at(&self, species: Species, kelvin: f64) -> Result<Point, Error> {
        self.evaluate(species, kelvin, false)
    }

    /// At a transition temperature returns the low-temperature branch.
    pub fn low_side_at(&self, species: Species, kelvin: f64) -> Result<Point, Error> {
        self.evaluate(species, kelvin, true)
    }

    pub fn transitions(&self, species: Species) -> Vec<Transition> {
        let d = &self.data[&species];
        d.branches
            .windows(2)
            .map(|pair| {
                let low = pair[0].rows[pair[0].rows.len() - 1];
                let high = pair[1].rows[0];
                Transition {
                    kelvin: high.t,
                    from_record: pair[0].record.clone(),
                    to_record: pair[1].record.clone(),
                    latent_heat_j_per_mol: high.h - low.h,
                    estimated: low.estimated || high.estimated,
                }
            })
            .collect()
    }

    fn evaluate(&self, species: Species, kelvin: f64, low_side: bool) -> Result<Point, Error> {
        evaluate_data(&self.data[&species], kelvin, low_side)
    }

    /// Dimensionless standard chemical potential G/(RT) at 1 bar.
    pub fn gibbs_over_rt(&self, species: Species, kelvin: f64) -> Result<f64, Error> {
        Ok(self.at(species, kelvin)?.gibbs_j_per_mol(kelvin) / (R * kelvin))
    }

    /// Formation enthalpies of the same ledger record from other evaluations
    /// (legacy CH1a/NBS etc.), as (source, J/mol). Kept side by side, never
    /// merged; the metallurgy models use the USGS value.
    pub fn legacy_formation_enthalpy(ledger: &Ledger, species: Species) -> Vec<(String, f64)> {
        ledger
            .properties()
            .filter(|p| {
                p.record == species.record()
                    && p.quantity == "formation_enthalpy"
                    && p.source != "usgs-b2131"
            })
            .map(|p| (p.source.clone(), p.values[0]))
            .collect()
    }
}

/// A reaction among the [`Species`]; coefficients negative for reactants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reaction {
    pub id: &'static str,
    pub terms: Vec<(Species, f64)>,
}

impl Reaction {
    /// Element balance of the written stoichiometry (should be all zero).
    pub fn element_imbalance(&self) -> BTreeMap<&'static str, f64> {
        let mut out = BTreeMap::new();
        for (s, nu) in &self.terms {
            for (e, n) in s.composition() {
                *out.entry(*e).or_insert(0.0) += nu * n;
            }
        }
        out
    }

    pub fn delta_h(&self, thermo: &Thermochemistry, kelvin: f64) -> Result<f64, Error> {
        let mut sum = 0.0;
        for (s, nu) in &self.terms {
            sum += nu * thermo.at(*s, kelvin)?.enthalpy_j_per_mol;
        }
        Ok(sum)
    }

    pub fn delta_g(&self, thermo: &Thermochemistry, kelvin: f64) -> Result<f64, Error> {
        let mut sum = 0.0;
        for (s, nu) in &self.terms {
            sum += nu * thermo.at(*s, kelvin)?.gibbs_j_per_mol(kelvin);
        }
        Ok(sum)
    }

    /// Standard equilibrium constant (1 bar standard state).
    pub fn equilibrium_constant(
        &self,
        thermo: &Thermochemistry,
        kelvin: f64,
    ) -> Result<f64, Error> {
        Ok((-self.delta_g(thermo, kelvin)? / (R * kelvin)).exp())
    }
}

/// Coefficient of the magnetite -> wustite step per mol Fe3O4:
/// Fe3O4 + a CO = (3/0.947) Fe0.947O + a CO2 with a = 4 - 3/0.947.
const MAGNETITE_TO_WUSTITE_CO: f64 = 4.0 - 3.0 / 0.947;

/// The declared reaction set of the iron/carbon/lime model (MET1a case A).
/// The equilibrium solver works in the space these reactions span (the
/// species of [`Species::EQUILIBRIUM`]); the list is also used to report
/// per-reaction heats and the direction of each step.
pub fn reaction_set() -> Vec<Reaction> {
    use Species::*;
    let w = 3.0 / 0.947;
    vec![
        Reaction {
            id: "hematite_to_magnetite_by_co",
            terms: vec![
                (Hematite, -3.0),
                (CarbonMonoxide, -1.0),
                (Magnetite, 2.0),
                (CarbonDioxide, 1.0),
            ],
        },
        Reaction {
            id: "magnetite_to_wustite_by_co",
            terms: vec![
                (Magnetite, -1.0),
                (CarbonMonoxide, -MAGNETITE_TO_WUSTITE_CO),
                (Wustite, w),
                (CarbonDioxide, MAGNETITE_TO_WUSTITE_CO),
            ],
        },
        Reaction {
            id: "wustite_to_iron_by_co",
            terms: vec![
                (Wustite, -1.0),
                (CarbonMonoxide, -1.0),
                (Iron, 0.947),
                (CarbonDioxide, 1.0),
            ],
        },
        Reaction {
            id: "boudouard",
            terms: vec![(CarbonDioxide, -1.0), (Carbon, -1.0), (CarbonMonoxide, 2.0)],
        },
        Reaction {
            id: "wustite_to_iron_by_carbon",
            terms: vec![
                (Wustite, -1.0),
                (Carbon, -1.0),
                (Iron, 0.947),
                (CarbonMonoxide, 1.0),
            ],
        },
        Reaction {
            id: "calcite_decomposition",
            terms: vec![(Calcite, -1.0), (Lime, 1.0), (CarbonDioxide, 1.0)],
        },
        Reaction {
            id: "carbon_combustion",
            terms: vec![(Carbon, -1.0), (Oxygen, -1.0), (CarbonDioxide, 1.0)],
        },
        Reaction {
            id: "carbon_monoxide_combustion",
            terms: vec![(CarbonMonoxide, -2.0), (Oxygen, -1.0), (CarbonDioxide, 2.0)],
        },
        Reaction {
            id: "magnetite_oxidation",
            terms: vec![(Magnetite, -4.0), (Oxygen, -1.0), (Hematite, 6.0)],
        },
        Reaction {
            id: "water_gas",
            terms: vec![
                (Carbon, -1.0),
                (Steam, -1.0),
                (CarbonMonoxide, 1.0),
                (Hydrogen, 1.0),
            ],
        },
        Reaction {
            id: "water_gas_shift",
            terms: vec![
                (CarbonMonoxide, -1.0),
                (Steam, -1.0),
                (CarbonDioxide, 1.0),
                (Hydrogen, 1.0),
            ],
        },
    ]
}

/// The same steps written with the stoichiometric FeO (Fictive) end member,
/// for comparison only (never used by the equilibrium).
pub fn fictive_ferrous_oxide_reactions() -> Vec<Reaction> {
    use Species::*;
    vec![
        Reaction {
            id: "magnetite_to_fictive_feo_by_co",
            terms: vec![
                (Magnetite, -1.0),
                (CarbonMonoxide, -1.0),
                (FerrousOxide, 3.0),
                (CarbonDioxide, 1.0),
            ],
        },
        Reaction {
            id: "fictive_feo_to_iron_by_co",
            terms: vec![
                (FerrousOxide, -1.0),
                (CarbonMonoxide, -1.0),
                (Iron, 1.0),
                (CarbonDioxide, 1.0),
            ],
        },
        Reaction {
            id: "fictive_feo_to_iron_by_carbon",
            terms: vec![
                (FerrousOxide, -1.0),
                (Carbon, -1.0),
                (Iron, 1.0),
                (CarbonMonoxide, 1.0),
            ],
        },
    ]
}

/// MET3a-1: the printed rows of one more species (the lead system), loaded
/// from the ledger by its branch keys (low to high temperature, the first
/// key carrying the formation enthalpy). Same row checks and evaluation as
/// [`Thermochemistry`], kept apart so that the MET1 data (and the replay
/// fingerprints built from it) do not change.
pub(crate) fn load_data(ledger: &Ledger, keys: &[&str]) -> Result<Data, Error> {
    let formation = ledger
        .property(&format!("usgs.{}.formation_enthalpy", keys[0]))
        .ok_or_else(|| Error::Data(format!("missing {} formation enthalpy", keys[0])))?;
    let mut branches = Vec::new();
    for key in keys {
        let table = |quantity: &str| -> Result<Vec<[f64; 2]>, Error> {
            let p = ledger
                .property(&format!("usgs.{key}.{quantity}"))
                .ok_or_else(|| Error::Data(format!("missing {key}/{quantity}")))?;
            if p.model != "table" {
                return Err(Error::Data(format!("{key}/{quantity} is not a table")));
            }
            Ok(p.values.as_chunks::<2>().0.to_vec())
        };
        let (cp, s, h) = (
            table("heat_capacity")?,
            table("entropy")?,
            table("enthalpy_increment")?,
        );
        if cp.len() != s.len() || s.len() != h.len() || cp.is_empty() {
            return Err(Error::Data(format!("{key}: row mismatch")));
        }
        let mut rows = Vec::new();
        for ((a, b), c) in cp.iter().zip(&s).zip(&h) {
            if a[0] != b[0] || b[0] != c[0] {
                return Err(Error::Data(format!("{key}: temperature mismatch")));
            }
            rows.push(Row {
                t: a[0],
                cp: a[1],
                s: b[1],
                h: c[1],
                estimated: false,
            });
        }
        let record = ledger
            .property(&format!("usgs.{key}.heat_capacity"))
            .map(|p| p.record.clone())
            .unwrap_or_default();
        branches.push(Branch { record, rows });
    }
    for pair in branches.windows(2) {
        if pair[0].max() != pair[1].min() {
            return Err(Error::Data(format!("{}: branches do not meet", keys[0])));
        }
    }
    Ok(Data {
        formation_h: formation.values[0],
        branches,
        fusion: None,
    })
}

impl Data {
    /// Adds `delta` J/mol to the formation enthalpy (a change of the
    /// reference state of an element, recorded by the caller).
    pub(crate) fn shift_formation(&mut self, delta: f64) {
        self.formation_h += delta;
    }

    pub(crate) fn range(&self) -> (f64, f64) {
        (
            self.branches[0].min(),
            self.branches[self.branches.len() - 1].max(),
        )
    }

    /// The temperature where the first two printed branches meet (the
    /// melting point of a species printed as crystal and liquid rows).
    pub(crate) fn first_junction(&self) -> Option<f64> {
        (self.branches.len() > 1).then(|| self.branches[0].max())
    }
}

/// A point of one species' printed rows (see [`Thermochemistry::at`]).
pub(crate) fn evaluate_data(d: &Data, kelvin: f64, low_side: bool) -> Result<Point, Error> {
    if !kelvin.is_finite() {
        return Err(Error::Input("temperature must be finite"));
    }
    let branch = d
        .branches
        .iter()
        .filter(|b| (b.min()..=b.max()).contains(&kelvin))
        .reduce(|a, b| if low_side { a } else { b })
        .ok_or(Error::Range("temperature outside the printed USGS rows"))?;
    let rows = &branch.rows;
    let i = rows.partition_point(|r| r.t < kelvin);
    let (cp, s, h, estimated) = if rows[i].t == kelvin {
        (rows[i].cp, rows[i].s, rows[i].h, rows[i].estimated)
    } else {
        let (a, b) = (rows[i - 1], rows[i]);
        let w = (kelvin - a.t) / (b.t - a.t);
        let lerp = |x: f64, y: f64| x + (y - x) * w;
        (lerp(a.cp, b.cp), lerp(a.s, b.s), lerp(a.h, b.h), true)
    };
    Ok(Point {
        phase_record: branch.record.clone(),
        enthalpy_j_per_mol: d.formation_h + h,
        entropy_j_per_mol_k: s,
        heat_capacity_j_per_mol_k: cp,
        estimated,
    })
}
