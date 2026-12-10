//! NOTE2c (docs/research/NOTE2c.md): what each player operation does to the
//! containers it names — the one table a sample's lineage is computed from.
//! The match has no wildcard arm: a new operation does not compile until it
//! is written here. Only the operation the player performed is read; nothing
//! of the backend's composition is.

use chemifacta_lab::Selection;

use crate::PlayerOperation as P;

/// How an operation treats a sample (docs/design/note2-verification.md 決定
/// 2: an independent sample needs a making operation of its own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    /// 作る: makes a sample, or changes what one is — reactions, firing,
    /// curing, purifying a gas, runs of apparatus and of a pilot.
    Making,
    /// 移す: moves material — pouring, weighing out, cutting, mixing stocks.
    Moving,
    /// Handles a sample without making a new one: stirring, heating,
    /// filtering and the steps of an analysis before its reading.
    Handling,
    /// Reads a sample; a `portion` reading uses up part of it.
    Reading { portion: bool },
    /// Works a value out of earlier readings.
    Working,
    /// Apparatus settings, time and washing: no sample moves.
    Setup,
    /// NOTE2d: a blank test: no sample at all (its analysis' treatment).
    Blank,
}

/// The containers one operation names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationFacts {
    pub kind: OperationKind,
    /// Containers whose material is the sample.
    pub samples: Vec<String>,
    /// Reagents and other material that goes into what is made.
    pub reagents: Vec<String>,
    /// Containers receiving material (changed in place: itself).
    pub products: Vec<String>,
    /// Containers left empty.
    pub emptied: Vec<String>,
}

impl OperationFacts {
    fn new(kind: OperationKind) -> Self {
        Self {
            kind,
            samples: Vec::new(),
            reagents: Vec::new(),
            products: Vec::new(),
            emptied: Vec::new(),
        }
    }
    fn samples<'a>(mut self, names: impl IntoIterator<Item = &'a String>) -> Self {
        self.samples.extend(names.into_iter().cloned());
        self
    }
    fn reagents<'a>(mut self, names: impl IntoIterator<Item = &'a String>) -> Self {
        self.reagents.extend(names.into_iter().cloned());
        self
    }
    fn products<'a>(mut self, names: impl IntoIterator<Item = &'a String>) -> Self {
        self.products.extend(names.into_iter().cloned());
        self
    }
    fn emptied<'a>(mut self, names: impl IntoIterator<Item = &'a String>) -> Self {
        self.emptied.extend(names.into_iter().cloned());
        self
    }
}

use OperationKind::{Blank, Handling, Making, Moving, Setup, Working};

const READ: OperationKind = OperationKind::Reading { portion: false };
const PORTION: OperationKind = OperationKind::Reading { portion: true };

fn f(kind: OperationKind) -> OperationFacts {
    OperationFacts::new(kind)
}

