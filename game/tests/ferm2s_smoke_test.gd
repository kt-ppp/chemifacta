extends "res://tests/sandbox_smoke_test.gd"
## FERM2-4 (docs/process/FERM2-screens.md): the 「医薬の実験」 and 「食品の実験」
## screens, the three works' screens, the markets' words, the incident's
## facility name, the two location studies and the map marks. Through the
## screens only: phenol goes to a crude acid and a melting point is taken;
## juice is limed; a refused step changes nothing; the benches survive a
## save and a save from before has none. With a directory as the first
## argument it saves docs/godot/ferm2s-*.png.

const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const HILLS := 3
const COMPOSITION_WORDS := ["含量", "組成"]

var regions: Node


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "FERM2S new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "FERM2S loan " + loan)
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await pharma_flow()
	await food_flow()
	save_flow()
	sandbox.research_time = false
	sentences()
	await works_flow()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("FERM2S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func shot(name: String) -> void:
	if capture_dir.is_empty() or DisplayServer.get_name() == "headless": return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ferm2s-" + name + ".png")) == OK, "FERM2S capture " + name)


func clean(node: Node, where: String) -> void:
	var text := met1c_text(node)
	for token in ["pf-", "pharma-", "food-", "ferm2_panel", "works.ferm2", "saved_text.", "RUST_", "TODO", "%s", "%d", "{", "null"]:
		check(not text.contains(token), "FERM2S %s shows no internal text %s" % [where, token])


func open_screen(entry: String, panel_name: String) -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, entry), "FERM2S %s opens from the menu" % entry)
	await frames()
	var panel: Control = current_scene.find_child(panel_name, true, false)
	check(panel != null, "FERM2S %s is there" % panel_name)
	return panel


func pick(view: Control, kind: String, key: String, id: String) -> void:
	var control: OptionButton = view.fields[kind][key]
	view.View.choose(control, id)
	check(control.selected >= 0 and str(view.View.value(control)) == id, "FERM2S %s.%s takes %s" % [kind, key, id])
	control.item_selected.emit(control.selected)


func lot_id(view: Control, tag: String, number: int) -> String:
	for item: Dictionary in view.lot_items:
		if str(item.tag) == tag and item.get("number") == number: return str(item.id)
	check(false, "FERM2S the bench holds %s %d" % [tag, number])
	return ""


## Runs one operation through the screen and passes the days to its result.
func work(view: Control, kind: String, what: String, key: String) -> bool:
	var response: Dictionary = view._run_op(kind) if kind != "test" else view._run_test()
	return await arrive(view, response, what, key)


func arrive(view: Control, response: Dictionary, what: String, key: String) -> bool:
	check(response.get("ok", false), "FERM2S %s is requested: %s" % [what, view.status.text])
	if not response.get("ok", false): return false
	var job: Dictionary = PanelWork.pending(key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "FERM2S %s is done today" % what)
	else:
		check(job.get("expected_day") != null, "FERM2S %s is pending" % what)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "FERM2S days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(key).is_empty(), "FERM2S %s has arrived" % what)
	return true


