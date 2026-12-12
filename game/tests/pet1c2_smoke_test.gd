extends "res://tests/sandbox_smoke_test.gd"
## PET1c-2 (docs/process/PET1c-2.md): the 「石油の実験」 screen. Through the
## screen only, crude A is distilled, its lamp oil washed and tried, and a
## claim on its burning point verified on a lamp oil made again; wax is
## pressed, shale retorted, a gravity taken; a refused work changes nothing;
## the bench survives a save and a save from before has none. Then, on the
## plateau of the real sandbox planet, a well and a pit are built and their
## crude and rock sent to the bench with 「実験台へ送る」: only a sample the
## bench takes leaves the world. PET1c-2.1: a lead-chamber works is built
## from a recorded pilot day (the CH1c-2 steps) and its acid sent from the
## factory list. With a directory as the first argument it
## saves docs/godot/pet1c2-*.png.

## Test only: region 6 of the sandbox planet (seed 8141), as in PET1b.
const SEEP := Vector2(30030, 9530)
const SHALE := Vector2(35500, 10250)
const OIL_RING := Vector2(31728, 10750)
const LabPanel := "res://scripts/petroleum_lab_panel.gd"

var regions: Node


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "PET1C2 new sandbox")
	check(sandbox.borrow_loan("long").get("ok", false), "PET1C2 a long loan")
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	# A second argument (a comma list such as "acid") runs only those parts,
	# for screenshots; the suite runs them all.
	var parts: PackedStringArray = arguments[1].split(",", false) if arguments.size() > 1 else PackedStringArray()
	var wants := func(name: String) -> bool: return parts.is_empty() or parts.has(name)
	if wants.call("lab"):
		await lab_flow()
		await save_flow()
		determinism_flow()
		await slow_flow()
	if wants.call("send"): await send_flow()
	if wants.call("acid"): await acid_flow()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("PET1C2 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func shot(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("pet1c2-" + name + ".png")) == OK, "PET1C2 capture " + name)


## No raw ID, key or leftover format in any visible text.
func clean(node: Node, where: String) -> void:
	var text := met1c_text(node)
	for token in ["petroleum-", "petroleum_", "petroleum：", "saved_text.", "RUST_", "TODO", "%s", "%d", "material."]:
		check(not text.contains(token), "PET1C2 %s shows no internal text %s" % [where, token])


func panel_node() -> Control:
	return current_scene.find_child("PetroleumLabPanel", true, false)


func open_lab() -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenPetroleum"), "PET1C2 the screen opens from the menu")
	await frames()
	var panel := panel_node()
	check(panel != null, "PET1C2 the screen is there")
	return panel


func choose(panel: Control, kind: String, id: String) -> void:
	var control: OptionButton = panel.choices[kind]
	panel.View.choose(control, id)
	check(control.selected >= 0 and str(panel.View.value(control)) == id, "PET1C2 %s can take %s" % [kind, id])
	control.item_selected.emit(control.selected)


## The choice of `kind` whose text begins `name`.
func choose_named(panel: Control, kind: String, name: String) -> void:
	var control: OptionButton = panel.choices[kind]
	for index in control.item_count:
		if control.get_item_text(index).begins_with(name):
			control.select(index)
			control.item_selected.emit(index)
			return
	check(false, "PET1C2 %s lists %s" % [kind, name])


func container(panel: Control, tag: String, number: int) -> String:
	for item: Dictionary in panel.source_items:
		if str(item.tag) == tag and item.get("number") == number: return str(item.id)
	check(false, "PET1C2 the bench holds %s %d" % [tag, number])
	return ""


func press(panel: Node, button: String) -> void:
	var found := panel.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "PET1C2 %s can be pressed" % button)
	if found != null: found.pressed.emit()


