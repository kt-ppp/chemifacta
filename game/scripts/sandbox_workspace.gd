extends Node
## Scene-independent clock. One daily transaction advances all four domains.
signal changed
const SAVE_PATH := "user://research-workspace.json"
var session: RefCounted
var active := false
var speed := 0
var elapsed_hours := 0.0
var last_error := ""
## RT1b-2: sentences of research notices not shown yet (the top bar shows
## and clears them). Display only, not saved.
var research_notices: Array[String] = []
## PH1d: the goods last left in the warehouse for their quality.
var _great_work_rejected: Array[String] = []
## Research takes days (RT1). Off only in tests that check the bench's and
## the tool panels' chemistry from before RT1 at once; the game never turns
## it off and it is not saved.
var research_time := true
## UI3 (docs/design/ui3-background-compute.md): the day, the site comparison
## and the construction quotes are calculated off the main thread, the
## screens waiting every frame (the same calculation: the results are bit
## for bit those of the synchronous path). Test scripts (a scripted
## SceneTree) start with it off so their checks read results at once; the
## UI3 checks turn it on. Not saved.
var background_compute := true
## A day is being calculated (`start_day`): world-changing commands are
## refused with the notice until it is committed.
var advancing := false
## Days asked for by a screen (「1 日進める」) and the callback when they are
## done (UI3); the clock's days are not counted here.
var _requested_days := 0
var _requested_done := Callable()
var _day_started_ms := 0
## 「日を進めています…」 shows only for a day longer than this (no flicker;
## the UI3 checks and captures set 0).
var advancing_shown_after_ms := 300
var advancing_shown := false
## Checks and captures only: the calculated day is not taken yet (the screen
## stays as while it is calculated). Never set by the game.
var hold_day := false
## Checks and captures only: the prepared requests are not taken yet (the
## screens stay as while they are prepared). Never set by the game.
var hold_requests := false
var _local_quote := 0
var _local_quotes: Dictionary = {}
## UI3: a bench request whose start is prepared off the main thread, and
## the callback for its result.
var research_requesting := false
var _bench_requesting := false
var _request_done := Callable()
## [panel session, callback] of the panels' experiments off the main thread.
var _panel_works: Array = []
signal advancing_changed
## A notice was added to `research_notices` without the world changing.
signal notices_changed
const ResearchJobs = preload("res://scripts/research_jobs.gd")
const Loading = preload("res://scripts/loading_screen.gd")
const PANELS := ["recovery", "preheater", "sulfuric", "metallurgy", "ceramics", "fertilizer", "soap", "elec", "organic", "chlor-alkali", "dyeing", "high-pressure", "rubber", "resin", "cellulose", "fermentation", "pharma", "food", "nitric", "petroleum", "coal-gas", "air-separation", "coke-oven-gas", "lead-acid", "dry-cell", "nickel", "photo", "silicon", "aluminium", "radiation", "cuprous", "pot-materials", "provisions"]

func _ready() -> void:
	var tree := get_tree()
	background_compute = tree == null or tree.get_script() == null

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

## PERF4: `state()`'s `day`, `funds`, `today_balance`, `arrears_total` and `speed` only,
## for the top bar every screen shows (the whole state costs much more).
func bar_state() -> Dictionary:
	ensure_session()
	if session == null:
		return {"ok": false}
	var result: Dictionary = session.bar_state()
	result["speed"] = speed
	return result

## `phase_limits` (PH1c): the great works' phases limit what the society opens
## (regions, researchers, orders). The title screen's new game turns it on.
func start_new(seed: int = 123, institution_name: Variant = null, region_seed: int = 8141, phase_limits: bool = false) -> Dictionary:
	var begun := begin_new(seed, institution_name, region_seed, phase_limits)
	if not begun.get("ok", false): return begun
	for stage: Dictionary in begun.stages:
		var result: Dictionary = (stage.run as Callable).call()
		if not result.get("ok", false): return result
	return {"ok": true}

