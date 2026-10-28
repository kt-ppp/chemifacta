//! Sandbox orchestration boundary. Only public economy/assay DTOs reach screens.
use crate::{
    lab_session::{LabSession, Session, dictionary, failure},
    process_session::ProcessSession,
    world_session::WorldSession,
};
use chemifacta_core::{element::ElementTable, formula::Formula};
use chemifacta_economy::{Economy, EconomyError};
use chemifacta_lab::{Operation, Vessel, VesselSpec};
use chemifacta_logistics::{FreightRequest, Grams, LogisticsState, NodeId, RouteMetric};
use godot::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u32,
    economy: Economy,
    product: Vessel,
    logistics_json: Option<String>,
    from: Option<NodeId>,
    to: Option<NodeId>,
    #[serde(default)]
    market_receipts: Vec<MarketReceipt>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MarketReceipt {
    component: String,
    mass_kg: f64,
    amount: u64,
    arrival_day: u64,
}

impl State {
    fn new(seed: u64) -> Result<Self, String> {
        Ok(Self {
            version: 1,
            economy: Economy::new(seed).map_err(econ_error)?,
            product: Vessel::empty(VesselSpec::beaker(1e6)),
            logistics_json: None,
            from: None,
            to: None,
            market_receipts: Vec::new(),
        })
    }
    fn view(&self) -> Result<Value, String> {
        let mut view = serde_json::to_value(self.economy.player_view()).map_err(err)?;
        view["market"] = serde_json::to_value(self.economy.market_view()).map_err(err)?;
        view["ok"] = json!(true);
        view["today_balance"] = view["today_net"].clone();
        view["month_income"] = view["month"]["income"].clone();
        view["month_expenses"] = view["month"]["expenses"].clone();
        for order in view["orders"].as_array_mut().into_iter().flatten() {
            order["minimum_purity"] = order["minimum_mass_fraction"].clone();
        }
        view["warehouse_available"] = json!(!self.product.inventory.is_empty());
        view["latest_market_sale"] = serde_json::to_value(
            self.market_receipts
                .iter()
                .rev()
                .find(|r| r.arrival_day <= self.economy.player_view().day),
        )
        .map_err(err)?;
        if let Some(saved) = &self.logistics_json {
            let transport = LogisticsState::load_json(saved.as_bytes()).map_err(err)?;
            view["logistics_day"] = json!(transport.day());
            view["shipments_in_transit"] = json!(transport.shipments().len());
        }
        Ok(view)
    }
    fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("この保存データは、このバージョンでは開けません。".into());
        }
        self.economy.validate().map_err(econ_error)?;
        if self
            .product
            .inventory
            .iter()
            .any(|n| !n.mol.is_finite() || n.mol < 0.0)
        {
            return Err("倉庫の保存形式が不正です。".into());
        }
        if let Some(saved) = &self.logistics_json {
            let transport = LogisticsState::load_json(saved.as_bytes()).map_err(err)?;
            if transport.day() + 1 != self.economy.player_view().day
                || !self
                    .from
                    .is_some_and(|id| transport.network().nodes().contains_key(&id))
                || !self
                    .to
                    .is_some_and(|id| transport.network().nodes().contains_key(&id))
            {
                return Err("経済と物流の日付が一致しません。".into());
            }
        }
        self.view()?;
        Ok(())
    }
}

