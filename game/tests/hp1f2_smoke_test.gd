extends "res://tests/sandbox_smoke_test.gd"
## HP1f-1.2 (docs/design/hp1-high-pressure.md 「HP1f-1.2」): the 「石炭のガス」
## tab of the high-pressure screen, through the screens only: its warnings and
## stocks, the refusals, coke to copper-washed gas, a little carbon monoxide
## over iodine pentoxide with its blank, a claim verified on a gas made again,
## the synthesis, the liquor regenerated, the notebook records, the other
## tabs' separation and a save. With a directory as the first argument it
## saves docs/godot/hp1f1-bench-*.png.

const KEY := "coal-gas"


func pass_marker() -> String:
	return "HP1F2 PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	await coal_bench()
	print("HP1F2 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func hp1f2_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(8): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("hp1f1-bench-" + name + ".png")) == OK, "capture " + name)


func hp1f2_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "cg-", "coal-", "hp-", "hp_panel.", "saved_text.", "salt_panel.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "Coal"]:
		check(not text.contains(token), "HP1f-1.2 " + where + " shows no internal text " + token)


func hp1f2_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "HP1f-1.2 " + button + " can be pressed")
	if found != null: found.pressed.emit()


func hp1f2_select(control: OptionButton, data: Variant, what: String) -> void:
	for i in control.item_count:
		if control.get_item_metadata(i) == data:
			control.select(i)
			control.item_selected.emit(i)
			return
	check(false, "HP1f-1.2 " + what + " can be chosen")


## Requests the drafted work and passes the days to its result.
func hp1f2_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "HP1f-1.2 " + what + " is requested " + view.status.text)
	if not response.get("ok", false):
		view.clear_draft()
		return
	var job: Dictionary = PanelWork.pending(KEY)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "HP1f-1.2 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "HP1f-1.2 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1f-1.2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(KEY).is_empty(), "HP1f-1.2 " + what + " has arrived")


