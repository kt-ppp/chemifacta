extends "res://tests/n2d_smoke_test.gd"
## POLY1d-3 (docs/design/pet1-petroleum-polymers.md 「POLY1d-3 の文言」): the
## 「再生セルロース」 tab of the polymer screen, through the screens only: the
## three columns, the notes, a viscose rayon yarn made from the dissolving
## pulp (steeped, xanthated, ripened, spun and tested wet) in one work, its
## claim predicted, made again and verified; the refusals; the saved bench.
## With a directory as the first argument it saves docs/godot/poly1d3-bench-*.png.

const KEY := "cellulose"


func pass_marker() -> String:
	return "POLY1D3 PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var before := failures
	await rayon_bench()
	print("POLY1D3 flow %s (%d checks)" % ["ok" if failures == before else "FAILED", checks])


func p3_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(8): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("poly1d3-bench-" + name + ".png")) == OK, "capture " + name)


func p3_clean(view: Node, where: String) -> void:
	var text := met1c_text(view)
	for token in ["TODO", "cellulose-", "rayon_panel.", "polymer_panel.", "saved_text.", "auto:", "RUST_", "material.", "substance.", "%s", "%d", "{", "Rayon"]:
		check(not text.contains(token), "POLY1d-3 " + where + " shows no internal text " + token)


func p3_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "POLY1d-3 " + button + " can be pressed")
	if found != null: found.pressed.emit()


func p3_work(view: Control, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "POLY1d-3 " + what + " is requested " + view.status.text)
	if not response.get("ok", false):
		view.clear_draft()
		return
	var job: Dictionary = PanelWork.pending(KEY)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "POLY1d-3 " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "POLY1d-3 " + what + " is pending with its day")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "POLY1d-3 days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(KEY).is_empty(), "POLY1d-3 " + what + " has arrived")


