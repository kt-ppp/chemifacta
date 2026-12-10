//! RES2: field samples of regions 2.. on their way to the central
//! laboratory's benches. A sample is the same grams wherever it is: the
//! region's held-sample record says where (`WorldState::place`), the freight
//! is booked as 輸送, and a bench takes the lot only once it has arrived.
use super::regions::region_arg;
use super::*;
use chemifacta_planet::{RegionNumber, ledger_region};

/// A refusal of a sample command, as a code the screen has a sentence for, or
/// a plain message.
enum SampleFail {
    Code(&'static str),
    Other(String),
}

impl From<String> for SampleFail {
    fn from(message: String) -> Self {
        SampleFail::Other(message)
    }
}

fn sample_response(result: Result<Value, SampleFail>) -> VarDictionary {
    match result {
        Ok(value) => response(Ok(value)),
        Err(SampleFail::Code(code)) => dictionary(json!({"ok": false, "error": {
            "kind": "sample", "code": code,
            "message": crate::translation::source("RUST_COMMON_ERROR_INPUT")}})),
        Err(SampleFail::Other(message)) => response(Err(message)),
    }
}

/// Mass of one field sample (`ORE_SAMPLE_GRAMS`), kg: what the freight is for.
const SAMPLE_KG: f64 = 1.0;

impl EconomySession {
    /// The land samples of regions 2.. not yet on a bench.
    fn remote_samples_value(&self) -> Result<Value, String> {
        let mut samples = Vec::new();
        let regions: Vec<_> = self.live()?.region_samples.keys().copied().collect();
        for n in regions.into_iter().filter(|&n| n != HOME_REGION) {
            for mut sample in self.remote(n)?.world.remote_bench_samples() {
                sample["region"] = json!(n);
                samples.push(sample);
            }
        }
        Ok(json!({"ok": true, "samples": samples}))
    }

    /// Days and freight (silver, whole units, at least 1 [暫定]) of one
    /// sample from region `n` to the central laboratory: the planet's fewest
    /// route days (as the analysis of W3) and the bulk-solid freight of the
    /// cheapest path (as the ores of FIX9) [簡略化: no cargo space is taken].
    fn sample_journey(&self, n: RegionNumber) -> Result<(u64, u64), String> {
        let planet = self.planet_ref()?;
        let days = planet
            .config()
            .route_days_between(n, HOME_REGION)
            .ok_or_else(|| crate::translation::source("RUST_COMMON_ERROR_DATA").to_string())?;
        let catalog = planet
            .region(HOME_REGION)
            .map_err(planet_error)?
            .industry()
            .logistics()
            .catalog();
        let freight = chemifacta_planet::InterRegionNetwork::bulk_freight(
            planet.config(),
            catalog,
            n,
            HOME_REGION,
        )
        .map_err(planet_error)?;
        Ok((
            days,
            (freight.freight_per_kg * SAMPLE_KG).ceil().max(1.0) as u64,
        ))
    }

    /// The sample as a lot for a bench, once it is at the central laboratory.
    /// Refusals: `not_reported`, `already_received`, `water`, `at_station`,
    /// `in_transit`, `unsupported`.
    pub(crate) fn remote_sample_lot(
        &self,
        region: i64,
        survey_id: i64,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot, &'static str> {
        let n = region_arg(region).map_err(|_| "not_reported")?;
        if n == HOME_REGION {
            return Err("not_reported");
        }
        let id = u64::try_from(survey_id).map_err(|_| "not_reported")?;
        self.remote(n)
            .map_err(|_| "not_reported")?
            .world
            .bench_sample_lot(id)
    }

    /// RES3a: the water sample as a lot for the water bench, once it is at the
    /// central laboratory. Refusals: `not_reported`, `already_received`,
    /// `land`, `at_station`, `in_transit`.
    pub(crate) fn remote_water_lot(
        &self,
        region: i64,
        survey_id: i64,
    ) -> Result<crate::world_session::WaterLot, &'static str> {
        let n = region_arg(region).map_err(|_| "not_reported")?;
        if n == HOME_REGION {
            return Err("not_reported");
        }
        let id = u64::try_from(survey_id).map_err(|_| "not_reported")?;
        self.remote(n)
            .map_err(|_| "not_reported")?
            .world
            .bench_water_lot(id)
    }

