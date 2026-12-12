extends "res://tests/n2d_smoke_test.gd"
## FERM1-3 (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」): the
## 「発酵と糖の実験」 screen through the UI only: three columns, notes,
## root juice extraction -> alcoholic fermentation -> beer still -> gravity /
## ethanol strength claim & verification, strain hypothesis vs measurement
## separation, qualitative phenomenon alerts, methanol test, save/restore, and
## determinism. With a directory argument, saves docs/godot/ferm13-bench-*.png.

const KEY := "fermentation"


func pass_marker() -> String:
	return "FERM13 PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	await ferm_bench()
	print("FERM13 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func f_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for _i in range(8): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ferm13-bench-" + name + ".png")) == OK, "capture " + name)


func f_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "ferm-", "ferm_panel.", "saved_text.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "rubber_panel."]:
		check(not text.contains(token), "FERM1-3 " + where + " shows no internal text " + token)


func f_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "FERM1-3 " + button + " can be pressed")
	if found != null: found.pressed.emit()


func f_pick(control: OptionButton, data: Variant, what: String) -> void:
	for i in control.item_count:
		if control.get_item_metadata(i) == data:
			control.select(i)
			control.item_selected.emit(i)
			return
	var offered: Array = []
	for i in control.item_count: offered.append(str(control.get_item_metadata(i)))
	check(false, "FERM1-3 " + what + " can be chosen: " + str(data) + " in " + str(offered))


func f_pick_tag(control: OptionButton, items: Array, tag: String, what: String) -> void:
	for idx in range(items.size() - 1, -1, -1):
		var item: Dictionary = items[idx]
		if str(item.get("tag", "")) == tag or str(item.get("name_code", "")) == tag:
			f_pick(control, str(item.id), what)
			return
	check(false, "FERM1-3 " + what + " has lot with tag " + tag)


func f_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "FERM1-3 " + what + " is requested: " + view.status.text)
	if not response.get("ok", false):
		view.clear_draft()
		return
	var job: Dictionary = PanelWork.pending(KEY)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "FERM1-3 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "FERM1-3 " + what + " is pending")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "FERM1-3 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(KEY).is_empty(), "FERM1-3 " + what + " has finished")