#[derive(GodotClass)]
#[class(base=RefCounted)]
pub(crate) struct EconomySession {
    state: Option<State>,
    base: Base<RefCounted>,
}
#[godot_api]
impl IRefCounted for EconomySession {
    fn init(base: Base<RefCounted>) -> Self {
        Self { state: None, base }
    }
}
#[godot_api]
impl EconomySession {
    #[func]
    fn start(&mut self, seed: i64) -> VarDictionary {
        response((|| {
            let state = State::new(u64::try_from(seed).map_err(err)?)?;
            let view = state.view()?;
            self.state = Some(state);
            Ok(view)
        })())
    }
    #[func]
    fn configure_transport(&mut self, world: Gd<WorldSession>) -> VarDictionary {
        response((|| {
            let (transport, from, to) = world.bind().sandbox_logistics()?;
            let population = world.bind().sandbox_market_population()?;
            let mut next = self.live()?.clone();
            let s = &mut next;
            // S1/S2 archives retain their original rules; new sessions bind the
            // market to this same trading city rather than a second world.
            if !s.economy.market_view().is_empty() {
                s.economy
                    .set_market_population(population)
                    .map_err(econ_error)?;
            }
            s.logistics_json =
                Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            s.from = Some(from);
            s.to = Some(to);
            s.validate()?;
            let view = s.view()?;
            self.state = Some(next);
            Ok(view)
        })())
    }
    #[func]
    fn get_state(&self) -> VarDictionary {
        response(self.live().and_then(State::view))
    }
    #[func]
    fn accept_order(&mut self, id: GString) -> VarDictionary {
        response((|| {
            self.live_mut()?
                .economy
                .accept_order(&id.to_string())
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn decline_order(&mut self, id: GString) -> VarDictionary {
        response((|| {
            self.live_mut()?
                .economy
                .decline_order(&id.to_string())
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn submit_order(
        &mut self,
        id: GString,
        mut lab: Gd<LabSession>,
        vessel: GString,
    ) -> VarDictionary {
        response((|| {
            let mut next = self.live()?.clone();
            let warehouse = vessel == "warehouse";
            let report;
            let lab_candidate = if warehouse {
                report = next
                    .economy
                    .submit_order(&id.to_string(), &next.product)
                    .map_err(econ_error)?;
                if report.consume_submission {
                    next.product.inventory.clear();
                }
                None
            } else {
                let guard = lab.bind();
                let session = guard.live_session().ok_or("実験台に接続できません。")?;
                let material = session
                    .vessel(&vessel.to_string())
                    .ok_or("納品できる容器がありません。実験台か倉庫に品物を用意してください。")?;
                report = next
                    .economy
                    .submit_order(&id.to_string(), material)
                    .map_err(econ_error)?;
                if report.consume_submission {
                    Some(
                        session
                            .delivery_candidate(&vessel.to_string())
                            .map_err(err)?,
                    )
                } else {
                    None
                }
            };
            let conditions = next
                .economy
                .player_view()
                .orders
                .into_iter()
                .find(|o| o.id == id.to_string())
                .ok_or("order")?;
            let messages =
                report
                    .inspection
                    .failure_messages(chemifacta_challenge::AcceptanceConditions {
                        minimum_nacl_mass_fraction: conditions.minimum_mass_fraction,
                        minimum_mass_kg: conditions.minimum_mass_kg,
                    });
            let result = json!({"ok":true,"report":report.inspection,"credited_funds":report.credited_funds,"failure_messages":messages,"state":next.view()?});
            if let Some(candidate) = lab_candidate {
                lab.bind_mut().replace_session(candidate);
            }
            self.state = Some(next);
            Ok(result)
        })())
    }
    #[func]
    fn execute_lab(&mut self, mut lab: Gd<LabSession>, input: GString) -> VarDictionary {
        response((|| {
            let input = input.to_string();
            if input.len() > 16384 || input.contains("__delivered__") {
                return Err("この操作はいまはできません。".into());
            }
            let operation: Operation = serde_json::from_str(&input).map_err(err)?;
            let mut guard = lab.bind_mut();
            let current = guard.live_session_mut().ok_or("実験台に接続できません。")?;
            let mut economy = self.live()?.economy.clone();
            // Meter the requested dose and authorize its price first. LAB's
            // execute is itself transactional, so a failed operation commits
            // neither chemistry nor the staged ledger. No history replay is
            // needed for an ordinary reagent purchase.
            charge_reagents(&mut economy, current, &operation)?;
            let step = current.execute(operation).map_err(err)?;
            self.live_mut()?.economy = economy;
            let result = json!({"ok":true,"report":step.player_view(),"state":current.player_state().map_err(err)?});
            Ok(result)
        })())
    }
    #[func]
    fn run_template(
        &mut self,
        notebook: Gd<crate::notebook_session::NotebookSession>,
        id: i64,
        mut lab: Gd<LabSession>,
    ) -> VarDictionary {
        response((|| {
            let guard = notebook.bind();
            let (operations, context) = guard
                .template_execution(id)
                .map_err(|_| "この手順は実行できません。手順を確かめてください。".to_string())?;
            if operations.len() > 5000 {
                return Err("この手順は実行できません。手順を確かめてください。".into());
            }
            let mut candidate = lab.bind().fresh_for_template(context).map_err(err)?;
            let mut economy = self.live()?.economy.clone();
            for operation in operations {
                charge_reagents(&mut economy, &candidate, &operation)?;
                candidate.execute(operation).map_err(err)?;
            }
            let result = json!({"ok":true,"state":candidate.player_state().map_err(err)?});
            lab.bind_mut().replace_session(candidate);
            self.live_mut()?.economy = economy;
            Ok(result)
        })())
    }
    #[func]
    fn charge_survey(&mut self) -> VarDictionary {
        response((|| {
            self.live_mut()?
                .economy
                .charge_survey()
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn charge_construction(&mut self, scale: GString) -> VarDictionary {
        response((|| {
            let scale = match scale.to_string().as_str() {
                "LAB" => chemifacta_process::Scale::Lab,
                "PILOT" => chemifacta_process::Scale::Pilot,
                "INDUSTRY" => chemifacta_process::Scale::Industry,
                _ => return Err("この規模の設備は建てられません。".into()),
            };
            self.live_mut()?
                .economy
                .charge_construction(
                    &chemifacta_process::Dimensions::preset(scale),
                    &chemifacta_process::ProcessModel::builtin().map_err(err)?,
                    "建設",
                )
                .map_err(econ_error)?;
            self.live()?.view()
        })())
    }
    #[func]
    fn charge_equipment_change(&mut self, before: GString, after: GString) -> VarDictionary {
        response((|| {
            let model = chemifacta_process::ProcessModel::builtin().map_err(err)?;
            let cost = |input: GString| -> Result<f64, String> {
                let values: Vec<[f64; 2]> =
                    serde_json::from_str(&input.to_string()).map_err(err)?;
                if values.len() > 256 {
                    return Err("これ以上の設備は置けません。".into());
                }
                values
                    .into_iter()
                    .try_fold(0.0, |sum, [diameter_m, height_m]| {
                        Ok(sum
                            + chemifacta_process::Dimensions {
                                diameter_m,
                                height_m,
                                fill_fraction: 0.7,
                            }
                            .equipment_cost(&model)
                            .map_err(err)?)
                    })
            };
            let difference = (cost(after)? - cost(before)?).max(0.0).ceil();
            if !difference.is_finite() || difference > chemifacta_economy::MAX_MONEY as f64 {
                return Err("この規模の設備は建てられません。".into());
            }
            if difference > 0.0 {
                self.live_mut()?
                    .economy
                    .expense(
                        chemifacta_economy::LedgerCategory::Construction,
                        difference as u64,
                        "建設",
                    )
                    .map_err(econ_error)?;
            }
            self.live()?.view()
        })())
    }
    #[func]
    fn advance_day(
        &mut self,
        process: Option<Gd<ProcessSession>>,
        equipment_count: i64,
    ) -> VarDictionary {
        response((|| {
            let mut next = self.live()?.clone();
            let original = next.economy.clone();
            let mut produced = false;
            if let Some(process) = process {
                let production = process.bind().daily_product()?;
                let attempt = (|| {
                    let day = next
                        .economy
                        .advance_day(u64::try_from(equipment_count).map_err(err)?)
                        .map_err(econ_error)?;
                    if !day.labor_paid {
                        return Ok(day);
                    }
                    if production.fuel_kg > 0.0 {
                        next.economy
                            .charge_operating("fuel", production.fuel_kg)
                            .map_err(econ_error)?;
                    }
                    next.economy
                        .charge_operating("brine", production.brine_kg)
                        .map_err(econ_error)?;
                    if production.water_kg > 0.0 {
                        next.economy
                            .charge_operating("water", production.water_kg)
                            .map_err(econ_error)?;
                    }
                    // The steady-state feed crosses the purchased-material boundary.
                    // No lake withdrawal is invented without a world API for it.
                    Ok::<_, String>(day)
                })();
                if attempt.as_ref().is_ok_and(|r| r.labor_paid) {
                    merge(&mut next.product, &production.product)?;
                    produced = true;
                } else {
                    next.economy = original;
                    next.economy.advance_day(0).map_err(econ_error)?;
                }
            } else {
                next.economy
                    .advance_day(u64::try_from(equipment_count).map_err(err)?)
                    .map_err(econ_error)?;
            }
            if let Some(saved) = &next.logistics_json {
                let mut transport = LogisticsState::load_json(saved.as_bytes()).map_err(err)?;
                transport.advance_day().map_err(err)?;
                next.logistics_json =
                    Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            }
            let result = json!({"ok":true,"produced":produced,"state":next.view()?});
            self.state = Some(next);
            Ok(result)
        })())
    }
    #[func]
    fn market_quote(&self) -> VarDictionary {
        response((|| {
            let s = self.live()?;
            let quote = s
                .economy
                .market_quote("NaCl", &s.product)
                .map_err(econ_error)?;
            let (_, days) = transport_quote(s, quote.mass_kg.value)?;
            let mut value = serde_json::to_value(quote).map_err(err)?;
            value["transport_days"] = json!(days);
            value["ok"] = json!(true);
            Ok(value)
        })())
    }
    #[func]
    fn sell_market(&mut self) -> VarDictionary {
        response((|| {
            let mut next = self.live()?.clone();
            let quote = next
                .economy
                .market_quote("NaCl", &next.product)
                .map_err(econ_error)?;
            let (request, days) = transport_quote(&next, quote.mass_kg.value)?;
            let mut transport = LogisticsState::load_json(
                next.logistics_json.as_ref().ok_or("transport")?.as_bytes(),
            )
            .map_err(err)?;
            transport
                .deposit(request.from, &request.cargo, request.amount)
                .map_err(err)?;
            let shipment = transport.dispatch(&request).map_err(err)?;
            let sale = next
                .economy
                .sell_to_market_with_transport_days("NaCl", &next.product, days)
                .map_err(econ_error)?;
            next.market_receipts.push(MarketReceipt {
                component: sale.quote.component.clone(),
                mass_kg: sale.quote.mass_kg.value,
                amount: sale.quote.amount,
                arrival_day: sale.settlement_day,
            });
            next.logistics_json =
                Some(String::from_utf8(transport.save_json().map_err(err)?).map_err(err)?);
            next.product.inventory.clear();
            let result =
                json!({"ok":true,"quote":sale.quote,"shipment":shipment,"state":next.view()?});
            self.state = Some(next);
            Ok(result)
        })())
    }
    #[func]
    fn export_json(&self) -> VarDictionary {
        response((|| {
            Ok(json!({"ok":true,"json":serde_json::to_string(self.live()?).map_err(err)?}))
        })())
    }
    #[func]
    fn restore_json(&mut self, input: GString) -> VarDictionary {
        response((|| {
            let input = input.to_string();
            if input.len() > 32 * 1024 * 1024 {
                return Err("保存サイズの上限を超えています。".into());
            }
            let next: State = serde_json::from_str(&input)
                .map_err(|_| "経済の保存形式が不正です。".to_string())?;
            next.validate()?;
            let view = next.view()?;
            self.state = Some(next);
            Ok(view)
        })())
    }
}
impl EconomySession {
    fn live(&self) -> Result<&State, String> {
        self.state
            .as_ref()
            .ok_or("タイトル画面の「はじめから」で研究機関を立ち上げてください。".into())
    }
    fn live_mut(&mut self) -> Result<&mut State, String> {
        self.state
            .as_mut()
            .ok_or("タイトル画面の「はじめから」で研究機関を立ち上げてください。".into())
    }
}
fn transport_quote(s: &State, mass: f64) -> Result<(FreightRequest, u64), String> {
    let transport = LogisticsState::load_json(
        s.logistics_json
            .as_ref()
            .ok_or("この場所は道路につながっていません。")?
            .as_bytes(),
    )
    .map_err(err)?;
    if !mass.is_finite() || mass <= 0.0 || mass > 1e9 {
        return Err("売る量を、在庫の範囲で指定してください。".into());
    }
    let request = FreightRequest {
        from: s.from.ok_or("from")?,
        to: s.to.ok_or("to")?,
        cargo: "salt".into(),
        amount: Grams((mass * 1000.0).ceil() as u64),
        metric: RouteMetric::Cost,
    };
    let quote = transport
        .network()
        .route(transport.catalog(), &request)
        .map_err(|_| {
            "市場まで品物を運ぶ道がありません。施設と都市を道路でつないでください。".to_string()
        })?;
    Ok((request, quote.duration_seconds.div_ceil(86400).max(1)))
}
fn merge(target: &mut Vessel, source: &Vessel) -> Result<(), String> {
    for amount in &source.inventory {
        if let Some(old) = target
            .inventory
            .iter_mut()
            .find(|old| old.formula == amount.formula && old.phase == amount.phase)
        {
            old.mol += amount.mol;
            if !old.mol.is_finite() {
                return Err("倉庫に入りきりません。".into());
            }
        } else {
            target.inventory.push(amount.clone());
        }
    }
    Ok(())
}
fn charge_reagents(
    economy: &mut Economy,
    before: &Session,
    operation: &Operation,
) -> Result<(), String> {
    let source = match operation {
        Operation::Transfer { from, .. } | Operation::WeighAdd { from, .. } => from.as_str(),
        Operation::WashCrystals { wash, .. } => wash.as_str(),
        _ => return Ok(()),
    };
    let (formula, element, coefficient) = match source {
        "water" => ("H2O", "H", 2.0),
        "saturated-brine" => ("NaCl", "Na", 1.0),
        "sodium-carbonate" => ("Na2CO3", "Na", 2.0),
        "sodium-hydroxide" => ("NaOH", "Na", 1.0),
        "barium-chloride" => ("BaCl2", "Ba", 1.0),
        "silver-nitrate" => ("AgNO3", "Ag", 1.0),
        _ => return Ok(()),
    };
    let elements = ElementTable::builtin().map_err(err)?;
    let stock = before.vessel(source).ok_or("この試薬は残っていません。")?;
    let selection = match operation {
        Operation::Transfer { selection, .. } | Operation::WeighAdd { selection, .. } => *selection,
        _ => chemifacta_lab::Selection::Liquid,
    };
    let selected = |phase: chemifacta_lab::Phase| match selection {
        chemifacta_lab::Selection::Suspension => true,
        chemifacta_lab::Selection::Solid => phase == chemifacta_lab::Phase::Solid,
        chemifacta_lab::Selection::Liquid => matches!(
            phase,
            chemifacta_lab::Phase::Liquid | chemifacta_lab::Phase::Aqueous
        ),
    };
    let amounts = stock.inventory.iter().filter(|n| selected(n.phase));
    let mut equivalents = 0.0;
    let mut mass = 0.0;
    let mut solvent = 0.0;
    for n in amounts {
        let f = Formula::parse(&n.formula, &elements).map_err(err)?;
        let m = n.mol * f.molar_mass(&elements).map_err(err)?.0;
        mass += m;
        equivalents += n.mol * f64::from(*f.composition().get(element).unwrap_or(&0)) / coefficient;
        if n.phase == chemifacta_lab::Phase::Liquid
            && f.composition().get("H") == Some(&2)
            && f.composition().get("O") == Some(&1)
            && f.composition().len() == 2
        {
            solvent += m;
        }
    }
    let fraction = match operation {
        Operation::Transfer { fraction, .. } => *fraction,
        Operation::WeighAdd { mass_kg, .. } => *mass_kg / mass,
        Operation::WashCrystals { wash_water_kg, .. } => *wash_water_kg / solvent,
        _ => 0.0,
    };
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
        return Err("使う量を、残量の範囲で指定してください。".into());
    }
    let mol = equivalents * fraction;
    if mol > 0.0 {
        economy.charge_reagent(formula, mol).map_err(econ_error)?;
    }
    Ok(())
}
fn econ_error(e: EconomyError) -> String {
    match e {
        EconomyError::InsufficientFunds {
            required,
            available,
        } => format!("資金が足りません（必要 {required} 銀／現在 {available} 銀）。"),
        _ => "品目・数量・発注の状態を確かめてください。".into(),
    }
}
fn err(_e: impl std::fmt::Display) -> String {
    "操作または保存データの形式を確認してください。".into()
}
fn response(r: Result<Value, String>) -> VarDictionary {
    match r {
        Ok(v) => dictionary(v),
        Err(e) => {
            let player_can_act = matches!(
                e.as_str(),
                "タイトル画面の「はじめから」で研究機関を立ち上げてください。"
                    | "この地域には取引できる都市がありません。"
                    | "市場まで品物を運ぶ道がありません。施設と都市を道路でつないでください。"
                    | "運ぶ道がありません。道路をつないでください。"
                    | "この場所は道路につながっていません。"
                    | "施設がまだありません。「施設」の画面で建ててください。"
                    | "配置を変えたので、「計算」を押して運転の状態を更新してください。"
                    | "納品できる容器がありません。実験台か倉庫に品物を用意してください。"
                    | "条件に合う品がありません。乾いた結晶を倉庫か容器に用意してください。"
                    | "この品はすでに納めたため、扱えません。"
                    | "この試薬は残っていません。"
                    | "使う量を、残量の範囲で指定してください。"
                    | "売る量を、在庫の範囲で指定してください。"
                    | "品目・数量・発注の状態を確かめてください。"
                    | "この手順は実行できません。手順を確かめてください。"
                    | "この操作はいまはできません。"
                    | "この発注の状態を読み込めませんでした。"
                    | "この保存データは、このバージョンでは開けません。"
                    | "倉庫に入りきりません。"
                    | "これ以上の設備は置けません。"
                    | "この規模の設備は建てられません。"
            ) || e.starts_with("資金が足りません（必要 ");
            if player_can_act {
                failure("sandbox", &e)
            } else {
                godot_warn!("Sandbox data diagnostic: {e}");
                failure(
                    "sandbox",
                    "データに問題が見つかりました。直前の保存から再開してください。",
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_sandbox_samples_meet_order_quantity_and_delivery_replays() {
        use chemifacta_lab::{Operation::*, Selection};
        let mut lab = Session::new(crate::scenario::SANDBOX_LAB_ID, 123).unwrap();
        for sample in [
            "unknown-a",
            "unknown-b",
            "unknown-c",
            "unknown-d",
            "unknown-e",
            "unknown-f",
            "unknown-g",
        ] {
            for op in [
                Mix {
                    vessel: sample.into(),
                },
                Evaporate {
                    vessel: sample.into(),
                    water_kg: 0.905,
                },
                Filter {
                    from: sample.into(),
                    filtrate: "filtrate".into(),
                    paper: "gypsum-paper".into(),
                },
                Evaporate {
                    vessel: "filtrate".into(),
                    water_kg: 0.02,
                },
                FilterWet {
                    from: "filtrate".into(),
                    filtrate: "beaker".into(),
                    paper: "paper".into(),
                    retained_liquid_fraction: 0.05,
                },
                WashCrystals {
                    paper: "paper".into(),
                    wash: "saturated-brine".into(),
                    waste: "waste".into(),
                    wash_water_kg: 0.004,
                    displacement_fraction: 0.98,
                },
                Dry {
                    vessel: "paper".into(),
                },
                Mix {
                    vessel: "paper".into(),
                },
                Transfer {
                    from: "paper".into(),
                    to: "test-c".into(),
                    fraction: 1.0,
                    selection: Selection::Suspension,
                },
            ] {
                lab.execute(op).unwrap();
            }
        }
        let mut state = State::new(123).unwrap();
        state.economy.accept_order("salt").unwrap();
        let report = state
            .economy
            .submit_order("salt", lab.vessel("test-c").unwrap())
            .unwrap();
        assert!(report.inspection.passed);
        assert!(report.inspection.mass_kg.value >= 0.05);
        assert_eq!(report.credited_funds, 1200);
        let consumed = lab.delivery_candidate("test-c").unwrap();
        assert!(
            consumed
                .vessel("test-c")
                .unwrap()
                .inventory
                .iter()
                .all(|n| n.mol == 0.0)
        );
        assert!(
            lab.vessel("test-c")
                .unwrap()
                .inventory
                .iter()
                .any(|n| n.mol > 0.0)
        );
        let archived = consumed.export().unwrap();
        assert_eq!(
            Session::from_json(&archived).unwrap().export().unwrap(),
            archived
        );
        for hidden in ["inventory", "analyte", "components", "__delivered__"] {
            assert!(!state.view().unwrap().to_string().contains(hidden));
        }
    }
}
