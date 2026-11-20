extends SceneTree
## OPS1 (docs/design/factory-operation.md): choosing the water intake in the
## location comparison, why a factory is not running, 「休止」/「再開」 and the
## upkeep in the ledger. Real game transactions drive the checks and, with a
## screenshot directory argument, the 1280×720 captures.
const Fixture = preload("res://tests/m14_fixture.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## Loaded in run(): these scripts name autoloads, which do not exist yet
## when a --script test compiles its preloads.
var Inventory: GDScript
var Study: GDScript
var checks := 0
var failures := 0
var output := ""
var sandbox: Node
var region: Node

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: OPS1 " + message)
	return value

func frames() -> void:
	for index in range(6): await process_frame

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await frames()

func capture(suffix: String) -> void:
	if output.is_empty(): return
	await frames()
	await RenderingServer.frame_post_draw
	var path := output.path_join("ops1-" + suffix + ".png")
	check(root.get_texture().get_image().save_png(path) == OK, "capture " + suffix)
	print("Screenshot: " + path)

func reveal(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	for attempt in range(3):
		await frames()
		if scroll != null: scroll.ensure_control_visible(control)
	await frames()

## Scrolls the region screen's panel to the factory's row and reason lines.
func reveal_factory(inventory: Control, id: int) -> void:
	var lines := inventory.find_child("FactoryReasons_%d" % id, true, false) as Control
	if lines != null: await reveal(lines)
	await reveal(inventory.find_child("RegionalFactory_%d" % id, true, false) as Control)

func t(key: String) -> String:
	return str(TranslationServer.translate(key))

func factory() -> Dictionary:
	var factories: Array = sandbox.regional_state().get("factories", [])
	return factories[0] if not factories.is_empty() else {}

## The reason lines shown under the factory's status in the region screen.
func shown_reasons(inventory: Control, id: int) -> PackedStringArray:
	var lines := PackedStringArray()
	var box := inventory.find_child("FactoryReasons_%d" % id, true, false)
	if box == null: return lines
	for label: Node in box.get_children():
		lines.append((label as Label).text)
	return lines

func status_text(inventory: Control, id: int) -> String:
	var button := inventory.find_child("RegionalFactory_%d" % id, true, false) as Button
	return button.text if button != null else ""

func ledger_lines(category: String, day: int) -> Array:
	var lines := []
	for entry: Dictionary in sandbox.state().get("ledger", []):
		if str(entry.get("category", "")) == category and int(entry.get("day", 0)) == day: lines.append(entry)
	return lines

## Spend silver on real equipment (as the M14 arrears fixture) until less
## than `keep` silver is left. No ledger or balance is fabricated.
func spend_down_to(keep: int) -> bool:
	var funds := int(sandbox.state().funds) - keep
	if funds <= 0: return true
	var low := 0.001
	var high := 100.0
	for attempt in range(48):
		var middle := (low + high) / 2.0
		var quote: Dictionary = sandbox.session.call("quote_equipment_change", "[]", JSON.stringify([[middle, middle]]))
		if not quote.get("ok", false): return false
		if int(quote.amount) <= funds: low = middle
		else: high = middle
	return sandbox.session.call("charge_equipment_change", "[]", JSON.stringify([[low, low]])).get("ok", false)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		output = args[0]
		if not check(DisplayServer.get_name() != "headless", "capture needs a display"): quit(1); return
	root.size = Vector2i(1280, 720)
	root.gui_embed_subwindows = true
	if not output.is_empty(): Input.warp_mouse(Vector2(1270, 710))
	sandbox = root.get_node("SandboxWorkspace")
	Inventory = load("res://scripts/regional_inventory.gd")
	Study = load("res://scripts/location_study.gd")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().ok, "new sandbox"): quit(1); return
	# RT1b-1: no researchers, so the only wage line of a day is the crew's.
	for researcher in range(2):
		check(sandbox.session.research_command("dismiss", 1, 0, 0).get("ok", false), "central researchers dismissed")
	var salt := Fixture.finish_salt_order(sandbox)
	if not check(salt.get("ok", false), "real salt order"): quit(1); return
	if not check(sandbox.borrow_loan("long").ok, "real factory loan"): quit(1); return
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "comparison on the actual region"): quit(1); return
	if not check(Fixture.survey_sources(sandbox, region, study).ok, "real supply assays"): quit(1); return
	var id := Fixture.shore_candidate(study)
	print("OPS1: sources surveyed")
	await ui3(id)

	# 1. The intake in the location comparison and the construction dialog.
	await screen("location_study")
	current_scene.route.select(2)
	current_scene.refresh()
	current_scene.select_candidate(id)
	var title := current_scene.find_child("LocationIntakeTitle", true, false) as Label
	var picker := current_scene.find_child("LocationIntake", true, false) as OptionButton
	check(title != null and title.visible and title.text == t("factory_operation.intake.heading"), "intake heading in the site details")
	if not check(picker != null and picker.visible and picker.item_count >= 2, "intake choices of the site"): quit(1); return
	var site_quote: Dictionary = current_scene._intake_quote
	var intakes: Array = site_quote.get("intakes", [])
	check(intakes.size() == picker.item_count and intakes.size() <= 5, "at most five choices")
	check(picker.selected == int(site_quote.intake_index), "default intake selected")
	for index in range(intakes.size()):
		var intake: Dictionary = intakes[index]
		check(picker.get_item_text(index) == Study.intake_text(intake), "choice wording " + str(index))
		check(str(intake.kind) == "river" and picker.get_item_text(index).begins_with(t("factory_operation.intake.river") + " "), "only fresh rivers are choices")
		if index > 0: check(float(intake.distance_km) >= float(intakes[index - 1].distance_km), "nearest first")
		check(float(intake.flow_m3_per_day) * 1000.0 >= float(site_quote.water_m3_per_day) * 1000.0 - 0.5, "flow covers the withdrawal")
	var default_index := int(site_quote.intake_index)
	var chosen := 1 if default_index == 0 else 0
	var chosen_node := int(intakes[chosen].node)
	picker.select(chosen)
	picker.item_selected.emit(chosen)
	check(current_scene.intake_node == chosen_node, "site intake choice kept")
	var note := current_scene.find_child("LocationIntakeNote", true, false) as Label
	check(note.text == Study.intake_warning(site_quote, chosen) and note.visible == not note.text.is_empty(), "flow note of the choice")
	# The flow note wording (no site of this region is that short of water).
	var short := site_quote.duplicate(true)
	short.intakes[0].flow_ratio = 1.5
	check(Study.intake_warning(short, 0) == t("factory_operation.intake.low_flow") % "1.5", "low flow warning wording")
	short.intakes[0].flow_ratio = 2.0
	check(Study.intake_warning(short, 0) == "", "no warning at twice the withdrawal")
	var lake := {"kind": "lake", "x_m": 1000, "z_m": 2000, "flow_m3_per_day": 3660.4}
	check(Study.intake_text(lake) == t("factory_operation.intake.option") % [t("factory_operation.intake.lake"), 1.0, 2.0, Bar.grouped("3660.4")], "lake choice wording")
	var funds := int(sandbox.state().funds)
	var quote: Dictionary = current_scene.request_construction()
	if not check(quote.get("ok", false), "construction quote with the chosen intake"): quit(1); return
	var dialog := current_scene.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	var intake_picker := dialog.find_child("FactoryIntake", true, false) as OptionButton
	check(intake_picker != null and intake_picker.item_count == intakes.size() and int(intake_picker.get_item_metadata(intake_picker.selected)) == chosen_node, "dialog keeps the chosen intake")
	check(int(current_scene.construction_quote.intakes[int(current_scene.construction_quote.intake_index)].node) == chosen_node, "quote of the chosen intake")
	var coordinates := t("location_study.construction_text.coordinates") % [float(intakes[chosen].x_m) / 1000.0, float(intakes[chosen].z_m) / 1000.0]
	check(dialog.dialog_text.contains(coordinates), "water source line names the chosen intake")
	check(int(sandbox.state().funds) == funds, "quotes are read-only")
	await capture("intake")
	dialog.confirmed.emit()
	await frames()
	var built := factory()
	if not check(not built.is_empty() and int(built.intake.node) == chosen_node, "factory built with the chosen intake"): quit(1); return
	var factory_id := int(built.id)
	print("OPS1: factory built at intake ", chosen_node)

	# 2. Why the factory is not running: the first day waits for its lots.
	# Every lot near this site arrives within the day, so the day report has
	# no line left (a lot delivered by the end of the day is not a reason);
	# multi-day lots are checked from saved codes in 6 and by the Rust tests.
	await screen("region_map")
	var inventory: Control = current_scene.inventory
	var waited := false
	for day in range(3):
		if not check(sandbox.advance_days(1).ok, "real day"): quit(1); return
		var state := factory()
		inventory.refresh()
		var expected := PackedStringArray()
		for line: Array in Inventory.reason_lines(state): expected.append(str(line[0]))
		check(shown_reasons(inventory, factory_id) == expected, "reason lines follow the day's codes")
		for reason: Dictionary in state.get("reasons", []):
			if str(reason.kind) == "in_transit":
				var sentence := t("factory_operation.reason.in_transit_day") % [str(reason.material), int(reason.arrival_day)] if reason.get("arrival_day") != null else t("factory_operation.reason.in_transit") % str(reason.material)
				check(sentence in shown_reasons(inventory, factory_id), "in-transit line under the status")
		if str(state.status) == "waiting":
			waited = true
			check(status_text(inventory, factory_id).ends_with(t("regional_inventory.refresh.waiting")), "waiting status")
		if str(state.status) == "running": break
	check(waited, "the first day waits for its lots")
	check(str(factory().status) == "running", "running once the lots arrived")
	var upkeep := int(factory().upkeep_per_day)
	check(upkeep > 0 and ledger_lines("upkeep", int(sandbox.state().day)).size() == 1, "one upkeep line a day")

	# 3. 「休止」: the crew is disbanded; upkeep goes on, wages stop.
	inventory.refresh()
	var pause := inventory.find_child("FactoryPause_%d" % factory_id, true, false) as Button
	if not check(pause != null and pause.text == t("factory_operation.button.pause"), "pause button on the factory row"): quit(1); return
	pause.pressed.emit()
	var confirm := inventory.find_child("FactoryPauseConfirmation", true, false) as ConfirmationDialog
	var name := t("factory_operation.factory_name") % [t("regional_inventory.method_name.text"), region.region_name(1)]
	check(confirm != null and confirm.dialog_text == t("factory_operation.confirm.pause") % name, "pause confirmation wording")
	confirm.confirmed.emit()
	await frames()
	inventory = current_scene.inventory
	check(str(factory().status) == "paused" and status_text(inventory, factory_id).ends_with(t("factory_operation.status.paused")), "paused status")
	check(t("factory_operation.reason.paused") % 3 in shown_reasons(inventory, factory_id), "paused reason line")
	await reveal_factory(inventory, factory_id)
	await capture("paused")
	for day in range(2):
		check(sandbox.advance_days(1).ok, "paused day")
		var today := int(sandbox.state().day)
		check(ledger_lines("labor", today).is_empty() and ledger_lines("upkeep", today).size() == 1, "no wages, upkeep while paused")

	# 4. 「再開」: three days of reassembly with wages, then production.
	inventory = current_scene.inventory
	var resume := inventory.find_child("FactoryResume_%d" % factory_id, true, false) as Button
	if not check(resume != null and resume.text == t("factory_operation.button.resume"), "resume button"): quit(1); return
	resume.pressed.emit()
	confirm = inventory.find_child("FactoryResumeConfirmation", true, false) as ConfirmationDialog
	check(confirm != null and confirm.dialog_text == t("factory_operation.confirm.resume") % [name, 3], "resume confirmation wording")
	var resumed_on := int(sandbox.state().day)
	confirm.confirmed.emit()
	await frames()
	inventory = current_scene.inventory
	check(str(factory().status) == "reassembling" and int(factory().crew_ready_day) == resumed_on + 3, "crew reassembled for three days")
	check(t("factory_operation.reason.reassembling") % (resumed_on + 3) in shown_reasons(inventory, factory_id), "reassembly line")
	var produced := int(Fixture.warehouse_mass(sandbox) * 1000.0)
	for day in range(3):
		check(sandbox.advance_days(1).ok, "reassembly day")
		check(ledger_lines("labor", int(sandbox.state().day)).size() == 1, "wages while the crew reassembles")
		check(int(Fixture.warehouse_mass(sandbox) * 1000.0) == produced, "no production while reassembling")
	check(sandbox.advance_days(1).ok and Fixture.warehouse_mass(sandbox) * 1000.0 > produced, "production on the third day after resuming")

	# 5. 資金不足: real equipment purchases leave less than a day's costs.
	if not check(spend_down_to(upkeep + 100), "spend silver on real equipment"): quit(1); return
	check(sandbox.advance_days(1).ok, "day without silver")
	inventory = current_scene.inventory
	inventory.refresh()
	check(str(factory().status) == "stopped" and status_text(inventory, factory_id).ends_with(t("factory_operation.status.stopped_funds")), "stopped for silver")
	check(t("factory_operation.reason.operating_funds") in shown_reasons(inventory, factory_id), "funds reason line")
	await reveal_factory(inventory, factory_id)
	await capture("reasons")

	# 6. 水源・輸送中: saved codes are shown with their catalog sentences
	# after a real save and restore. (The environment's refusal and multi-day
	# lots themselves are checked by the Rust tests; draining a river or
	# waiting for a far lot in a sandbox game is not practical.)
	var saved: Dictionary = sandbox.session.call("export_workspace_json", region.session)
	if not check(saved.get("ok", false) and str(saved.json).contains("\"factory_days\""), "reason codes are saved"): quit(1); return
	var text := str(saved.json)
	var at := text.find("\"reasons\":[", text.find("\"factory_days\""))
	if not check(at >= 0, "the factory's saved reasons"): quit(1); return
	var injected := "{\"kind\":\"water\",\"material\":\"Water\"},{\"kind\":\"in_transit\",\"material\":\"Brine\",\"arrival_day\":40},{\"kind\":\"in_transit\",\"material\":\"Limestone\"},"
	at += "\"reasons\":[".length()
	text = text.substr(0, at) + injected + text.substr(at)
	var world_json: String = region.session.save_json()
	var restored: RefCounted = ClassDB.instantiate("EconomySession")
	var world := WorldSession.new()
	check(world.load_json(world_json).ok, "world snapshot")
	var loaded: Dictionary = restored.restore_json(text)
	if not check(loaded.get("ok", false) and restored.call("bind_regional_world", world).get("ok", false), "restore with water and in-transit codes"): quit(1); return
	var restored_factory: Dictionary = restored.call("get_regional_state_known_in", 1).factories[0]
	var water_line := t("factory_operation.reason.water") % t("RUST_REGIONAL_MATERIAL_WATER")
	var brine_line := t("factory_operation.reason.in_transit_day") % [t("RUST_REGIONAL_MATERIAL_BRINE"), 40]
	var limestone_line := t("factory_operation.reason.in_transit") % t("RUST_REGIONAL_MATERIAL_LIMESTONE")
	check(Inventory.reason_text(restored_factory.reasons[0], restored_factory) == water_line, "water reason sentence")
	var lines: Array = Inventory.reason_lines(restored_factory)
	var texts := PackedStringArray()
	for line: Array in lines: texts.append(str(line[0]))
	check(texts == PackedStringArray([water_line, brine_line, limestone_line, t("factory_operation.reason.operating_funds")]), "water, in-transit and funds lines from saved codes")
	check(str(lines[0][1]) == "WarningLabel" and str(lines[1][1]) == "NoteLabel" and str(lines[2][1]) == "NoteLabel", "warning and note styles")

	# 7. The ledger: 「維持費（{地域名}）」.
	check(sandbox.state().get("ledger", []).any(func(e): return str(e.get("category", "")) == "upkeep"), "upkeep in the ledger")
	await screen("ledger")
	var names: Dictionary = current_scene.region_names()
	var shown := false
	for entry: Dictionary in sandbox.state().get("ledger", []):
		if str(entry.get("category", "")) == "upkeep":
			var row: PackedStringArray = current_scene.row_text(entry, names)
			check(row[1] == t("ledger.region.single") % [t("ledger.categories.upkeep"), region.region_name(1)] and row[2] == t("saved_text.ledger.upkeep") and row[3] == Bar.money(int(entry.amount), true), "upkeep row wording")
			shown = true
			break
	check(shown, "an upkeep row")
	check(current_scene.shown_texts().any(func(r): return str(r[1]).begins_with(t("ledger.categories.upkeep"))), "upkeep row on the ledger screen")
	var upkeep_rows: Array = current_scene._rows.get_children().filter(func(r: Node): return str((r.get_child(0).get_child(1) as Label).text).begins_with(t("ledger.categories.upkeep")))
	if check(not upkeep_rows.is_empty(), "upkeep row node"): await reveal(upkeep_rows[0])
	await capture("ledger")
	print("OPS1 PASS / %d checks" % checks if failures == 0 else "OPS1 FAIL %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)



## Wait (frames) until `done` holds, at most `seconds`.
func until(done: Callable, seconds: float = 120.0) -> bool:
	var deadline := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not done.call():
		if Time.get_ticks_msec() > deadline: return false
		await process_frame
	return true


func ui3_capture(name: String) -> void:
	if output.is_empty(): return
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join("ui3-" + name + ".png")) == OK, "capture ui3-" + name)


