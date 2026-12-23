extends "res://tests/sandbox_smoke_test.gd"
## HP1e-3 (docs/design/hp1e-nitric.md 「HP1e-3」): the 「硝酸」 tab of the acid
## and fertilizer screen, through the screens only: the retort, pouring acid
## until the hydrometer floats, a titration with its blank, a claim verified
## against it, ammonia oxidation and the towers, the refusals, the notebook
## records and a save. With a directory as the first argument it saves
## docs/godot/hp1e3-*.png.


func pass_marker() -> String:
	return "HP1E3 PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	await nitric()
	print("HP1E3 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func hp1e3_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("hp1e3-" + name + ".png")) == OK, "capture " + name)


func hp1e3_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "nitric-", "nitric_panel.", "salt_panel.", "elec_panel.", "soap_panel.", "saved_text.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "Nitric"]:
		check(not text.contains(token), "HP1e-3 " + where + " shows no internal text " + token)


func hp1e3_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "HP1e-3 " + button + " can be pressed")
	if found != null: found.pressed.emit()


func hp1e3_choose(view: Control, key: String, label: String, what: String) -> void:
	var control: OptionButton = view.choices[key]
	for i in control.item_count:
		if control.get_item_text(i) == label:
			control.select(i)
			control.item_selected.emit(i)
			return
	check(false, "HP1e-3 " + what + " can be chosen: " + label)


## Requests the drafted work and passes the days to its result.
func hp1e3_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "HP1e-3 " + what + " is requested " + view.status.text)
	if not response.get("ok", false): return
	var job: Dictionary = PanelWork.pending("nitric")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "HP1e-3 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "HP1e-3 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1e-3 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("nitric").is_empty(), "HP1e-3 " + what + " has arrived")