## Requests the drafted work and passes the days to its result.
func work(panel: Control, what: String) -> void:
	var response: Dictionary = panel.request_draft()
	check(response.get("ok", false), "PET1C2 %s is requested %s" % [what, panel.status.text])
	if not response.get("ok", false): return
	var job: Dictionary = PanelWork.pending("petroleum")
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "PET1C2 %s is done today" % what)
	else:
		check(job.get("expected_day") != null, "PET1C2 %s is pending" % what)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "PET1C2 days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("petroleum").is_empty(), "PET1C2 %s has arrived" % what)


## Crude A distilled, receiver `kerosene` washed and tried.
func lamp_oil(panel: Control, kerosene: int) -> void:
	panel.select_tab("distill")
	choose(panel, "distill", "petroleum-crude-paraffinic")
	panel.distill_grams.value = 900
	panel.set_cuts(["naphtha", "kerosene", "heavy"])
	press(panel, "PetroleumDistill")
	var name: String = panel.container_name("cut", kerosene)
	panel.select_tab("wash")
	choose_named(panel, "wash_acid", name)
	panel.acid_dose.value = 35.0
	press(panel, "PetroleumWashAcid")
	choose_named(panel, "wash_soda", name)
	panel.soda_dose.value = 1.30
	press(panel, "PetroleumWashSoda")
	panel.select_tab("tests")
	choose_named(panel, "fire_test", name)
	press(panel, "PetroleumFireTest")


func fire_reading(panel: Control) -> float:
	for step: Dictionary in panel._bench().get("batches", [])[0].get("steps", []):
		for reading: Dictionary in step.get("readings", []):
			if str(reading.meter) == "fire_tester": return float(reading.value)
	check(false, "PET1C2 a fire test reading")
	return 0.0


