extends SceneTree
## UI1 画面の細かい直し: (1) the notebook shows no internal aliquot names,
## (2) the panels' records name their sample, (3) the comparison's explanation
## never repeats a sentence, (4) a small ± keeps its first significant digit,
## (5) the facility's key hint leaves a tool panel's 「閉じる」 alone, (6) the
## graph's axes group a works' days, (7) quantities follow the mass rule.
## With a directory argument it also saves the ui1-*.png screenshots (1280x720).
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
var Notebook: GDScript
const Bar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
var checks := 0
var failures := 0
var notes: Node
var sandbox: Node
var region: Node
var panel: Control
var capture_dir := ""

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: UI1 " + message)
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
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ui1-" + name + ".png")) == OK, "capture " + name)

func scroll_to(control: Control) -> void:
	for index in range(3): await process_frame
	var holder := control.get_parent()
	while holder != null and not holder is ScrollContainer: holder = holder.get_parent()
	if holder != null: (holder as ScrollContainer).ensure_control_visible(control)
	for index in range(3): await process_frame

func state() -> Dictionary:
	return notes.ensure_preheater().get_state()

func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n" + (node as Button).tooltip_text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is OptionButton and (node as OptionButton).selected >= 0: text += (node as OptionButton).get_item_text((node as OptionButton).selected) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func choose_sample(code: String) -> void:
	panel.sample_picker.select(0 if code == "standard" else 1)
	panel.sample_picker.item_selected.emit(panel.sample_picker.selected)

## Titrate one bottle from its pH readings only, then calculate (R3b's path).
func titrate_and_calculate(code: String) -> bool:
	panel.bottle_picker.select(0 if code == "free" else 1)
	panel.bottle_picker.item_selected.emit(panel.bottle_picker.selected)
	var added := 0.0
	var ph := 0.0
	var count := 0
	while count < 120:
		var left_mmol := pow(10.0, -ph) * (110.0 + added) if count > 0 else 40.0
		var dose := snappedf(clampf(left_mmol * 0.5, 0.01, 10.0), 0.01)
		panel.dose.value = dose
		if not check(panel.titrate().get("ok", false), "titration dose"): return false
		added += dose
		count += 1
		ph = float(state().bottles[code].ph)
		if ph >= 3.8: break
		if count % 20 == 0: await process_frame
	return check(panel.calculate_recovery().get("ok", false), "calculate the ammonia of bottle " + code)

## A mother-liquor (or, as the control, ammonium chloride standard) bench
## record: 14 lime-free distillations, the free bottle titrated, recorded.
func bench_record(control: bool) -> bool:
	choose_sample("liquor")
	panel.blank.button_pressed = control
	panel.new_bench()
	panel.gas_wash.button_pressed = true
	for index in range(14):
		if not check(panel.distill_without_lime().get("ok", false), "lime-free distillation"): return false
		panel.gas_wash.button_pressed = false
	if not await titrate_and_calculate("free"): return false
	return check(panel.record_lab().get("ok", false), "record the bench (control %s)" % control)

## R1's standard sample: distill, titrate, calculate, record.
func standard_record() -> bool:
	var conditions: Dictionary = JSON.parse_string(notes.ensure_recovery().improved_conditions())
	panel.load_conditions(conditions)
	panel.blank.button_pressed = false
	if not check(panel.distill().get("ok", false), "R1 distillation"): return false
	var ph := 0.0
	var count := 0
	while ph < 3.8 and count < 120:
		# Keep the observed-pH search below the endpoint after the physical
		# recovery changes, as in the R1 integration test.
		panel.dose.value = 5.0 if ph < 2.4 else (1.0 if ph < 3.0 else 0.05)
		if not check(panel.titrate().get("ok", false), "R1 titration"): return false
		ph = float(notes.ensure_recovery().get_state().ph)
		count += 1
		if count % 10 == 0: await process_frame
	panel.endpoint.value = float(notes.ensure_recovery().get_state().used_ml)
	if not check(panel.calculate_recovery().get("ok", false), "R1 calculate"): return false
	return check(panel.record_lab().get("ok", false), "R1 record")

