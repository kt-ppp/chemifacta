//! PET1b: looking for oil and working it (docs/process/PET1b.md), for the
//! petroleum panel. Every function returns numbers and codes only; the screen
//! builds the sentences from its catalog. No view carries a structure, the
//! remaining stock of a reservoir or bed, or a result not yet reported
//! (`Region::petroleum_known`). Refusals are `{"ok": false, "error":
//! {"kind": "petroleum", "code": …}}` with the codes of
//! `PetroleumRefusal::code` plus `funds` (with `required` silver),
//! `factory_site`, `amount` and `bench` (PET1c, with the bench's `reason`).
use super::*;
use crate::{petroleum_lab_session::PetroleumLabSession, planet_view::Refusal};
use chemifacta_core::metallurgy::lot::{Component, Lot, species_molar_mass_formula};
use chemifacta_core::petroleum_refining::{OilOrigin, PetroleumSample, RockGround, RockSample};
use chemifacta_economy::regional::{
    BedPit, DrillQuote, MineSettings, OilWell, PitQuote, RegionalError, RegionalIndustry, Rig,
    WellQuote,
};
use chemifacta_planet::{PlanetError, RegionNumber};
use chemifacta_world::{
    BedKind, CrudeAssay, CrudeFamily, Finding, KnownHole, KnownHoleState, KnownMap, KnownNote,
    PetroleumData, PetroleumKnown, Position, Reading, Region, SeepAssay,
};

enum Refused {
    Code(Value),
    Other(Refusal),
}
impl From<String> for Refused {
    fn from(message: String) -> Self {
        Refused::Other(Refusal::from(message))
    }
}
impl From<Refusal> for Refused {
    fn from(refusal: Refusal) -> Self {
        Refused::Other(refusal)
    }
}
fn code(code: &str) -> Refused {
    Refused::Code(json!({"code": code}))
}
fn refused(error: PlanetError) -> Refused {
    use chemifacta_economy::EconomyError;
    match error {
        PlanetError::Regional(RegionalError::Petroleum(r)) => code(r.code()),
        PlanetError::Regional(RegionalError::Economy(EconomyError::InsufficientFunds {
            required,
            ..
        }))
        | PlanetError::InsufficientFunds { required, .. } => {
            Refused::Code(json!({"code": "funds", "required": required}))
        }
        PlanetError::Stage { .. } => code("factory_site"),
        other => Refused::Other(crate::planet_view::refusal(other)),
    }
}
fn reply(result: Result<Value, Refused>) -> VarDictionary {
    match result {
        Ok(v) => dictionary(v),
        Err(Refused::Code(mut code)) => {
            code["kind"] = json!("petroleum");
            dictionary(json!({"ok": false, "error": code}))
        }
        Err(Refused::Other(refusal)) => planet_response(Err(refusal)),
    }
}

/// What goes to the petroleum bench from a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleSource {
    /// The tank filled by a well.
    Crude,
    /// The rock piled by a pit.
    Rock,
    /// The warehouse of a lead-chamber factory.
    Acid,
}

impl SampleSource {
    fn parse(code: &str) -> Option<Self> {
        match code {
            "crude" => Some(Self::Crude),
            "rock" => Some(Self::Rock),
            "acid" => Some(Self::Acid),
            _ => None,
        }
    }
}

/// The H2SO4 and water of a chamber acid lot.
fn acid_sample(lot: &Lot) -> chemifacta_planet::Result<PetroleumSample> {
    let invalid = || PlanetError::Invalid("petroleum bench sample: acid lot".into());
    let table = chemifacta_core::element::ElementTable::builtin().map_err(|_| invalid())?;
    let (mut h2so4_kg, mut water_kg) = (0.0, 0.0);
    for component in &lot.components {
        let Component::Chemical { formula, mol, .. } = component else {
            return Err(invalid());
        };
        let molar = species_molar_mass_formula(formula, &table).map_err(|_| invalid())?;
        match formula.as_str() {
            "H2SO4" => h2so4_kg += mol * molar,
            "H2O" => water_kg += mol * molar,
            _ => return Err(invalid()),
        }
    }
    Ok(PetroleumSample::Acid { h2so4_kg, water_kg })
}

/// PET1c: give out `grams` of the crude in the tank filled by well `id`, of
/// the rock piled by pit `id`, or of the acid in the warehouse of the
/// lead-chamber factory `id`, as a sample for the petroleum bench. The bench
/// gets the crude's make-up, or the rock with what a retort can win from its
/// bed; neither is shown to the player.
/// The grams a tank, pile or acid warehouse holds (`None`: no such stock,
/// which the draw then refuses).
fn held_grams(industry: &RegionalIndustry, source: SampleSource, id: u64) -> Option<u64> {
    let works = industry.petroleum_works();
    match source {
        SampleSource::Crude => works.tanks().get(&id).map(|t| t.grams),
        SampleSource::Rock => works.piles().get(&id).map(|p| p.grams),
        SampleSource::Acid => industry
            .warehouse()
            .get(&id)
            .and_then(|stock| stock.total().ok())
            .and_then(|total| u64::try_from(total.0 / 1_000_000).ok()),
    }
}