## The drafted work is refused with the sentence of `code`; the draft is
## cleared.
func hp1f2_refused(view: Control, code: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(not response.get("ok", false), "HP1f-1.2 " + what + " is refused")
	check(view.status.text == tr("hp_panel.refusal." + code), "HP1f-1.2 " + what + " says why: " + view.status.text)
	view.clear_draft()


## The lines of the newest work's results.
func hp1f2_batch(view: Control) -> String:
	return met1c_text(view.results.find_child("HpBatch_0", true, false))


## The newest work's reading of `instrument` at no blank ({} none).
func hp1f2_reading(view: Control, instrument: String) -> Dictionary:
	var found := {}
	for entry: Dictionary in view._bench().get("batches", [])[0].entries:
		if bool(entry.get("blank", false)): continue
		for reading: Dictionary in entry.readings:
			if str(reading.instrument) == instrument: found = reading
	check(not found.is_empty(), "HP1f-1.2 a reading of " + instrument)
	return found


## Two generators, their gases mixed, shifted and washed of CO2, compressed.
func hp1f2_to_pressed(view: Control) -> void:
	hp1f2_select(view.generator, "water_gas", "the water gas generator")
	hp1f2_press(view, "CoalGenerate")
	hp1f2_select(view.generator, "producer_gas", "the producer gas generator")
	hp1f2_press(view, "CoalGenerate")
	hp1f2_press(view, "HpMix")
	hp1f2_press(view, "CoalShift")
	hp1f2_press(view, "CoalScrub")
	view.outlet_atm.value = 150.0
	view.stages.value = 3.0
	view.compress_cooling.value = 15.0
	hp1f2_press(view, "HpCompress")


func hp1f2_show(view: Control, node_name: String, name: String) -> void:
	await view._scroll_to_results()
	var target := view.find_child(node_name, true, false) as Control
	if target != null: view._operations_scroll.ensure_control_visible(target)
	await hp1f2_capture(name)


func hp1f2_payload() -> Dictionary:
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	return JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload


func coal_bench() -> void:
	# The common start leaves pipes without their units; a laboratory without
	# them can be saved.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	workspace.set("coal_gas", null)
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1f-1.2 saved before the coal tab")
	check(not hp1f2_payload().has("coal_gas_json"), "HP1f-1.2 a save without the coal bench has none")

	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenHighPressure"), "HP1f-1.2 the high-pressure screen opens from the menu")
	await frames()
	var panel: Control = bench.find_child("HighPressurePanel", true, false)
	check(panel != null, "HP1f-1.2 the panel is there")
	if panel == null: return
	var tab: Button = panel.find_child("TabHpCoal", true, false)
	check(tab != null and tab.text == tr("hp_panel.tab.coal"), "HP1f-1.2 the coal gas switch")
	tab.pressed.emit()
	await frames()
	var view: Control = panel.find_child("CoalGasView", true, false)
	check(view != null and view.is_visible_in_tree(), "HP1f-1.2 the coal gas tab opens")
	if view == null: return
	check(not (panel.find_child("HpColumns", true, false) as Control).visible and tab.button_pressed, "HP1f-1.2 the other tabs' columns are hidden")
	for column in ["HpSamplesScroll", "HpOperationsScroll", "HpNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "HP1f-1.2 three columns on the screen: " + column)
	for entry: Array in [["HpFlammableNote", "hp_panel.note.flammable"], ["CoalToxicNote", "hp_panel.note.coal_toxic"]]:
		var note: Label = view.find_child(entry[0], true, false)
		check(note != null and note.text == tr(entry[1]) and note.is_visible_in_tree() and note.theme_type_variation == &"MutedLabel", "HP1f-1.2 warning " + str(entry[1]))
	for entry: Array in [["HpNote_4", "hp_panel.note.coal_generator"], ["HpNote_5", "hp_panel.note.coal_poison"]]:
		var note: Label = view.find_child(entry[0], true, false)
		check(note != null and note.text == tr(entry[1]), "HP1f-1.2 note " + str(entry[1]))
	for entry: Array in [["CoalGenerate", "hp_panel.op.generate"], ["HpMix", "lab_bench.build_bench.button_2"], ["CoalShift", "hp_panel.op.shift"], ["CoalScrub", "hp_panel.op.scrub"], ["HpCompress", "hp_panel.op.compress"], ["CoalCopper", "hp_panel.op.copper"], ["CoalRegenerate", "hp_panel.op.regenerate"], ["HpDry", "hp_panel.op.dry"], ["HpSynthesis", "hp_panel.op.synthesis"], ["CoalAnalyse", "hp_panel.op.analyse"], ["CoalTrace", "hp_panel.op.coal_trace"], ["HpTitrate", "hp_panel.op.titrate"]]:
		var button: Button = view.find_child(entry[0], true, false) as Button
		check(button != null and button.text == tr(entry[1]), "HP1f-1.2 button " + str(entry[1]))
	# The order the gas goes.
	var buttons := ["CoalGenerate", "HpMix", "CoalShift", "CoalScrub", "HpCompress", "CoalCopper", "CoalRegenerate", "HpDry", "HpSynthesis", "CoalAnalyse", "CoalTrace", "HpTitrate"]
	var last := -1.0
	for button: String in buttons:
		var at: float = (view.find_child(button, true, false) as Control).global_position.y
		check(at > last, "HP1f-1.2 " + button + " follows in one column")
		last = at
	# Gases first, then the solids and liquids, the coal stocks first among them.
	var stock_names: Array = view.source_items.map(func(item: Dictionary): return str(item.name))
	var coke_at := stock_names.find(tr("hp_panel.name.coke"))
	check(coke_at >= 0 and stock_names.find(tr("hp_panel.name.copper_liquor")) == coke_at + 1, "HP1f-1.2 the coal stocks: " + str(stock_names))
	check(view.generator.get_item_text(0) == tr("hp_panel.generator.water_gas") and view.generator.get_item_text(1) == tr("hp_panel.generator.producer_gas"), "HP1f-1.2 the generators")
	check((view.find_child("CoalCokeGramsLabel", true, false) as Label).text == tr("hp_panel.input.coke") % "200", "HP1f-1.2 the coke input")
	hp1f2_clean(view, "start")
	await hp1f2_capture("start")

	# Refusals before any work.
	view.coke_g.value = 1500.0
	hp1f2_press(view, "CoalGenerate")
	hp1f2_refused(view, "coke_charge", "1.5 kg of coke")
	view.coke_g.value = 200.0
	view.steam_ratio.value = 0.8
	view.shift_inlet_c.value = 550.0
	hp1f2_press(view, "CoalGenerate")
	hp1f2_select(view.gas_choices["shift"], "auto:watergas", "the water gas")
	hp1f2_press(view, "CoalShift")
	hp1f2_refused(view, "shift_overheats", "a bed too hot")
	view.steam_ratio.value = 3.0
	view.shift_inlet_c.value = 450.0
	hp1f2_select(view.gas_choices["shift"], "auto:mixed", "the mixed gas")
	view.liquor_l.value = 0.1
	hp1f2_to_pressed(view)
	hp1f2_press(view, "CoalCopper")
	hp1f2_refused(view, "copper_liquor_short", "a little liquor")
	view.liquor_l.value = 2.0
	# Without the copper wash the caustic soda takes the CO2 and the tube
	# refuses the carbon monoxide.
	hp1f2_to_pressed(view)
	hp1f2_select(view.gas_choices["dry"], "auto:pressed", "the compressed gas")
	hp1f2_press(view, "HpDry")
	hp1f2_press(view, "HpSynthesis")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text in [tr("hp_panel.refusal.carbon_monoxide"), tr("hp_panel.refusal.carbon_dioxide")], "HP1f-1.2 unwashed gas is refused: " + view.status.text)
	view.clear_draft()
	hp1f2_select(view.gas_choices["dry"], "auto:coppered", "the copper-washed gas")

	# 1. Coke to copper-washed gas, in one work.
	hp1f2_to_pressed(view)
	hp1f2_press(view, "CoalCopper")
	var draft := met1c_text(view.draft_rows)
	check(draft.contains(tr("hp_panel.generator.water_gas")) and draft.contains(tr("hp_panel.input.coke") % "200") and draft.contains(tr("hp_panel.input.steam_ratio") % "3") and draft.contains(tr("hp_panel.input.liquor") % "2"), "HP1f-1.2 the draft says the inputs: " + draft)
	check(view.draft_action(view._draft_steps()) == "coal_copper", "HP1f-1.2 the copper wash names the work")
	var pending: Dictionary = view.request_draft()
	check(pending.get("ok", false), "HP1f-1.2 the gas is requested " + view.status.text)
	var job: Dictionary = PanelWork.pending(KEY)
	view.refresh()
	panel.refresh()
	await frames()
	check((view.find_child("CoalGenerate", true, false) as Button).disabled, "HP1f-1.2 the coal bench waits for its work")
	panel.select_tab("source")
	await frames()
	check(not (panel.find_child("HpWash", true, false) as Button).disabled and not view.is_visible_in_tree(), "HP1f-1.2 the high-pressure bench does not wait for it")
	panel.select_tab("coal")
	await frames()
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1f-1.2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(KEY).is_empty(), "HP1f-1.2 the gas has arrived")
	var lines := hp1f2_batch(view)
	for key: String in ["hp_panel.place.coal_generator_gas", "hp_panel.place.coal_shift_bed", "hp_panel.place.coal_scrub_drive", "hp_panel.place.coal_copper_tower", "hp_panel.place.coal_copper_gas"]:
		check(lines.contains(tr(key)), "HP1f-1.2 reading at " + tr(key) + ": " + lines)
	check(not lines.contains(tr("hp_panel.reading.electricity").get_slice("%s", 0)) or lines.contains(tr("hp_panel.place.compressor")), "HP1f-1.2 the wash pump's meter is not called the compressor's: " + lines)
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == "%s 1" % tr("hp_panel.name.coppered")), "HP1f-1.2 the washed gas is numbered")
	hp1f2_clean(view, "gas")
	await hp1f2_show(view, "HpBatchHeading_0", "gas")

	# 2. The little CO over iodine pentoxide with its blank, and the Hempel
	# burette beside it.
	hp1f2_select(view.gas_choices["coal_analyse"], "auto:coppered", "the copper-washed gas")
	hp1f2_press(view, "CoalAnalyse")
	view.trace_blank.button_pressed = true
	hp1f2_press(view, "CoalTrace")
	check(view.draft.size() == 3 and str(view.draft[2].kind) == "blank", "HP1f-1.2 the blank follows the analysis")
	await hp1f2_work(view, "the analyses")
	var traced := hp1f2_reading(view, "coal-trace-carbon-monoxide-fraction")
	var hempel := hp1f2_reading(view, "coal-carbon-monoxide-fraction")
	if traced.is_empty() or hempel.is_empty(): return
	var fraction := float(traced.value)
	check(fraction > -1.0e-4 and fraction < 2.0e-4, "HP1f-1.2 the residue is under 0.02 %%: %.5f %%" % (fraction * 100.0))
	check(float(traced.maximum_error) < 2.0e-4 and float(hempel.maximum_error) > 2.5e-3, "HP1f-1.2 the two methods' errors")
	lines = hp1f2_batch(view)
	for key: String in ["hp_panel.place.coal_baryta", "hp_panel.place.coal_back_acid", "hp_panel.place.coal_hempel_after_cuprous"]:
		check(lines.contains(tr(key)), "HP1f-1.2 reading at " + tr(key) + ": " + lines)
	check(lines.contains(tr("hp_panel.value.carbon_monoxide").get_slice("%s", 0)), "HP1f-1.2 the CO value: " + lines)
	check(lines.contains(tr("study_column.blank_line").get_slice("%s", 0)), "HP1f-1.2 the blank's lines: " + lines)
	var records := met1c_text(view.records)
	check(records.contains(tr("saved_text.coal.monoxide")) or records.contains(tr("saved_text.salt.gas")), "HP1f-1.2 the analysis record: " + records)
	check(records.contains(tr("saved_text.coal.copper")) or records.contains(tr("saved_text.coal.generate").get_slice("{", 0)), "HP1f-1.2 the making record: " + records)
	hp1f2_clean(view, "analyses")
	# Down to the little CO's value and its blank.
	var group: Node = view.results.find_child("HpBatch_0", true, false)
	await hp1f2_show(view, str(group.get_child(group.get_child_count() - 1).name), "analyses")

	# The claim on the residue, its first evidence and the prediction.
	view.claim.text = "hp1f2 residual CO"
	check(view.create_claim().get("ok", false), "HP1f-1.2 claim created " + view.status.text)
	check(str(view.evidence_source().get("rationale", "")) == SavedText.COAL_MONOXIDE and view.link_evidence().get("ok", false), "HP1f-1.2 the trace analysis is the first evidence " + view.status.text)
	view.predicted.value = maxf(0.0, snappedf(fraction * 100.0, 0.001))
	view.tolerance.value = 0.05
	check(view.predicted_label.text == tr("hp_panel.predict_monoxide") % ("%.3f" % view.predicted.value), "HP1f-1.2 the prediction's words: " + view.predicted_label.text)
	check(view.predict().get("ok", false), "HP1f-1.2 prediction registered " + view.status.text)

	# 3. The gas made again, analysed with its blank: verified.
	hp1f2_to_pressed(view)
	hp1f2_press(view, "CoalCopper")
	view.trace_blank.button_pressed = true
	hp1f2_press(view, "CoalTrace")
	await hp1f2_work(view, "the gas made again")
	view.role.select(1)
	view.role.item_selected.emit(1)
	var control: OptionButton = view.study_column.control
	check(control.selected > 0 and control.get_item_text(control.selected).contains(tr("study_column.blank_line").get_slice("%s", 0).strip_edges()), "HP1f-1.2 the same run's blank is the control: " + (control.get_item_text(control.selected) if control.selected >= 0 else ""))
	check(view.link_evidence().get("ok", false), "HP1f-1.2 validation linked " + view.status.text)
	var claim: Dictionary = view._claim()
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.get("id", 0))).get("assessment", {})
	check(str(assessed.get("stage", "")) == "Verified", "HP1f-1.2 the claim is verified: " + JSON.stringify(assessed))
	view.refresh()
	await frames()
	check(view.study_line.text.begins_with(str(view.View.STAGES.get("Verified", "?"))), "HP1f-1.2 the column shows the stage: " + view.study_line.text)
	var notebook_scroll: ScrollContainer = view.find_child("HpNotebookScroll", true, false)
	await frames()
	notebook_scroll.ensure_control_visible(view.study_line)
	hp1f2_clean(view, "verified")
	await hp1f2_capture("verified")

	# 4. Dried over caustic soda, the synthesis, its ammonia titrated, and the
	# spent liquor warmed.
	hp1f2_select(view.gas_choices["dry"], "auto:coppered", "the copper-washed gas")
	hp1f2_press(view, "HpDry")
	view.catalyst_g.value = 10.0
	view.space_velocity.value = 20000.0
	view.run_minutes.value = 60.0
	view.bed_temperature.value = 500.0
	hp1f2_press(view, "HpSynthesis")
	view.titrate_blank.button_pressed = false
	view.titrate_sample_ml.value = 2000.0
	hp1f2_press(view, "HpTitrate")
	hp1f2_press(view, "CoalRegenerate")
	await hp1f2_work(view, "the synthesis and the regeneration")
	var ammonia := hp1f2_reading(view, "hp-ammonia-fraction")
	if not ammonia.is_empty():
		check(float(ammonia.value) > 0.01, "HP1f-1.2 ammonia made on coal gas at 150 atm: %.3f" % float(ammonia.value))
	lines = hp1f2_batch(view)
	check(lines.contains(tr("hp_panel.place.coal_regenerator")), "HP1f-1.2 the regenerator: " + lines)
	hp1f2_clean(view, "synthesis")
	await hp1f2_show(view, "HpBatchHeading_0", "synthesis")
	# The regenerated liquor is a liquid.
	var lean: Array = view.source_items.filter(func(item: Dictionary): return str(item.tag) == "leanliquor")
	if check_value(not lean.is_empty(), "HP1f-1.2 the regenerated liquor"):
		hp1f2_select(view.source_choice, str(lean[0].id), "the regenerated liquor")
		hp1f2_press(view, "HpObserve")
		await hp1f2_work(view, "a look at the liquor")
		check(hp1f2_batch(view).contains(tr("hp_panel.seen.liquid")), "HP1f-1.2 it is a liquid: " + hp1f2_batch(view))
		check(view.liquor_choice.item_count >= 2, "HP1f-1.2 the regenerated liquor can wash again")

	# The other tabs keep to their own records.
	var coal_script: GDScript = load("res://scripts/high_pressure_panel.gd")
	var listed: Array = workspace.notebook.get_state().get("records", [])
	var coal_records := listed.filter(func(record: Dictionary): return coal_script.record_is_coal(record))
	check(coal_records.size() >= 4 and not coal_records.any(func(record: Dictionary): return coal_script.record_is_high_pressure(record)), "HP1f-1.2 the high-pressure tabs leave the coal records: %d" % coal_records.size())
	panel.select_tab("analysis")
	await frames()
	check(not met1c_text(panel.records).contains(tr("saved_text.coal.monoxide")) and panel.evidence_source().is_empty(), "HP1f-1.2 no coal record on the high-pressure tabs")
	await navigate("research_notebook")
	await frames()
	var shown := met1c_text(current_scene)
	check(not shown.contains("cg-") and not shown.contains("coal-") and not shown.contains("Coal"), "HP1f-1.2 the research notebook shows no internal names")

	# Save and load: the same bench; a save without it starts without one.
	var kept: String = workspace.ensure_coal_gas().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1f-1.2 the game is saved")
	check(hp1f2_payload().has("coal_gas_json"), "HP1f-1.2 the save holds the coal bench")
	workspace.set("coal_gas", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_coal_gas().export_json() == kept, "HP1f-1.2 the coal bench comes back as saved " + str(loaded.get("error", "")))
	var payload := hp1f2_payload()
	payload.erase("coal_gas_json")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "HP1f-1.2 a save without the coal bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_coal_gas().get_state().get("bench") == null, "HP1f-1.2 it starts without a bench")


func check_value(value: bool, message: String) -> bool:
	check(value, message)
	return value
