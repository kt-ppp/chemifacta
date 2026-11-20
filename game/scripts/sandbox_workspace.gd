extends Node
## Scene-independent clock. One daily transaction advances all four domains.
signal changed
const SAVE_PATH := "user://research-workspace.json"
var session: RefCounted
var active := false
var speed := 0
var elapsed_hours := 0.0
var last_error := ""
var pending_guide := false
## RT1b-2: sentences of research notices not shown yet (the top bar shows
## and clears them). Display only, not saved.
var research_notices: Array[String] = []
## Research takes days (RT1). Off only in tests that check the bench's and
## the tool panels' chemistry from before RT1 at once; the game never turns
## it off and it is not saved.
var research_time := true
const ResearchJobs = preload("res://scripts/research_jobs.gd")
const PANELS := ["recovery", "preheater", "sulfuric"]

func ensure_session() -> void:
	if session == null and ClassDB.class_exists("EconomySession"):
		session = ClassDB.instantiate("EconomySession")
		session.start(123)

func state() -> Dictionary:
	ensure_session()
	if session == null:
		return {"ok": false}
	var result: Dictionary = session.get_state()
	result["speed"] = speed
	return result

func start_new(seed: int = 123, institution_name: Variant = null) -> Dictionary:
	var candidate: RefCounted = ClassDB.instantiate("EconomySession")
	var result: Dictionary = candidate.start(seed)
	if not result.get("ok", false): return result
	if institution_name != null:
		result = candidate.set_institution_name(str(institution_name))
		if not result.get("ok", false): return result
	result = NotebookWorkspace.start_challenge(seed)
	if not result.get("ok", false): return result
	result = NotebookWorkspace.lab.load_scenario("sandbox-lab-v1", seed)
	if not result.get("ok", false): return result
	var world := WorldSession.new()
	result = world.generate_region(8141)
	if not result.get("ok", false): return result
	var transport: Dictionary = candidate.configure_transport(world)
	if not transport.get("ok", false): return transport
	RegionWorkspace.session = world
	RegionWorkspace.reset_region()
	RegionWorkspace.accept(result)
	# The player owns an empty lakeside plot. The old steady-state standard
	# layout remains a tool/fixture, and may be placed explicitly later.
	FacilityWorkspace.data = load("res://scripts/facility_data.gd").new()
	FacilityWorkspace.data.set_scale("LAB")
	session = candidate
	active = true
	speed = 0
	elapsed_hours = 0.0
	pending_guide = false
	NotebookWorkspace.intro_page = 3
	changed.emit()
	return {"ok": true}

func set_institution_name(value: String) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.set_institution_name(value)
	if result.get("ok", false): changed.emit()
	return result

func set_speed(value: int) -> Dictionary:
	if value not in [0, 1, 2, 4]: return {"ok": false}
	speed = value
	changed.emit()
	return {"ok": true}

func _process(delta: float) -> void:
	if not active or speed == 0: return
	elapsed_hours += delta * speed
	# Bound catch-up work without dropping accumulated simulation time.
	var count := 0
	while elapsed_hours >= 24.0 and count < 4:
		var result := advance_days(1)
		if not result.get("ok", false):
			last_error = str(result.get("error", {}).get("message", ""))
			speed = 0
			changed.emit()
			return
		elapsed_hours -= 24.0
		count += 1

func advance_days(days: int) -> Dictionary:
	if days < 0 or days > 3650: return {"ok": false}
	ensure_session()
	RegionWorkspace.ensure_data()
	for index in range(days):
		var data: RefCounted = FacilityWorkspace.ensure_data()
		# Re-solve after loading a layout; never substitute stale values. The
		# same native model is used even while another screen is visible.
		if data.process_session == null and not data.layout.units.is_empty():
			var process: RefCounted = ClassDB.instantiate("ProcessSession")
			var solved: Dictionary = process.solve_layout(JSON.stringify(data.layout), JSON.stringify(data.settings()))
			if solved.get("ok", false):
				data.accept_process(solved)
				data.process_session = process
		# The native boundary stages world, economy, freight and environment as
		# one transaction. Do not independently tick the same physical lake.
		var tick: Dictionary = session.call("advance_regional_day", RegionWorkspace.session, data.process_session, data.layout.units.size())
		if not tick.get("ok", false): return tick
		RegionWorkspace.refresh_view()
		NotebookWorkspace.day = int(state().day)
		NotebookWorkspace.ensure_sessions()
		var measured: Dictionary = session.call("record_factory_recovery", NotebookWorkspace.notebook)
		if not measured.get("ok", false): return measured
		# CH1b/CH1c-2: the lead-chamber works' production days, as R1's
		# factory readouts (prediction bases, not pilot evidence).
		var acid: Dictionary = session.call("record_factory_acid", NotebookWorkspace.notebook)
		if not acid.get("ok", false): return acid
		# RT1b-2: finished research work reaches the notebook, the bench and
		# the tool panels on the day it ends.
		var researched := research_after()
		if not researched.get("ok", false): return researched
	changed.emit()
	return {"ok": true, "state": state()}