fn bench_sample(
    region: &Region,
    industry: &mut RegionalIndustry,
    source: SampleSource,
    id: u64,
    grams: u64,
) -> chemifacta_planet::Result<PetroleumSample> {
    if source == SampleSource::Acid {
        return acid_sample(&industry.issue_chamber_acid(id, grams)?);
    }
    let missing = |what: &str| PlanetError::Invalid(format!("petroleum bench sample: no {what}"));
    let system = &region
        .petroleum()
        .ok_or_else(|| missing("petroleum record"))?
        .system;
    // The tank or pile is read before it is drawn on (an emptied one goes).
    let tank = industry
        .petroleum_works()
        .tanks()
        .get(&id)
        .map(|t| t.structure);
    let pile = industry
        .petroleum_works()
        .piles()
        .get(&id)
        .map(|p| (p.bed, p.kind));
    let one_matrix = |lot: &Lot| match lot.components.as_slice() {
        [
            Component::Matrix {
                mass_kg,
                mass_fractions,
                ..
            },
        ] => Some((*mass_kg, mass_fractions.clone())),
        _ => None,
    };
    if source == SampleSource::Crude {
        let lot = industry.issue_crude(region, id, grams)?;
        let family = tank
            .and_then(|s| system.structure(s))
            .and_then(|s| s.family)
            .ok_or_else(|| missing("crude family"))?;
        let (mass_kg, fractions) = one_matrix(&lot).ok_or_else(|| missing("crude lot"))?;
        Ok(PetroleumSample::Crude {
            origin: match family {
                CrudeFamily::Paraffinic => OilOrigin::Paraffinic,
                CrudeFamily::Naphthenic => OilOrigin::Naphthenic,
                CrudeFamily::SourHeavy => OilOrigin::SourHeavy,
            },
            mass_kg,
            fractions,
        })
    } else {
        let lot = industry.issue_bed_rock(region, id, grams)?;
        let (bed, kind) = pile.ok_or_else(|| missing("rock pile"))?;
        let bed = system.bed(bed).ok_or_else(|| missing("organic bed"))?;
        Ok(PetroleumSample::Rock(Box::new(RockSample {
            lot,
            ground: RockGround {
                kind: match kind {
                    BedKind::OilShale => OilOrigin::Shale,
                    BedKind::CannelCoal => OilOrigin::Cannel,
                },
                oil_l_per_t: bed.oil_l_per_t,
                ammonium_sulfate_g_per_t: bed.ammonium_sulfate_g_per_t,
            },
        })))
    }
}

fn point_arg(x_m: i64, z_m: i64) -> Result<Position, Refused> {
    match (u32::try_from(x_m), u32::try_from(z_m)) {
        (Ok(x_m), Ok(z_m)) => Ok(Position { x_m, z_m }),
        _ => Err(code("not_on_land")),
    }
}
/// Metres from the screen to whole millimetres.
fn depth_arg(depth_m: f64) -> Result<u32, Refused> {
    if !depth_m.is_finite() || depth_m <= 0.0 || depth_m > 100_000.0 {
        return Err(code("invalid_depth"));
    }
    Ok((depth_m * 1000.0).round() as u32)
}
/// Tonnes of rock a day to whole grams.
fn rate_arg(tonnes_per_day: f64) -> Result<u64, Refused> {
    if !tonnes_per_day.is_finite() || tonnes_per_day <= 0.0 || tonnes_per_day > 1e9 {
        return Err(code("invalid_rate"));
    }
    Ok((tonnes_per_day * 1e6).round() as u64)
}
fn small_id(id: i64) -> Result<u32, Refused> {
    u32::try_from(id).map_err(|_| code("unknown_facility"))
}
fn facility_id(id: i64) -> Result<u64, Refused> {
    u64::try_from(id).map_err(|_| code("unknown_facility"))
}
fn require_land(planet: &World, n: RegionNumber, at: Position) -> Result<(), Refused> {
    let state = planet.region(n).map_err(crate::planet_view::refusal)?;
    if state.region().petroleum_land(at) {
        Ok(())
    } else {
        Err(code("not_on_land"))
    }
}

