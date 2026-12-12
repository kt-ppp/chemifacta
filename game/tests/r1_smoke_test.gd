extends SceneTree

const RT2 = preload("res://tests/rt2_done.gd")
const SavedTextScript = preload("res://scripts/saved_text.gd")
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
var checks := 0
var failures := 0
var notes: Node
var sandbox: Node
var region: Node
var panel: Control
var capture_dir := ""
var captured_distillation := false

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: R1 " + message)
	return value

func screen(scene: String, context: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	for index in range(6): await process_frame
	panel = load("res://scripts/recovery_panel.gd").open(current_scene, context)
	for index in range(4): await process_frame

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("r1-" + name + ".png")) == OK, "capture " + name)

func reveal(scroll: ScrollContainer) -> void:
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)
	for index in range(3): await process_frame
	scroll.scroll_vertical = int(scroll.get_v_scroll_bar().max_value)

func experiment(conditions: Dictionary, is_blank: bool) -> bool:
	panel.load_conditions(conditions)
	panel.blank.button_pressed = is_blank
	if not check(panel.distill().get("ok", false), "finite distillation with selected settings"): return false
	check(notes.ensure_recovery().get_state().measured_recovery == null, "distillation does not reveal recovery before analytical measurement")
	if not captured_distillation:
		await capture("lab-distillation")
		captured_distillation = true
	var ph := 0.0
	var count := 0
	while ph < 3.8 and count < 120:
		# A 10 mL jump could cross the endpoint at the changed recovery.
		# Keep the search based on observed pH, with a smaller coarse dose.
		panel.dose.value = 5.0 if ph < 2.4 else (1.0 if ph < 3.0 else 0.05)
		if not check(panel.titrate().get("ok", false), "finite dose and actual burette/pH readings"): return false
		ph = float(notes.ensure_recovery().get_state().ph)
		count += 1
		if count % 10 == 0:
			print("R1 titration ", count, " pH ", ph)
			await process_frame
	if not check(ph >= 3.8 and ph <= 5.5, "find endpoint from observed pH only"): return false
	panel.endpoint.value = float(notes.ensure_recovery().get_state().used_ml)
	if not check(panel.calculate_recovery().get("ok", false), "calculate from entered observed endpoint"): return false
	if not check(panel.record_lab().get("ok", false), "record real analytical observation in shared notebook"): return false
	return true

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280,720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	# RT1b-2: the panel's chemistry at once first; research work is checked last.
	sandbox.research_time = false
	await screen("lab_bench", "lab")
	print("R1: sandbox and laboratory ready")
	var native: RefCounted = notes.ensure_recovery()
	var conditions: Dictionary = JSON.parse_string(native.improved_conditions())
	# The laboratory is the real one-stage instrument, independently of the
	# pilot stage count; its reported conditions retain that distinction.
	if not await experiment(conditions, false): quit(1); return
	var measured := float(native.get_state().measured_recovery)
	check(measured > 0 and measured <= 1.005, "measurement has a physical fraction")
	await reveal(panel.center_scroll)
	await capture("lab-titration")
	await screen("research_notebook", "notebook")
	panel.claim.text = "消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる"
	if not check(panel.create_claim().get("ok", false), "player authors claim from observation"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Candidate", "baseline creates candidate only")
	panel.expected.value = measured*100
	panel.tolerance.value = 1
	if not check(panel.predict().get("ok", false), "prospective laboratory prediction"): quit(1); return
	# A separate actual blank after the prediction supplies the M4 control.
	await screen("lab_bench", "lab")
	if not await experiment(conditions, true): quit(1); return
	if not await experiment(conditions, false): quit(1); return
	panel.role.select(1)
	if not check(panel.link_evidence().get("ok", false), "link independent predicted validation"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Verified", "actual independent validation reaches verified")
	check(sandbox.advance_days(1).get("ok", false), "NOTE2c: the reproduction is on another day")
	if not await experiment(conditions, false): quit(1); return
	panel.role.select(2)
	if not check(panel.link_evidence().get("ok", false), "link same-condition independent reproduction"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Reproducible", "quantitative reproduction reaches reproducible")
	# The prospective pilot prediction refers to the combined process; the
	# neutral-water absorber differs from the analytical acid trap.
	await screen("facility", "pilot")
	panel.load_conditions(conditions)
	if not check(panel.run_pilot().get("ok", false), "pilot before new prediction is visible"): quit(1); return
	var unrecorded_pilot: String = native.get_state().pilot_text
	panel.expected.value = 90
	panel.tolerance.value = 10
	if not check(panel.predict().get("ok", false), "prospective pilot prediction"): quit(1); return
	check(not panel.record_pilot().get("ok",true), "prediction made after observing actual pilot cannot establish claim")
	check(native.study_state(notes.notebook).stage == "Reproducible", "late pilot prediction keeps earlier reproducibility only")
	if not check(panel.run_pilot().get("ok", false), "new finite pilot follows the prediction"): quit(1); return
	check(native.get_state().pilot_text == unrecorded_pilot, "prediction/knowledge state never changes chemistry for same feed and conditions")
	await reveal(panel.right_scroll)
	await capture("pilot-recovery-tower")
	if not check(panel.record_pilot().get("ok", false), "record authenticated pilot evidence"): quit(1); return
	check(native.study_state(notes.notebook).stage == "IndustrialEstablished", "pilot evidence reaches industrially established")
	check(native.get_state().pilot_text == unrecorded_pilot, "industrial establishment does not grant chemical recovery bonus")
	await screen("research_notebook", "notebook")
	check(panel.study_result.text == str(TranslationServer.translate("RUST_NOTEBOOK_STAGE_INDUSTRIAL")), "research notebook displays established state")
	await reveal(panel.right_scroll)
	await capture("notebook-established")
	var choices: Dictionary = native.operating_choices(notes.notebook)
	check(choices.choices.size() >= 3, "default, verified lab and pilot operating conditions offered")
	var saved: String = native.export_json()
	var restored: RefCounted = ClassDB.instantiate("RecoverySession")
	check(restored.restore_json(saved, notes.notebook).get("ok", false), "backend recovery archive restores")
	check(restored.export_json() == saved and restored.study_state(notes.notebook).stage == "IndustrialEstablished", "all evidence and operations survive byte-identical restore")
	await screen("location_study", "notebook")
	# Close the shared recovery panel to inspect the actual location selector.
	panel.get_parent().queue_free()
	for index in range(3): await process_frame
	var view: Control = current_scene
	check(view.notebook_source.item_count >= 3, "location screen consumes actual study/pilot records")
	view.notebook_source.select(view.notebook_source.item_count-1)
	view.refresh()
	check(view.options().after_conditions == JSON.stringify(choices.choices[-1].conditions), "selected factory conditions are full pilot conditions")
	check(not view.recovery_value.text.contains(T.phrase("region_map.environment_note.environment_note")) and view.result.after.recovery == null, "legacy pilot model summaries cannot masquerade as measured recovery predictions")
	check(view.recovery_value.text == str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_UNMEASURED")), "missing measurements use approved R2 wording")
	check(view.find_child("LocationRecovery",true,false) == null, "recovery slider removed")
	await capture("location-operating-conditions")
	# Build from the actual selected pilot settings, then run and restore it.
	check(sandbox.borrow_loan("long").get("ok",false), "borrow a real configured factory loan")
	var study := Fixture.comparison(region)
	check(study.get("ok",false), "build comparison for actual region")
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok",false), "pay for actual delayed raw-material surveys")
	var unsupported_water: Dictionary = conditions.duplicate(true)
	unsupported_water.absorber.water_ratio_kg_per_kg_feed_water = 2.0
	var exploratory: RefCounted = ClassDB.instantiate("RecoverySession")
	check(exploratory.run_pilot(JSON.stringify(unsupported_water),int(notes.day)).get("ok",false), "pilot can explore a real larger finite absorber-water charge")
	var rejected: Dictionary = sandbox.quote_factory_conditions(candidate,"solvay",unsupported_water,0.1)
	check(not rejected.get("ok",true) and str(rejected.get("error",{}).get("message", "")) == str(TranslationServer.translate("RUST_RECOVERY_ERROR_ABSORBER_WATER")), "unsupported factory water charge is rejected with approved design boundary")
	view.route.select(2)
	view.refresh()
	view.select_candidate(candidate)
	view.capacity_factor = 0.1
	var quote: Dictionary = view.request_construction()
	if not check(quote.get("ok",false), "quote selected pilot conditions at feasible tenth-size design"): quit(1); return
	var confirmation := view.find_child("FactoryConstructionConfirmation",true,false) as ConfirmationDialog
	if not check(confirmation != null, "actual factory construction confirmation"): quit(1); return
	confirmation.confirmed.emit()
	for index in range(3): await process_frame
	var factories: Array = sandbox.regional_state().factories
	if not check(factories.size() == 1, "confirmed real factory exists"): quit(1); return
	check(factories[0].ammonia_recovery_conditions == choices.choices[-1].conditions, "factory retains complete selected pilot conditions")
	check(sandbox.advance_days(4).get("ok",false), "actual shared clock procures and runs selected conditions")
	check(Fixture.warehouse_mass(sandbox)>0, "factory produces a real finite product lot")
	check(notes.save_workspace("user://r1-workspace.json").get("ok",false), "save integrated research and factory")
	var saved_economy: String = sandbox.session.export_json().json
	var saved_note: String = notes.notebook.export_json().json
	check(notes.load_workspace("user://r1-workspace.json").get("ok",false), "restore integrated research and factory")
	check(sandbox.session.export_json().json == saved_economy and notes.notebook.export_json().json == saved_note, "integrated restore preserves factory and notebook bytes")
	check(notes.ensure_recovery().study_state(notes.notebook).stage == "IndustrialEstablished", "restored factory still refers to established study")
		# RT1b-2 (rt1c-screens.md): the distillation as research work.
	sandbox.research_time = true
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	await screen("lab_bench", "lab")
	var before_work: String = notes.ensure_recovery().export_json()
	var records_before: int = notes.notebook.get_state().records.size()
	panel.refresh()
	check(not panel.work_estimate.text.is_empty(), "RT1 estimate above the experiment")
	# RT1b-3.1: the time on one line, the materials on the next.
	var estimate_lines: PackedStringArray = panel.work_estimate.text.split("\n")
	check(estimate_lines.size() >= 2 and estimate_lines[1].begins_with(tr("research_work.panel.materials").split("%s")[0]), "RT1 the panel's materials on their own line")
	await capture("research-estimate")
	var requested: Dictionary = panel.distill()
	check(requested.get("ok", false), "RT1 distillation requested as research work")
	check(notes.ensure_recovery().export_json() == before_work, "RT1 the result stays hidden until the work has finished")
	var pending: Dictionary = sandbox.research_panel_state("recovery").job
	check(panel.status.text == tr("research_work.panel.arrives") % int(pending.expected_day), "RT1 panel tells the day of the result")
	check(panel.distill_button.disabled, "RT1 panel locked while its work is unfinished")
	await capture("research-pending")
	check(sandbox.advance_days(int(pending.expected_day) - int(sandbox.state().day)).get("ok", false), "RT1 days pass")
	panel.refresh()
	check(notes.ensure_recovery().export_json() != before_work and not panel.distill_button.disabled, "RT1 the result arrives on its day and the panel is free")
	# RT1b-3: the result is written into the notebook by itself.
	var records: Array = notes.notebook.get_state().records
	var expected: String = tr("research_work.job.panel_name") % [tr("facility.build_ui.button"), tr("recovery_panel.ready.button_3")]
	var named := records.filter(func(r): return SavedTextScript.display(r.metadata.method) == expected)
	if named.size() != 1: print("R1 RT1 records ", records_before, " -> ", records.size(), " methods ", records.map(func(r): return r.metadata.method).slice(-3))
	check(records.size() > records_before and named.size() == 1, "RT1 the panel's result is recorded in the notebook")
	await ui3_panel()
	await pilot_days()
	print("R1 PASS %d checks" % checks if failures == 0 else "FAIL: R1 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)


## UI3 (docs/design/ui3-background-compute.md): the panel's experiment
## carried out off the main thread on a copy of the panel is the
## synchronous request, bit for bit (the saves after the requests are
## equal): a distillation and a pilot; and two run days on a copy are the two
## days on the panel. The panel stays locked and unchanged until the request
## is made.
func ui3_panel() -> void:
	const BEFORE := "user://r1-ui3-before.json"
	var notes := root.get_node("NotebookWorkspace")
	var sandbox := root.get_node("SandboxWorkspace")
	check(notes.save_workspace(BEFORE).get("ok", false), "UI3 save before the requests")
	var saves := {}
	for background: bool in [false, true]:
		check(notes.load_workspace(BEFORE).get("ok", false), "UI3 the same save")
		sandbox.background_compute = background
		await screen("lab_bench", "lab")
		var before: String = notes.ensure_recovery().export_json()
		var asked: Dictionary = panel.distill()
		if background:
			check(asked.get("pending", false) and panel._working and panel.distill_button.disabled, "UI3 the panel locked while its experiment is carried out")
			check(notes.ensure_recovery().export_json() == before, "UI3 the panel unchanged meanwhile")
			var preparing: Label = panel.find_child("ResearchPreparing", true, false)
			check(preparing != null and preparing.text == tr("research_work.request.preparing") and preparing.theme_type_variation == "MutedLabel" and preparing.get_index() == panel.distill_button.get_index() + 1, "UI3 the preparing line below the experiment's button")
			if not capture_dir.is_empty():
				sandbox.hold_requests = true
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(capture_dir.path_join("ui3-panel-preparing.png")) == OK, "capture ui3-panel-preparing")
				sandbox.hold_requests = false
			var deadline := Time.get_ticks_msec() + 120000
			while panel._working and Time.get_ticks_msec() < deadline: await process_frame
			await process_frame
			check(panel.find_child("ResearchPreparing", true, false) == null, "UI3 the preparing line goes once requested")
		check(not panel._working and sandbox.research_panel_state("recovery").get("job") != null, "UI3 the distillation requested")
		var day := int(sandbox.state().day)
		var job: Dictionary = sandbox.research_panel_state("recovery").job
		check(sandbox.advance_days(int(job.expected_day) - day).get("ok", false), "UI3 its days pass")
		# A pilot request (one run day; several run days: pilot_days).
		await screen("facility", "pilot")
		panel.work_days.value = 1
		asked = panel.run_pilot()
		if background:
			check(asked.get("pending", false) and panel._working, "UI3 the pilot's days carried out off the main thread")
			var deadline := Time.get_ticks_msec() + 120000
			while panel._working and Time.get_ticks_msec() < deadline: await process_frame
		var pilot: Variant = sandbox.research_panel_state("recovery").get("job")
		check(not panel._working and pilot != null, "UI3 the pilot requested")
		if pilot != null: check(sandbox.advance_days(int(pilot.expected_day) - int(sandbox.state().day)).get("ok", false), "UI3 the pilot's days pass")
		check(notes.save_workspace("user://r1-ui3-%s.json" % str(background)).get("ok", false), "UI3 save after the requests")
		saves[background] = FileAccess.get_file_as_bytes("user://r1-ui3-%s.json" % str(background))
	check(saves[true] == saves[false], "UI3 the distillation and the pilot off the main thread are the synchronous ones")
	# Two run days carried out on a copy are the two days on the panel.
	var recovery: RefCounted = notes.ensure_recovery()
	var args := [JSON.stringify(panel.conditions()), int(notes.day)]
	var before_runs: String = recovery.export_json()
	var on_panel: Array = []
	for index in range(2):
		check(recovery.callv("run_pilot", args).get("ok", false), "UI3 a pilot day on the panel")
		on_panel.append(recovery.export_json())
	check(recovery.restore_json(before_runs, notes.notebook).get("ok", false), "UI3 the panel put back")
	check(recovery.start_work("run_pilot", args, 2).get("ok", false), "UI3 two pilot days started on a copy")
	var worked: Dictionary = {"pending": true}
	var until := Time.get_ticks_msec() + 120000
	while worked.get("pending", false) and Time.get_ticks_msec() < until:
		await process_frame
		worked = recovery.poll_work()
	check(worked.get("ok", false) and str(worked.before) == before_runs and Array(worked.stages) == on_panel and recovery.export_json() == before_runs, "UI3 the copy's two days are the panel's, and the panel is unchanged")
	# The pre-heater bench: a copy (its bench replayed from the record)
	# continues the distillation as the panel's live bench does.
	var conditions := JSON.stringify(panel.conditions())
	var bench: RefCounted = ClassDB.instantiate("PreheaterSession")
	check(bench.new_bench(false).get("ok", false) and bench.distill_without_lime(conditions, "free", false).get("ok", false), "UI3 a pre-heater bench distilled on the panel")
	var distilled: String = bench.export_json()
	var copied: RefCounted = ClassDB.instantiate("PreheaterSession")
	check(copied.restore_json(distilled, notes.notebook).get("ok", false), "UI3 the same bench restored")
	check(copied.start_work("distill_with_lime", [conditions, "fixed", false, 5.0], 1).get("ok", false), "UI3 the lime distillation started on a copy")
	worked = {"pending": true}
	until = Time.get_ticks_msec() + 120000
	while worked.get("pending", false) and Time.get_ticks_msec() < until:
		await process_frame
		worked = copied.poll_work()
	check(bench.distill_with_lime(conditions, "fixed", false, 5.0).get("ok", false), "UI3 the lime distillation on the panel's live bench")
	check(worked.get("ok", false) and Array(worked.stages) == [bench.export_json()] and copied.export_json() == distilled, "UI3 the copy's distillation is the panel's")
	sandbox.background_compute = false
	for background: bool in [false, true]: DirAccess.remove_absolute(ProjectSettings.globalize_path("user://r1-ui3-%s.json" % str(background)))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(BEFORE))


## RT1 (found with UI3): a pilot of 2 and of 3 run days requested as
## research work. Each run day writes a record at an event of its own
## reserved at the start, so the days pass (the day no longer stops on the
## last one), one record per run day reaches the notebook once, and a save
## made while it runs loads and finishes the same.
func pilot_days() -> void:
	const RUNNING := "user://r1-pilot-running.json"
	var notes := root.get_node("NotebookWorkspace")
	var sandbox := root.get_node("SandboxWorkspace")
	sandbox.background_compute = false
	for days: int in [2, 3]:
		await screen("facility", "pilot")
		panel.work_days.value = days
		check(panel.run_pilot().get("ok", false), "pilot of %d run days requested" % days)
		var job: Dictionary = sandbox.research_panel_state("recovery").job
		var pilot_records := func() -> int:
			return notes.notebook.get_state().records.filter(func(r): return str(r.metadata.method) == str(job.method)).size()
		var records_before: int = pilot_records.call()
		check(notes.save_workspace(RUNNING).get("ok", false), "save while the %d-day pilot runs" % days)
		var finished := {}
		for reload: bool in [false, true]:
			if reload: check(notes.load_workspace(RUNNING).get("ok", false), "the running pilot's save loads")
			var passed: Dictionary = sandbox.advance_days(int(job.expected_day) - int(sandbox.state().day))
			check(passed.get("ok", false), "the %d run days pass%s" % [days, " after loading" if reload else ""])
			check(pilot_records.call() == records_before + days, "one record per run day (%d)" % days)
			check(sandbox.advance_days(1).get("ok", false) and pilot_records.call() == records_before + days, "each record written once")
			finished[reload] = [sandbox.session.export_json().json, notes.notebook.export_json().json]
		check(finished[false] == finished[true], "the %d-day pilot finishes the same after saving and loading" % days)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(RUNNING))
