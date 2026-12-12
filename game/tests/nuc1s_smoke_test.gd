extends "res://tests/sandbox_smoke_test.gd"
## NUC1S / ELEC4S (docs/process/NUC1S.md): the radiation bench (the tab
## 「放射能」 of 「化学の実験」), the tab
## 「アルミニウム」 of the electricity screen, the works, markets and location
## studies of the nuclear and aluminium industries. ELEC4-5S
## (docs/process/ELEC4-5S.md): the tab 「電解の材料」, the anode works, the
## fluoride works and the potline's notes. Through the screens only.
## With a directory as the first argument it saves docs/godot/nuc1s-*.png and
## elec45s-*.png.

const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const HILLS := 3
const COAST := 2
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_CITY := Vector2(20000, 30000)
const URANINITE := Vector2(30000, 19750)

var regions: Node


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "NUC1S new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "NUC1S loan " + loan)
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	await radiation_flow()
	await aluminium_flow()
	await materials_flow()
	save_flow()
	sandbox.research_time = false
	await works_flow()
	sentences()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("NUC1S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


## Puts `node` at the top of the scrolling column it stands in (for captures).
func bring(parent: Node, node_name: String) -> void:
	if capture_dir.is_empty(): return
	var node: Control = parent.find_child(node_name, true, false)
	if node == null: return
	var above: Node = node.get_parent()
	while above != null and not above is ScrollContainer: above = above.get_parent()
	if above == null: return
	for index in range(4): await process_frame
	(above as ScrollContainer).scroll_vertical += int(node.global_position.y - (above as Control).global_position.y) - 8


func shot(name: String) -> void:
	if capture_dir.is_empty() or DisplayServer.get_name() == "headless": return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join(("" if name.begins_with("elec45s-") or name.begins_with("env2s-") else "nuc1s-") + name + ".png")) == OK, "NUC1S capture " + name)


func clean(node: Node, where: String) -> void:
	var text := met1c_text(node)
	for token in ["al-", "nuc-", "potm-", "potm_panel", "potm_", "works.pot", "TODO", "al_panel", "nuc_panel", "saved_text.", "works.nuc", "works.al", "RUST_", "%s", "%d", "{", "null"]:
		check(not text.contains(token), "NUC1S %s shows no internal text %s" % [where, token])


## Runs one button and passes the days to its result.
func work(view: Control, kind: String, key: String) -> bool:
	var response: Dictionary = view.run_step(kind)
	check(response.get("ok", false), "NUC1S %s is requested: %s" % [kind, view.status.text])
	if not response.get("ok", false): return false
	var job: Dictionary = PanelWork.pending(key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "NUC1S %s is done today" % kind)
	else:
		check(job.get("expected_day") != null, "NUC1S %s is pending" % kind)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "NUC1S days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(key).is_empty(), "NUC1S %s has arrived" % kind)
	return true


func choose(view: Control, choice: OptionButton, id: String) -> void:
	view.View.choose(choice, id)
	check(choice.selected >= 0 and str(view.View.value(choice)) == id, "NUC1S the choice takes " + id)


func refused(view: Control, kind: String, expected: String) -> void:
	var before: String = view.session.export_json()
	var response: Dictionary = view.run_step(kind)
	check(not response.get("ok", false) and view.status.text == expected, "NUC1S %s is refused: %s" % [kind, view.status.text])
	check(view.session.export_json() == before, "NUC1S the refusal changed nothing")


