extends SceneTree

const RT2 = preload("res://tests/rt2_done.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const T = preload("res://tests/text_check.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
const Fixture = preload("res://tests/challenge_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
## MET1c: research_panel_work.gd (loaded at run time: it names the autoloads).
var PanelWork: GDScript
const SAVE := "user://s-test.json"
var checks := 0
var failures := 0
var sandbox: Node
var workspace: Node
## RT1b-2: screenshots of research work, only when an output folder is given.
var capture_dir := ""
## UI4: the parts to run (empty = all).
var only_parts: PackedStringArray = []

func _initialize() -> void:
	call_deferred("run")

func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: S " + message)

func frames() -> void:
	for index in range(5): await process_frame

func part(name: String) -> bool:
	return only_parts.is_empty() or only_parts.has(name)


const PART_ORDER := ["research_work", "metallurgy", "ceramics", "fertilizer", "fat1c",
	"elec", "salt", "organic", "dyeing", "hp", "rubber", "note2", "ui4", "ui3"]


## TEST1: the parts after the common start, in the order they run. A split
## suite (sandbox_1/_2/_3_smoke_test.gd) names its share in `suite_parts()`;
## together the suites run every part exactly once.
func all_parts() -> Array:
	var out := []
	for name: String in PART_ORDER:
		out.append([name, Callable(self, "high_pressure" if name == "hp" else name)])
	return out


## TEST1: the parts a split suite runs (empty = all, as the whole suite and
## the screenshots do; a second argument still overrides it).
func suite_parts() -> PackedStringArray:
	return PackedStringArray()


## TEST1: whether this suite's checks include the common start's. Every split
## suite runs the common start (the parts need its state), but only the first
## counts its checks and failures-as-checks, so the suites' counts add up to
## the whole's; a failure in any suite's common start still fails that suite.
func counts_common_start() -> bool:
	return true

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("rt1b2-" + name + ".png")) == OK, "capture " + name)

func navigate(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "navigate " + scene)
	await frames()
	var bar := current_scene.get_node_or_null("SandboxBar") as Control
	check(bar != null and bar.size.y == 36, scene + " shared 36px status bar")
	if bar != null:
		for button: Control in bar.navigation_buttons.values():
			check(button.get_global_rect().end.x <= 1281, scene + " navigation within viewport")

## RT2: the sandbox suites check RT1's queue screens, so their requests wait
## (no working day); the suites that extend them run with the usual day.
func waits_for_everything() -> bool:
	return (get_script() as Script).resource_path.get_file().begins_with("sandbox")


## RT2 (rt2-bench-time.md): hand work is done on the spot, and the draft's
## button says so.
func on_the_spot() -> void:
	check(RT2.usual_day(sandbox), "RT2 the usual working day")
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(bench.perform({"Observe": {"vessel": "unknown-a"}}).get("draft", false), "RT2 a draft")
	check(bench._request.text == tr("research_work.draft.execute"), "RT2 the button carries it out: " + bench._request.text)
	var day := int(sandbox.state().day)
	# The second bench's earlier work may still be running.
	var running := int(sandbox.research_state().running_count)
	check(bench.request_draft().get("ok", false) and bench.draft.is_empty(), "RT2 the hand work is carried out")
	check(RT2.today(sandbox) and int(sandbox.state().day) == day and int(sandbox.research_state().running_count) == running, "RT2 it ends without a day passing")
	check(RT2.queue_everything(sandbox), "RT2 back to the queue screens' setting")


## NOTE2d: the n2d suite adds its flows after the common start.
func extra_parts() -> void:
	pass


func pass_marker() -> String:
	return "S SANDBOX PASS"


func run() -> void:
	var started := Time.get_ticks_msec()
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	only_parts = suite_parts()
	if not arguments.is_empty(): capture_dir = arguments[0]
	if arguments.size() > 1: only_parts = arguments[1].split(",", false)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	var reference: RefCounted = ClassDB.instantiate("EconomySession")
	check(reference.start(123).ok, "reference economy loads configured BAL2 prices")
	var starting_funds := int(reference.get_state().funds)
	await navigate("title")
	current_scene.find_child("StartChallenge", true, false).pressed.emit()
	await frames()
	current_scene.find_child("ConfirmInstitutionName", true, false).pressed.emit()
	await frames()
	check(current_scene.scene_file_path == "res://scenes/region.tscn", "named new game goes to region")
	check(sandbox.active and sandbox.state().funds == starting_funds and sandbox.state().day == 1, "free start funds and first day")
	# RT1b-2: the bench's chemistry at once first; research work is checked last.
	sandbox.research_time = false
	check(root.get_node("FacilityWorkspace").data.layout.units.is_empty(), "free start owns an empty plot")
	check(sandbox.state().orders.size() == 2 and sandbox.state().orders[0].state == "offered", "two optional offers")
	check(sandbox.state().market[0].population == root.get_node("RegionWorkspace").dto.cities[0].population, "market demand uses the real trading city population")
	await navigate("orders")
	current_scene.select_order("salt")
	check(current_scene.accept_selected().ok, "order 1 accepted through UI")
	check(sandbox.state().orders[0].state == "accepted" and sandbox.state().orders[0].remaining_days == 60, "acceptance starts deadline")
	var before: String = sandbox.session.export_json().json
	check(not sandbox.submit_order("salt", "unknown-a").ok, "wet material rejected")
	check(sandbox.session.export_json().json == before, "rejected inspection changes no economic state")
	var invalid_wash: Dictionary = sandbox.perform_lab({"WashCrystals": {"paper": "paper", "wash": "saturated-brine", "waste": "waste", "wash_water_kg": 0.004, "displacement_fraction": 0.98}})
	check(not invalid_wash.ok, "invalid metered chemical operation rejected")
	check(sandbox.session.export_json().json == before, "failed reagent operation does not charge funds")
	await navigate("lab_bench")
	current_scene._reset_experiment()
	check(current_scene.player_state.scenario == "sandbox-lab-v1", "bench reset preserves the sandbox stock and delivery scenario")
	check(current_scene.player_state.vessels[0].label == str(TranslationServer.translate("RUST_LAB_SAMPLE_BRINE_A")), "sample A uses the approved brine label")
	# Exercise real bench actions, including metered reagent purchase.
	for op: Dictionary in Fixture.sandbox_operations():
		check(current_scene.perform(op).ok, "bench operation " + str(op.keys()))
	var funds_before := int(sandbox.state().funds)
	var reagent_cost := 0
	var reagent_entries := 0
	for entry: Dictionary in sandbox.state().ledger:
		if entry.category == "reagent":
			reagent_cost -= int(entry.amount)
			reagent_entries += 1
	check(reagent_entries == 7 and reagent_cost > 0 and funds_before == starting_funds - reagent_cost, "seven metered wash doses charge the actual reagent prices")
	await navigate("orders")
	current_scene.select_order("salt")
	var delivered: Dictionary = current_scene.submit_vessel("test-c")
	check(delivered.ok and delivered.report.passed, "order 1 inspection passes")
	check(sandbox.state().funds == funds_before + int(sandbox.state().orders[0].reward), "passing order credits the configured reward exactly")
	check(sandbox.state().orders[0].state == "delivered", "order completed")
	var public_text := JSON.stringify(delivered)
	for hidden in ["\"components\"", "analyte", "inventory", "MgCl2", "CaCl2", "sulfate"]:
		check(not public_text.contains(hidden), "inspection does not disclose " + hidden)
	var assay: RefCounted = ClassDB.instantiate("ChallengeSession")
	assay.start(123)
	check(not assay.submit(workspace.lab, "test-c").ok, "delivered sample physically removed from bench")
	check(not sandbox.submit_order("salt", "test-c").ok, "completed order cannot pay again")
	before = sandbox.session.export_json().json
	check(not sandbox.construction("INDUSTRY").ok, "unaffordable construction rejected")
	check(sandbox.session.export_json().json == before, "insufficient funds preserve ledger and orders")
	check(not sandbox.session.charge_equipment_change("[[0.1,0.1]]", "[[10,10]]").ok, "unaffordable equipment enlargement rejected")
	check(sandbox.session.export_json().json == before, "rejected enlargement preserves funds")
	await navigate("ledger")
	check(current_scene.state.ledger.size() >= 2, "ledger contains reagent and reward")
	check(current_scene.get_node("SandboxBar").find_child("SandboxFunds", true, false).text == str(TranslationServer.translate("sandbox_bar.refresh.funds_text")) + Bar.money(int(sandbox.state().funds)), "status bar renders the exact grouped balance")
	var sum := 0
	for row: Dictionary in sandbox.state().ledger: sum += int(row.amount)
	check(sandbox.state().funds == starting_funds + sum, "ledger reconciles funds")
	sandbox.elapsed_hours = 25.0 # A frame may leave bounded catch-up work queued.
	check(workspace.save_workspace(SAVE).ok, "save all domains including queued clock time")
	var saved_file := FileAccess.get_file_as_string(SAVE)
	var saved: Dictionary = Archive.decode(saved_file).payload
	check(saved.schema == Archive.SCHEMA and saved.economic_revision == Archive.ECONOMIC_REVISION and saved.has("economy_json") and saved.has("world_json"), "economic and world save bundle")
	var saved_world: String = saved.world_json
	var saved_economy: String = saved.economy_json
	check(sandbox.advance_days(2).ok, "advance while ledger visible")
	var replay_world: String = root.get_node("RegionWorkspace").session.save_json()
	var replay_economy: String = sandbox.session.export_json().json
	check(sandbox.state().day == 3 and root.get_node("RegionWorkspace").dto.day == 2 and sandbox.state().logistics_day == 2, "single clock for world logistics economy")
	check(workspace.load_workspace(SAVE).ok, "restore all domains")
	check(sandbox.state().day == 1 and sandbox.state().orders[0].state == "delivered", "money orders clock restored")
	check(sandbox.elapsed_hours == 25.0, "pending catch-up time survives save and restore")
	check(root.get_node("RegionWorkspace").session.save_json() == saved_world and sandbox.session.export_json().json == saved_economy, "Compressed save restores every world/economy bit through exact canonical JSON")
	check(sandbox.advance_days(2).ok, "replay identical days from restored workspace")
	check(root.get_node("RegionWorkspace").session.save_json() == replay_world and sandbox.session.export_json().json == replay_economy, "Compressed restore replays world, environment, logistics and economy byte for byte")
	check(workspace.load_workspace(SAVE).ok, "restore initial workspace after replay comparison")
	var region: Node = root.get_node("RegionWorkspace")
	var facility: Node = root.get_node("FacilityWorkspace")
	var sessions := [workspace.lab, workspace.notebook, workspace.challenge, facility.data, sandbox.session, region.session]
	var invalid_envelope: Dictionary = JSON.parse_string(saved_file)
	invalid_envelope.sha256 = "0".repeat(64)
	var corrupt_file := FileAccess.open(SAVE, FileAccess.WRITE)
	corrupt_file.store_string(JSON.stringify(invalid_envelope))
	corrupt_file.close()
	check(not workspace.load_workspace(SAVE).ok, "damaged compressed workspace rejected")
	check(sessions == [workspace.lab, workspace.notebook, workspace.challenge, facility.data, sandbox.session, region.session] and region.session.save_json() == saved_world and sandbox.session.export_json().json == saved_economy and sandbox.elapsed_hours == 25.0, "damaged envelope leaves all live sessions and clock atomically untouched")
	for old_schema in [1, 2, 3]:
		var old_payload := saved.duplicate(true)
		old_payload.schema = old_schema
		old_payload.erase("economic_revision")
		var old_text := JSON.stringify(old_payload)
		if old_schema == 3:
			old_payload.schema = 2
			var old_wrapper: Dictionary = JSON.parse_string(Archive.encode(JSON.stringify(old_payload)).json)
			old_wrapper.schema = 3
			old_text = JSON.stringify(old_wrapper)
		corrupt_file = FileAccess.open(SAVE, FileAccess.WRITE)
		corrupt_file.store_string(old_text)
		corrupt_file.close()
		var refused: Dictionary = workspace.load_workspace(SAVE)
		check(not refused.ok and refused.error.message == Archive.UNSUPPORTED, "BAL1-price workspace schema %d uses exact unsupported message" % old_schema)
		check(sessions == [workspace.lab, workspace.notebook, workspace.challenge, facility.data, sandbox.session, region.session] and region.session.save_json() == saved_world and sandbox.session.export_json().json == saved_economy and sandbox.elapsed_hours == 25.0, "old-price refusal preserves every session and queued clock atomically")
	# A sparse file exercises the disk limit before parsing/allocation, without
	# constructing a 128 MiB test string or depending on compressibility.
	corrupt_file = FileAccess.open(SAVE, FileAccess.WRITE)
	corrupt_file.seek(Archive.MAX_BYTES)
	corrupt_file.store_8(0)
	corrupt_file.close()
	check(not workspace.load_workspace(SAVE).ok, "oversized disk save rejected before reading")
	check(sessions == [workspace.lab, workspace.notebook, workspace.challenge, facility.data, sandbox.session, region.session] and sandbox.elapsed_hours == 25.0, "oversized save preserves all live sessions and clock")
	var exported: String = sandbox.session.export_json().json
	saved.economy_json = "{}"
	var file := FileAccess.open(SAVE, FileAccess.WRITE)
	file.store_string(Archive.encode(JSON.stringify(saved)).json)
	file.close()
	check(not workspace.load_workspace(SAVE).ok, "corrupt economy rejected atomically")
	check(sandbox.session.export_json().json == exported, "failed load leaves economy intact")
	# Schema 1 migration retains old scientific state and adds the new economy.
	saved.erase("economy_json")
	saved.erase("world_json")
	saved.erase("economic_revision")
	saved.schema = 1
	file = FileAccess.open(SAVE, FileAccess.WRITE)
	file.store_string(JSON.stringify(saved))
	file.close()
	check(workspace.load_workspace(SAVE).ok, "schema 1 migration")
	check(sandbox.state().funds == starting_funds and sandbox.state().day == 1, "migrated economy initialized explicitly")
	# An existing valid steady-state layout is a fixture; production must run
	# from the clock even on the ledger screen, then real logistics settles sales.
	var data: RefCounted = root.get_node("FacilityWorkspace").ensure_data()
	data.create_standard()
	check(sandbox.advance_days(1).ok, "daily process production offscreen")
	for row: Dictionary in sandbox.state().ledger:
		check(int(row.day) == int(sandbox.state().day), "daily operating costs use the updated day")
	await ledger_open_for_thirty_one_days()
	# Generated request from continuous day 15 renders and survives save replay (no duplicate start_new+14d).
	var generated_orders: Array = sandbox.state().orders.filter(func(o): return str(o.id).begins_with("demand-"))
	check(not generated_orders.is_empty(), "continuous clock generated a demand order")
	if not generated_orders.is_empty():
		var generated: Dictionary = generated_orders[0]
		await navigate("orders")
		current_scene.select_order(generated.id)
		check(current_scene.state.title == generated.title and (T.has_all(SavedText.order(generated.request), "saved_text.order.salt_request") or T.has_all(SavedText.order(generated.request), "saved_text.order.soda_request")), "generated request renders through existing details")
		check(sandbox.session.accept_order(generated.id).ok, "generated request can be accepted")
		var generated_saved: String = sandbox.session.export_json().json
		var generated_restored: RefCounted = ClassDB.instantiate("EconomySession")
		var ok_restore: bool = generated_restored.restore_json(generated_saved).ok
		var restored_matches: Array = generated_restored.get_state().orders.filter(func(o): return o.id == generated.id)
		check(ok_restore and not restored_matches.is_empty() and restored_matches[0].state == "accepted", "generated request and demand survive save replay")
	check(sandbox.state().warehouse_available, "daily production deposited in warehouse")
	var quote: Dictionary = sandbox.session.market_quote()
	check(quote.ok and quote.transport_days >= 1, "market uses real transport route")
	check(int(quote.get("amount", 0)) > 0, "market lot receives positive configured silver value from accumulated stock")
	if quote.ok:
		var balance := int(sandbox.state().funds)
		var sale: Dictionary = sandbox.session.sell_market()
		check(sale.ok and sandbox.state().funds == balance - int(quote.transport_cost), "market dispatch pays freight without teleporting sale payment")
		check(sandbox.state().ledger.any(func(entry): return entry.category in ["transport", "Transport", str(TranslationServer.translate("ledger.categories.transport"))] and int(entry.amount) == -int(quote.transport_cost)), "market freight recorded as an actual transport expense")
		check(not sandbox.state().warehouse_available and sandbox.state().shipments_in_transit == 1, "market parcel transfers to logistics")
		data.layout.units.clear()
		data.invalidate_results()
		var wages := research_wages(sandbox.session) * int(quote.transport_days)
		check(sandbox.advance_days(int(quote.transport_days)).ok, "advance transport days")
		check(sandbox.state().funds == balance - int(quote.transport_cost) + int(quote.amount) - wages, "sale settles at arrival after actual freight expense")
		check(sandbox.state().shipments_in_transit == 0, "shipment arrives offscreen")
	var idle: RefCounted = ClassDB.instantiate("EconomySession")
	idle.start(123)
	var labor := int(idle.get_state().labor_per_equipment_day)
	var researchers := research_wages(idle)
	check(labor > 0 and idle.advance_day(null, 2).ok and idle.get_state().funds == starting_funds - 2 * labor - researchers, "installed idle equipment incurs the configured daily labor")
	# Re-experiments use the same purchasing boundary as manual bench actions.
	var template_lab: RefCounted = ClassDB.instantiate("LabSession")
	template_lab.load_scenario("salt-lake-v1", 123)
	template_lab.execute_json(JSON.stringify({"Transfer": {"from": "water", "to": "test-a", "fraction": 0.01, "selection": "Liquid"}}))
	var template_note: RefCounted = ClassDB.instantiate("NotebookSession")
	var metadata := {"id": 1, "date": {"day": 1, "second_of_day": 0}, "purpose": "metered replay", "method": "replay", "aliquot": "replay-1", "conditions": {}, "notes": "", "sample_id": null, "template_id": null}
	check(template_note.insert_record(template_lab, metadata).ok and template_note.save_template(1, 1, "replay").ok, "record metered template")
	var balance_before := int(sandbox.state().funds)
	check(sandbox.session.run_template(template_note, 1, template_lab).ok, "funded template replay")
	var reagent_entry: Dictionary = sandbox.state().ledger.back()
	check(reagent_entry.category == "reagent" and int(reagent_entry.amount) < 0 and sandbox.state().funds == balance_before + int(reagent_entry.amount), "template replay pays actual reagent charge")
	var unchanged: String = sandbox.session.export_json().json
	check(not sandbox.session.run_template(template_note, 999, template_lab).ok and sandbox.session.export_json().json == unchanged, "invalid template preserves economy")
	# UI4: a second argument (a comma list such as "ui4") runs only those
	# parts after the common start, for screenshots; the suite runs them all.
	print("S common start: %d checks, %.1f s" % [checks, (Time.get_ticks_msec() - started) / 1000.0])
	if not counts_common_start(): checks = 0
	if waits_for_everything(): check(RT2.queue_everything(sandbox), "RT2 the queue screens' setting")
	for entry: Array in all_parts():
		if not part(str(entry[0])): continue
		var part_started := Time.get_ticks_msec()
		var part_checks := checks
		await (entry[1] as Callable).call()
		print("S part %s: %d checks, %.1f s" % [entry[0], checks - part_checks, (Time.get_ticks_msec() - part_started) / 1000.0])
	await extra_parts()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("%s / %d checks" % [pass_marker(), checks])
	quit(0 if failures == 0 else 1)


## RT1b-2 (rt1c-screens.md): the bench drafts and requests research work, the
## research window shows it, its result reaches the notebook on its day, the
## ledger shows the researchers' wages apart and the bar tells what finished.
func research_work() -> void:
	sandbox.research_time = true
	await navigate("lab_bench")
	var bench: Control = current_scene
	bench._reset_experiment()
	await frames()
	check(bench.find_child("ResearchDraft", true, false) != null and bench.find_child("ResearchBench", true, false) != null, "RT1 bench has the draft and the bench choice")
	# RT1b-3: the vessel cards' numbers fit in their cards beside the draft.
	var fits := true
	for card: Node in bench._cards.get_children():
		for label: Node in card.find_children("*", "Label", true, false):
			var shown := label as Label
			if shown.size.x + 0.5 < shown.get_minimum_size().x or shown.get_global_rect().end.x > (card as Control).get_global_rect().end.x + 0.5:
				fits = false
				print("S RT1 card ", card.name, " ", shown.text.left(16), " w=", shown.size.x, " min=", shown.get_minimum_size().x, " end=", shown.get_global_rect().end.x, " card end=", (card as Control).get_global_rect().end.x)
	check(fits, "RT1 vessel card numbers are not cut off")
	var state_before: Dictionary = bench.player_state.duplicate(true)
	for operation: Dictionary in [{"Observe": {"vessel": "unknown-a"}}, {"Mix": {"vessel": "unknown-a"}}, {"Evaporate": {"vessel": "unknown-a", "water_kg": 0.905}}, {"Filter": {"from": "unknown-a", "filtrate": "filtrate", "paper": "gypsum-paper"}}]:
		check(bench.perform(operation).get("draft", false), "RT1 operation goes into the draft")
	check(bench.draft.size() == 4 and bench.find_child("ResearchDraftStep_4", true, false) != null, "RT1 draft lists its steps")
	# RT1b-3.1: at least four steps show whole in the draft list.
	await frames()
	var list: Control = bench.find_child("ResearchDraftScroll", true, false)
	var whole := true
	for index in range(1, 5):
		var row: Control = bench.find_child("ResearchDraftStep_%d" % index, true, false)
		if row.get_global_rect().end.y > list.get_global_rect().end.y + 0.5: whole = false
	check(whole, "RT1 four draft steps show whole")
	check(bench.player_state.vessels == state_before.vessels, "RT1 a draft changes nothing on the bench")
	check(bench._estimate_note.visible and bench._estimate_total.text.contains(tr("research_work.estimate.total_line_minimum").split("（")[0].split("%s")[1]), "RT1 drying and filtering leave the estimate open")
	check(bench._estimate_materials.text == tr("research_work.estimate.materials") % "0", "RT1 reagents and fuel on their own line")
	bench._samples.value = 2
	bench._update_estimate()
	await capture("bench-draft")
	var requested: Dictionary = bench.request_draft()
	check(requested.get("ok", false) and bench.draft.is_empty(), "RT1 draft requested")
	var research: Dictionary = sandbox.research_state()
	check(int(research.running_count) == 1, "RT1 the work runs")
	var job: Dictionary = research.jobs.back()
	check(int(job.sample_count) == 2 and bench._bench_state.text == tr("research_work.bench.running_until") % int(job.expected_day), "RT1 bench shows when the work ends")
	var bar: Node = current_scene.get_node("SandboxBar")
	check(bar.research_button.text == tr("research_work.bar.status") % [1, 0], "RT1 bar shows the work")
	bar.open_research()
	await frames()
	await capture("research-window")
	var window: Node = current_scene.get_node_or_null("ResearchJobsLayer")
	check(window != null and window.find_child("ResearchJob_%d" % int(job.id), true, false) != null, "RT1 research window lists the job")
	check(window.find_child("ResearchLab_1", true, false).text.contains("230"), "RT1 research window shows the daily wage")
	var sample_label := ""
	for vessel: Dictionary in bench.player_state.vessels:
		if str(vessel.id) == "unknown-a": sample_label = str(vessel.label)
	check(window.find_child("ResearchJob_%d" % int(job.id), true, false).get_child(0).get_child(0).text.begins_with(tr("research_work.job.bench_name_many") % [sample_label, 1, 4]), "RT1 the job is named by its sample and steps")
	bar._arrears.visible = true
	bar._refresh_research()
	check(bar.research_button.text == tr("research_work.bar.short") % [1, 0] and bar.research_button.tooltip_text == tr("research_work.bar.tooltip") % [1, 0], "RT1 short research status beside the arrears")
	bar._arrears.visible = false
	bar._refresh_research()
	window.close()
	var day := int(sandbox.state().day)
	check(sandbox.advance_days(int(job.expected_day) - day).get("ok", false), "RT1 days pass")
	var dates: Dictionary = sandbox.session.research_record_dates()
	check(dates.get("ok", false) and dates.records.size() == 1, "RT1 the result is written into the notebook once")
	var record_id := int(dates.records.keys()[0])
	var record: Dictionary = {}
	for item: Dictionary in workspace.notebook.get_state().records:
		if int(item.metadata.id) == record_id: record = item
	check(SavedText.display(record.get("metadata", {}).get("aliquot", "")) == tr("saved_text.research.specimen") % 1 and record.steps.size() == 8, "RT1 the record holds both samples' steps")
	check(bench.player_state.vessels != state_before.vessels, "RT1 the bench shows the finished work")
	# RT1b-3: the second bench is usable from the screen: a bench of its own.
	bench._bench_choice.select(1)
	bench._show_bench()
	check(bench.session != workspace.lab and int(bench.session.research_specimen()) == 0 and not bench.player_state.vessels.is_empty(), "RT1 the second bench shows its own bench")
	bench.select_vessel("unknown-c")
	check(bench.perform({"Mix": {"vessel": "unknown-c"}}).get("draft", false), "RT1 a draft on the second bench")
	# RT1b-3.1: the sample has one name everywhere on the screen.
	var shown_name: String = bench._vessels["unknown-c"].label
	check(bench._selected_label.text == shown_name and str(bench.find_child("ResearchDraftStep_1", true, false).get_child(0).text).contains(shown_name), "RT1 the sample's name agrees on the bench")
	await capture("second-bench")
	check(bench.request_draft().get("ok", false), "RT1 work requested on the second bench")
	var second: Dictionary = sandbox.research_state().jobs.back()
	check(int(second.bench) == 2 and str(second.status) == "running", "RT1 the second bench works at the same time")
	bench._bench_choice.select(0)
	bench._show_bench()
	check(bench.session == workspace.lab, "RT1 back to the first bench")
	var wages := false
	for entry: Dictionary in sandbox.state().ledger:
		if SavedText.ledger(entry.description) == tr("saved_text.ledger.researcher_wages"): wages = true
	check(wages, "RT1 researchers' wages have their own ledger line")
	await frames()
	await capture("finished-notice")
	var notices: Node = current_scene.find_child("ResearchNotices", true, false)
	check(notices != null and str(notices.find_child("ResearchNoticesText", true, false).text).contains(tr("research_work.notice.finished").split("%s")[1]), "RT1 the bar tells the work finished")
	await navigate("research_notebook")
	current_scene.select_record(record_id)
	await frames()
	check(current_scene.find_child("ResearchRecordDates", true, false) != null, "RT1 notebook shows start and finish days")
	check(str(current_scene.find_child("Record_%d" % record_id, true, false).text).contains(tr("saved_text.research.specimen") % 1), "RT1 notebook names the specimen")
	await capture("notebook-record")
	await on_the_spot()


## RT1b-1: the researchers' wages of every laboratory for one day.
func research_wages(session: RefCounted) -> int:
	var research: Dictionary = session.research_state()
	var total := 0
	for laboratory in research.laboratories:
		total += int(laboratory.researchers) * int(research.daily_wage)
	return total