## UI4 (docs/design/ui4-progress-bars.md 2.3): `start_new` in stages, so a loading
## screen can say what is done and how far. `begin_new` starts the candidate
## economy with its name (quick; a wrong name is refused here, before anything is
## shown) and returns `{ok, stages: [{key, run}]}`; running every stage in order
## is exactly `start_new` (the same calls, the same world, the same save).
## Nothing of the game is replaced before the last stage commits it.
func begin_new(seed: int = 123, institution_name: Variant = null, region_seed: int = 8141, phase_limits: bool = false) -> Dictionary:
	var refused := refuse_while_advancing()
	if not refused.is_empty(): return refused
	var candidate: RefCounted = ClassDB.instantiate("EconomySession")
	var result: Dictionary = candidate.start(seed)
	if not result.get("ok", false): return result
	if institution_name != null:
		result = candidate.set_institution_name(str(institution_name))
		if not result.get("ok", false): return result
	var plan := {"world": null}
	return {"ok": true, "stages": [
		{"key": "institution", "run": func() -> Dictionary:
			var challenge: Dictionary = NotebookWorkspace.start_challenge(seed)
			if not challenge.get("ok", false): return challenge
			return NotebookWorkspace.lab.load_scenario("sandbox-lab-v1", seed)},
		{"key": "region", "run": func() -> Dictionary:
			var world := WorldSession.new()
			var generated: Dictionary = world.generate_region(region_seed)
			if not generated.get("ok", false): return generated
			plan.world = world
			plan["generated"] = generated
			return generated},
		{"key": "transport", "run": func() -> Dictionary:
			var world: WorldSession = plan.world
			var transport: Dictionary = candidate.configure_transport(world)
			if not transport.get("ok", false): return transport
			if phase_limits:
				var limited: Dictionary = candidate.start_society_limits(world)
				if not limited.get("ok", false): return limited
			return _commit_new(candidate, world, plan.generated)},
	]}

func _commit_new(candidate: RefCounted, world: WorldSession, generated: Dictionary) -> Dictionary:
	cancel_requests()
	RegionWorkspace.session = world
	RegionWorkspace.reset_region()
	RegionWorkspace.accept(generated)
	# The player owns an empty lakeside plot. The old steady-state standard
	# layout remains a tool/fixture, and may be placed explicitly later.
	FacilityWorkspace.data = load("res://scripts/facility_data.gd").new()
	FacilityWorkspace.data.set_scale("LAB")
	session = candidate
	active = true
	_great_work_rejected.clear()
	speed = 0
	elapsed_hours = 0.0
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
	if not active: return
	# UI4: a game saved with its clock running waits behind the loading screen.
	if Loading.busy: return
	_notice_refusals()
	if speed != 0: elapsed_hours += delta * speed
	if _bench_requesting and not hold_requests: _poll_request()
	if not _panel_works.is_empty() and not advancing and not hold_requests: _poll_panel_works()
	if advancing:
		_poll_day()
		return
	# The request is made on the day it was asked on.
	if research_requesting: return
	if background_compute:
		# UI3: one day at a time off the main thread; the clock keeps its
		# time while a day is calculated (the speed buttons work meanwhile).
		if _requested_days > 0:
			_start_next_day()
		elif speed != 0 and elapsed_hours >= 24.0:
			_start_next_day()
		return
	if speed == 0: return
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
	var refused := refuse_while_advancing()
	if not refused.is_empty(): return refused
	ensure_session()
	RegionWorkspace.ensure_data()
	for index in range(days):
		var data := _day_data()
		# The native boundary stages world, economy, freight and environment as
		# one transaction. Do not independently tick the same physical lake.
		var tick: Dictionary = session.call("advance_regional_day", RegionWorkspace.session, data.process_session, data.layout.units.size())
		var after := _after_day(tick)
		if not after.get("ok", false): return after
	changed.emit()
	return {"ok": true, "state": state()}

