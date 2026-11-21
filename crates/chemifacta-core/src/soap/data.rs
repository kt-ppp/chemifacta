//! The measured data of the soap model: the USDA fatty acid composition of
//! the three representative fats (data/fat/fat-composition.toml, CC0) and
//! Clark's soap test table (data/fat/clark-1847.toml, public domain). Both
//! are used only while their ledger sources are cleared.

use std::sync::OnceLock;

use serde::Deserialize;

use super::{Chain, Error};

pub const COMPOSITION_SOURCE: &str = include_str!("../../../../data/fat/fat-composition.toml");
pub const CLARK_SOURCE: &str = include_str!("../../../../data/fat/clark-1847.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct CompositionFile {
    schema_version: u32,
    source: String,
    retrieved: String,
    fats: Vec<FatRecord>,
}

/// One USDA food record: g (mg) per 100 g of food.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FatRecord {
    pub id: String,
    pub material: String,
    pub fdc_id: u64,
    pub ndb_number: String,
    pub description: String,
    pub data_type: String,
    pub publication_date: String,
    pub response_sha256: String,
    pub total_lipid_g: f64,
    pub water_g: f64,
    pub ash_g: f64,
    pub group_totals_g: [f64; 3],
    /// [nutrient id, carbons, double bonds, g per 100 g]
    pub acids: Vec<[f64; 4]>,
    /// [nutrient id, mg per 100 g]
    pub unsaponifiable_mg: Vec<[f64; 2]>,
}

impl FatRecord {
    /// The fatty acids, g per 100 g, by chain.
    pub fn acids(&self) -> Result<Vec<(Chain, f64)>, Error> {
        self.acids
            .iter()
            .map(|[_, c, d, g]| {
                if c.fract() != 0.0 || d.fract() != 0.0 || *c < 0.0 || *d < 0.0 {
                    return Err(Error::Data(format!("chain of {}", self.id)));
                }
                Ok((Chain::new(*c as u32, *d as u32)?, *g))
            })
            .collect()
    }

    /// Reported unsaponifiable matter, g per 100 g.
    pub fn unsaponifiable_g(&self) -> f64 {
        self.unsaponifiable_mg.iter().map(|[_, mg]| mg * 1e-3).sum()
    }
}

/// The three USDA records, checked once.
pub fn fats() -> Result<&'static [FatRecord], Error> {
    static F: OnceLock<Result<Vec<FatRecord>, Error>> = OnceLock::new();
    F.get_or_init(|| {
        let f: CompositionFile =
            toml::from_str(COMPOSITION_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        if f.schema_version != 1 || f.retrieved.trim().is_empty() {
            return Err(Error::Data("fat composition header".into()));
        }
        if !crate::lime::source_cleared(&f.source)? {
            return Err(Error::Data(format!("source {} is not cleared", f.source)));
        }
        for r in &f.fats {
            let nonneg = |x: f64| x.is_finite() && x >= 0.0;
            if r.data_type != "SR Legacy"
                || r.response_sha256.len() != 64
                || !(nonneg(r.total_lipid_g) && nonneg(r.water_g) && nonneg(r.ash_g))
                || r.acids.is_empty()
                || r.acids.iter().any(|row| !(nonneg(row[3]) && row[3] > 0.0))
                || r.unsaponifiable_mg.iter().any(|row| !nonneg(row[1]))
            {
                return Err(Error::Data(format!("fat composition {}", r.id)));
            }
            let chains = r.acids()?;
            for (i, (c, _)) in chains.iter().enumerate() {
                if chains[..i].iter().any(|(d, _)| d == c) {
                    return Err(Error::Data(format!("duplicate chain in {}", r.id)));
                }
            }
        }
        Ok(f.fats)
    })
    .as_ref()
    .map(Vec::as_slice)
    .map_err(Clone::clone)
}

pub fn fat(id: &str) -> Result<&'static FatRecord, Error> {
    fats()?
        .iter()
        .find(|f| f.id == id)
        .ok_or_else(|| Error::Data(format!("no fat {id}")))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClarkFile {
    schema_version: u32,
    source: String,
    water_measures: f64,
    water_parts_per_degree: f64,
    points: Vec<[f64; 2]>,
    reagent_degrees: [f64; 2],
}