func lab_flow() -> void:
	var panel := await open_lab()
	if panel == null: return
	var listed := met1c_text(panel.container_list)
	for stock in ["petroleum_lab.name.crude_paraffinic", "petroleum_lab.name.crude_naphthenic", "petroleum_lab.name.crude_sour", "petroleum_lab.name.rock_shale", "petroleum_lab.name.rock_cannel"]:
		check(listed.contains(tr(stock)), "PET1C2 the shelf lists " + tr(stock))
	var screen := met1c_text(panel)
	for family in ["paraffinic", "naphthenic", "sour"]:
		check(not screen.contains(family), "PET1C2 no crude is called by its family " + family)
	check(met1c_text(panel).contains(tr("petroleum_lab.note.flammable")), "PET1C2 the flammable note")
	await shot("distill")

	# A refused work changes nothing.
	var before: String = panel.session.export_json()
	panel.select_tab("wash")
	choose(panel, "wash_soda", "petroleum-crude-paraffinic")
	press(panel, "PetroleumWashSoda")
	var refused: Dictionary = panel.request_draft()
	check(not refused.get("ok", false) and panel.status.text == tr("petroleum_lab.refusal.not_distillate"), "PET1C2 washing crude is refused: " + panel.status.text)
	check(panel.session.export_json() == before and PanelWork.pending("petroleum").is_empty(), "PET1C2 the refusal changed nothing")
	panel.clear_draft()

	lamp_oil(panel, 2)
	check(panel.draft.size() == 4 and panel.draft_action(panel._draft_steps()) == "petroleum_distill", "PET1C2 the draft: " + met1c_text(panel.draft_rows))
	check(met1c_text(panel.draft_rows).contains(tr("petroleum_lab.input.acid_dose") % "35.0"), "PET1C2 the dose in the draft")
	panel.select_tab("wash")
	await shot("wash-draft")
	await work(panel, "the first lamp oil")
	var results := met1c_text(panel.results)
	check(results.contains(tr("petroleum_lab.reading.fire").split("%s")[0]) and results.contains(tr("petroleum_lab.reading.heat").split("%s")[0]), "PET1C2 the fire test and the burner's heat: " + results)
	check(results.contains(tr("petroleum_lab.material.petroleum_burning_oil")) or met1c_text(panel.container_list).contains(tr("petroleum_lab.material.petroleum_burning_oil")), "PET1C2 the kerosene is named by what it is")
	clean(panel, "after the first lamp oil")
	panel.select_tab("tests")
	await shot("fire-test")

	# The claim, its prediction in ℃ and a lamp oil made again.
	panel.claim.text = "pet1c2 lamp oil burning point"
	check(panel.create_claim().get("ok", false), "PET1C2 the claim " + panel.status.text)
	panel.role.select(0)
	check(panel.link_evidence().get("ok", false), "PET1C2 the baseline " + panel.status.text)
	var kelvin := fire_reading(panel)
	check(panel.prediction_kind == "fire", "PET1C2 the inputs are for a burning point")
	panel.predicted.value = panel.fire_celsius(kelvin)
	await frames()
	check(panel.predicted_label.text == tr("petroleum_lab.predict_fire") % ("%.1f" % panel.predicted.value), "PET1C2 the prediction's words: " + panel.predicted_label.text)
	var column: RefCounted = panel.study_column
	var limit: Dictionary = workspace.notebook.prediction_limit(column.stored_value(panel.predicted.value), "Kelvin", column._baseline_source())
	check(limit.get("ok", false) and float(limit.limit) >= panel.tolerance.value and float(limit.limit) < 0.1 * kelvin, "PET1C2 the limit follows the ℃ value: %s" % str(limit))
	check(column.limit_line.visible and column.limit_line.text.contains("℃"), "PET1C2 the limit is in ℃: " + column.limit_line.text)
	check(panel.predict().get("ok", false), "PET1C2 the prediction " + panel.status.text)
	lamp_oil(panel, 5)
	await work(panel, "the second lamp oil")
	panel.role.select(1)
	panel.role.item_selected.emit(1)
	check(panel.link_evidence().get("ok", false), "PET1C2 the validation " + panel.status.text)
	var assessed: Dictionary = workspace.notebook.assess_claim(int(panel._claim().id)).get("assessment", {})
	check(str(assessed.get("stage", "")) == "Verified", "PET1C2 the burning point is verified: " + JSON.stringify(assessed))
	panel.refresh()
	await frames()
	check(panel.study_line.text.begins_with(str(panel.View.STAGES.get("Verified", "?"))) and not panel.study_limits.visible, "PET1C2 the column shows verified: " + panel.study_line.text)
	var notebook_scroll: ScrollContainer = panel.find_child("PetroleumNotebookScroll", true, false)
	for index in range(3): await process_frame
	notebook_scroll.ensure_control_visible(panel.study_line)
	await shot("notebook")
	check(notebook_scroll.get_global_rect().end.x <= root.get_visible_rect().size.x + 1.0, "PET1C2 the research column stays on the screen")
	check(met1c_text(panel.records).contains(tr("saved_text.petroleum.distill")), "PET1C2 the record's method")
	clean(panel, "after the validation")

	# Wax from the first run's heavy oil.
	panel.select_tab("wash")
	choose(panel, "press", container(panel, "cut", 3))
	press(panel, "PetroleumPress")
	await work(panel, "the wax pressing")
	panel.source_choice.select(0)
	panel.View.choose(panel.source_choice, container(panel, "scale", 1))
	press(panel, "PetroleumObserveLot")
	await work(panel, "a look at the wax")
	check(met1c_text(panel.results).contains(tr("petroleum_lab.look.wax_scale")), "PET1C2 the wax is seen: " + met1c_text(panel.results))
	await shot("wax")

	# Shale retorted, its oil's gravity, the spent rock.
	panel.select_tab("retort")
	choose(panel, "retort", "petroleum-rock-shale")
	panel.rock_grams.value = 1000
	check(panel.steam_line.text == tr("petroleum_lab.input.steam_water") % "447", "PET1C2 the steam water: " + panel.steam_line.text)
	press(panel, "PetroleumRetort")
	var oil_name: String = panel.container_name("oil", 1)
	panel.select_tab("tests")
	choose_named(panel, "gravity", oil_name)
	press(panel, "PetroleumGravity")
	panel.select_tab("retort")
	panel._operations_scroll.scroll_vertical = 0
	await shot("retort-draft")
	await work(panel, "the retort run")
	panel.View.choose(panel.source_choice, container(panel, "waste", 1))
	press(panel, "PetroleumObserveLot")
	await work(panel, "a look at the spent rock")
	check(met1c_text(panel.results).contains(tr("petroleum_lab.look.spent_shale")), "PET1C2 the spent rock is seen")
	check(met1c_text(panel.container_list).contains(panel.container_name("waste", 1)), "PET1C2 the retort residue is named " + tr("petroleum_lab.name.waste"))
	await shot("retort")
	clean(panel, "after the retort")

	# The central notebook words the petroleum records.
	panel.get_parent().queue_free()
	await frames()
	await navigate("research_notebook")
	var view: Control = current_scene
	for record: Dictionary in workspace.notebook.get_state().records:
		view.select_record(int(record.metadata.id))
		await process_frame
		clean(view, "the notebook's record %d" % int(record.metadata.id))
	view.select_claim(int(workspace.notebook.get_state().claims.back().id))
	await frames()
	await shot("central-notebook")