## W4.1 / TEST1b: with the ledger screen open, 31 days (crossing a month and
## above the ~20-day rebuild threshold) update incrementally; 60-100 row scale
## and Σ summary merges are verified with synthetic rows.
func ledger_open_for_thirty_one_days() -> void:
	await navigate("ledger")
	var ledger: Node = current_scene
	var rows: Node = ledger.find_child("LedgerRows", true, false)
	var texts_for := func(entries: Array) -> Array:
		var names: Dictionary = ledger.region_names()
		var out := []
		for index in range(entries.size() - 1, -1, -1):
			out.append(ledger.row_text(entries[index], names))
		return out
	check(ledger.shown_texts() == texts_for.call(sandbox.state().ledger), "ledger rows show the ledger")
	var before: Array = rows.get_children()
	var nodes_before := int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT))
	var advanced := true
	var demand_by_day_15 := false
	var started := Time.get_ticks_msec()
	for day in range(31):
		advanced = sandbox.advance_days(1).ok and advanced
		if int(sandbox.state().day) == 15:
			demand_by_day_15 = sandbox.state().orders.size() >= 3
	check(advanced, "thirty-one days with the ledger screen open")
	check(demand_by_day_15, "daily clock generates a demand order by day 15")
	await frames()
	var entries: Array = sandbox.state().ledger
	var added := entries.size() - before.size()
	check(rows.get_child_count() == entries.size() and added >= 31, "ledger rows follow thirty-one days of entries")
	check(ledger.shown_texts() == texts_for.call(entries), "ledger rows equal the ledger after thirty-one days")
	check(rows.get_children().slice(added) == before, "the earlier rows are kept, not rebuilt")
	print("S SANDBOX ledger: %d rows added, %d nodes added, %d ms for thirty-one days" % [added, int(Performance.get_monitor(Performance.OBJECT_NODE_COUNT)) - nodes_before, Time.get_ticks_msec() - started])
	# Synthetic 60-100 row append scale check without advancing real simulation days.
	var scaled: Array = entries.duplicate()
	var sample_entry: Dictionary = entries.back()
	for seq in range(65):
		var extra: Dictionary = sample_entry.duplicate(true)
		extra.amount = int(sample_entry.get("amount", 0)) - (seq + 1)
		scaled.append(extra)
	var before_scaled: Array = rows.get_children()
	check(ledger.render_entries(scaled), "synthetic 65-row append changes the ledger")
	check(rows.get_child_count() == scaled.size() and scaled.size() >= 100, "ledger handles 60-100+ incremental rows cleanly (%d)" % scaled.size())
	check(ledger.shown_texts() == texts_for.call(scaled), "scaled synthetic ledger rows match")
	check(rows.get_children().slice(65) == before_scaled, "existing rows preserved across 65 synthetic appends")
	check(ledger.render_entries(entries), "restore live ledger entries before summary merge check")
	# The oldest five entries merged into a summary row of one day, then into
	# a summary row of several days, with one new entry: the other rows stay.
	var merged := 5
	var single: Dictionary = entries[0].duplicate(true)
	single.summary = {"first_day": int(entries[0].day), "last_day": int(entries[0].day), "count": merged}
	var range_row: Dictionary = single.duplicate(true)
	range_row.summary = {"first_day": int(entries[0].day), "last_day": int(entries[merged - 1].day) + 1, "count": merged}
	var newest: Dictionary = entries.back().duplicate(true)
	newest.amount = int(newest.amount) - 1
	var kept: Array = rows.get_children().slice(0, entries.size() - merged)
	for summary_row: Dictionary in [single, range_row]:
		var synthetic: Array = [summary_row] + entries.slice(merged) + [newest]
		check(ledger.render_entries(synthetic), "a merged ledger changes the rows")
		check(ledger.shown_texts() == texts_for.call(synthetic), "merged ledger rows equal the ledger")
		check(rows.get_children().slice(1, entries.size() - merged + 1) == kept, "merging keeps the unmerged rows")
	var shown: Array = ledger.shown_texts()
	check(shown.back()[2].begins_with("Σ ") and shown.back()[2].contains("〜"), "a summary row of several days")
	ledger.render_entries([single] + entries.slice(merged))
	var single_text: String = ledger.shown_texts().back()[2]
	var single_expected: String = "Σ " + str(TranslationServer.translate("ledger.summary_row_single")) % [SavedText.ledger(single.description), int(single.day), merged]
	check(single_text == single_expected and not single_text.contains("〜"), "a summary row of one day names the day once")
	check(not ledger.render_entries([single] + entries.slice(merged)), "an unchanged ledger changes nothing")
	ledger.refresh()
	check(ledger.shown_texts() == texts_for.call(sandbox.state().ledger), "the ledger screen returns to the ledger")


## Wait (frames) until `done` holds, at most `seconds`.
func until(done: Callable, seconds: float = 120.0) -> bool:
	var deadline := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not done.call():
		if Time.get_ticks_msec() > deadline: return false
		await process_frame
	return true


func saved(path: String) -> PackedByteArray:
	return FileAccess.get_file_as_bytes(path)


## UI3 (docs/design/ui3-background-compute.md): the day and the bench's
## request calculated off the main thread give the synchronous results bit
## for bit; while a day is calculated the world does not change twice
## (saving, loading and world-changing commands refused with the notice).
## The site comparison's construction window: ops1.
func ui3() -> void:
	const BEFORE := "user://ui3-before.json"
	const AFTER_SYNC := "user://ui3-sync.json"
	const AFTER_ASYNC := "user://ui3-async.json"
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("region")
	# The market check above cleared the plot's units but not its pipes and
	# settings; such a plot does not load. An empty plot (as a new game's)
	# for these saves.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	check(workspace.save_workspace(BEFORE).ok, "UI3 save before the day")
	check(sandbox.advance_days(1).ok and workspace.save_workspace(AFTER_SYNC).ok, "UI3 the synchronous day")
	var day_after := int(sandbox.state().day)
	check(workspace.load_workspace(BEFORE).ok, "UI3 back to the day before")
	sandbox.background_compute = true
	sandbox.advancing_shown_after_ms = 0
	# Held while the checks look at the screen during the calculation.
	sandbox.hold_day = true
	var finished: Array = []
	check(sandbox.request_days(1, func(result: Dictionary) -> void: finished.append(result)).get("pending", false) and sandbox.advancing, "UI3 the day is calculated off the main thread")
	var day_before := int(sandbox.state().day)
	check(day_before == day_after - 1, "UI3 the world is the day before while it is calculated")
	var refused: Dictionary = workspace.save_workspace("user://ui3-refused.json")
	check(not refused.get("ok", true) and str(refused.error.kind) == "advancing" and not FileAccess.file_exists("user://ui3-refused.json"), "UI3 saving refused while the day is calculated")
	check(str(workspace.load_workspace(BEFORE).get("error", {}).get("kind", "")) == "advancing", "UI3 loading refused while the day is calculated")
	var loan: Dictionary = sandbox.borrow_loan("long")
	check(not loan.get("ok", true) and str(loan.error.kind) == "advancing" and loan.error.message == tr("RUST_ECONOMY_ERROR_ADVANCING"), "UI3 a world-changing command refused with the design's sentence")
	var built: Dictionary = sandbox.build_factory_conditions(0, "leblanc", {}, 1.0, -1, null)
	check(not built.get("ok", true) and str(built.error.kind) == "advancing", "UI3 building refused while the day is calculated")
	check(not sandbox.request_days(1).get("ok", true) and not sandbox.start_new(9).get("ok", true), "UI3 more days and a new game refused meanwhile")
	await process_frame
	var bar: Node = current_scene.get_node("SandboxBar")
	await process_frame
	check(bar._advancing.visible and bar._advancing.text == tr("sandbox_bar.refresh.advancing"), "UI3 the advancing label beside the date")
	var fits := true
	for button: Control in bar.navigation_buttons.values():
		if button.get_global_rect().end.x > 1281: fits = false
	check(fits and bar.research_button.text == tr("research_work.bar.short") % [int(sandbox.research_state().running_count), int(sandbox.research_state().waiting_count)], "UI3 the bar keeps 1280 px (the short research status meanwhile)")
	var notice: Node = current_scene.find_child("ResearchNotices", true, false)
	check(notice != null and str(notice.find_child("ResearchNoticesText", true, false).text).contains(tr("RUST_ECONOMY_ERROR_ADVANCING")), "UI3 the refusal in the notice")
	if not capture_dir.is_empty():
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(capture_dir.path_join("ui3-advancing.png")) == OK, "capture ui3-advancing")
	sandbox.hold_day = false
	check(await until(func() -> bool: return not finished.is_empty()), "UI3 the day finishes")
	check(finished.size() == 1 and finished[0].get("ok", false) and int(sandbox.state().day) == day_after, "UI3 the day is committed once")
	await process_frame
	check(not bar._advancing.visible, "UI3 the label goes once the day is done")
	check(workspace.save_workspace(AFTER_ASYNC).ok and saved(AFTER_ASYNC) == saved(AFTER_SYNC), "UI3 the same world as the synchronous day (the saves are equal)")
	check(workspace.load_workspace(AFTER_ASYNC).ok and workspace.save_workspace(AFTER_ASYNC).ok and saved(AFTER_ASYNC) == saved(AFTER_SYNC), "UI3 saved and loaded again, unchanged")
	sandbox.advancing_shown_after_ms = 300
	await ui3_bench(BEFORE)
	sandbox.background_compute = false
	for path: String in [BEFORE, AFTER_SYNC, AFTER_ASYNC]: DirAccess.remove_absolute(ProjectSettings.globalize_path(path))


## UI3: the bench's request with its start prepared off the main thread is
## the synchronous request (the saves after it are equal).
func ui3_bench(before: String) -> void:
	const SYNC := "user://ui3-bench-sync.json"
	const ASYNC := "user://ui3-bench-async.json"
	var request := func(background: bool, path: String) -> void:
		check(workspace.load_workspace(before).ok, "UI3 bench from the same save")
		sandbox.background_compute = background
		await navigate("lab_bench")
		var bench: Control = current_scene
		await frames()
		check(bench.perform({"Observe": {"vessel": "unknown-a"}}).get("draft", false), "UI3 a draft")
		var asked: Dictionary = bench.request_draft()
		if background:
			check(asked.get("pending", false) and bench.requesting and bench._request.disabled and sandbox.research_requesting, "UI3 the request button off while the start is prepared")
			var preparing: Label = bench.find_child("ResearchPreparing", true, false)
			check(preparing != null and preparing.text == tr("research_work.request.preparing") and preparing.theme_type_variation == "MutedLabel" and preparing.get_index() == bench._request.get_parent().get_index() + 1, "UI3 the preparing line below the request buttons")
			if not capture_dir.is_empty():
				sandbox.hold_requests = true
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(capture_dir.path_join("ui3-bench-preparing.png")) == OK, "capture ui3-bench-preparing")
				sandbox.hold_requests = false
			check(await until(func() -> bool: return not bench.requesting), "UI3 the request is made")
			await process_frame
			check(bench.find_child("ResearchPreparing", true, false) == null, "UI3 the preparing line goes once requested")
		check(bench.draft.is_empty() and int(sandbox.research_state().running_count) >= 1, "UI3 the work runs")
		sandbox.elapsed_hours = 0.0
		check(workspace.save_workspace(path).ok, "UI3 save after the request")
	await request.call(false, SYNC)
	await request.call(true, ASYNC)
	sandbox.background_compute = false
	check(saved(ASYNC) == saved(SYNC), "UI3 the request off the main thread is the synchronous one")
	for path: String in [SYNC, ASYNC]: DirAccess.remove_absolute(ProjectSettings.globalize_path(path))


## MET1c (docs/design/met1c-screens.md): 「冶金の実験」 from the bench header.
## Samples (a survey's land sample, the bench's lots), weighing and the
## furnace as research work, the iron assay drafted and requested at once,
## the results, the refusals' sentences, the notebook's record and a save.
func met1c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("met1c-" + name + ".png")) == OK, "capture met1c " + name)


func met1c_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += met1c_text(child)
	return text


func met1c_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "met-", "material.", "metallurgy_panel.", "RUST_", "Hematite", "Quartz", "%s", "%d", "{"]:
		check(not text.contains(token), "MET1c " + where + " shows no internal text " + token)


## Days until the panel's work has arrived (its pending line is gone).
func met1c_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("metallurgy")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "MET1c the work is done today")
	else:
		check(job.get("expected_day") != null, "MET1c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "MET1c days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("metallurgy").is_empty(), "MET1c the work has arrived")


func metallurgy() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	# A land sample of the survey (the limestone deposit mine1b mines).
	var regions: Node = root.get_node("RegionWorkspace")
	var surveyed: Dictionary = regions.survey(Vector2(28500, 25000))
	check(surveyed.get("ok", false), "MET1c a survey sample is taken")
	await navigate("lab_bench")
	var bench: Control = current_scene
	# UI4: the screen is chosen from the header's 「実験の画面 ▾」 menu.
	var open_button: MenuButton = BenchMenu.menu(bench)
	check(BenchMenu.text(bench, "OpenMetallurgy") == tr("metallurgy_panel.title"), "MET1c the bench's experiment menu lists the metallurgy screen")
	check(open_button != null and open_button.get_global_rect().end.x <= 1281, "MET1c the header's experiment menu is on the screen")
	check(BenchMenu.choose(bench, "OpenMetallurgy"), "MET1c the metallurgy screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("MetallurgyPanel", true, false)
	check(panel != null, "MET1c the panel opens")
	if panel == null: return
	for column in ["MetallurgySamplesScroll", "MetallurgyOperationsScroll", "MetallurgyNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "MET1c three columns on the screen: " + column)
	# The report has not arrived: the sample is listed and refused.
	var sources: OptionButton = panel.sources
	var survey_index := -1
	for index in sources.item_count:
		if str(panel._sources[index].kind) == "survey": survey_index = index
	check(survey_index >= 0 and sources.get_item_text(survey_index).begins_with(tr("metallurgy_panel.name.field_sample")), "MET1c the survey sample is listed")
	sources.select(survey_index)
	panel._render_source()
	check(panel.receive_button.visible, "MET1c the receive button for a survey sample")
	var early: Dictionary = panel.receive()
	check(not early.get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.not_reported"), "MET1c a sample without its report is refused")
	# MET1d-1.1 (design 「追加 2」9): a logging camp in region 1 puts wood in the
	# warehouse during the same days; the bench lists it and takes grams of it.
	var camp: Dictionary = sandbox.session.call("build_works_in", regions.session, 1, "logging_camp", 33500, 19500, 0.5, -1)
	check(camp.get("ok", false), "MET1d-1.1 a logging camp in region 1 " + JSON.stringify(camp.get("error", {})))
	check(sandbox.advance_days(2).get("ok", false), "MET1c the report arrives")
	panel.refresh()
	check(panel.warehouse_lot_name({"item": "wood_broadleaf"}) == tr("works.item.wood_broadleaf") and panel.warehouse_lot_name({"item": "wood_conifer"}) == tr("works.item.wood_conifer"), "MET1d-1.1 both wood kinds are named for the bench")
	var wood_index := -1
	for index in sources.item_count:
		if str(panel._sources[index].get("key", "")) in ["works:wood_conifer", "works:wood_broadleaf", "works:wood"]: wood_index = index
	check(wood_index >= 0 and str(panel._sources[wood_index].get("key", "")) == "works:wood_conifer" and sources.get_item_text(wood_index).begins_with(tr("works.item.wood_conifer")), "MET1d-1.1 the warehouse's wood in the bench's list")
	if wood_index >= 0:
		sources.select(wood_index)
		panel._render_source()
		panel.grams.value = 10.0
		var taken: Dictionary = panel.weigh()
		check(taken.get("ok", false) and taken.get("draft", false), "MET1d-1.1 grams of the warehouse's wood go to the bench " + panel.status.text)
		panel.clear_draft()
	if camp.get("ok", false):
		check(sandbox.session.call("remove_works_in", regions.session, 1, int(camp.works_id)).get("ok", false), "MET1d-1.1 the camp is removed")
	survey_index = -1
	for index in sources.item_count:
		if str(panel._sources[index].kind) == "survey": survey_index = index
	sources.select(survey_index)
	panel._render_source()
	check(panel.receive_button.visible and sources.get_item_text(survey_index) == tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), regions.region_name(1), int(sources.get_item_text(survey_index).get_slice(" ", sources.get_item_text(survey_index).get_slice_count(" ") - 2))], "MET1c the survey sample's item")
	sources.show_popup()
	await met1c_capture("sample-list")
	sources.get_popup().hide()
	var received: Dictionary = panel.receive()
	check(received.get("ok", false), "MET1c the survey's land sample is received " + panel.status.text)
	if received.get("ok", false):
		check(not panel.receive().get("ok", true), "MET1c a received sample is not listed again")
		check(str(panel._source().get("kind", "")) == "bench" and sources.get_item_text(sources.selected).begins_with(tr("metallurgy_panel.name.field_sample")), "MET1c the received sample is on the bench as a ground sample")
	# MET1c-2 the items: a received sample and the standard bench's stock
	# with their grams.
	var received_text := sources.get_item_text(sources.selected)
	check(received_text == tr("metallurgy_panel.item_received") % [tr("metallurgy_panel.name.field_sample"), "1,000"], "MET1c-2 the received sample's item: " + received_text)
	var ore_index := -1
	for index in sources.item_count:
		if sources.get_item_text(index) == tr("metallurgy_panel.item_standard") % [tr("metallurgy_panel.name.ore"), "50"]: ore_index = index
	check(ore_index >= 0, "MET1c-2 the bench's ore is listed with its grams")
	# The weighing and the furnace in one draft, requested as one work.
	sources.select(ore_index)
	panel._render_source()
	panel.grams.value = 2.0
	check(panel.weigh().get("draft", false) and panel.find_child("DraftStep_1", true, false) != null, "MET1c-2 the weighing goes into the draft")
	panel.atmosphere.select(1)
	panel.refresh()
	check(panel.pack.visible, "MET1c the packing carbon input when packed in charcoal")
	check(panel.fire().get("draft", false) and panel.draft.size() == 2, "MET1c-2 with a draft open the furnace goes after the weighing")
	await frames()
	check(panel.draft_estimate.visible and panel.draft_estimate.text.begins_with(tr("research_work.panel.estimate_time").split("%s")[0]), "MET1c-2 the draft has its estimate")
	check(not panel.fire_estimate.visible, "MET1c-2 no separate furnace estimate while a draft is open")
	met1c_clean(panel, "with the furnace draft")
	await met1c_capture("panel")
	check(panel.request_draft().get("ok", false) and panel.draft.is_empty(), "MET1c-2 the draft is requested")
	await frames()
	var job: Dictionary = PanelWork.pending("metallurgy")
	check(panel.pending_line.text == tr("research_work.panel.arrives") % int(job.get("expected_day", 0)), "MET1c the result day is shown")
	check((panel.find_child("FireCrucible", true, false) as Button).disabled, "MET1c the panel waits for its work")
	var named := false
	for item: Dictionary in sandbox.research_state().get("jobs", []):
		if PanelWork.ResearchJobs.job_name(item) == tr("research_work.job.panel_name") % [tr("metallurgy_panel.title"), tr("metallurgy_panel.crucible.fire")]: named = true
	check(named, "MET1c-2 the weighing and furnace work is named by the furnace")
	await met1c_capture("requested")
	await met1c_deliver(panel)
	var products: Array = panel.results.get_children().filter(func(n): return str(n.name).begins_with("MetallurgyProduct_"))
	check(products.size() == 2 and str(products[0].text).begins_with(tr("metallurgy_panel.name.crucible")) and str(products[1].text).begins_with(tr("metallurgy_panel.name.pack_residue")), "MET1c the furnace's products are weighed")
	var seen_product := panel.find_child("MetallurgyAppearance_1", true, false) as Label
	var seen_residue := panel.find_child("MetallurgyAppearance_2", true, false) as Label
	check(seen_product != null and seen_product.text == tr("metallurgy_panel.observation") % [tr("metallurgy_panel.name.crucible"), tr("research_notebook.color_name.grey"), tr("metallurgy_panel.magnetic")], "MET1c-2 the reduced iron is grey and magnetic")
	check(seen_residue != null and seen_residue.text == tr("metallurgy_panel.observation") % [tr("metallurgy_panel.name.pack_residue"), tr("research_notebook.color_name.black"), tr("metallurgy_panel.not_magnetic")], "MET1c-2 the charcoal left is black and not magnetic")
	check(met1c_text(panel.results).contains(tr("metallurgy_panel.crucible.note")) and met1c_text(panel.results).contains(tr("metallurgy_panel.fuel_note")), "MET1c-2 the equilibrium bound and the fuel are said under the result")
	met1c_clean(panel, "after the furnace")
	await met1c_capture("furnace-result")
	# The notebook has the run, named by its conditions, and what was seen.
	var crucible_method := tr("saved_text.metallurgy.crucible").format({"temperature": "1000", "atmosphere": tr("metallurgy_panel.crucible.charcoal"), "minutes": "60"})
	var recorded := false
	var observed := false
	for item: Dictionary in workspace.notebook.get_state().records:
		if SavedText.display(item.metadata.method) == crucible_method:
			recorded = true
			for step: Dictionary in item.steps:
				for observation: Dictionary in step.report.get("observations", []):
					if load("res://scripts/research_notebook.gd").observation_text(observation.kind, str(observation.get("vessel", ""))) == seen_product.text: observed = true
	check(recorded, "MET1c the record's method names the furnace run")
	check(observed, "MET1c-2 the notebook keeps what was seen of the product")
	check(met1c_text(panel.records).contains(crucible_method) and met1c_text(panel.records).contains(tr("research_work.notebook.dates").split("%d")[0]), "MET1c the notebook column lists the record with its days")
	# The notebook column: a claim and a prospective prediction before the
	# assay; the assay's reading as evidence after it.
	panel.claim.text = "iron in the ore"
	check(panel.create_claim().get("ok", false) and panel._claim_id() > 0, "MET1c-2 the panel's claim")
	panel.predicted.value = 28.0
	panel.tolerance.value = 1.0
	check(panel.predicted_label.text == tr("metallurgy_panel.predict_iron") % 28.0, "MET1c-2 the prediction's input")
	check(panel.predict().get("ok", false), "MET1c-2 the prediction is registered " + panel.status.text)
	# The iron assay as one work: the weighing and every step drafted.
	sources.select(ore_index)
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(tr("metallurgy_panel.name.ore")): sources.select(index)
	panel._render_source()
	panel.grams.value = 0.5
	panel.weigh()
	for step in ["digest", "filter", "wash", "ammonia", "filter", "wash", "ignite", "weigh"]:
		panel.add_step(step)
	panel.calculate()
	await frames()
	check(panel.draft.size() == 10 and panel.find_child("DraftStep_10", true, false) != null, "MET1c-2 the weighing and the assay steps go into the draft")
	check(SavedText.WORK_ACTIONS.has(panel.draft_action(panel._draft_steps())) and panel.draft_action(panel._draft_steps()) == "iron_assay", "MET1c-2 the assay work is named by the assay")
	check(panel.draft_estimate.visible and not panel.draft_estimate.text.is_empty(), "MET1c the draft has its estimate")
	met1c_clean(panel, "with the draft")
	var left: ScrollContainer = panel.find_child("MetallurgySamplesScroll", true, false)
	for index in range(3): await process_frame
	left.scroll_vertical = int(left.get_v_scroll_bar().max_value)
	await met1c_capture("assay-draft")
	check(panel.request_draft().get("ok", false) and panel.draft.is_empty(), "MET1c the assay is requested")
	await met1c_deliver(panel)
	check(panel.iron_line.visible and panel.iron_line.text.begins_with(tr("metallurgy_panel.assay.result").split("%.2f")[0]) and panel.iron_line.text.contains("%（"), "MET1c-2 the iron fraction line, no space before %")
	var assay: Dictionary = panel.session.get_state().assay
	check(absf(float(assay.iron.value) - 0.4 * 2.0 * 55.845 / 159.687) < 0.003, "MET1c the iron fraction is the ore's within the weighing error")
	var assayed := false
	for item: Dictionary in workspace.notebook.get_state().records:
		if SavedText.display(item.metadata.method) == tr("saved_text.metallurgy.assay"): assayed = true
	check(assayed, "MET1c the assay record names the gravimetric assay")
	var source: Dictionary = panel.evidence_source()
	check(str(source.get("rationale", "")) == SavedText.METALLURGY_ASSAY, "MET1c-2 the evidence is the assay's iron fraction")
	check(panel.link_evidence().get("ok", false), "MET1c-2 the assay is linked as evidence " + panel.status.text)
	var claim_state: Dictionary = panel._claim()
	var rationale_shown := false
	for linked: Dictionary in claim_state.get("evidence", {}).values():
		if SavedText.display(linked.rationale) == tr("saved_text.metallurgy.assay"): rationale_shown = true
	check(rationale_shown and panel.study_line.visible and panel.study_line.text.contains("iron in the ore"), "MET1c-2 the claim with its evidence and stage")
	var stated := false
	for registered: Dictionary in claim_state.get("predictions", {}).values():
		if SavedText.display(registered.prediction.statement) == tr("saved_text.metallurgy.prediction").format({"value": "28.0"}): stated = true
	check(stated, "MET1c-2 the prediction's statement")
	await met1c_capture("assay-result")
	# 「器具を洗う」: the used glassware comes back.
	check(int(panel.session.get_state().sets_left) == 8 - 1, "MET1c-2 one glassware set is in use")
	panel.find_child("AssayClean", true, false).pressed.emit()
	check(panel.draft.size() == 1 and panel.request_draft().get("ok", false), "MET1c-2 the washing is requested")
	await met1c_deliver(panel)
	check(int(panel.session.get_state().sets_left) == 8, "MET1c-2 the glassware is washed and back")
	# Refusals: an assay step without a weighed sample, a step out of order,
	# the retort outside its data, 900 C at bench scale, coal in the crucible.
	panel.add_step("digest")
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.sample_short"), "MET1c a step without a weighed sample is refused")
	panel.clear_draft()
	panel.add_step("filter")
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.order"), "MET1c-2 a step out of order is refused")
	panel.clear_draft()
	var coal_index := -1
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(tr("metallurgy_panel.name.coal")): coal_index = index
	sources.select(coal_index)
	panel._render_source()
	panel.grams.value = 5.0
	panel.weigh()
	check(panel.request_draft().get("ok", false), "MET1c the coal is weighed")
	await met1c_deliver(panel)
	check(not panel.carbonize().get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.retort_range"), "MET1c the retort refuses outside its data")
	panel.final_temperature.value = 900
	check(not panel.carbonize().get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.no_pilot"), "MET1c 900 C at bench scale has no pilot test")
	check(not panel.fire().get("ok", false) and panel.status.text == tr("metallurgy_panel.refusal.unsupported"), "MET1c coal is not a crucible charge")
	# MET1d-1 (MET1c's leftovers): the wash water's refusal and the notebook's
	# names of the retort's solids (by their containers: 500 ℃ semicoke, wood charcoal).
	check(panel.get_script().refusal_text({"error": {"kind": "metallurgy", "code": "water_short"}}) == tr("metallurgy_panel.refusal.water_short"), "MET1d-1 the wash water refusal")
	var notebook_view: GDScript = load("res://scripts/research_notebook.gd")
	check(notebook_view.vessel_name("met-semicoke-4") == tr("metallurgy_panel.name.char") and notebook_view.vessel_name("met-woodchar-4") == tr("metallurgy_panel.name.charcoal") and notebook_view.vessel_name("met-coke-4") == tr("metallurgy_panel.name.coke"), "MET1d-1 the notebook names the retort's solids")
	await met1c_capture("refusal")
	# UI3: the estimate and the request are worked out off the main thread.
	sandbox.background_compute = true
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(tr("metallurgy_panel.name.ore")): sources.select(index)
	panel._render_source()
	panel.grams.value = 0.5
	panel.weigh()
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "MET1c-2 UI3 the estimate is worked out off the main thread")
	check(await until(func(): return panel._estimating.is_empty()), "MET1c-2 UI3 the estimate arrives")
	check(panel.draft_estimate.visible and panel.draft_estimate.text.begins_with(tr("research_work.panel.estimate_time").split("%s")[0]), "MET1c-2 UI3 the estimate is shown")
	var begun: Dictionary = panel.request_draft()
	check(begun.get("pending", false) and panel._working and (panel.find_child("FireCrucible", true, false) as Button).disabled, "MET1c UI3 the request is prepared off the main thread")
	check(await until(func(): return not panel._working), "MET1c UI3 the request is made")
	check(not PanelWork.pending("metallurgy").is_empty() and panel.status.text == panel.pending_line.text, "MET1c UI3 the work waits and the status says when")
	sandbox.background_compute = false
	await met1c_deliver(panel)
	# Saved and loaded with the rest of the workspace (an empty plot, as UI3
	# does: the market check above leaves a plot that does not load).
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	var exported: String = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "MET1c the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "MET1c the workspace loads " + JSON.stringify(loaded.get("error", {})))
	check(workspace.ensure_metallurgy().export_json() == exported, "MET1c the bench is the same after loading")
	panel.get_parent().queue_free()
	await frames()
	sandbox.background_compute = false


## CER1c (docs/design/cer1c-screens.md): 「窯業の実験」 from the bench header,
## its two benches, every operation drafted and requested as research work,
## what is seen, the strength and why it is not evaluated, the refusals'
## sentences, the notebook column (record methods, prediction, evidence)
## and a save.
func cer1c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("cer1c-" + name + ".png")) == OK, "capture cer1c " + name)


func cer1c_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "cer-", "lime-", "material.", "ceramics_panel.", "metallurgy_panel.", "RUST_", "Quartz", "Calcite", "Kaolinite", "por-", "Microcline", "Albite", "Muscovite", "%s", "%d", "{"]:
		check(not text.contains(token), "CER1c " + where + " shows no internal text " + token)


func cer1c_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("ceramics")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "CER1c the work is done today")
	else:
		check(job.get("expected_day") != null, "CER1c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "CER1c days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("ceramics").is_empty(), "CER1c the work has arrived")


## Request the panel's draft; true when it was requested.
func cer1c_request(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "CER1c " + what + " is requested " + panel.status.text)
	return response.get("ok", false)