## A region's factories, warehouse, market and merchant (W3); -1 is the
## shown region (「表示中の地域」).
func regional_state(region: int = -1) -> Dictionary:
	ensure_session()
	if session == null or not session.has_method("get_regional_state_known_in"): return {}
	return session.call("get_regional_state_known_in", RegionWorkspace.region if region < 0 else region)

## `intake` is the logistics node of the chosen water intake (OPS1);
## -1 takes the site's default intake.
func quote_factory_conditions(candidate: int, method: String, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1, purification: Variant = null) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	var purification_json := "" if purification == null else JSON.stringify(purification)
	return session.call("quote_factory_purification_in", RegionWorkspace.session, RegionWorkspace.region, candidate, method, JSON.stringify(conditions), purification_json, capacity_factor, NotebookWorkspace.notebook, intake)

func build_factory_conditions(candidate: int, method: String, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1, purification: Variant = null) -> Dictionary:
	var purification_json := "" if purification == null else JSON.stringify(purification)
	var result: Dictionary = session.call("build_factory_purification_in", RegionWorkspace.session, RegionWorkspace.region, candidate, method, JSON.stringify(conditions), purification_json, capacity_factor, intake)
	if result.get("ok", false):
		RegionWorkspace.refresh_view()
		changed.emit()
	return result