func p3_refused(view: Control, text: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(not response.get("ok", false), "POLY1d-3 " + what + " is refused")
	check(view.status.text == text, "POLY1d-3 " + what + " says why: " + view.status.text)
	view.clear_draft()


func p3_pick(control: OptionButton, data: Variant, what: String) -> void:
	for i in control.item_count:
		if control.get_item_metadata(i) == data:
			control.select(i)
			control.item_selected.emit(i)
			return
	var offered: Array = []
	for i in control.item_count: offered.append(str(control.get_item_metadata(i)))
	check(false, "POLY1d-3 " + what + " can be chosen: " + str(data) + " in " + str(offered))


## Carbon disulfide, steep, xanthate, ripen, spin and test (dry or wet) in one work.
func p3_yarn(view: Control, what: String, wet: bool, ripen_hours: float = 40.0) -> void:
	p3_press(view, "RayonCs2Retort")
	p3_press(view, "RayonSteep")
	p3_press(view, "RayonXanthate")
	view.inputs.ripen_hours.value = ripen_hours
	p3_press(view, "RayonRipen")
	p3_press(view, "RayonSpinViscose")
	(view.inputs.wet as CheckBox).button_pressed = wet
	p3_press(view, "RayonTest")
	check(view.draft.size() == 6, "POLY1d-3 the draft holds the six steps: " + str(view.draft.size()))
	await p3_work(view, what)


func rayon_bench() -> void:
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	workspace.set("cellulose", null)
	await navigate("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenPolymer"), "POLY1d-3 the polymer screen opens from the menu")
	await frames()
	var panel: Control = bench.find_child("PolymerPanel", true, false)
	check(panel != null, "POLY1d-3 the panel is there")
	if panel == null: return
	var tab: Button = panel.find_child("TabPolymerCellulose", true, false)
	check(tab != null and tab.text == tr("polymer_panel.tab.cellulose"), "POLY1d-3 the cellulose switch")
	tab.pressed.emit()
	await frames()
	var view: Control = panel.views["cellulose"]
	check(view.is_visible_in_tree() and not panel.views["rubber"].visible and not panel.views["resin"].visible, "POLY1d-3 the cellulose tab opens and the others are hidden")
	for column in ["RayonSamplesScroll", "RayonOperationsScroll", "RayonNotebookScroll"]:
		var scroll: Control = view.find_child(column, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "POLY1d-3 three columns on the screen: " + column)
	for entry: Array in [["RayonNoteCs2", "rayon_panel.note.cs2"], ["RayonNoteCs2Xanthate", "rayon_panel.note.cs2"], ["RayonNoteCupra", "rayon_panel.note.cupra"]]:
		var shown: Label = view.find_child(entry[0], true, false)
		check(shown != null and shown.text == tr(entry[1]), "POLY1d-3 note " + str(entry[1]))
	check(tr("rayon_panel.note.cs2") == tr("works.cellulose.note_cs2"), "POLY1d-3 the carbon disulfide note is one text on both screens")
	for entry: Array in [["RayonCookSulfite", "rayon_panel.op.cook_sulfite"], ["RayonCookSoda", "rayon_panel.op.cook_soda"], ["RayonPurify", "rayon_panel.op.purify_pulp"], ["RayonCs2Retort", "rayon_panel.op.make_cs2_retort"], ["RayonCs2Electric", "rayon_panel.op.make_cs2_electric"], ["RayonSteep", "rayon_panel.op.steep_and_age"], ["RayonXanthate", "rayon_panel.op.xanthate"], ["RayonRipen", "rayon_panel.op.dissolve_and_ripen"], ["RayonSpinViscose", "rayon_panel.op.spin_viscose_rayon"], ["RayonCast", "rayon_panel.op.cast_cellophane"], ["RayonCupra", "rayon_panel.op.prepare_cuprammonium"], ["RayonSpinCupra", "rayon_panel.op.spin_cuprammonium"], ["RayonTest", "rayon_panel.op.test_properties"]]:
		var button: Button = view.find_child(entry[0], true, false) as Button
		check(button != null and button.text == tr(entry[1]), "POLY1d-3 button " + str(entry[1]))
	var names: Array = view.source_items.map(func(item: Dictionary): return str(item.name))
	check(names.size() == 4, "POLY1d-3 the four stocks are listed: " + str(names))
	for item: Dictionary in view.source_items:
		check(not str(item.tag) in view.HIDDEN, "POLY1d-3 what the bench uses by itself is not listed: " + str(item.tag))
	p3_clean(view, "start")
	await p3_capture("start")

	# Refusals before any work.
	view.grams["steep"].value = view.grams["steep"].max_value
	p3_press(view, "RayonSteep")
	var short: Dictionary = view.request_draft()
	check(not short.get("ok", false), "POLY1d-3 more than the stock is refused: " + view.status.text)
	print("POLY1D3 refusal: ", view.status.text)
	view.clear_draft()
	view.grams["steep"].value = 350.0

	# 1. A yarn from the dissolving pulp, tested dry.
	await p3_yarn(view, "the first yarn", false)
	var batch := met1c_text(view.results.find_child("RayonBatch_0", true, false))
	check(batch.contains(tr("rayon_panel.op.steep_and_age")) and batch.contains(tr("rayon_panel.op.spin_viscose_rayon")) and batch.contains(tr("rayon_panel.op.test_properties")), "POLY1d-3 the work's operations: " + batch)
	var dry := n2d_reading(view, "steps", "cellulose-tensile-tester")
	check(dry > 1.0e8 and dry < 1.0e9, "POLY1d-3 the dry strength is hundreds of MPa (the factor of 1000 corrected): %f Pa" % dry)
	var dry_gd: float = dry / view.PA_PER_G_DEN
	check(dry_gd > 0.8 and dry_gd < 4.0, "POLY1d-3 the dry strength in g/d: %f" % dry_gd)
	check(batch.contains(tr("rayon_panel.reading.dry").get_slice("%s", 0).strip_edges()), "POLY1d-3 the strength is read in g/d: " + batch)
	check(view.source_items.any(func(item: Dictionary): return str(item.tag) == "rayon"), "POLY1d-3 the yarn is listed")
	p3_clean(view, "first yarn")
	await view._scroll_to_results()
	await p3_capture("first-work")

	# 2. The claim on the wet strength: first the wet reading, then predicted.
	await p3_yarn(view, "a yarn tested wet", true)
	var wet := n2d_reading(view, "steps", "cellulose-wet-tensile-tester")
	check(wet > 0.0 and wet < dry, "POLY1d-3 the wet yarn is weaker than the dry one: %f against %f" % [wet, dry])
	var wet_gd: float = wet / view.PA_PER_G_DEN
	view.select_target("wet")
	check(view.target_choice.get_item_text(view.target_choice.selected) == tr("rayon_panel.target.wet"), "POLY1d-3 the target's name")
	n2d_claim(view, "poly1d3 wet strength of the viscose yarn")
	await n2d_predict(view, wet_gd)
	check(view.predicted_label.text.begins_with(tr("rayon_panel.predict.wet").get_slice("%s", 0)), "POLY1d-3 the prediction's words: " + view.predicted_label.text)
	await n2d_scroll(view, "RayonNotebookScroll", view.study_column.predicted_label)
	await p3_capture("prediction")

	# 3. Made again with the same conditions: verified by the screen alone.
	await p3_yarn(view, "the yarn made again", true)
	n2d_validate(view)
	await n2d_stage(view, "Verified", [], "a yarn made again")
	await n2d_scroll(view, "RayonNotebookScroll", view.study_line)
	p3_clean(view, "verified")
	await p3_capture("verified")

	# 4. An over-ripened dope gels and cannot be spun: the screen says why.
	p3_press(view, "RayonCs2Retort")
	p3_press(view, "RayonSteep")
	p3_press(view, "RayonXanthate")
	view.inputs.ripen_hours.value = view.inputs.ripen_hours.max_value
	p3_press(view, "RayonRipen")
	p3_press(view, "RayonSpinViscose")
	var gel: Dictionary = view.request_draft()
	if gel.get("ok", false):
		await frames()
		var job: Dictionary = PanelWork.pending(KEY)
		if not job.is_empty():
			sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day)))
			view.refresh()
			await frames()
		print("POLY1D3 long ripening: ", view.status.text)
	else:
		print("POLY1D3 long ripening refused: ", view.status.text)
		check(view.status.text == tr("rayon_panel.refusal.gel") or view.status.text == tr("rayon_panel.refusal.unripe"), "POLY1d-3 the over-ripened dope's reason: " + view.status.text)
	view.clear_draft()

	# 5. Save and load: the same bench; a save without it starts without one;
	# the same conditions give the same readings.
	var kept: String = workspace.ensure_cellulose().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "POLY1d-3 the game is saved")
	check(p3_payload().has("cellulose_json"), "POLY1d-3 the save holds the cellulose bench")
	workspace.set("cellulose", null)
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_cellulose().export_json() == kept, "POLY1d-3 the cellulose bench comes back as saved " + str(loaded.get("error", "")))
	var payload := p3_payload()
	payload.erase("cellulose_json")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "POLY1d-3 a save without the cellulose bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_cellulose().get_state().get("bench") == null, "POLY1d-3 it starts without a bench")
	panel.get_parent().queue_free()
	await frames()
	# The same work on a fresh bench reads the same (determinism).
	var first_reading := dry
	workspace.set("cellulose", null)
	var again: Control = await n2d_open("cellulose", "OpenPolymer", "PolymerPanel")
	again.find_child("TabPolymerCellulose", true, false).pressed.emit()
	await frames()
	var repeat: Control = again.views["cellulose"]
	await p3_yarn(repeat, "the same yarn on a fresh bench", false)
	var second_reading := n2d_reading(repeat, "steps", "cellulose-tensile-tester")
	check(is_equal_approx(second_reading, first_reading), "POLY1d-3 the same work reads the same: %f against %f" % [second_reading, first_reading])
	again.get_parent().queue_free()
	await frames()


func p3_payload() -> Dictionary:
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	return JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