func cer1c_choose(control: OptionButton, text: String) -> bool:
	for index in control.item_count:
		if control.get_item_text(index) == text:
			control.select(index)
			control.item_selected.emit(index)
			return true
	return false


## CER1c-2: the newest reading linked as a validation of the bench's latest
## prediction (against its first evidence).
func cer1c_validated(panel: Control, limits_node: String, what: String, expected: Array = []) -> void:
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "CER1c-2 the " + what + " validation is linked " + panel.status.text)
	await note2c_stage(panel, limits_node, "CER1c-2 " + what, expected)


## NOTE2c (docs/research/NOTE2c.md): the claim's sentence is its hypothesis
## (the screens have no hypothesis field), and the newest evidence is judged
## by version 2: verified when nothing holds it back, else a candidate whose
## reasons the column shows.
func note2c_stage(panel: Control, limits_node: String, what: String, expected: Array) -> void:
	var claim: Dictionary = panel._claim()
	check(str(claim.get("hypothesis", "")) == str(claim.get("statement", "-")), what + " the claim's sentence is its hypothesis")
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.get("id", 0))).get("assessment", {})
	var newest: Dictionary = {}
	for explained: Dictionary in assessed.get("explanations", []):
		if newest.is_empty() or int(explained.evidence) > int(newest.evidence): newest = explained
	var stage := "Verified" if expected.is_empty() else "Candidate"
	check(str(assessed.get("stage", "")) == stage and Array(newest.get("limitations", [])) == expected, what + " the claim is " + stage + ": " + JSON.stringify(assessed))
	panel.role.select(0)
	panel.refresh()
	await frames()
	check(panel.study_line.text.begins_with(str(panel.View.STAGES.get(stage, "?"))), what + " the column shows the stage: " + panel.study_line.text)
	var line: Label = panel.find_child(limits_node, true, false)
	check(line != null and line.visible == not expected.is_empty(), what + " the column says why it does not count yet")