func same(a: Dictionary, b: Dictionary) -> bool:
	return JSON.stringify(a, "", true, true) == JSON.stringify(b, "", true, true)


## The screen's comparison made synchronously, as before UI3: the session
## synchronized with the region and its transport on the main thread, then
## compared.
func synchronous_comparison(study: Control) -> Dictionary:
	check(study.session.synchronize_world(region.view_session()).get("ok", false), "UI3 synchronous synchronize_world")
	check(sandbox.synchronize_comparison_transport(study.session).get("ok", false), "UI3 synchronous synchronize_transport")
	return study.session.evaluate_known(study.options(), root.get_node("NotebookWorkspace").notebook)


## UI3 (docs/design/ui3-background-compute.md): the site comparison, the
## site's construction quote and the confirmation window's quotes are
## calculated off the main thread; each is the synchronous result bit for
## bit, and only the newest conditions' result is shown. The screen is
## held (`hold_results`) while the checks look at it during a calculation.
func ui3(id: int) -> void:
	sandbox.background_compute = true
	await screen("region")
	var study: Control = load("res://scenes/location_study.tscn").instantiate()
	study.hold_results = true
	current_scene.free()
	root.add_child(study)
	current_scene = study
	check(study.computing and study.result.is_empty() and study.status.text == t("location_study.refresh.computing"), "UI3 the screen opens at once, its comparison calculated off the main thread")
	check(is_equal_approx(study.map.modulate.a, 0.5) and study.build_button.disabled, "UI3 the table at half opacity, the build button off")
	await ui3_capture("location-computing")
	# Conditions changed twice while it is calculated: only the newest shown.
	study.route.select(2)
	study.refresh()
	study.acid.select(1)
	study.refresh()
	check(study.computing and study._changed_while_computing, "UI3 the newest conditions wait for the running comparison")
	var shown: Array = []
	study.hold_results = false
	check(await until(func() -> bool:
		if shown.is_empty() or shown.back() != study.result: shown.append(study.result)
		return not study.computing), "UI3 the comparison is done")
	check(shown.size() == 2 and shown[0].is_empty(), "UI3 one result shown, none of the older conditions")
	check(same(study.result, synchronous_comparison(study)), "UI3 the table is the synchronous comparison of the newest conditions")
	check(is_equal_approx(study.map.modulate.a, 1.0) and study.status.text != t("location_study.refresh.computing"), "UI3 the table at full opacity again")
	# The site's quote (its intakes and investment line).
	study.select_candidate(id)
	check(study._intake_batch != null and study.investment.text == t("location_study.investment.computing"), "UI3 the computing line in the site's investment line")
	check(await until(func() -> bool: return study._intake_batch == null), "UI3 the site's quote is done")
	check(same(study._intake_quote, study.quote_intake(id, study.capacity_factor)), "UI3 the site's quote is the synchronous quote")
	# The confirmation window opens at once; 「建てる」 waits for its quote.
	study.hold_results = true
	var opened: Dictionary = study.request_construction()
	var dialog := study.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	check(not opened.has("ok") and dialog != null and dialog.visible, "UI3 the confirmation opens at once, before its quote")
	var line := dialog.find_child("ConstructionInitialInvestment", true, false) as Label
	check(dialog.get_ok_button().disabled and line.text == t("location_study.investment.computing"), "UI3 the computing line, the build button off")
	await ui3_capture("construction-computing")
	# Two other design factors chosen meanwhile: the last one is quoted.
	var picker := dialog.find_child("FactoryCapacity", true, false) as OptionButton
	picker.select(0)
	picker.item_selected.emit(0)
	picker.select(1)
	picker.item_selected.emit(1)
	study.hold_results = false
	check(await until(func() -> bool: return not dialog.get_ok_button().disabled), "UI3 the quotes are done")
	var factor := float(picker.get_item_metadata(picker.selected))
	var method := str(study.selected().get("route", "solvay"))
	var purification: Variant = study._default_purification() if method == "solvay" else null
	check(is_equal_approx(study.capacity_factor, factor) and same(study.construction_quote, study.quote_intake(id, factor, purification)), "UI3 the window shows the last factor's quote, the synchronous one")
	check(line.text == study.investment_text(study.construction_quote), "UI3 the investment line once quoted")
	check(picker.get_item_text(picker.item_count - 1) != t("location_study.request_construction.scale_only") % [str(study.CAPACITY_FACTORS.back())], "UI3 the design factors with their quotes")
	dialog.canceled.emit()
	await frames()
	study.capacity_factor = 1.0
	study.intake_node = -1
	# Conditions changed after a result: the previous table stays, at half
	# opacity, until the new comparison replaces it.
	study.hold_results = true
	var previous: Dictionary = study.result
	study.route.select(0)
	study.refresh()
	check(study.computing and study.result == previous and is_equal_approx(study._details_rows.modulate.a, 0.5) and is_equal_approx(study.map.modulate.a, 0.5), "UI3 the previous table kept at half opacity while it is calculated again")
	await ui3_capture("location-recompute")
	study.hold_results = false
	check(await until(func() -> bool: return not study.computing), "UI3 the new comparison is done")
	check(same(study.result, synchronous_comparison(study)), "UI3 the new table is the synchronous one")
	sandbox.background_compute = false