func radiation_flow() -> void:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenChemistry"), "NUC1S the chemistry screen opens")
	await frames()
	var chem: Control = current_scene.find_child("ChemPanel", true, false)
	check(chem != null and chem.find_child("TabRadiation", true, false) != null, "NUC1S the radiation tab")
	if chem == null: return
	(chem.find_child("TabRadiation", true, false) as Button).pressed.emit()
	await frames()
	var view: Control = chem.find_child("TabRadiationView", true, false)
	check(view != null and view.visible, "NUC1S the radiation bench is shown")
	if view == null: return
	var screen := met1c_text(view)
	for key in ["nuc_panel.description", "nuc_panel.note.random", "nuc_panel.note.geiger", "nuc_panel.note.background", "nuc_panel.exposure.title", "nuc_panel.exposure.note"]:
		check(screen.contains(tr(key)), "NUC1S the radiation bench shows " + key)
	for col in ["NucSamplesScroll", "NucOperationsScroll", "NucNotebookScroll"]:
		var scroll: Control = view.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "NUC1S column fits: " + col)

	view.inputs.thorium_mol.value = 0.001
	view.inputs.age_years.value = 100.0
	if not await work(view, "receive_thorium", "radiation"): return
	choose(view, view.sample_choice, "nuc-thorium-1")
	refused(view, "measure", tr("nuc_panel.refusal.not_equipped"))
	if not await work(view, "install", "radiation"): return
	check(met1c_text(view.detector_list).contains(tr("nuc_panel.detector.geiger_counter")), "NUC1S the counter is set up")
	view.inputs.seconds.value = 600.0
	if not await work(view, "background", "radiation"): return
	if not await work(view, "measure", "radiation"): return
	var results := met1c_text(view.results)
	for key in ["nuc_panel.reading.value", "nuc_panel.reading.counts", "nuc_panel.reading.net"]:
		check(results.contains(tr(key).split("%")[0]), "NUC1S the reading shows " + key + ": " + results)
	view.element_checks["Th"].button_pressed = true
	view.element_checks["Ac"].button_pressed = true
	if not await work(view, "separate", "radiation"): return
	choose(view, view.sample_choice, "nuc-liquid-1")
	view.floor_check.button_pressed = true
	refused(view, "fit", tr("nuc_panel.refusal.points"))
	view.inputs.days.value = 3.0
	for count in range(7):
		if not await work(view, "wait", "radiation"): return
		choose(view, view.sample_choice, "nuc-liquid-1")
		if not await work(view, "measure", "radiation"): return
	choose(view, view.sample_choice, "nuc-liquid-1")
	if not await work(view, "fit", "radiation"): return
	var fitted := met1c_text(view.results)
	var day_line: String = view.reading_line({"unit": "Second", "value": 4.0 * 86400.0, "standard_uncertainty": 1206.0})
	check(day_line.ends_with(tr("nuc_panel.input.days") % "0.014"), "NUC1S the half-life and its uncertainty share a unit: " + day_line)
	for key in ["nuc_panel.reading.half_life", "nuc_panel.reading.chi2", "nuc_panel.reading.used"]:
		check(fitted.contains(tr(key).split("%")[0]), "NUC1S the fit shows " + key + ": " + fitted)
	var exposure := met1c_text(view.exposure_box)
	for key in ["nuc_panel.exposure.experimenter", "nuc_panel.exposure.bench", "nuc_panel.exposure.note"]:
		check(exposure.contains(tr(key)), "NUC1S the exposure record shows " + key)
	check(exposure.contains(tr("nuc_panel.exposure.year").split("%")[0]), "NUC1S the year's total")
	clean(view, "the radiation bench")
	await shot("radiation-fit")

	view.select_target("half_life")
	view.study_column.claim.text = "nuc1s half-life"
	check(view.study_column.create_claim().get("ok", false), "NUC1S the claim: " + view.status.text)
	view.study_column.role.select(0)
	check(view.study_column.link_evidence().get("ok", false), "NUC1S the baseline: " + view.status.text)
	view.study_column.predicted.value = 3.6
	await frames()
	check(view.study_column.predict().get("ok", false), "NUC1S the prediction: " + view.status.text)
	await shot("radiation-notebook")
	current_scene.get_node("ToolPanelLayer").queue_free()
	await frames()


func aluminium_flow() -> void:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenElectro"), "NUC1S the electricity screen opens")
	await frames()
	var panel: Control = current_scene.get_node("ToolPanelLayer").panel
	panel.select_tab("aluminium")
	await frames()
	var view: Control = panel.aluminium
	check(view != null and view.visible, "NUC1S the aluminium tab")
	if view == null: return
	var screen := met1c_text(view)
	for key in ["al_panel.description", "al_panel.note.ratio", "al_panel.note.anode_effect", "al_panel.note.heating", "al_panel.note.fume"]:
		check(screen.contains(tr(key)), "NUC1S the aluminium tab shows " + key)
	for col in ["AlSamplesScroll", "AlOperationsScroll", "AlNotebookScroll"]:
		var scroll: Control = view.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "NUC1S column fits: " + col)

	if not await work(view, "prepare_bath", "aluminium"): return
	view.inputs.bath_kg.value = 90.0
	refused(view, "assemble", tr("elec_panel.refusal.short"))
	view.inputs.bath_kg.value = 6.2
	if not await work(view, "assemble", "aluminium"): return
	if not await work(view, "heat", "aluminium"): return
	if not await work(view, "run", "aluminium"): return
	var results := met1c_text(view.results)
	for key in ["al_panel.reading.voltage", "al_panel.reading.current"]:
		check(results.contains(tr(key).split("%")[0]), "NUC1S the run reads " + key + ": " + results)
	if not await work(view, "observe_cell", "aluminium"): return
	check(met1c_text(view.results).contains(tr("al_panel.look.glowing_molten")), "NUC1S the molten bath is seen")
	if not await work(view, "sample", "aluminium"): return
	if not await work(view, "assay_alumina", "aluminium"): return
	var assay := met1c_text(view.results)
	for key in ["al_panel.reading.alumina", "al_panel.reading.ratio"]:
		check(assay.contains(tr(key).split("%")[0]), "NUC1S the assay reads " + key + ": " + assay)
	if not await work(view, "tap", "aluminium"): return
	check(met1c_text(view.container_list).contains(tr("al_panel.material.aluminium")), "NUC1S the tapped metal is listed")
	clean(view, "the aluminium tab")
	await shot("aluminium-result")

	view.select_target("ratio")
	view.study_column.claim.text = "nuc1s ratio"
	check(view.study_column.create_claim().get("ok", false), "NUC1S the claim: " + view.status.text)
	view.study_column.role.select(0)
	check(view.study_column.link_evidence().get("ok", false), "NUC1S the baseline: " + view.status.text)
	view.study_column.predicted.value = 2.4
	await frames()
	check(view.study_column.predict().get("ok", false), "NUC1S the prediction: " + view.status.text)
	current_scene.get_node("ToolPanelLayer").queue_free()
	await frames()