func pharma_flow() -> void:
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	var panel := await open_screen("OpenPharma", "PharmaPanel")
	if panel == null: return
	var view: Control = panel.view()
	var screen := met1c_text(panel)
	check(screen.contains(tr("ferm2_panel.description.pharma")), "FERM2S the pharma description")
	for note in ["ferm2_panel.note.spec", "ferm2_panel.note.no_effect", "ferm2_panel.note.vapours"]:
		check(screen.contains(tr(note)), "FERM2S the note " + note)
	for stock in ["phenol", "aniline", "glacial_acetic_acid", "acetic_anhydride", "methanol", "ethanol90", "acetone", "bleaching_powder"]:
		check(met1c_text(view.container_list).contains(tr("ferm2_panel.stock." + stock)), "FERM2S the shelf lists " + stock)
	for word in COMPOSITION_WORDS:
		check(not screen.contains(word), "FERM2S the screen names no " + word)
	for col in ["PharmaSamplesScroll", "PharmaOperationsScroll", "PharmaNotebookScroll"]:
		var scroll: Control = panel.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "FERM2S column fits: " + col)
	await shot("pharma-bench")

	# A refusal changes nothing (a low pressure) and reads as its sentence.
	var before: String = view.session.export_json()
	view.fields.carboxylate.phenol_kg.value = 9.41
	view.fields.carboxylate.naoh_kg.value = 4.0
	view.View.choose(view.fields.carboxylate.route, "schmitt")
	view.fields.carboxylate.pressure_atm.value = 1.0
	var refused: Dictionary = view._run_op("carboxylate")
	check(not refused.get("ok", false) and view.status.text == tr("ferm2_panel.refusal.pressure_too_low"), "FERM2S the low pressure is refused: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending("pharma").is_empty(), "FERM2S the refusal changed nothing")

	view.fields.carboxylate.pressure_atm.value = 5.0
	if not await work(view, "carboxylate", "the carboxylation", "pharma"): return
	var cake := lot_id(view, "carboxylate", 1)
	check(met1c_text(view.container_list).contains(tr("ferm2_panel.short.carboxylate")), "FERM2S the cake is named by the work that made it")
	pick(view, "acidify", "cake", cake)
	view.fields.acidify.acid_kg.value = 3.65
	check(await work(view, "acidify", "the acid", "pharma"), "FERM2S acidified")
	pick(view, "recrystallise", "crude", lot_id(view, "acidify", 1))
	check(await work(view, "recrystallise", "the recrystallisation", "pharma"), "FERM2S recrystallised")
	var results := met1c_text(view.results)
	check(results.contains(tr("ferm2_panel.op.recrystallise")), "FERM2S the result names the operation: " + results)
	clean(panel, "the pharma bench after work")
	# A test: the melting point of the recrystallised lot.
	view.View.choose(view.test_choice, "melting_point")
	view.View.choose(view.test_lot, lot_id(view, "recrystallise", 1))
	check(await arrive(view, view._run_test(), "the melting point", "pharma"), "FERM2S the melting point is taken")
	var shown := met1c_text(view.results)
	check(shown.contains(tr("ferm2_panel.reading.melting_point").split("%s")[0]), "FERM2S a melting point is read: " + shown)
	for word in ["サリチル酸ナトリウム", "純度"]:
		check(not shown.contains(word), "FERM2S the reading names no " + word)
	await shot("pharma-result")

	# The claim, the baseline and a prediction in ℃ (stored in kelvin).
	view.claim.text = "ferm2s melting point"
	check(view.create_claim().get("ok", false), "FERM2S the claim: " + view.status.text)
	view.role.select(0)
	check(view.link_evidence().get("ok", false), "FERM2S the baseline: " + view.status.text)
	view.predicted.value = 157.0
	await frames()
	check(view.predicted_label.text == tr("ferm2_panel.predict.melting") % "157.0", "FERM2S the prediction's words: " + view.predicted_label.text)
	check(view.predict().get("ok", false), "FERM2S the prediction: " + view.status.text)


func food_flow() -> void:
	var panel := await open_screen("OpenFood", "FoodPanel")
	if panel == null: return
	var view: Control = panel.view()
	check(met1c_text(panel).contains(tr("ferm2_panel.description.food")), "FERM2S the food description")
	for stock in ["diffusion_juice", "raw_sugar", "lime", "bone_char", "bicarbonate_crude", "bicarbonate_pure"]:
		check(met1c_text(view.container_list).contains(tr("ferm2_panel.stock." + stock)), "FERM2S the food shelf lists " + stock)
	check(not met1c_text(panel).contains(tr("ferm2_panel.note.vapours")), "FERM2S no vapour note on the food bench")
	pick(view, "defecate", "juice", "food-diffusion-juice")
	view.fields.defecate.juice_kg.value = 100.0
	view.fields.defecate.lime_kg.value = 1.5
	check(await work(view, "defecate", "the liming", "food"), "FERM2S limed")
	pick(view, "carbonate", "limed", lot_id(view, "defecate", 1))
	view.fields.carbonate.gas_kg.value = 0.83
	check(await work(view, "carbonate", "the carbonation", "food"), "FERM2S carbonated")
	# A refusal: a lower Brix than the liquor has.
	var before: String = view.session.export_json()
	pick(view, "evaporate", "liquor", lot_id(view, "carbonate", 1))
	view.fields.evaporate.target_brix_percent.value = 1.0
	var refused: Dictionary = view._run_op("evaporate")
	check(not refused.get("ok", false) and view.status.text != "", "FERM2S a Brix out of range is refused: " + view.status.text)
	check(view.session.export_json() == before, "FERM2S the refusal changed nothing")
	view.fields.evaporate.target_brix_percent.value = 55.0
	check(await work(view, "evaporate", "the boil", "food"), "FERM2S boiled")
	view.View.choose(view.test_choice, "brix")
	view.View.choose(view.test_lot, lot_id(view, "evaporate", 1))
	check(await arrive(view, view._run_test(), "the Brix", "food"), "FERM2S the Brix is taken")
	check(met1c_text(view.results).contains(tr("ferm2_panel.reading.brix").split("%s")[0]), "FERM2S a Brix is read")
	clean(panel, "the food bench")
	await shot("food-result")


func save_flow() -> void:
	var pharma_json: String = workspace.ensure_pharma_food("pharma").export_json()
	var food_json: String = workspace.ensure_pharma_food("food").export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "FERM2S the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "FERM2S the workspace loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_pharma_food("pharma").export_json() == pharma_json and workspace.ensure_pharma_food("food").export_json() == food_json, "FERM2S the benches are identical after reload")
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("pharma_json") and payload.erase("food_json"), "FERM2S the save holds both benches")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_pharma_food("pharma").get_state().get("bench") == null, "FERM2S a save without them loads with new benches")