## The facility's pilot for the day. Re-solve after loading a layout; never
## substitute stale values. The same native model is used even while another
## screen is visible.
func _day_data() -> RefCounted:
	var data: RefCounted = FacilityWorkspace.ensure_data()
	if data.process_session == null and not data.layout.units.is_empty():
		var process: RefCounted = ClassDB.instantiate("ProcessSession")
		var solved: Dictionary = process.solve_layout(JSON.stringify(data.layout), JSON.stringify(data.settings()))
		if solved.get("ok", false):
			data.accept_process(solved)
			data.process_session = process
	return data

## What follows a committed day (`tick`, the native day's result), whether it
## was calculated here or off the main thread.
func _after_day(tick: Dictionary) -> Dictionary:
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
	great_works_after(tick)
	# RT1b-2: finished research work reaches the notebook, the bench and
	# the tool panels on the day it ends.
	return research_after()

## PH1d: the notices of the great works' day, and the card of a new phase.
## A good left in the warehouse for its quality is told once, until it goes.
func great_works_after(tick: Dictionary) -> void:
	var day: Dictionary = tick.get("great_works", {})
	var words: Script = load("res://scripts/great_works_text.gd")
	var arrived := {}
	for shipment: Dictionary in day.get("arrived", []):
		var key := [str(shipment.work), str(shipment.item)]
		arrived[key] = float(arrived.get(key, 0.0)) + float(shipment.kg)
	for key: Array in arrived:
		research_notices.append(str(TranslationServer.translate("great_work.notice.arrived")) % [
			words.work_name(key[0]), words.item_name(key[1]), words.amount(arrived[key])])
	var rejected: Array[String] = []
	for row: Dictionary in day.get("rejected", []):
		var mark := "%s/%s" % [row.work, row.item]
		rejected.append(mark)
		if not mark in _great_work_rejected:
			research_notices.append(str(TranslationServer.translate("great_work.notice.rejected")) % [
				words.item_name(str(row.item)), words.quality(str(row.item), row.min_fraction)])
	_great_work_rejected = rejected
	var bar: Script = load("res://scripts/sandbox_bar.gd")
	for row: Dictionary in day.get("installments", []):
		research_notices.append(str(TranslationServer.translate("great_work.notice.installment")) % [
			words.work_name(str(row.work)), bar.grouped(str(int(row.silver)))])
	for work: Dictionary in day.get("completed", []):
		research_notices.append(str(TranslationServer.translate("great_work.notice.completed")) % [
			words.work_name(str(work.key)), bar.grouped(str(int(work.reward)))])
	if day.get("phase") != null:
		show_phase_card(int(day.phase))

func show_phase_card(phase: int) -> void:
	var data: Dictionary = session.call("great_works", RegionWorkspace.session, null)
	if not data.get("ok", false): return
	var old := get_node_or_null("GreatWorkPhaseCard")
	if old != null:
		remove_child(old)
		old.queue_free()
	var card: CanvasLayer = load("res://scripts/great_work_advance_card.gd").new()
	card.build(data, phase)
	add_child(card)

## UI3: advance `days` days off the main thread, one after another;
## `done` receives the last day's result (or the first error). Refused (with
## the notice) while a day is being calculated.
func request_days(days: int, done: Callable = Callable()) -> Dictionary:
	if days < 1 or days > 3650: return {"ok": false}
	var refused := refuse_while_advancing()
	if not refused.is_empty(): return refused
	ensure_session()
	RegionWorkspace.ensure_data()
	_requested_days = days
	_requested_done = done
	_start_next_day()
	return {"ok": true, "pending": true}

func _start_next_day() -> void:
	var data := _day_data()
	var begun: Dictionary = session.call("start_advance_regional_day", RegionWorkspace.session, data.process_session, data.layout.units.size())
	if not begun.get("ok", false):
		_day_finished(begun)
		return
	advancing = true
	_day_started_ms = Time.get_ticks_msec()

