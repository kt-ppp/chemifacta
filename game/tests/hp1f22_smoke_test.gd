extends "res://tests/hp1f2_smoke_test.gd"
## HP1f-2.2 (docs/design/hp1-high-pressure.md 「HP1f-2.1 の答えと HP1f-2.2 の
## 文言」): the 「空気の分離」 and 「コークス炉ガス」 tabs of the high-pressure
## screen, through the screens only: their warnings, stocks and refusals, the
## air plant's oxygen and the cold box's hydrogen read in the Hempel burette
## with their blanks, a purity claim verified on a gas made again, the
## notebook's records and a save. With a directory as the first argument it
## saves docs/godot/hp1f22-*.png.

const AIR_KEY := "air-separation"
const COKE_KEY := "coke-oven-gas"


func pass_marker() -> String:
	return "HP1F22 PASS"


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	var panel := await hp22_open()
	if panel != null:
		await air_bench(panel)
		await coke_bench(panel)
		await hp22_records(panel)
	print("HP1F22 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func hp1f2_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(8): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("hp1f22-" + name + ".png")) == OK, "capture " + name)


func hp22_clean(view: Node, where: String) -> void:
	hp1f2_clean(view, where)
	var text := met1c_text(view)
	for token in ["air-", "coke-"]:
		check(not text.contains(token), "HP1f-2.2 " + where + " shows no internal text " + token)


## Requests the drafted work and passes the days to its result.
func hp22_work(view: Control, key: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "HP1f-2.2 " + what + " is requested " + view.status.text)
	if not response.get("ok", false):
		view.clear_draft()
		return
	var job: Dictionary = PanelWork.pending(key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "HP1f-2.2 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "HP1f-2.2 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1f-2.2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(key).is_empty(), "HP1f-2.2 " + what + " has arrived")


func hp22_open() -> Control:
	# The common start leaves pipes without their units; a laboratory without
	# them can be saved.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	workspace.set("air_separation", null)
	workspace.set("coke_oven_gas", null)
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1f-2.2 saved before the tabs")
	var payload := hp1f2_payload()
	check(not payload.has("air_separation_json") and not payload.has("coke_oven_gas_json"), "HP1f-2.2 a save without the benches has none")
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenHighPressure"), "HP1f-2.2 the high-pressure screen opens from the menu")
	await frames()
	var panel: Control = bench.find_child("HighPressurePanel", true, false)
	check(panel != null, "HP1f-2.2 the panel is there")
	return panel


## Opens a tab and returns its view.
func hp22_tab(panel: Control, tab: String, button: String, text_key: String, view_name: String) -> Control:
	var switch: Button = panel.find_child(button, true, false)
	check(switch != null and switch.text == tr(text_key), "HP1f-2.2 the switch " + text_key)
	if switch == null: return null
	switch.pressed.emit()
	await frames()
	var view: Control = panel.find_child(view_name, true, false)
	check(view != null and view.is_visible_in_tree(), "HP1f-2.2 the tab opens: " + view_name)
	if view == null: return null
	check(not (panel.find_child("HpColumns", true, false) as Control).visible and switch.button_pressed, "HP1f-2.2 the other tabs' columns are hidden")
	for tab_name: String in panel.tab_buttons:
		check(panel.tab_buttons[tab_name].button_pressed == (tab_name == tab), "HP1f-2.2 only its switch is pressed: " + tab_name)
	for column in ["HpSamplesScroll", "HpOperationsScroll", "HpNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "HP1f-2.2 three columns on the screen: " + column)
	return view


func hp22_buttons(view: Control, entries: Array) -> void:
	for entry: Array in entries:
		var button: Button = view.find_child(entry[0], true, false) as Button
		check(button != null and button.text == tr(entry[1]), "HP1f-2.2 button " + str(entry[1]))
	var last := -1.0
	for entry: Array in entries:
		var at: float = (view.find_child(entry[0], true, false) as Control).global_position.y
		check(at > last, "HP1f-2.2 " + str(entry[0]) + " follows in one column")
		last = at


## Claims the first purity reading, predicts it and returns the stage after
## the same run made again is linked as the validation.
func hp22_claim(view: Control, text: String, instrument: String, rationale: String) -> void:
	var reading := hp1f2_reading(view, instrument)
	if reading.is_empty(): return
	view.claim.text = text
	check(view.create_claim().get("ok", false), "HP1f-2.2 claim created " + view.status.text)
	check(str(view.evidence_source().get("rationale", "")) == rationale and view.link_evidence().get("ok", false), "HP1f-2.2 the analysis is the first evidence " + view.status.text)
	view.predicted.value = snappedf(float(reading.value) * 100.0, 0.1)
	view.tolerance.value = 2.0
	check(view.predict().get("ok", false), "HP1f-2.2 prediction registered " + view.status.text)


func hp22_verify(view: Control, what: String) -> void:
	view.role.select(1)
	view.role.item_selected.emit(1)
	var control: OptionButton = view.study_column.control
	check(control.selected > 0 and control.get_item_text(control.selected).contains(tr("study_column.blank_line").get_slice("%s", 0).strip_edges()), "HP1f-2.2 the same run's blank is the control: " + (control.get_item_text(control.selected) if control.selected >= 0 else ""))
	check(view.link_evidence().get("ok", false), "HP1f-2.2 validation linked " + view.status.text)
	var claim: Dictionary = view._claim()
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.get("id", 0))).get("assessment", {})
	check(str(assessed.get("stage", "")) == "Verified", "HP1f-2.2 " + what + " is verified: " + JSON.stringify(assessed))
	view.refresh()