fn position(p: Position) -> Value {
    json!({"x_m": p.x_m, "z_m": p.z_m})
}
fn reading(r: Reading, per_unit: f64) -> Value {
    json!({"value": r.value as f64 / per_unit, "uncertainty": r.uncertainty as f64 / per_unit})
}
fn finding_view(f: &Finding) -> Value {
    match f {
        Finding::Outcrop { bed, kind, assay } => json!({
            "type": "outcrop",
            "bed_id": bed,
            "bed": kind.code(),
            "oil_l_per_t": reading(assay.oil_l_per_t, 1.0),
            "ammonium_sulfate_kg_per_t": reading(assay.ammonium_sulfate_kg_per_t, 1.0),
            "residue_percent": reading(assay.residue_ppm, 1e4),
        }),
        Finding::Seep { assay, .. } => match assay {
            SeepAssay::Oil {
                density_kg_per_m3,
                sulfur_ppm,
            } => json!({
                "type": "oil_seep",
                "density_kg_per_m3": reading(*density_kg_per_m3, 1.0),
                "sulfur_percent": reading(*sulfur_ppm, 1e4),
            }),
            SeepAssay::Bitumen { bitumen_ppm } => json!({
                "type": "bitumen",
                "bitumen_percent": reading(*bitumen_ppm, 1e4),
            }),
            SeepAssay::Gas => json!({"type": "gas_seep"}),
        },
    }
}
fn note_view(n: &KnownNote) -> Value {
    json!({
        "id": n.id,
        "position": position(n.position),
        "day": n.day + 1,
        "due_day": n.due_day + 1,
        "findings": n.findings.as_ref()
            .map(|f| f.iter().map(finding_view).collect::<Vec<_>>()),
    })
}
fn map_view(m: &KnownMap) -> Value {
    json!({
        "id": m.id,
        "center": position(m.center),
        "radius_m": m.radius_m,
        "day": m.day + 1,
        "due_day": m.due_day + 1,
        "result": m.result.as_ref().map(|(anticlines, outcrops)| json!({
            "anticlines": anticlines.iter().map(|a| json!({
                "position": position(a.position),
                "radius_m": a.radius_m,
                "depth_min_m": a.depth_min_mm as f64 / 1000.0,
                "depth_max_m": a.depth_max_mm as f64 / 1000.0,
            })).collect::<Vec<_>>(),
            "outcrops": outcrops.iter().map(|o| json!({
                "bed_id": o.bed,
                "bed": o.kind.code(),
                "position": position(o.position),
            })).collect::<Vec<_>>(),
        })),
    })
}
fn crude_view(c: &CrudeAssay) -> Value {
    json!({
        "density_kg_per_m3": reading(c.density_kg_per_m3, 1.0),
        "sulfur_percent": reading(c.sulfur_ppm, 1e4),
        "wax_on_cooling": c.wax_on_cooling,
    })
}
fn hole_view(h: &KnownHole) -> Value {
    let mut v = json!({
        "id": h.id,
        "position": position(h.position),
        "start_day": h.start_day + 1,
        "target_depth_m": h.target_depth_mm as f64 / 1000.0,
        "drilled_m": h.drilled_mm as f64 / 1000.0,
    });
    match &h.state {
        KnownHoleState::Drilling => v["state"] = json!("drilling"),
        KnownHoleState::Abandoned => v["state"] = json!("abandoned"),
        KnownHoleState::Analysing { due_day } => {
            v["state"] = json!("analysing");
            v["due_day"] = json!(due_day + 1);
        }
        KnownHoleState::Reported {
            result,
            flow_test,
            crude,
        } => {
            v["state"] = json!("reported");
            v["result"] = json!(result.code());
            v["flow_test_kg_per_day"] = json!(flow_test.map(|r| reading(r, 1000.0)));
            v["crude"] = json!(crude.as_ref().map(crude_view));
        }
    }
    v
}
fn known_view(known: &PetroleumKnown, industry: &RegionalIndustry) -> Value {
    let works = industry.petroleum_works();
    json!({
        "notes": known.notes.iter().map(note_view).collect::<Vec<_>>(),
        "maps": known.maps.iter().map(map_view).collect::<Vec<_>>(),
        "holes": known.holes.iter().map(|h| {
            let mut v = hole_view(h);
            v["well_id"] = json!(works.wells().values().find(|w| w.hole == h.id).map(|w| w.id));
            v
        }).collect::<Vec<_>>(),
        "beds": known.beds.iter().map(|&(id, kind, p)| json!({
            "bed_id": id,
            "bed": kind.code(),
            "position": position(p),
            "pit_id": works.pits().values().find(|x| x.bed == id).map(|x| x.id),
        })).collect::<Vec<_>>(),
    })
}

fn rig_view(r: &Rig, today: u64) -> Value {
    json!({
        "rig_id": r.id,
        "hole_id": r.hole,
        "status": r.status(today).code(),
    })
}
fn well_view(w: &OilWell, today: u64, settings: &MineSettings) -> Value {
    json!({
        "well_id": w.id,
        "hole_id": w.hole,
        "position": position(w.position),
        "status": w.status(today).code(),
        "reassembly_until": w.crew_ready_day.filter(|d| *d > today),
        "construction_silver": w.construction_silver,
        "upkeep_per_day": settings.upkeep_per_day(w.construction_silver).unwrap_or(0),
        "last_oil_kg": w.last_oil_g as f64 / 1000.0,
        "last_water_kg": w.last_water_g as f64 / 1000.0,
        "produced_oil_t": w.produced_oil_g as f64 / 1e6,
        "produced_water_t": w.produced_water_g as f64 / 1e6,
    })
}
fn pit_view(p: &BedPit, today: u64, settings: &MineSettings) -> Value {
    json!({
        "pit_id": p.id,
        "bed_id": p.bed,
        "bed": p.kind.code(),
        "position": position(p.position),
        "t_per_day": p.rock_grams_per_day as f64 / 1e6,
        "crew": p.crew_count,
        "status": p.status(today).code(),
        "reassembly_until": p.crew_ready_day.filter(|d| *d > today),
        "rate_change": p.rate_change.map(|c| json!({
            "t_per_day": c.ore_grams_per_day as f64 / 1e6,
            "crew": c.crew_count,
            "from_day": c.from_day,
        })),
        "construction_silver": p.construction_silver,
        "upkeep_per_day": settings.upkeep_per_day(p.construction_silver).unwrap_or(0),
        "mined_t": p.mined_grams as f64 / 1e6,
    })
}

