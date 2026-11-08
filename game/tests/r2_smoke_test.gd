extends SceneTree
const Fixture = preload("res://tests/m14_fixture.gd")
var checks := 0
var failures := 0
var panel: Control
var notes: Node
var sandbox: Node
var region: Node
var capture_dir := ""

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: R2 " + message)
	return value

func settle() -> void:
	for index in range(6): await process_frame

func screen(scene: String, context: String = "") -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()
	if not context.is_empty():
		panel = load("res://scripts/recovery_panel.gd").open(current_scene, context)
		await settle()

func capture(name: String, target: Control = null) -> void:
	if capture_dir.is_empty(): return
	await settle()
	if target != null:
		check(target.is_visible_in_tree() and root.get_visible_rect().encloses(target.get_global_rect()), "capture result is visible " + name)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("r2-" + name + ".png")) == OK, "capture " + name)

func tower(conditions: Dictionary, blank: bool) -> bool:
	panel.load_conditions(conditions)
	panel.blank.button_pressed = blank
	if not check(panel.run_test_tower().get("ok", false), "finite test tower with selected internals"): return false
	if not blank:
		check(panel.tower_result.text.contains(str(TranslationServer.translate("RUST_RECOVERY_TOWER_CONCENTRATIONS")).substr(0, 5)) and panel.tower_result.text.contains(str(TranslationServer.translate("RUST_RECOVERY_TOWER_CONCENTRATIONS")).substr(25, 5)), "actual inlet and outlet assays displayed")
		check(panel.tower_result.text.contains(str(TranslationServer.translate("RUST_RECOVERY_TOWER_EFFICIENCY")).substr(1, 3)), "efficiency inferred from measured concentrations")
	return check(panel.record_test_tower().get("ok", false), "real tower measurements recorded")

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	print("R2 start")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	var native: RefCounted = notes.ensure_recovery()
	await screen("location_study")
	var view: Control = current_scene
	check(view.result.after.recovery == null, "no true recovery without records")
	check(view.recovery_value.text == str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_UNMEASURED")), "approved unmeasured message")
	check(view.result.after.best_id == null and view.result.break_even.is_empty(), "unmeasured derived costs and best site withheld")
	await capture("unmeasured", view.recovery_value)
	await screen("lab_bench", "tower")
	var conditions: Dictionary = JSON.parse_string(native.improved_conditions())
	conditions.stages = 4
	conditions.absorber.stages = 8
	conditions.contactor = "BubbleCapTray"
	conditions.absorber.contactor = "BubbleCapTray"
	if not await tower(conditions, false): quit(1); return
	print("R2 tower baseline recorded")
	var efficiency := float(native.get_state().tower_efficiency)
	check(efficiency > 0 and efficiency < 1, "measured physical efficiency")
	await capture("test-tower", panel.tower_result)
	var tray_conditions: Dictionary = panel.conditions().duplicate(true)
	var packed_conditions: Dictionary = tray_conditions.duplicate(true)
	packed_conditions.contactor = {"Packed": {"height_m": 4.0}}
	panel.load_conditions(packed_conditions)
	var packed_roundtrip: Dictionary = panel.conditions()
	check(is_equal_approx(float(packed_roundtrip.contact_time_s), float(packed_conditions.contact_time_s)), "packing total-time input roundtrips per-metre core time")
	check(is_equal_approx(float(packed_roundtrip.steam_ratio_kg_per_kg_water), float(packed_conditions.steam_ratio_kg_per_kg_water)), "packing steam kg/h uses known height and imposed total time")
	panel.stages.value = 91
	check(is_equal_approx(float(panel.conditions().steam_ratio_kg_per_kg_water), float(packed_roundtrip.steam_ratio_kg_per_kg_water)), "unused tray count cannot change packed steam supply")
	if not check(panel.run_test_tower().get("ok", false), "packed test tower measures finite flow and concentration"): quit(1); return
	check(panel.tower_result.text.contains(str(TranslationServer.translate("RUST_RECOVERY_TOWER_HETP")).substr(1, 6)) and native.get_state().tower_hetp_m != null, "packed performance inferred as measured equivalent-stage height")
	await capture("test-tower-packed", panel.tower_result)
	panel.load_conditions(tray_conditions)
	panel.claim.text = "泡鐘棚段は段効率 %.3f 程度" % efficiency
	if not check(panel.create_claim().get("ok", false), "claim uses actual measured efficiency"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Candidate", "observation is a candidate")
	panel.expected.value = efficiency
	panel.tolerance.value = 0.05
	if not check(panel.predict().get("ok", false), "prior efficiency prediction"): quit(1); return
	if not await tower(conditions, true): quit(1); return
	check(native.get_state().tower_efficiency == null, "blank does not manufacture an identifiable efficiency")
	if not await tower(conditions, false): quit(1); return
	panel.role.select(1)
	if not check(panel.link_evidence().get("ok", false), "independent assay and actual concentration blank validate prediction"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Verified", "verified tower performance")
	if not await tower(conditions, false): quit(1); return
	panel.role.select(2)
	if not check(panel.link_evidence().get("ok", false), "independent reproduction"): quit(1); return
	check(native.study_state(notes.notebook).stage == "Reproducible", "reproducible measured efficiency")
	await screen("facility", "pilot")
	panel.load_conditions(conditions)
	panel.expected.value = efficiency
	panel.tolerance.value = 0.05
	if not check(panel.predict().get("ok", false), "prior pilot efficiency prediction"): quit(1); return
	if not check(panel.run_pilot().get("ok", false), "finite pilot with both selected contactors"): quit(1); return
	if not check(panel.record_pilot().get("ok", false), "authenticate pilot measurement and material/thermal balance"): quit(1); return
	check(native.study_state(notes.notebook).stage == "IndustrialEstablished", "same internals industrially established from independent evidence")
	print("R2 pilot and industrial evidence recorded")
	check(panel.prediction_text.text.contains(str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_ESTIMATE")).substr(0, 11)), "pilot prediction comes from notebook measurements")
	var first_prediction: Dictionary = native.prediction_view(notes.notebook, JSON.stringify(panel.conditions()), true)
	for repeat in range(3):
		if not check(panel.run_pilot().get("ok", false), "independent repeated pilot measurement"): quit(1); return
		if not check(panel.record_pilot().get("ok", false), "record independent repeated pilot"): quit(1); return
	var second_prediction: Dictionary = native.prediction_view(notes.notebook, JSON.stringify(panel.conditions()), true)
	check(second_prediction.records.size() >= 4 and float(second_prediction.standard_uncertainty) < float(first_prediction.standard_uncertainty), "four consistent independent records reduce displayed standard uncertainty")
	panel.center_scroll.scroll_vertical = 0
	await capture("record-estimate", panel.prediction_text)
	var recorded: Dictionary = native.get_state().conditions.duplicate(true)
	var different: Dictionary = recorded.duplicate(true)
	different.contactor = "SieveTray"
	var outside: Dictionary = native.prediction_view(notes.notebook, JSON.stringify(different), true)
	check(outside.status == "unsupported" and not outside.has("fraction"), "unmeasured hardware never falls back to truth")
	var archived: String = native.export_json()
	var restored: RefCounted = ClassDB.instantiate("RecoverySession")
	check(restored.restore_json(archived, notes.notebook).get("ok", false), "tower archive restores with shared notebook")
	check(restored.export_json() == archived, "tower archive is byte stable")
	check(sandbox.borrow_loan("long").get("ok", false), "configured construction finance")
	var study := Fixture.comparison(region)
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "finite paid regional surveys")
	await screen("location_study")
	view = current_scene
	view.notebook_source.select(view.notebook_source.item_count - 1)
	view.stripper_design.load_design(recorded.get("contactor"))
	view.absorber_design.load_design(recorded.absorber.get("contactor"))
	view.route.select(2)
	view.refresh()
	view.select_candidate(candidate)
	view.capacity_factor = 0.1
	check(view.selected_conditions().contactor == "BubbleCapTray", "construction adopts selected format")
	var quote: Dictionary = view.request_construction()
	print("R2 construction quote ", quote.get("construction_cost", 0))
	if not check(quote.get("ok", false), "construction remains possible without manufacturing predictions"): quit(1); return
	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null, "real format-specific construction confirmation"): quit(1); return
	await capture("format-selection")
	dialog.confirmed.emit()
	await settle()
	var factories: Array = sandbox.regional_state().factories
	if not check(factories.size() == 1, "selected-format factory constructed"): quit(1); return
	check(factories[0].ammonia_recovery_conditions.contactor == "BubbleCapTray" and factories[0].ammonia_recovery_conditions.absorber.contactor == "BubbleCapTray", "factory retains both contactors")
	check(sandbox.advance_days(4).get("ok", false), "actual finite factory operation with auto-recorded measurements")
	var actual: Dictionary = sandbox.session.get_regional_state_known()
	check(not actual.recovery_history.is_empty(), "produced factory has an actual measured history")
	check(str(actual.recovery_history[0].display).contains(str(TranslationServer.translate("RUST_ECONOMY_RECOVERY_HISTORY")).substr(0, 6)), "approved actual-history text")
	check(sandbox.session.record_factory_recovery(notes.notebook).get("ok", false), "idempotent import of actual measurements")
	view.refresh()
	check(view.result.after.recovery != null and view.recovery_value.text.contains(str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_ESTIMATE")).substr(0, 11)), "location recovery estimate uses the factory measurement after real production")
	check(view.result.after.prediction.records.size() > 0 and view.result.after.best_id == null, "prediction retains measurement provenance without inventing unmeasured economic intensity")
	await capture("location-estimate", view.recovery_value)
	await screen("facility")
	var show_info := current_scene.find_child("ToggleFacilityPanel", true, false) as Button
	if show_info != null and show_info.text.contains("▶"):
		show_info.set_pressed_no_signal(true)
		show_info.pressed.emit()
	await settle()
	var inventory := current_scene.find_child("RegionalInventory", true, false)
	check(inventory != null, "factory actuals available in facilities")
	var actual_label: Control = inventory.find_child("FactoryRecoveryActual_%d" % int(factories[0].id), true, false)
	check(actual_label != null, "actual factory measurement has a visible result control")
	var scroll: ScrollContainer = inventory.get_parent().get_parent()
	await settle()
	scroll.ensure_control_visible(actual_label)
	await capture("factory-actuals", actual_label)
	check(notes.save_workspace("user://r2-workspace.json").get("ok", false), "save integrated R2 world")
	check(notes.load_workspace("user://r2-workspace.json").get("ok", false), "restore integrated R2 world")
	check(notes.ensure_recovery().study_state(notes.notebook).stage == "IndustrialEstablished", "restored evidence remains established")
	print("R2 PASS %d checks" % checks if failures == 0 else "FAIL: R2 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)