/// Clark's table and the soap test the bench derives from it. Measures are
/// masses: 100 measures of water, the soap test measured as solution.
#[derive(Debug, Clone)]
pub struct Clark {
    pub water_measures: f64,
    pub water_parts_per_degree: f64,
    /// [degree, soap test measures]
    pub points: Vec<[f64; 2]>,
    pub reagent_degrees: [f64; 2],
    /// Calcium (or its equivalent) of one degree, mol per kg of water.
    pub degree_mol_per_kg: f64,
    /// The soap test's soap, mol of chains per kg of solution [estimate].
    pub soap_mol_per_kg_solution: f64,
    /// Water in a kg of the soap test, kg.
    pub water_per_kg_solution: f64,
    /// Soap left dissolved at which the lather lasts, mol per kg of water
    /// [estimate].
    pub lather_mol_per_kg: f64,
}

impl Clark {
    /// Soap test measures (per `water_measures` of water) at `degrees`, by
    /// the bench's model: the soap the hardness takes (1:2) plus the lather
    /// point over the water of the bottle and the test.
    pub fn model_measures(&self, degrees: f64) -> f64 {
        let w = self.water_measures;
        (2.0 * degrees * self.degree_mol_per_kg * w + self.lather_mol_per_kg * w)
            / (self.soap_mol_per_kg_solution - self.lather_mol_per_kg * self.water_per_kg_solution)
    }
}

/// Clark's table, checked once; the soap test standardized from its two
/// reagent rows as Clark's own was (1:2 calcium to soap). The test's soap is
/// taken as sodium oleate [estimate: Castile soap].
pub fn clark(elements: &crate::element::ElementTable) -> Result<&'static Clark, Error> {
    static C: OnceLock<Result<Clark, Error>> = OnceLock::new();
    C.get_or_init(|| {
        let f: ClarkFile = toml::from_str(CLARK_SOURCE).map_err(|e| Error::Data(e.to_string()))?;
        if f.schema_version != 1
            || !(f.water_measures > 0.0 && f.water_parts_per_degree > 0.0)
            || f.points.len() < 3
            || f.points
                .windows(2)
                .any(|w| w[1][0] <= w[0][0] || w[1][1] <= w[0][1])
        {
            return Err(Error::Data("Clark table".into()));
        }
        if !crate::lime::source_cleared(&f.source)? {
            return Err(Error::Data(format!("source {} is not cleared", f.source)));
        }
        let row = |deg: f64| {
            f.points
                .iter()
                .find(|p| p[0] == deg)
                .map(|p| p[1])
                .ok_or_else(|| Error::Data("Clark reagent row".into()))
        };
        let [d0, d1] = f.reagent_degrees;
        let (s0, s1) = (row(d0)?, row(d1)?);
        let chalk = super::molar("CaCO3", elements)?;
        let soap_kg_per_mol = super::molar(&Chain::new(18, 1)?.soap_formula(), elements)?;
        let degree_mol_per_kg = 1.0 / f.water_parts_per_degree / chalk;
        let w = f.water_measures;
        let (h0, h1) = (d0 * degree_mol_per_kg, d1 * degree_mol_per_kg);
        // The lather lasts when a s - 2 h w = L (w + b s) at both rows: a is
        // the soap per kg of test, b its water (1 - a M).
        let mut b = 1.0;
        let (mut a, mut lather) = (0.0, 0.0);
        for _ in 0..50 {
            let k = (w + b * s1) / (w + b * s0);
            a = 2.0 * w * (h1 - h0 * k) / (s1 - s0 * k);
            lather = (a * s0 - 2.0 * h0 * w) / (w + b * s0);
            b = 1.0 - a * soap_kg_per_mol;
        }
        if !(a.is_finite() && a > 0.0 && lather.is_finite() && lather > 0.0 && b > 0.0) {
            return Err(Error::Data("Clark soap test".into()));
        }
        Ok(Clark {
            water_measures: w,
            water_parts_per_degree: f.water_parts_per_degree,
            points: f.points,
            reagent_degrees: f.reagent_degrees,
            degree_mol_per_kg,
            soap_mol_per_kg_solution: a,
            water_per_kg_solution: b,
            lather_mol_per_kg: lather,
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}