func _poll_day() -> void:
	# A day still calculated (or held by a check): the label after its delay.
	var tick: Dictionary = {"pending": true} if hold_day else session.call("poll_advance_regional_day")
	if tick.get("pending", false):
		if not advancing_shown and Time.get_ticks_msec() - _day_started_ms >= advancing_shown_after_ms:
			advancing_shown = true
			advancing_changed.emit()
		return
	advancing = false
	if advancing_shown:
		advancing_shown = false
		advancing_changed.emit()
	_day_finished(_after_day(tick))

func _day_finished(result: Dictionary) -> void:
	advancing = false
	var requested := _requested_days > 0
	if requested: _requested_days -= 1
	elif result.get("ok", false): elapsed_hours -= 24.0
	if not result.get("ok", false):
		if requested:
			_requested_days = 0
		else:
			last_error = str(result.get("error", {}).get("message", ""))
			speed = 0
	changed.emit()
	if requested and (_requested_days == 0 or not result.get("ok", false)):
		var done := _requested_done
		_requested_done = Callable()
		if done.is_valid(): done.call(result if not result.get("ok", false) else {"ok": true, "state": state()})

## UI3: while a day is being calculated, a world-changing command is refused
## with 「日を進めている間は、この操作はできません。」 in the notice (the native
## commands refuse by themselves; this covers saving, loading, a new game
## and the days a screen asks for). {} when the command may go on.
func refuse_while_advancing() -> Dictionary:
	if not advancing: return {}
	_show_refusal()
	return {"ok": false, "error": {"kind": "advancing", "message": str(TranslationServer.translate("RUST_ECONOMY_ERROR_ADVANCING"))}}

func _notice_refusals() -> void:
	if session == null or not session.has_method("take_refused"): return
	if int(session.take_refused()) > 0: _show_refusal()

func _show_refusal() -> void:
	var line := str(TranslationServer.translate("RUST_ECONOMY_ERROR_ADVANCING"))
	if not research_notices.has(line): research_notices.append(line)
	# Only the notice changes (not `changed`: the world did not).
	notices_changed.emit()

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

## UI3: a construction quote request of the shown region: `kind`
## (factory_conditions / lead_chamber / saltworks) and the arguments of the
## synchronous call (`quote_factory_conditions` etc.).
func quote(request: Dictionary) -> Dictionary:
	match str(request.get("kind", "")):
		"factory_conditions": return callv("quote_factory_conditions", request.args)
		"lead_chamber": return callv("quote_lead_chamber", request.args)
		"saltworks": return callv("quote_saltworks", request.args)
	return {"ok": false}

## UI3: `quote(request)` off the main thread: a ticket for `poll_quote`.
func start_quote(request: Dictionary) -> int:
	ensure_session()
	RegionWorkspace.ensure_data()
	var args: Array = request.get("args", [])
	var begun: Dictionary = {"ok": false}
	match str(request.get("kind", "")):
		"factory_conditions":
			var purification_json := "" if args[5] == null else JSON.stringify(args[5])
			begun = session.call("start_quote_factory_purification_in", RegionWorkspace.session, RegionWorkspace.region, args[0], args[1], JSON.stringify(args[2]), purification_json, args[3], NotebookWorkspace.notebook, args[4])
		"lead_chamber":
			begun = session.call("start_quote_lead_chamber_in", RegionWorkspace.session, RegionWorkspace.region, args[0], JSON.stringify(args[1]), args[2], NotebookWorkspace.notebook, args[3])
		"saltworks":
			begun = session.call("start_quote_saltworks_in", RegionWorkspace.session, RegionWorkspace.region, args[0], JSON.stringify(args[1]), args[2], args[3])
	if begun.get("ok", false): return int(begun.ticket)
	# Not started (no thread): its poll returns the failure.
	_local_quote += 1
	_local_quotes[-_local_quote] = begun
	return -_local_quote