/// The whole player view of region `region`'s oil.
fn petroleum_view(
    region: &Region,
    industry: &RegionalIndustry,
    settings: &MineSettings,
) -> Result<Value, String> {
    let today = industry.day() + 1;
    let works = industry.petroleum_works();
    let data = PetroleumData::bundled().map_err(err)?;
    Ok(json!({
        "known": known_view(&region.petroleum_known(), industry),
        "rigs": works.rigs().values().map(|r| rig_view(r, today)).collect::<Vec<_>>(),
        "wells": works.wells().values()
            .map(|w| well_view(w, today, settings)).collect::<Vec<_>>(),
        "pits": works.pits().values()
            .map(|p| pit_view(p, today, settings)).collect::<Vec<_>>(),
        "tanks": works.tanks().iter().map(|(id, t)| json!({
            "well_id": id, "position": position(t.position), "t": t.grams as f64 / 1e6,
        })).collect::<Vec<_>>(),
        "piles": works.piles().iter().map(|(id, p)| json!({
            "pit_id": id, "bed": p.kind.code(), "position": position(p.position),
            "t": p.grams as f64 / 1e6,
        })).collect::<Vec<_>>(),
        "mapping": {
            "radius_m": data.mapping.radius_m,
            "silver": data.mapping.silver,
            "days": data.mapping.days,
        },
        "max_depth_m": data.drilling.max_depth_m,
    }))
}

fn drill_quote_view(q: &DrillQuote) -> Value {
    json!({
        "position": position(q.position),
        "target_depth_m": q.target_depth_mm as f64 / 1000.0,
        "days": q.days,
        "setup_silver": q.setup_silver,
        "metres_silver": q.metres_silver,
        "crew": q.crew_count,
        "wages_per_day": q.wages_per_day,
        "fuel_per_day": q.fuel_per_day,
    })
}
fn well_quote_view(q: &WellQuote) -> Value {
    json!({
        "hole_id": q.hole,
        "construction_silver": q.construction_silver,
        "crew": q.crew_count,
        "daily_silver": q.wages_per_day + q.upkeep_per_day + q.fuel_per_day,
        "costs": {"wages": q.wages_per_day, "upkeep": q.upkeep_per_day,
            "fuel": q.fuel_per_day},
    })
}
fn pit_quote_view(q: &PitQuote) -> Value {
    json!({
        "bed_id": q.bed,
        "bed": q.kind.code(),
        "position": position(q.position),
        "t_per_day": q.rock_grams_per_day as f64 / 1e6,
        "construction_silver": q.construction_silver,
        "crew": q.crew_count,
        "daily_silver": q.wages_per_day + q.upkeep_per_day,
        "costs": {"wages": q.wages_per_day, "upkeep": q.upkeep_per_day},
    })
}

