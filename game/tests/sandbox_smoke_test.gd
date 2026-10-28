extends SceneTree
const Archive = preload("res://scripts/workspace_archive.gd")
const Fixture = preload("res://tests/challenge_fixture.gd")
const SAVE := "user://s-test.json"
var checks := 0
var failures := 0
var sandbox: Node
var workspace: Node

func _initialize() -> void:
	call_deferred("run")

func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: S " + message)

func frames() -> void:
	for index in range(5): await process_frame

func navigate(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "navigate " + scene)
	await frames()
	var bar := current_scene.get_node_or_null("SandboxBar") as Control
	check(bar != null and bar.size.y == 36, scene + " shared 36px status bar")
	if bar != null:
		for button: Control in bar.navigation_buttons.values():
			check(button.get_global_rect().end.x <= 1281, scene + " navigation within viewport")

func run() -> void:
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	await navigate("title")
	current_scene.find_child("StartChallenge", true, false).pressed.emit()
	await frames()
	check(current_scene.scene_file_path == "res://scenes/region.tscn", "new game goes straight to region")
	check(sandbox.active and sandbox.state().funds == 8000 and sandbox.state().day == 1, "free start funds and first day")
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
	check(current_scene.player_state.vessels[0].label == "塩湖の鹹水 A", "sample A uses the approved brine label")
	# Exercise real bench actions, including metered reagent purchase.
	for op: Dictionary in Fixture.sandbox_operations():
		check(current_scene.perform(op).ok, "bench operation " + str(op.keys()))
	var funds_before := int(sandbox.state().funds)
	check(funds_before == 7993, "seven metered wash doses cost seven silver")
	await navigate("orders")
	current_scene.select_order("salt")
	var delivered: Dictionary = current_scene.submit_vessel("test-c")
	check(delivered.ok and delivered.report.passed, "order 1 inspection passes")
	check(sandbox.state().funds == funds_before + 1200, "passing order credits exactly 1200 silver")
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
	var sum := 0
	for row: Dictionary in sandbox.state().ledger: sum += int(row.amount)
	check(sandbox.state().funds == 8000 + sum, "ledger reconciles funds")
	sandbox.elapsed_hours = 25.0 # A frame may leave bounded catch-up work queued.
	check(workspace.save_workspace(SAVE).ok, "save all domains including queued clock time")
	var saved_file := FileAccess.get_file_as_string(SAVE)
	var saved: Dictionary = Archive.decode(saved_file).payload
	check(saved.schema == 2 and saved.has("economy_json") and saved.has("world_json"), "economic and world save bundle")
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
	saved.schema = 1
	file = FileAccess.open(SAVE, FileAccess.WRITE)
	file.store_string(JSON.stringify(saved))
	file.close()
	check(workspace.load_workspace(SAVE).ok, "schema 1 migration")
	check(sandbox.state().funds == 8000 and sandbox.state().day == 1, "migrated economy initialized explicitly")
	# An existing valid steady-state layout is a fixture; production must run
	# from the clock even on the ledger screen, then real logistics settles sales.
	var data: RefCounted = root.get_node("FacilityWorkspace").ensure_data()
	data.create_standard()
	check(sandbox.advance_days(1).ok, "daily process production offscreen")
	check(sandbox.state().warehouse_available, "daily production deposited in warehouse")
	for row: Dictionary in sandbox.state().ledger:
		check(int(row.day) == int(sandbox.state().day), "daily operating costs use the updated day")
	var quote: Dictionary = sandbox.session.market_quote()
	check(quote.ok and quote.transport_days >= 1, "market uses real transport route")
	if quote.ok:
		var balance := int(sandbox.state().funds)
		var sale: Dictionary = sandbox.session.sell_market()
		check(sale.ok and sandbox.state().funds == balance - int(quote.transport_cost), "market dispatch pays freight without teleporting sale payment")
		check(sandbox.state().ledger.any(func(entry): return entry.category in ["transport", "Transport", "輸送"] and int(entry.amount) == -int(quote.transport_cost)), "market freight recorded as an actual transport expense")
		check(not sandbox.state().warehouse_available and sandbox.state().shipments_in_transit == 1, "market parcel transfers to logistics")
		data.layout.units.clear()
		data.invalidate_results()
		check(sandbox.advance_days(int(quote.transport_days)).ok, "advance transport days")
		check(sandbox.state().funds == balance - int(quote.transport_cost) + int(quote.amount), "sale settles at arrival after actual freight expense")
		check(sandbox.state().shipments_in_transit == 0, "shipment arrives offscreen")
	var idle: RefCounted = ClassDB.instantiate("EconomySession")
	idle.start(123)
	check(idle.advance_day(null, 2).ok and idle.get_state().funds == 7994, "installed idle equipment still incurs daily labor")
	# Re-experiments use the same purchasing boundary as manual bench actions.
	var template_lab: RefCounted = ClassDB.instantiate("LabSession")
	template_lab.load_scenario("salt-lake-v1", 123)
	template_lab.execute_json(JSON.stringify({"Transfer": {"from": "water", "to": "test-a", "fraction": 0.01, "selection": "Liquid"}}))
	var template_note: RefCounted = ClassDB.instantiate("NotebookSession")
	var metadata := {"id": 1, "date": {"day": 1, "second_of_day": 0}, "purpose": "metered replay", "method": "replay", "aliquot": "replay-1", "conditions": {}, "notes": "", "sample_id": null, "template_id": null}
	check(template_note.insert_record(template_lab, metadata).ok and template_note.save_template(1, 1, "replay").ok, "record metered template")
	var balance_before := int(sandbox.state().funds)
	check(sandbox.session.run_template(template_note, 1, template_lab).ok, "funded template replay")
	check(sandbox.state().funds == balance_before - 1, "template replay pays reagent charge")
	var unchanged: String = sandbox.session.export_json().json
	check(not sandbox.session.run_template(template_note, 999, template_lab).ok and sandbox.session.export_json().json == unchanged, "invalid template preserves economy")
	# The generated request uses the existing card/detail UI and survives replay.
	check(sandbox.start_new().ok and sandbox.advance_days(14).ok, "daily clock generates a demand order")
	await navigate("orders")
	check(sandbox.state().orders.size() == 3, "one generated request after fourteen days")
	var generated: Dictionary = sandbox.state().orders[2]
	current_scene.select_order(generated.id)
	check(current_scene.state.title == generated.title and generated.request.contains("日以内"), "generated request renders through existing details")
	check(sandbox.session.accept_order(generated.id).ok, "generated request can be accepted")
	var generated_saved: String = sandbox.session.export_json().json
	var generated_restored: RefCounted = ClassDB.instantiate("EconomySession")
	check(generated_restored.restore_json(generated_saved).ok and generated_restored.get_state().orders[2].state == "accepted", "generated request and demand survive save replay")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("S SANDBOX PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)