## The drafted work is refused with the sentence of `code`; the draft is
## cleared.
func hp1e3_refused(view: Control, code: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(not response.get("ok", false), "HP1e-3 " + what + " is refused")
	check(view.status.text == tr("nitric_panel.refusal." + code), "HP1e-3 " + what + " says why: " + view.status.text)
	view.clear_draft()


## The lines of the newest work's results.
func hp1e3_batch(view: Control) -> String:
	return met1c_text(view.results.find_child("NitricBatch_0", true, false))


## The first line of the newest work whose node name holds `fragment`, with
## (`blank` true) or without the blank tests' lines.
func hp1e3_find(view: Control, fragment: String, blank: bool = false) -> Label:
	var group: Node = view.results.find_child("NitricBatch_0", true, false)
	if group == null: return null
	var mark := tr("study_column.blank_line").get_slice("%s", 0)
	for child: Node in group.get_children():
		if str(child.name).contains(fragment) and (child as Label).text.begins_with(mark) == blank:
			return child as Label
	return null


func hp1e3_show(view: Control, target: Control, name: String) -> void:
	await view._scroll_to_results()
	if target != null: view._operations_scroll.ensure_control_visible(target)
	await hp1e3_capture(name)


## The newest work's derived value of `instrument` (blank tests not).
func hp1e3_value(view: Control, instrument: String) -> float:
	var found := -1.0
	for entry: Dictionary in view._bench().get("batches", [])[0].entries:
		if bool(entry.get("blank", false)): continue
		for reading: Dictionary in entry.readings:
			if str(reading.instrument) == instrument: found = float(reading.value)
	check(found >= 0.0, "HP1e-3 a reading of " + instrument)
	return found


func hp1e3_acid(number: int) -> String:
	return tr("nitric_panel.name.distillate") % number


func nitric() -> void:
	workspace.set("nitric", null)
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenFertilizer"), "HP1e-3 the acid and fertilizer screen opens from the menu")
	await frames()
	var panel: Control = bench.find_child("FertilizerPanel", true, false)
	check(panel != null, "HP1e-3 the panel is there")
	if panel == null: return
	var tab: Button = panel.find_child("TabNitric", true, false)
	check(tab != null and tab.text == tr("nitric_panel.tab"), "HP1e-3 the nitric switch")
	tab.pressed.emit()
	await frames()
	var view: Control = panel.find_child("NitricView", true, false)
	check(view != null and view.is_visible_in_tree(), "HP1e-3 the nitric tab opens")
	if view == null: return
	check(not panel._columns.visible and tab.button_pressed, "HP1e-3 the other tabs' columns are hidden")
	for column in ["NitricSamplesScroll", "NitricOperationsScroll", "NitricNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "HP1e-3 three columns on the screen: " + column)
	var toxic: Label = view.find_child("NitricToxicNote", true, false)
	check(toxic != null and toxic.text == tr("nitric_panel.note.toxic") and toxic.is_visible_in_tree(), "HP1e-3 the poison warning is shown")
	for index in range(1, 2):
		check((view.find_child("NitricNote_%d" % index, true, false) as Label).text == tr(view.NOTES[index - 1]), "HP1e-3 note %d" % index)
	var stock_names: Array = view.source_items.map(func(item: Dictionary): return str(item.name))
	check(stock_names == ["nitre", "sulfuric", "water", "soda_ash", "ammonia"].map(func(tag: String): return tr("nitric_panel.name." + tag)), "HP1e-3 the stocks in order: " + str(stock_names))
	for entry: Array in [["NitricRetort", "retort"], ["NitricOxidize", "oxidize"], ["NitricAbsorb", "absorb"], ["NitricSoda", "soda"], ["NitricVent", "vent"], ["NitricPour", "pour"], ["NitricTitrate", "titrate"], ["NitricHydrometer", "hydrometer"], ["NitricObserve", "observe"], ["NitricWeigh", "weigh"]]:
		var button: Button = view.find_child(entry[0], true, false) as Button
		check(button != null and button.text == tr("nitric_panel.op." + entry[1]), "HP1e-3 button " + entry[1])
	# HP1e-3.1: the cooling, the electric gauze's temperature (shown with the
	# check) and the pouring's headings.
	var gauze_row: Control = view.find_child("NitricGauzeRow", true, false)
	check(gauze_row != null and not gauze_row.visible, "HP1e-3 the gauze temperature waits for the electric gauze")
	check((view.find_child("NitricCoolingLabel", true, false) as Label).text == tr("nitric_panel.input.cooling") % 25, "HP1e-3 the cooling input")
	view.electric.button_pressed = true
	await frames()
	check(gauze_row.is_visible_in_tree() and not view.preheat_c.editable and (view.find_child("NitricGauzeTemperatureLabel", true, false) as Label).text == tr("nitric_panel.input.gauze") % 800, "HP1e-3 the electric gauze's temperature, no preheat")
	check(view.gauze_c.min_value == 750.0 and view.gauze_c.max_value == 850.0 and view.cooling_c.min_value == 5.0 and view.cooling_c.max_value == 40.0, "HP1e-3 the two temperatures' ranges")
	view._operations_scroll.ensure_control_visible(view.find_child("NitricOxidize", true, false))
	await hp1e3_capture("gauze")
	view.electric.button_pressed = false
	check(not gauze_row.visible and view.preheat_c.editable, "HP1e-3 the preheat again")
	for entry: Array in [["NitricPourFrom", "nitric_panel.input.pour_from"], ["NitricPourInto", "lab_bench.build_operations.option_2"]]:
		var heading: Label = view.find_child(entry[0] + "Label", true, false)
		check(heading != null and heading.text == tr(entry[1]), "HP1e-3 the pouring's heading " + str(entry[1]))
	view._operations_scroll.ensure_control_visible(view.find_child("NitricPour", true, false))
	await hp1e3_capture("pour-inputs")
	view._operations_scroll.scroll_vertical = 0
	# A gas jar cannot be weighed.
	var jar: int = view.source_choice.item_count - 1
	view.source_choice.select(jar)
	view.source_choice.item_selected.emit(jar)
	check(view.weigh_button.disabled, "HP1e-3 the ammonia holder cannot be weighed")
	view.source_choice.select(0)
	view.source_choice.item_selected.emit(0)
	check(not view.weigh_button.disabled, "HP1e-3 the nitre can be weighed")
	hp1e3_clean(view, "start")

	# Refusals before any work.
	view.ammonia_percent.value = 13.0
	hp1e3_press(view, "NitricOxidize")
	check(met1c_text(view.draft_rows).contains(tr("nitric_panel.input.ammonia") % "13"), "HP1e-3 the draft says the share: " + met1c_text(view.draft_rows))
	hp1e3_refused(view, "explosive_mixture", "13 % ammonia")
	view.ammonia_percent.value = 10.0
	view.pot_c.value = 300.0
	hp1e3_press(view, "NitricRetort")
	hp1e3_refused(view, "temperature_range", "a pot of 300 C")
	view.pot_c.value = 250.0

	# 1. A small retort; its distillate alone is too little for the hydrometer.
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	view.retort_nitre_g.value = 120.0
	view.retort_acid_g.value = 124.0
	hp1e3_press(view, "NitricRetort")
	check(view.draft_action(view._draft_steps()) == "nitric_retort", "HP1e-3 the retort names the work")
	var pending_job: Dictionary = view.request_draft()
	check(pending_job.get("ok", false), "HP1e-3 the retort is requested " + view.status.text)
	var job: Dictionary = PanelWork.pending("nitric")
	var work_name := tr("research_work.job.panel_name") % [tr("fertilizer_panel.title"), tr("nitric_panel.op.retort")]
	check(not job.is_empty(), "HP1e-3 the retort is pending")
	view.refresh()
	await frames()
	check((view.find_child("NitricRetort", true, false) as Button).disabled, "HP1e-3 the bench waits for its work")
	panel.select_tab("hcl")
	await frames()
	check(not (panel.find_child("GenerateHcl", true, false) as Button).disabled, "HP1e-3 the other tabs go on working")
	panel.select_tab("nitric")
	await frames()
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "HP1e-3 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending("nitric").is_empty(), "HP1e-3 the retort has arrived")
	check(RT2.usual_day(sandbox), "RT2 the usual working day again")
	check(hp1e3_batch(view).contains(work_name), "HP1e-3 the work's name: " + hp1e3_batch(view))
	check(hp1e3_batch(view).contains(tr("nitric_panel.place.retort_pot")) and hp1e3_batch(view).contains(hp1e3_acid(1)), "HP1e-3 the pot and the distillate: " + hp1e3_batch(view))
	check(met1c_text(view.records).contains(tr("saved_text.nitric.retort").format({"temperature": "250"})), "HP1e-3 the retort record: " + met1c_text(view.records))
	hp1e3_clean(view, "retort")
	await hp1e3_show(view, view.results.find_child("NitricBatchHeading_0", true, false), "retort")
	hp1e3_choose(view, "hydrometer", hp1e3_acid(1), "the distillate")
	hp1e3_press(view, "NitricHydrometer")
	hp1e3_refused(view, "sample_too_small", "a hydrometer in one small distillate")

	# 2. A second small retort poured into the first, and the hydrometer.
	hp1e3_press(view, "NitricRetort")
	hp1e3_choose(view, "pour_into", hp1e3_acid(1), "the receiver")
	hp1e3_press(view, "NitricPour")
	check(met1c_text(view.draft_rows).contains("%s → %s" % [tr("nitric_panel.name.distillate").replace("%d", "").strip_edges(), hp1e3_acid(1)]), "HP1e-3 the pour names both acids: " + met1c_text(view.draft_rows))
	hp1e3_choose(view, "hydrometer", hp1e3_acid(1), "the receiver")
	hp1e3_press(view, "NitricHydrometer")
	check(view.draft_action(view._draft_steps()) == "nitric_retort", "HP1e-3 the retort names the pouring work")
	await hp1e3_work(view, "the second retort, the pouring and the hydrometer")
	check(hp1e3_batch(view).contains("%s → %s" % [hp1e3_acid(2), hp1e3_acid(1)]), "HP1e-3 the pouring's line: " + hp1e3_batch(view))
	check(not view.source_items.any(func(item: Dictionary): return str(item.name) == hp1e3_acid(2)), "HP1e-3 the poured acid is gone")
	var gravity := hp1e3_value(view, "nitric-density-fraction")
	check(gravity > 0.8 and gravity < 0.95, "HP1e-3 the strength by gravity %.4f" % gravity)
	var density_line := hp1e3_find(view, "nitric_density_fraction")
	check(density_line != null and density_line.text.contains(tr("nitric_panel.value.density").get_slice("%s", 0).strip_edges()), "HP1e-3 the strength from the density")
	hp1e3_clean(view, "pouring")
	await hp1e3_show(view, view.results.find_child("NitricBatchHeading_0", true, false), "pour")

	# 3. A titration with its blank: the claim's baseline and the prediction.
	view.titrate_blank.button_pressed = true
	hp1e3_choose(view, "titrate", hp1e3_acid(1), "the receiver")
	hp1e3_press(view, "NitricTitrate")
	check(view.draft.size() == 2 and str(view.draft[1].kind) == "blank", "HP1e-3 the blank follows the titration")
	await hp1e3_work(view, "the titration and its blank")
	var titrated := hp1e3_value(view, "nitric-acid-fraction")
	check(absf(titrated - gravity) < 0.02, "HP1e-3 titration %.4f and gravity %.4f agree" % [titrated, gravity])
	check(hp1e3_find(view, "nitric_acid_fraction", true) != null, "HP1e-3 the blank's own line: " + hp1e3_batch(view))
	var burette_zero := {"instrument": "nitric-burette", "value": -4.0e-10, "resolution": 1.0e-8, "standard_uncertainty": 3.0e-8}
	check(not view.reading_line(burette_zero, "", null).contains("-0"), "HP1e-3 a noisy zero is not shown below zero: " + view.reading_line(burette_zero, "", null))
	check(met1c_text(view.records).contains(tr("saved_text.nitric.titrate")), "HP1e-3 the titration record")
	await hp1e3_show(view, hp1e3_find(view, "nitric_acid_fraction", true), "titration")
	view.claim.text = "hp1e3 retort acid"
	check(view.create_claim().get("ok", false), "HP1e-3 claim created " + view.status.text)
	check(str(view.evidence_source().get("rationale", "")) == SavedText.NITRIC_TITRATE and view.link_evidence().get("ok", false), "HP1e-3 the titration is the baseline " + view.status.text)
	view.predicted.value = snappedf(titrated * 100.0, 0.1)
	view.tolerance.value = 3.0
	check(view.predicted_label.text == tr("nitric_panel.predict") % ("%.1f" % view.predicted.value), "HP1e-3 the prediction's words: " + view.predicted_label.text)
	check(view.predict().get("ok", false), "HP1e-3 prediction registered " + view.status.text)

	# 4. A run of its own, titrated with its blank: verified.
	view.retort_nitre_g.value = 200.0
	view.retort_acid_g.value = 206.0
	hp1e3_press(view, "NitricRetort")
	view.titrate_g.value = 1.5
	hp1e3_choose(view, "titrate", tr("nitric_panel.name.distillate").replace("%d", "").strip_edges(), "the newest distillate")
	hp1e3_press(view, "NitricTitrate")
	await hp1e3_work(view, "the validating run")
	view.role.select(1)
	view.role.item_selected.emit(1)
	var control: OptionButton = view.study_column.control
	check(control.selected > 0 and control.get_item_text(control.selected).contains(tr("study_column.blank_line").get_slice("%s", 0).strip_edges()), "HP1e-3 the same run's blank is the control: " + control.get_item_text(control.selected))
	check(view.link_evidence().get("ok", false), "HP1e-3 validation linked " + view.status.text)
	var claim: Dictionary = view._claim()
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.get("id", 0))).get("assessment", {})
	check(str(assessed.get("stage", "")) == "Verified", "HP1e-3 the claim is verified: " + JSON.stringify(assessed))
	view.refresh()
	await frames()
	check(view.study_line.text.begins_with(str(view.View.STAGES.get("Verified", "?"))), "HP1e-3 the column shows the stage: " + view.study_line.text)
	var notebook_scroll: ScrollContainer = view.find_child("NitricNotebookScroll", true, false)
	await frames()
	notebook_scroll.ensure_control_visible(view.study_line)
	await hp1e3_capture("verified")
	hp1e3_clean(view, "verified")

	# 5. Ammonia over the electric gauze, the towers, the soda tower and
	# venting.
	view.electric.button_pressed = true
	view.gauze_c.value = 780.0
	view.cooling_c.value = 20.0
	hp1e3_press(view, "NitricOxidize")
	var electric_draft := met1c_text(view.draft_rows)
	check(electric_draft.contains(tr("nitric_panel.input.gauze") % 780) and electric_draft.contains(tr("nitric_panel.input.cooling") % 20), "HP1e-3 the draft says both temperatures: " + electric_draft)
	view.electric.button_pressed = false
	view.cooling_c.value = 25.0
	hp1e3_press(view, "NitricAbsorb")
	hp1e3_press(view, "NitricSoda")
	hp1e3_choose(view, "vent", tr("nitric_panel.name.washed").replace("%d", "").strip_edges(), "the washed gas")
	hp1e3_press(view, "NitricVent")
	check(view.draft_action(view._draft_steps()) == "nitric_oxidize", "HP1e-3 the oxidation names the work")
	await hp1e3_work(view, "the oxidation and the towers")
	check(hp1e3_batch(view).contains(tr("nitric_panel.place.gauze")) and hp1e3_batch(view).contains(tr("nitric_panel.place.water_jacket")), "HP1e-3 the gauze and the water: " + hp1e3_batch(view))
	check(met1c_text(view.records).contains(tr("saved_text.nitric.oxidation")), "HP1e-3 the oxidation record")
	var gauze_read := 0.0
	for entry: Dictionary in view._bench().get("batches", [])[0].entries:
		for reading: Dictionary in entry.readings:
			if str(reading.at) == "nitric-gauze": gauze_read = float(reading.value) - 273.15
	check(absf(gauze_read - 780.0) < 1.0, "HP1e-3 the gauze is held at the chosen temperature: %.2f" % gauze_read)
	hp1e3_clean(view, "oxidation")
	await hp1e3_show(view, view.results.find_child("NitricBatchHeading_0", true, false), "oxidation")
	# Looking at the gas of a second oxidation, then the tower acid.
	hp1e3_press(view, "NitricOxidize")
	check(met1c_text(view.draft_rows).contains(tr("nitric_panel.input.preheat") % 100), "HP1e-3 the preheated mixture")
	var observed := tr("nitric_panel.name.oxgas") % 2
	hp1e3_press(view, "NitricAbsorb")
	await hp1e3_work(view, "a second batch of tower acid")
	for label: String in [tr("nitric_panel.name.toweracid") % 2, tr("nitric_panel.name.tail") % 2]:
		var found := -1
		for i in view.source_choice.item_count:
			if view.source_choice.get_item_text(i) == label: found = i
		check(found >= 0, "HP1e-3 " + label + " is listed")
		if found < 0: continue
		view.source_choice.select(found)
		view.source_choice.item_selected.emit(found)
		hp1e3_press(view, "NitricObserve")
	check(not view.source_items.any(func(item: Dictionary): return str(item.name) == observed), "HP1e-3 the oxidized gas went into the towers")
	await hp1e3_work(view, "the looks")
	var seen_lines := hp1e3_batch(view)
	check(seen_lines.contains(tr("nitric_panel.seen.acid_no_fumes")) and (seen_lines.contains(tr("nitric_panel.seen.gas_brown")) or seen_lines.contains(tr("nitric_panel.seen.gas_colourless"))), "HP1e-3 what is seen: " + seen_lines)
	hp1e3_clean(view, "looks")
	# HP1e-3.1: titrations of the sulfuric acid and the nitre cake are named
	# by their sample.
	view.titrate_blank.button_pressed = false
	for entry: Array in [[tr("nitric_panel.name.sulfuric"), 1.0, "saved_text.nitric.sulfuric_titrate"], [tr("nitric_panel.name.cake") % 1, 3.0, "saved_text.nitric.cake_titrate"]]:
		view.titrate_g.value = entry[1]
		hp1e3_choose(view, "titrate", entry[0], str(entry[0]))
		hp1e3_press(view, "NitricTitrate")
		await hp1e3_work(view, "the titration of " + str(entry[0]))
		var newest: Dictionary = workspace.notebook.get_state().get("records", []).back()
		check(SavedText.display(newest.metadata.method) == tr(entry[2]) and met1c_text(view.records).contains(tr(entry[2])), "HP1e-3 the record is named " + tr(entry[2]) + ": " + str(newest.metadata.method))
	# The hydrometer alone: its record is named by it, and is the evidence.
	hp1e3_choose(view, "hydrometer", hp1e3_acid(1), "the receiver")
	hp1e3_press(view, "NitricHydrometer")
	await hp1e3_work(view, "the hydrometer alone")
	check(str(view.evidence_source().get("rationale", "")) == SavedText.NITRIC_HYDROMETER and met1c_text(view.records).contains(tr("saved_text.organic.gravity")), "HP1e-3 the hydrometer's record: " + met1c_text(view.records))

	# The notebook names the bench's containers and instruments; the organic
	# screen does not take the hydrometer's record for its own.
	var organic: GDScript = load("res://scripts/organic_panel.gd")
	var listed: Array = workspace.notebook.get_state().get("records", [])
	var gravity_records := listed.filter(func(record: Dictionary): return str(record.metadata.method) == SavedText.NITRIC_HYDROMETER or view.record_is_nitric(record))
	check(gravity_records.size() >= 5 and not gravity_records.any(func(record: Dictionary): return organic.record_is_organic(record)), "HP1e-3 the organic notebook keeps to its own records")
	await navigate("research_notebook")
	await frames()
	var shown := met1c_text(current_scene)
	check(not shown.contains("nitric-") and not shown.contains("Nitric"), "HP1e-3 the research notebook shows no internal names")

	# Save and load: the same bench. (The common start leaves pipes without
	# their units; a laboratory without them can be saved.)
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	var kept: String = workspace.ensure_nitric().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "HP1e-3 the game is saved")
	workspace.set("nitric", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_nitric().export_json() == kept, "HP1e-3 the nitric bench comes back as saved " + str(loaded.get("error", "")))
	# A save from before HP1e-3 has no nitric bench: it loads with a new one.
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("nitric_json"), "HP1e-3 the save holds the nitric bench")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "HP1e-3 a save without the bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_nitric().get_state().get("bench") == null, "HP1e-3 it starts with a new bench")
