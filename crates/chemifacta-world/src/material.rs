use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{WorldError, add, narrow, require};

macro_rules! unit {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(
            Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
        )]
        pub struct $name(pub u64);
    };
}
unit!(
    Grams,
    "Integer mass in grams; convert to core SI kg at an adapter boundary."
);
unit!(
    WaterLiters,
    "Solvent-water equivalent litres (1 litre = 1000 g in this approximate hydrology model), not total brine volume."
);
unit!(DepositId, "Stable deposit identifier within a region.");
unit!(LakeId, "Stable lake identifier within a region.");
unit!(SiteId, "Stable site identifier within a region.");
unit!(
    SurveyId,
    "Unique survey/analysis record identifier within player knowledge."
);

/// Neutral formula-unit mass bookkeeping, not aqueous speciation or a reaction
/// model. Coal is represented by fixed carbon + explicit gangue, not pure coal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Substance {
    NaCl,
    MgCl2,
    CaCl2,
    Na2SO4,
    CaCO3,
    SiO2,
    C,
    S,
    /// Potassium chloride: K+ of standard seawater in neutral-salt bookkeeping.
    KCl,
    /// Hematite principal component.
    Fe2O3,
    /// Pyrite principal component.
    FeS2,
    /// Pumice oxide components (W1.2): rhyolitic glass as an oxide-percent
    /// bookkeeping (docs/planet/W1_2.md), not mineral phases.
    Al2O3,
    Na2O,
    K2O,
    CaO,
    /// Kaolinite Al2Si2O5(OH)4: clay principal component and sand fines.
    Kaolinite,
    /// Nitratine (soda niter) principal component.
    NaNO3,
    /// Borax Na2B4O7·10H2O principal component.
    Borax,
    /// Atacamite Cu2Cl(OH)3 principal component (arid copper oxide zone).
    Atacamite,
    /// Galena PbS principal component (MET3a-2, carbonate hills).
    Galena,
    /// Silver sulfide Ag2S, the trace of silver in the galena (MET3a-2).
    SilverSulfide,
    /// Chalcopyrite CuFeS2 principal component (MET2b-2, arid plateau).
    Chalcopyrite,
    /// Uraninite UO2 principal component (NUC1d, carbonate hills).
    Uraninite,
    /// Cerium phosphate CePO4, the principal part of the monazite (NUC1d).
    CePO4,
    /// Lanthanum phosphate LaPO4, a part of the monazite (NUC1d).
    LaPO4,
    /// Neodymium phosphate NdPO4, a part of the monazite (NUC1d).
    NdPO4,
    /// Thorium silicate ThSiO4 (huttonite), the thorium of the monazite
    /// (NUC1d): Th4+ and Si4+ replace a rare earth and phosphorus.
    ThSiO4,
    /// Manganese dioxide MnO2, the pyrolusite of a bedded ore (ADV1f).
    Pyrolusite,
    /// Nickel sulfide NiS (millerite), the nickel of a sulfide ore (ADV1f).
    Millerite,
    /// Gibbsite Al(OH)3 of the bauxite (ELEC4d).
    Gibbsite,
    /// Boehmite AlO(OH) of the bauxite (ELEC4d).
    Boehmite,
    /// Anatase TiO2 of the bauxite (ELEC4d).
    Anatase,
    /// Sphalerite ZnS, the zinc blende of the carbonate hills (MET4).
    Sphalerite,
    /// Cassiterite SnO2, the tin of the coastal lode (MET5).
    Cassiterite,
    /// Arsenopyrite FeAsS of the tin lode (MET5).
    Arsenopyrite,
    /// Cinnabar HgS of the volcanic field (MET5).
    Cinnabar,
    /// Chlorargyrite AgCl (horn silver) of the oxidised zone of the silver vein (MET6).
    Chlorargyrite,
    /// Microcline KAlSi3O8, the potash feldspar of the granite (GEO1d).
    Microcline,
    /// Albite NaAlSi3O8, the soda feldspar of the granite (GEO1d).
    Albite,
    /// Muscovite KAl2(AlSi3O10)(OH)2, the white mica of the granite (GEO1d).
    Muscovite,
}