func save_flow() -> void:
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	var exported: String = workspace.ensure_petroleum().export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "PET1C2 the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_petroleum().export_json() == exported, "PET1C2 the bench is identical after reload: " + str(loaded.get("error", "")))
	# A save from before PET1c-2 has no petroleum bench: it loads with none.
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("petroleum_json"), "PET1C2 the save holds the petroleum bench")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "PET1C2 a save without the bench loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_petroleum().get_state().get("bench") == null, "PET1C2 it starts with a new bench")


## PET1e 「ゆっくり蒸留する（分解）」: the record's rows are held, its record
## and method are named, and what has no record is refused (on the new bench
## the save from before PET1c-2 started).
func slow_flow() -> void:
	var panel := await open_lab()
	if panel == null: return
	panel.select_tab("distill")
	choose(panel, "distill", "petroleum-crude-paraffinic")
	panel.distill_grams.value = 900
	panel.set_cuts(["naphtha", "kerosene", "middle", "heavy"])
	panel.set_method("slow")
	await frames()
	check(panel.cuts() == ["naphtha", "kerosene", "heavy"], "PET1C2 slow cuts are the record's rows: " + str(panel.cuts()))
	for row: Node in panel.cut_rows.get_children():
		if row is OptionButton and not row.is_queued_for_deletion(): check((row as OptionButton).disabled, "PET1C2 a slow cut is held")
	for name_of: String in ["PetroleumAddCut", "PetroleumRemoveCut"]:
		check((panel.find_child(name_of, true, false) as Button).disabled, "PET1C2 %s held" % name_of)
	var note := panel.find_child("PetroleumNoteSlowCuts", true, false) as Label
	check(note.visible and note.text == tr("petroleum_lab.note.slow_cuts"), "PET1C2 the slow cuts note")
	var shown := met1c_text(panel)
	check(shown.contains(tr("petroleum_lab.input.method")) and shown.contains(tr("petroleum_lab.method.slow")), "PET1C2 the method choice")
	press(panel, "PetroleumDistill")
	check(bool(panel._draft_steps()[0].get("slow", false)), "PET1C2 the step is slow")
	check(met1c_text(panel.draft_rows).contains(tr("petroleum_lab.method.slow")), "PET1C2 the draft names it: " + met1c_text(panel.draft_rows))
	await shot("slow-draft")
	await work(panel, "the slow distillation")
	check(met1c_text(panel.results).contains(tr("petroleum_lab.input.cut") % [3, tr("petroleum_lab.cut.heavy")]), "PET1C2 its rows: " + met1c_text(panel.results))
	check(met1c_text(panel.records).contains(tr("saved_text.petroleum.distill_cracking")), "PET1C2 the record's method: " + met1c_text(panel.records))
	await shot("slow")
	clean(panel, "after the slow distillation")

	# Its heavy oil gives no paraffin, and only the paraffinic crude has the
	# record.
	var before: String = panel.session.export_json()
	panel.select_tab("wash")
	choose(panel, "press", container(panel, "cut", 3))
	press(panel, "PetroleumPress")
	var refused: Dictionary = panel.request_draft()
	check(not refused.get("ok", false) and panel.status.text == tr("petroleum_lab.refusal.cracked_wax"), "PET1C2 no wax from cracked heavy oil: " + panel.status.text)
	panel.clear_draft()
	panel.select_tab("distill")
	choose(panel, "distill", "petroleum-crude-naphthenic")
	press(panel, "PetroleumDistill")
	refused = panel.request_draft()
	check(not refused.get("ok", false) and panel.status.text == tr("petroleum_lab.refusal.no_cracking_record"), "PET1C2 no cracking record: " + panel.status.text)
	check(panel.session.export_json() == before, "PET1C2 the refusals changed nothing")
	panel.clear_draft()
	panel.set_method("straight")
	await frames()
	check(not note.visible and not (panel.find_child("PetroleumAddCut", true, false) as Button).disabled, "PET1C2 straight again")
	check(panel.cuts() == ["naphtha", "kerosene", "middle", "heavy"], "PET1C2 the straight rows come back: " + str(panel.cuts()))
	panel.get_parent().queue_free()
	await frames()