# --- 「空気の分離」 ------------------------------------------------------------

func air_bench(panel: Control) -> void:
	var view := await hp22_tab(panel, "air", "TabHpAir", "hp_panel.tab.air", "AirSeparationView")
	if view == null: return
	for entry: Array in [["HpFlammableNote", "hp_panel.note.flammable"], ["AirColdNote", "hp_panel.note.air_cold"], ["HpNote_1", "hp_panel.note.air_provisional"]]:
		var note: Label = view.find_child(entry[0], true, false)
		check(note != null and note.text == tr(entry[1]) and note.is_visible_in_tree() and note.theme_type_variation == &"MutedLabel", "HP1f-2.2 note " + str(entry[1]))
	hp22_buttons(view, [["AirLiquefy", "hp_panel.op.air_liquefy"], ["AirBoilOff", "hp_panel.op.air_boil_off"], ["AirPlant", "hp_panel.op.air_plant"], ["AirAnalyse", "hp_panel.op.analyse"]])
	# The machines and the columns.
	check(view.plant_machine.get_item_text(0) == tr("hp_panel.machine.linde") and view.plant_machine.get_item_text(1) == tr("hp_panel.machine.claude"), "HP1f-2.2 the machines")
	check(view.plant_columns.get_item_text(0) == tr("hp_panel.columns.single") and view.plant_columns.get_item_text(1) == tr("hp_panel.columns.double"), "HP1f-2.2 the columns")
	check((view.find_child("AirPlantAirLabel", true, false) as Label).text == tr("hp_panel.input.air") % "100", "HP1f-2.2 the air input")
	check(not view.plant_engine_fraction.get_parent().visible and view.plant_stages_second.get_parent().visible, "HP1f-2.2 the engine's rows wait for the Claude machine")
	check((view.find_child("AirPlantStagesFirstLabel", true, false) as Label).text == tr("hp_panel.input.first_column_stages") % 20 and (view.find_child("AirPlantStagesSecondLabel", true, false) as Label).text == tr("hp_panel.input.second_column_stages") % 30, "HP1f-2.2 the double column's stage rows")
	view.plant_columns.select(0)
	view.plant_columns.item_selected.emit(0)
	check((view.find_child("AirPlantStagesFirstLabel", true, false) as Label).text == tr("hp_panel.input.column_stages") % 20, "HP1f-2.2 the single column's stage row")
	view.plant_columns.select(1)
	view.plant_columns.item_selected.emit(1)
	check((view.find_child("AirPlantStagesFirstLabel", true, false) as Label).text == tr("hp_panel.input.first_column_stages") % 20, "HP1f-2.2 the stage row back to the lower column")
	view.plant_machine.select(1)
	view.plant_machine.item_selected.emit(1)
	check(view.plant_engine_fraction.get_parent().visible and view.plant_engine_c.get_parent().visible, "HP1f-2.2 the engine's rows with the Claude machine")
	check((view.find_child("AirPlantEngineLabel", true, false) as Label).text == tr("hp_panel.input.engine_fraction") % "30", "HP1f-2.2 the engine's share in percent")
	check((view.find_child("AirBoilFractionLabel", true, false) as Label).text == tr("hp_panel.input.boil_fraction") % "50", "HP1f-2.2 the boil-off share in percent")
	view.plant_machine.select(0)
	view.plant_machine.item_selected.emit(0)
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == tr("sulfuric_panel.parameter_air")), "HP1f-2.2 the air stock")
	hp22_clean(view, "air start")
	await hp1f2_capture("air-start")

	# A plant too cold to run on its own.
	view.liquefy_atm.value = 2.0
	hp1f2_press(view, "AirLiquefy")
	hp1f2_refused(view, "cold_short", "liquefying at 2 atm")

	# 1. The double column's oxygen read in the Hempel burette, with its blank.
	view.plant_atm.value = 80.0
	hp1f2_press(view, "AirPlant")
	view.analyse_blank.button_pressed = true
	hp1f2_press(view, "AirAnalyse")
	check(view.draft.size() == 3 and str(view.draft[2].kind) == "blank", "HP1f-2.2 the blank follows the analysis")
	var draft := met1c_text(view.draft_rows)
	check(draft.contains(tr("hp_panel.machine.linde")) and draft.contains(tr("hp_panel.columns.double")) and draft.contains(tr("hp_panel.input.air") % "100") and draft.contains(tr("hp_panel.input.first_column_stages") % 20), "HP1f-2.2 the draft says the inputs: " + draft)
	check(view.draft_action(view._draft_steps()) == "air_plant", "HP1f-2.2 the plant names the work")
	var pending: Dictionary = view.request_draft()
	check(pending.get("ok", false), "HP1f-2.2 the plant is requested " + view.status.text)
	view.refresh()
	panel.refresh()
	await frames()
	check((view.find_child("AirPlant", true, false) as Button).disabled, "HP1f-2.2 the air bench waits for its work")
	panel.select_tab("source")
	await frames()
	check(not (panel.find_child("HpWash", true, false) as Button).disabled and not view.is_visible_in_tree(), "HP1f-2.2 the high-pressure bench does not wait for it")
	panel.select_tab("air")
	await frames()
	var job: Dictionary = PanelWork.pending(AIR_KEY)
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1f-2.2 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(AIR_KEY).is_empty(), "HP1f-2.2 the plant's gas has arrived")
	var lines := hp1f2_batch(view)
	for key: String in ["hp_panel.place.air_nitrogen_out", "hp_panel.place.air_oxygen_out", "hp_panel.place.air_drive", "hp_panel.place.air_column_top", "hp_panel.place.air_column_bottom"]:
		check(lines.contains(tr(key)), "HP1f-2.2 reading at " + tr(key) + ": " + lines)
	check(lines.contains(tr("hp_panel.value.oxygen").get_slice("%s", 0)) and lines.contains(tr("study_column.blank_line").get_slice("%s", 0)), "HP1f-2.2 the oxygen value and the blank's lines: " + lines)
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == "%s 1" % tr("hp_panel.name.airo2")) and view.source_items.any(func(item: Dictionary): return str(item.name) == "%s 1" % tr("hp_panel.name.airn2")), "HP1f-2.2 the products are numbered")
	var oxygen := hp1f2_reading(view, "hp-oxygen-fraction")
	check(not oxygen.is_empty() and float(oxygen.value) > 0.9, "HP1f-2.2 the oxygen is over 90 %%: %s" % str(oxygen.get("value")))
	var records := met1c_text(view.records)
	check(records.contains(tr("saved_text.salt.gas")) or records.contains(tr("hp_panel.op.air_plant")), "HP1f-2.2 the record is named: " + records)
	hp22_clean(view, "air plant")
	await hp1f2_show(view, "HpBatchHeading_0", "air-plant")

	# The claim on the oxygen's purity.
	check(str(view.target_choice.get_item_text(0)) == tr("hp_panel.name.airo2") and str(view.target_choice.get_item_text(1)) == tr("hp_panel.name.airn2"), "HP1f-2.2 the claim's targets")
	hp22_claim(view, "hp1f22 oxygen purity", "hp-oxygen-fraction", SavedText.HP_ANALYSE)
	check(view.predicted_label.text == tr("hp_panel.predict_oxygen") % ("%.1f" % view.predicted.value), "HP1f-2.2 the prediction's words: " + view.predicted_label.text)
	# 2. The plant run again, its oxygen read with its blank: verified.
	hp1f2_press(view, "AirPlant")
	view.analyse_blank.button_pressed = true
	hp1f2_press(view, "AirAnalyse")
	await hp22_work(view, AIR_KEY, "the plant run again")
	hp22_verify(view, "the oxygen's purity")
	await frames()
	check(view.study_line.text.begins_with(str(view.View.STAGES.get("Verified", "?"))), "HP1f-2.2 the column shows the stage: " + view.study_line.text)
	var notebook_scroll: ScrollContainer = view.find_child("HpNotebookScroll", true, false)
	notebook_scroll.ensure_control_visible(view.study_line)
	hp22_clean(view, "air verified")
	await hp1f2_capture("air-verified")
	# The nitrogen as another target.
	view.target_choice.select(1)
	view.target_choice.item_selected.emit(1)
	check(view.predicted_label.text == tr("hp_panel.predict_nitrogen") % ("%.1f" % view.predicted.value), "HP1f-2.2 the nitrogen prediction's words: " + view.predicted_label.text)
	view.target_choice.select(0)
	view.target_choice.item_selected.emit(0)

	# 3. Liquid air, and the vapour it boils off.
	view.liquefy_atm.value = 200.0
	view.liquefy_precool.button_pressed = false
	hp1f2_press(view, "AirLiquefy")
	hp1f2_press(view, "AirBoilOff")
	check(view.draft_action(view._draft_steps()) == "air_liquefy", "HP1f-2.2 the liquefying names the work")
	await hp22_work(view, AIR_KEY, "liquid air")
	lines = hp1f2_batch(view)
	for key: String in ["hp_panel.place.air_liquid_temperature", "hp_panel.place.air_gas_out", "hp_panel.place.air_still_vapour"]:
		check(lines.contains(tr(key)), "HP1f-2.2 reading at " + tr(key) + ": " + lines)
	check(view.source_items.any(func(item: Dictionary): return str(item.name) == "%s 1" % tr("hp_panel.name.airrest")), "HP1f-2.2 the rest of the liquid is a container")
	hp22_clean(view, "liquid air")
	await hp1f2_show(view, "HpBatchHeading_0", "air-liquid")


