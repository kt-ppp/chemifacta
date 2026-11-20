extends SceneTree
## PROC4c: declared inputs, model-scope marker, first investment and note axes.
const T = preload("res://tests/text_check.gd")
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

func check(ok: bool, message: String) -> bool:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: PROC4C " + message)
	return ok

func scene(name: String) -> void:
	check(change_scene_to_file("res://scenes/" + name + ".tscn") == OK, "open " + name)
	for index in range(8): await process_frame

func screen(context: String) -> void:
	await scene("facility" if context == "pilot" else "lab_bench")
	panel = load("res://scripts/recovery_panel.gd").open(current_scene, context)
	for index in range(4): await process_frame

func sample(mother: bool) -> void:
	panel.sample_picker.select(1 if mother else 0)
	panel.sample_picker.item_selected.emit(panel.sample_picker.selected)

func scroll_to(control: Control) -> void:
	for index in range(3): await process_frame
	var holder := control.get_parent()
	while holder != null and not holder is ScrollContainer: holder = holder.get_parent()
	if holder is ScrollContainer: holder.ensure_control_visible(control)
	for index in range(3): await process_frame

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("proc4c-" + name + ".png")) == OK, "capture " + name)

func visible_text(node: Node) -> String:
	if node is CanvasItem and not node.visible: return ""
	var text := ""
	if node is Label or node is Button: text += str(node.text) + "\n"
	if node is OptionButton and node.selected >= 0: text += node.get_item_text(node.selected) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean(node: Node) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "lime_stage", "solids_mass_fraction", "residence_time_s", "Unvalidated", "recovery_panel.", "location_study.", "research_notebook.", "{", "%s", "%d"]:
		check(not text.contains(token), "visible text has no " + token)

func inputs() -> void:
	for spec in [[panel.milk_fraction, 10, 40, 25], [panel.lime_tanks, 1, 6, 3], [panel.lime_residence, 5, 120, 30]]:
		var control: SpinBox = spec[0]
		check(control.min_value == spec[1] and control.max_value == spec[2] and control.value == spec[3], "input range/default " + control.name)
		control.value = -1
		check(control.value == spec[1], "input lower bound " + control.name)
		control.value = 1000
		check(control.value == spec[2], "input upper bound " + control.name)
		control.value = spec[3]
	var particles: Label = panel.find_child("LimeParticleEstimate", true, false)
	check(particles.text == T.phrase("recovery_panel.lime_stage.particles") and particles.theme_type_variation == "MutedLabel", "read-only particle estimate")
	check(panel.lime_guidance.text == T.phrase("recovery_panel.lime_stage.guidance"), "approved comparison guidance")
	check(not panel.lime_guidance.text.contains("1.2") and not panel.lime_guidance.text.contains("1.35"), "guidance does not give a preferred ratio")
	clean(panel)

func assign(w: float, tanks: int, minutes: float) -> void:
	panel.milk_fraction.value = w
	panel.lime_tanks.value = tanks
	panel.lime_residence.value = minutes
	var c: Dictionary = panel.conditions()
	check(is_equal_approx(float(c.lime_stage.solids_mass_fraction), w/100.0), "percentage converts to mass fraction")
	check(int(c.lime_stage.tanks) == tanks and float(c.lime_stage.residence_time_s) == minutes*60.0, "count and physical minutes are passed")
	panel.load_conditions(c)
	check(panel.milk_fraction.value == w and panel.lime_tanks.value == tanks and panel.lime_residence.value == minutes, "controls round-trip through conditions")