impl Substance {
    /// Every substance in fixed enum order (conservation audits iterate this).
    pub const ALL: [Self; 40] = [
        Self::NaCl,
        Self::MgCl2,
        Self::CaCl2,
        Self::Na2SO4,
        Self::CaCO3,
        Self::SiO2,
        Self::C,
        Self::S,
        Self::KCl,
        Self::Fe2O3,
        Self::FeS2,
        Self::Al2O3,
        Self::Na2O,
        Self::K2O,
        Self::CaO,
        Self::Kaolinite,
        Self::NaNO3,
        Self::Borax,
        Self::Atacamite,
        Self::Galena,
        Self::SilverSulfide,
        Self::Chalcopyrite,
        Self::Uraninite,
        Self::CePO4,
        Self::LaPO4,
        Self::NdPO4,
        Self::ThSiO4,
        Self::Pyrolusite,
        Self::Millerite,
        Self::Gibbsite,
        Self::Boehmite,
        Self::Anatase,
        Self::Sphalerite,
        Self::Cassiterite,
        Self::Arsenopyrite,
        Self::Cinnabar,
        Self::Chlorargyrite,
        Self::Microcline,
        Self::Albite,
        Self::Muscovite,
    ];
    pub fn formula(self) -> &'static str {
        match self {
            Self::NaCl => "NaCl",
            Self::MgCl2 => "MgCl2",
            Self::CaCl2 => "CaCl2",
            Self::Na2SO4 => "Na2SO4",
            Self::CaCO3 => "CaCO3",
            Self::SiO2 => "SiO2",
            Self::C => "C",
            Self::S => "S",
            Self::KCl => "KCl",
            Self::Fe2O3 => "Fe2O3",
            Self::FeS2 => "FeS2",
            Self::Al2O3 => "Al2O3",
            Self::Na2O => "Na2O",
            Self::K2O => "K2O",
            Self::CaO => "CaO",
            Self::Kaolinite => "Al2Si2O5(OH)4",
            Self::NaNO3 => "NaNO3",
            Self::Borax => "Na2B4O7·10H2O",
            Self::Atacamite => "Cu2Cl(OH)3",
            Self::Galena => "PbS",
            Self::SilverSulfide => "Ag2S",
            Self::Chalcopyrite => "CuFeS2",
            Self::Uraninite => "UO2",
            Self::CePO4 => "CePO4",
            Self::LaPO4 => "LaPO4",
            Self::NdPO4 => "NdPO4",
            Self::ThSiO4 => "ThSiO4",
            Self::Pyrolusite => "MnO2",
            Self::Millerite => "NiS",
            Self::Gibbsite => "Al(OH)3",
            Self::Boehmite => "AlO(OH)",
            Self::Anatase => "TiO2",
            Self::Sphalerite => "ZnS",
            Self::Cassiterite => "SnO2",
            Self::Arsenopyrite => "FeAsS",
            Self::Cinnabar => "HgS",
            Self::Chlorargyrite => "AgCl",
            Self::Microcline => "KAlSi3O8",
            Self::Albite => "NaAlSi3O8",
            Self::Muscovite => "KAl3Si3O12H2",
        }
    }
    pub fn is_salt(self) -> bool {
        matches!(
            self,
            Self::NaCl | Self::MgCl2 | Self::CaCl2 | Self::Na2SO4 | Self::KCl
        )
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MassInventory(BTreeMap<Substance, Grams>);

impl MassInventory {
    pub fn new(entries: impl IntoIterator<Item = (Substance, Grams)>) -> Result<Self, WorldError> {
        let mut result = Self::default();
        for (substance, amount) in entries {
            result.credit_one(substance, amount)?;
        }
        result.total()?;
        Ok(result)
    }
    pub fn components(&self) -> &BTreeMap<Substance, Grams> {
        &self.0
    }
    pub fn amount(&self, substance: Substance) -> Grams {
        self.0.get(&substance).copied().unwrap_or_default()
    }
    pub fn total(&self) -> Result<Grams, WorldError> {
        self.0
            .values()
            .try_fold(Grams(0), |n, m| Ok(Grams(add(n.0, m.0)?)))
    }
    pub fn fraction_ppm(&self, substance: Substance) -> Result<u32, WorldError> {
        let total = self.total()?.0;
        if total == 0 {
            return Ok(0);
        }
        Ok((u128::from(self.amount(substance).0) * 1_000_000 / u128::from(total)) as u32)
    }
    pub(crate) fn credit_one(
        &mut self,
        substance: Substance,
        amount: Grams,
    ) -> Result<(), WorldError> {
        if amount.0 != 0 {
            self.0
                .insert(substance, Grams(add(self.amount(substance).0, amount.0)?));
        }
        Ok(())
    }
    pub(crate) fn credit(&mut self, other: &Self) -> Result<(), WorldError> {
        let mut result = self.clone();
        for (&substance, &mass) in &other.0 {
            result.credit_one(substance, mass)?;
        }
        result.total()?;
        *self = result;
        Ok(())
    }
    /// Proportional withdrawal with deterministic remainder distribution in
    /// enum order. Every gram is owned by exactly one resulting inventory.
    pub(crate) fn withdraw(&mut self, amount: Grams) -> Result<Self, WorldError> {
        let total = self.total()?.0;
        if amount.0 > total {
            return Err(WorldError::Insufficient);
        }
        if amount.0 == 0 {
            return Ok(Self::default());
        }
        let mut taken = Self::default();
        for (&substance, &mass) in &self.0 {
            let share = narrow(u128::from(mass.0) * u128::from(amount.0) / u128::from(total))?;
            taken.credit_one(substance, Grams(share))?;
        }
        let mut remainder = amount.0 - taken.total()?.0;
        for (&substance, &mass) in &self.0 {
            if remainder != 0 && taken.amount(substance).0 < mass.0 {
                taken.credit_one(substance, Grams(1))?;
                remainder -= 1;
            }
        }
        require(remainder == 0, "mass apportionment")?;
        for (&substance, &mass) in &taken.0 {
            let left = self.amount(substance).0 - mass.0;
            self.0.insert(substance, Grams(left));
        }
        self.0.retain(|_, value| value.0 != 0);
        Ok(taken)
    }
    pub(crate) fn validate(&self) -> Result<(), WorldError> {
        require(self.0.values().all(|m| m.0 != 0), "zero inventory entry")?;
        self.total()?;
        Ok(())
    }
}

/// Nonvolatile salt stock includes dry salts when solvent evaporates. This
/// does not claim all stock is dissolved; M10 has no solubility calculation.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterParcel {
    pub water: WaterLiters,
    pub salts: MassInventory,
}

