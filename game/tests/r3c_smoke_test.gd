extends SceneTree
## R3c 予熱部つきの構成を、記録から見積もる: the mother-liquor pilot's recovery
## (the result's fourth line), the location comparison of a still with a
## pre-heater (「？」 and its sentences without records; costs from the
## player's records; the pilot as an operating choice), and the works' actual
## limestone in the research notebook. With a directory argument it also
## saves the r3c-*.png screenshots (1280x720).
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
var checks := 0
var failures := 0
var notes: Node
var sandbox: Node
var panel: Control
var capture_dir := ""

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: R3C " + message)
	return value

func screen(scene: String, context: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	for index in range(6): await process_frame
	panel = load("res://scripts/recovery_panel.gd").open(current_scene, context)
	for index in range(4): await process_frame

func open_scene(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	for index in range(8): await process_frame

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("r3c-" + name + ".png")) == OK, "capture " + name)

## Scroll the scroll box that holds `control` until it is in view.
func scroll_to(control: Control) -> void:
	for index in range(3): await process_frame
	var holder := control.get_parent()
	while holder != null and not holder is ScrollContainer: holder = holder.get_parent()
	if holder != null: (holder as ScrollContainer).ensure_control_visible(control)
	for index in range(3): await process_frame

func state() -> Dictionary:
	return notes.ensure_preheater().get_state()