# --- 「コークス炉ガス」 --------------------------------------------------------

func coke_bench(panel: Control) -> void:
	var view := await hp22_tab(panel, "coke", "TabHpCoke", "hp_panel.tab.coke", "CokeOvenView")
	if view == null: return
	for entry: Array in [["HpFlammableNote", "hp_panel.note.flammable"], ["CokeToxicNote", "hp_panel.note.coke_toxic"], ["HpNote_1", "hp_panel.note.coke_equilibrium"]]:
		var note: Label = view.find_child(entry[0], true, false)
		check(note != null and note.text == tr(entry[1]) and note.is_visible_in_tree() and note.theme_type_variation == &"MutedLabel", "HP1f-2.2 note " + str(entry[1]))
	hp22_buttons(view, [["CokeWaterWash", "hp_panel.op.coke_water_wash"], ["CokeAmmoniaWash", "hp_panel.op.coke_ammonia_wash"], ["HpDry", "hp_panel.op.dry"], ["CokeSeparate", "hp_panel.op.coke_separate"], ["CokeAnalyse", "hp_panel.op.analyse"], ["CokeTrace", "hp_panel.op.coal_trace"]])
	var stock_names: Array = view.source_items.map(func(item: Dictionary): return str(item.name))
	for key: String in ["hp_panel.name.coke_oven_gas", "hp_panel.name.ammonia_water", "hp_panel.name.liquid_nitrogen"]:
		check(stock_names.has(tr(key)), "HP1f-2.2 the stock " + tr(key) + ": " + str(stock_names))
	check((view.find_child("CokeLiquidNitrogenLabel", true, false) as Label).text == tr("hp_panel.input.liquid_nitrogen") % "4", "HP1f-2.2 the liquid nitrogen input")
	hp22_clean(view, "coke start")
	await hp1f2_capture("coke-start")

	# The raw gas cannot go to the cold box.
	hp1f2_select(view.gas_choices["coke_separate"], "coke-oven-gas", "the raw gas")
	hp1f2_press(view, "CokeSeparate")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text in [tr("hp_panel.refusal.carbon_dioxide"), tr("hp_panel.refusal.water_freezes"), tr("hp_panel.refusal.hydrogen_sulfide"), tr("hp_panel.refusal.ammonia_left")], "HP1f-2.2 the raw gas is refused: " + view.status.text)
	await hp1f2_capture("coke-refused")
	view.clear_draft()
	# Washed but not dried, the water would freeze in the cold box.
	view.wash_water_kg.value = 150.0
	view.ammonia_kg.value = 5.0
	view.amounts["coke_water_wash"].value = 100.0
	hp1f2_press(view, "CokeWaterWash")
	hp1f2_press(view, "CokeAmmoniaWash")
	hp1f2_select(view.gas_choices["coke_separate"], "auto:cokesweet", "the washed gas")
	hp1f2_press(view, "CokeSeparate")
	hp1f2_refused(view, "water_freezes", "undried gas in the cold box")
	hp1f2_select(view.gas_choices["coke_separate"], "auto:dried", "the dried gas")

	# 1. Washed, dried, separated cold, the hydrogen read with its blank.
	view.wash_water_kg.value = 150.0
	view.ammonia_kg.value = 5.0
	view.amounts["coke_water_wash"].value = 100.0
	hp1f2_press(view, "CokeWaterWash")
	hp1f2_press(view, "CokeAmmoniaWash")
	hp1f2_press(view, "HpDry")
	hp1f2_press(view, "CokeSeparate")
	view.coal_analyse_blank.button_pressed = true
	hp1f2_press(view, "CokeAnalyse")
	var draft := met1c_text(view.draft_rows)
	check(draft.contains(tr("hp_panel.input.scrub_water") % "150") and draft.contains(tr("hp_panel.input.ammonia_water") % "5") and draft.contains(tr("hp_panel.input.ethylene_temperature") % -110) and draft.contains(tr("hp_panel.input.liquid_nitrogen") % "4") and draft.contains(tr("hp_panel.input.expand_hydrogen")), "HP1f-2.2 the draft says the inputs: " + draft)
	check(view.draft_action(view._draft_steps()) == "coke_separate", "HP1f-2.2 the cold separation names the work")
	await hp22_work(view, COKE_KEY, "the cold separation")
	var lines := hp1f2_batch(view)
	for key: String in ["hp_panel.place.coke_wash_drive", "hp_panel.place.coke_ammonia_regenerator", "hp_panel.place.coke_ethylene_temperature", "hp_panel.place.coke_methane_temperature", "hp_panel.place.coke_wash_temperature", "hp_panel.place.coke_hydrogen_out", "hp_panel.place.coke_ethylene_out", "hp_panel.place.coke_methane_out", "hp_panel.place.coke_tail_out", "hp_panel.place.coke_cold_drive"]:
		check(lines.contains(tr(key)), "HP1f-2.2 reading at " + tr(key) + ": " + lines)
	var hydrogen := hp1f2_reading(view, "hp-hydrogen-fraction")
	check(not hydrogen.is_empty() and float(hydrogen.value) > 0.94, "HP1f-2.2 the hydrogen is over 94 %%: %s" % str(hydrogen.get("value")))
	for tag: String in ["cokeh2", "cokec2h4", "cokech4", "coketail", "cokewater", "cokespent"]:
		check(view.source_items.any(func(item: Dictionary): return str(item.name) == "%s 1" % tr("hp_panel.name." + tag)), "HP1f-2.2 the container " + tag)
	hp22_clean(view, "coke separated")
	await hp1f2_show(view, "HpBatchHeading_0", "coke-separated")

	# The claim on the hydrogen's purity, and the run made again.
	hp22_claim(view, "hp1f22 hydrogen purity", "hp-hydrogen-fraction", SavedText.HP_ANALYSE)
	check(view.predicted_label.text == tr("hp_panel.predict_hydrogen") % ("%.1f" % view.predicted.value), "HP1f-2.2 the prediction's words: " + view.predicted_label.text)
	# The stocks hold for one more run: wash again on what is left.
	hp1f2_select(view.gas_choices["coke_water_wash"], "coke-oven-gas", "the coke-oven gas")
	view.amounts["coke_water_wash"].value = 100.0
	hp1f2_press(view, "CokeWaterWash")
	hp1f2_press(view, "CokeAmmoniaWash")
	hp1f2_press(view, "HpDry")
	hp1f2_press(view, "CokeSeparate")
	view.coal_analyse_blank.button_pressed = true
	hp1f2_press(view, "CokeAnalyse")
	await hp22_work(view, COKE_KEY, "the separation made again")
	hp22_verify(view, "the hydrogen's purity")
	await frames()
	check(view.study_line.text.begins_with(str(view.View.STAGES.get("Verified", "?"))), "HP1f-2.2 the column shows the stage: " + view.study_line.text)
	var notebook_scroll: ScrollContainer = view.find_child("HpNotebookScroll", true, false)
	notebook_scroll.ensure_control_visible(view.study_line)
	hp22_clean(view, "coke verified")
	await hp1f2_capture("coke-verified")