    /// Record that the sample went to a bench (once); commits the region's
    /// samples with the economy document.
    pub(crate) fn mark_remote_sample_transferred(
        &mut self,
        region: i64,
        survey_id: i64,
    ) -> Result<(), String> {
        if self.advancing.is_some() {
            return Err(crate::translation::source("RUST_ECONOMY_ERROR_ADVANCING").into());
        }
        let n = region_arg(region)?;
        let id = u64::try_from(survey_id).map_err(err)?;
        let mut remote = self.remote(n)?;
        remote.world.mark_sample_transferred(id)?;
        let next = self.live()?.clone();
        self.commit_remote(next, remote)
    }
}

#[godot_api(secondary)]
impl EconomySession {
    /// `{"ok", "samples": [{region, id, day, reported, place:
    /// "center"|"station"|"transit", arrive_day}]}` of regions 2.. (land
    /// samples not yet on a bench).
    #[func]
    fn remote_bench_samples(&self) -> VarDictionary {
        response(self.remote_samples_value())
    }

    /// RES3a: the water samples of regions 2.. not yet on the water bench, as
    /// `remote_bench_samples` lists the land ones: `{"ok", "samples":
    /// [{region, id, day, reported, place, arrive_day}]}`.
    #[func]
    fn remote_water_samples(&self) -> VarDictionary {
        response((|| {
            let mut samples = Vec::new();
            let regions: Vec<_> = self.live()?.region_samples.keys().copied().collect();
            for n in regions.into_iter().filter(|&n| n != HOME_REGION) {
                for mut sample in self.remote(n)?.world.water_samples() {
                    sample["region"] = json!(n);
                    samples.push(sample);
                }
            }
            Ok(json!({"ok": true, "samples": samples}))
        })())
    }

    /// RES2b: the journeys of the land samples of regions 2.. for the
    /// notebook's 現地の記録: `{"ok", "samples": [{region, id, day,
    /// sent_day?, silver?, arrive_day?, received_day?}]}`; only what has
    /// happened is present.
    #[func]
    fn remote_sample_trips(&self) -> VarDictionary {
        response((|| {
            let mut samples = Vec::new();
            let regions: Vec<_> = self.live()?.region_samples.keys().copied().collect();
            for n in regions.into_iter().filter(|&n| n != HOME_REGION) {
                for mut trip in self.remote(n)?.world.remote_sample_trips() {
                    trip["region"] = json!(n);
                    samples.push(trip);
                }
            }
            Ok(json!({"ok": true, "samples": samples}))
        })())
    }

    /// The days and the freight a station's sample would cost to the central
    /// laboratory: `{"ok", "region", "days", "silver"}`.
    #[func]
    fn quote_sample_shipment(&self, region: i64) -> VarDictionary {
        response((|| {
            let n = region_arg(region)?;
            let (days, silver) = self.sample_journey(n)?;
            Ok(json!({"ok": true, "region": n, "days": days, "silver": silver}))
        })())
    }

    /// 「中央研究所へ送る」: a reported land sample kept at region `region`'s
    /// research station travels to the central laboratory. The freight is
    /// booked as 輸送 to that region. Refusals: `not_reported`,
    /// `already_received`, `water`, `not_at_station`.
    #[func]
    fn ship_remote_sample(&mut self, region: i64, survey_id: i64) -> VarDictionary {
        if let Some(refused) = self.refuse_while_busy() {
            return refused;
        }
        sample_response((|| {
            let n = region_arg(region).map_err(|_| SampleFail::Code("not_at_station"))?;
            if n == HOME_REGION {
                return Err(SampleFail::Code("not_at_station"));
            }
            let id = u64::try_from(survey_id).map_err(|_| SampleFail::Code("not_reported"))?;
            let (days, silver) = self.sample_journey(n)?;
            let mut remote = self.remote(n)?;
            let arrive_day = remote
                .world
                .ship_sample(id, days, silver)
                .map_err(SampleFail::Code)?;
            let mut next = self.live()?.clone();
            next.economy
                .expense_in(
                    chemifacta_economy::LedgerCategory::Transport,
                    silver,
                    chemifacta_economy::saved::LEDGER_TRANSPORT,
                    ledger_region(n),
                )
                .map_err(econ_error)?;
            self.commit_remote(next, remote)?;
            Ok(
                json!({"ok": true, "region": n, "id": survey_id, "days": days,
                "silver": silver, "arrive_day": arrive_day}),
            )
        })())
    }
}