func ceramics() -> void:
	sandbox.research_time = true
	sandbox.background_compute = false
	var regions: Node = root.get_node("RegionWorkspace")
	# A land sample whose report arrives while the lime cures.
	check(regions.survey(Vector2(28600, 25100)).get("ok", false), "CER1c a survey sample is taken")
	await navigate("lab_bench")
	var bench: Control = current_scene
	# UI4: the screen is chosen from the header's 「実験の画面 ▾」 menu.
	var open_button: MenuButton = BenchMenu.menu(bench)
	check(BenchMenu.text(bench, "OpenCeramics") == tr("ceramics_panel.title"), "CER1c the bench's experiment menu lists the ceramics screen")
	check(open_button != null and open_button.get_global_rect().end.x <= 1281, "CER1c the header's experiment menu is on the screen")
	var last_button: Control = bench.find_child("ResetExperiment", true, false)
	check(last_button != null and last_button.get_global_rect().end.x <= 1281, "CER1c the header's last button is on the screen too")
	check(BenchMenu.choose(bench, "OpenCeramics"), "CER1c the ceramics screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("CeramicsPanel", true, false)
	check(panel != null, "CER1c the panel opens")
	if panel == null: return
	for column in ["CeramicsSamplesScroll", "CeramicsOperationsScroll", "CeramicsNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "CER1c three columns on the screen: " + column)
	check(panel.tab_glass.text == tr("ceramics_panel.tab.glass") and panel.tab_lime.text == tr("ceramics_panel.tab.lime") and panel.tab_glass.button_pressed, "CER1c the switch shows the glass first")
	# ガラス：配合 (the standard stocks with their grams), weighed as work.
	var sand: OptionButton = panel.batch_rows[0].sources
	check(sand.get_item_text(sand.selected) == tr("metallurgy_panel.item_standard") % [tr("ceramics_panel.name.sand"), "500"], "CER1c the sand row's standard stock: " + sand.get_item_text(sand.selected))
	var survey_listed := false
	for item: Dictionary in panel.batch_rows[0].items: if str(item.kind) == "survey": survey_listed = true
	check(survey_listed and not panel.batch_rows[1].items.any(func(i): return str(i.kind) == "survey"), "CER1c a survey's land sample may go in the sand row, not in the soda ash row")
	check(panel.weigh_batch().get("draft", false) and panel.find_child("DraftStep_1", true, false) != null, "CER1c the batch weighing goes into the draft")
	await frames()
	check(panel.draft_estimate.visible and panel.draft_estimate.text.begins_with(tr("research_work.panel.estimate_time").split("%s")[0]), "CER1c the draft has its estimate: " + panel.draft_estimate.text)
	var job_named := false
	if cer1c_request(panel, "the batch"):
		await frames()
		var job: Dictionary = PanelWork.pending("ceramics")
		check(panel.pending_line.text == tr("research_work.panel.arrives") % int(job.get("expected_day", 0)) and panel.status.text == panel.pending_line.text, "CER1c the result day is shown")
		for item: Dictionary in sandbox.research_state().get("jobs", []):
			if PanelWork.ResearchJobs.job_name(item) == tr("research_work.job.panel_name") % [tr("ceramics_panel.title"), tr("ceramics_panel.glass.weigh_batch")]: job_named = true
		check(job_named, "CER1c the work is named by the panel and the batch weighing")
		check((panel.find_child("Melt", true, false) as Button).disabled and not panel.tab_lime.disabled, "CER1c the panel waits for the work (the switch stays)")
		await cer1c_deliver(panel)
	check(panel.batch_line.visible and panel.batch_line.text == tr("ceramics_panel.glass.batch_guide") % ["133.6", "113.7"], "CER1c the batch guide from the readings: " + panel.batch_line.text)
	cer1c_clean(panel, "with the batch")
	# The guide line is under the rows: the left column is scrolled to it.
	(panel.find_child("Melt", true, false) as Button).pressed.emit()
	await frames()
	panel._left_scroll.scroll_vertical = int(panel._left_scroll.get_v_scroll_bar().max_value)
	await cer1c_capture("glass-batch")
	panel.clear_draft()
	# Melted at 1450 C for two days, looked at and weighed.
	panel.melt_temperature.value = 1450
	panel.melt_hold.value = 2880
	(panel.find_child("Melt", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveGlass", true, false) as Button).pressed.emit()
	(panel.find_child("WeighGlass", true, false) as Button).pressed.emit()
	check(panel.draft.size() == 3 and panel.draft_action(panel._draft_steps()) == "melt", "CER1c the melt, look and weighing in one draft named by the melt")
	if cer1c_request(panel, "the melt"): await cer1c_deliver(panel)
	var seen := panel.find_child("GlassObservation", true, false) as Label
	var melted_line: String = View_line([tr("ceramics_panel.glass.state.melted"), tr("ceramics_panel.glass.color.pale_green"), tr("ceramics_panel.glass.stones.none"), tr("ceramics_panel.glass.bubbles.few"), tr("ceramics_panel.glass.shape.lump")])
	check(seen != null and seen.text == melted_line, "CER1c what is seen of the melt: " + (seen.text if seen != null else ""))
	var weighed := panel.find_child("GlassWeighed", true, false) as Label
	check(weighed != null and weighed.text.begins_with(tr("metallurgy_panel.name.crucible")), "CER1c the melt is weighed")
	for key: String in panel.GLASS_NOTES: check(met1c_text(panel.glass_results).contains(tr(key)), "CER1c the glass note under the result: " + key)
	cer1c_clean(panel, "after the melt")
	await cer1c_capture("glass-melted")
	# Formed at 1000 C and annealed.
	(panel.find_child("FormGlass", true, false) as Button).pressed.emit()
	(panel.find_child("Anneal", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveGlass", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the forming"): await cer1c_deliver(panel)
	seen = panel.find_child("GlassObservation", true, false) as Label
	var formed_line: String = View_line([tr("ceramics_panel.glass.state.melted"), tr("ceramics_panel.glass.color.pale_green"), tr("ceramics_panel.glass.stones.none"), tr("ceramics_panel.glass.bubbles.few"), tr("ceramics_panel.glass.shape.formed"), tr("ceramics_panel.glass.cooling.cooled")], tr("ceramics_panel.tab.glass"))
	check(seen != null and seen.text == formed_line, "CER1c what is seen of the formed glass: " + (seen.text if seen != null else ""))
	var records_text := met1c_text(panel.records)
	for method in [tr("saved_text.ceramics.glass_melt").format({"temperature": "1450", "minutes": "2880"}), tr("saved_text.ceramics.glass_form").format({"temperature": "1000"})]:
		check(records_text.contains(method), "CER1c the notebook column lists the record " + method + ": " + records_text)
	check(records_text.contains(tr("research_work.job.panel_name") % [tr("ceramics_panel.title"), tr("ceramics_panel.glass.weigh_batch")]), "CER1c a weighing only is named by the work")
	# The notebook column: a claim, its prediction and the evidence.
	panel.claim.text = "cer1c glass claim"
	check(panel.create_claim().get("ok", false), "CER1c a claim for the glass")
	# CER1c-2: the glass's mass, which the balance reads.
	panel.predicted.value = 113.7
	panel.tolerance.value = 1.0
	check(panel.predicted_label.text == tr("ceramics_panel.glass.predict") % "113.7", "CER1c the prediction's input: " + panel.predicted_label.text)
	check(panel.predict().get("ok", false), "CER1c the prediction is registered " + panel.status.text)
	check(panel.link_evidence().get("ok", false), "CER1c the evidence is linked " + panel.status.text)
	var linked := ""
	var stated := ""
	for item: Dictionary in workspace.notebook.get_state().get("claims", []):
		if str(item.statement) != "cer1c glass claim": continue
		for evidence: Dictionary in item.get("evidence", {}).values(): linked = SavedText.display(evidence.rationale)
		for registered: Dictionary in item.get("predictions", {}).values(): stated = SavedText.display(registered.prediction.statement)
	check(linked == tr("saved_text.ceramics.rationale_glass_mass"), "CER1c-2 the evidence's rationale is the glass's weighing: " + linked)
	check(stated == tr("saved_text.ceramics.prediction_glass_mass").format({"value": "113.7"}), "CER1c-2 the prediction's statement: " + stated)
	cer1c_clean(panel, "after the forming")
	await cer1c_capture("glass-formed")
	# The refusals' sentences (the bench is unchanged).
	var exported: String = panel.session.export_json()
	(panel.find_child("FormGlass", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("ceramics_panel.glass.refusal.already_worked"), "CER1c forming twice is refused: " + panel.status.text)
	panel.clear_draft()
	panel.melt_temperature.value = 1600
	panel.weigh_batch()
	(panel.find_child("Melt", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("ceramics_panel.glass.refusal.furnace_range"), "CER1c the furnace's range: " + panel.status.text)
	check(panel.session.export_json() == exported, "CER1c a refusal leaves the benches")
	cer1c_clean(panel, "with a refusal")
	await frames()
	panel._left_scroll.scroll_vertical = int(panel._left_scroll.get_v_scroll_bar().max_value)
	await cer1c_capture("glass-refusal")
	panel.clear_draft()
	for code in panel.GLASS_REFUSALS: check(panel.refusal_text({"error": {"kind": "glass", "code": code}}) != panel.refusal_text({"error": {"kind": "glass", "code": "input"}}), "CER1c a glass sentence for " + code)
	# CER1c-2: another melt of the same batch, weighed after the prediction,
	# validates it (another record and method): the claim is verified.
	panel.melt_temperature.value = 1450
	panel.melt_hold.value = 60
	panel.weigh_batch()
	(panel.find_child("Melt", true, false) as Button).pressed.emit()
	(panel.find_child("WeighGlass", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the second melt"): await cer1c_deliver(panel)
	await cer1c_validated(panel, "CeramicsLimits", "glass")
	await cer1c_capture("glass-verified")
	# 石灰と結合材：焼く、消化する.
	panel.tab_lime.pressed.emit()
	await frames()
	check(panel.lime_center.visible and not panel.glass_center.visible and panel.predicted_label.text == tr("ceramics_panel.lime.predict") % "0.20", "CER1c the switch shows the lime bench")
	check(cer1c_choose(panel.lime_source.sources, tr("metallurgy_panel.item_standard") % [tr("ceramics_panel.name.limestone"), "1,000"]), "CER1c the limestone is chosen")
	panel.lime_grams.value = 50
	panel.sample()
	(panel.find_child("Calcine", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveLime", true, false) as Button).pressed.emit()
	(panel.find_child("WeighLime", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the burn"): await cer1c_deliver(panel)
	seen = panel.find_child("LimeObservation", true, false) as Label
	check(seen != null and seen.text == tr("metallurgy_panel.observation").split("%s")[0] + tr("ceramics_panel.name.burnt") + tr("metallurgy_panel.observation").split("%s")[1] + tr("ceramics_panel.lime.unburnt.none") + tr("metallurgy_panel.observation").split("%s")[3], "CER1c what is seen of the burnt lime: " + (seen.text if seen != null else ""))
	weighed = panel.find_child("LimeWeighed", true, false) as Label
	check(weighed != null and weighed.text.begins_with(tr("ceramics_panel.name.burnt")), "CER1c the burnt lime is weighed")
	check(met1c_text(panel.records).contains(tr("saved_text.ceramics.lime_calcine").format({"temperature": "1000", "minutes": "120", "ventilation": tr("ceramics_panel.lime.furnace_air")})), "CER1c the burn's record method")
	cer1c_clean(panel, "after the burn")
	await cer1c_capture("lime-burnt")
	panel.slake_water.value = 56
	(panel.find_child("Slake", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveLime", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the slaking"): await cer1c_deliver(panel)
	seen = panel.find_child("LimeObservation", true, false) as Label
	check(seen != null and seen.text.begins_with(tr("ceramics_panel.name.slaked")) and seen.text.contains(tr("ceramics_panel.lime.unslaked.none")) and seen.text.contains(tr("ceramics_panel.lime.heated")), "CER1c what is seen of the slaked lime: " + (seen.text if seen != null else ""))
	check(met1c_text(panel.records).contains(tr("saved_text.ceramics.lime_slake")), "CER1c the slaking's record method")
	await cer1c_capture("lime-slaked")
	# Slaking again: nothing burnt is left.
	(panel.find_child("Slake", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("ceramics_panel.lime.refusal.not_quicklime"), "CER1c only quicklime is slaked: " + panel.status.text)
	panel.clear_draft()
	# 練る (the standard slaked lime, 15:85 as NBS T308), briquettes, a week in
	# the room's air, looked at.
	check(cer1c_choose(panel.mortar_rows[0].sources, tr("metallurgy_panel.item_standard") % [tr("ceramics_panel.name.slaked_lime"), "1,000"]), "CER1c the bench's slaked lime for the mortar")
	panel.mix_mortar()
	(panel.find_child("Mould", true, false) as Button).pressed.emit()
	panel.cure_days.value = 7
	(panel.find_child("Cure", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveLime", true, false) as Button).pressed.emit()
	check(panel.draft_action(panel._draft_steps()) == "mould", "CER1c the mortar's work is named by the moulding")
	if cer1c_request(panel, "the curing"): await cer1c_deliver(panel)
	seen = panel.find_child("LimeObservation", true, false) as Label
	check(seen != null and seen.text.begins_with(tr("ceramics_panel.name.specimen_number") % 1) and seen.text.contains(tr("ceramics_panel.lime.specimen.dry")), "CER1c what is seen of the cured specimen: " + (seen.text if seen != null else ""))
	records_text = met1c_text(panel.records)
	check(records_text.contains(tr("saved_text.ceramics.lime_mould").format({"shape": tr("ceramics_panel.lime.shape.briquette"), "count": "2"})), "CER1c the moulding's record method: " + records_text)
	cer1c_clean(panel, "after the curing")
	await cer1c_capture("lime-cured")
	# 強度を試す: a stress from NBS T308 (7 days, 15:85), compression not
	# evaluated (no series), with the strength note.
	panel.test_mode.select(0)
	(panel.find_child("TestStrength", true, false) as Button).pressed.emit()
	panel.test_mode.select(1)
	(panel.find_child("TestStrength", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the tests"): await cer1c_deliver(panel)
	var tension := panel.find_child("LimeStrength_1", true, false) as Label
	var compression := panel.find_child("LimeStrength_2", true, false) as Label
	check(tension != null and tension.text.contains(tr("ceramics_panel.lime.strength.tension_mpa").split("%s")[0]) and tension.text.contains("MPa"), "CER1c the tension test gives a stress: " + (tension.text if tension != null else ""))
	check(compression != null and compression.text.ends_with(tr("ceramics_panel.lime.strength.unevaluated") % tr("ceramics_panel.lime.reason.no_series")), "CER1c compression is not evaluated, with its reason: " + (compression.text if compression != null else ""))
	check(met1c_text(panel.lime_results).contains(tr("ceramics_panel.lime.note.strength")), "CER1c the strength note")
	check(met1c_text(panel.records).contains(tr("saved_text.ceramics.lime_test").format({"mode": tr("ceramics_panel.lime.mode.tension")})), "CER1c the test's record method")
	cer1c_clean(panel, "after the tests")
	await cer1c_capture("lime-strength")
	# CER1c-2: the machine's reading as evidence and a prediction; then a new
	# mortar's briquette (validation) and a cylinder, whose broken face shows
	# its carbonated depth.
	panel.claim.text = "cer1c lime claim"
	check(panel.create_claim().get("ok", false), "CER1c-2 a claim for the lime")
	check(panel.link_evidence().get("ok", false), "CER1c-2 the strength reading is linked " + panel.status.text)
	panel.predicted.value = 0.21
	panel.tolerance.value = 0.03
	check(panel.predicted_label.text == tr("ceramics_panel.lime.predict") % "0.21", "CER1c-2 the strength prediction's input")
	check(panel.predict().get("ok", false), "CER1c-2 the strength prediction is registered " + panel.status.text)
	panel.mix_mortar()
	panel.mould_shape.select(0)
	(panel.find_child("Mould", true, false) as Button).pressed.emit()
	(panel.find_child("Cure", true, false) as Button).pressed.emit()
	panel.test_mode.select(0)
	(panel.find_child("TestStrength", true, false) as Button).pressed.emit()
	panel.mix_mortar()
	panel.mould_shape.select(2)
	panel.mould_count.value = 1
	(panel.find_child("Mould", true, false) as Button).pressed.emit()
	(panel.find_child("Cure", true, false) as Button).pressed.emit()
	panel.test_mode.select(1)
	(panel.find_child("TestStrength", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the second mortar"): await cer1c_deliver(panel)
	var front := panel.find_child("LimeFront_1", true, false) as Label
	check(front != null and front.text.begins_with(tr("ceramics_panel.lime.front").split("%s")[0]) and front.text.ends_with(tr("ceramics_panel.lime.front").split("%s")[1]), "CER1c-2 the broken face's carbonated depth: " + (front.text if front != null else ""))
	var cylinder := panel.find_child("LimeStrength_1", true, false) as Label
	check(cylinder != null and cylinder.text.ends_with(tr("ceramics_panel.lime.strength.unevaluated") % tr("ceramics_panel.lime.reason.no_series")), "CER1c-2 the cylinder's strength is not evaluated")
	await cer1c_validated(panel, "CeramicsLimits", "lime")
	cer1c_clean(panel, "after the cylinder")
	await cer1c_capture("lime-front")
	for code in panel.LIME_REFUSALS: check(panel.refusal_text({"error": {"kind": "lime", "code": code}}) != panel.refusal_text({"error": {"kind": "lime", "code": "input"}}), "CER1c a lime sentence for " + code)
	# The survey's report has arrived: its land sample onto the glass bench.
	panel.tab_glass.pressed.emit()
	await frames()
	var land := -1
	for index in panel.batch_rows[0].items.size():
		if str(panel.batch_rows[0].items[index].kind) == "survey": land = index
	check(land >= 0, "CER1c the survey's land sample is listed in the sand row")
	if land >= 0:
		var listed: OptionButton = panel.batch_rows[0].sources
		check(listed.get_item_text(land).begins_with(tr("metallurgy_panel.name.field_sample")), "CER1c the land sample's item: " + listed.get_item_text(land))
		panel._left_scroll.scroll_vertical = 0
		listed.show_popup()
		await cer1c_capture("glass-sources")
		listed.get_popup().hide()
		panel.batch_rows[0].sources.select(land)
		panel._source_chosen()
		check(panel.receive_button.visible, "CER1c the receive button for a land sample")
		check(panel.receive().get("ok", false), "CER1c the land sample is received " + panel.status.text)
		var chosen: OptionButton = panel.batch_rows[0].sources
		check(chosen.get_item_text(chosen.selected).begins_with(tr("metallurgy_panel.name.field_sample")), "CER1c the received sample is on the bench: " + chosen.get_item_text(chosen.selected))
	# UI3: the estimate off the main thread.
	sandbox.background_compute = true
	(panel.find_child("ObserveGlass", true, false) as Button).pressed.emit()
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "CER1c UI3 the estimate is worked out off the main thread")
	check(await until(func(): return panel._estimating.is_empty()), "CER1c UI3 the estimate arrives")
	check(panel.draft_estimate.visible, "CER1c UI3 the estimate is shown")
	sandbox.background_compute = false
	panel.clear_draft()
	# GEO1d-3b: the porcelain bench: weigh the body, fire it, look at the piece, weigh it and
	# test its absorption; what is shown holds no model number and no internal text.
	panel.tab_porcelain.pressed.emit()
	await frames()
	check(panel.tab_porcelain.button_pressed and panel.tab_porcelain.text == tr("ceramics_panel.tab.porcelain"), "GEO1d the switch shows the porcelain tab")
	check(panel.weigh_body().get("draft", false), "GEO1d the body's weighing goes into the draft")
	(panel.find_child("FireBody", true, false) as Button).pressed.emit()
	(panel.find_child("ObservePorcelain", true, false) as Button).pressed.emit()
	(panel.find_child("WeighPorcelain", true, false) as Button).pressed.emit()
	(panel.find_child("TestAbsorption", true, false) as Button).pressed.emit()
	if cer1c_request(panel, "the body firing"): await cer1c_deliver(panel)
	var piece_seen := panel.find_child("PorcelainObservation", true, false) as Label
	check(piece_seen != null and not piece_seen.text.is_empty(), "GEO1d what is seen of the fired body: " + (piece_seen.text if piece_seen != null else ""))
	var soaked_line := panel.find_child("PorcelainAbsorption", true, false) as Label
	check(soaked_line != null and soaked_line.text.contains("%"), "GEO1d the absorption test shows its readings and percentage: " + (soaked_line.text if soaked_line != null else ""))
	var records_porcelain := met1c_text(panel.records)
	check(records_porcelain.contains(tr("saved_text.ceramics.porcelain_fire").format({"temperature": "1000", "minutes": "180"})), "GEO1d the body firing's record method: " + records_porcelain)
	cer1c_clean(panel, "after the porcelain firing")
	for code in panel.PORCELAIN_REFUSALS: check(panel.refusal_text({"error": {"kind": "porcelain", "code": code}}) != panel.refusal_text({"error": {"kind": "porcelain", "code": "input"}}), "GEO1d a porcelain sentence for " + code)
	await cer1c_capture("porcelain-fired")
	# Saved and loaded with the rest of the workspace.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "CER1c the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "CER1c the workspace loads " + JSON.stringify(loaded.get("error", {})))
	check(workspace.ensure_ceramics().export_json() == exported, "CER1c the benches are the same after loading")
	panel.get_parent().queue_free()
	await frames()


## 「%s：%s。…」 of the ceramics panel (as research_notebook.gd builds it).
func View_line(parts: Array, name: String = "") -> String:
	var pieces := tr("ceramics_panel.glass.observation").split("%s")
	return pieces[0] + (name if not name.is_empty() else tr("metallurgy_panel.name.crucible")) + pieces[1] + pieces[2].join(PackedStringArray(parts)) + pieces[pieces.size() - 1]


func acid2c_capture(name: String) -> void:
	var dir := capture_dir if not capture_dir.is_empty() else OS.get_environment("CHEMIFACTA_ACID2C_CAPTURE")
	if dir.is_empty() or DisplayServer.get_name() == "headless": return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(dir.path_join("acid2c-" + name + ".png")) == OK, "capture acid2c " + name)


func acid2c_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "fert-", "material.", "species.", "fertilizer_panel.", "saved_text.", "RUST_", "Ca5(PO4)3F", "(NH4)2SO4", "%s", "%d", "{"]:
		check(not text.contains(token), "ACID2c " + where + " shows no internal text " + token)


func acid2c_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("fertilizer")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ACID2c the work is done today")
	else:
		check(job.get("expected_day") != null, "ACID2c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "ACID2c days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("fertilizer").is_empty(), "ACID2c the work has arrived")


func acid2c_request(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "ACID2c " + what + " is requested " + panel.status.text)
	return response.get("ok", false)


func fertilizer() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	# UI4: the screen is chosen from the header's 「実験の画面 ▾」 menu.
	var open_button: MenuButton = BenchMenu.menu(bench)
	check(BenchMenu.text(bench, "OpenFertilizer") == tr("fertilizer_panel.title"), "ACID2c the bench's experiment menu lists the fertilizer screen")
	check(open_button != null and open_button.get_global_rect().end.x <= 1281, "ACID2c the header's experiment menu is on the screen")
	var last_button: Control = bench.find_child("ResetExperiment", true, false)
	check(last_button != null and last_button.get_global_rect().end.x <= 1281, "ACID2c the header's last button is on the screen too")
	check(BenchMenu.choose(bench, "OpenFertilizer"), "ACID2c the fertilizer screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("FertilizerPanel", true, false)
	check(panel != null, "ACID2c the panel opens")
	if panel == null: return
	for column in ["FertilizerSamplesScroll", "FertilizerOperationsScroll", "FertilizerNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "ACID2c three columns on the screen: " + column)
	check(panel.tab_hcl.text == tr("fertilizer_panel.tab.hcl") and panel.tab_superphosphate.text == tr("fertilizer_panel.tab.superphosphate") and panel.tab_ammonium_sulfate.text == tr("fertilizer_panel.tab.ammonium_sulfate") and panel.tab_analysis.text == tr("fertilizer_panel.tab.analysis") and panel.tab_hcl.button_pressed, "ACID2c the four switches")

	# 1. 塩酸：塩化水素を出す → 水で吸収する → 酸を滴定する
	(panel.find_child("GenerateHcl", true, false) as Button).pressed.emit()
	check(panel.draft.size() == 1 and panel.draft_estimate.visible, "ACID2c HCl generation goes into the draft with its estimate")
	if acid2c_request(panel, "HCl generation"):
		await frames()
		var job_named := false
		for item: Dictionary in sandbox.research_state().get("jobs", []):
			if PanelWork.ResearchJobs.job_name(item) == tr("research_work.job.panel_name") % [tr("fertilizer_panel.title"), tr("fertilizer_panel.hcl.generate")]:
				job_named = true
		check(job_named, "ACID2c the work is named by the panel and HCl generation")
		await acid2c_deliver(panel)
	(panel.find_child("AbsorbHcl", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "HCl absorption"):
		await acid2c_deliver(panel)
	(panel.find_child("TitrateAcid", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveFertilizer", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "HCl titration"):
		await acid2c_deliver(panel)
	var hcl_text := met1c_text(panel.hcl_results)
	check(hcl_text.contains(tr("fertilizer_panel.name.hydrochloric_acid")) and hcl_text.contains(tr("fertilizer_panel.reading.hcl").split("%s")[0]) and hcl_text.contains(tr("fertilizer_panel.note.hcl")), "ACID2c recovered HCl, titration strength and note: " + hcl_text)
	acid2c_clean(panel, "after HCl absorption and titration")
	await acid2c_capture("hcl")

	# 2. 過リン酸石灰：硫酸と混ぜて固める → 熟成させる（14 日）→ 観察する
	panel.tab_superphosphate.pressed.emit()
	await frames()
	(panel.find_child("MixSuperphosphate", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "superphosphate mixing"):
		await acid2c_deliver(panel)
	panel.ssp_cure_days.value = 14
	(panel.find_child("CureSuperphosphate", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveFertilizer", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "superphosphate curing"):
		await acid2c_deliver(panel)
	var ssp_text := met1c_text(panel.ssp_results)
	check(ssp_text.contains(tr("fertilizer_panel.name.superphosphate")) and ssp_text.contains(tr("fertilizer_panel.observation.porous_solid")) and ssp_text.contains(tr("fertilizer_panel.note.superphosphate")), "ACID2c cured superphosphate observation and note: " + ssp_text)
	acid2c_clean(panel, "after superphosphate curing")
	await acid2c_capture("superphosphate")

	# 3. 硫安：中和して煮詰めて結晶にする → 母液と混ぜる
	panel.tab_ammonium_sulfate.pressed.emit()
	await frames()
	(panel.find_child("CrystallizeAmmoniumSulfate", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveFertilizer", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "ammonium sulfate crystallization"):
		await acid2c_deliver(panel)
	var as_text := met1c_text(panel.as_results)
	check(as_text.contains(tr("fertilizer_panel.name.ammonium_sulfate")) and as_text.contains(tr("fertilizer_panel.observation.white_crystals")) and as_text.contains(tr("fertilizer_panel.note.ammonium_sulfate")), "ACID2c ammonium sulfate crystals and note: " + as_text)
	acid2c_clean(panel, "after ammonium sulfate crystallization")
	await acid2c_capture("ammonium-sulfate")

	# 4. リンの分析：リンを溶かし出す → マグネシア混液で沈める → 沈殿を強熱する → リンの割合を計算する
	panel.tab_analysis.pressed.emit()
	await frames()
	panel.analysis_mode.select(0)
	(panel.find_child("ExtractPhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("PrecipitatePhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("IgnitePyrophosphate", true, false) as Button).pressed.emit()
	(panel.find_child("CalculatePhosphorus", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "water-soluble phosphorus assay"):
		await acid2c_deliver(panel)
	var p2o5_line := panel.find_child("AssayP2o5", true, false) as Label
	var p_line := panel.find_child("AssayP", true, false) as Label
	check(p2o5_line != null and p2o5_line.text.contains(tr("fertilizer_panel.reading.from.water")) and p_line != null, "ACID2c phosphorus assay readings: " + (p2o5_line.text if p2o5_line != null else ""))

	# Notebook claim, baseline evidence, prospective P2O5 prediction, then citrate assay validation -> Verified
	panel.claim.text = "acid2c superphosphate p2o5 claim"
	check(panel.create_claim().get("ok", false), "ACID2c create claim")
	check(panel.link_evidence().get("ok", false), "ACID2c link baseline evidence " + panel.status.text)
	panel.predicted.value = 17.0
	panel.tolerance.value = 2.0
	check(panel.predicted_label.text == tr("fertilizer_panel.predict") % "17.0", "ACID2c prediction label: " + panel.predicted_label.text)
	check(panel.predict().get("ok", false), "ACID2c register prediction " + panel.status.text)
	panel.analysis_mode.select(1)
	(panel.find_child("ExtractPhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("PrecipitatePhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("IgnitePyrophosphate", true, false) as Button).pressed.emit()
	(panel.find_child("CalculatePhosphorus", true, false) as Button).pressed.emit()
	if acid2c_request(panel, "citrate phosphorus assay"):
		await acid2c_deliver(panel)
	# Version 2: water-soluble and citrate-soluble phosphorus are two
	# quantities, of one sample, without a blank, within a wide prediction.
	await cer1c_validated(panel, "FertilizerLimits", "fertilizer", ["ObservableMismatch", "SameSample", "PredictionTooWide", "MissingBlank"])
	var records_text := met1c_text(panel.records)
	for method in [
		tr("saved_text.fertilizer.phosphorus_assay").format({"mode": tr("fertilizer_panel.reading.from.water")}),
		tr("saved_text.fertilizer.phosphorus_assay").format({"mode": tr("fertilizer_panel.reading.from.citrate")}),
		tr("saved_text.fertilizer.ammonium_sulfate"),
		tr("saved_text.fertilizer.ssp_cure").format({"days": "14"}),
		tr("saved_text.fertilizer.ssp_mix"),
		tr("saved_text.fertilizer.titration"),
	]:
		check(records_text.contains(method), "ACID2c notebook column lists method " + method + ": " + records_text)
	acid2c_clean(panel, "after phosphorus assay verification")
	await acid2c_capture("analysis")

	# 5. Refusal check (bench unchanged) and all refusal codes
	var exported: String = panel.session.export_json()
	panel.analysis_ignite_temperature.value = 400
	(panel.find_child("ExtractPhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("PrecipitatePhosphorus", true, false) as Button).pressed.emit()
	(panel.find_child("IgnitePyrophosphate", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", false) and panel.status.text == tr("fertilizer_panel.refusal.ignition_temperature"), "ACID2c ignition temperature refusal: " + panel.status.text)
	check(panel.session.export_json() == exported, "ACID2c a refusal leaves the bench unchanged")
	acid2c_clean(panel, "with refusal")
	await acid2c_capture("refusal")
	panel.clear_draft()
	for code in panel.REFUSALS:
		if code == "input": continue
		check(panel.refusal_text({"error": {"kind": "fertilizer", "code": code}}) != panel.refusal_text({"error": {"kind": "fertilizer", "code": "input"}}), "ACID2c a refusal sentence for " + code)

	# 6. UI3 background estimate and workspace save/load round-trip
	sandbox.background_compute = true
	(panel.find_child("ObserveFertilizer", true, false) as Button).pressed.emit()
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "ACID2c UI3 estimate off the main thread")
	check(await until(func(): return panel._estimating.is_empty()), "ACID2c UI3 estimate arrives")
	check(panel.draft_estimate.visible, "ACID2c UI3 estimate shown")
	sandbox.background_compute = false
	panel.clear_draft()
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ACID2c workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "ACID2c workspace loads " + JSON.stringify(loaded.get("error", {})))
	check(workspace.ensure_fertilizer().export_json() == exported, "ACID2c bench is identical after loading")
	panel.get_parent().queue_free()
	await frames()


## FAT1c (docs/design/fat1c-screens.md): 「油脂の実験」 from the bench header,
## all 10 standard stocks, draft & RT1 work/estimates, causticizing/saponifying/
## salting out/taking out/Clark hardness test/titration, refusals, notes
## (15-100 C), notebook methods, prospective SV prediction -> Verified, and save.
func fat1c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("fat1c-" + name + ".png")) == OK, "capture fat1c " + name)


func fat1c_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "soap-", "soap_panel.", "metallurgy_panel.", "ceramics_panel.", "RUST_", "%s", "%d", "{"]:
		check(not text.contains(token), "FAT1c " + where + " shows no internal text " + token)


func fat1c_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("soap")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "FAT1c the work is done today")
	else:
		check(job.get("expected_day") != null, "FAT1c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "FAT1c days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("soap").is_empty(), "FAT1c the work has arrived")


func fat1c_request(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "FAT1c " + what + " is requested " + panel.status.text)
	return response.get("ok", false)


func fat1c_choose(panel: Control, prefix: String) -> bool:
	for i in panel.source_choice.item_count:
		if panel.source_choice.get_item_text(i).begins_with(prefix):
			panel.source_choice.select(i)
			panel.source_choice.item_selected.emit(i)
			return true
	return false


func fat1c() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	# UI4: the screen is chosen from the header's 「実験の画面 ▾」 menu.
	var open_button: MenuButton = BenchMenu.menu(bench)
	check(BenchMenu.text(bench, "OpenSoap") == tr("soap_panel.title"), "FAT1c the bench's experiment menu lists the soap screen")
	check(open_button != null and open_button.get_global_rect().end.x <= 1281, "FAT1c the header's experiment menu is on the screen")
	var last_button: Control = bench.find_child("ResetExperiment", true, false)
	check(last_button != null and last_button.get_global_rect().end.x <= 1281, "FAT1c the header's last button stays on the screen")
	await fat1c_capture("header")
	check(BenchMenu.choose(bench, "OpenSoap"), "FAT1c the soap screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("SoapPanel", true, false)
	check(panel != null, "FAT1c the panel opens")
	if panel == null: return
	for column in ["SoapSamplesScroll", "SoapOperationsScroll", "SoapNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "FAT1c three columns on the screen: " + column)
	# 10 standard stocks listed in order.
	var expected_stocks := [
		tr("soap_panel.name.tallow"), tr("soap_panel.name.olive_oil"), tr("soap_panel.name.coconut_oil"),
		tr("ceramics_panel.name.soda_ash"), tr("ceramics_panel.name.slaked_lime"), tr("soap_panel.name.salt"),
		tr("ceramics_panel.name.water"), tr("soap_panel.name.hard_water"), tr("soap_panel.name.magnesia_water"),
		tr("soap_panel.name.soap_test"),
	]
	for index in expected_stocks.size():
		check(index < panel.source_choice.item_count and panel.source_choice.get_item_text(index).begins_with(expected_stocks[index]), "FAT1c standard stock order %d: %s" % [index, panel.source_choice.get_item_text(index) if index < panel.source_choice.item_count else ""])
	# Weigh soda ash, slaked lime and water into causticizing pot -> estimate + screenshot.
	panel.into_container.select(0)
	check(fat1c_choose(panel, tr("ceramics_panel.name.soda_ash")), "FAT1c choose soda ash")
	panel.weigh_grams.value = 40
	panel.weigh_into()
	check(fat1c_choose(panel, tr("ceramics_panel.name.slaked_lime")), "FAT1c choose slaked lime")
	panel.weigh_grams.value = 32
	panel.weigh_into()
	check(fat1c_choose(panel, tr("ceramics_panel.name.water")), "FAT1c choose water")
	panel.weigh_grams.value = 400
	var weigh_label := panel.weigh_grams.get_parent().get_child(panel.weigh_grams.get_index() - 1) as Label
	check(weigh_label != null and weigh_label.text == tr("soap_panel.weigh_amount") % "400", "FAT1c weigh input label: " + (weigh_label.text if weigh_label != null else ""))
	panel.weigh_into()
	await frames()
	check(panel.draft_estimate.visible and panel.draft_estimate.text.begins_with(tr("research_work.panel.estimate_time").split("%s")[0]), "FAT1c draft shows estimate: " + panel.draft_estimate.text)
	panel._left_scroll.scroll_vertical = int(panel._left_scroll.get_v_scroll_bar().max_value)
	fat1c_clean(panel, "before causticize request")
	await fat1c_capture("weigh")
	# Causticize at 25 C for 60 min + observe.
	panel.causticize_temperature.value = 25
	panel.causticize_stir.value = 60
	(panel.find_child("Causticize", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveSoap", true, false) as Button).pressed.emit()
	check(panel.draft_action(panel._draft_steps()) == "causticize", "FAT1c draft action named by causticize")
	if fat1c_request(panel, "causticize"):
		await frames()
		var job: Dictionary = PanelWork.pending("soap")
		check(panel.pending_line.text == tr("research_work.panel.arrives") % int(job.get("expected_day", 0)), "FAT1c pending day shown")
		var job_named := false
		for item: Dictionary in sandbox.research_state().get("jobs", []):
			if PanelWork.ResearchJobs.job_name(item) == tr("research_work.job.panel_name") % [tr("soap_panel.title"), tr("soap_panel.causticize")]:
				job_named = true
		check(job_named, "FAT1c job named soap:causticize")
		check((panel.find_child("Causticize", true, false) as Button).disabled and not (panel.find_child("CloseSoapPanel", true, false) as Button).disabled, "FAT1c locked while waiting")
		await fat1c_deliver(panel)
	check(met1c_text(panel.records).contains(tr("saved_text.soap.causticize").format({"temperature": "25", "minutes": "60"})), "FAT1c causticize record method in notebook")
	check(met1c_text(panel.results).contains(tr("soap_panel.note.causticize")) and tr("soap_panel.note.causticize").contains("15〜100 ℃"), "FAT1c causticize note with 15-100 C shown")
	fat1c_clean(panel, "after causticize")
	await fat1c_capture("causticize")
	# Partial saponification (50 g tallow + 50 g caustic lye) so SV of the soap stays measurable.
	panel.into_container.select(1)
	check(fat1c_choose(panel, tr("soap_panel.name.tallow")), "FAT1c choose tallow")
	panel.weigh_grams.value = 50
	panel.weigh_into()
	check(fat1c_choose(panel, tr("soap_panel.name.lye")), "FAT1c choose lye")
	panel.weigh_grams.value = 50
	panel.weigh_into()
	panel.saponify_temperature.value = 90
	panel.saponify_hold.value = 60
	(panel.find_child("Saponify", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveSoap", true, false) as Button).pressed.emit()
	if fat1c_request(panel, "saponify"): await fat1c_deliver(panel)
	check(met1c_text(panel.records).contains(tr("saved_text.soap.saponify").format({"temperature": "90", "minutes": "60"})), "FAT1c saponify record method")
	fat1c_clean(panel, "after saponify")
	await fat1c_capture("saponify")
	# Salt out + take out + observe + titrate (SV baseline).
	panel.salt_grams.value = 30
	panel.salt_rest.value = 1440
	(panel.find_child("SaltOut", true, false) as Button).pressed.emit()
	(panel.find_child("TakeOut", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveSoap", true, false) as Button).pressed.emit()
	panel.titrate_method.select(0)
	panel.titrate_grams.value = 2.0
	(panel.find_child("Titrate", true, false) as Button).pressed.emit()
	if fat1c_request(panel, "salt out and take out"): await fat1c_deliver(panel)
	var seen_lbl := panel.find_child("SoapObservation", true, false) as Label
	check(seen_lbl != null and seen_lbl.text.begins_with(tr("soap_panel.name.soap")) and seen_lbl.text.contains(tr("soap_panel.obs.soap")), "FAT1c soap observed after take out: " + (seen_lbl.text if seen_lbl != null else ""))
	check(met1c_text(panel.records).contains(tr("saved_text.soap.salt_out").format({"grams": "30"})), "FAT1c salt out record method: " + met1c_text(panel.records))
	var sv_lbl := panel.find_child("SoapTitrationSV", true, false) as Label
	check(sv_lbl != null and sv_lbl.text.contains("mg KOH/g"), "FAT1c saponification value reading shown: " + (sv_lbl.text if sv_lbl != null else ""))
	fat1c_clean(panel, "after salt out")
	await fat1c_capture("salted")
	# Notebook: claim + baseline evidence + prospective SV prediction + validation -> Verified.
	panel.claim.text = "fat1c soap SV claim"
	check(panel.create_claim().get("ok", false), "FAT1c claim created")
	check(panel.link_evidence().get("ok", false), "FAT1c SV baseline linked: " + panel.status.text)
	var measured_sv := float(panel._bench().get("titration", {}).get("sv", {}).get("value", 100.0))
	panel.predicted.value = snappedf(measured_sv, 0.1)
	panel.tolerance.value = 5.0
	check(panel.predicted_label.text == tr("soap_panel.predict_sv") % ("%.1f" % panel.predicted.value), "FAT1c prediction label matches spec")
	check(panel.predict().get("ok", false), "FAT1c SV prediction registered")
	# Second titration on auto-selected soap lot (method: 滴定（saponification）).
	check(panel.source_choice.get_item_text(panel.source_choice.selected).begins_with(tr("soap_panel.name.soap")), "FAT1c soap lot auto-selected for follow-up titration")
	panel._source_chosen()
	panel.titrate_method.select(0)
	panel.titrate_grams.value = 2.0
	(panel.find_child("Titrate", true, false) as Button).pressed.emit()
	if fat1c_request(panel, "follow-up titration"): await fat1c_deliver(panel)
	check(met1c_text(panel.records).contains(tr("saved_text.soap.titrate").format({"method": tr("soap_panel.method.saponification")})), "FAT1c titration record method")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "FAT1c SV validation linked: " + panel.status.text)
	# Version 2: the same soap titrated again is no independent sample.
	await note2c_stage(panel, "SoapLimits", "FAT1c SV", ["SameSample"])
	fat1c_clean(panel, "after verification")
	await fat1c_capture("titration")
	# Hard water test (50 g hard water + 50 g water -> 17.5 mL soap test = 8 Clark degrees).
	panel.into_container.select(2)
	check(fat1c_choose(panel, tr("soap_panel.name.hard_water")), "FAT1c choose hard water")
	panel.weigh_grams.value = 50
	panel.weigh_into()
	check(fat1c_choose(panel, tr("ceramics_panel.name.water")), "FAT1c choose water for hardness dilution")
	panel.weigh_grams.value = 50
	panel.weigh_into()
	panel.dose_ml.value = 17.5
	(panel.find_child("DoseSoap", true, false) as Button).pressed.emit()
	if fat1c_request(panel, "hardness test"): await fat1c_deliver(panel)
	var hard_obs := panel.find_child("SoapHardnessObs", true, false) as Label
	var hard_clark := panel.find_child("SoapHardnessClark", true, false) as Label
	var hard_bur := panel.find_child("SoapHardnessBurette", true, false) as Label
	check(hard_obs != null and hard_obs.text.contains(tr("soap_panel.obs.lather_persists")) and hard_obs.text.contains(tr("soap_panel.obs.hard_curd")), "FAT1c hardness lather & curd observed: " + (hard_obs.text if hard_obs != null else ""))
	check(hard_clark != null and hard_clark.text.contains(tr("soap_panel.reading.clark").split("%s")[1]) and hard_clark.text.contains("8."), "FAT1c Clark degrees read: " + (hard_clark.text if hard_clark != null else ""))
	check(hard_bur != null and hard_bur.text.begins_with(tr("soap_panel.reading.burette").split("%s")[0]) and (hard_bur.text.contains("17.50") or hard_bur.text.contains("17.55") or hard_bur.text.contains("17.45")), "FAT1c hardness burette reading: " + (hard_bur.text if hard_bur != null else ""))
	check(met1c_text(panel.records).contains(tr("saved_text.soap.hardness")), "FAT1c hardness record method")
	await panel._scroll_to_results()
	fat1c_clean(panel, "after hardness")
	await fat1c_capture("hardness")
	# Refusal (causticize 110 C includes 15-100 C, bench unchanged) & all 18 refusal codes.
	var exported: String = panel.session.export_json()
	panel.into_container.select(0)
	fat1c_choose(panel, tr("ceramics_panel.name.soda_ash"))
	panel.weigh_grams.value = 20
	panel.weigh_into()
	fat1c_choose(panel, tr("ceramics_panel.name.slaked_lime"))
	panel.weigh_grams.value = 16
	panel.weigh_into()
	fat1c_choose(panel, tr("ceramics_panel.name.water"))
	panel.weigh_grams.value = 200
	panel.weigh_into()
	panel.causticize_temperature.value = 110
	(panel.find_child("Causticize", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", false) and panel.status.text == (tr("soap_panel.refusal.causticize_temperature") % [15, 100]), "FAT1c causticize refusal with 15-100 C: " + panel.status.text)
	check(panel.session.export_json() == exported, "FAT1c refusal leaves bench unchanged")
	await fat1c_capture("refusal")
	panel.clear_draft()
	for code in panel.REFUSALS:
		if code == "input": continue
		check(panel.refusal_text({"error": {"kind": "soap", "code": code, "low_c": 15, "high_c": 100}}) != panel.refusal_text({"error": {"kind": "soap", "code": "input"}}), "FAT1c refusal text for " + code)
	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	fat1c_choose(panel, tr("soap_panel.name.olive_oil"))
	panel._source_chosen()
	(panel.find_child("ObserveSoap", true, false) as Button).pressed.emit()
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "FAT1c UI3 estimate runs off main thread")
	check(await until(func(): return panel._estimating.is_empty()), "FAT1c UI3 estimate arrives")
	check(panel.draft_estimate.visible, "FAT1c UI3 estimate is shown")
	sandbox.background_compute = false
	panel.clear_draft()
	# Workspace save and reload preserves SoapSession.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "FAT1c workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "FAT1c workspace loads " + JSON.stringify(loaded.get("error", {})))
	check(workspace.ensure_soap().export_json() == exported, "FAT1c soap bench identical after reload")
	panel.get_parent().queue_free()
	await frames()


func org1e_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("org1e-" + name + ".png")) == OK, "capture org1e " + name)


func org1e_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "organic-", "organic_panel.", "organic_", "metallurgy_panel.", "elec_panel.", "material.", "substance.", "auto:", "RUST_", "%s", "%d", "{"]:
		check(not text.contains(token), "ORG1e " + where + " shows no internal text " + token)


func org1e_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("organic")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ORG1e the work is done today")
	else:
		check(job.get("expected_day") != null, "ORG1e the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "ORG1e days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("organic").is_empty(), "ORG1e the work has arrived")


## Requests the draft as research work and delivers it.
func org1e_work(panel: Control, what: String) -> void:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "ORG1e " + what + " is requested " + panel.status.text)
	if response.get("ok", false): await org1e_deliver(panel)


func org1e_press(panel: Control, button: String) -> void:
	(panel.find_child(button, true, false) as Button).pressed.emit()


func org1e_pour(panel: Control, from_key: String, grams: float) -> void:
	check(elec1c_choose_option(panel.source_choice, tr(from_key)), "ORG1e choose " + from_key)
	panel.grams.value = grams
	org1e_press(panel, "OrganicPour")


## One calibration of the column: the flask's gravity, a total reflux sample,
## its gravity and the stages.
func org1e_calibration(panel: Control) -> void:
	org1e_pour(panel, "organic_panel.name.ethanol", 50.0)
	org1e_pour(panel, "organic_panel.name.water", 950.0)
	var target: OptionButton = panel.find_child("OrganicStagesStrengthTarget", true, false)
	check(elec1c_choose_option(target, tr("organic_panel.name.flask")), "ORG1e strength of the flask")
	org1e_press(panel, "OrganicStagesStrength")
	org1e_press(panel, "OrganicReflux")
	check(elec1c_choose_option(target, tr("organic_panel.name.sample")), "ORG1e strength of the sample")
	org1e_press(panel, "OrganicStagesStrength")
	org1e_press(panel, "OrganicStages")


## ORG1e (org1e-screens.md): the organic experiment screen.
func organic() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.text(bench, "OpenOrganic") == tr("organic_panel.title"), "ORG1e the bench's experiment menu lists the organic screen")
	var menu := BenchMenu.menu(bench)
	menu.show_popup()
	await frames()
	check(menu.get_popup().position.y + menu.get_popup().size.y <= 721, "ORG1e the experiment menu fits the screen")
	await org1e_capture("menu")
	menu.get_popup().hide()
	check(BenchMenu.choose(bench, "OpenOrganic"), "ORG1e the organic screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("OrganicPanel", true, false)
	check(panel != null, "ORG1e the panel opens")
	if panel == null: return
	for column in ["OrganicSamplesScroll", "OrganicOperationsScroll", "OrganicNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "ORG1e three columns on the screen: " + column)
	check((panel.find_child("TabTar", true, false) as Button).button_pressed and (panel.find_child("TabSpirit", true, false) as Button).text == tr("organic_panel.tab.spirit") and (panel.find_child("TabStages", true, false) as Button).text == tr("organic_panel.tab.stages"), "ORG1e three tabs, the tar tab first")
	var stocks := ["organic_panel.name.retort_tar", "organic_panel.name.ethanol", "organic_panel.name.water"]
	for index in stocks.size():
		check(index < panel.source_choice.item_count and panel.source_choice.get_item_text(index).begins_with(tr(stocks[index])), "ORG1e standard stock order %d" % index)
	check((panel.find_child("OrganicNote_3", true, false) as Label).text == tr("organic_panel.note.tar_heat"), "ORG1e tar notes")
	org1e_clean(panel, "tar start")
	await org1e_capture("tar-controls")

	# 1. The retort's tar fractionated at the four measured temperatures.
	org1e_press(panel, "OrganicDistillTar")
	check(panel.draft_action(panel._draft_steps()) == "organic_distill", "ORG1e a tar run is a distillation work")
	await org1e_work(panel, "tar fractionation")
	var tar_text := met1c_text(panel.results)
	var products := ["light_oil", "middle_oil", "heavy_oil", "anthracene_oil"]
	for index in 4:
		var cut: Label = panel.results.find_child("Organic0TarCut_%d" % (index + 1), true, false)
		check(cut != null and cut.text.contains(tr("organic_panel.product." + products[index])), "ORG1e tar cut %d is shown with its product" % (index + 1))
	check(tar_text.contains(tr("organic_panel.product.pitch")) and panel.results.find_child("Organic0TarHeat", true, false) != null, "ORG1e the pitch and the heat are shown")
	check(tar_text.contains(tr("research_work.job.panel_name") % [tr("organic_panel.title"), tr("organic_panel.distill")]), "ORG1e the batch heading names the work")
	check(met1c_text(panel.records).contains(tr("saved_text.organic.tar").format({"still": tr("organic_panel.still.retort")})), "ORG1e the record method names the still")
	check(elec1c_choose_option(panel.source_choice, tr("organic_panel.product.anthracene_oil")), "ORG1e the anthracene oil is listed")
	org1e_press(panel, "OrganicObserve")
	check(elec1c_choose_option(panel.source_choice, tr("organic_panel.product.pitch")), "ORG1e the pitch is listed")
	org1e_press(panel, "OrganicObserve")
	await org1e_work(panel, "looking at the oils")
	var seen_text := met1c_text(panel.results.find_child("OrganicBatch_0", true, false))
	check(seen_text.contains(tr("organic_panel.obs.green_oil")) and seen_text.contains(tr("organic_panel.obs.black_pitch")), "ORG1e what is seen of the oils: " + seen_text)
	org1e_clean(panel, "tar")
	await panel._scroll_to_results()
	await org1e_capture("tar")

	# 2. A calibration and, in the same work, a distillation of that wash
	# (recorded as an alcohol fractionation).
	(panel.find_child("TabStages", true, false) as Button).pressed.emit()
	await frames()
	check((panel.find_child("OrganicStagesStrengthTargetLabel", true, false) as Label).text == tr("organic_panel.strength_target"), "ORG1e the liquid to measure is named")
	org1e_press(panel, "OrganicStages")
	check(not panel.request_draft().get("ok", true) and panel.status.text == tr("organic_panel.refusal.stage_readings"), "ORG1e stages without readings are refused: " + panel.status.text)
	panel.clear_draft()
	org1e_calibration(panel)
	(panel.find_child("TabSpirit", true, false) as Button).pressed.emit()
	await frames()
	check((panel.find_child("OrganicSpiritCutLabel_1", true, false) as Label).text == tr("organic_panel.cut") % [1, "82"], "ORG1e the alcohol cuts are numbers")
	panel._operations_scroll.scroll_vertical = 0
	await org1e_capture("spirit-controls")
	(panel.find_child("OrganicSpiritStill", true, false) as OptionButton).select(1)
	org1e_press(panel, "OrganicDistillSpirit")
	await org1e_work(panel, "calibration and alcohol fractionation")
	check(met1c_text(panel.records).contains(tr("saved_text.organic.spirit")), "ORG1e the alcohol fractionation record")
	var spirit_target: OptionButton = panel.find_child("OrganicSpiritStrengthTarget", true, false)
	# TXT1: numbered through every distillation: the tar run made receivers
	# 1-4 and residue 1.
	check(elec1c_choose_option(spirit_target, tr("organic_panel.name.receiver") % 6), "ORG1e a receiver can be measured")
	org1e_press(panel, "OrganicSpiritStrength")
	check(elec1c_choose_option(spirit_target, tr("organic_panel.product.residue_numbered") % 2), "ORG1e the still residue can be measured")
	org1e_press(panel, "OrganicSpiritStrength")
	await org1e_work(panel, "strengths of the cuts")
	var spirit_text := met1c_text(panel.results)
	check(panel.results.find_child("Organic0Gravity_1", true, false) != null and spirit_text.contains(tr("organic_panel.name.receiver") % 6), "ORG1e the gravity of a receiver is shown")
	check(panel.results.find_child("Organic1SpiritCut_2", true, false) != null and panel.results.find_child("Organic1SpiritFirstDrop", true, false) != null, "ORG1e the spirit cuts and the first drop are shown")
	org1e_clean(panel, "spirit")
	await panel._scroll_to_results()
	panel._operations_scroll.ensure_control_visible(panel.results.find_child("Organic1SpiritHeat", true, false))
	await org1e_capture("spirit")
	panel.claim.text = "org1e column stages"
	check(panel.create_claim().get("ok", false), "ORG1e claim created")
	check(str(panel.evidence_source().get("rationale", "")) == SavedText.ORGANIC_GRAVITY, "ORG1e the newest record offers its gravity")

	# 3. The first calibration's stages are the baseline, then a prediction
	# and a new calibration alone.
	(panel.find_child("TabStages", true, false) as Button).pressed.emit()
	await frames()
	var first_calibration := {}
	for record: Dictionary in workspace.notebook.get_state().get("records", []):
		if str(record.metadata.method) != SavedText.ORGANIC_SPIRIT: continue
		for index in record.steps.size():
			var operation: Variant = record.steps[index].operation
			if operation is Dictionary and operation.has("CalculateStillStages"):
				first_calibration = {"record": record.metadata.id, "step": index, "datum": {"Measurement": panel._measurement_index(record.steps[index], "organic-still-stages")}}
	check(not first_calibration.is_empty(), "ORG1e the first calibration is in the alcohol record")
	var cid: int = panel._claim_id()
	check(workspace.notebook.link_evidence(cid, {"id": 1, "source": first_calibration, "stance": "Supports", "rationale": SavedText.ORGANIC_STAGES, "role": "Observation"}).get("ok", false), "ORG1e baseline stages linked")
	panel.predicted.value = 3.0
	# NOTE2c: within 10 % of the prediction (or 5 times the meter's error).
	panel.tolerance.value = 0.3
	check(panel.predicted_label.text == tr("organic_panel.predict_stages") % "3.0", "ORG1e the prediction label")
	check(panel.predict().get("ok", false), "ORG1e stage prediction registered")
	panel._operations_scroll.scroll_vertical = 0
	await org1e_capture("stages-controls")
	org1e_calibration(panel)
	check(panel.draft_action(panel._draft_steps()) == "organic_stages", "ORG1e a calibration is a stage work")
	await org1e_work(panel, "second calibration")
	var stages_label: Label = panel.results.find_child("Organic0Stages", true, false)
	check(stages_label != null and stages_label.text.begins_with(tr("organic_panel.reading.stages").split("%s")[0]), "ORG1e the stages are shown")
	check(panel.results.find_child("Organic0RefluxHead", true, false) != null and panel.results.find_child("Organic0Gravity_2", true, false) != null and panel.results.find_child("OrganicBatch_3", true, false) == null, "ORG1e reflux head, two gravities, at most three batches")
	var weighed: Label = panel.results.find_child("Organic0Pour_1", true, false)
	var weighed_water: Label = panel.results.find_child("Organic0Pour_2", true, false)
	check(weighed != null and weighed.text.begins_with(tr("organic_panel.name.ethanol")) and weighed_water != null and weighed_water.text.begins_with(tr("organic_panel.name.water")), "ORG1e each weighing is named by what was poured")
	var newest_work := met1c_text(panel.results.find_child("OrganicBatch_0", true, false))
	check(newest_work.contains(tr("organic_panel.name.flask_numbered") % 2) and newest_work.contains(tr("organic_panel.name.sample_numbered") % 2), "ORG1e the second flask and sample are numbered: " + newest_work)
	check(elec1c_choose_option(panel.source_choice, tr("organic_panel.name.sample_numbered") % 1) and elec1c_choose_option(panel.source_choice, tr("organic_panel.name.sample_numbered") % 2) and elec1c_choose_option(panel.source_choice, tr("organic_panel.name.flask_numbered") % 2), "ORG1e the containers are listed by number")
	var order: Array = panel.results.find_child("OrganicBatch_0", true, false).get_children().map(func(c: Node): return str(c.name))
	check(order.find("Organic0Gravity_1") < order.find("Organic0RefluxHead") and order.find("Organic0RefluxHead") < order.find("Organic0Gravity_2") and order.find("Organic0Gravity_2") < order.find("Organic0Stages"), "ORG1e the results are in the order of the work")
	check(order.has("Organic0RefluxStep"), "ORG1e the total reflux is named inside a stage work")
	check(met1c_text(panel.records).contains(tr("saved_text.organic.stages")), "ORG1e the stage record")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "ORG1e stage validation linked: " + panel.status.text)
	await note2c_stage(panel, "OrganicLimits", "ORG1e stage", [])
	org1e_clean(panel, "stages")
	await panel._scroll_to_results()
	await org1e_capture("stages")
	var notebook_scroll: ScrollContainer = panel.find_child("OrganicNotebookScroll", true, false)
	notebook_scroll.scroll_vertical = int(panel.records.position.y)
	await org1e_capture("notebook")
	notebook_scroll.scroll_vertical = 0

	# 4. A refusal leaves the bench unchanged.
	(panel.find_child("TabTar", true, false) as Button).pressed.emit()
	await frames()
	var exported := str(panel.session.export_json())
	for entry: Array in [[1, 230.0], [2, 170.0]]:
		var choice: OptionButton = panel.find_child("OrganicTarCut_%d" % entry[0], true, false)
		for index in choice.item_count:
			if is_equal_approx(float(choice.get_item_metadata(index)), entry[1]):
				choice.select(index)
				choice.item_selected.emit(index)
	panel.tar_grams.value = 100.0
	org1e_press(panel, "OrganicDistillTar")
	check(not panel.request_draft().get("ok", true) and panel.status.text == tr("organic_panel.refusal.cut_order"), "ORG1e cut order refusal: " + panel.status.text)
	check(panel.session.export_json() == exported, "ORG1e a refusal leaves the bench unchanged")
	await org1e_capture("refusal")
	panel.clear_draft()
	for code in panel.REFUSALS:
		if code != "input":
			check(panel.refusal_text({"error": {"kind": "organic", "code": code}}) != panel.refusal_text({"error": {"kind": "organic", "code": "input"}}), "ORG1e refusal text for " + code)
	for index in 3:
		org1e_press(panel, "OrganicTarRemoveCut")
	check(panel.tar_cuts.size() == 1 and panel.find_child("OrganicTarCut_2", true, false) == null, "ORG1e tar cuts can be removed down to one")
	org1e_press(panel, "OrganicTarAddCut")
	check(panel.tar_cuts.size() == 2, "ORG1e a tar cut can be added")

	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	check(elec1c_choose_option(panel.source_choice, tr("organic_panel.name.water")), "ORG1e choose water")
	org1e_press(panel, "OrganicObserve")
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "ORG1e UI3 estimate runs off main thread")
	check(await until(func(): return panel._estimating.is_empty()), "ORG1e UI3 estimate arrives")
	check(panel.draft_estimate.visible, "ORG1e UI3 estimate is shown")
	sandbox.background_compute = false
	panel.clear_draft()

	# Save and load preserves OrganicSession.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ORG1e workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_organic().export_json() == exported, "ORG1e bench identical after reload")
	panel.get_parent().queue_free()
	await frames()


func org1d2_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("org1d2-" + name + ".png")) == OK, "capture org1d2 " + name)


func org1d2_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "dyeing-", "dye-", "dyeing_panel.", "dyeing_", "organic_panel.", "ceramics_panel.", "metallurgy_panel.", "elec_panel.", "auto:", "draft:", "RUST_", "substance.", "material.", "_red", "_fast", "alizarin_paste", "madder", "hummel-", "%s", "%d", "{", "<null>"]:
		var line := ""
		for shown: String in text.split("\n"):
			if shown.contains(token): line = shown
		check(line.is_empty(), "ORG1d-2 " + where + " shows no internal text " + token + ": " + line)


func org1d2_deliver(view: Control) -> void:
	var job: Dictionary = PanelWork.pending("dyeing")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ORG1d-2 the work is done today")
	else:
		check(job.get("expected_day") != null, "ORG1d-2 the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "ORG1d-2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("dyeing").is_empty(), "ORG1d-2 the work has arrived")


func org1d2_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "ORG1d-2 " + what + " is requested " + view.status.text)
	if response.get("ok", false): await org1d2_deliver(view)


func org1d2_press(view: Control, button: String) -> void:
	var control: Button = view.find_child(button, true, false)
	check(not control.disabled, "ORG1d-2 " + button + " can be pressed")
	control.pressed.emit()


func org1d2_pick(control: OptionButton, value: Variant, what: String) -> void:
	for index in control.item_count:
		if control.get_item_metadata(index) == value:
			control.select(index)
			control.item_selected.emit(index)
			return
	check(false, "ORG1d-2 " + what + " can be chosen")


func org1d2_range(label: Label, low: String, high: String, basis: String) -> bool:
	return label.visible and label.text == tr("dyeing_panel.range") % [low, high, tr("dyeing_panel.basis." + basis)]


## Whether the lime's line is shown and reads `percent` of `base` (a catalog
## key); with no base, whether it is hidden.
func org1d2_lime(view: Control, percent: String = "", base: String = "") -> bool:
	var line: Control = view.lime_percent.get_parent()
	if base.is_empty(): return not line.visible
	return line.visible and (line.get_child(0) as Label).text == tr("dyeing_panel.input.lime_percent") % [percent, tr(base)]


## The line of `view` named `name`, or "".
func org1d2_line(view: Node, name: String) -> String:
	var label: Label = view.find_child(name, true, false)
	return label.text if label != null and label.is_visible_in_tree() else ""


## Scrolls the operations column so that `target` is at its top.
func org1d2_show(view: Control, target: Control) -> void:
	await frames()
	var scroll: ScrollContainer = view._operations_scroll
	scroll.scroll_vertical += int(target.get_global_rect().position.y - scroll.get_global_rect().position.y) - 4
	await frames()


## Cuts a sample of `fibre` and queues mordanting and dyeing it as the
## chosen recipe's inputs stand.
func org1d2_recipe(view: Control, fibre: String, mordant: String, dyestuff: String, oil: bool = false) -> void:
	org1d2_pick(view.fibre_choice, fibre, "fibre")
	org1d2_press(view, "DyeCut")
	if oil: org1d2_press(view, "DyeOil")
	org1d2_pick(view.mordant_choice, mordant, "mordant")
	org1d2_pick(view.dyestuff_choice, dyestuff, "dyestuff")
	if mordant != "none": org1d2_press(view, "DyeMordantStep")
	org1d2_press(view, "DyeDye")


## ORG1d-2 (org1d2-screens.md): the dyeing tab of the organic screen.
func dyeing() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenOrganic"), "ORG1d-2 the organic screen opens")
	await frames()
	var organic_panel: Control = bench.find_child("OrganicPanel", true, false)
	check(organic_panel != null, "ORG1d-2 the panel is there")
	if organic_panel == null: return
	var tab: Button = organic_panel.find_child("TabDyeing", true, false)
	check(tab != null and tab.text == tr("dyeing_panel.tab") and tab.get_index() == (organic_panel.find_child("TabStages", true, false) as Button).get_index() + 1, "ORG1d-2 the dyeing switch is right of the stages")
	tab.pressed.emit()
	await frames()
	var view: Control = organic_panel.find_child("DyeingView", true, false)
	check(view != null and view.is_visible_in_tree() and not (organic_panel.find_child("OrganicColumns", true, false) as Control).visible, "ORG1d-2 the dyeing columns replace the distillation columns")
	if view == null: return
	for column in ["DyeSamplesScroll", "DyeOperationsScroll", "DyeNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.get_global_rect().end.y <= 721, "ORG1d-2 three columns on the screen: " + column)
	for entry: Array in [["DyeClothSectionTitle", "dyeing_panel.section.cloth"], ["DyeDyeSectionTitle", "dyeing_panel.section.dye"], ["DyeTestSectionTitle", "dyeing_panel.section.test"]]:
		check(org1d2_line(view, entry[0]) == tr(entry[1]), "ORG1d-2 subheading " + entry[1])
	var stocks := ["wool_stock", "cotton_stock", "madder", "alizarin_paste", "aluminium_sulphate", "potash_alum", "green_vitriol", "tartar", "lime_acetate", "chalk", "olive_oil", "soap", "soda_crystals"]
	for index in stocks.size():
		check(index < view.source_items.size() and str(view.source_items[index].name) == tr("dyeing_panel.name." + stocks[index]), "ORG1d-2 stock order %d" % index)
	check(view.source_items.size() == 15 and str(view.source_items[13].name) == tr("organic_panel.name.water") and str(view.source_items[14].name) == tr("ceramics_panel.name.soda_ash"), "ORG1d-2 water and soda ash close the stocks")
	check(view.dye_target.item_count == 1 and view.dye_target.get_item_text(0) == tr("dyeing_panel.name.cloth"), "ORG1d-2 the only target is the newest cloth")
	check(not view.mordant_range.visible and not view.dye_range.visible, "ORG1d-2 no ranges without a cloth")
	for node_name: String in ["DyeOilClothLabel", "DyeTargetLabel", "DyeTestClothLabel"]:
		check(org1d2_line(view, node_name) == tr("dyeing_panel.input.cloth"), "ORG1d-2.1 the cloth choice has its heading: " + node_name)
	check(org1d2_lime(view), "ORG1d-2.1 no lime line without a recipe")
	for index in 3:
		check(org1d2_line(view, "DyeNote_%d" % (index + 1)) == tr(view.NOTES[index]), "ORG1d-2 note %d" % (index + 1))
	org1d2_clean(view, "start")
	await org1d2_capture("start")

	# 1. Wool, alum, madder: the ranges follow the cloth the draft cuts.
	org1d2_press(view, "DyeCut")
	await frames()
	check(org1d2_range(view.mordant_range, "6", "8", "historical") and org1d2_range(view.tartar_range, "5", "7", "historical"), "ORG1d-2 alum ranges of wool: " + view.mordant_range.text + view.tartar_range.text)
	check(is_equal_approx(view.mordant_percent.value, 7.0) and is_equal_approx(view.tartar_percent.value, 6.0), "ORG1d-2 the amounts start at the middle of the ranges")
	check(not (view.find_child("DyeBrighten", true, false) as Button).visible or (view.find_child("DyeBrighten", true, false) as Button).disabled, "ORG1d-2 no finishing before dyeing")
	org1d2_press(view, "DyeMordantStep")
	check(org1d2_range(view.dye_range, "60", "80", "historical") and org1d2_range(view.lime_range, "1", "2", "historical"), "ORG1d-2 madder and optional lime ranges: " + view.dye_range.text + view.lime_range.text)
	check(is_equal_approx(view.dye_percent.value, 70.0) and is_zero_approx(view.lime_percent.value), "ORG1d-2 an optional lime starts at none")
	check(org1d2_lime(view, "0", "dyeing_panel.name.madder"), "ORG1d-2.1 the wool's lime is weighed against the madder root")
	org1d2_press(view, "DyeDye")
	check(not (view.find_child("DyeBrighten", true, false) as Button).disabled and (view.find_child("DyeSoap", true, false) as Button).disabled and (view.find_child("DyeTurkeyRed", true, false) as Button).disabled, "ORG1d-2 only this recipe's finishing")
	check(view.draft_action(view._draft_steps()) == "dyeing_dye", "ORG1d-2 the work is a dyeing")
	await org1d2_show(view, view.find_child("DyeDyeSection", true, false))
	await org1d2_capture("controls")
	await org1d2_work(view, "wool, alum and madder")
	var cloth_name := tr("dyeing_panel.name.cloth_numbered") % 1
	check(met1c_text(view.results).contains(tr("research_work.job.panel_name") % [tr("organic_panel.title"), tr("dyeing_panel.op.dye")]), "ORG1d-2 the batch heading names the work")
	var shade := tr("dyeing_panel.result.colour") % [tr("dyeing_panel.shade.brownish_red"), "Hummel 1885 pp. 345-346"]
	check(org1d2_line(view.results, "Dye0_3_Colour") == shade, "ORG1d-2 the colour in the book's words: " + org1d2_line(view.results, "Dye0_3_Colour"))
	check(org1d2_line(view.results, "Dye0_3_Bath").begins_with(tr("dyeing_panel.name.liquor_numbered") % [tr("dyeing_panel.name.dye_bath"), 1]), "ORG1d-2 the dye bath is seen: " + org1d2_line(view.results, "Dye0_3_Bath"))
	check(org1d2_line(view.results, "Dye0_3_Balance").begins_with(cloth_name), "ORG1d-2 the cloth is weighed")
	var references := met1c_text(view.results.find_child("Dye0_Ref1", true, false))
	check(references.contains(tr("dyeing_panel.reference.title")) and references.contains(tr("dyeing_panel.reference.pre_mordant")) and references.contains(tr("dyeing_panel.reference.in_dye_bath")), "ORG1d-2 the references and their mordanting: " + references)
	for entry: Array in [["Mesrar", "CC BY 3.0"], ["Abou Elmaaty", "CC BY 4.0"], ["Sutlović", "CC BY 4.0"]]:
		var found := false
		for line: Node in view.results.find_children("*Source", "Label", true, false):
			var text := (line as Label).text
			if text.contains(entry[0]): found = text.begins_with(tr("dyeing_panel.reference.source").split("%s")[0]) and text.contains(entry[1]) and (line as Label).tooltip_text.contains("doi:")
		check(found, "ORG1d-2 attribution and licence of " + entry[0])
	var swatches: Array = view.results.find_children("*Swatch", "ColorRect", true, false)
	check(swatches.size() == 3, "ORG1d-2 swatches only for the D65 10 degree measurements: %d" % swatches.size())
	for material: String in ["supercritical_co2_madder_extract", "moroccan_madder_root_extract", "madder_root_decoction_20_g_per_l"]:
		check(references.contains(tr("dyeing_panel.reference.conditions") % tr("dyeing_panel.material." + material)), "ORG1d-2.1 the conditions begin with the material: " + material)
	check(references.contains(tr("dyeing_panel.reference.illuminant_observer") % ["D65", 10]) and references.contains("AATCC Test Method 61-1996") and references.contains(tr("dyeing_panel.reference.grade") % [tr("dyeing_panel.grade.dry"), "4-5"]), "ORG1d-2 light, observer, standards and grades")
	var method := SavedText.DYEING_DYE.format({"fibre": "wool", "mordant": "alum", "dyestuff": "madder"})
	check(str(workspace.notebook.get_state().records.back().metadata.method) == method, "ORG1d-2 the record is named by cloth, mordant and dyestuff")
	check(met1c_text(view.records).contains(tr("saved_text.dyeing.dye").format({"fibre": tr("dyeing_panel.fibre.wool"), "mordant": tr("dyeing_panel.mordant.alum"), "dyestuff": tr("dyeing_panel.name.madder")})), "ORG1d-2 the notebook shows the method")
	org1d2_clean(view, "wool result")
	await org1d2_show(view, view.find_child("DyeResults", true, false))
	await org1d2_capture("dyed")
	await org1d2_show(view, view.results.find_child("Dye0_Ref1", true, false))
	await org1d2_capture("references")
	await org1d2_show(view, view.results.find_child("Dye0_Ref1Study2_Colour1_Conditions", true, false))
	await org1d2_capture("references-swatches")

	# 2. The colour is evidence, and the same dyeing again reproduces it.
	view.claim.text = "org1d2 claim"
	check(view.create_claim().get("ok", false), "ORG1d-2 claim created")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.DYEING_RATIONALE_DYE, "ORG1d-2 the newest record offers its colour")
	check(view.link_evidence().get("ok", false), "ORG1d-2 the colour is linked: " + view.status.text)
	org1d2_recipe(view, "wool", "alum", "madder")
	await org1d2_work(view, "the same dyeing again")
	# NOTE2d: dyeing has every role; the repeat is a reproduction.
	view.role.select(2)
	check(view.link_evidence().get("ok", false), "ORG1d-2 the repeat is linked: " + view.status.text)
	view.role.select(0)
	var cid: int = view._claim_id()
	var assessed: Dictionary = workspace.notebook.assess_claim(cid).get("assessment", {})
	print("ORG1d-2 assessment: ", JSON.stringify(assessed))
	view.refresh()
	await frames()

	# 3. Fastness tests of the newest cloth: the books' words, and none.
	org1d2_pick(view.weeks_choice, 4, "four weeks")
	org1d2_press(view, "DyeLight")
	org1d2_press(view, "DyeWashing")
	org1d2_press(view, "DyeRubbing")
	check(view.draft_action(view._draft_steps()) == "dyeing_test", "ORG1d-2 tests are one kind of work")
	await org1d2_show(view, view.find_child("DyeTestSection", true, false))
	await org1d2_capture("test-controls")
	await org1d2_work(view, "three fastness tests")
	var light := tr("dyeing_panel.result.fastness") % [tr("dyeing_panel.test.light"), tr("dyeing_panel.statement.light_fast"), "Hummel 1885 pp. 347, 487"]
	check(org1d2_line(view.results, "Dye0_1_Fastness_1") == light, "ORG1d-2 light statement: " + org1d2_line(view.results, "Dye0_1_Fastness_1"))
	check(org1d2_line(view.results, "Dye0_1_Step").contains(tr("dyeing_panel.weeks") % 4) and org1d2_line(view.results, "Dye0_1_Step").contains(tr("dyeing_panel.name.piece_numbered") % 1), "ORG1d-2 the test names the piece and the weeks")
	check(org1d2_line(view.results, "Dye0_3_Fastness_1") == tr("dyeing_panel.result.pair") % [tr("dyeing_panel.test.rubbing"), tr("dyeing_panel.statement.none")], "ORG1d-2 nothing is written about rubbing")
	check(org1d2_line(view.results, "Dye0_TestNote") == tr("dyeing_panel.note.test_result"), "ORG1d-2 the results are the books' words")
	var test_method := SavedText.DYEING_TEST.format({"tests": SavedText.DYEING_TEST_SEPARATOR.join(PackedStringArray(["light", "washing", "rubbing"]))})
	check(str(workspace.notebook.get_state().records.back().metadata.method) == test_method, "ORG1d-2 the record names the tests")
	check(met1c_text(view.records).contains(tr("saved_text.dyeing.test").format({"tests": SavedText.DYEING_TEST_SEPARATOR.join(PackedStringArray([tr("dyeing_panel.test.light"), tr("dyeing_panel.test.washing"), tr("dyeing_panel.test.rubbing")]))})), "ORG1d-2 the notebook shows the tests")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.DYEING_RATIONALE_TEST, "ORG1d-2 the test record offers its fastness")
	org1d2_clean(view, "tests")
	await org1d2_show(view, view.find_child("DyeResults", true, false))
	await org1d2_capture("fastness")
	var grades: Control = view.results.find_child("Dye0_Ref1", true, false)
	check(grades != null and not met1c_text(grades).contains("L* "), "ORG1d-2 a test piece shows grades only")
	if grades != null:
		await org1d2_show(view, grades)
		await org1d2_capture("grades")

	# 4. Turkey red: oil first, and no value measured without oil.
	org1d2_pick(view.dye_target, "auto:cloth", "newest cloth")
	org1d2_pick(view.fibre_choice, "cotton", "cotton")
	org1d2_press(view, "DyeCut")
	await frames()
	org1d2_pick(view.mordant_choice, "alum", "mordant")
	org1d2_pick(view.dyestuff_choice, "madder", "dyestuff")
	check(not view.mordant_range.visible, "ORG1d-2 no recipe for unoiled alum cotton")
	org1d2_press(view, "DyeOil")
	await frames()
	check(org1d2_range(view.mordant_range, "10", "30", "provisional") and not view.tartar_range.visible and not view.tartar_percent.editable, "ORG1d-2 potash alum range after oiling, no tartar: " + view.mordant_range.text)
	org1d2_press(view, "DyeMordantStep")
	check(org1d2_range(view.dye_range, "75", "90", "converted") and org1d2_range(view.lime_range, "1", "2", "converted") and view.lime_percent.value > 0.9, "ORG1d-2 required chalk: " + view.dye_range.text)
	org1d2_press(view, "DyeDye")
	check((view.find_child("DyeBrighten", true, false) as Button).disabled and (view.find_child("DyeSoap", true, false) as Button).disabled, "ORG1d-2 only the Turkey red clearing")
	org1d2_press(view, "DyeTurkeyRed")
	check((view.find_child("DyeDraftStep_5", true, false).get_child(0) as Label).text.contains(tr("dyeing_panel.op.turkey_red")), "ORG1d-2 the draft names the clearing")
	check(org1d2_lime(view, "1.5", "dyeing_panel.name.madder") and (view.find_child("DyeDraftStep_4", true, false).get_child(0) as Label).text.contains(tr("dyeing_panel.input.lime_percent") % ["1.5", tr("dyeing_panel.name.madder")]), "ORG1d-2.1 the Turkey red's chalk is weighed against the madder root")
	await org1d2_show(view, view.find_child("DyeDyeSection", true, false))
	await org1d2_capture("turkey-red-controls")
	await org1d2_work(view, "a Turkey red")
	check(org1d2_line(view.results, "Dye0_4_Colour").begins_with(tr("dyeing_panel.result.colour").split("%s")[0] + tr("dyeing_panel.shade.red_before_clearing")), "ORG1d-2 red before clearing: " + org1d2_line(view.results, "Dye0_4_Colour"))
	check(org1d2_line(view.results, "Dye0_5_Colour").begins_with(tr("dyeing_panel.result.colour").split("%s")[0] + tr("dyeing_panel.shade.turkey_red") + "（"), "ORG1d-2 Turkey red after clearing: " + org1d2_line(view.results, "Dye0_5_Colour"))
	check(org1d2_line(view.results, "Dye0_5_Step").begins_with(tr("dyeing_panel.op.turkey_red")), "ORG1d-2 the clearing is named")
	var red: Control = view.results.find_child("Dye0_Ref1", true, false)
	check(red != null and org1d2_line(red, "Dye0_Ref1None") == tr("dyeing_panel.reference.none") and org1d2_line(red, "Dye0_Ref1Unoiled").begins_with(tr("dyeing_panel.reference.unoiled").split("%s")[0]) and org1d2_line(red, "Dye0_Ref1Unoiled").contains("X. Cai"), "ORG1d-2 a Turkey red has no colour measurement, and the unoiled paper is named")
	check(red != null and red.find_children("*Swatch", "ColorRect", true, false).is_empty() and not met1c_text(red).contains("L* "), "ORG1d-2 no value of the unoiled cotton")
	org1d2_clean(view, "Turkey red")
	await org1d2_show(view, view.find_child("DyeResults", true, false))
	await org1d2_capture("turkey-red")
	if red != null:
		await org1d2_show(view, view.results.find_child("Dye0_5_Step", true, false))
		await org1d2_capture("turkey-red-no-measurement")

	# 5. Direct cotton: Cai's swatch, the cotton and wool staining only. The
	# paste without its lime: a dull red, no measurement and, in its test, no
	# statement under other conditions.
	org1d2_recipe(view, "cotton", "none", "madder")
	org1d2_recipe(view, "wool", "alum", "alizarin_paste")
	await frames()
	check(org1d2_range(view.lime_range, "4", "5", "historical") and view.lime_percent.value > 3.9, "ORG1d-2 the paste's lime is set: " + view.lime_range.text)
	check(org1d2_lime(view, "4.5", "dyeing_panel.name.cloth"), "ORG1d-2.1 the wool paste's lime is weighed against the cloth")
	view.lime_percent.value = 0.0
	view.remove_step(view.draft.size() - 1)
	org1d2_press(view, "DyeDye")
	org1d2_press(view, "DyeWashing")
	await org1d2_work(view, "direct cotton and the paste without lime")
	var batch: Control = view.results.find_child("DyeBatch_0", true, false)
	var text := met1c_text(batch)
	check(text.contains(tr("dyeing_panel.shade.not_described")) and text.contains(tr("dyeing_panel.shade.poor_dull_red")), "ORG1d-2 undescribed and dull colours: " + text)
	check(text.contains(tr("dyeing_panel.statement.other_conditions")), "ORG1d-2 no statement under other conditions")
	# Cai's direct cotton: change, and staining of cotton and wool only.
	var expected := tr("dyeing_panel.reference.standards") % [tr("dyeing_panel.test.washing"), "AATCC-61-2007"]
	var found_washing := false
	for line: Node in batch.find_children("*Washing", "Label", true, false):
		if (line as Label).text.begins_with(expected):
			found_washing = true
			check((line as Label).text.split(tr("dyeing_panel.list_separator")).size() == 3, "ORG1d-2 only the staining of this world's fibres: " + (line as Label).text)
	check(found_washing, "ORG1d-2 the washing grades with the standard as printed")
	check(text.contains(tr("dyeing_panel.reference.conditions") % tr("dyeing_panel.material.commercial_madder_dye_alizarin_33_percent")), "ORG1d-2.1 Cai's material")
	check(batch.find_children("*Swatch", "ColorRect", true, false).size() == 1, "ORG1d-2 the direct cotton's swatch")
	check(str(workspace.notebook.get_state().records.back().metadata.method) == SavedText.WORK_PANEL_NAME.format({"panel": "dyeing", "action": "dyeing_dye"}), "ORG1d-2 two unlike dyeings are named by the work")
	org1d2_clean(view, "direct and paste")
	await org1d2_show(view, view.results.find_child("Dye0_Ref1", true, false))
	await org1d2_capture("direct-cotton")
	var paste_none: Node = null
	for line: Node in batch.find_children("*None", "Label", true, false):
		paste_none = line
	check(paste_none != null and batch.find_children("*Unoiled", "Label", true, false).is_empty(), "ORG1d-2 the paste has no measurement and no note")
	if paste_none != null:
		await org1d2_show(view, paste_none.get_parent())
		await org1d2_capture("no-measurement")

	# 6. Looking at the waste and the newest cloth.
	org1d2_pick(view.source_choice, view.source_choice.get_item_metadata(view.source_choice.item_count - 1), "the waste")
	org1d2_press(view, "DyeObserve")
	await org1d2_work(view, "looking at the waste")
	check(org1d2_line(view.results, "Dye0_1_Bath").begins_with(tr("dyeing_panel.name.waste")), "ORG1d-2 the waste is seen: " + org1d2_line(view.results, "Dye0_1_Bath"))
	org1d2_clean(view, "observe")

	# The lime of an oiled cotton's paste is weighed against the paste; a
	# recipe without lime has no lime line.
	org1d2_pick(view.dye_target, "auto:cloth", "newest cloth")
	org1d2_recipe(view, "cotton", "alum", "alizarin_paste", true)
	await frames()
	var paste_line := (view.find_child("DyeDraftStep_4", true, false).get_child(0) as Label).text
	check(org1d2_lime(view, "2", "dyeing_panel.lime_base.paste") and paste_line.contains(tr("dyeing_panel.input.lime_percent") % ["2", tr("dyeing_panel.lime_base.paste")]), "ORG1d-2.1 the chalk of the paste: " + paste_line)
	view.clear_draft()
	org1d2_recipe(view, "wool", "iron", "alizarin_paste")
	await frames()
	check(org1d2_lime(view) and is_zero_approx(view.lime_percent.value), "ORG1d-2.1 no lime line where the recipe uses none")
	view.clear_draft()

	# 7. A refusal leaves the bench unchanged.
	var exported := str(view.session.export_json())
	org1d2_pick(view.dye_target, "auto:cloth", "newest cloth")
	org1d2_pick(view.fibre_choice, "wool", "wool")
	org1d2_press(view, "DyeCut")
	org1d2_pick(view.mordant_choice, "alum", "mordant")
	view.mordant_percent.value = 20.0
	org1d2_press(view, "DyeMordantStep")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("dyeing_panel.refusal.mordant_range"), "ORG1d-2 mordant range refusal: " + view.status.text)
	check(view.session.export_json() == exported, "ORG1d-2 a refusal leaves the bench unchanged")
	await org1d2_show(view, view.find_child("DyeDyeSection", true, false))
	await org1d2_capture("refusal")
	view.clear_draft()
	for code: String in view.REFUSALS:
		if code != "input":
			check(view.refusal_text({"error": {"kind": "dyeing", "code": code}}) != view.refusal_text({"error": {"kind": "dyeing", "code": "input"}}), "ORG1d-2 refusal text for " + code)

	# 8. While dyeing work runs, the dyeing controls wait and distillation
	# does not.
	org1d2_press(view, "DyeCut")
	check(view.request_draft().get("ok", false), "ORG1d-2 a cut is requested " + view.status.text)
	view.refresh()
	await frames()
	check((view.find_child("DyeCut", true, false) as Button).disabled, "ORG1d-2 the dyeing bench is locked while its work runs")
	(organic_panel.find_child("TabTar", true, false) as Button).pressed.emit()
	await frames()
	check(not (organic_panel.find_child("OrganicDistillTar", true, false) as Button).disabled and not view.visible, "ORG1d-2 distillation is not locked by dyeing")
	tab.pressed.emit()
	await frames()
	await org1d2_deliver(view)
	check(not (view.find_child("DyeCut", true, false) as Button).disabled, "ORG1d-2 unlocked after delivery")

	# 9. UI3 off-main-thread estimate, then save and load.
	sandbox.background_compute = true
	org1d2_press(view, "DyeCut")
	check(not view._estimating.is_empty() and not view.draft_estimate.visible, "ORG1d-2 UI3 estimate runs off main thread")
	check(await until(func(): return view._estimating.is_empty()), "ORG1d-2 UI3 estimate arrives")
	check(view.draft_estimate.visible, "ORG1d-2 UI3 estimate is shown")
	sandbox.background_compute = false
	view.clear_draft()
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = view.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ORG1d-2 workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_dyeing().export_json() == exported, "ORG1d-2 bench identical after reload")
	organic_panel.get_parent().queue_free()
	await frames()


func elec2c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("elec2c-" + name + ".png")) == OK, "capture elec2c " + name)


func elec2c_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "ca-", "salt_panel.", "elec_panel.", "metallurgy_panel.", "ceramics_panel.", "chlor", "salt_", "auto:", "RUST_", "%s", "%d", "{"]:
		check(not text.contains(token), "ELEC2c " + where + " shows no internal text " + token)


func elec2c_deliver(view: Control) -> void:
	var job: Dictionary = PanelWork.pending("chlor-alkali")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ELEC2c the work is done today")
	else:
		check(job.get("expected_day") != null, "ELEC2c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "ELEC2c days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("chlor-alkali").is_empty(), "ELEC2c the work has arrived")


## Requests the draft as research work and delivers it.
func elec2c_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "ELEC2c " + what + " is requested " + view.status.text)
	if response.get("ok", false): await elec2c_deliver(view)


func elec2c_press(view: Control, button: String) -> void:
	(view.find_child(button, true, false) as Button).pressed.emit()


func elec2c_choose(control: OptionButton, prefix: String, what: String) -> void:
	check(elec1c_choose_option(control, prefix), "ELEC2c " + what + " can be chosen: " + prefix)


## Two brines (the catholyte's about 170 g/L, the anolyte's saturated).
func elec2c_brines(view: Control) -> void:
	for entry: Array in [[550.0, 104.5], [400.0, 200.0]]:
		view.water_grams.value = entry[0]
		view.salt_grams.value = entry[1]
		elec2c_press(view, "SaltPrepareBrine")


## The newest container whose list text begins with `name`.
func elec2c_newest(control: OptionButton, name: String) -> int:
	for index in range(control.item_count - 1, -1, -1):
		if control.get_item_text(index).begins_with(name) and not str(control.get_item_metadata(index)).begins_with("auto:"): return index
	return -1


func elec2c_pick_newest(control: OptionButton, name: String, back: int = 0) -> String:
	var found := []
	for index in range(control.item_count - 1, -1, -1):
		if control.get_item_text(index).begins_with(name) and not str(control.get_item_metadata(index)).begins_with("auto:"): found.append(index)
	check(found.size() > back, "ELEC2c a container named " + name + " is listed")
	if found.size() <= back: return ""
	control.select(found[back])
	control.item_selected.emit(found[back])
	return str(control.get_item_metadata(found[back]))


func elec2c_grams_of(view: Control, id: String) -> float:
	for item: Dictionary in view.source_items:
		if str(item.id) == id: return snappedf(float(item.kg) * 1000.0 - 0.05, 0.1)
	return 0.0


## Charges the cell from the two newest brines with the chosen electrodes.
func elec2c_assemble(view: Control, anode: String, cathode: String, box_salt: float) -> void:
	elec2c_choose(view.anode_choice, anode, "anode")
	elec2c_choose(view.cathode_choice, cathode, "cathode")
	var brine := tr("salt_panel.name.brine")
	var anolyte := elec2c_pick_newest(view.anolyte_choice, brine)
	var catholyte := elec2c_pick_newest(view.catholyte_choice, brine, 1)
	view.anolyte_grams.value = elec2c_grams_of(view, anolyte)
	view.catholyte_grams.value = elec2c_grams_of(view, catholyte)
	view.box_salt_grams.value = box_salt
	elec2c_press(view, "SaltAssemble")


func elec2c_batch_text(view: Control) -> String:
	return met1c_text(view.results.find_child("SaltBatch_0", true, false))


func elec2c_find(view: Control, suffix: String) -> Label:
	var group: Node = view.results.find_child("SaltBatch_0", true, false)
	if group == null: return null
	for child: Node in group.get_children():
		if str(child.name).ends_with(suffix): return child as Label
	return null


func elec2c_show(view: Control, suffix: String, name: String) -> void:
	await view._scroll_to_results()
	var target := elec2c_find(view, suffix)
	if target != null: view._operations_scroll.ensure_control_visible(target)
	await elec2c_capture(name)


## ELEC2c (elec2c-screens.md): the salt electrolysis tab.
func salt() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenElectro"), "ELEC2c the electricity screen opens")
	await frames()
	var panel: Control = bench.find_child("ElecPanel", true, false)
	check(panel != null, "ELEC2c the panel opens")
	if panel == null: return
	check(panel.tab_salt.text == tr("salt_panel.tab") and panel.salt == null, "ELEC2c the third tab, made when first shown")
	panel.tab_salt.pressed.emit()
	await frames()
	var view: Control = panel.salt
	check(view != null and view.is_visible_in_tree() and not panel.elec_columns.visible and panel.tab_salt.button_pressed, "ELEC2c the salt tab replaces the electricity columns")
	for column in ["SaltSamplesScroll", "SaltOperationsScroll", "SaltNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "ELEC2c three columns on the screen: " + column)
	for entry: Array in [["SaltCellSection", "salt_panel.section.cell"], ["SaltAnalysisSection", "salt_panel.section.analysis"], ["SaltBleachSection", "salt_panel.section.bleach"]]:
		check((view.find_child(str(entry[0]) + "Title", true, false) as Label).text == tr(entry[1]), "ELEC2c section " + str(entry[1]))
	var warning: Label = view.find_child("SaltChlorineNote", true, false)
	check(warning != null and warning.text == tr("salt_panel.note.chlorine") and warning.is_visible_in_tree(), "ELEC2c the chlorine warning is shown")
	var stocks := ["salt", "water", "slaked_lime", "magnetite_anode", "carbon_anode", "iron_cathode"]
	for index in stocks.size():
		check(index < view.source_choice.item_count and view.source_choice.get_item_text(index).begins_with(tr("salt_panel.name." + stocks[index])), "ELEC2c standard stock order %d" % index)
	elec2c_clean(view, "start")

	# 1. Brine, then the cell charged with a carbon anode.
	elec2c_brines(view)
	check(view.draft_action(view._draft_steps()) == "salt_brine", "ELEC2c brine work")
	await elec2c_work(view, "two brines")
	check(met1c_text(view.results).contains(tr("salt_panel.name.brine_numbered") % 1) and met1c_text(view.results).contains(tr("salt_panel.name.brine_numbered") % 2), "ELEC2c the brines are weighed, each by its number")
	elec2c_assemble(view, tr("salt_panel.name.carbon_anode"), tr("salt_panel.name.iron_cathode"), 400.0)
	check((view.find_child("SaltCatholyteGramsLabel", true, false) as Label).text == tr("salt_panel.input.catholyte") % elec2c_number(view.catholyte_grams.value), "ELEC2c the catholyte input names its grams")
	view._operations_scroll.scroll_vertical = 0
	await elec2c_capture("assemble")
	await elec2c_work(view, "assembling the cell")

	# 2. A day of current at 85 C, then looking and weighing the electrodes.
	view.current_a.value = 1.5
	view.run_hours.value = 20.0
	view.run_temperature.value = 85
	elec2c_press(view, "SaltRun")
	elec2c_press(view, "SaltObserveCell")
	elec2c_press(view, "SaltWeighElectrodes")
	check(view.draft_action(view._draft_steps()) == "salt_run" and view.draft.size() == 4, "ELEC2c a run names its work; both electrodes are weighed")
	await elec2c_work(view, "the run")
	var voltage := elec2c_find(view, "RunVoltage")
	check(voltage != null and voltage.text.contains("→"), "ELEC2c start and end voltage")
	check(elec2c_find(view, "RunCurrent") != null and elec2c_find(view, "RunCharge") != null and elec2c_find(view, "RunTemperature") != null and elec2c_find(view, "RunStopped") == null, "ELEC2c current, charge and temperature")
	var run_text := elec2c_batch_text(view)
	check(run_text.contains(tr("salt_panel.obs.salt_in_anode_box")) and run_text.contains(tr("salt_panel.obs.yellowish_liquid")) and run_text.contains(tr("salt_panel.section.cell")), "ELEC2c the cell as seen: " + run_text)
	check(elec2c_find(view, "Weigh_anode") != null and elec2c_find(view, "Weigh_cathode") != null, "ELEC2c both electrodes on the balance")
	check(met1c_text(view.records).contains(tr("saved_text.salt.electrolysis").format({"anode": tr("salt_panel.anode.carbon")})), "ELEC2c the run record names the carbon anode")
	elec2c_clean(view, "run")
	await elec2c_show(view, "RunVoltage", "run")

	# 3. Both cell gases.
	elec2c_choose(view.gas_choice, tr("salt_panel.name.anode_gas"), "anode gas")
	elec2c_press(view, "SaltAnalyseGas")
	elec2c_choose(view.gas_choice, tr("salt_panel.name.cathode_gas"), "cathode gas")
	elec2c_press(view, "SaltAnalyseGas")
	await elec2c_work(view, "gas analyses")
	for suffix in ["Chlorine", "Oxygen", "CarbonDioxide", "Hydrogen"]:
		check(elec2c_find(view, suffix) != null, "ELEC2c gas line " + suffix)
	check(elec2c_batch_text(view).contains(tr("salt_panel.obs.gas_burns")), "ELEC2c the cathode gas burns")
	check(met1c_text(view.records).contains(tr("saved_text.salt.gas")), "ELEC2c the gas record")
	elec2c_clean(view, "gas")
	await elec2c_show(view, "Chlorine", "gas")

	# 4. The catholyte titrated after taking the cell apart: the first current
	# efficiency, the claim's baseline and a prior prediction.
	elec2c_press(view, "SaltDisassemble")
	elec2c_choose(view.titrate_choice, tr("salt_panel.name.catholyte"), "catholyte")
	view.titrate_grams.value = 10.0
	elec2c_press(view, "SaltTitrate")
	check(view.draft_action(view._draft_steps()) == "salt_titrate", "ELEC2c a titration names its work")
	await elec2c_work(view, "catholyte titration")
	for suffix in ["SodiumHydroxide", "SodiumChloride", "Efficiency"]:
		check(elec2c_find(view, suffix) != null, "ELEC2c titration line " + suffix)
	check(met1c_text(view.records).contains(tr("saved_text.salt.catholyte")), "ELEC2c the titration record")
	elec2c_clean(view, "titration")
	await elec2c_show(view, "Efficiency", "titration")
	view.claim.text = "elec2c salt cell efficiency"
	check(view.create_claim().get("ok", false), "ELEC2c claim created")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.SALT_CATHOLYTE and view.link_evidence().get("ok", false), "ELEC2c efficiency baseline linked: " + view.status.text)
	var measured: Dictionary = view._bench().get("catholyte", {}).get("current_efficiency", {})
	view.predicted.value = snappedf(float(measured.get("value", 0.0)) * 100.0, 0.1)
	view.tolerance.value = 5.0
	check(view.predicted_label.text == tr("salt_panel.predict_efficiency") % ("%.1f" % view.predicted.value), "ELEC2c the prediction label")
	check(view.predict().get("ok", false), "ELEC2c efficiency prediction registered")

	# 5. Chlorine over slaked lime and the powder's available chlorine.
	view.lime_grams.value = 40.0
	view.absorb_temperature.value = 35
	view.absorb_hours.value = 4.0
	elec2c_press(view, "SaltAbsorb")
	elec2c_press(view, "SaltAssay")
	check(view.draft_action(view._draft_steps()) == "salt_absorb", "ELEC2c the absorption names the work")
	await elec2c_work(view, "bleaching powder")
	check(elec2c_find(view, "Powder") != null and elec2c_find(view, "AvailableChlorine") != null, "ELEC2c the powder and its available chlorine")
	check(met1c_text(view.records).contains(tr("saved_text.salt.bleach")), "ELEC2c the bleaching record")
	elec2c_choose(view.source_choice, tr("salt_panel.name.powder"), "powder")
	elec2c_press(view, "SaltObserveLot")
	await elec2c_work(view, "looking at the powder")
	check(elec2c_batch_text(view).contains(tr("salt_panel.obs.white_powder")) and elec2c_batch_text(view).contains(tr("salt_panel.name.powder_numbered") % 1), "ELEC2c the first powder is white")
	check(met1c_text(view.records).contains(tr("salt_panel.name.powder_numbered") % 1), "ELEC2c the notebook calls the powder by the same number")
	await view._scroll_to_results()
	elec2c_clean(view, "bleach")
	await elec2c_capture("bleach")

	# 6. A second cell run, taken apart and titrated in one work (another
	# method): the prediction is verified.
	elec2c_brines(view)
	await elec2c_work(view, "two more brines")
	elec2c_assemble(view, tr("salt_panel.name.anode") + "（", tr("salt_panel.name.cathode") + "（", 300.0)
	view.run_hours.value = 20.0
	elec2c_press(view, "SaltRun")
	elec2c_press(view, "SaltDisassemble")
	elec2c_choose(view.titrate_choice, tr("salt_panel.name.catholyte"), "the new catholyte")
	elec2c_press(view, "SaltTitrate")
	await elec2c_work(view, "second cell")
	check(elec2c_find(view, "Efficiency") != null, "ELEC2c the second current efficiency")
	for key: String in ["anode_gas_numbered", "cathode_gas_numbered", "anolyte_numbered", "catholyte_numbered"]:
		var second := tr("salt_panel.name." + key) % 2
		check(view.source_items.any(func(item: Dictionary): return str(item.name) == second), "ELEC2c the second cell's products are numbered: " + second)
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == tr("salt_panel.name.catholyte_numbered") % 1), "ELEC2c the first catholyte keeps its number")
	view.role.select(1)
	check(view.link_evidence().get("ok", false), "ELEC2c efficiency validation linked: " + view.status.text)
	# Version 2: a titration needs a blank of the same run, which the screen
	# cannot run yet (N2d).
	await note2c_stage(view, "SaltLimits", "ELEC2c efficiency", ["MissingBlank"])
	var notebook_scroll: ScrollContainer = view.find_child("SaltNotebookScroll", true, false)
	await view._scroll_to_results()
	notebook_scroll.scroll_vertical = maxi(0, int(view.study_line.position.y) - 40)
	await elec2c_capture("notebook")
	notebook_scroll.scroll_vertical = 0

	# 7. A cell charged with the used liquors: a refusal first, then a long
	# run the supply cuts out; no current efficiency from a caustic charge.
	elec2c_choose(view.anode_choice, tr("salt_panel.name.anode") + "（", "used anode")
	elec2c_choose(view.cathode_choice, tr("salt_panel.name.cathode") + "（", "used cathode")
	var catholyte := elec2c_pick_newest(view.catholyte_choice, tr("salt_panel.name.catholyte"))
	var anolyte := elec2c_pick_newest(view.anolyte_choice, tr("salt_panel.name.anolyte"))
	view.catholyte_grams.value = elec2c_grams_of(view, catholyte)
	view.anolyte_grams.value = elec2c_grams_of(view, anolyte)
	view.box_salt_grams.value = 100.0
	elec2c_press(view, "SaltAssemble")
	await elec2c_work(view, "assembling with used liquors")
	var exported := str(view.session.export_json())
	view.run_temperature.value = 101
	elec2c_press(view, "SaltRun")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("salt_panel.refusal.temperature_range"), "ELEC2c temperature refusal: " + view.status.text)
	check(view.session.export_json() == exported, "ELEC2c a refusal leaves the bench unchanged")
	await view._scroll_to_results()
	view._operations_scroll.scroll_vertical = maxi(0, int(view.draft_rows.position.y) - 30)
	await elec2c_capture("refusal")
	view.clear_draft()
	for code in view.REFUSALS:
		if code != "input":
			check(view.refusal_text({"error": {"kind": "salt_cell", "code": code}}) != view.refusal_text({"error": {"kind": "salt_cell", "code": "input"}}), "ELEC2c refusal text for " + code)
	view.run_temperature.value = 85
	view.run_hours.value = 200.0
	elec2c_press(view, "SaltRun")
	elec2c_press(view, "SaltDisassemble")
	elec2c_choose(view.titrate_choice, tr("salt_panel.name.catholyte"), "the last catholyte")
	elec2c_press(view, "SaltTitrate")
	await elec2c_work(view, "a long run")
	var stopped := elec2c_find(view, "RunStopped")
	check(stopped != null and stopped.text == tr("salt_panel.stopped.concentration_range"), "ELEC2c the supply cut out is told")
	check(elec2c_find(view, "SodiumHydroxide") != null and elec2c_find(view, "Efficiency") == null, "ELEC2c no efficiency from a caustic charge")
	elec2c_clean(view, "stopped")
	await elec2c_show(view, "RunStopped", "stopped")
	check(view.results.find_child("SaltBatch_3", true, false) == null, "ELEC2c at most three works are shown")

	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	elec2c_choose(view.source_choice, tr("salt_panel.name.water"), "water")
	elec2c_press(view, "SaltObserveLot")
	check(not view._estimating.is_empty() and not view.draft_estimate.visible, "ELEC2c UI3 estimate runs off main thread")
	check(await until(func(): return view._estimating.is_empty()), "ELEC2c UI3 estimate arrives")
	check(view.draft_estimate.visible, "ELEC2c UI3 estimate is shown")
	sandbox.background_compute = false
	view.clear_draft()

	# The electricity tabs are as before.
	panel.tab_battery.pressed.emit()
	await frames()
	check(panel.elec_columns.visible and not view.visible and not (panel.find_child("AssembleDaniell", true, false) as Button).disabled, "ELEC2c the battery tab returns")
	panel.tab_salt.pressed.emit()
	await frames()

	# Save and load preserves the salt cell bench.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = view.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ELEC2c workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_chlor_alkali().export_json() == exported, "ELEC2c bench identical after reload")
	panel.get_parent().queue_free()
	await frames()


func elec2c_number(value: float) -> String:
	return load("res://scripts/metallurgy_panel.gd")._number_text(value)


func hp1c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("hp1c-" + name + ".png")) == OK, "capture hp1c " + name)


func hp1c_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "hp-", "hp_panel.", "salt_panel.", "elec_panel.", "ceramics_panel.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "Hp"]:
		check(not text.contains(token), "HP1c " + where + " shows no internal text " + token)


func hp1c_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "HP1c " + what + " is requested " + view.status.text)
	if not response.get("ok", false): return
	var job: Dictionary = PanelWork.pending("high-pressure")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "HP1c " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "HP1c " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1c days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("high-pressure").is_empty(), "HP1c " + what + " has arrived")


func hp1c_press(view: Control, button: String) -> void:
	(view.find_child(button, true, false) as Button).pressed.emit()


func hp1c_choose(view: Control, key: String, prefix: String, what: String) -> void:
	check(elec1c_choose_option(view.gas_choices[key], prefix), "HP1c " + what + " can be chosen: " + prefix)


## The lines of the newest work's results.
func hp1c_batch(view: Control) -> String:
	return met1c_text(view.results.find_child("HpBatch_0", true, false))


func hp1c_find(view: Control, fragment: String) -> Label:
	var group: Node = view.results.find_child("HpBatch_0", true, false)
	if group == null: return null
	for child: Node in group.get_children():
		if str(child.name).contains(fragment): return child as Label
	return null


func hp1c_show(view: Control, fragment: String, name: String) -> void:
	await view._scroll_to_results()
	var target := hp1c_find(view, fragment)
	if target != null: view._operations_scroll.ensure_control_visible(target)
	await hp1c_capture(name)


## HP1c-1 (hp1c-screens.md): the high-pressure screen.
func high_pressure() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.text(bench, "OpenHighPressure") == tr("hp_panel.title") and BenchMenu.index(bench, "OpenHighPressure") == BenchMenu.index(bench, "OpenOrganic") + 1, "HP1c the menu lists the high-pressure screen after the organic one")
	if not capture_dir.is_empty():
		var menu: MenuButton = BenchMenu.menu(bench)
		menu.show_popup()
		await hp1c_capture("menu")
		menu.get_popup().hide()
		await frames()
	check(BenchMenu.choose(bench, "OpenHighPressure"), "HP1c the high-pressure screen is chosen from the menu")
	await frames()
	var view: Control = bench.find_child("HighPressurePanel", true, false)
	check(view != null, "HP1c the panel opens")
	if view == null: return
	for column in ["HpSamplesScroll", "HpOperationsScroll", "HpNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "HP1c three columns on the screen: " + column)
	for entry: Array in [["TabHpSource", "hp_panel.tab.source"], ["TabHpSynthesis", "hp_panel.tab.synthesis"], ["TabHpAnalysis", "salt_panel.section.analysis"]]:
		check((view.find_child(entry[0], true, false) as Button).text == tr(entry[1]), "HP1c tab " + str(entry[1]))
	var warning: Label = view.find_child("HpFlammableNote", true, false)
	check(warning != null and warning.text == tr("hp_panel.note.flammable") and warning.is_visible_in_tree(), "HP1c the hydrogen warning is shown")
	check(view.sections["source"].visible and not view.sections["synthesis"].visible, "HP1c the source tab opens first")
	var stocks := ["hp_panel.name.electrolytic_hydrogen", "sulfuric_panel.parameter_air", "location_study.material_name.water"]
	var first_names: Array = view.source_items.slice(0, 2).map(func(item: Dictionary): return str(item.name))
	check(first_names == [tr(stocks[0]), tr(stocks[1])], "HP1c the gas stocks come first")
	var holder_text := met1c_text(view.container_list)
	var gauge := (tr("hp_panel.holder_row") % [tr("hp_panel.name.electrolytic_hydrogen"), "1.0", "25.0", "\t"]).split("\t")[0]
	check(holder_text.contains(gauge), "HP1c a holder's gauge: " + holder_text.split("\n")[0])
	var hydrogen_amount: SpinBox = view.amounts["wash"]
	check(is_equal_approx(hydrogen_amount.value, hydrogen_amount.max_value) and hydrogen_amount.value > 400.0, "HP1c an amount starts at the whole holder")
	check(view.weigh_button.disabled, "HP1c a gas cannot be weighed on the balance")
	hp1c_clean(view, "start")

	var burn_label: Label = view.find_child("HpBurnHydrogenLabel", true, false)
	check(burn_label.text == tr("hp_panel.name.electrolytic_hydrogen") + "　" + tr("hp_panel.input.amount") % elec2c_number(34.4), "HP1c the burner's hydrogen amount names the gas: " + burn_label.text)

	# 1. Synthesis gas: hydrogen burnt with air, dried over caustic soda.
	hp1c_press(view, "HpBurn")
	hp1c_press(view, "HpDry")
	check(view.draft_action(view._draft_steps()) == "hp_burn", "HP1c burning names the work")
	check(met1c_text(view.draft_rows).contains(tr("hp_panel.op.burn")) and met1c_text(view.draft_rows).contains(tr("hp_panel.name.burnt")), "HP1c the draft names the gas to be made")
	var burn_box: Control = view.find_child("HpBurnGas", true, false).get_parent().get_parent()
	view._operations_scroll.scroll_vertical = int(burn_box.position.y)
	await hp1c_capture("source")
	await hp1c_work(view, "synthesis gas")
	check(hp1c_batch(view).contains(tr("research_work.job.panel_name") % [tr("hp_panel.title"), tr("hp_panel.op.burn")]), "HP1c the work's heading")
	var burnwater := tr("hp_panel.name.numbered") % [tr("hp_panel.name.burnwater"), 1]
	check(hp1c_batch(view).contains(burnwater), "HP1c the burner's water is weighed by its number: " + hp1c_batch(view))
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == tr("hp_panel.name.numbered") % [tr("hp_panel.name.dried"), 1]), "HP1c the dried gas is numbered")
	hp1c_clean(view, "synthesis gas")
	view.select_tab("analysis")
	hp1c_choose(view, "analyse", tr("hp_panel.name.dried"), "the dried gas")
	hp1c_press(view, "HpAnalyse")
	await hp1c_work(view, "the gas analysis")
	var analysis_text := hp1c_batch(view)
	check(analysis_text.contains(tr("hp_panel.place.hempel_combustion")) and analysis_text.contains(tr("hp_panel.value.hydrogen").split(" ")[0]) and analysis_text.contains(tr("hp_panel.value.residue").split(" ")[0]), "HP1c the Hempel lines: " + analysis_text)
	check(met1c_text(view.records).contains(tr("saved_text.salt.gas")), "HP1c the gas analysis record")
	hp1c_clean(view, "analysis")
	await hp1c_show(view, "hp_hydrogen_fraction", "analysis")

	# 2. Compression (electric), drying under pressure and the synthesis tube.
	view.select_tab("synthesis")
	hp1c_choose(view, "compress", tr("hp_panel.name.dried"), "the synthesis gas")
	hp1c_press(view, "HpCompress")
	view.dry_agent.select(0)
	view.dry_agent_g.value = 50.0
	view.select_tab("source")
	hp1c_choose(view, "dry", tr("hp_panel.name.pressed"), "the pressed gas to be made")
	hp1c_press(view, "HpDry")
	view.select_tab("synthesis")
	check(view.synthesis_pressure.text == tr("hp_panel.input.cylinder_pressure") % "—", "HP1c the pressure of a cylinder not made yet is unknown: " + view.synthesis_pressure.text)
	hp1c_press(view, "HpSynthesis")
	check(view.draft_action(view._draft_steps()) == "hp_synthesis", "HP1c the synthesis names the work")
	await hp1c_work(view, "the first synthesis")
	var pressure_line := tr("hp_panel.input.cylinder_pressure") % "100"
	check(hp1c_batch(view).contains(pressure_line), "HP1c the run shows the cylinder's pressure: " + hp1c_batch(view))
	check(hp1c_find(view, "hp_electricity_meter") != null and hp1c_find(view, "hp_steam_meter") == null, "HP1c the electric compressor reads the electricity meter")
	check(hp1c_batch(view).contains(tr("hp_panel.place.receiver")) and hp1c_batch(view).contains(tr("hp_panel.place.off_gas")), "HP1c the receiver and the off-gas readings")
	check(not view.extrapolated_note.visible, "HP1c no extrapolation note at 100 atm")
	for index in range(1, 4):
		check((view.find_child("HpNote_%d" % index, true, false) as Label).is_visible_in_tree(), "HP1c note %d under the results" % index)
	check(view.synthesis_pressure.text == tr("hp_panel.input.cylinder_pressure") % "100", "HP1c the chosen cylinder's pressure: " + view.synthesis_pressure.text)
	check(met1c_text(view.records).contains(tr("saved_text.hp.synthesis").format({"pressure": "100", "temperature": "450"})), "HP1c the synthesis record's method")
	hp1c_clean(view, "synthesis")
	await hp1c_show(view, "Pressure", "synthesis")

	# 3. The off-gas titrated: the claim's baseline and a prior prediction.
	view.select_tab("analysis")
	hp1c_press(view, "HpTitrate")
	await hp1c_work(view, "the titration")
	var ammonia := hp1c_find(view, "hp_ammonia_fraction")
	check(ammonia != null and ammonia.text.contains(tr("hp_panel.value.ammonia").split(" ")[0]), "HP1c the titrated ammonia")
	check(met1c_text(view.records).contains(tr("saved_text.hp.titrate")), "HP1c the titration record")
	view.claim.text = "hp1c synthesis off-gas"
	check(view.create_claim().get("ok", false), "HP1c claim created")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.HP_TITRATE and view.link_evidence().get("ok", false), "HP1c titration baseline linked: " + view.status.text)
	var measured := 0.0
	for entry: Dictionary in view._bench().get("batches", [])[0].entries:
		for reading: Dictionary in entry.readings:
			if str(reading.instrument) == "hp-ammonia-fraction": measured = float(reading.value) * 100.0
	check(measured > 1.0 and measured < 10.0, "HP1c off-gas ammonia %.2f %%" % measured)
	view.predicted.value = snappedf(measured, 0.1)
	view.tolerance.value = 1.0
	check(view.predicted_label.text == tr("hp_panel.predict_ammonia") % ("%.1f" % view.predicted.value), "HP1c the prediction label")
	check(view.predict().get("ok", false), "HP1c ammonia prediction registered")

	# 4. A second run and its titration in one work (another method): the
	# prediction is verified. Then looking and weighing.
	view.select_tab("synthesis")
	hp1c_choose(view, "synthesis", tr("hp_panel.name.numbered") % [tr("hp_panel.name.dried"), 2], "the same cylinder")
	view.run_minutes.value = 120.0
	hp1c_press(view, "HpSynthesis")
	view.select_tab("analysis")
	hp1c_press(view, "HpTitrate")
	await hp1c_work(view, "a second run")
	view.role.select(1)
	check(view.link_evidence().get("ok", false), "HP1c validation linked: " + view.status.text)
	# Version 2: a second run, but a wide prediction and no blank.
	await note2c_stage(view, "HpLimits", "HP1c ammonia", ["PredictionTooWide", "MissingBlank"])
	var notebook_scroll: ScrollContainer = view.find_child("HpNotebookScroll", true, false)
	await view._scroll_to_results()
	notebook_scroll.scroll_vertical = maxi(0, int(view.study_line.position.y) - 40)
	await hp1c_capture("notebook")
	notebook_scroll.scroll_vertical = 0
	var offgas_index := elec2c_newest(view.source_choice, tr("hp_panel.name.offgas"))
	view.source_choice.select(offgas_index)
	view.source_choice.item_selected.emit(offgas_index)
	hp1c_press(view, "HpObserve")
	var liquid_index := elec2c_newest(view.source_choice, tr("hp_panel.name.liquid"))
	view.source_choice.select(liquid_index)
	view.source_choice.item_selected.emit(liquid_index)
	check(not view.weigh_button.disabled, "HP1c the liquid can be weighed")
	hp1c_press(view, "HpObserve")
	hp1c_press(view, "HpWeigh")
	await hp1c_work(view, "looking and weighing")
	var looks := hp1c_batch(view)
	check(looks.contains(tr("hp_panel.seen.gas_ammonia_smell")) and looks.contains(tr("hp_panel.seen.liquid_boils_off")), "HP1c what is seen: " + looks)
	check(view.results.find_child("HpBatch_3", true, false) == null, "HP1c at most three works are shown")
	hp1c_clean(view, "looks")

	# 5. Refusals leave the bench unchanged.
	var exported := str(view.session.export_json())
	view.select_tab("synthesis")
	hp1c_choose(view, "compress", tr("hp_panel.name.electrolytic_hydrogen"), "electrolytic hydrogen")
	view.stages.value = 1.0
	hp1c_press(view, "HpCompress")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("hp_panel.refusal.discharge_too_hot"), "HP1c too few stages refused: " + view.status.text)
	check(view.session.export_json() == exported, "HP1c a refusal leaves the bench unchanged")
	await view._scroll_to_results()
	view._operations_scroll.scroll_vertical = maxi(0, int(view.draft_rows.position.y) - 30)
	await hp1c_capture("refusal")
	view.clear_draft()
	for code in view.REFUSALS:
		if code != "input":
			check(view.refusal_text({"error": {"kind": "high_pressure", "code": code}}) != view.refusal_text({"error": {"kind": "high_pressure", "code": "input"}}), "HP1c refusal text for " + code)

	# 6. The steam drive reads the steam meter.
	view.stages.value = 5.0
	view.outlet_atm.value = 30.0
	view.drive_choice.select(1)
	view.amounts["compress"].value = 20.0
	hp1c_press(view, "HpCompress")
	check(met1c_text(view.draft_rows).contains(tr("hp_panel.drive.steam")) and met1c_text(view.draft_rows).contains(tr("hp_panel.input.amount") % elec2c_number(20.0)), "HP1c the draft shows the part taken and the drive")
	await hp1c_work(view, "compression by steam")
	check(hp1c_find(view, "hp_steam_meter") != null and hp1c_find(view, "hp_electricity_meter") == null, "HP1c the steam drive reads the steam meter")
	check(hp1c_batch(view).contains(tr("hp_panel.reading.steam").split(" ")[0]), "HP1c the steam line: " + hp1c_batch(view))
	await hp1c_show(view, "hp_steam_meter", "meters")

	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	view.source_choice.select(0)
	view.source_choice.item_selected.emit(0)
	hp1c_press(view, "HpObserve")
	check(not view._estimating.is_empty() and not view.draft_estimate.visible, "HP1c UI3 estimate runs off main thread")
	check(await until(func(): return view._estimating.is_empty()), "HP1c UI3 estimate arrives")
	check(view.draft_estimate.visible, "HP1c UI3 estimate is shown")
	sandbox.background_compute = false
	view.clear_draft()
	hp1c_clean(view, "end")

	# Save and load preserves the high-pressure bench.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = view.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1c workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_high_pressure().export_json() == exported, "HP1c bench identical after reload")
	# A save from before HP1c has no high-pressure bench: it loads with a new one.
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("high_pressure_json"), "HP1c the save holds the high-pressure bench")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "HP1c a save without the bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_high_pressure().get_state().get("bench") == null, "HP1c it starts with a new bench")
	view.get_parent().queue_free()
	await frames()


func poly1b2_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("poly1b2-" + name + ".png")) == OK, "capture poly1b2 " + name)


func poly1b2_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "rubber-", "rubber_panel.", "polymer_panel.", "elec_panel.", "salt_panel.", "ceramics_panel.", "auto:", "RUST_", "material.", "species.", "substance.", "%s", "%d", "{", "Rubber", "latex_albumen", "unit."]:
		check(not text.contains(token), "POLY1b-2 " + where + " shows no internal text " + token)


func poly1b2_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "POLY1b-2 " + what + " is requested " + view.status.text)
	if not response.get("ok", false): return
	var job: Dictionary = PanelWork.pending("rubber")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "POLY1b-2 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "POLY1b-2 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "POLY1b-2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("rubber").is_empty(), "POLY1b-2 " + what + " has arrived")


func poly1b2_press(view: Control, button: String) -> void:
	(view.find_child(button, true, false) as Button).pressed.emit()


## Choose in `control` the item whose text is exactly `text`.
func poly1b2_pick(control: OptionButton, text: String, what: String) -> void:
	for index in control.item_count:
		if control.get_item_text(index) == text:
			control.select(index)
			control.item_selected.emit(index)
			return
	var offered: Array = []
	for index in control.item_count: offered.append(control.get_item_text(index))
	check(false, "POLY1b-2 " + what + " can be chosen: " + text + " in " + str(offered))


func poly1b2_conditions(view: Control, celsius: int, minutes: int) -> void:
	poly1b2_pick(view.cure_temperature, tr("salt_panel.input.temperature") % celsius, "the temperature")
	poly1b2_pick(view.cure_minutes, tr("elec_panel.input.minutes") % str(minutes), "the time")


func poly1b2_numbered(key: String, number: int) -> String:
	return tr("rubber_panel.name.numbered") % [tr(key), number]


## A container as listed, with what is in it.
func poly1b2_listed(kind: String, number: int, material: String) -> String:
	return poly1b2_numbered(kind, number) + "　" + tr(material)


## The lines of the newest work's results.
func poly1b2_batch(view: Control) -> String:
	return met1c_text(view.results.find_child("RubberBatch_0", true, false))


## Scroll the middle column to `target` and capture.
func poly1b2_show(view: Control, target: Control, name: String) -> void:
	for index in range(3): await process_frame
	var scroll: ScrollContainer = view._operations_scroll
	var content: Control = scroll.get_child(0)
	scroll.scroll_vertical = maxi(0, int(target.global_position.y - content.global_position.y) - 6)
	await poly1b2_capture(name)


## POLY1b-2 (poly1b2-screens.md): the polymer screen's rubber tab.
func rubber() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.text(bench, "OpenPolymer") == tr("polymer_panel.title") and BenchMenu.index(bench, "OpenPolymer") == BenchMenu.index(bench, "OpenHighPressure") + 1, "POLY1b-2 the menu lists the polymer screen after the high-pressure one")
	if not capture_dir.is_empty():
		var menu: MenuButton = BenchMenu.menu(bench)
		menu.show_popup()
		await poly1b2_capture("menu")
		menu.get_popup().hide()
		await frames()
	check(BenchMenu.choose(bench, "OpenPolymer"), "POLY1b-2 the polymer screen is chosen from the menu")
	await frames()
	var screen: Control = bench.find_child("PolymerPanel", true, false)
	check(screen != null, "POLY1b-2 the panel opens")
	if screen == null: return
	var view: Control = screen.views["rubber"]
	var tab: Button = screen.find_child("TabPolymerRubber", true, false)
	check(tab.text == tr("polymer_panel.tab.rubber") and tab.button_pressed and view.is_visible_in_tree(), "POLY1b-2 the rubber tab is open")
	for column in ["RubberSamplesScroll", "RubberOperationsScroll", "RubberNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "POLY1b-2 three columns on the screen: " + column)
	for entry: Array in [["RubberNoteCure", "rubber_panel.note.cure"], ["RubberNoteAssay", "rubber_panel.note.assay"], ["RubberNoteTrial", "rubber_panel.note.trial"]]:
		var note: Label = view.find_child(entry[0], true, false)
		check(note != null and note.text == tr(entry[1]) and note.theme_type_variation == &"MutedLabel", "POLY1b-2 note " + str(entry[1]))
	var stocks := ["rubber_panel.name.latex_stock", "rubber_panel.name.acid_stock", "rubber_panel.name.sulphur_stock"]
	check(view.source_items.map(func(item: Dictionary): return str(item.name)) == stocks.map(func(key: String): return tr(key)), "POLY1b-2 the three stocks in order")
	check(met1c_text(view.container_list).contains("1,000.0 g"), "POLY1b-2 the latex stock is weighed in the list")
	# The cure offers every measured temperature and time, the disputed too.
	var temperatures: Array = []
	for index in view.cure_temperature.item_count: temperatures.append(float(view.cure_temperature.get_item_metadata(index)))
	check(temperatures == [120.0, 125.0, 130.0, 135.0, 138.0, 140.0], "POLY1b-2 measured temperatures: " + str(temperatures))
	check(float(view.View.value(view.cure_temperature)) == 135.0 and float(view.View.value(view.cure_minutes)) == 90.0, "POLY1b-2 the cure starts at 135 and 90")
	check(view.cure_minutes.item_count == 11, "POLY1b-2 eleven times at 135 (%d)" % view.cure_minutes.item_count)
	view.cure_temperature.select(5)
	view.cure_temperature.item_selected.emit(5)
	var at140: Array = []
	for index in view.cure_minutes.item_count: at140.append(float(view.cure_minutes.get_item_metadata(index)))
	check(at140 == [120.0, 180.0, 480.0, 540.0], "POLY1b-2 times at 140: " + str(at140))
	poly1b2_conditions(view, 135, 90)
	check(view.choices["pour_to"].get_item_text(0) == poly1b2_numbered("rubber_panel.kind.piece", 1), "POLY1b-2 a new piece is named by its number")
	poly1b2_clean(view, "start")

	# 1. Coagulating 200 g of latex with 1 g of acetic acid.
	poly1b2_press(view, "RubberCoagulate")
	check(view.draft_action(view._draft_steps()) == "rubber_coagulate", "POLY1b-2 coagulating names the work")
	check(met1c_text(view.draft_rows).contains(tr("rubber_panel.name.latex_stock") + " " + tr("soap_panel.weigh_amount") % "200"), "POLY1b-2 the draft names the stocks and amounts: " + met1c_text(view.draft_rows))
	await poly1b2_show(view, view.find_child("RubberOp_coagulate", true, false), "coagulation-inputs")
	await poly1b2_work(view, "coagulation")
	check(poly1b2_batch(view).contains(tr("research_work.job.panel_name") % [tr("polymer_panel.title"), tr("rubber_panel.work.coagulate")]), "POLY1b-2 the work's heading: " + poly1b2_batch(view))
	var raw := poly1b2_numbered("rubber_panel.material.raw_rubber", 1)
	var serum := poly1b2_numbered("rubber_panel.material.latex_serum", 1)
	var balance: String = tr("elec_panel.reading.balance").split(" ")[0]
	check(poly1b2_batch(view).contains(raw + "　" + balance + " 86.") and poly1b2_batch(view).contains(serum + "　" + balance), "POLY1b-2 the rubber and serum are weighed: " + poly1b2_batch(view))
	poly1b2_clean(view, "coagulation")
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "coagulation")

	# 2. Milling 5 g of sulphur into 50 g of raw rubber (10 parts).
	poly1b2_press(view, "RubberMill")
	check(view.draft_action(view._draft_steps()) == "rubber_mill", "POLY1b-2 milling names the work")
	await poly1b2_show(view, view.find_child("RubberOp_mill", true, false), "mill-inputs")
	await poly1b2_work(view, "milling")
	var mix_name := poly1b2_numbered("rubber_panel.kind.mix", 1)
	check(poly1b2_batch(view).contains(mix_name + "　" + balance + " 55."), "POLY1b-2 the mix is weighed: " + poly1b2_batch(view))
	check(met1c_text(view.container_list).contains(poly1b2_listed("rubber_panel.kind.mix", 1, "rubber_panel.material.rubber_sulfur_mix")), "POLY1b-2 the list says what the mix is")
	check(str(view._item("rubber-raw-1-1").get("name", "")) == raw, "POLY1b-2 the raw rubber keeps its number")
	poly1b2_clean(view, "milling")
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "mill")

	# 3. A piece is cut off, then the rest is cured at 135 for 90 minutes and
	# its combined sulphur determined in the same work.
	poly1b2_pick(view.choices["pour"], poly1b2_listed("rubber_panel.kind.mix", 1, "rubber_panel.material.rubber_sulfur_mix"), "the mix to cut")
	view.pour_grams.value = 20.0
	poly1b2_press(view, "RubberPour")
	check(met1c_text(view.draft_rows).contains(tr("lab_bench.build_operations.option_2") + " " + poly1b2_numbered("rubber_panel.kind.piece", 1)), "POLY1b-2 the draft says where it goes: " + met1c_text(view.draft_rows))
	check(view.choices["pour_to"].get_item_text(0) == poly1b2_numbered("rubber_panel.kind.piece", 2), "POLY1b-2 the next new piece follows the draft's")
	await poly1b2_work(view, "cutting a piece")
	var piece1 := poly1b2_listed("rubber_panel.kind.piece", 1, "rubber_panel.material.rubber_sulfur_mix")
	check(met1c_text(view.container_list).contains(piece1), "POLY1b-2 the piece is listed: " + met1c_text(view.container_list))
	poly1b2_pick(view.choices["cure"], poly1b2_listed("rubber_panel.kind.mix", 1, "rubber_panel.material.rubber_sulfur_mix"), "the mix to cure")
	poly1b2_conditions(view, 135, 90)
	poly1b2_press(view, "RubberCure")
	poly1b2_pick(view.choices["assay"], poly1b2_listed("rubber_panel.kind.mix", 1, "rubber_panel.material.rubber_sulfur_mix"), "the mix to determine")
	poly1b2_press(view, "RubberAssay")
	check(view.draft_action(view._draft_steps()) == "rubber_cure", "POLY1b-2 curing names the work")
	await poly1b2_work(view, "the cure")
	var cure_text := poly1b2_batch(view)
	var conditions: String = view.cure_conditions_text(135.0, 90.0)
	check(cure_text.contains(tr("rubber_panel.op.cure") + "　" + conditions), "POLY1b-2 the cure's conditions: " + cure_text)
	check(cure_text.contains(mix_name + "　" + tr("salt_panel.obs.temperature").split(" ")[0] + " 13"), "POLY1b-2 the thermometer is read: " + cure_text)
	check(cure_text.contains(mix_name + "　" + tr("rubber_panel.reading.sulphur").split(" ")[0] + " 2."), "POLY1b-2 the combined sulphur is read: " + cure_text)
	var cured_listed := poly1b2_listed("rubber_panel.kind.mix", 1, "rubber_panel.material.soft_vulcanized_rubber")
	check(met1c_text(view.container_list).contains(cured_listed), "POLY1b-2 the cured mix is listed as vulcanised: " + met1c_text(view.container_list))
	var cure_method: String = tr("saved_text.rubber.cure").format({"temperature": "135", "minutes": "90"})
	check(met1c_text(view.records).contains(cure_method), "POLY1b-2 the cure record's method: " + met1c_text(view.records))
	check(met1c_text(view.records).contains(tr("rubber_panel.op.cure") + "　" + conditions), "POLY1b-2 the record names the cure's conditions")
	poly1b2_clean(view, "cure")
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "cure")

	# 4. The claim's baseline and a prior prediction, then a determination of
	# its own (another method) verifies it.
	view.claim.text = "poly1b2 combined sulphur"
	check(view.create_claim().get("ok", false), "POLY1b-2 claim created")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.RUBBER_ASSAY and view.link_evidence().get("ok", false), "POLY1b-2 determination baseline linked: " + view.status.text)
	var measured := 0.0
	for entry: Dictionary in view._bench().get("batches", [])[0].steps:
		for reading: Dictionary in entry.readings:
			if str(reading.instrument) == "rubber-sulphur-assay": measured = float(reading.value) * 100.0
	check(measured > 2.0 and measured < 2.4, "POLY1b-2 combined sulphur %.3f %%" % measured)
	view.predicted.value = snappedf(measured, 0.01)
	view.tolerance.value = 0.3
	check(view.predicted_label.text == tr("rubber_panel.predict_sulphur") % ("%.2f" % view.predicted.value), "POLY1b-2 the prediction label: " + view.predicted_label.text)
	check(view.predict().get("ok", false), "POLY1b-2 sulphur prediction registered")
	poly1b2_pick(view.choices["assay"], cured_listed, "the cured mix")
	poly1b2_press(view, "RubberAssay")
	await poly1b2_work(view, "a second determination")
	check(met1c_text(view.records).contains(tr("saved_text.rubber.assay")), "POLY1b-2 the determination record")
	view.role.select(1)
	check(view.link_evidence().get("ok", false), "POLY1b-2 validation linked: " + view.status.text)
	# Version 2: the same sample determined again, a wide prediction and no
	# blank.
	await note2c_stage(view, "RubberLimits", "POLY1b-2 sulphur", ["SameSample", "PredictionTooWide", "MissingBlank"])
	var notebook_scroll: ScrollContainer = view.find_child("RubberNotebookScroll", true, false)
	notebook_scroll.scroll_vertical = maxi(0, int(view.study_line.position.y) - 40)
	poly1b2_clean(view, "determination")
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "assay")
	notebook_scroll.scroll_vertical = 0

	# 5. Swelling and stretching the cured piece and the raw rubber.
	poly1b2_pick(view.choices["swell"], cured_listed, "the cured piece to soak")
	poly1b2_press(view, "RubberSwell")
	poly1b2_pick(view.choices["stretch"], cured_listed, "the cured piece to stretch")
	poly1b2_press(view, "RubberStretch")
	poly1b2_pick(view.choices["swell"], raw, "the raw rubber to soak")
	poly1b2_press(view, "RubberSwell")
	poly1b2_pick(view.choices["stretch"], raw, "the raw rubber to stretch")
	poly1b2_press(view, "RubberStretch")
	check(view.draft_action(view._draft_steps()) == "rubber_trial", "POLY1b-2 trials name the work")
	await poly1b2_work(view, "the trials")
	var trials := poly1b2_batch(view)
	for expected: Array in [[mix_name, "rubber_panel.line.swelling", "rubber_panel.swelling.swells_undissolved"], [mix_name, "rubber_panel.line.stretch", "rubber_panel.stretch.elastic"], [raw, "rubber_panel.line.swelling", "rubber_panel.swelling.swells_and_dissolves"], [raw, "rubber_panel.line.stretch", "rubber_panel.stretch.plastic_tacky"]]:
		check(trials.contains(str(expected[0]) + "　" + tr(expected[1]) % tr(expected[2])), "POLY1b-2 trial line " + str(expected[2]) + ": " + trials)
	check(met1c_text(view.records).contains(tr("saved_text.rubber.trial")), "POLY1b-2 the trial record")
	poly1b2_clean(view, "trials")
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "trials")

	# 6. Hard rubber (50 parts, 138 for 720 minutes), then looks.
	view.mill_grams.value = 20.0
	view.sulphur_grams.value = 10.0
	poly1b2_pick(view.choices["mill"], raw, "the raw rubber")
	poly1b2_press(view, "RubberMill")
	poly1b2_pick(view.choices["cure"], tr("rubber_panel.kind.mix"), "the new mix (made by the same work)")
	poly1b2_conditions(view, 138, 720)
	poly1b2_press(view, "RubberCure")
	await poly1b2_work(view, "the hard rubber")
	var hard_listed := poly1b2_listed("rubber_panel.kind.mix", 2, "rubber_panel.material.ebonite")
	check(met1c_text(view.container_list).contains(hard_listed), "POLY1b-2 the hard rubber is listed as ebonite: " + met1c_text(view.container_list))
	poly1b2_pick(view.source_choice, hard_listed, "the ebonite")
	poly1b2_press(view, "RubberObserve")
	poly1b2_pick(view.source_choice, tr("rubber_panel.name.latex_stock"), "the latex")
	poly1b2_press(view, "RubberObserve")
	poly1b2_press(view, "RubberWeigh")
	poly1b2_pick(view.choices["stretch"], hard_listed, "the ebonite to stretch")
	poly1b2_press(view, "RubberStretch")
	await poly1b2_work(view, "looking")
	var looks := poly1b2_batch(view)
	check(looks.contains(poly1b2_numbered("rubber_panel.kind.mix", 2) + "　" + tr("rubber_panel.look.ebonite")) and looks.contains(tr("rubber_panel.name.latex_stock") + "　" + tr("rubber_panel.look.latex")), "POLY1b-2 what is seen: " + looks)
	check(looks.contains(tr("rubber_panel.stretch.hard")), "POLY1b-2 hard rubber hardly stretches: " + looks)
	check(view.results.find_child("RubberBatch_3", true, false) == null, "POLY1b-2 at most three works are shown")
	poly1b2_clean(view, "looks")

	# 7. Refusals leave the bench unchanged.
	var exported := str(view.session.export_json())
	poly1b2_pick(view.choices["cure"], piece1, "the uncured piece")
	for refusal: Array in [[135, 300, "source_conflict"], [140, 480, "time_unmeasured"], [138, 720, "temperature_unmeasured"]]:
		poly1b2_conditions(view, int(refusal[0]), int(refusal[1]))
		poly1b2_press(view, "RubberCure")
		check(not view.request_draft().get("ok", true) and view.status.text == tr("rubber_panel.refusal." + str(refusal[2])), "POLY1b-2 refused " + str(refusal[2]) + ": " + view.status.text)
		view.clear_draft()
	poly1b2_conditions(view, 135, 90)
	poly1b2_pick(view.choices["cure"], cured_listed, "the cured mix")
	poly1b2_press(view, "RubberCure")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("rubber_panel.refusal.already_cured"), "POLY1b-2 refused already cured: " + view.status.text)
	view.clear_draft()
	view.acid_grams.value = 5.0
	poly1b2_press(view, "RubberCoagulate")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("rubber_panel.refusal.acid_dose"), "POLY1b-2 refused too much acid: " + view.status.text)
	view.clear_draft()
	view.acid_grams.value = 1.0
	view.mill_grams.value = 10.0
	view.sulphur_grams.value = 2.0
	poly1b2_pick(view.choices["mill"], raw, "the raw rubber")
	poly1b2_press(view, "RubberMill")
	poly1b2_pick(view.choices["cure"], tr("rubber_panel.kind.mix"), "the mix to be made")
	poly1b2_press(view, "RubberCure")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("rubber_panel.refusal.recipe_unmeasured"), "POLY1b-2 refused 20 parts: " + view.status.text)
	view.clear_draft()
	poly1b2_pick(view.choices["cure"], piece1, "the uncured piece")
	poly1b2_conditions(view, 135, 300)
	poly1b2_press(view, "RubberCure")
	check(not view.request_draft().get("ok", true), "POLY1b-2 the disputed point is refused again")
	check(view.session.export_json() == exported, "POLY1b-2 refusals leave the bench unchanged")
	await poly1b2_show(view, view.find_child("RubberOp_cure", true, false), "refusal")
	view.clear_draft()
	poly1b2_conditions(view, 135, 90)
	for code in view.REFUSALS:
		if code != "input":
			check(view.refusal_text({"error": {"kind": "rubber_lab", "code": code}}) != view.refusal_text({"error": {"kind": "rubber_lab", "code": "input"}}), "POLY1b-2 refusal text for " + code)

	# 8. Latex cannot be stretched; only more latex or a new piece takes it.
	poly1b2_pick(view.choices["pour"], tr("rubber_panel.name.latex_stock"), "the latex")
	check(view.choices["pour_to"].item_count == 1, "POLY1b-2 only a new piece while the latex stock is the only latex")
	view.pour_grams.value = 10.0
	poly1b2_press(view, "RubberPour")
	await poly1b2_work(view, "pouring latex")
	check(view.choices["pour_to"].item_count == 2 and view.choices["pour_to"].get_item_text(1).begins_with(poly1b2_numbered("rubber_panel.kind.piece", 2)), "POLY1b-2 latex can be poured back onto the poured latex")
	poly1b2_pick(view.choices["stretch"], poly1b2_listed("rubber_panel.kind.piece", 2, "rubber_panel.material.rubber_latex"), "the latex piece")
	poly1b2_press(view, "RubberStretch")
	check(not view.request_draft().get("ok", true) and view.status.text == tr("rubber_panel.refusal.not_rubber"), "POLY1b-2 latex is not stretched: " + view.status.text)
	view.clear_draft()

	# TXT1: a portion of acetic acid is listed with what is in it.
	poly1b2_pick(view.choices["pour"], tr("rubber_panel.name.acid_stock"), "the acetic acid")
	view.pour_grams.value = 5.0
	poly1b2_press(view, "RubberPour")
	await poly1b2_work(view, "pouring acetic acid")
	var acid_piece := poly1b2_listed("rubber_panel.kind.piece", 3, "rubber_panel.material.acetic_acid")
	check(met1c_text(view.container_list).contains(acid_piece), "TXT1 the portion of acetic acid is named: " + met1c_text(view.container_list))
	await poly1b2_show(view, view.find_child("RubberResults", true, false), "acetic-acid")

	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	view.source_choice.select(0)
	view.source_choice.item_selected.emit(0)
	poly1b2_press(view, "RubberObserve")
	check(not view._estimating.is_empty() and not view.draft_estimate.visible, "POLY1b-2 UI3 estimate runs off main thread")
	check(await until(func(): return view._estimating.is_empty()), "POLY1b-2 UI3 estimate arrives")
	check(view.draft_estimate.visible, "POLY1b-2 UI3 estimate is shown")
	sandbox.background_compute = false
	view.clear_draft()
	poly1b2_clean(view, "end")

	# Save and load preserves the rubber bench.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = view.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "POLY1b-2 workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_rubber().export_json() == exported, "POLY1b-2 bench identical after reload: " + str(loaded.get("error", "")))
	# A save from before POLY1b-2 has no rubber bench: it loads with a new one.
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("rubber_json"), "POLY1b-2 the save holds the rubber bench")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "POLY1b-2 a save without the bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_rubber().get_state().get("bench") == null, "POLY1b-2 it starts with a new bench")
	screen.get_parent().queue_free()
	await frames()