#[godot_api(secondary)]
impl EconomySession {
    /// What is known of region `region`'s oil and what works on it: `known`
    /// (observations, maps, boreholes, found beds), `rigs`, `wells`, `pits`,
    /// `tanks`, `piles`, `mapping` (radius, silver, field days), `max_depth_m`
    /// and `analysis_days`. Read only.
    #[func]
    fn petroleum_in(&self, world: Gd<WorldSession>, region: i64) -> VarDictionary {
        reply((|| {
            let n = region_number(region)?;
            let planet = self.assembled(&world)?;
            let state = planet.region(n).map_err(crate::planet_view::refusal)?;
            let settings = MineSettings::bundled().map_err(err)?;
            let mut v = petroleum_view(state.region(), state.industry(), settings)?;
            v["analysis_days"] = json!(super::regions::analysis_days(&planet, n)?);
            v["signs"] = json!(planet.petroleum_signs(n).map_err(refused)?);
            v["region"] = json!(n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// 地表の観察 at a point (`note_id`, `result_days`). Charged as a survey.
    #[func]
    fn observe_petroleum_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let at = point_arg(x_m, z_m)?;
            self.petroleum_command(world, |planet| {
                require_land(planet, n, at)?;
                let days = super::regions::analysis_days(planet, n)?;
                let id = planet.observe_petroleum(n, at, days).map_err(refused)?;
                Ok(json!({"note_id": id, "region": n, "result_days": days}))
            })
        })())
    }

    /// 地質の調査 around a point (`map_id`, `result_days`).
    #[func]
    fn map_petroleum_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let at = point_arg(x_m, z_m)?;
            self.petroleum_command(world, |planet| {
                require_land(planet, n, at)?;
                let analysis = super::regions::analysis_days(planet, n)?;
                let id = planet.map_petroleum(n, at, analysis).map_err(refused)?;
                let days = PetroleumData::bundled().map_err(err)?.mapping.days + analysis;
                Ok(json!({"map_id": id, "region": n, "result_days": days}))
            })
        })())
    }

    /// 試掘の見積り (depends on the depth only). Read only.
    #[func]
    fn quote_drill_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        depth_m: f64,
    ) -> VarDictionary {
        reply((|| {
            let n = region_number(region)?;
            let (at, depth) = (point_arg(x_m, z_m)?, depth_arg(depth_m)?);
            let planet = self.assembled(&world)?;
            let quote = planet.quote_drill(n, at, depth).map_err(refused)?;
            let mut v = drill_quote_view(&quote);
            v["region"] = json!(n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// 試掘を始める (`rig_id`).
    #[func]
    fn start_drill_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        x_m: i64,
        z_m: i64,
        depth_m: f64,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let (at, depth) = (point_arg(x_m, z_m)?, depth_arg(depth_m)?);
            self.petroleum_command(world, |planet| {
                let days = super::regions::analysis_days(planet, n)?;
                let rig = planet.start_drill(n, at, depth, days).map_err(refused)?;
                Ok(json!({"rig_id": rig, "region": n}))
            })
        })())
    }

    /// Read only.
    #[func]
    fn quote_well_in(&self, world: Gd<WorldSession>, region: i64, hole: i64) -> VarDictionary {
        reply((|| {
            let n = region_number(region)?;
            let hole = small_id(hole)?;
            let planet = self.assembled(&world)?;
            let quote = planet.quote_well(n, hole).map_err(refused)?;
            let mut v = well_quote_view(&quote);
            v["region"] = json!(n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// 井戸を設ける (`well_id`).
    #[func]
    fn build_well_in(&mut self, world: Gd<WorldSession>, region: i64, hole: i64) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let hole = small_id(hole)?;
            self.petroleum_command(world, |planet| {
                let well = planet.build_well(n, hole).map_err(refused)?;
                Ok(json!({"well_id": well, "region": n}))
            })
        })())
    }

    /// Read only.
    #[func]
    fn quote_pit_in(
        &self,
        world: Gd<WorldSession>,
        region: i64,
        bed: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        reply((|| {
            let n = region_number(region)?;
            let (bed, rate) = (small_id(bed)?, rate_arg(t_per_day)?);
            let planet = self.assembled(&world)?;
            let quote = planet.quote_pit(n, bed, rate).map_err(refused)?;
            let mut v = pit_quote_view(&quote);
            v["region"] = json!(n);
            v["ok"] = json!(true);
            Ok(v)
        })())
    }

    /// 採掘場を建てる (`pit_id`).
    #[func]
    fn build_pit_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        bed: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let (bed, rate) = (small_id(bed)?, rate_arg(t_per_day)?);
            self.petroleum_command(world, |planet| {
                let pit = planet.build_pit(n, bed, rate).map_err(refused)?;
                Ok(json!({"pit_id": pit, "region": n}))
            })
        })())
    }

    /// Change a pit's daily rock (`from_day`).
    #[func]
    fn set_pit_rate_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        pit: i64,
        t_per_day: f64,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let (pit, rate) = (facility_id(pit)?, rate_arg(t_per_day)?);
            self.petroleum_command(world, |planet| {
                let from = planet.set_pit_rate(n, pit, rate).map_err(refused)?;
                Ok(json!({"pit_id": pit, "region": n, "from_day": from}))
            })
        })())
    }

    /// PET1c: carry `grams` from the tank filled by well `id` (`kind`:
    /// `crude`), from the rock pile of pit `id` (`rock`) or from the acid
    /// warehouse of lead-chamber factory `id` (`acid`) to the petroleum
    /// bench. The stock is drawn only if the bench takes the sample.
    /// Returns the bench container.
    #[func]
    fn send_petroleum_to_bench_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        kind: GString,
        id: i64,
        grams: i64,
        mut bench: Gd<PetroleumLabSession>,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let id = facility_id(id)?;
            let grams = u64::try_from(grams)
                .ok()
                .filter(|g| *g > 0)
                .ok_or_else(|| code("amount"))?;
            let source =
                SampleSource::parse(&kind.to_string()).ok_or_else(|| code("unknown_facility"))?;
            self.petroleum_command(world, |planet| {
                // 「量が範囲の外です。」 for more than the stock holds.
                let held = planet
                    .with_region(n, |_, industry, _| Ok(held_grams(industry, source, id)))
                    .map_err(refused)?;
                if held.is_some_and(|held| grams > held) {
                    return Err(code("amount"));
                }
                let (sample, well) = planet
                    .with_region(n, |region, industry, _| {
                        // A crude is named by its well's place (read before
                        // the tank is drawn on: an emptied one goes).
                        let well = (source == SampleSource::Crude)
                            .then(|| industry.petroleum_works().tanks().get(&id))
                            .flatten()
                            .map(|tank| crate::petroleum_lab_session::WellPlace {
                                x_m: i64::from(tank.position.x_m),
                                z_m: i64::from(tank.position.z_m),
                            });
                        Ok((bench_sample(region, industry, source, id, grams)?, well))
                    })
                    .map_err(refused)?;
                let container = bench
                    .bind_mut()
                    .receive_sample(sample, well)
                    .map_err(|reason| Refused::Code(json!({"code": "bench", "reason": reason})))?;
                Ok(json!({"region": n, "id": id, "grams": grams, "container": container}))
            })
        })())
    }

    /// `action`: `cancel_drill`, `pause_well`, `resume_well`, `remove_well`,
    /// `pause_pit`, `resume_pit` or `remove_pit` on `id`. A resume returns
    /// `start_day`.
    #[func]
    fn change_petroleum_in(
        &mut self,
        world: Gd<WorldSession>,
        region: i64,
        id: i64,
        action: GString,
    ) -> VarDictionary {
        if let Some(busy) = self.refuse_while_busy() {
            return busy;
        }
        reply((|| {
            let n = region_number(region)?;
            let id = facility_id(id)?;
            let action = action.to_string();
            self.petroleum_command(world, |planet| {
                let done = |r: chemifacta_planet::Result<()>| r.map(|()| None).map_err(refused);
                let start = match action.as_str() {
                    "cancel_drill" => done(planet.cancel_drill(n, id)),
                    "pause_well" => done(planet.pause_well(n, id)),
                    "resume_well" => planet.resume_well(n, id).map(Some).map_err(refused),
                    "remove_well" => done(planet.remove_well(n, id)),
                    "pause_pit" => done(planet.pause_pit(n, id)),
                    "resume_pit" => planet.resume_pit(n, id).map(Some).map_err(refused),
                    "remove_pit" => done(planet.remove_pit(n, id)),
                    _ => Err(code("unknown_facility")),
                }?;
                Ok(json!({"id": id, "region": n, "action": action, "start_day": start}))
            })
        })())
    }
}

