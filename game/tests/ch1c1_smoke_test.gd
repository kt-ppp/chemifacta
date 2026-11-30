extends SceneTree
## CH1c-1 「硫酸の製造」: bench -> notebook -> pilot -> absorber test, through
## the real panel and the shared workspace. With a directory argument it also
## saves the ch1c1-*.png screenshots (1280x720).
const T = preload("res://tests/text_check.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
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
		printerr("FAIL: CH1C1 " + message)
	return value

func screen(scene: String, context: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	for index in range(6): await process_frame
	panel = load("res://scripts/sulfuric_panel.gd").open(current_scene, context)
	for index in range(4): await process_frame

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ch1c1-" + name + ".png")) == OK, "capture " + name)

func reveal(scroll: ScrollContainer) -> void:
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)

func state() -> Dictionary:
	return notes.ensure_sulfuric().get_state()

## Every text the panel shows: no internal names, codes or TODO markers.
func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is TabContainer:
		for index in range((node as TabContainer).get_tab_count()): text += (node as TabContainer).get_tab_title(index) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean_text(where: String) -> void:
	var text := visible_text(panel)
	for token in ["TODO", "sulfuric-", "sulfuric_panel.", "RUST_", "lead-chamber", "nitrous-", "Sulfur", "Pyrite", "BaSO", "sulfur_to", "recovery_fraction", "backend", "{", "%s"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func burn(sulfur_g: float, nitre_g: float, control: bool) -> bool:
	panel.tabs.current_tab = panel.TAB_BENCH
	panel.sulfur.value = sulfur_g
	panel.nitre.value = nitre_g
	panel.control_check.button_pressed = control
	return check(panel.burn().get("ok", false), "burn %.2f g sulfur with %.2f g nitre" % [sulfur_g, nitre_g])

## Titrate from the observed pH only, smaller doses as the pH rises quickly.
func titrate_and_calculate(check_readings: bool = false) -> bool:
	var endpoint_words := tr("recovery_panel.ready.endpoint").get_slice("{", 0).strip_edges()
	if check_readings:
		check(not panel.titration_result.visible and not visible_text(panel).contains(endpoint_words), "no titration reading before titrating")
		check(not panel.endpoint.visible, "no separate end-point input shown (uses latest reading)")
	var dose := 0.01
	var ph := 0.0
	var count := 0
	while count < 400:
		panel.dose.value = dose
		if not check(panel.titrate().get("ok", false), "finite NaOH dose and real readings"): return false
		count += 1
		if check_readings and count <= 2:
			await process_frame
			var used := "%.2f" % float(state().used_ml)
			check(visible_text(panel).count(endpoint_words) == 1 and panel.titration_result.text.contains(used), "one reading, the latest (%s mL) after titration %d" % [used, count])
		var next := float(state().ph)
		if next >= 8.2: ph = next; break
		var rise := next - ph
		ph = next
		if rise > 0.3: dose = maxf(dose / 4.0, 0.01)
		elif rise < 0.05: dose = minf(dose * 2.0, 5.0)
		if ph > 3.5 and rise > 0.1: dose = minf(dose, 0.05)
		dose = snappedf(dose, 0.01)
		if count % 20 == 0: await process_frame
	if not check(ph >= 8.2 and ph <= 10.0, "end point from the observed pH (%.2f)" % ph): return false
	if check_readings:
		await process_frame
		check(visible_text(panel).count(endpoint_words) == 1 and panel.titration_result.text.contains("%.2f" % float(state().used_ml)), "one reading at the end point")
	check(state().fraction == null, "no fraction before the player's calculation")
	if not check_readings:
		panel.endpoint.value = float(state().used_ml)
	if not check(panel.calculate().get("ok", false), "calculate from the latest reading"): return false
	check(state().fraction is Dictionary, "the calculated fraction is a measurement")
	check(T.has_all(panel.fraction_result.text, "sulfuric_panel.fraction_result"), "fraction shown with the design wording")
	return true

func bench_run(control: bool) -> bool:
	if not burn(0.5, 0.0 if control else 0.2, control): return false
	if not check(panel.test_precipitate().get("ok", false), "precipitate check"): return false
	if not control and not await titrate_and_calculate(): return false
	return check(panel.record_lab().get("ok", false), "record in the shared notebook")

func stage() -> String:
	return str(notes.ensure_sulfuric().study_state(notes.notebook).stage)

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
	check(BenchMenu.index(current_scene, "OpenSulfuricAcid") >= 0, "bench has the sulfuric-acid panel entry (UI4: in the experiment menu)")
	check(panel.tabs.get_tab_count() == 3, "three tabs")
	check(T.has_all(visible_text(panel), "sulfuric_panel.reagent_nitre") and T.has_all(visible_text(panel), "sulfuric_panel.apparatus_spoon"), "shelf shows the new reagents and apparatus")
	# 1. Sulfur alone: sulfurous acid, the barium precipitate dissolves.
	if not burn(0.5, 0.0, false): quit(1); return
	check(panel.observation_result.text.contains(tr("sulfuric_panel.observation.blue_flame")), "blue flame observed")
	check(not panel.observation_result.text.contains(tr("sulfuric_panel.observation.reddish_brown_gas")), "no reddish-brown gas without nitre")
	if not check(panel.test_precipitate().get("ok", false), "precipitate check without nitre"): quit(1); return
	check(panel.precipitate_result.text == tr("sulfuric_panel.observation.precipitate_dissolved"), "precipitate dissolves in dilute HCl (sulfite)")
	clean_text("bench")
	await capture("bench-sulfur-only")
	# 2. With nitre: sulfate, the precipitate remains.
	if not burn(0.5, 0.2, false): quit(1); return
	check(panel.observation_result.text.contains(tr("sulfuric_panel.observation.reddish_brown_gas")), "reddish-brown gas with nitre")
	await capture("bench-nitre")
	if not check(panel.test_precipitate().get("ok", false), "precipitate check with nitre"): quit(1); return
	check(panel.precipitate_result.text == tr("sulfuric_panel.observation.precipitate_remained"), "precipitate remains (sulfate)")
	await capture("precipitate")
	if not await titrate_and_calculate(true): quit(1); return
	var measured := float(state().fraction.value)
	check(measured > 0.5 and measured < 1.05, "a physical fraction from the readings")
	await reveal(panel.bench_scroll)
	await capture("titration")
	check(panel.record_lab().get("ok", false), "record the first bench result")
	# 3. Claim, prospective prediction, control, validation, reproduction.
	await screen("research_notebook", "notebook")
	check(current_scene.find_child("OpenSulfuricAcid", true, false) != null, "notebook has the sulfuric-acid panel entry")
	panel.claim.text = tr("sulfuric_panel.claim_example")
	check(panel.create_claim().get("ok", false), "player claim from the reading")
	check(stage() == "Candidate", "baseline makes a candidate")
	panel.expected.value = measured * 100.0
	panel.tolerance.value = 3
	check(panel.predict().get("ok", false), "prospective laboratory prediction")
	await screen("lab_bench", "lab")
	if not await bench_run(true): quit(1); return
	check(panel.precipitate_result.text == tr("sulfuric_panel.observation.precipitate_dissolved"), "control: sulfur alone dissolves")
	if not await bench_run(false): quit(1); return
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "link the validation")
	check(stage() == "Verified", "independent validation with a control reaches verified")
	check(sandbox.advance_days(1).get("ok", false), "NOTE2c: the reproduction is on another day")
	if not await bench_run(false): quit(1); return
	panel.role.select(2)
	check(panel.link_evidence().get("ok", false), "link the reproduction")
	check(stage() == "Reproducible", "same-procedure reproduction")
	panel.role.select(0)
	check(panel.link_evidence().get("ok", false), "link the precipitate observation")
	check(stage() == "Reproducible", "an observation alone does not promote")
	# 4. Pilot: no records yet -> no estimate; a late prediction cannot establish.
	await screen("facility", "pilot")
	check(current_scene.find_child("OpenSulfuricAcid", true, false) != null, "facility has the sulfuric-acid panel entry")
	check(panel.tabs.current_tab == panel.TAB_PILOT, "facility opens the pilot tab")
	check(panel.prediction_text.text == tr("sulfuric_panel.prediction_unmeasured"), "no pilot record: not measured yet")
	check(panel.run_pilot().get("ok", false), "pilot day before the pilot prediction")
	var first_result: String = panel.pilot_result.text
	var first_conversion: Dictionary = state().pilot.conversion
	check(T.has_all(first_result, "sulfuric_panel.result_conversion") and T.has_all(first_result, "sulfuric_panel.result_exit_nox"), "pilot results in the design wording")
	panel.expected.value = 95
	panel.tolerance.value = 5
	check(panel.predict().get("ok", false), "pilot prediction")
	var late: Dictionary = panel.record_pilot()
	check(late.get("ok", false) and not late.get("evidence", true), "a pilot run before its prediction is kept as a record only")
	check(stage() == "Reproducible", "late prediction does not establish")
	check(T.has_all(panel.prediction_text.text, "sulfuric_panel.prediction_estimate"), "recorded pilot gives an estimate from the record")
	panel.expected.value = 95
	panel.tolerance.value = 5
	check(panel.predict().get("ok", false), "new prospective pilot prediction")
	check(panel.run_pilot().get("ok", false), "pilot day after the prediction")
	check(panel.pilot_result.text.length() > 0 and not panel.water_warning.visible, "results without the water note")
	var again: Dictionary = state().pilot.conversion
	check(absf(float(again.value) - float(first_conversion.value)) <= float(again.maximum_error) + float(first_conversion.maximum_error), "same conditions, same chemistry (within the readings)")
	var recorded: Dictionary = panel.record_pilot()
	check(recorded.get("ok", false) and recorded.get("evidence", false), "prospective pilot becomes pilot evidence")
	check(stage() == "IndustrialEstablished", "pilot evidence: industrially established")
	clean_text("pilot")
	await reveal(panel.pilot_scroll)
	await capture("pilot")
	# 5. Steam short.
	panel.steam.value = 0.5
	check(panel.run_pilot().get("ok", false), "pilot with little steam")
	check(panel.water_warning.visible and panel.water_warning.text == tr("sulfuric_panel.water_short"), "water-short note in warning colour")
	check(panel.prediction_text.text == tr("RUST_RECOVERY_PREDICTION_UNSUPPORTED"), "unmeasured point is not estimated")
	await reveal(panel.pilot_scroll)
	await capture("water-short")
	# 6. Absorber test.
	panel.tabs.current_tab = panel.TAB_ABSORBER
	panel.test_design.load_design({"Packed": {"height_m": 2.0}})
	check(panel.run_absorber_test().get("ok", false), "absorber test")
	check(T.has_all(panel.absorber_result.text, "sulfuric_panel.result_recovery") and T.has_all(panel.absorber_result.text, "sulfuric_panel.result_inlet"), "inlet, outlet and recovery ± shown")
	check(panel.record_absorber_test().get("ok", false), "record the absorber test")
	clean_text("absorber")
	await capture("absorber-test")
	# 7. The notebook shows the stage.
	await screen("research_notebook", "notebook")
	check(panel.study_result.text == tr("RUST_NOTEBOOK_STAGE_INDUSTRIAL"), "notebook shows industrially established")
	clean_text("notebook")
	await reveal(panel.right_scroll)
	await capture("notebook-stage")
	# The notebook screen itself lists the claim with its stage.
	panel.get_parent().queue_free()
	for index in range(3): await process_frame
	if current_scene.has_method("refresh"): current_scene.refresh()
	check(visible_text(current_scene).contains(tr("sulfuric_panel.claim_example")), "the claim is in the research notebook")
	check(visible_text(current_scene).contains(tr("RUST_NOTEBOOK_STAGE_INDUSTRIAL")), "the notebook lists the established stage")
	await capture("notebook-claims")
	# 8. Save and restore (byte-identical), also through the workspace file.
	var saved: String = notes.ensure_sulfuric().export_json()
	var restored: RefCounted = ClassDB.instantiate("SulfuricSession")
	check(restored.restore_json(saved, notes.notebook).get("ok", false), "sulfuric archive restores by replay")
	check(restored.export_json() == saved and restored.study_state(notes.notebook).stage == "IndustrialEstablished", "byte-identical restore keeps the stage")
	var tampered := saved.replace("\"nitre_g\":0.2", "\"nitre_g\":0.3")
	check(tampered == saved or not ClassDB.instantiate("SulfuricSession").restore_json(tampered, notes.notebook).get("ok", true), "a tampered archive is refused")
	check(notes.save_workspace("user://ch1c1-workspace.json").get("ok", false), "save the workspace")
	var saved_note: String = notes.notebook.export_json().json
	check(notes.load_workspace("user://ch1c1-workspace.json").get("ok", false), "load the workspace")
	check(notes.notebook.export_json().json == saved_note and notes.ensure_sulfuric().export_json() == saved, "workspace restore keeps notebook and sulfuric bytes")
	await ui3_copy()
	print("CH1C1 PASS %d checks" % checks if failures == 0 else "FAIL: CH1C1 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)


## UI3 (docs/design/ui3-background-compute.md): the panel's experiment
## carried out off the main thread on a copy (its jar replayed from its
## record) is the experiment on the panel's live jar, bit for bit; the copied
## panel is unchanged.
func ui3_copy() -> void:
	var setup := JSON.stringify({"sulfur_g": 1.0, "nitre_g": 0.1, "water_ml": 50.0, "minutes": 30.0, "temperature_c": 20.0})
	var live: RefCounted = ClassDB.instantiate("SulfuricSession")
	check(live.burn(setup, false).get("ok", false), "UI3 a jar burned on the panel")
	var burned: String = live.export_json()
	var copied: RefCounted = ClassDB.instantiate("SulfuricSession")
	check(copied.restore_json(burned, notes.notebook).get("ok", false), "UI3 the same panel restored")
	check(copied.start_work("test_precipitate", [], 1).get("ok", false), "UI3 the precipitate test started on a copy")
	var worked: Dictionary = {"pending": true}
	var deadline := Time.get_ticks_msec() + 60000
	while worked.get("pending", false) and Time.get_ticks_msec() < deadline:
		await process_frame
		worked = copied.poll_work()
	check(live.test_precipitate().get("ok", false), "UI3 the precipitate test on the panel's live jar")
	check(worked.get("ok", false) and str(worked.before) == burned and Array(worked.stages) == [live.export_json()], "UI3 the copy's test is the panel's")
	check(copied.export_json() == burned, "UI3 the copied panel is unchanged")
