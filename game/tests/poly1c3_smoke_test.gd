extends "res://tests/n2d_smoke_test.gd"
## POLY1c-3 (docs/design/pet1-petroleum-polymers.md 「POLY1c-3 の文言」): the
## 「樹脂」 tab of the polymer screen, through the screens only: the three
## columns, the notes, a phenolic resin condensed, cured and measured in one
## work, its claim predicted, made again and verified; the refusals; the
## saved bench. With a directory as the first argument it saves
## docs/godot/poly1c3-bench-*.png.

const KEY := "resin"


func pass_marker() -> String:
	return "POLY1C3 PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	await resin_bench()
	print("POLY1C3 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func p3_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(8): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("poly1c3-bench-" + name + ".png")) == OK, "capture " + name)


func p3_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "resin-", "resin_panel.", "polymer_panel.", "saved_text.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "Resin"]:
		check(not text.contains(token), "POLY1c-3 " + where + " shows no internal text " + token)


func p3_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "POLY1c-3 " + button + " can be pressed")
	if found != null: found.pressed.emit()


func p3_pick(control: OptionButton, data: Variant, what: String) -> void:
	for i in control.item_count:
		if control.get_item_metadata(i) == data:
			control.select(i)
			control.item_selected.emit(i)
			return
	var offered: Array = []
	for i in control.item_count: offered.append(str(control.get_item_metadata(i)))
	check(false, "POLY1c-3 " + what + " can be chosen: " + str(data) + " in " + str(offered))


func p3_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "POLY1c-3 " + what + " is requested " + view.status.text)
	if not response.get("ok", false):
		view.clear_draft()
		return
	var job: Dictionary = PanelWork.pending(KEY)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "POLY1c-3 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "POLY1c-3 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "POLY1c-3 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(KEY).is_empty(), "POLY1c-3 " + what + " has arrived")