func poll_quote(ticket: int) -> Dictionary:
	if ticket < 0:
		var failed: Dictionary = _local_quotes.get(ticket, {"ok": false})
		_local_quotes.erase(ticket)
		return failed
	return session.call("poll_quote", ticket)

func discard_quote(ticket: int) -> void:
	if ticket < 0:
		_local_quotes.erase(ticket)
		return
	if session != null: session.call("discard_quote", ticket)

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

## LOG1: standing shipments between regions.
func add_standing_shipment(from: int, to: int, mode: String, source: String, rule: String, kg: float) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("add_standing_shipment", RegionWorkspace.session, from, to, mode, source, rule, kg)
	changed.emit()
	return result

func set_standing_paused(id: int, paused: bool) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("set_standing_paused", RegionWorkspace.session, id, paused)
	changed.emit()
	return result

func remove_standing_shipment(id: int) -> Dictionary:
	RegionWorkspace.ensure_data()
	var result: Dictionary = session.call("remove_standing_shipment", RegionWorkspace.session, id)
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

## RES2b 研究ノートの「現地の記録」: the journeys of the samples of the other
## regions (days and freight, as numbers).
func remote_sample_trips() -> Array:
	ensure_session()
	if not active or session == null or not session.has_method("remote_sample_trips"): return []
	var result: Dictionary = session.call("remote_sample_trips")
	return result.get("samples", []) if result.get("ok", false) else []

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


## UI3: `research_estimate` off the main thread; `poll_research_estimate`
## returns its result (a newer estimate replaces one still calculated).
func start_research_estimate(draft: Dictionary, lab: RefCounted = null) -> Dictionary:
	ensure_session()
	var complete := _bench_draft(draft, lab)
	if not complete.get("ok", false): return complete
	return session.start_research_estimate(JSON.stringify(complete.draft))


func poll_research_estimate() -> Dictionary:
	return session.poll_research_estimate()


## UI3: `research_enqueue` with its start prepared off the main thread;
## `done` receives exactly `research_enqueue`'s result. Refused while a day
## is calculated; no day starts while it is prepared.
func start_research_enqueue(draft: Dictionary, lab: RefCounted, done: Callable) -> Dictionary:
	ensure_session()
	var refused := refuse_while_advancing()
	if not refused.is_empty(): return refused
	if _bench_requesting: return {"ok": false}
	var complete := _bench_draft(draft, lab)
	if not complete.get("ok", false): return complete
	var begun: Dictionary = session.start_research_enqueue(JSON.stringify(complete.draft))
	if not begun.get("ok", false): return begun
	_bench_requesting = true
	research_requesting = true
	_request_done = done
	return {"ok": true, "pending": true}


## UI3: a tool panel's experiment carried out off the main thread
## (research_panel_work.gd `start_request`); `finish` receives the panel's
## `poll_work` result once (never while a day is being calculated: the
## request it makes changes the world). No day starts meanwhile.
func watch_panel_work(target: RefCounted, finish: Callable) -> void:
	_panel_works.append([target, finish])
	research_requesting = true


func _poll_panel_works() -> void:
	for entry: Array in _panel_works.duplicate():
		var worked: Dictionary = entry[0].poll_work()
		if worked.get("pending", false): continue
		_panel_works.erase(entry)
		entry[1].call(worked)
	research_requesting = _bench_requesting or not _panel_works.is_empty()


## UI3: the requests still prepared off the main thread belong to the world
## being replaced (a load or a new game): they are dropped and their screens
## told (an empty error; the request was not made).
func cancel_requests() -> void:
	var dropped := {"ok": false, "error": {"message": ""}}
	var works := _panel_works.duplicate()
	_panel_works.clear()
	for entry: Array in works: entry[1].call(dropped)
	if _bench_requesting:
		_bench_requesting = false
		var done := _request_done
		_request_done = Callable()
		if done.is_valid(): done.call(dropped)
	research_requesting = false


