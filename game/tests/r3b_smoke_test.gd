extends SceneTree
## R3b 「予熱部」と「遊離・結合のアンモニア」: the mother-liquor bench (two-stage
## distillation, barium hydroxide gas wash, titrations), the pilot's pre-heater,
## the shared research notebook and the location comparison, through the real
## panels and the shared workspace. With a directory argument it also saves the
## r3b-*.png screenshots (1280x720).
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
		printerr("FAIL: R3B " + message)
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
	check(root.get_texture().get_image().save_png(capture_dir.path_join("r3b-" + name + ".png")) == OK, "capture " + name)

func reveal(scroll: ScrollContainer) -> void:
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)

## Scroll the scroll box that holds `control` until it is in view.
func scroll_to(control: Control) -> void:
	for index in range(3): await process_frame
	var holder := control.get_parent()
	while holder != null and not holder is ScrollContainer: holder = holder.get_parent()
	if holder != null: (holder as ScrollContainer).ensure_control_visible(control)
	for index in range(3): await process_frame

func top(scroll: ScrollContainer) -> void:
	for index in range(3): await process_frame
	scroll.scroll_vertical = 0
	for index in range(3): await process_frame

## 「予熱部の段数 {段数}」 / 「予熱部なし」 (the panel's own wording function).
func stages_line(count: int) -> String:
	return load("res://scripts/recovery_panel.gd").stages_line(count)

func state() -> Dictionary:
	return notes.ensure_preheater().get_state()