func f_refused(view: Control, key: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(not response.get("ok", false), "FERM1-3 " + what + " is refused")
	check(view.status.text == tr(key), "FERM1-3 " + what + " says why: " + view.status.text)
	view.clear_draft()


func f_prepare_spirit(view: Control, what: String) -> void:
	f_pick_tag(view.choices["extract_juice"], view.source_items, "root", "root for " + what)
	view.grams["extract_juice"].value = 2000.0
	view.grams["extract_water"].value = 0.0
	f_press(view, "FermQueueExtractJuice")
	await f_work(view, what + " juice")

	f_pick_tag(view.choices["ferment_alcohol"], view.source_items, "sweet_juice", "juice for " + what)
	view.grams["ferment_alcohol"].value = 1000.0
	f_pick(view.yeast_strain_choice, "brewing_1", "brewing_1")
	f_pick(view.temperatures["ferment_alcohol"], 27.5, "27.5 C")
	view.hours_spins["ferment_alcohol"].value = 96.0
	f_press(view, "FermQueueFermentAlcohol")
	await f_work(view, what + " ferment")

	f_pick_tag(view.choices["send_to_still"], view.source_items, "beer", "beer for " + what)
	view.grams["send_to_still"].value = 800.0
	f_press(view, "FermQueueStill")
	await f_work(view, what + " still")

	f_pick_tag(view.choices["test_lot"], view.source_items, "spirit", "spirit for " + what)
	f_press(view, "FermTestBalling")
	f_press(view, "FermTestMethanol")
	await f_work(view, what + " analysis")


func ferm_bench() -> void:
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	workspace.set("fermentation", null)
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenFermentation"), "FERM1-3 opens from lab bench menu")
	await frames()
	var panel: Control = bench.find_child("FermentationPanel", true, false)
	check(panel != null and panel.is_visible_in_tree(), "FERM1-3 panel is visible")
	if panel == null: return
	for col: String in ["FermSamplesScroll", "FermOperationsScroll", "FermNotebookScroll"]:
		var scroll: Control = panel.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "FERM1-3 column fits: " + col)
	check(panel.find_child("FermNoteHypotheses", true, false).text == tr("ferm_panel.note.hypotheses_split"), "FERM1-3 hypotheses split note")
	check(panel.find_child("FermNoteVapour", true, false).text == tr("ferm_panel.note.ethanol_flammable"), "FERM1-3 flammable note")
	check(panel.find_child("FermHypoHeading", true, false).text == tr("ferm_panel.strain.hypothesis_heading"), "FERM1-3 hypothesis heading")
	check(panel.find_child("FermMeasuredHeading", true, false).text == tr("ferm_panel.strain.measured_heading"), "FERM1-3 measured heading")
	f_clean(panel, "start")
	await f_capture("start")

	# Refusal check: methanol test on unfermented solid root refuses without mutating bench.
	f_pick(panel.choices["test_lot"], "ferm-root", "root kind refusal")
	f_press(panel, "FermTestMethanol")
	await f_refused(panel, "ferm_panel.refusal.kind", "methanol test on root")

	# 1. Extract juice -> alcoholic fermentation -> strip still -> Balling/gravity & methanol test.
	await f_prepare_spirit(panel, "first")
	var ethanol := n2d_reading(panel, "steps", "ferm-ethanol-fraction")
	check(ethanol > 0.05 and ethanol < 0.90, "FERM1-3 distilled spirit ethanol: %f" % ethanol)
	var batch_text := met1c_text(panel.results.find_child("FermBatch_0", true, false))
	check(batch_text.contains(tr("ferm_panel.reading.ethanol").get_slice("%s", 0)) and batch_text.contains(tr("ferm_panel.look.methanol_clear")), "FERM1-3 spirit batch shows ethanol and methanol clear: " + batch_text)
	f_clean(panel, "first-work")
	await panel._scroll_to_results()
	await f_capture("first-work")

	# 2. Claim & prediction & verification on ethanol strength through UI only.
	panel.select_target("ethanol")
	check(panel.target_choice.get_item_text(panel.target_choice.selected) == tr("ferm_panel.target.ethanol"), "FERM1-3 ethanol target chosen")
	n2d_claim(panel, "ferm13 ethanol strength")
	await n2d_predict(panel, ethanol * 100.0)
	check(panel.predicted_label.text == tr("ferm_panel.predict.ethanol") % ("%.1f" % panel.predicted.value), "FERM1-3 prediction wording: " + panel.predicted_label.text)
	await n2d_scroll(panel, "FermNotebookScroll", panel.study_column.predicted_label)
	await f_capture("prediction")

	# Repeat cleanly to reach Verified.
	await f_prepare_spirit(panel, "repeat")
	n2d_validate(panel)
	await n2d_stage(panel, "Verified", [], "ethanol strength repeated")
	await n2d_scroll(panel, "FermNotebookScroll", panel.study_line)
	f_clean(panel, "verified")
	await f_capture("verified")

	# 3. Strain hypotheses vs measurements separation + temperature/tar alerts + methanol spike.
	f_pick(panel.strain_select, "brewing_1", "select brewing_1")
	panel.hypo_sugars.text = "sucrose & glucose"
	panel.hypo_temp.text = "25-30 C"
	panel.hypo_methanol.text = "no"
	panel.hypo_tar.text = "sensitive"
	var h_res: Dictionary = panel.save_hypothesis()
	check(h_res.get("ok", false) and str(h_res.hypotheses.brewing_1.sugars) == "sucrose & glucose", "FERM1-3 hypothesis recorded")
	check(panel.measured_text.text.contains(tr("ferm_panel.strain.measured.max_ethanol").get_slice("%s", 0)), "FERM1-3 measured summary displays separately: " + panel.measured_text.text)

	f_pick_tag(panel.choices["ferment_alcohol"], panel.source_items, "sweet_juice", "hot ferment")
	panel.grams["ferment_alcohol"].value = 200.0
	f_pick(panel.yeast_strain_choice, "brewing_1", "hot brewing_1")
	f_pick(panel.temperatures["ferment_alcohol"], 42.0, "42 C")
	panel.hours_spins["ferment_alcohol"].value = 12.0
	f_press(panel, "FermQueueFermentAlcohol")
	f_pick(panel.choices["ferment_acetic"], "ferm-wood-vinegar", "tar poisoning test")
	panel.grams["ferment_acetic"].value = 200.0
	f_pick(panel.acetic_strain_choice, "fast_tower", "fast_tower")
	f_pick(panel.acetic_method_choice, "tower", "tower")
	f_pick(panel.temperatures["ferment_acetic"], 37.0, "37 C")
	panel.hours_spins["ferment_acetic"].value = 24.0
	f_press(panel, "FermQueueFermentAcetic")
	await f_work(panel, "alerts batch")
	var alert_text := met1c_text(panel.results.find_child("FermBatch_0", true, false))
	check(alert_text.contains(tr("ferm_panel.alert.temperature_high")) and alert_text.contains(tr("ferm_panel.alert.tar_poisoned")), "FERM1-3 alerts rendered: " + alert_text)
	await n2d_scroll(panel, "FermNotebookScroll", panel.strain_select)
	f_clean(panel, "alerts-and-strain")
	await f_capture("strain")

	# Mix wood spirit into spirit and verify methanol colour + refractometer detection.
	f_pick(panel.source_choice, "ferm-wood-spirit", "pour from wood spirit")
	var spirit_id := ""
	for item: Dictionary in panel.source_items:
		if str(item.get("tag", "")) == "spirit":
			spirit_id = str(item.id)
			break
	check(not spirit_id.is_empty(), "FERM1-3 has spirit container")
	f_pick(panel.pour_to, spirit_id, "pour into spirit")
	panel.pour_grams.value = 50.0
	f_press(panel, "FermPour")
	f_pick(panel.choices["test_lot"], spirit_id, "test spiked spirit")
	f_press(panel, "FermTestMethanol")
	await f_work(panel, "methanol spiked spirit")
	var spiked_text := met1c_text(panel.results.find_child("FermBatch_0", true, false))
	check(spiked_text.contains(tr("ferm_panel.look.methanol_violet")), "FERM1-3 methanol colour positive: " + spiked_text)

	# 4. Save, load, old-save compatibility (missing fermentation_json), and determinism.
	var kept: String = workspace.ensure_fermentation().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "FERM1-3 save workspace")
	check(f_payload().has("fermentation_json"), "FERM1-3 save holds fermentation_json")
	workspace.set("fermentation", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_fermentation().export_json() == kept, "FERM1-3 bench restores identically")

	var payload := f_payload()
	payload.erase("fermentation_json")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.fermentation == null, "FERM1-3 old save without fermentation_json loads with null bench")
	panel.get_parent().queue_free()
	await frames()

	# Determinism check on a fresh bench.
	var first_ethanol := ethanol
	workspace.set("fermentation", null)
	var again: Control = await n2d_open(KEY, "OpenFermentation", "FermentationPanel")
	await f_prepare_spirit(again, "determinism")
	var repeat_ethanol := n2d_reading(again, "steps", "ferm-ethanol-fraction")
	check(is_equal_approx(repeat_ethanol, first_ethanol), "FERM1-3 deterministic ethanol reading: %f vs %f" % [repeat_ethanol, first_ethanol])
	again.get_parent().queue_free()
	await frames()


func f_payload() -> Dictionary:
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	return JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