func _poll_request() -> void:
	var result: Dictionary = session.poll_research_enqueue()
	if result.get("pending", false): return
	_bench_requesting = false
	research_requesting = not _panel_works.is_empty()
	if result.get("ok", false):
		research_after()
	changed.emit()
	var done := _request_done
	_request_done = Callable()
	if done.is_valid(): done.call(result)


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
		"metallurgy": return NotebookWorkspace.ensure_metallurgy()
		"ceramics": return NotebookWorkspace.ensure_ceramics()
		"fertilizer": return NotebookWorkspace.ensure_fertilizer()
		"soap": return NotebookWorkspace.ensure_soap()
		"elec": return NotebookWorkspace.ensure_elec()
		"organic": return NotebookWorkspace.ensure_organic()
		"chlor-alkali": return NotebookWorkspace.ensure_chlor_alkali()
		"dyeing": return NotebookWorkspace.ensure_dyeing()
		"high-pressure": return NotebookWorkspace.ensure_high_pressure()
		"rubber": return NotebookWorkspace.ensure_rubber()
		"resin": return NotebookWorkspace.ensure_resin()
		"cellulose": return NotebookWorkspace.ensure_cellulose()
		"nitric": return NotebookWorkspace.ensure_nitric()
		"petroleum": return NotebookWorkspace.ensure_petroleum()
		"fermentation": return NotebookWorkspace.ensure_fermentation()
		"pharma": return NotebookWorkspace.ensure_pharma_food("pharma")
		"food": return NotebookWorkspace.ensure_pharma_food("food")
		"coal-gas": return NotebookWorkspace.ensure_coal_gas()
		"air-separation": return NotebookWorkspace.ensure_air_separation()
		"coke-oven-gas": return NotebookWorkspace.ensure_coke_oven_gas()
		"lead-acid", "dry-cell", "nickel", "photo", "silicon", "cuprous", "provisions": return NotebookWorkspace.ensure_adv(panel)
		"aluminium": return NotebookWorkspace.ensure_aluminium()
		"radiation": return NotebookWorkspace.ensure_radiation()
		"pot-materials": return NotebookWorkspace.ensure_pot_materials()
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


## FIX5: panel work that carries a lot from `panel` to `peer`.
func research_request_transfer(panel: String, before: String, stages: Array, action: String, peer: String, peer_before: String, peer_after: String) -> Dictionary:
	ensure_session()
	var refused: Dictionary = refuse_while_advancing()
	if not refused.is_empty(): return refused
	var result: Dictionary = session.research_request_transfer(panel, 1, before, JSON.stringify(stages), action, peer, peer_before, peer_after)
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
		# FIX5: a transfer changes the bench the lot went to as well.
		var peer: Variant = delivery.get("peer")
		var other: RefCounted = panel_session(str(peer.panel)) if peer != null else null
		if other != null and str(other.export_json()) != str(peer.before):
			return {"ok": false, "error": {"message": str(TranslationServer.translate("sandbox_bar.invoke.message"))}}
		if delivery.after != null:
			var restored: Dictionary = target.restore_json(str(delivery.after), NotebookWorkspace.notebook)
			if not restored.get("ok", false): return restored
			if other != null:
				restored = other.restore_json(str(peer.after), NotebookWorkspace.notebook)
				if not restored.get("ok", false): return restored
		var confirmed: Dictionary = session.research_confirm_delivery(int(delivery.job), str(target.export_json())) if other == null \
			else session.research_confirm_transfer(int(delivery.job), str(target.export_json()), str(other.export_json()))
		if not confirmed.get("ok", false): return confirmed
	# RES3b: the water bench takes in the analyses that have ended.
	var water_taken: Dictionary = NotebookWorkspace.ensure_water().take_results(session)
	if not water_taken.get("ok", false): return water_taken
	var notices: Dictionary = session.research_notices()
	if notices.get("ok", false) and not notices.get("notices", []).is_empty():
		research_notices.append_array(ResearchJobs.notice_lines(notices.notices, research_state()))
	return {"ok": true}