/// The facts of one operation.
pub fn operation_facts(op: &P) -> OperationFacts {
    match op {
        // --- sulfuric acid and ammonia (the study screens' apparatus) ------
        P::BurnInBellJar {
            sulfur_stock,
            nitre_stock,
            water_stock,
            jar,
            spoon,
            dish,
            ..
        } => f(Making)
            .samples([sulfur_stock])
            .reagents([nitre_stock, water_stock])
            .products([jar, dish, spoon]),
        P::TestSulfatePrecipitate {
            from,
            tube,
            barium,
            acid,
            ..
        } => f(PORTION)
            .samples([from])
            .reagents([barium, acid])
            .products([tube]),
        P::CalculateSulfateFraction { dish, titrant, .. } => {
            f(PORTION).samples([dish]).reagents([titrant])
        }
        // Runs of apparatus with their conditions: each run is its own
        // sample (they name no containers).
        P::RunLeadChamberPilot { .. } | P::TestNitrousAbsorber { .. } => f(Making),
        P::RunAmmoniaTestTower {
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            ..
        }
        | P::RecoverAmmoniaPilot {
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            ..
        }
        | P::DistillAmmonia {
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            ..
        }
        | P::RunPreheaterPilot {
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            ..
        } => f(Making)
            .samples([vessel])
            .reagents([lime_stock, steam_stock])
            .products([absorber, vessel]),
        // A works' day of production, imported by the host.
        P::RecordLeadChamberFactory { .. }
        | P::RecordLimestoneFactory { .. }
        | P::RecordAmmoniaFactory { .. } => f(Making),
        P::CalculateAmmoniaRecovery {
            absorber, titrant, ..
        }
        | P::CalculateAmmoniaAmount {
            absorber, titrant, ..
        } => f(PORTION).samples([absorber]).reagents([titrant]),
        P::DistillWithoutLime {
            vessel,
            steam_stock,
            absorber,
            gas_wash,
            ..
        } => f(Making)
            .samples([vessel])
            .reagents([steam_stock])
            .products([absorber, vessel])
            .products(gas_wash.iter()),
        P::DistillWithLime {
            vessel,
            lime_stock,
            steam_stock,
            absorber,
            gas_wash,
            ..
        } => f(Making)
            .samples([vessel])
            .reagents([lime_stock, steam_stock])
            .products([absorber, vessel])
            .products(gas_wash.iter()),
        // --- the laboratory bench ------------------------------------------
        P::Transfer {
            from,
            to,
            fraction,
            selection,
        } => {
            let all = *fraction >= 1.0 && *selection == Selection::Suspension;
            f(Moving)
                .samples([from])
                .products([to])
                .emptied(all.then_some(from))
        }
        P::WeighAdd { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::Mix { vessel }
        | P::Evaporate { vessel, .. }
        | P::EvaporateFor { vessel, .. }
        | P::Dry { vessel }
        | P::SetBath { vessel, .. }
        | P::SetHeater { vessel, .. } => f(Handling).samples([vessel]).products([vessel]),
        P::Advance { .. } => f(Setup),
        P::Filter {
            from,
            filtrate,
            paper,
        }
        | P::FilterWet {
            from,
            filtrate,
            paper,
        } => f(Handling).samples([from]).products([filtrate, paper]),
        P::WashCrystals {
            paper, wash, waste, ..
        } => f(Handling)
            .samples([paper])
            .reagents([wash])
            .products([paper, waste]),
        P::Measure { vessel, .. }
        | P::Indicate { vessel, .. }
        | P::Observe { vessel }
        | P::FlameTest { vessel } => f(READ).samples([vessel]),
        P::Calibrate { .. } => f(Setup),
        // --- metallurgy ------------------------------------------------------
        P::SampleLot { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::ReceiveLot { to } => f(Moving).products([to]),
        P::HandOverLot { from, .. } => f(Moving).samples([from]),
        P::FireCrucible {
            charge,
            pack,
            product,
            pack_residue,
            flux,
            ..
        } => f(Making)
            .samples([charge])
            .reagents(pack.iter().chain(flux.iter()))
            .products([product])
            .products(pack_residue.iter()),
        P::WeighLot { lot, .. } => f(READ).samples([lot]),
        P::FireLeadFurnace {
            charge,
            bullion,
            residue,
            dust,
            ..
        } => f(Making)
            .samples([charge])
            .products([bullion, residue, dust]),
        P::AssayLead { sample, .. } => f(PORTION).samples([sample]).emptied([sample]),
        P::Cupel {
            charge,
            dore,
            litharge,
            hearth,
            ..
        } => f(Making)
            .samples([charge])
            .products([dore, litharge, hearth]),
        P::ReduceLitharge {
            litharge,
            fuel,
            lead,
            residue,
            ..
        } => f(Making)
            .samples([litharge])
            .reagents([fuel])
            .products([lead, residue]),
        P::PattinsonStep {
            melt,
            crystals,
            enriched,
            skimmings,
            ..
        } => f(Making)
            .samples([melt])
            .products([crystals, enriched, skimmings]),
        P::CalcineTinOre {
            charge, product, ..
        } => f(Making).samples([charge]).products([product]),
        P::SmeltTin {
            charge,
            fuel,
            metal,
            slag,
            ..
        } => f(Making)
            .samples([charge])
            .reagents([fuel])
            .products([metal, slag]),
        P::SmeltTinSlag {
            slag,
            scrap,
            lime,
            fuel,
            metal,
            residue,
            ..
        } => f(Making)
            .samples([slag])
            .reagents([scrap, fuel].into_iter().chain(lime.iter()))
            .products([metal, residue]),
        P::RefineTin {
            crude,
            refined,
            dross,
            ..
        } => f(Making).samples([crude]).products([refined, dross]),
        P::CastBronze {
            copper,
            tin,
            bronze,
            skimmings,
            ..
        } => f(Making)
            .samples([copper, tin])
            .products([bronze, skimmings]),
        P::DipTinplate {
            plate,
            pickle,
            tin,
            tinplate,
            liquor,
            ..
        } => f(Making)
            .samples([plate])
            .reagents([pickle, tin])
            .products([tinplate, liquor]),
        P::AssayTin { sample, .. } => f(PORTION).samples([sample]).emptied([sample]),
        P::RoastCinnabar {
            charge,
            quicksilver,
            soot,
            residue,
            ..
        } => f(Making)
            .samples([charge])
            .products([quicksilver, soot, residue]),
        P::AssayMercury { sample, .. } => f(PORTION).samples([sample]).emptied([sample]),
        P::GrindEthiops {
            mercury,
            sulfur,
            ethiops,
        } => f(Making)
            .samples([mercury])
            .reagents([sulfur])
            .products([ethiops]),
        P::SublimeVermilion {
            ethiops,
            vermilion,
            quicksilver,
            residue,
            ..
        } => f(Making)
            .samples([ethiops])
            .products([vermilion, quicksilver, residue]),
        P::PatioHeap {
            ore,
            salt,
            vitriol,
            mercury,
            amalgam,
            quicksilver,
            tailings,
            ..
        } => f(Making)
            .samples([ore])
            .reagents([salt, vitriol, mercury])
            .products([amalgam, quicksilver, tailings]),
        P::DistilAmalgam {
            amalgam,
            quicksilver,
            silver,
            ..
        } => f(Making).samples([amalgam]).products([quicksilver, silver]),
        P::RoastZincOre {
            charge, product, ..
        } => f(Making).samples([charge]).products([product]),
        P::DistilZinc {
            charge,
            fuel,
            spelter,
            blue_powder,
            residue,
            ..
        } => f(Making)
            .samples([charge])
            .reagents([fuel])
            .products([spelter, blue_powder, residue]),
        P::AssayZinc { sample, .. } => f(PORTION).samples([sample]).emptied([sample]),
        P::ParkesDesilver {
            bullion,
            zinc,
            crust,
            lead,
        } => f(Making)
            .samples([bullion])
            .reagents([zinc])
            .products([crust, lead]),
        P::DistilZincCrust {
            crust,
            zinc,
            blue_powder,
            bullion,
            dross,
        } => f(Making)
            .samples([crust])
            .products([zinc, blue_powder, bullion, dross]),
        P::DezincLead {
            lead,
            refined,
            skimmings,
        } => f(Making).samples([lead]).products([refined, skimmings]),
        P::FireCopperRoast {
            charge, calcine, ..
        } => f(Making).samples([charge]).products([calcine]),
        P::FireCopperMatteFurnace {
            calcine,
            fluxes,
            matte,
            slag,
            ..
        } => f(Making)
            .samples([calcine])
            .reagents(fluxes.iter())
            .products([matte, slag]),
        P::BlowCopperConverter {
            matte,
            fluxes,
            blister,
            slag,
        } => f(Making)
            .samples([matte])
            .reagents(fluxes.iter())
            .products([blister, slag]),
        P::WashGlassware { vessels, water, .. } => {
            f(Setup).reagents([water]).emptied(vessels.iter())
        }
        P::CarbonizeInRetort {
            charge,
            coke,
            tar,
            liquor,
            gas,
            ..
        } => f(Making)
            .samples([charge])
            .products([coke, tar, liquor, gas]),
        P::DigestInAcid {
            sample,
            acid,
            beaker,
            ..
        } => f(Handling)
            .samples([sample])
            .reagents([acid])
            .products([beaker]),
        P::IgnitePrecipitate {
            paper, crucible, ..
        } => f(Handling).samples([paper]).products([crucible]),
        P::CalculateNuclearNet { .. }
        | P::FitNuclearHalfLife { .. }
        | P::CalculateIronFraction { .. }
        | P::CalculateLeadFraction { .. }
        | P::CalculateSilverFraction { .. }
        | P::CalculateZincFraction { .. }
        | P::CalculateTinFraction { .. }
        | P::CalculateMercuryFraction { .. }
        | P::CalculateElectrodeMassChange { .. }
        | P::CalculateCurrentEfficiency { .. }
        | P::CalculatePhosphorusFraction { .. }
        | P::CalculateStillStages { .. } => f(Working),
        // --- glass and lime ------------------------------------------------
        P::AddToBatch { from, batch, .. } => f(Moving).samples([from]).products([batch]),
        P::MeltBatch { batch, melt, .. } => f(Making).samples([batch]).products([melt]),
        P::FormGlass { melt, piece, .. } => f(Making).samples([melt]).products([piece]),
        P::AnnealGlass { piece, .. } => f(Making).samples([piece]).products([piece]),
        P::ObserveGlass { lot } | P::ObserveLime { lot } | P::ObservePorcelain { lot } => {
            f(READ).samples([lot])
        }
        P::AddToBody { from, body, .. } => f(Moving).samples([from]).products([body]),
        P::AddToGlaze { from, glaze, .. } => f(Moving).samples([from]).products([glaze]),
        P::FireBody { body, piece, .. } => f(Making).samples([body]).products([piece]),
        P::GlazePiece { piece, glaze, .. } => f(Making)
            .samples([piece])
            .reagents([glaze])
            .products([piece]),
        P::TestAbsorption { lot } => f(READ).samples([lot]),
        P::CalcineLot {
            charge, product, ..
        } => f(Making).samples([charge]).products([product]),
        P::SlakeLime {
            lime,
            water,
            product,
            ..
        } => f(Making)
            .samples([lime])
            .reagents([water])
            .products([product]),
        P::AddToMortar { from, mortar, .. } => f(Moving).samples([from]).products([mortar]),
        P::MouldSpecimens {
            mortar,
            count,
            prefix,
            ..
        } => {
            let mut facts = f(Making).samples([mortar]);
            facts
                .products
                .extend((1..=*count).map(|i| format!("{prefix}-{i}")));
            facts
        }
        P::CureSpecimens { specimens, .. } => f(Making)
            .samples(specimens.iter())
            .products(specimens.iter()),
        P::TestStrength { specimen, .. } => f(PORTION).samples([specimen]),
        // --- acids and fertilizer ------------------------------------------
        P::GenerateHclGas {
            salt,
            acid,
            residue,
            off_gas,
            ..
        } => f(Making)
            .samples([salt])
            .reagents([acid])
            .products([off_gas, residue]),
        P::AbsorbHclGas {
            gas,
            absorbent,
            recovered_acid,
            residual_gas,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([absorbent])
            .products([recovered_acid, residual_gas]),
        P::MixSuperphosphate {
            phosphate,
            acid,
            product,
            ..
        } => f(Making)
            .samples([phosphate])
            .reagents([acid])
            .products([product]),
        P::CureSuperphosphate { lot, .. } => f(Making).samples([lot]).products([lot]),
        P::CombineAmmoniaFeeds { from, into, .. } => f(Moving).samples([from]).products([into]),
        P::CrystallizeAmmoniumSulfate {
            liquor,
            acid,
            crystals,
            mother_liquor,
            ..
        } => f(Making)
            .samples([liquor])
            .reagents([acid])
            .products([crystals, mother_liquor]),
        P::ExtractPhosphorus {
            sample, extract, ..
        } => f(Handling).samples([sample]).products([extract]),
        P::PrecipitatePhosphorus {
            extract,
            precipitate,
            ..
        } => f(Handling).samples([extract]).products([precipitate]),
        P::IgnitePyrophosphate {
            precipitate,
            ignited,
            ..
        } => f(Handling).samples([precipitate]).products([ignited]),
        P::TitrateFertilizerAcid { lot, .. }
        | P::AssayAmmonia { lot, .. }
        | P::TitrateLot { lot, .. }
        | P::TitrateCatholyte { lot, .. }
        | P::AssayAvailableChlorine { lot, .. }
        | P::AssayRefiningBath { lot, .. }
        | P::AssayRefiningSolid { lot, .. }
        | P::AssayAccumulatorAcid { lot, .. }
        | P::AssayManganeseOre { lot, .. }
        | P::AssayNickelSample { lot, .. }
        | P::AssayBromideSalt { lot, .. }
        | P::AssaySmelterBath { lot, .. }
        | P::AssayBayerSolid { lot, .. }
        | P::AssayBayerLiquor { lot, .. }
        | P::AssayAnodeCarbon { lot, .. }
        | P::AssayFluorideSolid { lot, .. }
        | P::AssayHydrofluoricAcid { lot, .. }
        | P::AssayWetCopperLiquor { lot, .. }
        | P::AssayWetCopperSolid { lot, .. }
        | P::AssayCopperSample { lot, .. } => f(PORTION).samples([lot]),
        P::ObserveFertilizer { lot } | P::ObserveSoap { lot } => f(READ).samples([lot]),
        // RES3b: part of the water of a lot is used up by the analysis.
        P::AnalyzeWater { lot, .. } => f(PORTION).samples([lot]),
        // --- soap ------------------------------------------------------------
        P::AddToSoapPot { from, pot, .. } => f(Moving).samples([from]).products([pot]),
        P::CausticizeLye { pot, lye, mud, .. } => f(Making).samples([pot]).products([lye, mud]),
        P::SaponifyKettle { kettle, .. } => f(Making).samples([kettle]).products([kettle]),
        P::SaltOutSoap { kettle, salt, .. } => f(Making)
            .samples([kettle])
            .reagents([salt])
            .products([kettle]),
        P::TakeOutSoap {
            kettle,
            soap,
            spent_lye,
        } => f(Moving).samples([kettle]).products([soap, spent_lye]),
        // Clark's test: the water in the bottle is read as soap goes in.
        P::DoseSoapSolution {
            bottle, solution, ..
        } => f(READ).samples([bottle]).reagents([solution]),
        // --- electrochemistry ------------------------------------------------
        P::PrepareElectroSolution {
            solvent,
            salt,
            into,
            ..
        }
        | P::PrepareSaltBrine {
            solvent,
            salt,
            into,
            ..
        } => f(Making)
            .samples([salt])
            .reagents([solvent])
            .products([into]),
        P::AssembleDaniellCell {
            id,
            zinc_stock,
            copper_stock,
            anolyte_stock,
            catholyte_stock,
            ..
        } => f(Making)
            .samples([zinc_stock, copper_stock, anolyte_stock, catholyte_stock])
            .products([id]),
        P::AssembleElectrolysisCell {
            id,
            anode_stock,
            cathode_stock,
            bath_stock,
            ..
        } => f(Making)
            .samples([bath_stock])
            .reagents([anode_stock, cathode_stock])
            .products([id]),
        P::MeasureOpenCircuitVoltage { strings, .. } => f(READ).samples(strings.iter().flatten()),
        // A run of a battery or a cell: it changes the cells and makes their
        // products.
        P::DischargeDaniellBattery { strings, .. } => f(Making)
            .samples(strings.iter().flatten())
            .products(strings.iter().flatten()),
        P::ElectrolyzeWithBattery {
            cell,
            strings,
            h2_collector,
            o2_collector,
            ..
        } => f(Making)
            .samples([cell])
            .samples(strings.iter().flatten())
            .products([cell])
            .products(strings.iter().flatten())
            .products(h2_collector.iter().chain(o2_collector.iter())),
        P::ElectrolyzeWithPowerSupply {
            cell,
            h2_collector,
            o2_collector,
            ..
        } => f(Making)
            .samples([cell])
            .products([cell])
            .products(h2_collector.iter().chain(o2_collector.iter())),
        P::WeighElectroElectrode { cell, .. } => f(READ).samples([cell]),
        P::MeasureElectroGasVolume { gas_lot, .. } => f(READ).samples([gas_lot]),
        P::DisassembleElectroCell {
            cell,
            anode_out,
            cathode_out,
            anolyte_out,
            catholyte_out,
        } => f(Moving)
            .samples([cell])
            .products([anode_out, cathode_out, anolyte_out])
            .products(catholyte_out.iter())
            .emptied([cell]),
        P::ObserveElectro { target } | P::ObserveDye { target } => f(READ).samples([target]),
        // --- the organic bench ----------------------------------------------
        P::PourOrganic { from, to, .. } | P::PourRubber { from, to, .. } => {
            f(Moving).samples([from]).products([to])
        }
        P::DistillCoalTar {
            source,
            receivers,
            residue,
            ..
        } => f(Making)
            .samples([source])
            .products(receivers.iter())
            .products([residue]),
        P::DistillSpirit {
            charge,
            receivers,
            residue,
            ..
        } => f(Making)
            .samples([charge])
            .products(receivers.iter())
            .products([residue]),
        P::SampleAtTotalReflux { charge, sample, .. } => {
            f(Making).samples([charge]).products([sample, charge])
        }
        P::MeasureSpiritStrength { lot } | P::ObserveOrganic { lot } => f(READ).samples([lot]),
        // --- dyeing ------------------------------------------------------------
        P::CutCloth { fibre, to, .. } => {
            let mut facts = f(Moving).products([to]);
            facts.samples.push(cloth_stock(*fibre));
            facts
        }
        P::OilCloth { cloth, spent }
        | P::MordantCloth { cloth, spent, .. }
        | P::DyeCloth { cloth, spent, .. }
        | P::SoapCloth { cloth, spent } => f(Making).samples([cloth]).products([cloth, spent]),
        P::TestLightFastness { cloth, piece, .. }
        | P::TestWashingFastness { cloth, piece, .. }
        | P::TestRubbingFastness { cloth, piece, .. } => {
            f(PORTION).samples([cloth]).products([piece])
        }
        // --- the salt cell ---------------------------------------------------
        P::AssembleDiaphragmCell {
            cell,
            anode,
            cathode,
            catholyte,
            anolyte,
            box_salt,
            ..
        } => f(Making)
            .samples([catholyte, anolyte])
            .reagents([anode, cathode, box_salt])
            .products([cell]),
        P::RunDiaphragmCell {
            cell,
            anode_gas,
            cathode_gas,
            ..
        } => f(Making)
            .samples([cell])
            .products([cell, anode_gas])
            .products(cathode_gas.iter()),
        // --- the copper refining cell ----------------------------------------
        P::PrepareRefiningBath { parts, into } => f(Making)
            .samples(parts.iter().map(|(id, _)| id))
            .products([into]),
        P::AssembleRefiningCell {
            cell,
            anode,
            cathode,
            bath,
            ..
        } => f(Making)
            .samples([bath])
            .reagents([anode, cathode])
            .products([cell]),
        P::RunRefiningCell { cell, .. } => f(Making).samples([cell]).products([cell]),
        // --- the lead-acid cell ----------------------------------------------
        P::PrepareAccumulatorAcid { parts, into } => f(Making)
            .samples(parts.iter().map(|(id, _)| id))
            .products([into]),
        P::PastePlate {
            grid,
            litharge,
            into,
            ..
        } => f(Making)
            .samples([grid])
            .reagents([litharge])
            .products([into]),
        P::AssembleAccumulator {
            cell,
            negative,
            positive,
            acid,
            ..
        } => f(Making)
            .samples([acid])
            .reagents([negative, positive])
            .products([cell]),
        P::RunAccumulator { cell, .. } => f(Making).samples([cell]).products([cell]),
        P::ReadAccumulatorHydrometer { target } => f(READ).samples([target]),
        // --- the dry cell ----------------------------------------------------
        P::PrepareDryCellElectrolyte { parts, into } => f(Making)
            .samples(parts.iter().map(|(id, _)| id))
            .products([into]),
        P::AssembleDryCell {
            cell,
            zinc,
            ore,
            carbon,
            electrolyte,
        } => f(Making)
            .samples([&ore.0])
            .reagents([&zinc.0, &carbon.0, &electrolyte.0])
            .products([cell]),
        P::RunDryCell { cell, .. } => f(Making).samples([cell]).products([cell]),
        // --- nickel ----------------------------------------------------------
        P::RoastNickelOre { lot, into, .. } | P::DeadRoastNickelMatte { lot, into, .. } => {
            f(Making).samples([lot]).products([into])
        }
        P::SmeltNickelMatte {
            calcine,
            fluxes,
            matte_out,
            slag_out,
            ..
        } => f(Making)
            .samples([&calcine.0])
            .reagents(fluxes.iter().map(|(id, _)| id))
            .products([matte_out, slag_out]),
        P::RefineNickelMatte {
            matte,
            fluxes,
            into,
            slag_out,
        } => f(Making)
            .samples([&matte.0])
            .reagents(fluxes.iter().map(|(id, _)| id))
            .products([into, slag_out]),
        P::ReduceNickelOxide {
            oxide,
            charcoal,
            into,
            ..
        } => f(Making)
            .samples([&oxide.0])
            .reagents([&charcoal.0])
            .products([into]),
        P::DissolveNickelOxide {
            oxide,
            acid,
            into,
            residue_out,
        } => f(Making)
            .samples([&oxide.0])
            .reagents([&acid.0])
            .products([into, residue_out]),
        P::PrecipitateNickelHydroxide {
            liquor,
            soda,
            into,
            filtrate_out,
        } => f(Making)
            .samples([&liquor.0])
            .reagents([&soda.0])
            .products([into, filtrate_out]),
        P::AssembleNickelIronCell {
            cell,
            hydroxide,
            conductor,
            iron,
            electrolyte,
        } => f(Making)
            .samples([&hydroxide.0])
            .reagents([&conductor.0, &iron.0, &electrolyte.0])
            .products([cell]),
        P::RunNickelIronCell { cell, .. } => f(Making).samples([cell]).products([cell]),
        // --- the aluminium cell ----------------------------------------------
        P::PrepareSmelterBath { parts, into } => f(Making)
            .samples(parts.iter().map(|(id, _)| id))
            .products([into]),
        P::AssembleSmelter {
            cell, bath, anode, ..
        } => f(Making).samples([bath]).reagents([anode]).products([cell]),
        P::HeatSmelter { cell, .. } | P::RunSmelter { cell, .. } => {
            f(Making).samples([cell]).products([cell])
        }
        P::FeedSmelter { cell, lot, .. } => {
            f(Making).samples([cell]).reagents([lot]).products([cell])
        }
        P::TapSmelterMetal { cell, into } => f(Making).samples([cell]).products([into]),
        P::SampleSmelterBath { cell, into, .. } => f(PORTION).samples([cell]).products([into]),
        // --- the Bayer process ------------------------------------------------
        P::PrepareBayerLiquor {
            caustic,
            water,
            into,
            ..
        } => f(Making).samples([caustic, water]).products([into]),
        P::DigestBauxite {
            ore,
            liquor,
            liquor_into,
            residue_into,
            ..
        } => f(Making)
            .samples([ore])
            .reagents([liquor])
            .products([liquor_into, residue_into]),
        P::WashRedMud {
            liquor,
            residue,
            liquor_into,
            mud_into,
            ..
        } => f(Making)
            .samples([liquor, residue])
            .products([liquor_into, mud_into])
            .emptied([liquor, residue]),
        P::PrecipitateHydrate {
            liquor,
            seed,
            liquor_into,
            hydrate_into,
            ..
        } => f(Making)
            .samples([liquor])
            .reagents(seed.iter().map(|(id, _)| id))
            .products([liquor_into, hydrate_into]),
        P::CalcineHydrate { lot, into, .. } => f(Making).samples([lot]).products([into]),
        // --- anodes and fluorides ---------------------------------------------
        P::CalcineCoke { lot, into, .. } => f(Making).samples([lot]).products([into]),
        P::MixAnodePaste {
            filler,
            pitch,
            into,
            ..
        } => f(Making).samples([filler, pitch]).products([into]),
        P::BakeAnode { lot, into, .. } => f(Making).samples([lot]).products([into]).emptied([lot]),
        P::MakeHydrofluoricAcid {
            spar,
            acid,
            water,
            acid_into,
            residue_into,
            ..
        } => f(Making)
            .samples([spar])
            .reagents([acid, water])
            .products([acid_into, residue_into]),
        P::PrecipitateCryolite {
            acid,
            alumina,
            soda,
            cryolite_into,
            liquor_into,
            ..
        } => f(Making)
            .samples([acid, alumina])
            .reagents([soda])
            .products([cryolite_into, liquor_into]),
        P::FluorinateAlumina {
            spar,
            acid,
            alumina,
            solid_into,
            residue_into,
            ..
        } => f(Making)
            .samples([spar, alumina])
            .reagents([acid])
            .products([solid_into, residue_into]),
        // --- the radiation bench ----------------------------------------------
        P::InstallNuclearDetector { .. } | P::WaitNuclear { .. } => f(Setup),
        P::ReceiveNuclearSample { into, .. } => f(Moving).products([into]),
        P::SeparateNuclearSample {
            sample,
            precipitate,
            liquid,
            ..
        } => f(Making)
            .samples([sample])
            .products([precipitate, liquid])
            .emptied([sample]),
        P::ReceiveNuclearLot { into, .. } => f(Moving).products([into]),
        P::RunOreStep {
            from,
            liquid,
            solid,
            gas,
            ..
        } => f(Making)
            .samples([from])
            .products([liquid, solid, gas])
            .emptied([from]),
        P::MeasureNuclearBackground { .. } => f(Blank),
        P::MeasureNuclearSample { sample, .. } => f(READ).samples([sample]),
        // --- the photographic bench -------------------------------------------
        P::MixPhotoSolutions { parts, into } => f(Making)
            .samples(parts.iter().map(|(id, _)| id))
            .products([into]),
        P::DissolveSilverInAcid {
            silver, acid, into, ..
        } => f(Making)
            .samples([acid])
            .reagents([silver])
            .products([into]),
        P::CoatPhotoSheet {
            sheet,
            salt,
            silver,
            ..
        } => f(Making)
            .samples([salt])
            .reagents([silver])
            .products([sheet]),
        P::ExposePhotoSheet { sheet, .. } => f(Making).samples([sheet]).products([sheet]),
        P::ImmersePhotoSheet { sheet, bath, .. } => f(Making)
            .samples([sheet])
            .reagents([bath])
            .products([sheet]),
        P::ReadPhotoDensity { sheet, .. } | P::WeighPhotoSheet { sheet } => {
            f(READ).samples([sheet])
        }
        P::MakeSilverMirror { plate, liquid, .. } => f(Making).samples([liquid]).products([plate]),
        P::ReadMirror { plate } => f(READ).samples([plate]),
        P::RecoverSilverWithIron { bath, iron, .. } => {
            f(Making).samples([bath]).reagents([iron]).products([bath])
        }
        // --- the dry-plate bench ------------------------------------------------
        P::StripBromine {
            bittern,
            chlorine,
            water,
            iron,
            into,
            ..
        } => f(Making)
            .samples([bittern])
            .reagents([chlorine, water, iron])
            .products([&format!("{into}-liquor"), &format!("{into}-spent")]),
        P::MakePotassiumBromide {
            liquor,
            potash,
            into,
        } => f(Making)
            .samples([liquor])
            .reagents([potash])
            .products([&format!("{into}-salt"), &format!("{into}-residue")]),
        P::MakeEmulsion {
            gelatin,
            bromide,
            silver,
            water,
            into,
            ..
        } => f(Making)
            .samples([bromide])
            .reagents([silver, gelatin, water])
            .products([into]),
        P::RipenEmulsion { emulsion, .. } => f(Making).samples([emulsion]).products([emulsion]),
        P::WashEmulsion {
            emulsion,
            water,
            into,
            ..
        } => f(Making)
            .samples([emulsion])
            .reagents([water])
            .products([emulsion, into]),
        P::CoatDryPlate {
            plate, emulsion, ..
        } => f(Making).samples([emulsion]).products([plate]),
        // --- the provisions bench ------------------------------------------------
        P::Provision(step) => provision_facts(step),
        // --- the cuprous oxide bench ---------------------------------------------
        P::WeighCopperSample { lot } => f(READ).samples([lot]),
        P::OxidizeCopperPlate { plate, .. } => f(Making).samples([plate]).products([plate]),
        P::PolishCopperPlate { plate, into } => f(Making).samples([plate]).products([plate, into]),
        P::ReduceCopperSolution {
            vitriol,
            rochelle,
            lye,
            sugar,
            into,
            ..
        } => f(Making)
            .samples([vitriol])
            .reagents([rochelle, lye, sugar])
            .products([into]),
        P::FilterCopperPrecipitate {
            slurry,
            water,
            into,
            ..
        } => f(Making)
            .samples([slurry])
            .reagents([water])
            .products([&format!("{into}-solid"), &format!("{into}-filtrate")]),
        P::TestCopperPowder {
            sample,
            reagent,
            water,
            into,
            ..
        } => f(Making)
            .samples([sample])
            .reagents([reagent, water])
            .products([into]),
        P::ReduceCopperInHydrogen { sample, into, .. } => {
            f(Making).samples([sample]).products([into])
        }
        // --- the silicon bench --------------------------------------------------
        P::RunElectricFurnace {
            quartz,
            carbon,
            into,
            ..
        } => f(Making)
            .samples([quartz])
            .reagents([carbon])
            .products([into]),
        P::AssaySilicon {
            sample, lye, into, ..
        } => f(Making).samples([sample]).reagents([lye]).products([into]),
        P::ChlorinateSilicon {
            sample,
            reagent,
            into,
            ..
        } => f(Making)
            .samples([sample])
            .reagents([reagent])
            .products([into]),
        P::RectifyChlorosilane { feed, into, .. } => f(Making).samples([feed]).products([into]),
        P::AnalyseChlorosilane { lot, .. } => f(PORTION).samples([lot]),
        // --- the wet copper tank ---------------------------------------------
        P::ChargeWetCopperTank {
            tank,
            solids,
            liquids,
        } => f(Making)
            .samples(liquids.iter().map(|(id, _)| id))
            .reagents(solids.iter().map(|(id, _)| id))
            .products([tank]),
        P::AddToWetCopperTank { tank, stock, .. } => f(Making).reagents([stock]).products([tank]),
        P::RunWetCopperTank { tank, .. } => f(Making).samples([tank]).products([tank]),
        P::SeparateWetCopperTank {
            tank,
            liquor_into,
            solids_into,
            iron_into,
        } => f(Making)
            .samples([tank])
            .products([liquor_into, solids_into])
            .products(iron_into.iter()),
        // --- the copper fire-refining hearth ---------------------------------
        P::ChargeCopperHearth { hearth, stocks, .. } => f(Making)
            .reagents(stocks.iter().map(|(id, _)| id))
            .products([hearth]),
        P::AddToCopperHearth { hearth, stock, .. } => {
            f(Making).reagents([stock]).products([hearth])
        }
        P::BlowCopperHearth { hearth, .. } => f(Making).samples([hearth]).products([hearth]),
        P::PoleCopperHearth { hearth, stock, .. } => f(Making).reagents([stock]).products([hearth]),
        P::SkimCopperHearth { hearth, slag_into } => {
            f(Making).samples([hearth]).products([slag_into])
        }
        P::SampleCopperHearth { hearth, into, .. } => f(Moving).samples([hearth]).products([into]),
        P::CastCopperAnode { hearth, anode_into } => {
            f(Making).samples([hearth]).products([anode_into])
        }
        P::AnalyseCellGas { gas_lot } => f(PORTION).samples([gas_lot]),
        P::AbsorbChlorine {
            lime,
            gas,
            into,
            off_gas,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([lime])
            .products([into, off_gas]),
        // --- high pressure ---------------------------------------------------
        P::HpWashGas {
            gas,
            water,
            into,
            water_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([water])
            .products([into, water_into]),
        P::HpDeoxidizeGas {
            gas,
            into,
            water_into,
            ..
        } => f(Making).samples([gas]).products([into, water_into]),
        P::HpBurnHydrogen {
            hydrogen,
            air,
            into,
            water_into,
            ..
        } => f(Making)
            .samples([hydrogen])
            .reagents([air])
            .products([into, water_into]),
        P::HpMixGases {
            first,
            second,
            into,
            ..
        } => f(Moving).samples([first, second]).products([into]),
        P::HpDryGas {
            gas,
            stock,
            into,
            spent_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([stock])
            .products([into, spent_into]),
        P::HpCompressGas {
            gas,
            into,
            water_into,
            ..
        } => f(Making).samples([gas]).products([into, water_into]),
        P::HpRunSynthesisTube {
            gas,
            catalyst,
            liquid_into,
            off_gas_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([catalyst])
            .products([off_gas_into, liquid_into]),
        P::HpTitrateAmmonia { gas, .. }
        | P::HpMeasureGasWater { gas, .. }
        | P::HpAnalyseGas { gas } => f(PORTION).samples([gas]),
        P::HpWeighLot { lot } => f(READ).samples([lot]),
        P::HpObserve { target } => f(READ).samples([target]),
        // --- coal gas ----------------------------------------------------------
        P::CoalRunGenerator {
            coke,
            water,
            into,
            water_into,
            ash_into,
            ..
        } => f(Making)
            .samples([coke])
            .reagents([water])
            .products([into, water_into, ash_into]),
        P::CoalShiftGas {
            gas,
            water,
            into,
            water_into,
            ..
        }
        | P::CoalScrubGas {
            gas,
            water,
            into,
            water_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([water])
            .products([into, water_into]),
        P::CoalCopperWash {
            gas,
            liquor,
            into,
            spent_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([liquor])
            .products([into, spent_into]),
        P::CoalRegenerateLiquor {
            liquor,
            gas_into,
            liquor_into,
            ..
        } => f(Making)
            .samples([liquor])
            .products([gas_into, liquor_into]),
        P::CoalAnalyseGas { gas } | P::CoalMeasureCarbonMonoxide { gas, .. } => {
            f(PORTION).samples([gas])
        }
        // --- air separation and coke-oven gas (HP1f-2.2) ----------------------
        P::AirLiquefy {
            liquid_into,
            gas_into,
            carbonate_into,
            ..
        } => f(Making).products([liquid_into, gas_into, carbonate_into]),
        P::AirBoilOff {
            liquid,
            vapour_into,
            liquid_into,
            ..
        } => f(Making)
            .samples([liquid])
            .products([vapour_into, liquid_into]),
        P::AirRunPlant {
            nitrogen_into,
            oxygen_into,
            waste_into,
            carbonate_into,
            ..
        } => f(Making).products([nitrogen_into, oxygen_into, waste_into, carbonate_into]),
        P::CokeWaterWash {
            gas,
            water,
            into,
            water_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([water])
            .products([into, water_into]),
        P::CokeAmmoniaWash {
            gas,
            liquor,
            into,
            spent_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([liquor])
            .products([into, spent_into]),
        P::CokeSeparate {
            gas,
            liquid_nitrogen,
            hydrogen_into,
            ethylene_into,
            methane_into,
            tail_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([liquid_nitrogen])
            .products([hydrogen_into, ethylene_into, methane_into, tail_into]),
        // --- rubber ------------------------------------------------------------
        P::WeighRubber { lot }
        | P::SwellRubber { lot }
        | P::StretchRubber { lot }
        | P::ObserveRubber { lot } => f(READ).samples([lot]),
        P::CoagulateLatex {
            latex,
            acid,
            rubber_to,
            serum_to,
            ..
        } => f(Making)
            .samples([latex])
            .reagents([acid])
            .products([rubber_to, serum_to]),
        P::MillSulphur {
            rubber,
            sulphur,
            to,
            ..
        } => f(Making)
            .samples([rubber])
            .reagents([sulphur])
            .products([to]),
        P::CureRubber { mix, .. } => f(Making).samples([mix]).products([mix]),
        P::AssayCombinedSulphur {
            lot, extract_to, ..
        } => f(PORTION).samples([lot]).products([extract_to]),
        // --- resin (POLY1c) -------------------------------------------------
        P::PourResin { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighResin { lot }
        | P::ObserveResin { lot }
        | P::TestResinSolvent { lot, .. }
        | P::TestResinHeat { lot, .. }
        | P::MeasureResinPiece { lot } => f(READ).samples([lot]),
        P::DistillWoodResin {
            wood,
            charcoal_to,
            pyroligneous_to,
            tar_to,
            gas_to,
            ..
        } => f(Making)
            .samples([wood])
            .products([charcoal_to, pyroligneous_to, tar_to, gas_to]),
        P::OxidizeMethanolResin {
            methanol,
            oxygen,
            water,
            water_kg,
            formalin_to,
            offgas_to,
            ..
        } => {
            let role = f(Making)
                .samples([methanol])
                .products([formalin_to, offgas_to]);
            if *water_kg > 0.0 {
                role.reagents([oxygen, water])
            } else {
                role.reagents([oxygen])
            }
        }
        P::MakeHexaResin {
            formalin,
            ammonia,
            hexa_to,
            liquor_to,
            ..
        } => f(Making)
            .samples([formalin])
            .reagents([ammonia])
            .products([hexa_to, liquor_to]),
        P::ExtractTarPhenolResin {
            oil,
            naoh,
            phenoxide_to,
            raffinate_to,
            ..
        } => f(Making)
            .samples([oil])
            .reagents([naoh])
            .products([phenoxide_to, raffinate_to]),
        P::AcidifyPhenoxideResin {
            phenoxide,
            acid,
            phenol_to,
            liquor_to,
            ..
        } => f(Making)
            .samples([phenoxide])
            .reagents([acid])
            .products([phenol_to, liquor_to]),
        P::SynthesizePhenolResin {
            benzene,
            phenol_to,
            byproduct_to,
            ..
        } => f(Making)
            .samples([benzene])
            .products([phenol_to, byproduct_to]),
        P::CondensePhenolicResin {
            phenol,
            formalin,
            resin_to,
            liquor_to,
            ..
        } => f(Making)
            .samples([phenol, formalin])
            .products([resin_to, liquor_to]),
        P::CompoundPhenolicResin {
            resin,
            filler,
            hexa,
            to,
            ..
        } => f(Making)
            .samples([resin])
            .reagents(filler.iter().chain(hexa.iter()))
            .products([to]),
        P::CurePhenolicResin { mix, offgas_to, .. } => {
            f(Making).samples([mix]).products([mix, offgas_to])
        }
        P::CoagulateMilkResin {
            milk,
            acid,
            casein_to,
            whey_to,
            ..
        } => f(Making)
            .samples([milk])
            .reagents(acid.iter())
            .products([casein_to, whey_to]),
        P::HardenCaseinResin {
            casein,
            formalin,
            plastic_to,
            bath_to,
            ..
        } => f(Making)
            .samples([casein])
            .reagents([formalin])
            .products([plastic_to, bath_to]),
        // --- regenerated cellulose (POLY1d) ---------------------------------
        P::PourCellulose { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighCellulose { lot }
        | P::ObserveCellulose { lot }
        | P::TestCelluloseIdentification { lot, .. }
        | P::MeasureCellulose { lot, .. } => f(READ).samples([lot]),
        P::MakeCs2Cellulose {
            charcoal,
            cs2_to,
            residue_to,
            ..
        } => f(Making).samples([charcoal]).products([cs2_to, residue_to]),
        P::CookPulpCellulose {
            wood,
            pulp_to,
            liquor_to,
            offgas_to,
            ..
        } => match offgas_to {
            Some(gas) => f(Making)
                .samples([wood])
                .products([pulp_to, liquor_to, gas]),
            None => f(Making).samples([wood]).products([pulp_to, liquor_to]),
        },
        P::PurifyPulpCellulose {
            pulp,
            purified_to,
            effluent_to,
            ..
        } => f(Making)
            .samples([pulp])
            .products([purified_to, effluent_to]),
        P::SteepAgeCellulose {
            pulp,
            alkali_to,
            press_to,
            ..
        } => f(Making).samples([pulp]).products([alkali_to, press_to]),
        P::XanthateCellulose {
            alkali,
            cs2,
            xanthate_to,
            ..
        } => f(Making)
            .samples([alkali])
            .reagents(cs2.iter())
            .products([xanthate_to]),
        P::DissolveRipenCellulose {
            xanthate,
            viscose_to,
            ..
        } => f(Making).samples([xanthate]).products([viscose_to]),
        P::SpinViscoseRayonCellulose {
            viscose,
            rayon_to,
            offgas_to,
            spent_bath_to,
            ..
        } => f(Making)
            .samples([viscose])
            .products([rayon_to, offgas_to, spent_bath_to]),
        P::CastCellophaneCellulose {
            viscose,
            film_to,
            offgas_to,
            spent_bath_to,
            ..
        } => f(Making)
            .samples([viscose])
            .products([film_to, offgas_to, spent_bath_to]),
        P::PrepareCuprammoniumCellulose { pulp, dope_to, .. } => {
            f(Making).samples([pulp]).products([dope_to])
        }
        P::SpinCuprammoniumCellulose {
            cuoxam,
            rayon_to,
            recovery_to,
            effluent_to,
            ..
        } => f(Making)
            .samples([cuoxam])
            .products([rayon_to, recovery_to, effluent_to]),
        // --- sugar, starch and fermentation (FERM1) -----------------------
        P::PourFerm { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighFerm { lot } | P::ObserveFerm { lot } => f(READ).samples([lot]),
        P::TestFerm { lot, test } => {
            use chemifacta_core::fermentation::view::Test;
            // The polarimeter, hydrometer, iodine drop and refractometer
            // leave the sample; the titrations and colour tests use some up.
            match test {
                Test::Polarimeter { .. }
                | Test::Gravity
                | Test::Iodine
                | Test::MethanolRefractometer => f(READ).samples([lot]),
                _ => f(PORTION).samples([lot]),
            }
        }
        P::PressJuiceFerm {
            roots,
            juice_to,
            pulp_to,
            ..
        } => f(Making).samples([roots]).products([juice_to, pulp_to]),
        P::MashMaltFerm {
            base,
            malt,
            mash_to,
            ..
        } => f(Making).samples([base, malt]).products([mash_to]),
        P::CookAcidFerm {
            source,
            mash_to,
            sludge_to,
            gas_to,
            ..
        } => f(Making)
            .samples([source])
            .products([mash_to])
            .products(sludge_to.iter())
            .products(gas_to.iter()),
        P::FermentAlcoholFerm {
            must,
            beer_to,
            gas_to,
            ..
        } => f(Making).samples([must]).products([beer_to, gas_to]),
        P::FermentAceticFerm {
            liquor,
            vinegar_to,
            gas_to,
            ..
        } => f(Making).samples([liquor]).products([vinegar_to, gas_to]),
        P::StripBeerFerm {
            beer,
            spirit_to,
            stillage_to,
            ..
        } => f(Making).samples([beer]).products([spirit_to, stillage_to]),
        // --- medicinal chemicals (FERM2) -----------------------------------
        P::PourPharma { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighPharma { lot } | P::ObservePharma { lot } => f(READ).samples([lot]),
        P::TestPharma { lot, test } => {
            use chemifacta_core::pharma::view::Test;
            // The melting point, ash and titration use up a little of the sample; the
            // hydrometer reading and the drops of reagent leave it.
            match test {
                Test::Gravity | Test::FerricChloride | Test::Litmus => f(READ).samples([lot]),
                _ => f(PORTION).samples([lot]),
            }
        }
        P::CarboxylatePharma {
            phenol,
            cake_to,
            distillate_to,
            ..
        } => f(Making)
            .samples([phenol])
            .products([cake_to, distillate_to]),
        P::AcidifyPharma {
            cake,
            crystals_to,
            liquor_to,
            ..
        } => f(Making).samples([cake]).products([crystals_to, liquor_to]),
        P::RecrystallisePharma {
            crude,
            crystals_to,
            liquor_to,
            residue_to,
            ..
        } => f(Making)
            .samples([crude])
            .products([crystals_to, liquor_to])
            .products(residue_to.iter()),
        P::DryPharma {
            wet,
            dried_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([wet])
            .products([dried_to])
            .products(vapour_to.iter()),
        P::AcetylateAnilinePharma {
            aniline,
            acetic,
            crude_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([aniline, acetic])
            .products([crude_to])
            .products(vapour_to.iter()),
        P::AcetylateSalicylicPharma {
            acid,
            anhydride,
            mix_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([acid, anhydride])
            .products([mix_to])
            .products(vapour_to.iter()),
        P::DrownPharma {
            mix,
            crystals_to,
            liquor_to,
            ..
        } => f(Making).samples([mix]).products([crystals_to, liquor_to]),
        P::EsterifyPharma {
            acid,
            methanol,
            mix_to,
            ..
        } => f(Making).samples([acid, methanol]).products([mix_to]),
        P::EtherPharma {
            alcohol,
            crude_to,
            pot_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([alcohol])
            .products([crude_to, pot_to])
            .products(vapour_to.iter()),
        P::ChloroformPharma {
            substrate,
            powder,
            crude_to,
            residue_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([substrate, powder])
            .products([crude_to, residue_to])
            .products(vapour_to.iter()),
        P::RectifyPharma {
            crude,
            main_to,
            forerun_to,
            pot_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([crude])
            .products([main_to])
            .products(forerun_to.iter())
            .products(pot_to.iter())
            .products(vapour_to.iter()),
        // --- sugar house and bicarbonate (FERM2-2) -------------------------
        P::PourFood { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighFood { lot } | P::ObserveFood { lot } => f(READ).samples([lot]),
        P::TestFood { lot, test } => {
            use chemifacta_core::food::view::Test;
            // The reagent drops and the refractometer reading leave the sample; the ash,
            // moisture, titration and ignition tests use a little up.
            match test {
                Test::Brix | Test::Polarisation | Test::Colour | Test::Alkalinity => {
                    f(READ).samples([lot])
                }
                _ => f(PORTION).samples([lot]),
            }
        }
        P::MeltFood {
            sugar, liquor_to, ..
        } => f(Making).samples([sugar]).products([liquor_to]),
        P::DefecateFood {
            juice,
            lime,
            limed_to,
            ..
        } => f(Making).samples([juice, lime]).products([limed_to]),
        P::CarbonateFood {
            limed,
            liquor_to,
            scum_to,
            gas_to,
            ..
        } => f(Making)
            .samples([limed])
            .products([liquor_to, scum_to])
            .products(gas_to.iter()),
        P::EvaporateFood {
            liquor,
            syrup_to,
            scale_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([liquor])
            .products([syrup_to])
            .products(scale_to.iter())
            .products(vapour_to.iter()),
        P::FilterCharFood {
            liquor,
            bed,
            filtrate_to,
            spent_to,
            gas_to,
            ..
        } => f(Making)
            .samples([liquor, bed])
            .products([filtrate_to, spent_to])
            .products(gas_to.iter()),
        P::SweetenOffFood {
            bed,
            bed_to,
            sweet_to,
            ..
        } => f(Making).samples([bed]).products([bed_to, sweet_to]),
        P::RevivifyFood {
            bed,
            revived_to,
            gas_to,
            ..
        } => f(Making)
            .samples([bed])
            .products([revived_to])
            .products(gas_to.iter()),
        P::CrystalliseFood {
            liquor,
            crystals_to,
            syrup_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([liquor])
            .products([crystals_to, syrup_to])
            .products(vapour_to.iter()),
        P::DryFood {
            wet,
            dried_to,
            vapour_to,
            ..
        } => f(Making)
            .samples([wet])
            .products([dried_to])
            .products(vapour_to.iter()),
        // --- nitric acid (HP1e) --------------------------------------------
        P::NitricRetort {
            nitre,
            acid,
            distillate_into,
            cake_into,
            gas_into,
            ..
        } => f(Making).samples([nitre]).reagents([acid]).products([
            distillate_into,
            cake_into,
            gas_into,
        ]),
        P::NitricOxidizeAmmonia {
            ammonia,
            gas_into,
            water_into,
            ..
        } => f(Making)
            .samples([ammonia])
            .products([gas_into, water_into]),
        P::NitricAbsorbGas {
            gas,
            absorbent,
            acid_into,
            tail_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([absorbent])
            .products([acid_into, tail_into])
            .emptied([gas]),
        P::NitricSodaBottle {
            gas,
            soda,
            water,
            liquor_into,
            gas_into,
            ..
        } => f(Making)
            .samples([gas])
            .reagents([soda, water])
            .products([liquor_into, gas_into])
            .emptied([gas]),
        P::NitricTitrate { lot, .. } => f(PORTION).samples([lot]),
        P::NitricHydrometer { lot, .. } | P::NitricWeighLot { lot } => f(READ).samples([lot]),
        P::NitricObserve { target } => f(READ).samples([target]),
        P::NitricVentGas { gas } => f(Setup).emptied([gas]),
        // The whole lot goes into the other.
        P::NitricPour { from, into } => f(Moving).samples([from]).products([into]).emptied([from]),
        // --- petroleum ---------------------------------------------------------
        // A sample from outside is an aliquot of its own.
        P::ReceivePetroleum { to } | P::ReceiveDyePaste { to } => f(Moving).products([to]),
        P::PourPetroleum { from, to, .. } => f(Moving).samples([from]).products([to]),
        P::WeighPetroleum { lot } | P::MeasureOilGravity { lot } | P::ObservePetroleum { lot } => {
            f(READ).samples([lot])
        }
        P::RetortShale {
            rock,
            water,
            oil_to,
            liquor_to,
            spent_to,
            ..
        } => f(Making)
            .samples([rock])
            .reagents([water])
            .products([oil_to, liquor_to, spent_to]),
        // What stays in the source is the oil as it was.
        P::DistillPetroleum {
            source,
            receivers,
            residue,
            ..
        } => f(Making)
            .samples([source])
            .products(receivers.iter())
            .products([residue]),
        P::WashOilAcid {
            oil,
            acid,
            sludge_to,
            ..
        } => f(Making)
            .samples([oil])
            .reagents([acid])
            .products([oil, sludge_to]),
        P::WashOilSoda {
            oil,
            soda,
            spent_to,
            ..
        } => f(Making)
            .samples([oil])
            .reagents([soda])
            .products([oil, spent_to]),
        P::PressParaffin {
            oil,
            wax_to,
            oil_to,
            ..
        } => f(Making)
            .samples([oil])
            .products([wax_to, oil_to])
            .emptied([oil]),
        // The tried sample burns away.
        P::FireTestOil { oil } => f(PORTION).samples([oil]),
        P::ModelConfiguration => f(Setup),
        P::Blank { .. } => f(Blank),
    }
}

/// The cloth shelf a piece is cut from.
fn cloth_stock(fibre: chemifacta_core::dyeing::Fibre) -> String {
    match fibre {
        chemifacta_core::dyeing::Fibre::Wool => "dye-wool-stock",
        chemifacta_core::dyeing::Fibre::Cotton => "dye-cotton-stock",
    }
    .to_owned()
}

/// FERM3: a step keeps its charge in place and draws what leaves it into `into`.
fn provision_facts(step: &chemifacta_lab::provisions::ProvisionStep) -> OperationFacts {
    use chemifacta_lab::provisions::ProvisionStep as S;
    match step {
        S::Wash {
            stock, water, into, ..
        } => f(Making)
            .samples([stock])
            .reagents([water])
            .products([stock, into]),
        S::Lime {
            stock,
            lime,
            water,
            into,
            ..
        } => f(Making)
            .samples([stock])
            .reagents([lime, water])
            .products([stock, into]),
        S::Delime {
            stock,
            acid,
            water,
            into,
            ..
        } => f(Making)
            .samples([stock])
            .reagents([acid, water])
            .products([stock, into]),
        S::Demineralise {
            bone,
            acid,
            water,
            into,
            ..
        } => f(Making)
            .samples([bone])
            .reagents([acid, water])
            .products([bone, into]),
        S::PrecipitatePhosphate {
            leach, lime, into, ..
        } => f(Making)
            .samples([leach])
            .reagents([lime])
            .products([leach, into]),
        S::Boil {
            stock, water, into, ..
        } => f(Making)
            .samples([stock])
            .reagents([water])
            .products([stock, into]),
        S::Blend { first, second } => f(Making)
            .samples([first, second])
            .products([first])
            .emptied([second]),
        S::Clarify {
            liquor,
            acid,
            acid_kg,
            into,
        } => {
            let facts = f(Making).samples([liquor]).products([liquor, into]);
            if *acid_kg > 0.0 {
                facts.reagents([acid])
            } else {
                facts
            }
        }
        S::Evaporate { liquor, .. } => f(Making).samples([liquor]).products([liquor]),
        S::DryGelatin { jelly, .. } => f(Making).samples([jelly]).products([jelly]),
        S::PackPhotographic { sheets, into } => f(Making)
            .samples([sheets])
            .products([into])
            .emptied([sheets]),
        S::Rasp {
            tuber, water, into, ..
        } => f(Making)
            .samples([tuber])
            .reagents([water])
            .products([&format!("{into}-milk"), &format!("{into}-pulp")]),
        S::Settle {
            milk,
            water,
            water_kg,
            into,
            ..
        } => {
            let facts = f(Making).samples([milk]).products([milk, into]);
            if *water_kg > 0.0 {
                facts.reagents([water])
            } else {
                facts
            }
        }
        S::DryStarch { cake, .. } => f(Making).samples([cake]).products([cake]),
        S::Cure {
            food,
            salt,
            salt_kg,
            liquid,
            liquid_kg,
            into,
            ..
        } => {
            let mut facts = f(Making)
                .samples([food])
                .products([into, &format!("{into}-liquor")]);
            if *salt_kg > 0.0 {
                facts = facts.reagents([salt]);
            }
            if *liquid_kg > 0.0 {
                facts = facts.reagents([liquid]);
            }
            facts
        }
        S::Examine { lot, .. } => f(READ).samples([lot]),
    }
}