impl WaterParcel {
    pub fn total_mass(&self) -> Result<Grams, WorldError> {
        Ok(Grams(narrow(
            u128::from(self.water.0) * 1000 + u128::from(self.salts.total()?.0),
        )?))
    }
    pub(crate) fn validate(&self) -> Result<(), WorldError> {
        self.salts.validate()?;
        require(
            self.salts.components().keys().all(|s| s.is_salt()),
            "non-salt water component",
        )?;
        self.total_mass()?;
        Ok(())
    }
    pub(crate) fn credit(&mut self, other: &Self) -> Result<(), WorldError> {
        let water = WaterLiters(add(self.water.0, other.water.0)?);
        let mut salts = self.salts.clone();
        salts.credit(&other.salts)?;
        let result = Self { water, salts };
        result.validate()?;
        *self = result;
        Ok(())
    }
    pub(crate) fn withdraw(&mut self, amount: WaterLiters) -> Result<Self, WorldError> {
        if amount.0 > self.water.0 {
            return Err(WorldError::Insufficient);
        }
        if amount.0 == 0 {
            return Ok(Self::default());
        }
        let mut salts = MassInventory::default();
        for (&s, &mass) in self.salts.components() {
            let share =
                narrow(u128::from(mass.0) * u128::from(amount.0) / u128::from(self.water.0))?;
            salts.credit_one(s, Grams(share))?;
        }
        for (&s, &mass) in salts.components() {
            let left = self.salts.amount(s).0 - mass.0;
            self.salts.0.insert(s, Grams(left));
        }
        self.salts.0.retain(|_, value| value.0 != 0);
        self.water.0 -= amount.0;
        Ok(Self {
            water: amount,
            salts,
        })
    }
}