## The same bench and the same steps give the same results.
func determinism_flow() -> void:
	var steps := JSON.stringify([
		{"kind": "distill", "source": "petroleum-crude-paraffinic", "grams": 900.0, "cuts": ["naphtha", "kerosene", "heavy"]},
		{"kind": "wash_acid", "oil": "auto:cut:2", "dose_g_per_l": 35.0},
		{"kind": "wash_soda", "oil": "auto:cut:2", "dose_g_per_l": 1.3},
		{"kind": "fire_test", "oil": "auto:cut:2"},
	])
	var replies: Array = []
	for index in 2:
		var session: RefCounted = ClassDB.instantiate("PetroleumLabSession")
		session.open_bench()
		var reply: Dictionary = session.work_now(steps)
		check(reply.get("ok", false), "PET1C2 determinism run %d" % index)
		replies.append(JSON.stringify(reply.get("stages", [])))
	check(replies[0] == replies[1], "PET1C2 the same run twice is the same")


# --- 「実験台へ送る」 on the plateau -----------------------------------------------

func oil_panel() -> VBoxContainer:
	return current_scene.petroleum_panel


func oil_press(node_name: String) -> void:
	var target := oil_panel().find_child(node_name, true, false) as Button
	check(target != null and target.is_visible_in_tree() and not target.disabled, "PET1C2 button " + node_name)
	if target != null: target.pressed.emit()
	await frames()


func select(at: Vector2) -> void:
	current_scene.select_position(at)
	await frames()


func days(count: int) -> void:
	check(load("res://tests/w2_fixture.gd").advance_until(sandbox, int(sandbox.state().day) + count), "PET1C2 advance %d days" % count)
	await frames()


func hole(id: int) -> Dictionary:
	for item: Dictionary in oil_panel().data.get("known", {}).get("holes", []):
		if int(item.id) == id: return item
	return {}


func tank_t(well_id: int) -> float:
	for tank: Dictionary in oil_panel().data.get("tanks", []):
		if int(tank.well_id) == well_id: return float(tank.t)
	return 0.0


func pile_t(pit_id: int) -> float:
	for pile: Dictionary in oil_panel().data.get("piles", []):
		if int(pile.pit_id) == pit_id: return float(pile.t)
	return 0.0


## 「%s %s g を実験台へ送りました。」 with the bench's name of the newest
## received container.
func sent_line(grams: int) -> String:
	var newest: Dictionary = {}
	var number := -1
	for lot: Dictionary in bench_lots():
		if str(lot.get("tag", "")) == "field" and int(lot.get("number", 0)) > number:
			newest = lot
			number = int(lot.get("number", 0))
	return tr("petroleum_lab.sent") % [load(LabPanel).listed_name(newest), str(grams)]