impl EconomySession {
    /// `planet_command` keeping the petroleum refusal codes.
    fn petroleum_command(
        &mut self,
        world: Gd<WorldSession>,
        f: impl FnOnce(&mut World) -> Result<Value, Refused>,
    ) -> Result<Value, Refused> {
        let mut kept = None;
        let result = self.planet_command(world, |planet| match f(planet) {
            Ok(v) => Ok(v),
            Err(Refused::Code(c)) => {
                kept = Some(c);
                Err(Refusal::Internal(String::new()))
            }
            Err(Refused::Other(r)) => Err(r),
        });
        match (result, kept) {
            (Ok(v), _) => Ok(v),
            (Err(_), Some(c)) => Err(Refused::Code(c)),
            (Err(r), None) => Err(Refused::Other(r)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chemifacta_economy::{Economy, LedgerCategory};
    use chemifacta_planet::PlanetConfig;

    #[test]
    fn views_show_what_is_known_and_never_the_ground() {
        let config = PlanetConfig::bundled().unwrap();
        let mut economy = Economy::new(3).unwrap();
        economy
            .credit(LedgerCategory::Sale, 50_000_000, "test capital")
            .unwrap();
        let mut planet = World::new(config, 0x4348_454d, economy).unwrap();
        let system = planet.petroleum_system(HOME_REGION).unwrap();
        // Observe whatever the founding region has, map it and drill.
        let at = system
            .seeps
            .first()
            .map(|s| s.position)
            .or_else(|| system.beds.first().map(|b| b.position))
            .unwrap_or(Position {
                x_m: 20_000,
                z_m: 5_000,
            });
        planet.observe_petroleum(HOME_REGION, at, 2).unwrap();
        planet.map_petroleum(HOME_REGION, at, 2).unwrap();
        planet.start_drill(HOME_REGION, at, 600_000, 2).unwrap();
        for _ in 0..30 {
            planet.advance_day().unwrap();
        }
        let state = planet.region(HOME_REGION).unwrap();
        let view = petroleum_view(
            state.region(),
            state.industry(),
            MineSettings::bundled().unwrap(),
        )
        .unwrap();
        let text = view.to_string();
        for hidden in [
            "structure",
            "recoverable",
            "reserve",
            "charge",
            "initial_grams",
            "decline",
            "family",
            "source_rock",
            "reflectance",
            "hundredths",
        ] {
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }
        assert_eq!(view["known"]["notes"][0]["day"], 1);
        assert_eq!(view["known"]["notes"][0]["due_day"], 3);
        assert!(view["known"]["maps"][0]["result"].is_object());
        assert_eq!(view["known"]["holes"][0]["state"], "drilling");
        assert_eq!(view["rigs"][0]["status"], "running");
        assert_eq!(view["known"]["holes"][0]["drilled_m"], 90.0);
    }

    /// A planet whose home has a bed and a seeping oil field, worked until
    /// there is rock on the pile and oil in the tank. Returns the planet and
    /// the pit's and well's ids.
    fn worked_planet() -> (World, u64, u64) {
        let config = PlanetConfig::bundled().unwrap();
        let slots: Vec<_> = config.slots.iter().map(|s| (s.number, s.kind)).collect();
        let seed = (0x4348_454d..)
            .find(|&seed| {
                let home = &chemifacta_world::petroleum_plan(seed, &slots).unwrap()[&HOME_REGION];
                home.bed.is_some() && home.conventional.is_some_and(|c| c.seep)
            })
            .unwrap();
        let mut economy = Economy::new(12).unwrap();
        economy
            .credit(LedgerCategory::Sale, 200_000_000, "test capital")
            .unwrap();
        let mut planet = World::new(config, seed, economy).unwrap();
        let system = planet.petroleum_system(HOME_REGION).unwrap();
        for at in [system.beds[0].position, system.seeps[0].position] {
            planet.observe_petroleum(HOME_REGION, at, 2).unwrap();
        }
        planet
            .map_petroleum(HOME_REGION, system.seeps[0].position, 2)
            .unwrap();
        for _ in 0..2 {
            planet.advance_day().unwrap();
        }
        let pit = planet
            .build_pit(HOME_REGION, system.beds[0].id, 4_000_000)
            .unwrap();
        let field = system
            .structures
            .iter()
            .find(|s| s.charge == chemifacta_world::Charge::Oil)
            .unwrap();
        let ring = (field.gas_cap_radius_m + field.hydrocarbon_radius_m) / 2;
        let at = [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| Position {
                x_m: (i64::from(field.position.x_m) + dx * i64::from(ring)).max(0) as u32,
                z_m: (i64::from(field.position.z_m) + dz * i64::from(ring)).max(0) as u32,
            })
            .find(|&p| planet.quote_drill(HOME_REGION, p, 600_000).is_ok())
            .unwrap();
        planet.start_drill(HOME_REGION, at, 600_000, 2).unwrap();
        let hole = planet
            .region(HOME_REGION)
            .unwrap()
            .region()
            .petroleum_known()
            .holes[0]
            .id;
        let rigs = |planet: &World| {
            let state = planet.region(HOME_REGION).unwrap();
            state.industry().petroleum_works().rigs().len()
        };
        for _ in 0..250 {
            if rigs(&planet) == 0 {
                break;
            }
            planet.advance_day().unwrap();
        }
        for _ in 0..2 {
            planet.advance_day().unwrap();
        }
        let well = planet.build_well(HOME_REGION, hole).unwrap();
        for _ in 0..10 {
            planet.advance_day().unwrap();
        }
        (planet, pit, well)
    }

    #[test]
    fn crude_and_bed_rock_go_from_the_ground_to_the_bench() {
        use crate::petroleum_lab_session::tests::bench_taking;
        use chemifacta_core::petroleum_refining::{retort, stock};
        let (mut planet, pit, well) = worked_planet();
        let held = |planet: &World| {
            let state = planet.region(HOME_REGION).unwrap();
            let works = state.industry().petroleum_works();
            (works.tanks()[&well].grams, works.piles()[&pit].grams)
        };
        let (oil_g, rock_g) = held(&planet);
        let mut take = |source, id, grams| {
            planet.with_region(HOME_REGION, |region, industry, _| {
                bench_sample(region, industry, source, id, grams)
            })
        };
        let crude = take(SampleSource::Crude, well, 2_000).unwrap();
        let rock = take(SampleSource::Rock, pit, 2_000).unwrap();
        // More than is there, a pit asked for oil, or no acid works:
        // nothing is drawn.
        assert!(take(SampleSource::Crude, well, u64::MAX).is_err());
        assert!(take(SampleSource::Crude, pit, 1_000).is_err());
        assert!(take(SampleSource::Rock, well, 1_000).is_err());
        assert!(take(SampleSource::Acid, well, 1_000).is_err());
        assert_eq!(held(&planet), (oil_g - 2_000, rock_g - 2_000));
        assert!(planet.conservation_audit().unwrap().balanced);

        let PetroleumSample::Crude {
            mass_kg,
            ref fractions,
            ..
        } = crude
        else {
            panic!("{crude:?}");
        };
        assert_eq!(mass_kg, 2.0);
        let data = PetroleumData::bundled().unwrap();
        assert!(data.families.iter().any(|f| &f.fractions == fractions));
        let PetroleumSample::Rock(ref sample) = rock else {
            panic!("{rock:?}");
        };
        retort::retort(sample, &stock::water_lot(5.0)).unwrap();

        for (sample, material) in [
            (crude.clone(), "material.crude_oil"),
            (rock.clone(), sample.lot.material.as_str()),
        ] {
            let view = bench_taking(sample).unwrap();
            let field = view["bench"]["lots"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["id"] == "petroleum-field-1-1")
                .unwrap();
            assert_eq!(field["material"], material);
            assert!((field["kg"].as_f64().unwrap() - 2.0).abs() < 1e-9);
            assert_eq!(view["bench"]["batches"][0]["action"], "petroleum_receive");
            let text = view.to_string();
            for hidden in ["fractions", "oil_l_per_t", "ground", "paraffinic\":"] {
                assert!(!text.contains(hidden), "{hidden} in {text}");
            }
        }
    }

    /// A chamber acid lot of the regional works reaches the bench as its
    /// H2SO4 and water; anything else in it is refused.
    #[test]
    fn a_chamber_acid_lot_is_its_acid_and_water() {
        use crate::petroleum_lab_session::tests::bench_taking;
        let part = |formula: &str, mol| Component::Chemical {
            record: "material.sulfuric_acid".into(),
            formula: formula.into(),
            phase: "l".into(),
            mol,
        };
        let lot = Lot::new(
            "material.sulfuric_acid",
            "acid",
            vec![part("H2SO4", 10.0), part("H2O", 15.0)],
        );
        let sample = acid_sample(&lot).unwrap();
        let PetroleumSample::Acid { h2so4_kg, water_kg } = sample else {
            panic!("{sample:?}");
        };
        assert!((h2so4_kg - 0.980_8).abs() < 1e-3, "{h2so4_kg}");
        assert!((water_kg - 0.270_2).abs() < 1e-3, "{water_kg}");
        let view = bench_taking(sample).unwrap();
        let field = view["bench"]["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == "petroleum-field-1-1")
            .unwrap();
        assert_eq!(field["material"], "material.sulfuric_acid");
        assert_eq!(field["form"], "chemical");
        let mut other = lot.clone();
        other.components.push(part("NaCl", 1.0));
        assert!(acid_sample(&other).is_err());
    }

    /// The bench's own stocks are PET1b's: its crude families, and oil by
    /// volume at the same density.
    #[test]
    fn the_bench_stocks_are_the_planets() {
        let data = PetroleumData::bundled().unwrap();
        let settings = chemifacta_core::petroleum_refining::data::settings().unwrap();
        for rules in &data.families {
            let bench = match rules.family {
                CrudeFamily::Paraffinic => &settings.bench.paraffinic,
                CrudeFamily::Naphthenic => &settings.bench.naphthenic,
                CrudeFamily::SourHeavy => &settings.bench.sour_heavy,
            };
            assert_eq!(bench, &rules.fractions, "{:?}", rules.family);
        }
        assert_eq!(
            settings.retort_oil_volume.kg_per_l * 1000.0,
            data.retort_oil_g_per_l as f64
        );
        for rules in &data.bed_rules {
            let bench = match rules.bed {
                BedKind::OilShale => &settings.bench.shale,
                BedKind::CannelCoal => &settings.bench.cannel,
            };
            assert_eq!(bench.organic, rules.organic, "{:?}", rules.bed);
        }
    }

    /// Every bed the planet rules can make goes through the retort: the
    /// yields scale with the organic matter, so the ends of each range cover
    /// them.
    #[test]
    fn every_bed_the_rules_can_make_goes_through_the_retort() {
        use chemifacta_core::petroleum_refining::{retort, stock};
        const PPM: u64 = 1_000_000;
        let data = PetroleumData::bundled().unwrap();
        for rules in &data.bed_rules {
            for mineral in rules.mineral_ppm {
                for conversion in rules.oil_conversion_ppm {
                    for recovery in rules.ammonia_recovery_ppm {
                        // As the world derives a bed's yields.
                        let organic_g = PPM - mineral;
                        let nitrogen_g =
                            organic_g * (rules.organic["N"] * PPM as f64).round() as u64 / PPM;
                        let ground = RockGround {
                            kind: match rules.bed {
                                BedKind::OilShale => OilOrigin::Shale,
                                BedKind::CannelCoal => OilOrigin::Cannel,
                            },
                            oil_l_per_t: (organic_g * conversion / PPM / data.retort_oil_g_per_l)
                                as u32,
                            ammonium_sulfate_g_per_t: (nitrogen_g * recovery / PPM * 132_140
                                / 28_014)
                                as u32,
                        };
                        let rock = RockSample::new(
                            ground,
                            "test",
                            5.0,
                            mineral as f64 / PPM as f64,
                            &rules.organic,
                        )
                        .unwrap();
                        retort::retort(&rock, &stock::water_lot(5.0)).unwrap_or_else(|e| {
                            panic!("{:?} {mineral} {conversion} {recovery}: {e}", rules.bed)
                        });
                    }
                }
            }
        }
    }
}