## Every text the screen shows: no internal names, codes or TODO markers.
func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is OptionButton and (node as OptionButton).selected >= 0: text += (node as OptionButton).get_item_text((node as OptionButton).selected) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean_text(where: String, node: Node) -> void:
	var text := visible_text(node)
	for token in ["TODO", "recovery-", "recovery_panel.", "location_study.", "RUST_", "pilot-", "factory-", "Preheater", "preheater", "limestone", "recovery_fraction", "missing_estimates", "mother_liquor", "{", "%s", "%d"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	# 1. The mother-liquor pilot with four pre-heater stages: four results.
	await screen("facility", "pilot")
	panel.sample_picker.select(1)
	panel.sample_picker.item_selected.emit(1)
	check(panel.preheater_box.visible, "the mother liquor's pilot shows the pre-heater")
	panel.lime.value = 1.0
	panel.preheater_stages.value = 4
	check(panel.run_pilot().get("ok", false), "pilot with four pre-heater stages")
	var pilot: Dictionary = state().pilot
	check(pilot.get("recovery") is Dictionary, "the pilot reads its recovery")
	var recovery := float(pilot.recovery.value)
	check(recovery > 0.5 and recovery < 1.0, "a recovery between 50 and 100 %% (%.4f)" % recovery)
	var line := tr("recovery_panel.preheater.result_recovery") % ["%.2f" % (recovery * 100.0), "%.3f" % (float(pilot.recovery.standard_uncertainty) * 100.0)]
	var lines: PackedStringArray = panel.pilot_result.text.split("\n")
	check(lines.size() == 4 and lines[3] == line, "the fourth result line: " + line)
	for key in ["recovery_panel.preheater.result_co2", "recovery_panel.preheater.result_carbonate", "recovery_panel.preheater.result_limestone"]:
		check(T.has_all(panel.pilot_result.text, key), "the three R3b results stay: " + key)
	clean_text("pilot", panel)
	await scroll_to(panel.pilot_result)
	await capture("pilot")
	# 2. The location comparison of that still, before any record: 「？」.
	check(sandbox.borrow_loan("long").get("ok", false), "configured construction finance")
	var region: Node = root.get_node("RegionWorkspace")
	var study := Fixture.comparison(region)
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "finite paid regional surveys")
	await open_scene("location_study")
	var view: Control = current_scene
	var Location = load("res://scripts/location_study.gd")
	view.route.select(2)
	view.preheater_stages.value = 4
	view.refresh()
	var after: Dictionary = view.result.get("after", {})
	check(after.get("unestimated", false) and after.get("missing_estimates", []) == ["recovery", "limestone"], "no record: neither the recovery nor the limestone is measured")
	check(after.get("best") == null, "no ammonia-process cost without records")
	view.select_candidate(candidate)
	var both := tr("location_study.render_stage.unestimated") + "\n" + tr("location_study.render_stage.unestimated_limestone")
	check(view.recovery_note.text == both, "the breakdown says what is not measured yet")
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "the total is 「？」")
	check(view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "the legend explains 「？」")
	check(view.explanation.text.ends_with(tr("RUST_INDUSTRY_SOLVAY_UNESTIMATED") + tr("RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED")), "the explanation gives both sentences")
	check(view.preheater_prediction.text == tr("recovery_panel.preheater.prediction_unmeasured"), "no limestone estimate yet")
	# The limestone alone missing (a works' recovery record of an older save).
	check(Location.unestimated_text({"missing_estimates": ["limestone"]}) == tr("location_study.render_stage.unestimated_limestone"), "the limestone sentence alone")
	check(Location.unestimated_text({"missing_estimates": ["recovery"]}) == tr("location_study.render_stage.unestimated"), "the recovery sentence alone (LOC1)")
	clean_text("location without records", view)
	await scroll_to(view.recovery_note)
	await capture("location-unmeasured")
	# 3. Record the pilot: it becomes an operating choice and gives the costs
	#    before any works is built.
	check(notes.ensure_preheater().record_pilot(notes.notebook).get("ok", false), "record the pilot")
	await open_scene("location_study")
	view = current_scene
	view.route.select(2)
	var label := tr("RUST_PREHEATER_CONDITIONS_PILOT").replace("{}", str(int(pilot.day)))
	check(not label.contains("{") and label.contains(str(int(pilot.day))), "the choice names the pilot's day")
	var index := -1
	for item in range(view.notebook_source.item_count):
		if view.notebook_source.get_item_text(item) == label: index = item
	if not check(index >= 0, "the mother-liquor pilot is an operating choice"): quit(1); return
	view.notebook_source.select(index)
	view.notebook_source.item_selected.emit(index)
	check(int(view.preheater_stages.value) == 4, "the choice sets its pre-heater stages")
	check(int(view.selected_conditions().get("preheater_stages", 0)) == 4 and is_equal_approx(float(view.selected_conditions().lime_stoichiometric_ratio), 1.0), "the comparison takes the pilot's conditions")
	view.refresh()
	after = view.result.get("after", {})
	check(not after.get("unestimated", true) and after.get("best") != null, "the pilot's records give the ammonia process's costs")
	check(str(after.get("prediction", {}).get("basis", "")) == "mother_liquor_pilot", "the recovery comes from the mother-liquor pilot")
	check(is_equal_approx(float(after.recovery), recovery), "the costs use the pilot's measured recovery")
	check(is_equal_approx(float(after.limestone_prediction.limestone_kg_per_t), float(pilot.limestone_kg_per_t.value)), "and its measured limestone")
	check(T.has_all(view.preheater_prediction.text, "recovery_panel.preheater.prediction_estimate"), "the limestone estimate is shown")
	view.select_candidate(candidate)
	var item: Dictionary = view.selected()
	if check(item.has("total_cost_per_t"), "the shore site has a cost"):
		var limestone := 0.0
		for flow: Dictionary in item.get("flows", []):
			if flow.material == "limestone": limestone += float(flow.kg_per_t)
		check(absf(limestone - float(pilot.limestone_kg_per_t.value)) < 1e-6, "the site carries the recorded limestone (%.1f kg/t)" % limestone)
	check(view.recovery_note.text == tr("location_study.render_stage.recovery_estimate") % str(after.recovery_estimate_text), "the breakdown names the recorded recovery")
	check(not view.limit_note.visible, "the records lie inside the pre-heater's range")
	check(not view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "no 「？」 in the legend")
	clean_text("location with the pilot's records", view)
	await scroll_to(view.recovery_note)
	await capture("location-recorded")
	# The choices of the operating conditions, opened.
	await scroll_to(view.notebook_source)
	view.notebook_source.show_popup()
	await capture("choices")
	view.notebook_source.get_popup().hide()
	for frame in range(3): await process_frame
	# 4. The works: built, run, and its actual limestone in the notebook.
	view.capacity_factor = 0.1
	var quote: Dictionary = view.request_construction()
	check(quote.get("ok", false), "construction can be confirmed")
	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null, "construction confirmation"): dialog.confirmed.emit()
	for frame in range(6): await process_frame
	var factories: Array = sandbox.regional_state().factories
	if not check(factories.size() == 1, "the works with the pre-heater is built"): quit(1); return
	check(sandbox.advance_days(4).get("ok", false), "the works runs for four days")
	var regional: Dictionary = sandbox.regional_state()
	var history: Array = regional.get("limestone_history", [])
	check(not history.is_empty() and history.size() == regional.get("recovery_history", []).size(), "a limestone readout for every recovery readout")
	if not history.is_empty():
		var last: Dictionary = history[-1]
		check(str(last.display) == tr("RUST_ECONOMY_LIMESTONE_HISTORY").replace("{:.1}", "%.1f" % float(last.limestone_kg_per_t)).replace("{}", str(int(last.start_day))), "the readout's confirmed wording")
	var records: Array = notes.notebook.get_state().records
	var limestone_records := 0
	var Notebook = load("res://scripts/research_notebook.gd")
	for record: Dictionary in records:
		for step: Dictionary in record.get("steps", []):
			if step.operation is Dictionary and step.operation.has("RecordLimestoneFactory"):
				limestone_records += 1
				check(Notebook.operation_text(step.operation) == tr("research_notebook.operation_text.limestone_factory"), "the notebook names the operation")
	check(limestone_records == history.size(), "every day's limestone is in the research notebook (%d)" % limestone_records)
	var again: Dictionary = sandbox.session.record_factory_recovery(notes.notebook)
	check(again.get("ok", false) and int(again.get("limestone_imported_count", -1)) == 0, "the import is idempotent")
	# The works' own records now stand in for the pilot's.
	await open_scene("location_study")
	view = current_scene
	view.route.select(2)
	for entry in range(view.notebook_source.item_count):
		if view.notebook_source.get_item_text(entry) == label:
			view.notebook_source.select(entry)
			view.notebook_source.item_selected.emit(entry)
	view.refresh()
	after = view.result.get("after", {})
	check(str(after.get("prediction", {}).get("basis", "")) == "recorded_feed_and_scale", "the works' recovery replaces the pilot's")
	if not history.is_empty():
		check(is_equal_approx(float(after.limestone_prediction.limestone_kg_per_t), float(history[-1].limestone_kg_per_t)), "the works' limestone replaces the pilot's")
	clean_text("location with the works' records", view)
	print("R3C PASS %d checks" % checks if failures == 0 else "FAIL: R3C %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)