func note2_cell(panel: Control, what: String, assemble: bool = true) -> void:
	if assemble: (panel.find_child("AssembleDaniell", true, false) as Button).pressed.emit()
	(panel.find_child("MeasureVoltage", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "NOTE2 " + what): await elec1c_deliver(panel)


## NOTE2b/NOTE2c (docs/research/NOTE2c.md): through the screens only. On the
## electricity bench a claim is verified by a second cell built apart and
## reproduced with a third on a later day; the column says why the first cell
## read again does not count. A chemical analysis also needs a blank of the
## same run, which the screens cannot run until N2d.
func note2() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	workspace.elec = null
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenElectro"), "NOTE2 the electricity screen opens")
	await frames()
	var panel: Control = current_scene.find_child("ElecPanel", true, false)
	if panel == null: return
	(panel.find_child("ElecCalibrate", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "NOTE2 calibration"): await elec1c_deliver(panel)
	await note2_cell(panel, "the first cell")
	panel.claim.text = "note2 daniell emf"
	check(panel.create_claim().get("ok", false), "NOTE2 claim created")
	check(panel.link_evidence().get("ok", false), "NOTE2 baseline linked: " + panel.status.text)
	var measured := float(panel._bench().get("voltage", {}).get("value", 0.0))
	panel.predicted.value = snappedf(measured, 0.01)
	panel.tolerance.value = 0.02
	check(panel.predict().get("ok", false), "NOTE2 prediction registered")
	# The same cell read again is no independent sample.
	await note2_cell(panel, "the first cell again", false)
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "NOTE2 re-reading linked: " + panel.status.text)
	await note2c_stage(panel, "ElecLimits", "NOTE2 re-reading", ["SameSample"])
	await note2_cell(panel, "a second cell")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "NOTE2 validation linked: " + panel.status.text)
	await note2c_stage(panel, "ElecLimits", "NOTE2 a second cell", [])
	var validation: Array = panel._claim().get("evidence", {}).values()
	var validated: int = validation.map(func(e: Dictionary): return int(e.id)).max()
	await note2_cell(panel, "a third cell")
	panel.role.select(2)
	check(panel.link_evidence().get("ok", false), "NOTE2 reproduction linked: " + panel.status.text)
	var claim: Dictionary = panel._claim()
	var newest: Dictionary = {}
	for linked: Dictionary in claim.get("evidence", {}).values():
		if newest.is_empty() or int(linked.id) > int(newest.id): newest = linked
	check(newest.role is Dictionary and newest.role.has("Reproduction") and int(newest.role.Reproduction.baseline) == validated, "NOTE2 the reproduction compares with the counted validation: " + JSON.stringify(newest.role))
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.id)).get("assessment", {})
	check(str(assessed.get("stage", "")) == "Reproducible", "NOTE2 reproduced through the screens: " + JSON.stringify(assessed))
	panel.role.select(0)
	panel.refresh()
	await frames()
	check(panel.study_line.text.begins_with(str(panel.View.STAGES.get("Reproducible", "?"))), "NOTE2 the column shows the stage")
	var limits: Label = panel.find_child("ElecLimits", true, false)
	check(limits != null and not limits.visible, "NOTE2 nothing holds the reproduction back")
	panel.get_parent().queue_free()
	await frames()