## Opens the send form by `button`, enters `grams` and sends.
func send(button: String, grams: int, capture_name: String = "") -> void:
	await oil_press(button)
	var dialog: ConfirmationDialog = oil_panel().find_child("SendToBenchDialog", true, false)
	check(dialog != null and dialog.title == tr("petroleum_lab.send"), "PET1C2 the send form opens")
	if dialog == null: return
	var amount: SpinBox = dialog.find_child("SendToBenchAmount", true, false)
	amount.value = grams
	check(not dialog.get_ok_button().disabled, "PET1C2 the form can send")
	if not capture_name.is_empty(): await shot(capture_name)
	dialog.confirmed.emit()
	dialog.hide()
	await frames()
	var line: Label = oil_panel().result
	check(line.visible and line.text == sent_line(grams) and line.theme_type_variation == "MutedLabel", "PET1C2 the send is told: " + line.text)


func bench_lots() -> Array:
	var bench: Variant = workspace.ensure_petroleum().get_state().get("bench")
	return bench.get("lots", []) if bench is Dictionary else []


func send_flow() -> void:
	var W3: GDScript = load("res://tests/w3_fixture.gd")
	workspace.petroleum = null
	check(sandbox.start_new().get("ok", false), "PET1C2 a new sandbox for the plateau")
	check(sandbox.borrow_loan("long").get("ok", false), "PET1C2 a loan")
	check(sandbox.send_expedition(6).get("ok", false), "PET1C2 a party to the plateau")
	check(W3.finish_expeditions(sandbox, [6]), "PET1C2 its report")
	check(sandbox.establish_base(6, "factory_site").get("ok", false), "PET1C2 a factory site")
	check(regions.set_region(6).get("ok", false), "PET1C2 show the plateau")
	check(change_scene_to_file("res://scenes/region_map.tscn") == OK, "PET1C2 open the map")
	await frames()
	current_scene.set_mode("resources")
	await select(SEEP)
	await oil_press("PetroleumObserve")
	await oil_press("PetroleumMapButton")
	await select(SHALE)
	await oil_press("PetroleumObserve")
	await days(int(oil_panel().data.get("analysis_days", 2)) + int(oil_panel().data.mapping.days))
	await select(OIL_RING)
	oil_panel().depth_spin.value = 600
	await frames()
	await oil_press("PetroleumDrillStart")
	for index in range(44):
		if str(hole(1).get("state", "")) == "reported": break
		await days(10)
	check(str(hole(1).get("result", "")) == "oil", "PET1C2 the hole strikes oil: " + str(hole(1)))
	await oil_press("PetroleumWellBuild1")
	await select(SHALE)
	await oil_press("PetroleumPitBuild1")
	await days(15)
	oil_panel().refresh()
	await frames()
	var well_id := int(hole(1).get("well_id", 0))
	var held := tank_t(well_id)
	check(held > 0.001, "PET1C2 the well filled its tank: %f t" % held)
	var scroll := scroller_of(oil_panel())
	var send_well := oil_panel().find_child("PetroleumWellSend%d" % well_id, true, false) as Button
	if send_well != null and scroll != null:
		scroll.ensure_control_visible(send_well)
	await send("PetroleumWellSend%d" % well_id, 300, "send")
	check(absf(held - tank_t(well_id) - 0.0003) < 1e-9, "PET1C2 300 g left the tank: %f → %f" % [held, tank_t(well_id)])
	var crude: Dictionary = {}
	for lot: Dictionary in bench_lots():
		if str(lot.get("tag", "")) == "field" and lot.has("well"): crude = lot
	check(not crude.is_empty() and absf(float(crude.kg) - 0.3) < 1e-9, "PET1C2 the bench took the crude: " + str(crude))
	var name: String = load(LabPanel).listed_name(crude)
	check(name.begins_with(tr("petroleum_lab.material.crude_oil") + "（"), "PET1C2 the crude is named by its well's place: " + name)

	var pit_id := 0
	for pit: Dictionary in oil_panel().data.get("pits", []): pit_id = int(pit.pit_id)
	var rock := pile_t(pit_id)
	check(rock > 0.001, "PET1C2 the pit piled rock: %f t" % rock)
	await send("PetroleumPitSend%d" % pit_id, 500)
	check(absf(rock - pile_t(pit_id) - 0.0005) < 1e-9, "PET1C2 500 g left the pile")
	var shale := bench_lots().filter(func(lot: Dictionary): return str(lot.get("tag", "")) == "field" and str(lot.get("form", "")) == "rock")
	check(shale.size() == 1 and load(LabPanel).listed_name(shale[0]) == tr("petroleum_lab.name.rock_shale"), "PET1C2 the rock is named by what it is: " + str(shale))

	# More than the tank holds: refused, nothing leaves the world.
	var world_before: String = regions.session.save_json()
	var bench_before: String = workspace.ensure_petroleum().export_json()
	var panel_script: GDScript = load(LabPanel)
	var refused: Dictionary = panel_script.send_to_bench(6, "crude", well_id, 100_000_000)
	check(not refused.get("ok", false) and panel_script.send_error_text(refused) == tr("petroleum_lab.refusal.amount"), "PET1C2 too much is refused: " + str(refused))
	check(regions.session.save_json() == world_before and workspace.ensure_petroleum().export_json() == bench_before, "PET1C2 the refused send changed nothing")

	# While the petroleum bench works, it takes nothing.
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	var panel := await open_lab()
	if panel == null: return
	var crude_id := str(crude.get("id", ""))
	panel.select_tab("distill")
	choose(panel, "distill", crude_id)
	panel.distill_grams.value = 200
	# Every crude's table has a kerosene row (this well's crude may lack others).
	panel.set_cuts(["kerosene"])
	press(panel, "PetroleumDistill")
	check(panel.request_draft().get("ok", false), "PET1C2 the field crude is distilled " + panel.status.text)
	check(not PanelWork.pending("petroleum").is_empty(), "PET1C2 the work is pending")
	await shot("field-crude")
	world_before = regions.session.save_json()
	refused = panel_script.send_to_bench(6, "crude", well_id, 100)
	check(not refused.get("ok", false) and panel_script.send_error_text(refused) == tr("petroleum_lab.refusal.bench"), "PET1C2 a working bench takes nothing: " + str(refused))
	check(regions.session.save_json() == world_before, "PET1C2 and nothing leaves the world")
	var job: Dictionary = PanelWork.pending("petroleum")
	check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "PET1C2 days pass")
	panel.refresh()
	await frames()
	check(PanelWork.pending("petroleum").is_empty(), "PET1C2 the distillation arrives")
	check(RT2.usual_day(sandbox), "RT2 the usual working day again")
	check(sandbox.planet_audit().get("balanced", false), "PET1C2 planet balance")
	clean(panel, "the field work")