## Every text the panel shows: no internal names, codes or TODO markers.
func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is OptionButton and (node as OptionButton).selected >= 0: text += (node as OptionButton).get_item_text((node as OptionButton).selected) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean_text(where: String, node: Node = null) -> void:
	var text := visible_text(node if node != null else panel)
	for token in ["TODO", "recovery-", "recovery_panel.", "RUST_", "pilot-", "white_precipitate", "no_precipitate", "free", "fixed", "Preheater", "preheater", "BaCO", "recovery_fraction", "backend", "{", "%s", "%d"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func choose_sample(code: String) -> void:
	panel.sample_picker.select(0 if code == "standard" else 1)
	panel.sample_picker.item_selected.emit(panel.sample_picker.selected)

## Titrate one bottle from its pH readings only: each dose a fraction of the
## acid the pH says is left (the player's own arithmetic), then calculate.
func titrate_and_calculate(code: String) -> bool:
	panel.bottle_picker.select(0 if code == "free" else 1)
	panel.bottle_picker.item_selected.emit(panel.bottle_picker.selected)
	var added := 0.0
	var ph := 0.0
	var count := 0
	var volume_ml := 110.0
	while count < 120:
		var left_mmol := pow(10.0, -ph) * (volume_ml + added) if count > 0 else 40.0
		var dose := snappedf(clampf(left_mmol * 0.5, 0.01, 10.0), 0.01)
		panel.dose.value = dose
		if not check(panel.titrate().get("ok", false), "finite dose of the 1 mol/L sodium hydroxide and real readings"): return false
		added += dose
		count += 1
		ph = float(state().bottles[code].ph)
		if ph >= 3.8: break
		if count % 20 == 0: await process_frame
	if not check(ph >= 3.8 and ph <= 5.5, "end point of bottle %s from the observed pH (%.2f)" % [code, ph]): return false
	check(state().bottles[code].ammonia_g_per_l == null, "no amount before the player's calculation")
	check(is_equal_approx(panel.endpoint.value, float(state().bottles[code].used_ml)), "the burette reading is entered as the end point")
	if not check(panel.calculate_recovery().get("ok", false), "calculate the ammonia of bottle %s from the entered end point" % code): return false
	return check(state().bottles[code].ammonia_g_per_l is Dictionary, "the amount is a measurement with its uncertainty")

## The player's procedure: 11 lime-free distillations (the gas of the first
## through barium hydroxide), then the free bottle's titration.
func free_run(control: bool) -> bool:
	choose_sample("liquor")
	panel.blank.button_pressed = control
	panel.new_bench()
	panel.gas_wash.button_pressed = true
	for index in range(11):
		if not check(panel.distill_without_lime().get("ok", false), "lime-free distillation %d" % (index + 1)): return false
		panel.gas_wash.button_pressed = false
	return await titrate_and_calculate("free")

func stage() -> String:
	return str(notes.ensure_preheater().study_state(notes.notebook).stage)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false
	await screen("lab_bench", "lab")
	# R1's standard sample is unchanged and stays the default.
	check(panel.sample_picker.item_count == 2 and panel.sample_picker.get_item_text(0) == tr("recovery_panel.preheater.sample_standard") and panel.sample_picker.get_item_text(1) == tr("recovery_panel.preheater.sample_liquor"), "the sample picker offers the standard and the mother liquor")
	check(panel.sample_picker.selected == 0 and panel.distill_button.visible and not panel.liquor_box.visible, "the standard sample's bench is the default")
	# 1. The mother liquor bench.
	choose_sample("liquor")
	check(state().bench and not state().control, "choosing the mother liquor starts a bench")
	check(panel.liquor_box.visible and not panel.distill_button.visible, "the mother liquor shows its own operations")
	check(T.has_all(panel.liquor_reagents.text, "recovery_panel.preheater.reagents_liquor"), "the shelf names the mother liquor and the barium hydroxide solution")
	check(float(state().sample_ml) == 10.0 and state().distillations_without_lime == 0, "10 mL of mother liquor, nothing distilled yet")
	check(state().bottles.free.ammonia_g_per_l == null and state().precipitate_kg == null, "nothing is read before the player measures")
	# 1a. The first distillation without lime, the gas through barium hydroxide.
	panel.gas_wash.button_pressed = true
	check(panel.distill_without_lime().get("ok", false), "distill without lime, gas through barium hydroxide")
	check(panel.liquor_result.text.contains(tr("recovery_panel.preheater.observation.white_precipitate")), "a white precipitate is observed")
	check(panel.liquor_result.text.contains(tr("research_notebook.observation_text.pungent_gas_evolving")), "a pungent gas is observed")
	clean_text("bench")
	await scroll_to(panel.liquor_result)
	await capture("bench-first-distillation")
	panel.gas_wash.button_pressed = false
	for index in range(9):
		if not check(panel.distill_without_lime().get("ok", false), "distill without lime %d" % (index + 2)): quit(1); return
	# The gas through barium hydroxide again: the carbon dioxide is gone.
	panel.gas_wash.button_pressed = true
	check(panel.distill_without_lime().get("ok", false), "lime-free distillation with the gas wash after 10 runs")
	check(panel.liquor_result.text.contains(tr("recovery_panel.preheater.observation.no_precipitate")), "no precipitate after the carbon dioxide has gone")
	panel.gas_wash.button_pressed = false
	check(panel.weigh_precipitate().get("ok", false), "filter and weigh the barium hydroxide bottle's precipitate")
	await scroll_to(panel.liquor_result)
	await capture("bench-no-precipitate")
	check(state().precipitate_kg is Dictionary and float(state().precipitate_kg.value) > 0.0, "the precipitate has a mass")
	check(panel.liquor_result.text.contains(tr("recovery_panel.preheater.precipitate_mass").split("%s")[0]), "the mass is shown")
	# 1b. The bottle of the lime-free distillation: titrate and calculate.
	if not await titrate_and_calculate("free"): quit(1); return
	var free_value := float(state().bottles.free.ammonia_g_per_l.value)
	check(free_value > 5.0 and free_value < 15.0, "the free ammonia is read from the titration (%.2f g/L)" % free_value)
	check(T.has_all(panel.lab_result.text, "recovery_panel.preheater.free_result"), "the free ammonia is shown with its uncertainty")
	# 2. After the lime: the bound ammonia in the second bottle.
	panel.lime_amount.value = 4.0
	for index in range(6):
		if not check(panel.distill_with_lime().get("ok", false), "distill with lime %d" % (index + 1)): quit(1); return
		check(panel.lime_amount.value == 0.0, "the lime stays in the flask: no more is added")
	check(state().distillations_without_lime == 11 and state().distillations_with_lime == 6, "both distillations are counted")
	panel.gas_wash.button_pressed = false
	check(panel.liquor_result.text.contains(tr("research_notebook.observation_text.gas_evolution_stopped")), "the gas stops after enough runs")
	await scroll_to(panel.liquor_result)
	await capture("bench-two-stage")
	if not await titrate_and_calculate("fixed"): quit(1); return
	var fixed_value := float(state().bottles.fixed.ammonia_g_per_l.value)
	check(fixed_value > 90.0 and fixed_value < 110.0, "the bound ammonia is read from the second bottle (%.2f g/L)" % fixed_value)
	check(T.has_all(panel.lab_result.text, "recovery_panel.preheater.fixed_result") and T.has_all(panel.lab_result.text, "recovery_panel.preheater.free_result"), "free and bound ammonia, both with uncertainties")
	var shown: String = panel.lab_result.text + panel.liquor_result.text
	for token in ["BaCO", "NH4HCO3", "(NH4)2CO3", "NH4Cl"]:
		check(not shown.contains(token), "the screen does not name the compounds " + token)
	clean_text("titration")
	await reveal(panel.center_scroll)
	await capture("titration")
	print("R3B bench: free %.3f g/L, bound %.3f g/L" % [free_value, fixed_value])
	# R3b.1: more slaked lime than the shelf holds: the stock's own sentence
	# (with what is left), not the common one; the bench is unchanged.
	var lime_left := 0.0
	for stock: Dictionary in state().shelf:
		if str(stock.id) == "recovery-lime": lime_left = float(stock.amount)
	check(lime_left > 0.5 and lime_left < 7.4, "some lime is left on the shelf (%.2f g)" % lime_left)
	var counted_before := int(state().distillations_with_lime)
	panel.lime_amount.value = 7.4
	var short: Dictionary = panel.distill_with_lime()
	check(not short.get("ok", true) and str(short.error.kind) == "Stock" and str(short.error.stock) == "lime", "the lab's own error type tells the lime ran short")
	var lime_sentence: String = tr("recovery_panel.preheater.error_lime_short") % ("%.1f" % (floorf(lime_left * 10.0 + 0.000001) / 10.0))
	check(panel.status.text == lime_sentence and not panel.status.text.contains(tr("RUST_COMMON_ERROR_INPUT")), "the status gives the lime sentence with the amount left: " + panel.status.text)
	check(int(state().distillations_with_lime) == counted_before, "the refused distillation changes nothing")
	await scroll_to(panel.status)
	await capture("bench-lime-short")
	panel.lime_amount.value = 0.0
	panel.status.text = ""
	# The control (the standard sample on the same bench) stays at zero.
	check(panel.record_lab().get("ok", false), "record the first mother-liquor experiment in the shared notebook")
	var first_record := int(state().last_record)
	# 3. Research notebook: claim, prospective prediction, control, validation, reproduction.
	await screen("research_notebook", "notebook")
	choose_sample("liquor")
	check(panel.claim.placeholder_text == tr("recovery_panel.preheater.claim_lab"), "the claim example is the design's")
	panel.claim.text = tr("recovery_panel.preheater.claim_lab")
	check(panel.create_claim().get("ok", false), "player claim from the reading")
	check(stage() == "Candidate", "claim and baseline reading make a candidate")
	check(panel.link_evidence().get("ok", false) and stage() == "Candidate", "the gas wash is related evidence; it does not promote")
	panel.liquor_expected.value = snappedf(free_value, 0.01)
	panel.liquor_tolerance.value = 0.5
	check(panel.predict().get("ok", false), "prospective laboratory prediction (g/L)")
	check(await free_run(true), "control: the standard sample on the same bench")
	check(float(state().bottles.free.ammonia_g_per_l.value) < 3.0 * float(state().bottles.free.ammonia_g_per_l.maximum_error), "the control reads zero within its uncertainty")
	check(panel.record_lab().get("ok", false), "record the control")
	await screen("lab_bench", "lab")
	# R3b.1: the boiler's water runs out: its own sentence; other errors keep the common one.
	choose_sample("liquor")
	panel.new_bench()
	var steam_before: float = panel.steam.value
	panel.steam.value = 100.0
	var boiler: Dictionary = {}
	for index in range(6):
		boiler = panel.distill_without_lime()
		if not boiler.get("ok", false): break
	check(not boiler.get("ok", true) and str(boiler.error.kind) == "Stock" and str(boiler.error.stock) == "boiler_water", "the lab's own error type tells the boiler's water ran short")
	check(panel.status.text == tr("recovery_panel.preheater.error_boiler_short"), "the status gives the boiler sentence: " + panel.status.text)
	panel.steam.value = steam_before
	panel.status.text = ""
	panel.new_bench()
	check(panel.distill_with_lime().get("ok", false), "lime added to the fresh bench")
	var refused: Dictionary = panel.distill_without_lime()
	check(not refused.get("ok", true) and str(refused.error.kind) != "Stock" and panel.status.text == tr("RUST_COMMON_ERROR_INPUT"), "another refusal keeps the common sentence")
	panel.status.text = ""
	check(await free_run(false), "independent experiment after the prediction")
	check(panel.record_lab().get("ok", false), "record the independent experiment")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "link the validation")
	check(stage() == "Verified", "prediction, control and an independent experiment verify the claim")
	check(sandbox.advance_days(1).get("ok", false), "NOTE2c: the reproduction is on another day")
	check(await free_run(false) and panel.record_lab().get("ok", false), "repeat the same procedure")
	panel.role.select(2)
	check(panel.link_evidence().get("ok", false), "link the reproduction")
	check(stage() == "Reproducible", "same-procedure reproduction")
	# 4. Pilot: the pre-heater's stages and the limestone per tonne of product.
	await screen("facility", "pilot")
	check(not panel.preheater_box.visible and not panel.liquor_box.visible, "the pilot's standard sample has no pre-heater")
	choose_sample("liquor")
	check(panel.preheater_box.visible and not panel.liquor_box.visible, "the mother liquor's pilot shows the pre-heater")
	check(T.has_all(visible_text(panel.preheater_box), "recovery_panel.preheater.description"), "the pre-heater is described")
	check(panel.prediction_text.text == tr("recovery_panel.preheater.prediction_unmeasured"), "no pilot record: not measured yet")
	check(panel.pilot_result.text.is_empty(), "no results before a run")
	check(panel.preheater_stages.value == 0.0 and panel._label_of(panel.preheater_stages).text == tr("recovery_panel.preheater.none"), "zero stages read as no pre-heater")
	panel.lime.value = 1.0
	check(panel.run_pilot().get("ok", false), "pilot without the pre-heater")
	var plain: Dictionary = state().pilot
	check(T.has_all(panel.pilot_result.text, "recovery_panel.preheater.result_co2") and T.has_all(panel.pilot_result.text, "recovery_panel.preheater.result_carbonate") and T.has_all(panel.pilot_result.text, "recovery_panel.preheater.result_limestone"), "the pilot's three results with their uncertainties")
	check(float(plain.preheater_co2_g_per_kg_liquor.value) < 3.0 * float(plain.preheater_co2_g_per_kg_liquor.maximum_error), "no pre-heater: no carbon dioxide driven off")
	var plain_limestone := float(plain.limestone_kg_per_t.value)
	check(panel.record_pilot().get("ok", false), "record the run without a pre-heater")
	await capture("pilot-no-preheater")
	panel.preheater_stages.value = 3
	check(panel._label_of(panel.preheater_stages).text == stages_line(3), "the stages are shown")
	check(panel.prediction_text.text == tr("RUST_RECOVERY_PREDICTION_UNSUPPORTED"), "a stage count between no records is not estimated")
	check(panel.run_pilot().get("ok", false), "pilot with three pre-heater stages")
	var heated: Dictionary = state().pilot
	check(float(heated.preheater_co2_g_per_kg_liquor.value) > 3.0 * float(heated.preheater_co2_g_per_kg_liquor.maximum_error), "the pre-heater drives carbon dioxide off")
	check(float(heated.lime_stage_carbonate_g_per_l.value) < float(plain.lime_stage_carbonate_g_per_l.value), "less carbonate reaches the lime stage")
	check(float(heated.limestone_kg_per_t.value) < plain_limestone, "less limestone per tonne of product")
	check(panel.record_pilot().get("ok", false), "record the run with three stages")
	check(T.has_all(panel.prediction_text.text, "recovery_panel.preheater.prediction_estimate"), "the estimate comes from the player's own record")
	var view: Dictionary = notes.ensure_preheater().prediction_view(notes.notebook, JSON.stringify(panel.conditions()))
	check(view.status == "estimate" and is_equal_approx(float(view.limestone_kg_per_t), float(heated.limestone_kg_per_t.value)), "the estimate is the recorded reading, not the model's value")
	clean_text("pilot")
	panel.liquor_expected.value = snappedf(float(view.limestone_kg_per_t), 0.1)
	panel.liquor_tolerance.value = snappedf(float(view.maximum_error) + 3.0, 0.1)
	check(panel.predict().get("ok", false), "prospective pilot prediction (kg/t)")
	check(panel.run_pilot().get("ok", false), "pilot after the prediction")
	check(panel.record_pilot().get("evidence", false) and stage() == "IndustrialEstablished", "the predicted pilot with a pre-heater establishes the claim")
	check(panel.study_result.text == tr("RUST_NOTEBOOK_STAGE_INDUSTRIAL"), "the pilot shows industrially established")
	await reveal(panel.center_scroll)
	await capture("pilot")
	# A fresh pilot with four stages after the table's rule: more stages, less carbonate.
	panel.preheater_stages.value = 6
	check(panel.run_pilot().get("ok", false), "pilot with six stages")
	check(float(state().pilot.lime_stage_carbonate_g_per_l.value) < float(heated.lime_stage_carbonate_g_per_l.value), "more stages leave less carbonate")
	check(panel.record_pilot().get("ok", false), "record six stages")
	# 5. The research notebook screen: stage, claims, record details in words.
	await screen("research_notebook", "notebook")
	choose_sample("liquor")
	check(panel.study_result.text == tr("RUST_NOTEBOOK_STAGE_INDUSTRIAL"), "the notebook panel shows the stage")
	await reveal(panel.right_scroll)
	await capture("notebook-stage")
	panel.get_parent().queue_free()
	for index in range(3): await process_frame
	var notebook_screen: Control = current_scene
	notebook_screen.refresh()
	var shown_notebook := visible_text(notebook_screen)
	check(shown_notebook.contains(tr("recovery_panel.preheater.claim_lab")) and shown_notebook.contains(tr("RUST_NOTEBOOK_STAGE_INDUSTRIAL")), "the claim and its stage are listed")
	var records: Array = notes.notebook.get_state().records
	var pilot_record := 0
	var bench_record := first_record
	for record: Dictionary in records:
		if str(record.steps[0].operation.keys()[0]) == "RunPreheaterPilot": pilot_record = int(record.metadata.id)
	check(pilot_record > 0, "the pilot run is a notebook record")
	for record_id in [bench_record, pilot_record]:
		notebook_screen.select_record(record_id)
		for index in range(records.size() * 40): notebook_screen._expanded_steps[index] = true
		notebook_screen._render_detail()
		for index in range(3): await process_frame
		var detail := visible_text(notebook_screen)
		for token in ["recovery-", "pilot-", "WhitePrecipitate", "Distill", "RunPreheater", "CalculateAmmonia", "KilogramPer", "Unit", "TODO", "{center}", "{half}"]:
			check(not detail.contains(token), "record %d shows no internal text %s" % [record_id, token])
		if record_id == bench_record:
			for key in ["recovery_panel.preheater.distill_without_lime", "recovery_panel.preheater.distill_with_lime", "recovery_panel.preheater.observation.white_precipitate", "recovery_panel.preheater.calculate"]:
				check(detail.contains(tr(key)), "the bench record names " + key)
			check(detail.contains("g/L"), "the amount is in g/L")
			await capture("notebook-record")
		else:
			await capture("notebook-pilot-record")
			# R3b.1: the carbon dioxide is shown per kg of mother liquor (display only).
			var per_kg_unit := tr("notebook_graph.units.gram_per_kg_liquor")
			check(detail.contains("kg/t") and detail.contains("g/L") and detail.contains(per_kg_unit) and not detail.contains(tr("notebook_graph.units.kilogram_per_day")), "the pilot's readings carry their units; the carbon dioxide per kg of liquor")
			var stored: Dictionary = {}
			for record: Dictionary in records:
				if int(record.metadata.id) == record_id:
					for reading: Dictionary in record.steps[0].report.measurements:
						if str(reading.instrument) == "pilot-preheater-co2": stored = reading
			var scale: float = notebook_screen.co2_scale(record_id)
			check(not stored.is_empty() and scale > 0.0 and is_equal_approx(float(notebook_screen.shown_reading(record_id, stored).value), float(stored.value) * scale), "the conversion is the stored kg/day reading times the pre-heater session's factor")
			check(str(stored.unit) == "KilogramPerDay", "the stored reading is unchanged (kg/day)")
			var co2_axis := -1
			for index in range(notebook_screen._y_axis.item_count):
				if str(notebook_screen._y_axis.get_item_metadata(index).instrument) == "pilot-preheater-co2": co2_axis = index
			check(co2_axis >= 0, "the carbon dioxide is on the graph's axes")
			if co2_axis >= 0:
				notebook_screen._y_axis.select(co2_axis)
				if notebook_screen._x_axis.item_count > 0: notebook_screen._x_axis.select(0)
				notebook_screen.selected_records = [record_id]
				notebook_screen.update_graph()
				check(notebook_screen.graph.y_unit == "GramPerKilogramLiquor" and not notebook_screen.graph.points.is_empty(), "the graph is in g per kg of liquor")
				if not notebook_screen.graph.points.is_empty():
					check(is_equal_approx(float(notebook_screen.graph.points[0].y.value), float(stored.value) * scale), "the graph point is the converted reading")
					await capture("notebook-pilot-graph")
			var axes := ""
			for index in range(notebook_screen._y_axis.item_count): axes += notebook_screen._y_axis.get_item_text(index) + "\n"
			for key in ["research_notebook.preheater.instrument_co2", "research_notebook.preheater.instrument_carbonate", "research_notebook.preheater.instrument_limestone", "research_notebook.preheater.instrument_ammonia"]:
				check(axes.contains(tr(key)), "the comparison graph names " + key)
	# The saved sentences are shown in the catalog wording (stored originals stay).
	var SavedText = load("res://scripts/saved_text.gd")
	var mapped_originals := 0
	for original: String in SavedText.EXACT:
		var key := str(SavedText.EXACT[original])
		if key.begins_with("saved_text.preheater."):
			mapped_originals += 1
			check(str(TranslationServer.translate(key)) == original and SavedText.display(original) == original, "the stored sentence maps to the designed wording: " + key)
	check(mapped_originals == 3, "the three automatic entries are mapped")
	var mapped_templates := 0
	for entry: Array in SavedText.TEMPLATES:
		if str(entry[1]).begins_with("saved_text.preheater.") and str(TranslationServer.translate(entry[1])) != str(entry[1]): mapped_templates += 1
	check(mapped_templates == 2, "both prediction statements are mapped")
	var claim_id := int(notes.notebook.get_state().claims[0].id)
	notebook_screen.select_claim(claim_id)
	for index in range(3): await process_frame
	var claim_text := visible_text(notebook_screen)
	check(T.has_all(claim_text, "saved_text.preheater.prediction_free_ammonia") and T.has_all(claim_text, "saved_text.preheater.prediction_limestone"), "the claim lists both predictions in words")
	check(not claim_text.contains("{center}") and not claim_text.contains("saved_text."), "no placeholder or key shows in the claim")
	await capture("notebook-claim")
	# 6. Location comparison and construction.
	check(sandbox.borrow_loan("long").get("ok", false), "configured construction finance")
	var region: Node = root.get_node("RegionWorkspace")
	var study := Fixture.comparison(region)
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "finite paid regional surveys")
	await open_scene("location_study")
	await location_part(candidate)
	# 7. Save and restore (byte-identical), also through the workspace file.
	var archived: String = notes.ensure_preheater().export_json()
	var restored: RefCounted = ClassDB.instantiate("PreheaterSession")
	check(restored.restore_json(archived, notes.notebook).get("ok", false), "the pre-heater archive restores by replay")
	check(restored.export_json() == archived and restored.study_state(notes.notebook).stage == "IndustrialEstablished", "byte-identical restore keeps the stage")
	var tampered := archived.replace("\"preheater_stages\":3", "\"preheater_stages\":4")
	check(tampered == archived or not ClassDB.instantiate("PreheaterSession").restore_json(tampered, notes.notebook).get("ok", true), "a tampered archive is refused")
	check(notes.save_workspace("user://r3b-workspace.json").get("ok", false), "save the workspace")
	var saved_note: String = notes.notebook.export_json().json
	check(notes.load_workspace("user://r3b-workspace.json").get("ok", false), "load the workspace")
	check(notes.notebook.export_json().json == saved_note and notes.ensure_preheater().export_json() == archived, "workspace restore keeps notebook and pre-heater bytes")
	print("R3B PASS %d checks" % checks if failures == 0 else "FAIL: R3B %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)

## The ammonia process in the location comparison: 「予熱部の段数」, and the
## limestone the player's pilot records give for that configuration.
func location_part(candidate: int) -> void:
	var view: Control = current_scene
	view.route.select(2)
	view.refresh()
	check(view.preheater_stages != null and view.preheater_stages.is_visible_in_tree(), "the ammonia conditions have the pre-heater's stages")
	check(view.preheater_label.text == tr("recovery_panel.preheater.none"), "zero stages read as no pre-heater")
	check(view.preheater_prediction.text == tr("recovery_panel.preheater.prediction_unmeasured") or view.preheater_prediction.text == tr("RUST_RECOVERY_PREDICTION_UNSUPPORTED"), "a configuration without a pilot record is not estimated")
	check(not view.preheater_prediction.text.contains("kg"), "no limestone figure without a record")
	view.preheater_stages.value = 4
	check(view.preheater_label.text == stages_line(4), "the stages are shown")
	check(not view.selected_conditions().is_empty() and int(view.selected_conditions().get("preheater_stages", 0)) == 4, "the factory conditions carry the stages")
	view.stage_key = "before"
	check(not view.selected_conditions().has("preheater_stages"), "the stage before the research has no pre-heater")
	view.stage_key = "after"
	# The player's pilot at exactly these settings (the panel's fields hold the same numbers).
	var conditions: Dictionary = view.selected_conditions()
	var notebook_state: RefCounted = notes.ensure_preheater()
	check(notebook_state.run_pilot(JSON.stringify(conditions), int(notes.day)).get("ok", false), "pilot with the location's settings")
	check(notebook_state.record_pilot(notes.notebook).get("ok", false), "record that pilot")
	view.refresh()
	check(T.has_all(view.preheater_prediction.text, "recovery_panel.preheater.prediction_estimate"), "the estimate is shown from the record")
	view.select_candidate(candidate)
	view.capacity_factor = 0.1
	var quote: Dictionary = view.request_construction()
	check(quote.get("ok", false), "construction can be confirmed")
	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null, "construction confirmation"):
		var message := visible_text(dialog)
		check(message.contains(stages_line(4)), "the confirmation names the stages")
		check(message.contains(view.preheater_prediction.text), "the confirmation repeats the limestone estimate")
		clean_text("construction", dialog)
		await capture("construction")
		dialog.confirmed.emit()
	for index in range(6): await process_frame
	var factories: Array = sandbox.regional_state().factories
	if not check(factories.size() == 1, "the works with the pre-heater is built"): return
	check(int(factories[0].ammonia_recovery_conditions.get("preheater_stages", 0)) == 4, "the factory keeps the pre-heater's stages")
	check(sandbox.advance_days(4).get("ok", false), "the works runs for four days")
	check(sandbox.session.record_factory_recovery(notes.notebook).get("ok", false), "the works' recovery is recorded in the notebook")
	view.refresh()
	check(view.result.after.recovery != null and view.result.after.best_id != null, "costs appear once the recorded recovery covers this configuration")
	check(T.has_all(view.preheater_prediction.text, "recovery_panel.preheater.prediction_estimate"), "the pilot's limestone estimate stays")
	view.preheater_stages.value = 0
	check(view.preheater_label.text == tr("recovery_panel.preheater.none") and not view.preheater_prediction.text.is_empty(), "back to no pre-heater")
	view.preheater_stages.value = 4
	view.refresh()
	clean_text("location", view)
	await scroll_to(view.preheater_prediction)
	await capture("location")