## The record rows' button texts and tooltips of the notebook screen.
func record_row(view: Control, id: int) -> Button:
	return view.find_child("Record_%d" % id, true, false) as Button

func detail_text(view: Control) -> String:
	return visible_text(view._detail_rows)

func sentences_unique(text: String) -> bool:
	var seen: Dictionary = {}
	for sentence in text.split("。", false):
		var trimmed := sentence.strip_edges()
		if trimmed.is_empty(): continue
		if seen.has(trimmed): return false
		seen[trimmed] = true
	return true

func run() -> void:
	Notebook = load("res://scripts/research_notebook.gd")
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false

	# 4. The decimals of a ± (the function alone).
	check(Uncertainty.decimals(0.02) == 2 and Uncertainty.decimals(0.5) == 2 and Uncertainty.decimals(12.0) == 2 and Uncertainty.decimals(0.01) == 2, "an uncertainty of 0.01 or more has two decimals")
	check(Uncertainty.decimals(0.009) == 3 and Uncertainty.decimals(0.0025) == 3, "a hundredth to a thousandth has three decimals")
	check(Uncertainty.decimals(0.0004) == 4 and Uncertainty.decimals(0.0000003) == 4, "smaller ones stop at four decimals")
	check(Uncertainty.decimals(0.0) == 2 and Uncertainty.decimals(-1.0) == 2 and Uncertainty.decimals(NAN) == 2 and Uncertainty.decimals(INF) == 2, "no value, two decimals")
	check(Uncertainty.number(0.0025) == "0.003" or Uncertainty.number(0.0025) == "0.002", "0.0025 reads with its first digit: " + Uncertainty.number(0.0025))
	check(Uncertainty.number(0.0004) == "0.0004" and Uncertainty.number(0.02) == "0.02" and Uncertainty.number(1.234) == "1.23", "numbers: " + Uncertainty.number(0.0004))
	check(Uncertainty.number(0.003, 3) == "0.003" and Uncertainty.number(0.5, 3) == "0.500" and Uncertainty.number(0.0004, 3) == "0.0004", "a screen's own minimum is kept (at most 4)")

	# Records of every panel.
	await screen("lab_bench", "lab")
	if not await standard_record(): quit(1); return
	if not await bench_record(true): quit(1); return
	if not await bench_record(false): quit(1); return
	# UI1.1: mother liquor with a zero calculated from the untouched fixed
	# bottle must keep its starting sample's name, even after a save reload.
	panel.new_bench()
	check(panel.distill_without_lime().get("ok", false), "zero-result mother liquor distillation")
	check(notes.ensure_preheater().titrate("fixed", 99.99).get("ok", false), "titrate the untouched fixed bottle")
	check(notes.ensure_preheater().calculate("fixed", 100.0).get("ok", false), "calculate zero ammonia in the fixed bottle")
	var zero_reading: Dictionary = state().bottles.fixed.ammonia_g_per_l
	check(absf(float(zero_reading.value)) <= float(zero_reading.maximum_error), "the mother liquor's recorded calculation is zero within its error")
	check(panel.record_lab().get("ok", false), "record the zero-result mother liquor")
	await screen("facility", "pilot")
	choose_sample("liquor")
	panel.lime.value = 1.0
	panel.preheater_stages.value = 4
	check(panel.run_pilot().get("ok", false) and panel.record_pilot().get("ok", false), "the mother liquor's pilot")
	var pilot: Dictionary = state().pilot
	# 4. The pilot's result rows: the ± of the recovery shows a digit.
	var u_percent := float(pilot.recovery.standard_uncertainty) * 100.0
	var lines: PackedStringArray = panel.pilot_result.text.split("\n")
	check(lines.size() == 4 and lines[3] == tr("recovery_panel.preheater.result_recovery") % ["%.2f" % (float(pilot.recovery.value) * 100.0), Uncertainty.number(u_percent, 3)], "the pilot's recovery row keeps its ±: " + lines[3])
	check(not lines[3].contains("±0.00%"), "no ±0.00% in the pilot's rows")
	await scroll_to(panel.pilot_result)
	await capture("pilot-uncertainty")
	panel._refresh_prediction()
	var parts: PackedStringArray = tr("RUST_RECOVERY_PREDICTION_ESTIMATE").split("{:.2}")
	var estimate := parts[0] + "%.2f" % (float(pilot.recovery.value) * 100.0) + parts[1] + Uncertainty.number(u_percent) + parts[2]
	check(panel.recovery_prediction_text.text == estimate, "the recovery estimate (Rust) writes the ± like the screen's function: " + panel.recovery_prediction_text.text)
	check(Uncertainty.decimals(u_percent) == panel.recovery_prediction_text.text.split("（±")[1].trim_suffix("%）").split(".")[1].length(), "Rust and GDScript pick the same decimals")
	panel.get_parent().queue_free()
	await process_frame
	panel = load("res://scripts/sulfuric_panel.gd").open(current_scene, "pilot")
	for index in range(4): await process_frame
	check(panel.run_pilot().get("ok", false) and panel.record_pilot().get("ok", false), "the sulfuric acid pilot")
	var conversion: Dictionary = panel.session.get_state().pilot.conversion
	var row: String = panel.pilot_result.text.split("\n")[0]
	check(row == tr("sulfuric_panel.result_conversion") % ["%.1f" % (float(conversion.value) * 100.0), Uncertainty.number(float(conversion.standard_uncertainty) * 100.0, 2)], "the sulfuric pilot's rows use the same function: " + row)

	# The absorber test's record (UI1.1).
	panel.tabs.current_tab = panel.TAB_ABSORBER
	panel.test_design.load_design({"Packed": {"height_m": 2.0}})
	panel.test_blank.button_pressed = false
	check(panel.run_absorber_test().get("ok", false) and panel.record_absorber_test().get("ok", false), "the absorber test is recorded")
	# 5. The facility's hint stays clear of a tool panel.
	var facility := current_scene
	var hint: Label = facility.controls_hint
	check(hint != null and hint.name == "ControlsHint", "the facility has its hint")
	check(not hint.visible, "the hint is hidden while the sulfuric panel is open")
	await capture("facility-panel-open")
	panel.get_parent().queue_free()
	for index in range(3): await process_frame
	check(hint.visible, "the hint is back when the panel is closed")
	await capture("facility-closed")
	panel = load("res://scripts/recovery_panel.gd").open(facility, "pilot")
	for index in range(4): await process_frame
	check(not hint.visible, "hidden while the ammonia panel is open")
	var close_button: Button
	for node in panel.find_children("*", "Button", true, false):
		if (node as Button).text == tr("recovery_panel.ready.button"): close_button = node
	check(close_button != null and close_button.is_visible_in_tree(), "the panel's close button is shown")
	# One panel replacing another keeps the hint hidden.
	var sulfuric_panel: Control = load("res://scripts/sulfuric_panel.gd").open(facility, "pilot")
	for index in range(4): await process_frame
	check(not hint.visible, "a panel replacing another keeps the hint hidden")
	sulfuric_panel.get_parent().queue_free()
	for index in range(3): await process_frame
	check(hint.visible, "and it is back when the last one closes")

	# 1, 2. The notebook: no internal aliquot, the panels' samples by name.
	await open_scene("research_notebook")
	var view: Control = current_scene
	view.refresh()
	var records: Array = view.state.records
	check(records.size() == 7, "seven records of the panels (%d)" % records.size())
	var codes: Array[String] = []
	for record: Dictionary in records:
		codes.append(view.sample_code(record))
	check(codes == ["standard", "standard", "liquor", "liquor", "liquor", "sulfur", "absorber"], "the samples are read from the records: " + str(codes))
	var names := {"standard": tr("recovery_panel.preheater.sample_standard"), "liquor": tr("recovery_panel.preheater.sample_liquor"), "sulfur": tr("sulfuric_panel.source_sulfur"), "absorber": tr("sulfuric_panel.sample_absorber")}
	for index in range(records.size()):
		var meta: Dictionary = records[index].metadata
		var aliquot: String = str(meta.aliquot)
		check(Notebook.is_internal_aliquot(aliquot), "the panels' aliquot is internal: " + aliquot)
		var row_button := record_row(view, int(meta.id))
		check(row_button != null and row_button.text.contains(names[codes[index]]) and not row_button.text.contains(tr("research_notebook.sample_label.text")), "the row names the sample: " + str(names[codes[index]]))
		check(not row_button.tooltip_text.contains(aliquot) and row_button.tooltip_text.count("\n") == 1, "the tooltip is two lines without the aliquot: " + row_button.tooltip_text)
		check(row_button.tooltip_text == Notebook.method_tooltip(meta), "the tooltip is the two-line form")
		view.select_record(int(meta.id))
		var detail := detail_text(view)
		check(not detail.contains(aliquot) and not detail.contains(tr("research_notebook.render_detail.label_2").split("\n")[1].split("%s")[0]), "the detail has no aliquot line: " + aliquot + "\n" + detail)
		var method_row := tr("research_notebook.render_detail.label_3") % [names[codes[index]], SavedText.display(meta.method)]
		check(detail.contains(method_row) and method_row.count("\n") == 0, "the one-line sample and method: " + method_row)
	for token in ["r1-", "r3a-", "ch1c1-", "factory-", "TODO", "{", "%s"]:
		check(not visible_text(view).contains(token), "the notebook shows no " + token)
	check(not visible_text(view._record_rows).contains(tr("research_notebook.sample_label.text")), "no unnamed sample for the panels' records")
	# What the other records of the panels say (the operations alone).
	var standard_pilot := {"steps": [{"operation": {"RecoverAmmoniaPilot": {}}}]}
	var tower := {"steps": [{"operation": {"RunAmmoniaTestTower": {}}}]}
	var pyrite := {"steps": [{"operation": {"RunLeadChamberPilot": {"conditions": {"source": "Pyrite"}}}}]}
	var native_sulfur := {"steps": [{"operation": {"RunLeadChamberPilot": {"conditions": {"source": "Sulfur"}}}}]}
	var absorber := {"steps": [{"operation": {"TestNitrousAbsorber": {}}}]}
	check(Notebook.panel_sample_code(standard_pilot) == "standard" and Notebook.panel_sample_code(tower) == "standard", "R1 and R2 records are of the standard sample")
	check(Notebook.panel_sample_code(pyrite) == "pyrite" and Notebook.panel_sample_code(native_sulfur) == "sulfur", "the sulfuric pilot names its sulfur source")
	check(Notebook.panel_sample_code(absorber) == "absorber" and Notebook.panel_sample_code({}) == "", "the absorber test is named, an unknown record stays unnamed")
	check(Notebook.panel_sample_code({"steps": [{"operation": {"DistillWithoutLime": {}}}]}) == "bench", "a bench record is asked of the session")
	# A bench record the player named keeps its aliquot (the line is not touched).
	var player_aliquot: String = tr("notebook_bench.record_dialog.aliquot_text") % 1
	var named_meta := {"id": 99, "purpose": "p", "method": "m", "aliquot": player_aliquot}
	check(Notebook.method_line(named_meta, "s") == tr("research_notebook.render_detail.label_2") % ["s", "m", player_aliquot] and Notebook.method_tooltip(named_meta) == tr("research_notebook.render_records.entry_tooltip_text") % ["p", "m", player_aliquot], "a player's aliquot is still shown")
	for aliquot in ["r1-3", "r3a-12", "ch1c1-1", "factory-1-day-4", "limestone-factory-2-day-5", "acid-factory-1-day-2", "region-2-factory-1-day-3", "region-2-limestone-factory-1-day-3", "region-3-acid-factory-2-day-1"]:
		check(Notebook.is_internal_aliquot(aliquot), "internal: " + aliquot)
	for aliquot in [player_aliquot, "paper", "sample-a", "region-1", "my-factory"]:
		check(not Notebook.is_internal_aliquot(aliquot), "shown: " + aliquot)
	# 2. The filter by sample: the panels' names, each leaving its records.
	var filter: OptionButton = view._sample_filter
	var entries := PackedStringArray()
	for index in range(filter.item_count): entries.append(filter.get_item_text(index))
	check(entries.has(names.standard) and entries.has(names.liquor) and entries.has(names.sulfur) and entries.has(names.absorber), "the filter offers the panels' sample names: " + str(entries))
	for code in ["standard", "liquor", "sulfur", "absorber"]:
		for index in range(filter.item_count):
			if filter.get_item_text(index) == names[code]:
				filter.select(index)
				filter.item_selected.emit(index)
		var shown := 0
		for record: Dictionary in records:
			var row_button := record_row(view, int(record.metadata.id))
			if row_button != null: shown += 1
			check((row_button != null) == (view.sample_code(record) == code), "the filter by %s keeps only its records" % names[code])
	filter.select(0)
	filter.item_selected.emit(0)
	check(record_row(view, int(records[0].metadata.id)) != null and record_row(view, int(records[-1].metadata.id)) != null, "all records again")
	# The derived kind is not stored: the same records, the same text.
	check(notes.notebook.get_state().records == records, "nothing of the records changed")
	check(notes.save_workspace("user://ui1-workspace.json").get("ok", false), "save UI1.1 records")
	check(notes.load_workspace("user://ui1-workspace.json").get("ok", false), "reload UI1.1 records")
	view.refresh()
	check(view.state.records == records, "the saved records are unchanged after reload")
	for index in range(records.size()):
		check(view.sample_code(view.state.records[index]) == codes[index], "the sample name survives reload: " + codes[index])
	await scroll_to(view._record_rows)
	view.select_record(int(records[2].metadata.id))
	await capture("notebook-records")

	# 6. The works: its days are one choice on the axes.
	check(sandbox.borrow_loan("long").get("ok", false), "configured construction finance")
	var study := Fixture.comparison(region)
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "finite paid regional surveys")
	await open_scene("location_study")
	var location: Control = current_scene
	location.route.select(2)
	location.preheater_stages.value = 4
	location.refresh()
	# 3. No record of the works yet: no sentence is said twice.
	var after: Dictionary = location.result.get("after", {})
	var explanation_text: String = location.explanation.text
	check(sentences_unique(explanation_text), "the explanation says each sentence once: " + explanation_text)
	check(explanation_text.count(tr("RUST_INDUSTRY_SOLVAY_UNESTIMATED")) <= 1 and explanation_text.count(tr("RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED")) <= 1, "each unestimated sentence once")
	location.preheater_stages.value = 0
	location.refresh()
	check(sentences_unique(location.explanation.text), "also for a still without a pre-heater: " + location.explanation.text)
	location.preheater_stages.value = 4
	location.refresh()
	location.select_candidate(candidate)
	await scroll_to(location.explanation)
	await capture("location-explanation")
	location.capacity_factor = 0.1
	var quote: Dictionary = location.request_construction()
	check(quote.get("ok", false), "construction can be confirmed")
	var dialog := location.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null, "construction confirmation"): dialog.confirmed.emit()
	for frame in range(6): await process_frame
	check(sandbox.regional_state().factories.size() == 1, "a works is built")
	check(sandbox.advance_days(4).get("ok", false), "the works runs for four days")
	await open_scene("research_notebook")
	view = current_scene
	view.refresh()
	var recovery_choices: Array[int] = []
	var limestone_choices: Array[int] = []
	for index in range(view._y_axis.item_count):
		var text: String = view._y_axis.get_item_text(index)
		if text.contains(tr("research_notebook.operation_text.text_3")): recovery_choices.append(index)
		if text.contains(tr("research_notebook.operation_text.limestone_factory")): limestone_choices.append(index)
	check(recovery_choices.size() == 1 and limestone_choices.size() == 1, "one choice for the works' recovery and one for its limestone (%d, %d)" % [recovery_choices.size(), limestone_choices.size()])
	if recovery_choices.size() == 1:
		check(view._y_axis.get_item_text(recovery_choices[0]) == tr("research_notebook.operation_text.text_3"), "named as the works' recovery with a single works: " + view._y_axis.get_item_text(recovery_choices[0]))
		check(view._y_axis.get_item_text(limestone_choices[0]) == tr("research_notebook.operation_text.limestone_factory"), "and its limestone")
		# Every day of the works is a point: select its records and draw.
		var works_records: Array[int] = []
		for record: Dictionary in view.state.records:
			for step: Dictionary in record.steps:
				for reading: Dictionary in step.report.measurements:
					if Notebook.works_readout(str(reading.vessel)).get("kind", "") == "ammonia" and not works_records.has(int(record.metadata.id)): works_records.append(int(record.metadata.id))
		var history_days: int = sandbox.regional_state().get("recovery_history", []).size()
		check(works_records.size() == history_days and history_days >= 2, "every recovery day of the works is a record (%d of %d)" % [works_records.size(), history_days])
		view.selected_records = works_records.duplicate()
		view._y_axis.select(recovery_choices[0])
		view._x_axis.select(0)
		view.update_graph()
		var drawn := 0
		var first: Array[int] = [works_records[0]]
		# Exercise the displayed series, including axes derived from recorded inputs.
		var series: Dictionary = view._graph_series(first, {"vessel": view.value(view._y_axis).vessels[0], "instrument": view.value(view._y_axis).instrument})
		check(series.get("ok", false) and series.series.points.size() == 1 and int(series.series.points[0].record) == first[0], "the first day alone reads")
		var merged: Dictionary = view._graph_series(works_records, view.value(view._y_axis))
		check(merged.get("ok", false) and merged.series.points.size() == works_records.size(), "every day is a point on the graph (%d)" % merged.get("series", {}).get("points", []).size())
		var legend_rows := 0
		for child in view._legend.get_children(): legend_rows += 1
		check(legend_rows == works_records.size(), "one legend row for each day (%d)" % legend_rows)
		for index in range(view._y_axis.item_count):
			check(not view._y_axis.get_item_text(index).contains("factory-") and not view._y_axis.get_item_text(index).contains("-day-"), "no internal name in a choice")
	await scroll_to(view._y_axis)
	view._y_axis.show_popup()
	await capture("notebook-axes")
	view._y_axis.get_popup().hide()
	for frame in range(3): await process_frame
	# Several works: the works' name comes first; equal names get their number.
	check(Notebook.works_readout("factory-2-day-5") == {"region": 1, "factory": 2, "kind": "ammonia"} and Notebook.works_readout("region-3-limestone-factory-4-day-9") == {"region": 3, "factory": 4, "kind": "limestone"} and Notebook.works_readout("acid-factory-1-day-2").kind == "acid" and Notebook.works_readout("recovery-flask").is_empty() and Notebook.works_readout("factory-1-day-x").is_empty(), "the works' readout vessels are told apart")
	var named_before: String = Notebook.works_display_name({"region": 1, "factory": 1, "kind": "ammonia"})
	check(named_before.contains("（") and not named_before.contains("%"), "the works' display name: " + named_before)
	check(tr("research_notebook.works_axis.named") % [named_before, tr("research_notebook.operation_text.text_3")] == named_before + "：" + tr("research_notebook.operation_text.text_3"), "the works' name before the reading's")

	# 7. Quantities of the works and the regional screens follow the mass rule.
	await open_scene("region")
	var inventory: Control = current_scene
	inventory.refresh()
	var inventory_text := visible_text(inventory)
	for token in ["593.333", ".333 kg"]:
		check(not inventory_text.contains(token), "no three-decimal quantity: " + token)
	check(Bar.mass_text(593.333) == "593 kg" and Bar.mass_text(3.249) == "3.25 kg" and Bar.mass_text(1234.6) == "1,235 kg", "the mass rule")
	var detail_lines := inventory_text.split("\n")
	for line in detail_lines:
		var found := RegEx.create_from_string("[0-9]+\\.[0-9]{3,} kg").search(line)
		check(found == null, "no kg with three decimals on the region screen: " + line)

	print("UI1 PASS %d checks" % checks if failures == 0 else "FAIL: UI1 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)