func standard_record(blank: bool, new_operation: bool = true) -> bool:
	panel.blank.button_pressed = blank
	if new_operation and not check(panel.distill().get("ok", false), "independent standard operation"): return false
	var ph := 0.0
	for index in range(120):
		panel.dose.value = 5.0 if ph < 2.4 else (1.0 if ph < 3.0 else 0.05)
		if not check(panel.titrate().get("ok", false), "observed endpoint dose"): return false
		ph = float(panel.session.get_state().ph)
		if ph >= 3.8: break
	if not check(ph >= 3.8 and ph <= 5.5, "observed standard endpoint"): return false
	panel.endpoint.value = float(panel.session.get_state().used_ml)
	if not check(panel.calculate_recovery().get("ok", false), "derive standard recovery from readings"): return false
	return check(panel.record_lab().get("ok", false), "record standard experiment")

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280,720)
	notes = root.get_node("NotebookWorkspace")
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false
	await screen("lab")
	inputs()
	check(panel.lime.value == 1.0, "standard laboratory keeps lime ratio one")
	check(not panel.lime_unvalidated.visible, "no scope marker before an operation")
	assign(20,2,45)
	check(panel.distill().get("ok", false), "standard laboratory with declared inputs")
	check(panel.lime_unvalidated.visible and panel.lime_unvalidated.text == T.phrase("recovery_panel.lime_stage.unvalidated"), "laboratory scope marker from result")
	await scroll_to(panel.find_child("LimeParticleEstimate", true, false))
	await scroll_to(panel.lime_unvalidated)
	await capture("bench-lime-stage")
	clean(panel)
	if not await standard_record(false, false): quit(1); return
	panel.claim.text = panel.claim.placeholder_text
	check(panel.create_claim().get("ok", false), "claim from actual observation")
	panel.expected.value = 50
	panel.tolerance.value = 50
	check(panel.predict().get("ok", false), "prospective validation")
	if not await standard_record(true): quit(1); return
	if not await standard_record(false): quit(1); return
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "independent validation")
	if not await standard_record(false): quit(1); return
	panel.role.select(2)
	check(panel.link_evidence().get("ok", false), "independent reproduction")
	sample(true)
	check(panel.milk_fraction.visible and panel.lime_tanks.visible and panel.lime_residence.visible, "mother bench has the same three inputs")
	assign(25,3,30)
	check(panel.distill_with_lime().get("ok", false), "mother bench finite lime operation")
	check(panel.lime_unvalidated.visible, "mother bench scope marker")
	clean(panel)

	await screen("pilot")
	panel.load_conditions(panel.session.get_state().default_conditions)
	inputs()
	check(panel.lime.value == 1.0, "standard pilot keeps lime ratio one")
	assign(20,2,45)
	panel.expected.value = 50
	panel.tolerance.value = 50
	check(panel.predict().get("ok", false), "prospective pilot prediction")
	check(panel.run_pilot().get("ok", false), "standard pilot with new inputs")
	check(panel.record_pilot().get("ok", false), "record standard pilot")
	check(panel.lime_unvalidated.visible, "standard pilot scope marker")
	var matched: Dictionary = panel.session.prediction_view(notes.notebook, JSON.stringify(panel.conditions()), true)
	check(matched.get("status") == "estimate", "same recorded lime configuration predicts")
	for change in [[panel.milk_fraction,21],[panel.lime_tanks,3],[panel.lime_residence,46]]:
		var control: SpinBox = change[0]
		var old := control.value
		control.value = change[1]
		var other: Dictionary = panel.session.prediction_view(notes.notebook, JSON.stringify(panel.conditions()), true)
		check(other.get("status") != "estimate", "a changed lime configuration does not use the single record")
		control.value = old
	sample(true)
	check(panel.lime.value == 1.1, "mother pilot keeps existing improved default")
	assign(30,4,60)
	panel.preheater_stages.value = 4
	check(panel.run_pilot().get("ok", false), "mother pilot with new inputs")
	check(panel.record_pilot().get("ok", false), "record mother pilot")
	check(panel.lime_unvalidated.visible, "mother pilot scope marker")
	await scroll_to(panel.find_child("LimeParticleEstimate", true, false))
	await capture("pilot-lime-stage")
	clean(panel)
	for native: RefCounted in [notes.ensure_recovery(), notes.ensure_preheater()]:
		var shown := JSON.stringify(native.get_state())
		for token in ["lime_consumed_mol", "lime_kinetic_scales", "surface_flux", "residual_ammonia_mol", "unreacted_lime"]:
			check(not shown.contains(token), "public state excludes " + token)
	var records: Array = notes.notebook.get_state().records.duplicate(true)
	check(notes.save_workspace("user://proc4c-workspace.json").get("ok", false), "save new input records")
	check(notes.load_workspace("user://proc4c-workspace.json").get("ok", false), "load new input records")
	check(notes.notebook.get_state().records == records, "all saved operations and readings remain identical")
	var restored: Dictionary = notes.ensure_recovery().get_state().conditions.lime_stage
	check(is_equal_approx(float(restored.solids_mass_fraction), 0.2) and int(restored.tanks) == 2 and float(restored.residence_time_s) == 2700.0, "standard session restores all three inputs")
	var mother_inputs: Dictionary = notes.ensure_preheater().get_state().pilot.conditions.lime_stage
	check(is_equal_approx(float(mother_inputs.solids_mass_fraction), 0.3) and int(mother_inputs.tanks) == 4 and float(mother_inputs.residence_time_s) == 3600.0, "mother record restores all three inputs")

	await scene("research_notebook")
	var view: Control = current_scene
	view.refresh()
	var names := load("res://scripts/research_notebook.gd")
	for key in ["lime_milk_fraction","lime_tanks","lime_residence"]:
		var option := -1
		for index in range(view._x_axis.item_count):
			if str(view._x_axis.get_item_metadata(index)).ends_with("." + key): option = index; break
		check(option >= 0, "graph offers " + key)
		if option < 0: continue
		view._x_axis.select(option)
		view.selected_records = [int(records[-1].metadata.id)]
		var measured := {"vessel": "recovery-absorber", "instrument": "pilot-measured-total-recovery"}
		var ids: Array[int] = [int(records[-1].metadata.id)]
		var series: Dictionary = view._graph_series(ids, measured)
		check(series.get("ok", false) and not series.series.points.is_empty(), "new condition axis pairs actual readings " + key)
		if series.get("ok", false) and not series.series.points.is_empty():
			var expected := {"lime_milk_fraction":30.0,"lime_tanks":4.0,"lime_residence":3600.0}
			check(float(series.series.points[0].x.value) == expected[key], "axis uses recorded input " + key)
		check(view._x_axis.get_item_text(option).contains(names.parameter_name(key)), "axis uses approved display name " + key)
	view.select_record(int(records[-1].metadata.id))
	view._expanded_steps[0] = true
	view._render_detail()
	for index in range(view._y_axis.item_count):
		var target: Variant = view._y_axis.get_item_metadata(index)
		if target is Dictionary and target.get("instrument") == "pilot-measured-total-recovery":
			view._y_axis.select(index)
			break
	view.update_graph()
	check(not view.graph.points.is_empty() and view.graph.x_unit == "Second", "actual chart draws the new recorded residence axis")
	clean(view)
	view._x_axis.show_popup()
	for index in range(3): await process_frame
	check(view._x_axis.get_popup().size.y <= 420, "axis menu remains inside its maximum height")
	await capture("notebook-axes")
	view._x_axis.get_popup().hide()

	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox,region,study).get("ok", false), "pay and complete source surveys")
	var candidate := Fixture.shore_candidate(study)
	await scene("location_study")
	view = current_scene
	var found := false
	for index in range(view.notebook_source.item_count):
		var option: Variant = view.notebook_source.get_item_metadata(index)
		if option is Dictionary and option.get("lime_stage") is Dictionary and int(option.lime_stage.tanks) == 4:
			view.notebook_source.select(index)
			view.notebook_source.item_selected.emit(index)
			found = true
			break
	check(found, "location choices include the recorded lime apparatus")
	var adopted: Dictionary = view.selected_conditions().lime_stage
	check(is_equal_approx(float(adopted.solids_mass_fraction), 0.3) and int(adopted.tanks) == 4 and float(adopted.residence_time_s) == 3600.0, "construction preserves the three conditions of the selected record")
	view.select_candidate(candidate)
	view.refresh()
	check(not view.result.after.get("unestimated", true), "same mother pilot configuration supplies the comparison estimate")
	check(int(view.selected_conditions().preheater_stages) == 4, "recorded pre-heater and lime configuration stay together")
	check(view.investment.visible and view.investment.text == view.investment_text(view._intake_quote), "initial investment under the total")
	check(view.investment.get_index() == view.selected_total.get_index()+1, "investment line directly follows total")
	check(view.investment_warning.visible and view.investment_warning.text == T.phrase("location_study.investment.insufficient"), "insufficient cash has approved warning")
	await scroll_to(view.investment_warning)
	await capture("location-investment")
	clean(view)
	var quote: Dictionary = view.request_construction()
	check(quote.get("ok", false), "construction quote")
	var dialog: ConfirmationDialog = view.find_child("FactoryConstructionConfirmation", true, false)
	check(dialog != null and dialog.find_child("ConstructionInitialInvestment",true,false).text == view.investment_text(quote), "confirmation shows investment and current funds")
	check(dialog.find_child("ConstructionInvestmentFunds",true,false).visible, "confirmation has insufficient funds warning")
	clean(dialog)
	await scroll_to(dialog.find_child("ConstructionInvestmentFunds",true,false))
	check(dialog.find_child("ConstructionContentScroll",true,false).get_global_rect().end.y <= dialog.get_ok_button().get_global_rect().position.y, "scrolling construction text stays above confirmation buttons")
	await capture("construction-investment")
	check(sandbox.borrow_loan("long").get("ok", false), "real loan changes available funds")
	view.refresh()
	if view.investment_warning.visible:
		check(sandbox.borrow_loan("medium").get("ok", false), "additional real construction finance")
		view.refresh()
	check(not view.investment_warning.visible, "affordable investment clears warning")
	check(view.investment.text == view.investment_text(view._intake_quote), "cash display refreshes after actual finance")
	check(dialog.find_child("ConstructionInitialInvestment",true,false).text == view.investment_text(view.construction_quote), "open confirmation refreshes current funds")
	check(not dialog.find_child("ConstructionInvestmentFunds",true,false).visible, "open confirmation clears its funds warning")
	dialog.queue_free()
	print("PROC4C PASS / %d checks" % checks if failures == 0 else "PROC4C FAILED / %d failures" % failures)
	quit(0 if failures == 0 else 1)