## UI4 (ui4-bench-header.md): the bench header is 「CHEMIFACTA／実験台」, the
## laboratory and bench choices, one 「実験の画面 ▾」 menu and 保存・読込・初期化;
## nothing overlaps, nothing is cut at 1280 px, the menu lists the screens in
## the former buttons' order and opens with the mouse or the keyboard.
func ui4() -> void:
	sandbox.research_time = true
	await navigate("lab_bench")
	var bench: Control = current_scene
	var row: Control = bench.find_child("BenchHeader", true, false)
	check(row != null, "UI4 the bench header row")
	if row == null: return
	var menu: MenuButton = BenchMenu.menu(bench)
	check(menu != null and menu.text == tr("lab_bench.build_header.experiment_screens"), "UI4 the header has the experiment menu")
	if menu == null: return
	check(row.find_child("ResearchLaboratory", true, false) != null and row.find_child("ResearchBench", true, false) != null, "UI4 the laboratory and bench choices are in the header")
	var popup := menu.get_popup()
	var expected := ["lab_bench.build_header.button", "sulfuric_panel.title", "metallurgy_panel.title", "ceramics_panel.title", "soap_panel.title", "fertilizer_panel.title", "water_panel.title", "elec_panel.title", "organic_panel.title", "hp_panel.title", "polymer_panel.title", "petroleum_lab.title", "ferm_panel.title", "ferm2_panel.title.pharma", "ferm2_panel.title.food", "chem_panel.title", "lab_bench.build_header.button_2"]
	check(popup.item_count == expected.size(), "UI4 the menu has %d screens (%d)" % [expected.size(), popup.item_count])
	for index in range(mini(popup.item_count, expected.size())):
		check(popup.get_item_text(index) == tr(expected[index]) and not popup.is_item_disabled(index), "UI4 menu item %d is %s" % [index, expected[index]])
	for name in ["OpenAmmoniaRecovery", "OpenSulfuricAcid", "OpenMetallurgy", "OpenCeramics", "OpenSoap", "OpenFertilizer", "OpenElectro", "OpenOrganic", "OpenHighPressure", "OpenPolymer", "OpenPetroleum", "OpenPharma", "OpenFood", "OpenChemistry"]:
		check(row.find_child(name, true, false) == null, "UI4 no separate header button " + name)
	for name in ["SaveExperiment", "LoadExperiment", "ResetExperiment"]:
		check(row.find_child(name, true, false) is Button, "UI4 the header keeps the button " + name)
	# Left to right: each control starts after the previous one ends, at its
	# full minimum width, inside 1280 px, below the shared bar.
	var bar := bench.get_node_or_null("SandboxBar") as Control
	var previous := -1.0
	for child in row.get_children():
		var control := child as Control
		if control == null or not control.visible: continue
		var rect := control.get_global_rect()
		check(rect.position.x >= previous + 1.0, "UI4 %s does not overlap its left neighbour (%.1f < %.1f)" % [control.name, rect.position.x, previous])
		check(rect.size.x + 0.5 >= control.get_combined_minimum_size().x and rect.position.x >= 0 and rect.end.x <= 1280, "UI4 %s is whole and on the screen" % control.name)
		check(bar == null or rect.position.y >= bar.get_global_rect().end.y, "UI4 %s is below the shared bar" % control.name)
		previous = rect.end.x
	var heading: Control = row.find_child("ScreenHeading", true, false)
	var laboratory: Label = null
	for child in row.get_children():
		if child is Label and laboratory == null: laboratory = child
	check(heading != null and laboratory != null and laboratory.text == tr("research_work.bench.laboratory") and laboratory.get_global_rect().position.x - heading.get_global_rect().end.x >= 12, "UI4 the laboratory label keeps a gap after the title")
	await ui4_capture("header")
	# Mouse: the menu opens under its button, inside the screen.
	menu.show_popup()
	await frames()
	check(popup.visible and Rect2(0, 0, 1280, 720).encloses(Rect2(popup.position, popup.size)), "UI4 the open menu is on the screen")
	await ui4_capture("menu")
	popup.hide()
	await frames()
	# Keyboard: focus the menu, Enter opens it, Down and Enter choose 「硫酸の製造」.
	menu.grab_focus()
	await ui4_key(KEY_ENTER)
	check(popup.visible, "UI4 Enter opens the focused menu")
	await ui4_key(KEY_DOWN)
	if popup.get_focused_item() < 1: await ui4_key(KEY_DOWN)
	check(popup.get_focused_item() == 1, "UI4 the arrow keys move in the menu (%d)" % popup.get_focused_item())
	await ui4_key(KEY_ENTER)
	await frames()
	var layer := bench.get_node_or_null("ToolPanelLayer")
	check(layer != null and not popup.visible, "UI4 Enter on an item opens its screen")
	check(menu.disabled, "UI4 the menu is disabled while a screen is open")
	if layer != null: layer.queue_free()
	await frames()
	check(not menu.disabled, "UI4 the menu comes back when the screen closes")