# --- records and saving -----------------------------------------------------------

func hp22_records(panel: Control) -> void:
	var script: GDScript = load("res://scripts/high_pressure_panel.gd")
	var listed: Array = workspace.notebook.get_state().get("records", [])
	var air := listed.filter(func(record: Dictionary): return script.record_is_air(record))
	var coke := listed.filter(func(record: Dictionary): return script.record_is_coke(record))
	check(air.size() >= 3 and coke.size() >= 2, "HP1f-2.2 each bench's records: %d, %d" % [air.size(), coke.size()])
	for record: Dictionary in listed:
		var kinds := [script.record_is_air(record), script.record_is_coke(record), script.record_is_coal(record), script.record_is_high_pressure(record)].filter(func(is_it: bool): return is_it)
		check(kinds.size() <= 1, "HP1f-2.2 a record belongs to one tab: " + str(record.metadata.id))
	panel.select_tab("analysis")
	await frames()
	check(panel.evidence_source().is_empty() and not met1c_text(panel.records).contains(tr("saved_text.coke.separate")), "HP1f-2.2 no air or coke record on the high-pressure tabs")
	panel.select_tab("coal")
	await frames()
	var coal_view: Control = panel.find_child("CoalGasView", true, false)
	check(coal_view != null and coal_view.evidence_source().is_empty() and not met1c_text(coal_view.records).contains(tr("saved_text.coke.separate")), "HP1f-2.2 no air or coke record on the coal tab")
	await navigate("research_notebook")
	await frames()
	var shown := met1c_text(current_scene)
	for token in ["cg-", "coal-", "air-", "coke-", "Air", "Coke", "TODO"]:
		check(not shown.contains(token), "HP1f-2.2 the research notebook shows no internal name " + token)

	# Save and load: the same benches; a save without them starts without.
	var kept_air: String = workspace.ensure_air_separation().export_json()
	var kept_coke: String = workspace.ensure_coke_oven_gas().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1f-2.2 the game is saved")
	var payload := hp1f2_payload()
	check(payload.has("air_separation_json") and payload.has("coke_oven_gas_json"), "HP1f-2.2 the save holds both benches")
	workspace.set("air_separation", null)
	workspace.set("coke_oven_gas", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_air_separation().export_json() == kept_air and workspace.ensure_coke_oven_gas().export_json() == kept_coke, "HP1f-2.2 the benches come back as saved " + str(loaded.get("error", "")))
	payload.erase("air_separation_json")
	payload.erase("coke_oven_gas_json")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "HP1f-2.2 a save without the benches loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_air_separation().get_state().get("bench") == null and workspace.ensure_coke_oven_gas().get_state().get("bench") == null, "HP1f-2.2 they start without a bench")