func materials_flow() -> void:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenElectro"), "ELEC4-5S the electricity screen opens")
	await frames()
	var panel: Control = current_scene.get_node("ToolPanelLayer").panel
	panel.select_tab("pot-materials")
	await frames()
	var view: Control = panel.pot_materials
	check(view != null and view.visible and panel.tab_pot_materials.text == tr("potm_panel.tab"), "ELEC4-5S the tab")
	if view == null: return
	var screen := met1c_text(view)
	for key in ["potm_panel.description", "potm_panel.note.underbaked", "potm_panel.note.ash", "potm_panel.warning.hydrofluoric"]:
		check(screen.contains(tr(key)), "ELEC4-5S the tab shows " + key)
	for col in ["PotmSamplesScroll", "PotmOperationsScroll", "PotmNotebookScroll"]:
		var scroll: Control = view.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "ELEC4-5S column fits: " + col)
	for reagent in ["petroleum_coke", "oven_coke", "pitch", "fluorspar", "sulfuric_acid", "water", "alumina", "soda_ash"]:
		check(met1c_text(view.container_list).contains(tr("potm_panel.material." + reagent)), "ELEC4-5S the reagent " + reagent)
	await shot("elec45s-materials-start")
	await bring(view, "PotmHazardAcid")
	await shot("elec45s-materials-warning")

	choose(view, view.coke_choice, "potm-oven-coke")
	view.inputs.calcine_kg.value = 90.0
	refused(view, "calcine", tr("elec_panel.refusal.short"))
	view.inputs.calcine_kg.value = 1.0
	if not await work(view, "calcine", "pot-materials"): return
	if not await work(view, "mix", "pot-materials"): return
	view.inputs.bake_c.value = 600.0
	if not await work(view, "bake", "pot-materials"): return
	choose(view, view.look_choice, "potm-anode-1")
	if not await work(view, "observe", "pot-materials"): return
	var underbaked := met1c_text(view.results)
	check(underbaked.contains(tr("potm_panel.look.underbaked_block")) and underbaked.contains(tr("potm_panel.look.underbaked_note")), "ELEC4-5S the under-baked block is said: " + underbaked)
	choose(view, view.block_choice, "potm-anode-1")
	view.inputs.bake_c.value = 1200.0
	if not await work(view, "bake", "pot-materials"): return
	check(not met1c_text(view.results.get_child(1)).contains("%"), "ELEC4-5S no composition before the analysis")
	choose(view, view.carbon_choice, "potm-anode-2")
	if not await work(view, "assay_carbon", "pot-materials"): return
	var carbon := met1c_text(view.results)
	for key in ["potm_panel.reading.ash", "potm_panel.reading.sulfur", "potm_panel.reading.volatile"]:
		check(carbon.contains(tr(key).split("%")[0]), "ELEC4-5S the analysis reads " + key + ": " + carbon)
	await shot("elec45s-materials-anode")

	var warning := tr("potm_panel.warning.hydrofluoric")
	if not await work(view, "make_acid", "pot-materials"): return
	check(met1c_text(view.results).contains(warning), "ELEC4-5S the acid's warning")
	if not await work(view, "assay_acid", "pot-materials"): return
	check(met1c_text(view.results).contains(tr("potm_panel.reading.hydrofluoric").split("%")[0]), "ELEC4-5S the acid is analysed")
	if not await work(view, "precipitate", "pot-materials"): return
	choose(view, view.solid_choice, "potm-cryolite-1")
	if not await work(view, "assay_solid", "pot-materials"): return
	if not await work(view, "fluorinate", "pot-materials"): return
	choose(view, view.look_choice, "potm-fluoride-1")
	if not await work(view, "observe", "pot-materials"): return
	check(met1c_text(view.results).contains(tr("potm_panel.look.aluminium_fluoride")), "ELEC4-5S the white powder is seen")
	choose(view, view.solid_choice, "potm-fluoride-1")
	if not await work(view, "assay_solid", "pot-materials"): return
	var solid := met1c_text(view.results)
	var absent: String = view.reading_line({"instrument": "potm-assay-cryolite", "value": -0.003, "standard_uncertainty": 0.002})
	check(absent.begins_with(tr("potm_panel.instrument.cryolite")) and not absent.contains("-0"), "ELEC4-5S nothing found is not a negative share: " + absent)
	for key in ["potm_panel.reading.cryolite", "potm_panel.reading.aluminium_fluoride", "potm_panel.reading.alumina"]:
		check(solid.contains(tr(key).split("%")[0]), "ELEC4-5S the analysis reads " + key + ": " + solid)
	var listed := met1c_text(view.records)
	for key in ["saved_text.pot_materials.aluminium_fluoride", "saved_text.pot_materials.fluoride_assay"]:
		check(listed.contains(tr(key)), "ELEC4-5S the notebook names " + key + ": " + listed.left(400))
	clean(view, "the materials tab")
	await shot("elec45s-materials-fluoride")

	view.select_target("aluminium_fluoride")
	view.study_column.claim.text = "elec45s aluminium fluoride"
	check(view.study_column.create_claim().get("ok", false), "ELEC4-5S the claim: " + view.status.text)
	view.study_column.role.select(0)
	check(view.study_column.link_evidence().get("ok", false), "ELEC4-5S the baseline: " + view.status.text)
	view.study_column.predicted.value = 90.0
	await frames()
	check(view.study_column.predict().get("ok", false), "ELEC4-5S the prediction: " + view.status.text)
	current_scene.get_node("ToolPanelLayer").queue_free()
	await frames()