func ui4_key(key: Key) -> void:
	for pressed in [true, false]:
		var event := InputEventKey.new()
		event.keycode = key
		event.physical_keycode = key
		event.pressed = pressed
		Input.parse_input_event(event)
		await process_frame
	await process_frame


func ui4_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ui4-" + name + ".png")) == OK, "capture ui4 " + name)


func elec1c_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("elec1c-" + name + ".png")) == OK, "capture elec1c " + name)


func elec1c_clean(panel: Node, where: String) -> void:
	var text := met1c_text(panel)
	for token in ["TODO", "elec-", "elec_panel.", "metallurgy_panel.", "ceramics_panel.", "fertilizer_panel.", "RUST_", "%s", "%d", "{"]:
		check(not text.contains(token), "ELEC1c " + where + " shows no internal text " + token)


func elec1c_deliver(panel: Control) -> void:
	var job: Dictionary = PanelWork.pending("elec")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "ELEC1c the work is done today")
	else:
		check(job.get("expected_day") != null, "ELEC1c the work is pending with its day")
		var day := int(sandbox.state().day)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - day)).get("ok", false), "ELEC1c days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("elec").is_empty(), "ELEC1c the work has arrived")


func elec1c_request(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "ELEC1c " + what + " is requested " + panel.status.text)
	return response.get("ok", false)


