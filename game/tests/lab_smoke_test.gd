extends SceneTree
const T = preload("res://tests/text_check.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
## Exercises the real Rust boundary from GDScript; exits nonzero on any failure.

var failures := 0
var checks := 0
var session: RefCounted


func _initialize() -> void:
	call_deferred("_run")


func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		printerr("FAIL: " + message)


func execute(operation: Dictionary) -> Dictionary:
	var result: Dictionary = session.execute_json(JSON.stringify(operation))
	check(result.ok, "Operation " + str(operation))
	return result


func transfer(from: String, to: String, fraction: float) -> void:
	execute({"Transfer": {"from": from, "to": to, "fraction": fraction, "selection": "Liquid"}})


func vessel(id: String) -> Dictionary:
	for item: Dictionary in session.get_player_state().vessels:
		if item.id == id:
			return item
	return {}


func safe_keys(value: Variant) -> bool:
	if value is Dictionary:
		for key: Variant in value:
			if str(key) in ["inventory", "equilibrium_ph", "elements_mol", "transition_fraction", "initial", "final_state", "truth", "composition", "before", "after"]:
				return false
			if not safe_keys(value[key]):
				return false
	elif value is Array:
		for item: Variant in value:
			if not safe_keys(item):
				return false
	return true


func _run() -> void:
	check(ClassDB.class_exists("LabSession"), "LabSession registration")
	if failures:
		quit(1)
		return
	session = ClassDB.instantiate("LabSession")
	check(not session.get_player_state().ok, "Uninitialized error Dictionary")
	check(not session.load_scenario("missing", 1).ok, "Unknown scenario rejected")
	check(session.load_scenario("free-bench-v1", 12345).ok, "Load scenario")
	var initial: Dictionary = session.get_player_state()
	check(initial.vessels.size() == 11, "Seven finite stocks, three beakers and paper")
	check(initial.instruments.size() == 4 and initial.indicators.size() == 3, "Instruments and indicators")
	check(vessel("unknown-a").label == str(TranslationServer.translate("RUST_LAB_SAMPLE_UNKNOWN_A")), "Opaque unknown A label")
	check(vessel("unknown-b").label == str(TranslationServer.translate("RUST_LAB_SAMPLE_UNKNOWN_B")), "Opaque unknown B label")
	check(safe_keys(initial), "No hidden state in initial player API")
	check(initial.log.is_empty() and session.get_player_state() == initial, "Reading state does not change history or consume RNG")
	execute({"SetBath": {"vessel": "beaker-1", "temperature_k": 298.15}})
	transfer("silver", "beaker-1", 0.04)
	transfer("salt", "beaker-1", 0.04)
	execute({"Mix": {"vessel": "beaker-1"}})
	check(vessel("beaker-1").appearance_color == "White", "White precipitate from LAB observation")
	check(T.has_all(vessel("beaker-1").appearance, "RUST_LAB_APPEARANCE_TURBID"), "Visible solid is observable")
	check(vessel("silver").volume_ml < 500.0 and vessel("salt").volume_ml < 500.0, "Finite stock depletion")
	execute({"Measure": {"vessel": "beaker-1", "instrument": "balance", "tare_kg": 0.0}})
	var result: Dictionary = execute({"Measure": {"vessel": "beaker-1", "instrument": "thermometer", "tare_kg": 0.0}})
	check(result.report.measurements.size() == 1, "Measurement returned")
	if not result.report.measurements.is_empty():
		var measurement: Dictionary = result.report.measurements[0]
		check(measurement.unit == "Kelvin" and measurement.standard_uncertainty > 0.0 and measurement.resolution > 0.0, "Units, resolution and uncertainty")
	execute({"Filter": {"from": "beaker-1", "filtrate": "beaker-2", "paper": "filter-paper"}})
	check(vessel("filter-paper").appearance_color == "White", "Filter captures precipitate")
	check(vessel("beaker-2").appearance_color != "White", "Filtrate appearance updated")

	# Deterministic titration in an explicitly controlled 25 C bath.
	execute({"SetBath": {"vessel": "beaker-3", "temperature_k": 298.15}})
	transfer("acid", "beaker-3", 0.02)
	transfer("base", "beaker-3", 0.02)
	execute({"Mix": {"vessel": "beaker-3"}})
	result = execute({"Indicate": {"vessel": "beaker-3", "indicator": "BromothymolBlue"}})
	check(result.report.indicator != null, "Indicator color available under controlled temperature")
	result = execute({"Measure": {"vessel": "beaker-3", "instrument": "ph-meter", "tare_kg": 0.0}})
	check(not result.report.measurements.is_empty(), "pH measurement available")
	if not result.report.measurements.is_empty():
		check(absf(result.report.measurements[0].value - 7.0) < 0.1, "Titration equivalence near pH7")

	# Finite mass dispensing, sensible heating and invalid current pH.
	execute({"WeighAdd": {"from": "water", "to": "beaker-1", "mass_kg": 0.05, "selection": "Liquid"}})
	execute({"SetBath": {"vessel": "beaker-1", "temperature_k": null}})
	execute({"SetHeater": {"heater": "heater-1", "vessel": "beaker-1", "power_w": 10.0, "evaporation_fraction": 0.0}})
	execute({"Advance": {"seconds": 10.0}})
	check(vessel("beaker-1").temperature_k > 298.15, "LAB drives heating and time")
	check(session.get_player_state().elapsed_s == 10.0, "Clock advances 10 s")
	result = execute({"Measure": {"vessel": "beaker-1", "instrument": "ph-meter", "tare_kg": 0.0}})
	check(result.report.measurements.is_empty(), "Heated pH has no stale current value")
	check(not result.report.notices.is_empty(), "Model warning returned")
	var before_error: Dictionary = session.get_player_state()
	result = session.execute_json(JSON.stringify({"Transfer": {"from": "water", "to": "beaker-1", "fraction": 1.0, "selection": "Liquid"}}))
	check(not result.ok and result.error.kind == "capacity", "Capacity error is a Dictionary")
	check(session.get_player_state() == before_error, "Failed operation rolls back state, time and log")
	check(not session.execute_json("malformed").ok, "Malformed command does not crash")

	var exported: Dictionary = session.export_record_json()
	check(exported.ok and safe_keys(JSON.parse_string(exported.json)), "Replay JSON contains player data only")
	var path := "user://m5-integration-test.json"
	var file := FileAccess.open(path, FileAccess.WRITE)
	check(file != null, "Open user record")
	if file == null:
		quit(1)
		return
	file.store_string(exported.json)
	file.close()
	check(FileAccess.get_file_as_string(path) == exported.json, "JSON saved exactly")
	var replayed: RefCounted = ClassDB.instantiate("LabSession")
	result = replayed.replay_record_json(FileAccess.get_file_as_string(path))
	check(result.ok, "Replay from saved file")
	check(replayed.get_player_state() == session.get_player_state(), "Replay state and observation history match")
	check(replayed.export_record_json().json == exported.json, "Exact replay record including hidden-state checksum")
	var command := JSON.stringify({"Measure": {"vessel": "beaker-3", "instrument": "ph-meter", "tare_kg": 0.0}})
	check(session.execute_json(command) == replayed.execute_json(command), "RNG continues identically after replay")
	var stable: Dictionary = replayed.get_player_state()
	check(not replayed.replay_record_json("{}").ok and replayed.get_player_state() == stable, "Invalid replay preserves active experiment")
	var tampered: Dictionary = JSON.parse_string(exported.json)
	tampered.verification = "0000000000000000"
	check(not replayed.replay_record_json(JSON.stringify(tampered)).ok and replayed.get_player_state() == stable, "Diverged replay is atomic")
	check(safe_keys(session.get_player_state()), "No hidden composition after chemistry/measurement/errors")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	await _test_ui()
	if failures == 0:
		print("M5 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func _test_ui() -> void:
	root.size = Vector2i(1280, 720)
	var scene: PackedScene = load("res://scenes/lab_bench.tscn")
	var view = scene.instantiate()
	view.save_path = "user://m5-ui-integration-test.json"
	root.add_child(view)
	for frame in range(4):
		await process_frame
	check(view.session != null, "UI connects to LAB")
	check(view.selected_id == "beaker-1", "UI starts with selected beaker")
	check(view._notice_text("ReactionHeatUnevaluated") == str(TranslationServer.translate("lab_bench.notice_text.reaction_heat_unevaluated")), "M3c heat limitation has explicit Japanese text")
	check(T.has_all(view._observation_text({"vessel": "beaker-1", "kind": {"FutureObservation": {}}}), "lab_bench.observation_text.text"), "Future LAB observations are not reported as no visible change")
	check(T.has_all(view._observation_text({"vessel": "beaker-1", "kind": {"FutureObservation": "Violet"}}), "lab_bench.observation_text.text"), "Future observation payloads need not be dictionaries")
	check(T.has_all(view._notice_text({"FutureNotice": ["opaque"]}), "lab_bench.notice_text.text_2"), "Future notices have a generic safe fallback")
	view.perform({"SetBath": {"vessel": "beaker-1", "temperature_k": 298.15}})
	view._select_option(view._source, "water")
	view._select_option(view._destination, "beaker-1")
	view._amount.value = 20
	view._transfer()
	check(absf(view._vessels["beaker-1"].volume_ml - 20.0) < 1e-6, "mL input converts to a source-relative LAB transfer")
	view._amount.value = 10
	view._transfer()
	check(absf(view._vessels["beaker-1"].volume_ml - 30.0) < 1e-6, "Repeated mL input uses remaining stock without changing requested volume")
	check(absf(view.player_state.log[1].transfer_volume_ml - 20.0) < 1e-8, "Notebook retains dispensed mL after stock changes")
	view._select_option(view._dispensing_tool, "pipette")
	view._sync_dispensing_tool()
	check(view._amount.value == 10 and not view._amount.editable, "Volumetric pipette has a fixed 10 mL mark")
	view._select_option(view._dispensing_tool, "dropper")
	view._sync_dispensing_tool()
	check(view._amount.max_value == 5 and view._amount.editable, "Dropper uses its 5 mL capacity")
	view._select_option(view._dispensing_tool, "mass")
	view._sync_dispensing_tool()
	view._amount.value = 2
	view._transfer()
	check(view.last_result.ok and view.last_result.state.log[-1].operation.has("WeighAdd"), "g input reaches LAB WeighAdd")
	check(view._amount.suffix == "g", "Mass tool changes the input unit")
	view._select_option(view._dispensing_tool, "cylinder")
	view._sync_dispensing_tool()
	check(view._amount.suffix == "mL", "Volumetric tool restores mL")
	var before_invalid: Dictionary = view.session.get_player_state()
	view._select_option(view._selection, "Solid")
	view._transfer()
	check(view.session.get_player_state() == before_invalid and view.error_label.text.contains("g"), "Solid volume dispensing is rejected without a hidden density assumption")
	view._select_option(view._selection, "Liquid")
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "balance", "tare_kg": 0.0}})
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "thermometer", "tare_kg": 0.0}})
	check(view._measurements.get_child_count() == 2, "UI renders values, units and uncertainty for two instruments")
	for reading: Label in view._measurements.get_children():
		check(reading.text.contains("±") and T.has_all(reading.text, "lab_bench.measurement_text.text") and reading.text.contains(str(TranslationServer.translate("lab_bench.measurement_parts.calibration"))), "Compact reading includes uncertainty, resolution and calibration")
		check(T.has_all(reading.tooltip_text, "lab_bench.measurement_tooltip.text"), "Measurement tooltip retains error details")
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "ph-meter", "tare_kg": 0.0}})
	view.perform({"Measure": {"vessel": "beaker-1", "instrument": "volume-meter", "tare_kg": 0.0}})
	check(view._measurements.get_child_count() == 3, "Measurement history shows latest three readings")
	var ph_text: String = view._measurement_text(view.player_state.log[-2].report.measurements[0])
	check(ph_text.contains("pH ") and ph_text.contains("±") and not ph_text.contains(T.phrase("formula_lab.build_elements.legend_tooltip_text")), "pH notation is concise")
	var first_notice_count := 0
	for row in view._log_rows.get_children():
		for line: Label in row.get_node("Details").get_children():
			if line.text.begins_with(str(TranslationServer.translate("lab_bench.render_log.text")) + str(TranslationServer.translate("lab_bench.notice_text.approximate_model"))):
				first_notice_count += 1
	check(first_notice_count == 1, "Repeated model notices have exactly one detailed first occurrence")
	check(T.has_all(view._warning_band.tooltip_text, "lab_bench.notice_text.text") and T.has_all(view._warning_band.tooltip_text, "lab_bench.notice_text.gas_reactions_not_modeled"), "Permanent warning band collects dispensing and model limitations")
	view._toggle_log_entry(0)
	check(view._log_rows.get_child(0).get_node("Details").visible, "Clicking a notebook row expands details")
	view._toggle_log_entry(0)
	check(not view._log_rows.get_child(0).get_node("Details").visible, "Clicking a notebook row collapses details")
	var state: Dictionary = view.session.get_player_state()
	check(not state.log.is_empty(), "UI action reaches Rust and log")
	check(view.save_experiment().ok, "UI save to user://")
	view.perform({"Advance": {"seconds": 1.0}})
	check(view.load_experiment().ok and view.session.get_player_state() == state, "UI load/replay restores saved state")
	view.perform({"Transfer": {"from": "water", "to": "beaker-1", "fraction": 1.0, "selection": "Liquid"}})
	check(not view.error_label.text.is_empty(), "UI displays error feedback")
	for frame in range(3):
		await process_frame
	# UI4: the experiment screens are one 「実験の画面 ▾」 menu in the header.
	var menu := BenchMenu.menu(view)
	check(menu != null and menu.text == str(TranslationServer.translate("lab_bench.build_header.experiment_screens")), "Bench header has the experiment screens menu")
	check(BenchMenu.text(view, "OpenSoap") == str(TranslationServer.translate("soap_panel.title")), "The menu lists the soap panel")
	check(view.find_child("OpenSoap", true, false) == null, "No separate soap button is left in the header")
	check(BenchMenu.text(view, "OpenElectro") == str(TranslationServer.translate("elec_panel.title")), "The menu lists the electro panel")
	check(view.find_child("OpenElectro", true, false) == null, "No separate electro button is left in the header")
	check(BenchMenu.text(view, "OpenOrganic") == str(TranslationServer.translate("organic_panel.title")) and BenchMenu.index(view, "OpenOrganic") == BenchMenu.index(view, "OpenElectro") + 1, "The menu lists the organic panel after the electro panel")
	check(menu != null and menu.focus_mode == Control.FOCUS_ALL and not menu.flat, "The menu is a framed button that takes keyboard focus")
	check(menu != null and Rect2(0, 0, 1280, 720).encloses(menu.get_global_rect()) and Rect2(0, 0, 1280, 720).encloses((view.find_child("ResetExperiment", true, false) as Control).get_global_rect()), "The menu and the reset button stay on the screen")
	_check_layout(view)
	var visible_rows := 0
	for row: Control in view._log_rows.get_children():
		if view._log_scroll.get_global_rect().encloses(row.get_child(0).get_global_rect()):
			visible_rows += 1
	check(visible_rows >= 6, "At least six collapsed operations fit in the notebook at 1280x720")
	for history_open in [false, true]:
		view._history_scroll.visible = history_open
		for tab in range(3):
			view._show_operation_tab(tab)
			for frame in range(3):
				await process_frame
			var names := ["TransferButton", "SetHeaterButton", "MeasureButton"]
			var primary: Button = view.find_child(names[tab], true, false)
			check(primary.is_visible_in_tree() and Rect2(0, 0, 1280, 720).encloses(primary.get_global_rect()), "Primary action stays visible on tab %d with history %s" % [tab, history_open])
			_check_layout(view)
	view._history_scroll.visible = false
	view._show_operation_tab(0)
	view._toggle_filter()
	for frame in range(4):
		await process_frame
	var filter_action: Button = view.find_child("FilterButton", true, false)
	var transfer_scroll: ScrollContainer = view._filtrate.get_parent().get_parent().get_parent().get_parent()
	check(filter_action.is_visible_in_tree() and transfer_scroll.get_global_rect().encloses(filter_action.get_global_rect()), "Filter toggle reveals its scrollable action")
	view._toggle_filter()
	check(not filter_action.is_visible_in_tree(), "Filter controls collapse again")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(view.save_path))
	view.queue_free()
	await process_frame


func _check_layout(node: Node) -> void:
	if node is Control and node.is_visible_in_tree():
		# Scroll children intentionally extend outside their clipped viewport.
		var clipped := false
		var parent := node.get_parent()
		while parent != null:
			if parent is ScrollContainer:
				clipped = true
			parent = parent.get_parent()
		if not clipped:
			var rect: Rect2 = node.get_global_rect()
			check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= 1281 and rect.end.y <= 721, "1280x720 bounds: " + str(node.get_path()))
	for child: Node in node.get_children():
		_check_layout(child)