func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [
		["pharma_works", "no_phenol", "works.resin.reason.no_phenol"],
		["pharma_works", "no_salicylic_acid", "works.ferm2.reason.no_salicylic_acid"],
		["pharma_works", "no_acetic_acid_feed", "works.ferm2.reason.no_acetic_acid_feed"],
		["solvent_works", "no_spirit", "works.ferm.reason.no_spirit"],
		["sugar_refinery", "no_sugar_syrup", "works.ferm.reason.no_sugar_syrup"],
	]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "FERM2S stopped %s %s" % [entry[0], entry[1]])
	for entry: Array in [["phenol", "works.ferm2.limit.phenol"], ["salicylic_acid", "works.ferm2.limit.salicylic_acid"], ["acetic_acid", "works.ferm2.limit.acetic_acid"]]:
		var lines: Array = panel_script.reason_lines({"kind": "pharma_works", "status": "running", "last": {"ferm": {"limit": entry[0]}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "FERM2S short day " + str(entry[0]))
	for ware in ["salicylic_acid", "aspirin", "acetanilide", "ether", "chloroform", "granulated_sugar"]:
		var shown: String = panel_script.error_text({"error": {"kind": "works", "code": "no_" + ware}})
		check(shown == tr("works.error.no_ware") % tr("works.item." + ware), "FERM2S the refusal of a sale of " + ware + ": " + shown)
	check(panel_script.error_text({"error": {"kind": "works", "code": "off_specification"}}) == tr("works.ferm2.error.off_specification"), "FERM2S the off-specification refusal")
	var inc_script: GDScript = load("res://scripts/incident_panel.gd")
	check(inc_script._facility_label({"region": 1, "kind": "solvent_works"}).contains(tr("works.name.solvent_works")), "FERM2S the solvent works' incident name")
	for kind in ["pharma_works", "solvent_works", "sugar_refinery"]:
		check(tr("works.legend").contains(tr("works.name." + kind)), "FERM2S the legend names " + kind)


func works_flow() -> void:
	regions.set_region(HILLS)
	check(sandbox.send_expedition(HILLS).get("ok", false), "FERM2S expedition to hills")
	check(W3.finish_expeditions(sandbox, [HILLS]), "FERM2S hills surveyed")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "FERM2S hills factory site")
	check(regions.set_region(HILLS).get("ok", false), "FERM2S show hills")
	regions.refresh_view()
	# The map's marks are in the bundled font and none repeats another's.
	await navigate("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	await frames()
	var legend: String = tr("works.legend")
	for glyph: String in ["◢", "◣", "◤"]:
		check(legend.contains(glyph) and map_view.get_theme_default_font().has_char(glyph.unicode_at(0)), "FERM2S the legend's glyph " + glyph)
		check(legend.count(glyph) == 1, "FERM2S the glyph %s is used once" % glyph)
	# The two location studies, unestimated before there is a source.
	for entry: Array in [["ferm_salicylic", "no_phenol_source", "location_study.ferm.unestimated_salicylic", "location_study.ferm.per_t_salicylic"], ["ferm_sugar", "no_syrup_source", "location_study.ferm.unestimated_sugar", "location_study.ferm.per_t_sugar"]]:
		await navigate("location_study")
		var study: Control = current_scene
		study.View.choose(study.route, str(entry[0]))
		study.route.item_selected.emit(study.route.selected)
		study.refresh()
		for _i in range(900):
			await process_frame
			if study._iron_ticket < 0 and not study.result.is_empty(): break
		await frames()
		var stage: Dictionary = study.result.get(study.stage_key, {})
		check(str(stage.get("unestimated_reason", "")) == str(entry[1]), "FERM2S %s is unestimated: %s" % [entry[0], str(stage.get("unestimated_reason", ""))])
		var shown := met1c_text(study)
		check(shown.contains(tr(str(entry[2]))), "FERM2S the reason's words for " + str(entry[0]))
		check(shown.contains(tr("location_study.build_controls." + str(entry[0]))), "FERM2S the route's name for " + str(entry[0]))
		clean(study, "the study " + str(entry[0]))
		await shot("study-" + str(entry[0]).trim_prefix("ferm_"))
	# The build form: each works' description, its choice and its size.
	await navigate("region_map")
	map_view = current_scene
	var works_form: VBoxContainer = map_view.works_panel if "works_panel" in map_view else null
	check(works_form != null, "FERM2S the build form")
	if works_form == null: return
	for entry: Array in [["pharma_works", "works.ferm2.description.pharma_works"], ["solvent_works", "works.ferm2.description.solvent_works"], ["sugar_refinery", "works.ferm2.description.sugar_refinery"]]:
		check(works_form.kind_choice.item_count > 0, "FERM2S the kinds are listed")
		var found := false
		for index in works_form.kind_choice.item_count:
			if works_form.kind_choice.get_item_metadata(index) == entry[0]:
				works_form.kind_choice.select(index)
				works_form.kind_choice.item_selected.emit(index)
				found = true
		check(found, "FERM2S the build form offers " + str(entry[0]))
		check(works_form.kind_note.text == tr(str(entry[1])), "FERM2S the description of " + str(entry[0]) + ": " + works_form.kind_note.text)
	clean(works_form, "the build form")
	await shot("works-form")