# --- 「実験台へ送る」 from a lead-chamber works --------------------------------

func lead_works() -> Dictionary:
	for factory: Dictionary in sandbox.regional_state().get("factories", []):
		if factory.get("method_code") == "lead_chamber": return factory
	return {}


## PET1c-2.1: the CH1c-2 steps to a working lead-chamber works, then its
## acid to the bench from the factory list.
func acid_flow() -> void:
	workspace.petroleum = null
	check(sandbox.start_new().get("ok", false), "PET1C2 a new sandbox for the acid")
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "PET1C2 construction finance")
	var fixture: GDScript = load("res://tests/m14_fixture.gd")
	var study: Dictionary = fixture.comparison(regions)
	check(fixture.survey_sources(sandbox, regions, study).get("ok", false), "PET1C2 regional surveys")
	var sulfuric: RefCounted = workspace.ensure_sulfuric()
	var conditions: Dictionary = sulfuric.get_state().pilot_conditions
	conditions.chamber_volume_m3 = 4.0
	check(sulfuric.run_pilot(JSON.stringify(conditions), int(workspace.day)).get("ok", false), "PET1C2 a lead chamber pilot day")
	check(sulfuric.record_pilot(workspace.notebook).get("ok", false), "PET1C2 the pilot day is recorded")
	await navigate("location_study")
	var view: Control = current_scene
	view.View.choose(view.route, "lead_chamber")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames()
	for index in range(view.lead_choice.item_count):
		if view.lead_choice.get_item_text(index).begins_with(tr("RUST_RECOVERY_CONDITIONS_PILOT").get_slice("{", 0)):
			view.lead_choice.select(index)
			view.lead_choice.item_selected.emit(index)
			break
	view.refresh()
	await frames()
	var best: Variant = view.result.get("lead", {}).get("best_id")
	check(best != null, "PET1C2 a site for the works")
	if best == null: return
	view.select_candidate(int(best))
	await frames()
	view.capacity_factor = 0.25
	check(view.request_construction().get("ok", false), "PET1C2 the works quote")
	var confirmation := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	check(confirmation != null, "PET1C2 the construction confirmation")
	if confirmation == null: return
	confirmation.confirmed.emit()
	await frames()
	check(sandbox.advance_days(4).get("ok", false), "PET1C2 the works runs four days")
	var works := lead_works()
	var held := float(works.get("acid_stock_kg", 0.0))
	check(held > 0.1, "PET1C2 the works holds acid: %f kg" % held)
	await navigate("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	inventory.select_factory(int(works.get("id", 0)))
	await frames()
	var button := inventory.find_child("FactoryAcidSend_%d" % int(works.get("id", 0)), true, false) as Button
	check(button != null and button.is_visible_in_tree() and button.text == tr("petroleum_lab.send"), "PET1C2 the works offers to send its acid")
	if button == null: return
	button.pressed.emit()
	await frames()
	var dialog: ConfirmationDialog = inventory.find_child("SendToBenchDialog", true, false)
	check(dialog != null, "PET1C2 the send form opens at the works")
	if dialog == null: return
	var amount: SpinBox = dialog.find_child("SendToBenchAmount", true, false)
	amount.value = 100
	dialog.confirmed.emit()
	dialog.hide()
	await frames()
	check(absf(held - float(lead_works().get("acid_stock_kg", 0.0)) - 0.1) < 1e-6, "PET1C2 100 g left the works' warehouse: %f → %s" % [held, str(lead_works().get("acid_stock_kg"))])
	var acid := bench_lots().filter(func(lot: Dictionary): return str(lot.get("material", "")) == "material.sulfuric_acid" and str(lot.get("tag", "")) == "field")
	check(acid.size() == 1 and absf(float(acid[0].kg) - 0.1) < 1e-9, "PET1C2 the bench took the acid: " + str(acid))
	check(inventory.status.text == sent_line(100), "PET1C2 the send is told: " + inventory.status.text)
	var sent_button := inventory.find_child("FactoryAcidSend_%d" % int(works.id), true, false) as Control
	var scroll := scroller_of(inventory)
	if sent_button != null and scroll != null:
		await frames()
		scroll.ensure_control_visible(inventory.status)
	await shot("acid-send")
	# The bench offers the received acid for a wash.
	var panel := await open_lab()
	if panel == null: return
	panel.select_tab("wash")
	var offered := false
	for index in panel.choices["acid"].item_count:
		offered = offered or str(panel.choices["acid"].get_item_metadata(index)) == str(acid[0].id)
	check(offered, "PET1C2 the received acid can be chosen for a wash")
	clean(panel, "the received acid")


func scroller_of(control: Control) -> ScrollContainer:
	var node: Node = control.get_parent()
	while node != null and not node is ScrollContainer: node = node.get_parent()
	return node as ScrollContainer