## CH1c-2: a lead-chamber works at `candidate` of the shown region, for the
## pilot-basis `conditions` (CH1c-1's pilot conditions); the estimate is the
## player's records'.
func quote_lead_chamber(candidate: int, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return session.call("quote_lead_chamber_in", RegionWorkspace.session, RegionWorkspace.region, candidate, JSON.stringify(conditions), capacity_factor, NotebookWorkspace.notebook, intake)

func build_lead_chamber(candidate: int, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1) -> Dictionary:
	var result: Dictionary = session.call("build_lead_chamber_in", RegionWorkspace.session, RegionWorkspace.region, candidate, JSON.stringify(conditions), capacity_factor, intake)
	if result.get("ok", false):
		RegionWorkspace.refresh_view()
		changed.emit()
	return result

## CH1c-2: the shown region's lead-chamber sites (costs from the records).
func compare_lead_chamber_sites(conditions: Dictionary, capacity_factor: float = 1.0) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return session.call("compare_lead_chamber_sites_in", RegionWorkspace.session, RegionWorkspace.region, JSON.stringify(conditions), capacity_factor, NotebookWorkspace.notebook)

## SALT1c: saltworks site comparison, construction quote, and construction.
func compare_saltworks_sites(conditions: Dictionary) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return session.call("compare_saltworks_sites_in", RegionWorkspace.session, RegionWorkspace.region, JSON.stringify(conditions))

func quote_saltworks(candidate: int, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return session.call("quote_saltworks_in", RegionWorkspace.session, RegionWorkspace.region, candidate, JSON.stringify(conditions), capacity_factor, intake)

func build_saltworks(candidate: int, conditions: Dictionary, capacity_factor: float = 1.0, intake: int = -1) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("build_saltworks_in", RegionWorkspace.session, RegionWorkspace.region, candidate, JSON.stringify(conditions), capacity_factor, intake)
	if result.get("ok", false):
		RegionWorkspace.refresh_view()
		changed.emit()
	return result

## CH1c-2.1: sets the soda comparison `industry` (an IndustrySession) to the
## freight network of the shown region: the public map and the lines built.
func synchronize_comparison_transport(industry: RefCounted) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return industry.call("synchronize_transport", session, RegionWorkspace.session, RegionWorkspace.region)

## OPS1 「休止」 / 「再開」 of a factory of `region` (its crew is disbanded or
## reassembled; the native planet keeps the rule).
func pause_factory(region: int, factory: int) -> Dictionary:
	return _factory_command("pause_factory_in", region, factory)

func resume_factory(region: int, factory: int) -> Dictionary:
	return _factory_command("resume_factory_in", region, factory)

func _factory_command(method: String, region: int, factory: int) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call(method, RegionWorkspace.session, region, factory)
	if result.get("ok", false):
		changed.emit()
	return result

func quote_factory(candidate: int, method: String, recovery: float, capacity_factor: float = 1.0) -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	return session.call("quote_factory_scaled_in", RegionWorkspace.session, RegionWorkspace.region, candidate, method, recovery, capacity_factor)

func build_factory(candidate: int, method: String, recovery: float, capacity_factor: float = 1.0) -> Dictionary:
	var result: Dictionary = session.call("build_factory_scaled_in", RegionWorkspace.session, RegionWorkspace.region, candidate, method, recovery, capacity_factor)
	if result.get("ok", false):
		RegionWorkspace.refresh_view()
		changed.emit()
	return result

func environment_view(mode: String) -> Dictionary:
	ensure_session()
	if session == null or not session.has_method("environment_view_in"): return {}
	return session.call("environment_view_in", RegionWorkspace.region, mode)

## Sale at the shown region's city: market (exported false) or merchant.
func quote_sale(component: String, exported: bool, region: int = -1) -> Dictionary:
	ensure_session()
	return session.call("export_quote_component_in" if exported else "market_quote_component_in", RegionWorkspace.region if region < 0 else region, component)

func sell(component: String, exported: bool, region: int = -1) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.call("sell_export_component_in" if exported else "sell_market_component_in", RegionWorkspace.region if region < 0 else region, component)
	changed.emit()
	return result

func accept_order(id: String) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.accept_order(id)
	changed.emit()
	return result

func borrow_loan(kind: String) -> Dictionary:
	var result: Dictionary = session.call("borrow_loan", kind)
	changed.emit()
	return result

func repay_loan(kind: String) -> Dictionary:
	var result: Dictionary = session.call("repay_loan", kind)
	changed.emit()
	return result

func decline_order(id: String) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.decline_order(id)
	changed.emit()
	return result

## P4a: an order is delivered from the warehouse of the region of its city
## (whatever region is shown), or from a bench vessel for region 1's city only
## (the central laboratory is in region 1; W3 rule).
func submit_order(id: String, vessel: String) -> Dictionary:
	ensure_session()
	NotebookWorkspace.ensure_sessions()
	var order := order_by_id(id)
	var where := int(order.get("region", 1)) if not order.is_empty() else RegionWorkspace.region
	if vessel == "warehouse" and str(order.get("state", "")) == "accepted" and not warehouse_meets(order):
		return {"ok": false, "error": {"kind": "order_region", "order_region": where, "message": wrong_region_text(where)}}
		# RT1b-2: material on the bench is delivered from the bench session, so a
	# specimen in research custody comes back first (refused while in use).
	if vessel != "warehouse":
		var back := research_checkout()
		if not back.get("ok", false):
			back["error"]["message"] = ResearchJobs.refusal_text(back)
			return back
	var result: Dictionary = session.call("submit_order_in", id, NotebookWorkspace.lab, vessel, where)
	if not result.get("ok", false) and str(result.get("error", {}).get("kind", "")) == "order_region":
		result.error["message"] = wrong_region_text(int(result.error.get("order_region", 1)))
	changed.emit()
	return result

## 「この発注は {都市名} で納めます。品物を {地域名} の倉庫へ送ってから納めてください。」
func wrong_region_text(where: int) -> String:
	return tr("orders.submit.wrong_region") % [RegionWorkspace.city_name(where), RegionWorkspace.region_name(where)]

func order_by_id(id: Variant) -> Dictionary:
	for order: Dictionary in state().get("orders", []):
		if str(order.get("id", "")) == str(id):
			return order
	return {}

## The order city's warehouse holds the ordered material in the ordered
## quantity. Purity is left to the inspection (the warehouse lists no purity).
func warehouse_meets(order: Dictionary) -> bool:
	for lot: Dictionary in regional_state(int(order.get("region", 1))).get("warehouse", []):
		if str(lot.get("component", "")) == str(order.get("component", "")) and float(lot.get("mass_kg", 0.0)) >= float(order.get("minimum_mass_kg", 0.0)):
			return true
	return false

func delivery_sources(order_id: Variant) -> Array:
	var sources: Array = []
	var order := order_by_id(order_id)
	var where := int(order.get("region", 1)) if not order.is_empty() else RegionWorkspace.region
	if not regional_state(where).get("warehouse", []).is_empty():
		# 「倉庫（{地域名}）」 — the warehouse of the order's region (P4a).
		sources.append({"id": "warehouse", "label": tr("sandbox_workspace.delivery_sources.label") % RegionWorkspace.region_name(where)})
	if where != 1:
		return sources
	NotebookWorkspace.ensure_sessions()
	var lab: Dictionary = NotebookWorkspace.lab.get_player_state()
	for vessel: Dictionary in lab.get("vessels", []):
		if vessel.role != "reagent" or vessel.id == "unknown-a":
			sources.append({"id": vessel.id, "label": vessel.label})
	return sources

func perform_lab(operation: Dictionary) -> Dictionary:
	if not active: return NotebookWorkspace.lab.execute_json(JSON.stringify(operation))
	var source: String = str(operation.get("Transfer", operation.get("WeighAdd", {})).get("from", ""))
	if not operation.has("WashCrystals") and source not in ["water", "saturated-brine", "sodium-carbonate", "sodium-hydroxide", "barium-chloride", "silver-nitrate"]:
		return NotebookWorkspace.lab.execute_json(JSON.stringify(operation))
	var result: Dictionary = session.execute_lab(NotebookWorkspace.lab, JSON.stringify(operation))
	changed.emit()
	return result

func construction(scale: String) -> Dictionary:
	if not active: return {"ok": true}
	var result: Dictionary = session.charge_construction(scale)
	changed.emit()
	return result

func equipment_change(before: RefCounted, after: RefCounted) -> Dictionary:
	if not active: return {"ok": true}
	var result: Dictionary = session.charge_equipment_change(JSON.stringify(_dimensions(before)), JSON.stringify(_dimensions(after)))
	changed.emit()
	return result

func _dimensions(data: RefCounted) -> Array:
	var result: Array = []
	var length: float = data.Conditions.LENGTH[data.settings().scale]
	for unit: Dictionary in data.layout.units:
		var settings: Dictionary = data.unit_settings(unit.id)
		var diameter: float = sqrt(float(settings.area_m2) * 4.0 / PI) if settings.has("area_m2") else length
		result.append([diameter, length])
	return result

func survey(position: Vector2) -> Dictionary:
	RegionWorkspace.ensure_data()
	if not active: return RegionWorkspace.session.request_survey(roundi(position.x), roundi(position.y))
	var result: Dictionary = session.call("request_regional_survey_in", RegionWorkspace.session, RegionWorkspace.region, roundi(position.x), roundi(position.y))
	if not result.get("ok", false): return result
	changed.emit()
	return result

## Planet (W2). Every command runs on the native planet World, which advances
## all established regions together in advance_days whatever screen is shown.
func planet_state() -> Dictionary:
	ensure_session()
	RegionWorkspace.ensure_data()
	if session == null or not session.has_method("planet_state"): return {"ok": false}
	return session.call("planet_state", RegionWorkspace.session)

func send_expedition(region: int) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("send_expedition", RegionWorkspace.session, region)
	changed.emit()
	return result

func establish_base(region: int, kind: String) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("establish_base", RegionWorkspace.session, region, kind)
	changed.emit()
	return result

func quote_shipment(from: int, to: int, mode: String, source: String, kg: float) -> Dictionary:
	RegionWorkspace.ensure_data()
	return session.call("quote_shipment", RegionWorkspace.session, from, to, mode, source, kg)

func send_shipment(from: int, to: int, mode: String, source: String, kg: float) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("send_shipment", RegionWorkspace.session, from, to, mode, source, kg)
	changed.emit()
	return result

func set_displayed_region(region: int) -> Dictionary:
	ensure_session()
	return session.call("set_displayed_region", region)

func planet_audit() -> Dictionary:
	RegionWorkspace.ensure_data()
	return session.call("planet_audit", RegionWorkspace.session)

## 研究ノートの「現地の記録」: expedition reports as codes (W3).
func field_records() -> Array:
	ensure_session()
	if not active or session == null or not session.has_method("field_records"): return []
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("field_records", RegionWorkspace.session)
	return result.get("records", []) if result.get("ok", false) else []

func has_save() -> bool:
	return FileAccess.file_exists(SAVE_PATH)

func save_workspace() -> Dictionary:
	return NotebookWorkspace.save_workspace()

func load_workspace() -> Dictionary:
	return NotebookWorkspace.load_workspace()


## RT1b-2 research work (docs/design/rt1c-screens.md). The native queue holds
## the state; these helpers keep the notebook, the bench mirror and the tool
## panels in step after every command and day.
func research_state() -> Dictionary:
	ensure_session()
	if session == null or not session.has_method("research_state"): return {"ok": false}
	return session.research_state()


func research_command(command: String, laboratory: int, target: int, position: int = 0) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.research_command(command, laboratory, target, position)
	if result.get("ok", false):
		research_after()
	changed.emit()
	return result


## The bench's specimen in research custody (moving it there first).
func research_specimen(lab: RefCounted = null) -> Dictionary:
	NotebookWorkspace.ensure_sessions()
	if lab == null: lab = NotebookWorkspace.lab
	if lab == null: return {"ok": false}
	var current := int(lab.research_specimen())
	if current > 0: return {"ok": true, "specimen": current}
	return session.research_deposit(lab)


## The draft with the bench's specimen (sample vessels given in `samples`).
func _bench_draft(draft: Dictionary, lab: RefCounted = null) -> Dictionary:
	var specimen := research_specimen(lab)
	if not specimen.get("ok", false): return specimen
	var complete := draft.duplicate(true)
	complete["specimens"] = [int(specimen.specimen)]
	return {"ok": true, "draft": complete}


func research_estimate(draft: Dictionary, lab: RefCounted = null) -> Dictionary:
	ensure_session()
	var complete := _bench_draft(draft, lab)
	if not complete.get("ok", false): return complete
	return session.research_estimate(JSON.stringify(complete.draft))


func research_enqueue(draft: Dictionary, lab: RefCounted = null) -> Dictionary:
	ensure_session()
	var complete := _bench_draft(draft, lab)
	if not complete.get("ok", false): return complete
	var result: Dictionary = session.research_enqueue(JSON.stringify(complete.draft))
	if result.get("ok", false):
		research_after()
	changed.emit()
	return result


## Hand the bench's specimen back from research (to deliver an order).
func research_checkout() -> Dictionary:
	ensure_session()
	NotebookWorkspace.ensure_sessions()
	if NotebookWorkspace.lab == null or int(NotebookWorkspace.lab.research_specimen()) == 0:
		return {"ok": true}
	var result: Dictionary = session.research_checkout(NotebookWorkspace.lab)
	changed.emit()
	return result


func panel_session(panel: String) -> RefCounted:
	match panel:
		"recovery": return NotebookWorkspace.ensure_recovery()
		"preheater": return NotebookWorkspace.ensure_preheater()
		"sulfuric": return NotebookWorkspace.ensure_sulfuric()
	return null


## Panel work: `stages` are the panel's exports after each stage (the panel
## has already been put back to `before`).
func research_estimate_panel(panel: String, before: String, stages: Array) -> Dictionary:
	ensure_session()
	return session.research_estimate_panel(panel, 1, before, JSON.stringify(stages))


func research_request_panel(panel: String, before: String, stages: Array, action: String) -> Dictionary:
	ensure_session()
	var result: Dictionary = session.research_request_panel(panel, 1, before, JSON.stringify(stages), action)
	if result.get("ok", false):
		research_after()
	changed.emit()
	return result


func research_panel_state(panel: String) -> Dictionary:
	ensure_session()
	if session == null or not session.has_method("research_panel_state"): return {"ok": false}
	return session.research_panel_state(panel)


## After any research command or day: started work keeps its place among the
## notebook's events, finished bench work is written into the notebook and
## shown on the bench, panels get their results, notices are collected.
func research_after() -> Dictionary:
	if session == null or not session.has_method("research_publish"): return {"ok": true}
	NotebookWorkspace.ensure_sessions()
	var published: Dictionary = session.research_publish(NotebookWorkspace.notebook)
	if not published.get("ok", false): return published
	var synced: Dictionary = session.research_sync_view(NotebookWorkspace.lab)
	if not synced.get("ok", false): return synced
	# RT1b-3: the other benches' copies show their finished work too.
	for key: String in NotebookWorkspace.bench_views.keys():
		var view: RefCounted = NotebookWorkspace.bench_views[key]
		if int(view.research_specimen()) > 0:
			var shown: Dictionary = session.research_sync_view(view)
			if not shown.get("ok", false): NotebookWorkspace.bench_views.erase(key)
	for panel: String in PANELS:
		var delivery: Dictionary = session.research_delivery(panel)
		if int(delivery.get("job", 0)) == 0: continue
		var target := panel_session(panel)
		if str(target.export_json()) != str(delivery.before):
			return {"ok": false, "error": {"message": str(TranslationServer.translate("sandbox_bar.invoke.message"))}}
		if delivery.after != null:
			var restored: Dictionary = target.restore_json(str(delivery.after), NotebookWorkspace.notebook)
			if not restored.get("ok", false): return restored
		var confirmed: Dictionary = session.research_confirm_delivery(int(delivery.job), str(target.export_json()))
		if not confirmed.get("ok", false): return confirmed
	var notices: Dictionary = session.research_notices()
	if notices.get("ok", false) and not notices.get("notices", []).is_empty():
		research_notices.append_array(ResearchJobs.notice_lines(notices.notices, research_state()))
	return {"ok": true}