func save_flow() -> void:
	var radiation_json: String = workspace.ensure_radiation().export_json()
	var aluminium_json: String = workspace.ensure_aluminium().export_json()
	var materials_json: String = workspace.ensure_pot_materials().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "NUC1S the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "NUC1S the workspace loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_radiation().export_json() == radiation_json and workspace.ensure_aluminium().export_json() == aluminium_json and workspace.ensure_pot_materials().export_json() == materials_json, "NUC1S the benches are identical after reload")
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("radiation_json") and payload.erase("aluminium_json") and payload.erase("pot_materials_json"), "NUC1S the save holds the benches")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_radiation().get_state().get("bench") == null and workspace.ensure_pot_materials().get_state().get("bench") == null, "NUC1S a save without them loads with new benches")


# --- the works ---------------------------------------------------------------

func study_of(route: String) -> Control:
	await navigate("location_study")
	var study: Control = current_scene
	study.View.choose(study.route, route)
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for _i in range(900):
		await process_frame
		if study._iron_ticket < 0 and not study.result.is_empty() and str(study.result.get(study.stage_key, {}).get("candidates", [{"route": ""}]).front().get("route", "") if not study.result.get(study.stage_key, {}).get("candidates", []).is_empty() else "") == route: break
	await frames()
	return study


func build(panel: VBoxContainer, kind: String) -> Dictionary:
	panel.View.choose(panel.kind_choice, kind)
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	await frames()
	check(str(panel.View.value(panel.kind_choice)) == kind, "NUC1S the build form offers " + kind)
	return panel.build()


func press(parent: Node, name: String) -> bool:
	var button: Button = parent.find_child(name, true, false)
	check(button != null, "NUC1S the button " + name)
	if button == null: return false
	button.pressed.emit()
	return true


func works_read() -> Dictionary:
	return sandbox.session.call("works_in", regions.session, HILLS)


func works_of(id: int) -> Dictionary:
	for w: Dictionary in works_read().get("works", []):
		if int(w.works_id) == id: return w
	return {}