func elec1c_choose_option(control: OptionButton, prefix: String) -> bool:
	for i in control.item_count:
		if control.get_item_text(i).begins_with(prefix):
			control.select(i)
			control.item_selected.emit(i)
			return true
	return false


func elec() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.text(bench, "OpenElectro") == tr("elec_panel.title"), "ELEC1c the bench's experiment menu lists the electro screen")
	check(BenchMenu.choose(bench, "OpenElectro"), "ELEC1c the electro screen is chosen from the menu")
	await frames()
	var panel: Control = bench.find_child("ElecPanel", true, false)
	check(panel != null, "ELEC1c the panel opens")
	if panel == null: return
	for column in ["ElecSamplesScroll", "ElecOperationsScroll", "ElecNotebookScroll"]:
		var scroll: Control = panel.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281, "ELEC1c three columns on the screen: " + column)
	check((panel.find_child("PrepareSolventLabel", true, false) as Label).text == tr("elec_panel.prepare_solvent"), "ELEC1c prepare_solvent heading shown")
	check((panel.find_child("PrepareSaltLabel", true, false) as Label).text == tr("elec_panel.prepare_salt"), "ELEC1c prepare_salt heading shown")
	check((panel.find_child("ElectrolysisBathLabel", true, false) as Label).text == tr("elec_panel.bath_liquid"), "ELEC1c bath_liquid heading shown")
	check(absf(panel.prepare_solvent_grams.value - 100.0) < 1e-6 and absf(panel.cell_anode_grams.value - 15.0) < 1e-6, "ELEC1c gram spinboxes keep exact whole grams without 0.01 snap")
	check(panel.tab_battery.button_pressed and panel.tab_battery.text == tr("elec_panel.tab.battery") and panel.tab_electrolysis.text == tr("elec_panel.tab.electrolysis"), "ELEC1c battery and electrolysis tabs")
	var expected_stocks := [
		tr("elec_panel.name.zinc_plate"), tr("elec_panel.name.copper_plate"), tr("elec_panel.name.platinum_strip"), tr("elec_panel.name.graphite_rod"),
		tr("elec_panel.name.cuso4_1m"), tr("elec_panel.name.cuso4_05m"), tr("elec_panel.name.cuso4_005m"), tr("elec_panel.name.znso4_1m"),
		tr("elec_panel.name.h2so4_1m"), tr("elec_panel.name.na2so4_05m"), tr("elec_panel.name.k2so4_05m"), tr("elec_panel.name.kcl_1m"), tr("elec_panel.name.water"),
		tr("elec_panel.name.chalcanthite"), tr("elec_panel.name.goslarite"),
	]
	for index in expected_stocks.size():
		check(index < panel.source_choice.item_count and panel.source_choice.get_item_text(index).begins_with(expected_stocks[index]), "ELEC1c standard stock order %d" % index)
	check(panel.instrument_status.text == tr("lab_bench.measurement_parts.text"), "ELEC1c voltmeter starts uncalibrated")

	# 1. Uncalibrated Daniell cell OCV (> 1.15 V) -> baseline observation & prior prediction (1.10 +/- 0.02 V).
	(panel.find_child("AssembleDaniell", true, false) as Button).pressed.emit()
	(panel.find_child("MeasureVoltage", true, false) as Button).pressed.emit()
	check(panel.draft_action(panel._draft_steps()) == "measure_voltage", "ELEC1c measure_voltage action chosen for draft")
	if elec1c_request(panel, "uncalibrated OCV"): await elec1c_deliver(panel)
	var uncal_v: Variant = panel._bench().get("voltage")
	check(uncal_v is Dictionary and not bool(uncal_v.get("calibrated", true)) and float(uncal_v.get("value", 0.0)) > 1.15, "ELEC1c uncalibrated OCV biased above 1.15 V")
	panel.claim.text = "elec1c daniell emf claim"
	check(panel.create_claim().get("ok", false), "ELEC1c claim created")
	check(panel.link_evidence().get("ok", false), "ELEC1c OCV baseline observation linked")
	panel.predicted.value = 1.10
	panel.tolerance.value = 0.02
	check(panel.predicted_label.text == (tr("elec_panel.predict_emf") % "1.10"), "ELEC1c EMF prediction label matches spec")
	check(panel.predict().get("ok", false), "ELEC1c EMF prediction registered")

	# 2. Calibrate voltmeter (job: 「電気の実験：校正する」), assemble Daniell #2, discharge across 10 ohm, validate EMF.
	(panel.find_child("ElecCalibrate", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "calibrate voltmeter"):
		await frames()
		var cal_named := false
		for item: Dictionary in sandbox.research_state().get("jobs", []):
			if PanelWork.ResearchJobs.job_name(item) == (tr("research_work.job.panel_name") % [tr("elec_panel.title"), tr("elec_panel.calibrate")]):
				cal_named = true
		check(cal_named, "ELEC1c calibration job named panel:calibrate")
		await elec1c_deliver(panel)
	check(panel.instrument_status.text == tr("lab_bench.measurement_parts.calibration"), "ELEC1c voltmeter is now calibrated")
	(panel.find_child("AssembleDaniell", true, false) as Button).pressed.emit()
	panel.discharge_minutes.value = 0.3
	panel.discharge_resistance.value = 10.0
	(panel.find_child("DischargeBattery", true, false) as Button).pressed.emit()
	(panel.find_child("MeasureVoltage", true, false) as Button).pressed.emit()
	(panel.find_child("WeighBattery", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveBattery", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "calibrated Daniell discharge and EMF"): await elec1c_deliver(panel)
	var cal_v: Variant = panel._bench().get("voltage")
	check(cal_v is Dictionary and bool(cal_v.get("calibrated", false)) and absf(float(cal_v.get("value", 0.0)) - 1.10) < 0.02, "ELEC1c calibrated EMF near 1.10 V")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "ELEC1c EMF validation linked")
	await note2c_stage(panel, "ElecLimits", "ELEC1c EMF", [])
	panel.role.select(0)
	panel.refresh()
	await frames()
	var bat_head := panel.find_child("ElecBatchHeading_0", true, false) as Label
	check(bat_head != null and bat_head.text.begins_with(tr("research_work.job.panel_name") % [tr("elec_panel.title"), tr("elec_panel.discharge")]), "ELEC1c newest batch heading shows discharge job name")
	var bat_text := met1c_text(panel.results)
	check(bat_text.contains(" V") and bat_text.contains(" A") and bat_text.contains(" C") and bat_text.contains(tr("elec_panel.note.viscosity")), "ELEC1c battery readings and viscosity warning shown")
	check(met1c_text(panel.records).contains(tr("saved_text.elec.discharge")) and met1c_text(panel.records).contains(tr("saved_text.elec.emf")), "ELEC1c records show discharge and EMF methods")
	elec1c_clean(panel, "battery")
	await panel._scroll_to_results()
	await elec1c_capture("battery")

	# 3. Prepare solution & assemble 3rd Daniell cell cleanly before electrolysis.
	(panel.find_child("PrepareSolution", true, false) as Button).pressed.emit()
	(panel.find_child("AssembleDaniell", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "prepare solution and 3rd Daniell cell"): await elec1c_deliver(panel)
	check(elec1c_choose_option(panel.source_choice, tr("elec_panel.name.prepared_copper_sulfate")), "ELEC1c prepared copper sulfate listed")

	# 4. Copper coulometer: calibrate ammeter, assemble & pre-weigh both Cu electrodes, then 0.25 A x 1.0 min -> Faraday Δm ≈ ± Q*63.546/(2F).
	panel.tab_electrolysis.pressed.emit()
	await frames()
	check(panel.tab_electrolysis.button_pressed, "ELEC1c switched to electrolysis tab")
	check(elec1c_choose_option(panel.instrument_choice, tr("elec_panel.instrument.ammeter")), "ELEC1c select ammeter")
	check(elec1c_choose_option(panel.cell_anode, tr("elec_panel.name.copper_plate")), "ELEC1c choose Cu anode")
	check(elec1c_choose_option(panel.cell_cathode, tr("elec_panel.name.copper_plate")), "ELEC1c choose Cu cathode")
	check(elec1c_choose_option(panel.cell_bath, tr("elec_panel.name.cuso4_1m")), "ELEC1c choose CuSO4 1M bath")
	panel.cell_anode_grams.value = 20.0
	panel.cell_cathode_grams.value = 20.0
	panel.cell_bath_grams.value = 200.0
	check(absf(panel.cell_anode_grams.value - 20.0) < 1e-6 and absf(panel.cell_cathode_grams.value - 20.0) < 1e-6 and absf(panel.cell_bath_grams.value - 200.0) < 1e-6, "ELEC1c copper setup keeps exact 20.0 g and 200.0 g")
	(panel.find_child("ElecCalibrate", true, false) as Button).pressed.emit()
	(panel.find_child("AssembleElectrolysis", true, false) as Button).pressed.emit()
	(panel.find_child("WeighElectrolysis", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "copper coulometer calibrate and pre-weigh"): await elec1c_deliver(panel)
	var pre_cat_g := 0.0
	var pre_an_g := 0.0
	for item: Dictionary in panel._bench().get("batches", [])[0].get("weighed", []):
		if str(item.get("side", "")) == "cathode": pre_cat_g = float(item.reading.value) * 1000.0
		elif str(item.get("side", "")) == "anode": pre_an_g = float(item.reading.value) * 1000.0
	check(absf(pre_cat_g - 20.0) < 0.001 and absf(pre_an_g - 20.0) < 0.001, "ELEC1c pre-electrolysis weights are exact 20.000 g (%s, %s)" % [pre_cat_g, pre_an_g])

	panel.supply_current.value = 0.25
	panel.supply_minutes.value = 1.0
	check(absf(panel.supply_current.value - 0.25) < 1e-6 and absf(panel.supply_minutes.value - 1.0) < 1e-6, "ELEC1c supply current and minutes keep exact values")
	(panel.find_child("ElectrolyzeSupply", true, false) as Button).pressed.emit()
	(panel.find_child("WeighElectrolysis", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveElectrolysis", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "copper coulometer"): await elec1c_deliver(panel)
	var cat_lbl := panel.find_child("ElecWeigh_cathode", true, false) as Label
	var an_lbl := panel.find_child("ElecWeigh_anode", true, false) as Label
	check(cat_lbl != null and an_lbl != null and cat_lbl.text.begins_with(tr("elec_panel.obs.cathode")) and an_lbl.text.begins_with(tr("elec_panel.obs.anode")), "ELEC1c both electrodes weighed")
	var cu_batch: Dictionary = panel._bench().get("batches", [])[0]
	var charge_c := float(cu_batch.electrolysis.charge_c)
	var post_cat_g := 0.0
	var post_an_g := 0.0
	for item: Dictionary in cu_batch.get("weighed", []):
		if str(item.get("side", "")) == "cathode": post_cat_g = float(item.reading.value) * 1000.0
		elif str(item.get("side", "")) == "anode": post_an_g = float(item.reading.value) * 1000.0
	var dm_cat_mg := (post_cat_g - pre_cat_g) * 1000.0
	var dm_an_mg := (post_an_g - pre_an_g) * 1000.0
	var faraday_mg := charge_c * 63.546 / (2.0 * 96485.33212) * 1000.0
	check(absf(charge_c - 15.0) < 0.2 and dm_cat_mg > 4.0 and dm_an_mg < -4.0 and absf(dm_cat_mg - faraday_mg) < 0.25 and absf(-dm_an_mg - faraday_mg) < 0.25, "ELEC1c Faraday delta matches Q (%s mg vs +%s / %s mg)" % [faraday_mg, dm_cat_mg, dm_an_mg])
	var batch0 := panel.find_child("ElecBatch_0", true, false) as Control
	var batch1 := panel.find_child("ElecBatch_1", true, false) as Control
	check(batch0 != null and batch1 != null and met1c_text(batch0).contains(tr("elec_panel.obs.fresh_copper_deposit")), "ELEC1c fresh copper deposit observed in copper batch")
	check(met1c_text(panel.records).contains(tr("saved_text.elec.electrolysis").format({"source": tr("elec_panel.source.supply")})), "ELEC1c power supply electrolysis recorded")
	elec1c_clean(panel, "copper coulometer")
	await panel._scroll_to_results()
	await elec1c_capture("copper")

	# 5. Disassemble copper cell, then 3 Daniell cells in series electrolyzing 1 mol/kg H2SO4 -> 2:1 gas volume.
	(panel.find_child("DisassembleElectrolysis", true, false) as Button).pressed.emit()
	check(elec1c_choose_option(panel.cell_anode, tr("elec_panel.name.platinum_strip")), "ELEC1c choose Pt anode")
	check(elec1c_choose_option(panel.cell_cathode, tr("elec_panel.name.platinum_strip")), "ELEC1c choose Pt cathode")
	check(elec1c_choose_option(panel.cell_bath, tr("elec_panel.name.h2so4_1m")), "ELEC1c choose H2SO4 1M bath")
	panel.cell_anode_grams.value = 15.0
	panel.cell_cathode_grams.value = 15.0
	panel.cell_bath_grams.value = 200.0
	(panel.find_child("AssembleElectrolysis", true, false) as Button).pressed.emit()
	panel.battery_count.value = 3
	panel.battery_wiring.select(0)
	panel.electrolysis_battery_minutes.value = 2.0
	(panel.find_child("ElectrolyzeBattery", true, false) as Button).pressed.emit()
	(panel.find_child("ObserveElectrolysis", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "battery water electrolysis"): await elec1c_deliver(panel)
	var water_batch := panel.find_child("ElecBatch_0", true, false) as Control
	check(water_batch != null and panel.find_child("ElecBatch_2", true, false) != null and panel.find_child("ElecBatch_3", true, false) == null, "ELEC1c results show at most 3 work groups newest first")
	var water_text := met1c_text(water_batch)
	check(not water_text.contains(tr("elec_panel.reading.balance").split(" ")[0]), "ELEC1c water electrolysis group has no leftover copper balance weights")
	check(met1c_text(panel.results).contains(tr("elec_panel.note.power_supply")) == false and met1c_text(panel.electrolysis_center).contains(tr("elec_panel.note.power_supply")), "ELEC1c power supply MutedLabel sits under supply op")
	check(water_text.contains(tr("elec_panel.obs.cathode_gas")) and water_text.contains(tr("elec_panel.note.viscosity")), "ELEC1c water electrolysis bubbling & battery viscosity note")
	elec1c_clean(panel, "water electrolysis")
	await panel._scroll_to_results()
	await elec1c_capture("water")

	(panel.find_child("MeasureGas", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "measure gas volumes"): await elec1c_deliver(panel)
	var gases: Array = panel._bench().get("gas", [])
	var cat_ml := 0.0
	var an_ml := 0.0
	var cat_err := 0.0
	var an_err := 0.0
	for g: Dictionary in gases:
		if str(g.get("tag", "")) == "cathode_gas":
			cat_ml = float(g.volume.value) * 1e6
			cat_err = float(g.volume.maximum_error) * 1e6
		elif str(g.get("tag", "")) == "anode_gas":
			an_ml = float(g.volume.value) * 1e6
			an_err = float(g.volume.maximum_error) * 1e6
	check(cat_ml > 0.7 and an_ml > 0.3 and absf(cat_ml - 2.0 * an_ml) <= cat_err + 2.0 * an_err + 0.05, "ELEC1c gas volume ratio ~2:1 (%s vs %s)" % [cat_ml, an_ml])
	var gas_batch := panel.find_child("ElecBatch_0", true, false) as Control
	var gas_text := met1c_text(gas_batch)
	check(gas_text.contains(" mL（") and gas_text.contains("kPa"), "ELEC1c gas burette reading shown")
	check(not gas_text.contains(tr("elec_panel.note.viscosity")) and not gas_text.contains(tr("elec_panel.reading.balance").split(" ")[0]), "ELEC1c gas group has no CuSO4 viscosity note or balance lines")
	check(panel.find_child("ElecBatch_2", true, false) != null and panel.find_child("ElecBatch_3", true, false) == null, "ELEC1c gas screen caps results to 3 newest work groups")
	elec1c_clean(panel, "gas volume")
	await panel._scroll_to_results()
	await elec1c_capture("gas")

	# 6. Chloride refusal leaves bench unchanged + all 12 refusal codes + disassemble battery + UI3 + save/load.
	var exported: String = panel.session.export_json()
	check(elec1c_choose_option(panel.cell_anode, tr("elec_panel.name.graphite_rod")), "ELEC1c choose graphite anode for KCl")
	check(elec1c_choose_option(panel.cell_cathode, tr("elec_panel.name.graphite_rod")), "ELEC1c choose graphite cathode for KCl")
	check(elec1c_choose_option(panel.cell_bath, tr("elec_panel.name.kcl_1m")), "ELEC1c choose KCl 1M bath")
	(panel.find_child("AssembleElectrolysis", true, false) as Button).pressed.emit()
	check(not panel.request_draft().get("ok", true) and panel.status.text == tr("elec_panel.refusal.unsupported_chloride"), "ELEC1c chloride refusal: " + panel.status.text)
	check(panel.session.export_json() == exported, "ELEC1c refusal leaves bench unchanged")
	await elec1c_capture("refusal")
	panel.clear_draft()
	for code in panel.REFUSALS:
		check(panel.refusal_text({"error": {"kind": "electro", "code": code}}) != panel.refusal_text({"error": {"kind": "electro", "code": "input"}}), "ELEC1c refusal text for " + code)

	panel.tab_battery.pressed.emit()
	await frames()
	(panel.find_child("DisassembleBattery", true, false) as Button).pressed.emit()
	if elec1c_request(panel, "disassemble battery"): await elec1c_deliver(panel)
	check(elec1c_choose_option(panel.source_choice, tr("elec_panel.name.used_zinc_plate")), "ELEC1c used zinc plate listed")
	check(elec1c_choose_option(panel.source_choice, tr("elec_panel.name.used_liquid")), "ELEC1c used liquid listed")

	# UI3 off-main-thread estimate.
	sandbox.background_compute = true
	(panel.find_child("ObserveBattery", true, false) as Button).pressed.emit()
	check(not panel._estimating.is_empty() and not panel.draft_estimate.visible, "ELEC1c UI3 estimate runs off main thread")
	check(await until(func(): return panel._estimating.is_empty()), "ELEC1c UI3 estimate arrives")
	check(panel.draft_estimate.visible, "ELEC1c UI3 estimate is shown")
	sandbox.background_compute = false
	panel.clear_draft()

	# Save and load preserves ElecSession.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	exported = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "ELEC1c workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_elec().export_json() == exported, "ELEC1c bench identical after reload")
	panel.get_parent().queue_free()
	await frames()