func p3_refused(view: Control, code: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(not response.get("ok", false), "POLY1c-3 " + what + " is refused")
	check(view.status.text == tr("resin_panel.refusal." + code), "POLY1c-3 " + what + " says why: " + view.status.text)
	view.clear_draft()


## Condense, cure and measure the piece in one work.
func p3_sample(view: Control, what: String) -> void:
	p3_press(view, "ResinCondense")
	p3_press(view, "ResinCure")
	p3_press(view, "ResinMeasure")
	check(view.draft.size() == 3, "POLY1c-3 the draft holds the three steps: " + str(view.draft.size()))
	await p3_work(view, what)


func resin_bench() -> void:
	# The common start leaves pipes without their units; a laboratory without
	# them can be saved.
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	workspace.set("resin", null)
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenPolymer"), "POLY1c-3 the polymer screen opens from the menu")
	await frames()
	var panel: Control = bench.find_child("PolymerPanel", true, false)
	check(panel != null, "POLY1c-3 the panel is there")
	if panel == null: return
	var tab: Button = panel.find_child("TabPolymerResin", true, false)
	check(tab != null and tab.text == tr("polymer_panel.tab.resin"), "POLY1c-3 the resin switch")
	tab.pressed.emit()
	await frames()
	var view: Control = panel.views["resin"]
	check(view.is_visible_in_tree() and not panel.views["rubber"].visible, "POLY1c-3 the resin tab opens and the rubber tab is hidden")
	for column in ["ResinSamplesScroll", "ResinOperationsScroll", "ResinNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "POLY1c-3 three columns on the screen: " + column)
	var note: Label = view.find_child("ResinNoteToxic", true, false)
	check(note != null and note.text == tr("resin_panel.note.toxic"), "POLY1c-3 the toxic note")
	for entry: Array in [["ResinNoteConifer", "resin_panel.note.conifer"], ["ResinNoteCasein", "resin_panel.note.casein"], ["ResinNoteDensity", "resin_panel.note.density"]]:
		var shown: Label = view.find_child(entry[0], true, false)
		check(shown != null and shown.text == tr(entry[1]), "POLY1c-3 note " + str(entry[1]))
	for entry: Array in [["ResinDistill", "resin_panel.op.distill"], ["ResinOxidize", "resin_panel.op.oxidize"], ["ResinHexa", "resin_panel.op.hexa"], ["ResinCondense", "resin_panel.op.condense"], ["ResinCompound", "resin_panel.op.compound"], ["ResinCure", "resin_panel.op.cure"], ["ResinMilk", "resin_panel.op.milk"], ["ResinHarden", "resin_panel.op.harden"], ["ResinSolventTest", "resin_panel.op.solvent"], ["ResinHeatTest", "resin_panel.op.heat"], ["ResinMeasure", "resin_panel.op.measure"]]:
		var button: Button = view.find_child(entry[0], true, false) as Button
		check(button != null and button.text == tr(entry[1]), "POLY1c-3 button " + str(entry[1]))
	for old_button: String in ["ResinMeasure_absorption", "ResinMeasure_strength", "ResinMeasure_insulation"]:
		check(view.find_child(old_button, true, false) == null, "POLY1c-3 old measure button gone: " + old_button)
	check(view._scientific_text(1.0e11) == "1.00 × 10¹¹" and view._scientific_text(9.999e10) == "1.00 × 10¹¹" and view._scientific_text(5.0e10) == "5.00 × 10¹⁰" and view._scientific_text(1.0e9) == "1.00 × 10⁹", "POLY1c-3.1 large numbers as 1.00 × 10¹¹")
	var names: Array = view.source_items.map(func(item: Dictionary): return str(item.name))
	for key: String in ["resin_panel.material.wood_broadleaf", "resin_panel.material.wood_conifer", "resin_panel.material.methanol", "resin_panel.material.formalin", "resin_panel.material.formalin_20", "resin_panel.material.phenol", "resin_panel.material.hexa", "resin_panel.material.skim_milk", "resin_panel.material.acetic_acid"]:
		check(names.has(tr(key)), "POLY1c-3 the stock " + tr(key) + " is listed: " + str(names))
	for item: Dictionary in view.source_items:
		check(not str(item.tag) in view.HIDDEN, "POLY1c-3 what the bench uses by itself is not listed: " + str(item.tag))
	p3_clean(view, "start")
	await p3_capture("start")

	# Refusals before any work.
	# More phenol than the bench holds is refused.
	view.grams["condense"].value = view.grams["condense"].max_value
	p3_press(view, "ResinCondense")
	var short: Dictionary = view.request_draft()
	check(not short.get("ok", false), "POLY1c-3 more than the stock is refused: " + view.status.text)
	print("POLY1C3 refusal: ", view.status.text)
	view.clear_draft()
	view.grams["condense"].value = 100.0

	# 1. A resin condensed, cured and measured in one work.
	await p3_sample(view, "the first resin")
	var batch := met1c_text(view.results.find_child("ResinBatch_0", true, false))
	check(batch.contains(tr("resin_panel.op.condense")) and batch.contains(tr("resin_panel.op.cure")) and batch.contains(tr("resin_panel.op.measure")), "POLY1c-3 the work's operations: " + batch)
	var absorption := n2d_reading(view, "steps", "resin-water-absorption")
	check(absorption > 0.0 and absorption < 0.5, "POLY1c-3 the water taken up: %f" % absorption)
	var resistance := n2d_reading(view, "steps", "resin-electrometer")
	check(resistance >= 1.0e10, "POLY1c-3.1 surface resistance: %s Ohm" % str(resistance))
	var resistance_label: Label = null
	for child: Node in view.results.find_child("ResinBatch_0", true, false).find_children("*", "Label", true, false):
		if str(child.name).ends_with("_resin_electrometer"): resistance_label = child as Label
	check(resistance_label != null and resistance_label.text.contains(tr("resin_panel.reading.resistance").get_slice("%s", 0)) and resistance_label.text.contains(" × 10") and resistance_label.text.contains(" Ω") and not resistance_label.text.contains("±"), "POLY1c-3.1 surface resistance reading: " + (resistance_label.text if resistance_label != null else "null"))
	check(view.source_items.any(func(item: Dictionary): return str(item.tag) == "resin"), "POLY1c-3 the resin is listed")
	p3_clean(view, "first resin")
	await view._scroll_to_results()
	await p3_capture("first-work")

	# 2. The claim on the water it takes up, predicted.
	view.select_target("absorption")
	check(view.target_choice.get_item_text(view.target_choice.selected) == tr("resin_panel.target.absorption"), "POLY1c-3 the target's name")
	n2d_claim(view, "poly1c3 water taken up by the resin")
	await n2d_predict(view, absorption * 100.0)
	check(view.predicted_label.text == tr("resin_panel.predict.absorption") % ("%.2f" % view.predicted.value), "POLY1c-3 the prediction's words: " + view.predicted_label.text)
	await n2d_scroll(view, "ResinNotebookScroll", view.study_column.predicted_label)
	await p3_capture("prediction")

	# 3. Made again, with the same conditions: verified.
	await p3_sample(view, "the second resin")
	n2d_validate(view)
	await n2d_stage(view, "Verified", [], "a resin made again")
	await n2d_scroll(view, "ResinNotebookScroll", view.study_line)
	p3_clean(view, "verified")
	await p3_capture("verified")

	# 4. The strength and the density.
	p3_press(view, "ResinMeasure")
	await p3_work(view, "the strength")
	var tensile := n2d_reading(view, "steps", "resin-tensile-tester")
	check(tensile > 1.0e6, "POLY1c-3 the tensile strength: %f Pa" % tensile)
	var lines := met1c_text(view.results.find_child("ResinBatch_0", true, false))
	check(lines.contains(tr("resin_panel.reading.tensile").get_slice("%s", 0).strip_edges()), "POLY1c-3 the strength is read in MPa: " + lines)
	check(not lines.contains(tr("resin_panel.reading.gravity").get_slice("%s", 0)), "POLY1c-3 an unfilled resin has no density: " + lines.replace("\n", " | "))
	await view._scroll_to_results()
	await p3_capture("strength")

	# 5. A filled resin: the density is read.
	p3_press(view, "ResinCondense")
	p3_press(view, "ResinCompound")
	p3_press(view, "ResinCure")
	p3_press(view, "ResinMeasure")
	await p3_work(view, "a filled resin")
	var gravity := n2d_reading(view, "steps", "resin-density-meter")
	check(gravity > 1000.0, "POLY1c-3 a filled resin's density: %f" % gravity)
	p3_clean(view, "filled")

	# 6. Save and load: the same bench; a save without it starts without one;
	# the same conditions give the same readings.
	var kept: String = workspace.ensure_resin().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "POLY1c-3 the game is saved")
	check(p3_payload().has("resin_json"), "POLY1c-3 the save holds the resin bench")
	workspace.set("resin", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_resin().export_json() == kept, "POLY1c-3 the resin bench comes back as saved " + str(loaded.get("error", "")))
	var payload := p3_payload()
	payload.erase("resin_json")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "POLY1c-3 a save without the resin bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_resin().get_state().get("bench") == null, "POLY1c-3 it starts without a bench")
	panel.get_parent().queue_free()
	await frames()
	# The same work on a fresh bench reads the same (determinism).
	var first_reading := absorption
	workspace.set("resin", null)
	var again: Control = await n2d_open("resin", "OpenPolymer", "PolymerPanel")
	again.find_child("TabPolymerResin", true, false).pressed.emit()
	await frames()
	var repeat: Control = again.views["resin"]
	await p3_sample(repeat, "the same resin on a fresh bench")
	check(is_equal_approx(n2d_reading(repeat, "steps", "resin-water-absorption"), first_reading), "POLY1c-3 the same work reads the same: %f against %f" % [n2d_reading(repeat, "steps", "resin-water-absorption"), first_reading])
	again.get_parent().queue_free()
	await frames()


func p3_payload() -> Dictionary:
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	return JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