func works_flow() -> void:
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(HILLS).get("ok", false), "NUC1S an expedition to the hills")
	check(W3.finish_expeditions(sandbox, [HILLS]), "NUC1S the hills are surveyed")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "NUC1S a factory site")
	check(regions.set_region(HILLS).get("ok", false), "NUC1S the hills are shown")
	var due := 0
	for at: Vector2 in [URANINITE, HILLS_COAL]:
		var survey: Dictionary = regions.survey(at)
		check(survey.get("ok", false), "NUC1S a survey at %s %s" % [at, JSON.stringify(survey)])
		due = maxi(due, int(survey.get("due_day", 0)))
	check(W2.advance_until(sandbox, due + 1), "NUC1S the reports arrive")
	regions.refresh_view()
	var mines: Array = []
	for at: Vector2 in [URANINITE, HILLS_COAL]:
		var site: Dictionary = session.call("mine_site_in", regions.session, HILLS, int(at.x), int(at.y))
		check(site.get("ok", false), "NUC1S the deposit at %s %s" % [at, JSON.stringify(site.get("error", {}))])
		if not site.get("ok", false): continue
		var mine: Dictionary = session.call("build_mine_in", regions.session, HILLS, int(site.deposit_id), 12.0 if at == URANINITE else 2.0)
		check(mine.get("ok", false), "NUC1S a mine %s" % JSON.stringify(mine.get("error", {})))
		if not mine.get("ok", false): continue
		mines.append(int(mine.mine_id))
		session.call("set_mine_output_in", regions.session, HILLS, int(mine.mine_id), "lots")
	check(sandbox.advance_days(3).get("ok", false), "NUC1S days of digging")
	for id: int in mines: session.call("move_mine_yard_in", regions.session, HILLS, id)

	# The location studies.
	for route: String in ["nuc_uranium_works", "nuc_radium_room"]:
		var study := await study_of(route)
		var shown := met1c_text(study)
		check(study.notice.text == tr("location_study.build_ui.notice_nuc"), "NUC1S the band of " + route)
		check(study.selected().has("total_cost_per_t"), "NUC1S %s has an estimate: %s" % [route, JSON.stringify(study.selected()).left(300)])
		check(study.energy.text == tr("location_study.nuc.note"), "NUC1S the study's note: " + study.energy.text)
		check(study.chart.names.has(tr("location_study.nuc.cost.disposal")), "NUC1S the band has the disposal")
		var parts := 0.0
		for code: String in study.chart.groups: parts += float(study.chart.groups[code])
		check(absf(parts - float(study.chart.total)) < 0.001 * float(study.chart.total), "NUC1S the rows add up to the total")
		clean(study, "the study " + route)
		check(not shown.contains("U3O8") and not shown.contains("Ra-226"), "NUC1S the study names no nuclide")
	await shot("study-uranium")
	var al_study := await study_of("aluminium")
	check(al_study.notice.text == tr("location_study.build_ui.notice_aluminium"), "NUC1S the aluminium band")
	check(al_study.aluminium_build_button.visible and al_study.aluminium_build_button.text == tr("location_study.al.button"), "NUC1S the aluminium build button")
	clean(al_study, "the aluminium study")
	await shot("study-aluminium")
	check(al_study.selected().has("total_cost_per_t"), "NUC1S a steam site has a cost: " + JSON.stringify(al_study.selected()).left(300))
	check(al_study.energy.text == tr("location_study.al.note"), "NUC1S the aluminium note: " + al_study.energy.text)
	check(sandbox.send_expedition(COAST).get("ok", false), "NUC1S an expedition to the coast")
	check(W3.finish_expeditions(sandbox, [COAST]), "NUC1S the coast is surveyed")
	check(sandbox.establish_base(COAST, "factory_site").get("ok", false), "NUC1S a coast factory site")
	check(regions.set_region(COAST).get("ok", false), "NUC1S the coast is shown")
	regions.refresh_view()
	al_study = await study_of("aluminium")
	al_study.View.choose(al_study.elec_power, "water")
	al_study.elec_power.item_selected.emit(al_study.elec_power.selected)
	al_study.refresh()
	for _i in range(900):
		await process_frame
		if al_study._iron_ticket < 0 and al_study.selected().has("total_cost_per_t"): break
	await frames()
	# A wheel's cost follows the river's flow of the day: in a dry spell there
	# is none, and the study says so.
	var wheel_key: String = al_study.power_unestimated_key(al_study.selected(), "location_study.al.unestimated")
	check(al_study.selected().has("total_cost_per_t") or al_study.recovery_note.text == tr(wheel_key), "NUC1S a wheel site's cost or its reason: " + al_study.recovery_note.text)
	# The river too low today is said apart from a want of survey.
	var dry := {"unestimated": true, "low_water": true}
	al_study._render_recovery_note(al_study.result.get(al_study.stage_key, {}), dry)
	check(al_study.recovery_note.text == tr("location_study.wheel.low_water"), "NUC1S the low river's own words: " + al_study.recovery_note.text)
	al_study._render_recovery_note(al_study.result.get(al_study.stage_key, {}), al_study.selected())
	await shot("study-aluminium-water")
	var smelter_at := Vector2(float(al_study.selected().get("x_m", 0.0)), float(al_study.selected().get("z_m", 0.0)))
	check(regions.set_region(HILLS).get("ok", false), "NUC1S the hills again")
	regions.refresh_view()

	# The build forms.
	await navigate("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	map_view.select_position(HILLS_CITY)
	await frames()
	var panel: VBoxContainer = map_view.works_panel
	var ids := {}
	for kind: String in ["uranium_works", "radium_room", "monazite_works"]:
		var built := await build(panel, kind)
		check(built.get("ok", false), "NUC1S %s is built: %s" % [kind, panel.quote_error.text])
		check(panel.kind_note.text == tr(panel.KIND_DESCRIPTION_KEYS[kind]), "NUC1S the description of " + kind)
		if built.get("ok", false): ids[kind] = int(built.works_id)
	panel.View.choose(panel.kind_choice, "alumina_works")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	await frames()
	check(panel.alumina_box.visible and panel.find_child("WorksFormAluminaDigestion", true, false) != null, "NUC1S the alumina works' inputs")
	await bring(panel, "WorksKindNote")
	await shot("works-form-alumina")
	# ELEC4-5S: the anode works and the fluoride works.
	for kind: String in ["anode_works", "fluoride_works"]:
		map_view.select_position(HILLS_CITY + Vector2(-4000.0 if kind == "anode_works" else 4000.0, 5000.0))
		await frames()
		panel.View.choose(panel.kind_choice, kind)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await frames()
		check((panel.pot_boxes[kind] as Control).visible and panel.kind_note.text == tr("works.pot.description." + kind), "ELEC4-5S the form of " + kind)
		if kind == "fluoride_works":
			var make: OptionButton = panel.pot_forms[kind].make
			panel.View.choose(make, "aluminium_fluoride")
			make.item_selected.emit(make.selected)
			await frames()
			check(panel.find_child("WorksFormPot_fluoride_worksTube", true, false).is_visible_in_tree(), "ELEC4-5S the tube's temperature")
		await bring(panel, "WorksKindNote")
		await shot("elec45s-form-" + kind.replace("_", "-"))
		var built: Dictionary = panel.build()
		check(built.get("ok", false), "ELEC4-5S %s is built: %s" % [kind, panel.quote_error.text])
		if built.get("ok", false): ids[kind] = int(built.works.works_id)
	await shot("elec45s-works-map")
	# The aluminium works and its wheel stand where the study found water.
	check(regions.set_region(COAST).get("ok", false), "NUC1S the coast again")
	await navigate("region_map")
	map_view = current_scene
	map_view.set_mode("resources")
	map_view.select_position(smelter_at)
	await frames()
	panel = map_view.works_panel
	panel.View.choose(panel.kind_choice, "power_house")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	await frames()
	panel.View.choose(panel.power.engine, "water_wheel")
	panel.power.engine.item_selected.emit(panel.power.engine.selected)
	await frames()
	(panel.power.rating as SpinBox).value = 100.0
	await frames()
	var power: Dictionary = panel.build()
	check(power.get("ok", false), "NUC1S a water wheel: " + panel.quote_error.text)
	var aluminium := await build(panel, "aluminium_works")
	check(aluminium.get("ok", false), "NUC1S the aluminium works: " + panel.quote_error.text)
	if aluminium.get("ok", false): ids["aluminium_works"] = int(aluminium.works.works_id)
	for glyph: String in ["▶", "◀", "◌", "☗", "◥", "⊥", "✽"]:
		check(tr("works.legend").count(glyph) == 1 and map_view.get_theme_default_font().has_char(glyph.unicode_at(0)), "NUC1S the map's mark " + glyph)
	await shot("works-map")
	check(sandbox.advance_days(6).get("ok", false), "NUC1S the works run")
	for id: int in mines: session.call("move_mine_yard_in", regions.session, HILLS, id)
	check(sandbox.advance_days(3).get("ok", false), "NUC1S more days")

	check(regions.set_region(HILLS).get("ok", false), "NUC1S the hills for their works")
	await navigate("region_map")
	map_view = current_scene
	map_view.set_mode("resources")
	await frames()
	if ids.has("anode_works"): await anode_details(map_view, int(ids.anode_works))
	if ids.has("fluoride_works"): await fluoride_details(map_view, int(ids.fluoride_works))
	if ids.has("uranium_works"): await uranium_details(map_view, int(ids.uranium_works))
	if ids.has("uranium_works"): await radon_view(map_view)
	leak_incident_rows()
	if ids.has("aluminium_works"):
		var id := int(ids.aluminium_works)
		check(regions.set_region(COAST).get("ok", false), "NUC1S the coast for the aluminium")
		await navigate("region_map")
		map_view = current_scene
		map_view.set_mode("resources")
		await frames()
		map_view.inventory.select_factory(id)
		await frames()
		for node: String in ["WorksAlMetal", "WorksAlPower", "WorksAlAlumina", "WorksAlAnode", "WorksAlFume"]:
			check(map_view.inventory.find_child("%s_%d" % [node, id], true, false) != null, "NUC1S the aluminium reading " + node)
		for entry: Array in [["WorksAlNoteOwnGoods", "works.al.note.own_goods"], ["WorksAlNoteAnodeAsh", "works.al.note.anode_ash"]]:
			var note: Label = map_view.inventory.find_child("%s_%d" % [entry[0], id], true, false)
			check(note != null and note.text == tr(entry[1]) and not note.text.contains("%%"), "ELEC4-5S the potline's note " + entry[1])
		await bring(map_view.inventory, "WorksAlMetal_%d" % id)
		await shot("works-aluminium")
		await bring(map_view.inventory, "WorksAlNoteOwnGoods_%d" % id)
		await shot("elec45s-potline-notes")


func anode_details(map_view: Control, id: int) -> void:
	var inventory: Control = map_view.inventory
	inventory.select_factory(id)
	await frames()
	check(met1c_text(inventory).contains(tr("works.pot.reason.no_petroleum_coke")), "ELEC4-5S the anode works waits for coke")
	(inventory.find_child("WorksPot_%dBinder" % id, true, false) as SpinBox).value = 18.0
	press(inventory, "WorksPot_%dBinderApply" % id)
	await frames()
	check(int(works_of(id).pot_setting.binder_percent) == 18, "ELEC4-5S the pitch is set: " + JSON.stringify(works_of(id).pot_setting))
	var make: OptionButton = inventory.find_child("WorksPot_%dMake" % id, true, false)
	inventory.View.choose(make, "anode_oven_coke")
	make.item_selected.emit(make.selected)
	await frames()
	check(str(works_of(id).pot_setting.make) == "anode_oven_coke" and int(works_of(id).pot_setting.binder_percent) == 18, "ELEC4-5S the filler is set")
	inventory.select_factory(id)
	await frames()
	clean(inventory, "the anode works")
	await bring(inventory, "WorksPot_%dMake" % id)
	await shot("elec45s-works-anode")


func fluoride_details(map_view: Control, id: int) -> void:
	var inventory: Control = map_view.inventory
	inventory.select_factory(id)
	await frames()
	check(str(works_of(id).pot_setting.make) == "aluminium_fluoride", "ELEC4-5S the works makes the fluoride")
	for node: String in ["WorksPotFeed", "WorksPotUsed_fluorspar", "WorksPotUsed_sulfuric_acid", "WorksPotUsed_alumina", "WorksPotOut_aluminium_fluoride", "WorksPotReleased_fluoride_residue", "WorksPotReleased_fluoride_vent", "WorksPotSilver"]:
		check(inventory.find_child("%s_%d" % [node, id], true, false) != null, "ELEC4-5S the fluoride works shows " + node)
	(inventory.find_child("WorksPot_%dTube" % id, true, false) as SpinBox).value = 650.0
	press(inventory, "WorksPot_%dTubeApply" % id)
	await frames()
	check(int(works_of(id).pot_setting.tube_c) == 650, "ELEC4-5S the tubes are set")
	inventory.select_factory(id)
	await frames()
	await leak_safeguards(inventory, id)
	clean(inventory, "the fluoride works")
	await bring(inventory, "WorksPot_%dMake" % id)
	await shot("elec45s-works-fluoride")


## ENV2S 「漏れへの備え」 of the fluoride works: the two buys and what is shown after.
func leak_safeguards(inventory: Control, id: int) -> void:
	var Bar: GDScript = load("res://scripts/sandbox_bar.gd")
	var leak: Dictionary = works_of(id).get("leak_safety", {})
	check(not leak.is_empty() and not bool(leak.ventilation) and not bool(leak.sealing), "ENV2S a new fluoride works has none fitted: " + JSON.stringify(leak))
	if leak.is_empty(): return
	check(inventory.find_child("WorksLeakNote_%d" % id, true, false) != null, "ENV2S the note of the safeguards")
	await bring(inventory, "WorksLeakVentilationBtn_%d" % id)
	await shot("env2s-leak-before")
	for entry: Array in [["ventilation", "WorksLeakVentilation"], ["sealing", "WorksLeakSealing"]]:
		var button: Button = inventory.find_child("%sBtn_%d" % [entry[1], id], true, false)
		check(button != null and button.text == tr("works.leak.%s_button" % entry[0]) % Bar.grouped(str(int(leak[entry[0] + "_silver"]))), "ENV2S the button of " + entry[0])
		if button == null: continue
		button.pressed.emit()
		await frames()
		var dialog: ConfirmationDialog = inventory.find_child("WorksSafeguardConfirmation", true, false)
		check(dialog != null, "ENV2S the confirmation of " + entry[0])
		if dialog == null: continue
		dialog.confirmed.emit()
		await frames()
		check(bool(works_of(id).leak_safety[entry[0]]), "ENV2S %s is fitted" % entry[0])
		inventory.select_factory(id)
		await frames()
		var status: Label = inventory.find_child("%sStatus_%d" % [entry[1], id], true, false)
		check(status != null and status.text == tr("works.leak.%s_yes" % entry[0]), "ENV2S the status of " + entry[0])
		check(inventory.find_child("%sBtn_%d" % [entry[1], id], true, false) == null, "ENV2S the button of %s is gone" % entry[0])
	await bring(inventory, "WorksLeakVentilationStatus_%d" % id)
	await shot("env2s-leak-after")


## ENV2S 「ラドン」: the ledger and the cities' ground concentration of the hills, and none at home.
func radon_view(map_view: Control) -> void:
	var env: Dictionary = sandbox.session.call("environment_view_in", HILLS, "radon")
	check(env.get("ok", false) and bool(env.get("has_radon", false)), "ENV2S the hills have radon: " + JSON.stringify(env).left(200))
	var radon: Dictionary = env.get("radon", {}) if env.get("radon") is Dictionary else {}
	var received := float(radon.get("received_bq", 0.0))
	check(received > 0.0 and is_equal_approx(received, float(radon.get("decayed_bq", 0.0)) + float(radon.get("exported_bq", 0.0))), "ENV2S the ledger closes: " + JSON.stringify(radon))
	check(not (env.points as Array).is_empty() and (env.points[0] as Dictionary).has("bq_m3"), "ENV2S a point per city")
	map_view.set_mode("environment")
	map_view.set_environment_mode("radon")
	check(map_view.map.environment_mode == "radon" and (map_view.environment_buttons["radon"] as Button).visible, "ENV2S the radon mode is offered")
	var legend: String = map_view.map.legend_text()
	for key in ["region_map.radon.heading", "region_map.radon.note", "region_map.radon.received", "region_map.radon.decayed", "region_map.radon.exported"]:
		check(legend.contains(tr(key).split("%s")[0]), "ENV2S the legend has " + key)
	var shown: String = map_view.map.environment_text({"bq_m3": 12.5})
	check(shown == tr("region_map.radon.ground") % "12.5", "ENV2S the ground line: " + shown)
	map_view.select_position(HILLS_CITY)
	await frames()
	var details_text: String = map_view.details.text
	check(details_text.contains(tr("region_map.radon.ground").split("%s")[0]) or details_text.contains(tr("region_map.radon.unavailable")), "ENV2S the point's radon line: " + details_text)
	var legend_label: Control = map_view.legend
	var column: Node = legend_label.get_parent()
	while column != null and not column is ScrollContainer: column = column.get_parent()
	if column != null and not capture_dir.is_empty():
		for index in range(4): await process_frame
		(column as ScrollContainer).scroll_vertical += int(legend_label.global_position.y - (column as Control).global_position.y) - 8
	await shot("env2s-radon")
	map_view.set_mode("resources")
	map_view.set_environment_mode("water")
	var home: Dictionary = sandbox.session.call("environment_view_in", 1, "radon")
	check(home.get("ok", false) and not bool(home.get("has_radon", true)) and home.get("radon") == null, "ENV2S no radon rows where none was received")


func leak_incident_rows() -> void:
	var incidents: GDScript = load("res://scripts/incident_panel.gd")
	check(incidents._ug_number(12.34) == "12" and incidents._ug_number(0.5) == "0.50", "ENV2S the concentration's digits")
	for key in ["incident_log.ground", "incident_log.ground_none"]:
		check(not tr(key).is_empty() and tr(key) != key, "ENV2S the text " + key)


func uranium_details(map_view: Control, id: int) -> void:
	var session: RefCounted = sandbox.session
	var inventory: Control = map_view.inventory
	inventory.select_factory(id)
	await frames()
	for node: String in ["WorksNucFeed", "WorksNucDoseYear", "WorksNucSafetyTitle", "WorksNucExposureTitle", "WorksNucExposureNote", "WorksNucSafetyNote", "WorksNucStore"]:
		check(inventory.find_child("%s_%d" % [node, id], true, false) != null, "NUC1S the uranium works shows " + node)
	var note: Label = inventory.find_child("WorksNucExposureNote_%d" % id, true, false)
	check(note != null and note.text == tr("nuc_panel.exposure.note"), "NUC1S the limit is said to be a game setting")
	clean(inventory, "the uranium works")
	await bring(inventory, "WorksNucFeed_%d" % id)
	await shot("works-uranium")
	await bring(inventory, "WorksNucExposureTitle_%d" % id)
	await shot("works-uranium-safety")

	(inventory.find_child("WorksNucVentilation_%d" % id, true, false) as SpinBox).value = 8.0
	press(inventory, "WorksNucVentilation_%dApply" % id)
	await frames()
	check(is_equal_approx(float(works_of(id).nuc_works.ventilation_per_hour), 8.0), "NUC1S the ventilation is set")
	(inventory.find_child("WorksNucShield_feed_%d" % id, true, false) as SpinBox).value = 2.0
	press(inventory, "WorksNucShield_feed_%dApply" % id)
	await frames()
	check(str(works_of(id).nuc_works.feed.material) == "lead" and is_equal_approx(float(works_of(id).nuc_works.feed.thickness_cm), 2.0), "NUC1S the lead shield is set: " + JSON.stringify(works_of(id).nuc_works.feed))
	(inventory.find_child("WorksNucDistance_product_%d" % id, true, false) as SpinBox).value = 3.0
	press(inventory, "WorksNucDistance_product_%dApply" % id)
	await frames()
	check(is_equal_approx(float(works_of(id).nuc_works.product.distance_m), 3.0), "NUC1S the distance is set")
	var people := int(works_of(id).nuc_works.needed) + 3
	(inventory.find_child("WorksNucRosterSetting_%d" % id, true, false) as SpinBox).value = people
	press(inventory, "WorksNucRosterSetting_%dApply" % id)
	await frames()
	check(int(works_of(id).nuc_works.roster) == people, "NUC1S the roster is %d: %d" % [people, int(works_of(id).nuc_works.roster)])
	(inventory.find_child("WorksNuc_drip_tray_%d" % id, true, false) as CheckBox).button_pressed = true
	await frames()
	check(bool(works_of(id).nuc_works.drip_tray), "NUC1S the drip tray is fitted")
	var script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [
		["set_nuc_ventilation_in", [id, 999.0], "works.nuc.error.ventilation"],
		["set_nuc_shield_in", [id, "feed", "lead", 9999.0], "works.nuc.error.shield"],
		["set_nuc_distance_in", [id, "feed", 0.01], "works.nuc.error.distance"],
		["set_nuc_roster_in", [id, 100000], "works.nuc.error.roster"],
	]:
		var answer: Dictionary = session.callv(entry[0], [regions.session, HILLS] + entry[1])
		check(not answer.get("ok", false) and script.error_text(answer) == tr(entry[2]), "NUC1S %s is refused: %s" % [entry[0], JSON.stringify(answer)])
	if works_of(id).nuc_works.contamination == null:
		var answer: Dictionary = session.call("clean_nuc_floor_in", regions.session, HILLS, id)
		check(not answer.get("ok", false) and script.error_text(answer) == tr("works.nuc.error.no_contamination"), "NUC1S nothing to clean: " + JSON.stringify(answer))

	# The market and the residue.
	for node: String in ["UraniumYellowIncumbentsTitle", "MarketPriceEraNote", "WarehouseSell_uranium_yellow"]:
		check(inventory.find_child(node, true, false) != null, "NUC1S the market shows " + node)
	check(met1c_text(inventory).contains(tr("works.nuc.buyer.uranium_yellow")), "NUC1S the buyers are named")
	map_view.select_position(Vector2(24000, 30000))
	await frames()
	inventory.select_factory(id)
	await frames()
	if press(inventory, "WorksNucDispose_%d" % id):
		await frames()
		var sites: Array = works_read().radioactive.sites
		check(not sites.is_empty(), "NUC1S the residue is put on the land")
		inventory.select_factory(id)
		await frames()
		check(inventory.find_child("WorksNucSite0_%d" % id, true, false) != null, "NUC1S the site's record is listed")
		await bring(inventory, "WorksNucStore_%d" % id if inventory.find_child("WorksNucStore_%d" % id, true, false) != null else "WorksNucSite0_%d" % id)
		await shot("works-disposal")
		await bring(inventory, "UraniumYellowIncumbentsTitle")
		await shot("market-uranium")


func sentences() -> void:
	var script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["uranium_works", "dose_limit", "works.nuc.reason.dose_limit"], ["uranium_works", "waste_full", "works.nuc.reason.waste_full"], ["radium_room", "no_radioactive_residue", "works.nuc.reason.no_residue"], ["aluminium_works", "no_reagent_road", "works.al.reason.no_road"], ["alumina_works", "no_bauxite", "works.al.reason.no_bauxite"], ["anode_works", "no_pitch", "works.pot.reason.no_pitch"], ["anode_works", "no_coke", "works.reason.no_coke"], ["anode_works", "no_petroleum_coke", "works.pot.reason.no_petroleum_coke"]]:
		var lines: Array = script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "NUC1S stopped %s %s" % [entry[0], entry[1]])
	var short: Array = script.reason_lines({"kind": "aluminium_works", "status": "running", "last": {"ferm": {"limit": "power"}}}, 0)
	check(short.size() == 1 and str(short[0][0]) == tr("works.al.reduced.power"), "NUC1S a day short of current")
	var pitch: Array = script.reason_lines({"kind": "anode_works", "status": "running", "last": {"ferm": {"limit": "pitch"}}}, 0)
	check(pitch.size() == 1 and str(pitch[0][0]) == tr("works.adv.limit") % tr("works.pot.limit.pitch"), "ELEC4-5S a day short of pitch")
	for code: String in ["no_uranium_yellow", "no_thorium_nitrate", "no_rare_earth_oxalate", "no_radium_chloride", "no_radioactive_store", "no_aluminium"]:
		var said: String = script.error_text({"error": {"kind": "works", "code": code}})
		check(not said.is_empty() and not said.contains("_"), "NUC1S the refusal " + code + ": " + said)
	var incidents: GDScript = load("res://scripts/incident_panel.gd")
	for kind: String in ["radioactive_spill", "radioactive_dust"]:
		var shown: String = incidents._facility_label({"region": HILLS, "kind": kind})
		check(shown.contains(tr("works.name.nuclear_works")) and shown.contains(tr("incident_log.type." + kind)), "NUC1S the incident " + kind + ": " + shown)
