extends SceneTree
var checks := 0
var failures := 0
var view: Control

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, message: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: M12UI " + message)

func settle() -> void:
	for index in range(8): await process_frame

func run() -> void:
	root.size = Vector2i(1280,720)
	var session: RefCounted = ClassDB.instantiate("IndustrySession")
	var started: Dictionary = session.start_demo(0x4348454d)
	check(started.get("ok",false),"explicit isolated demo starts")
	if not started.get("ok",false):
		printerr(started)
		quit(1)
		return
	var result: Dictionary = session.evaluate({"route":"solvay","recovery_before":0.8,"recovery_after":0.995})
	check(result.ok,"evaluate physical recovery change")
	check(result.options.ammonia_price == started.options.ammonia_price,"comparison retains the configured initial ammonia price")
	check(result.before.best != null and result.after.best != null,"both stages feasible")
	check(result.after.best.total_cost_per_t < result.before.best.total_cost_per_t,"research reduces selected Solvay cost")
	var both_routes: Dictionary = session.evaluate({"recovery_before":0.8,"recovery_after":0.995})
	# ECON2c: Sicilian sulfur at the deposit is 2.17 silver/kg (it was the 1861 London price,
	# 6.30), so the sulfate route stays the cheaper at 0.995; only a complete recovery
	# switches impure region-1 brine to the ammonia route.
	check(both_routes.ok and str(both_routes.before.best.route) == "leblanc" and str(both_routes.after.best.route) == "leblanc","impure region-1 brine keeps the sulfate route at 0.995 (sulfur at 2.17)")
	var complete_recovery: Dictionary = session.evaluate({"recovery_before":0.8,"recovery_after":1.0})
	check(complete_recovery.ok and str(complete_recovery.before.best.route) == "leblanc" and str(complete_recovery.after.best.route) == "solvay","impure region-1 brine switches from the sulfate route to the ammonia route at a complete recovery")
	result = both_routes
	for stage: Dictionary in [result.before,result.after]:
		for candidate: Dictionary in stage.candidates:
			var sum := 0.0
			for value: Variant in candidate.cost_groups.values(): sum += float(value)
			check(absf(sum - float(candidate.total_cost_per_t)) < 1e-7,"cost groups sum to total")
			var ledger_sum := 0.0
			for value: Variant in candidate.cost_ledger.values(): ledger_sum += float(value)
			check(absf(ledger_sum - float(candidate.total_cost_per_t)) < 1e-7,"complete ledger sums to total")
			for flow: Dictionary in candidate.flows:
				check(float(flow.distance_km) >= 0 and float(flow.kg_per_t) >= 0,"route lengths and quantities are nonnegative")
	check(not result.explanation.is_empty(),"API explains movement")
	check(result.break_even.size()==2,"two research-stage price crossings")
	for branch: Dictionary in result.break_even:
		if branch.ammonia_price_per_kg != null:
			var intersection := float(branch.solvay_cost_without_ammonia) + float(branch.ammonia_kg_per_t)*float(branch.ammonia_price_per_kg)
			check(absf(intersection-float(branch.leblanc_cost_per_t))<1e-7,"branch price reproduces old route cost")
	var unavailable: Dictionary = session.evaluate({"known_limestone":false})
	check(unavailable.ok and unavailable.before.candidates.is_empty() and unavailable.after.candidates.is_empty(),"unobserved limestone cannot supply either route")
	check(unavailable.before.best_id == null and unavailable.after.best_id == null,"no fabricated best without knowledge")
	var blank: Dictionary = session.start_unsurveyed(0x4348454d)
	check(blank.ok and blank.before.candidates.is_empty() and blank.after.candidates.is_empty(),"unsurveyed session cannot use hidden resources")
	var private_names := JSON.stringify(blank)
	for forbidden in ["resource_mass_grams","grade_ppm","stock","deposits","depth_mm"]:
		check(not private_names.contains('"'+forbidden+'"'),"no hidden field " + forbidden)
	check(not session.evaluate({"recovery_after":1.01}).get("ok",true),"invalid recovery rejected")
	var recovery: RefCounted = ClassDB.instantiate("RecoverySession")
	var defaults: Dictionary = recovery.get_state().default_conditions
	var improved: Dictionary = JSON.parse_string(recovery.improved_conditions())
	session.start_demo(0x4348454d)
	var conditions := {"before_conditions":JSON.stringify(defaults), "after_conditions":JSON.stringify(improved)}
	# LOC1: without records of the conditions the ammonia process has no cost.
	var unrecorded: Dictionary = session.evaluate(conditions)
	check(unrecorded.get("ok",false) and unrecorded.before.unestimated and unrecorded.after.unestimated,"unrecorded operating conditions are not estimated")
	check(unrecorded.before.recovery == null and unrecorded.after.recovery == null,"no model recovery without records")
	for stage: Dictionary in [unrecorded.before,unrecorded.after]:
		for alternative: Dictionary in stage.alternatives:
			check(alternative.route == "leblanc","no ammonia-process cost without records")
		for candidate: Dictionary in stage.candidates:
			check(candidate.get("unestimated_routes",[]) == ["solvay"],"every site marks the unestimated ammonia process")
	for branch: Dictionary in unrecorded.break_even:
		check(branch.unestimated and branch.ammonia_price_per_kg == null and branch.solvay_cost_without_ammonia == null,"no ammonia-process break-even without records")
	# Records of the default and improved conditions at the model's values
	# (tests/fixtures/loc1_m12ui_notebook.json, kept current by the Rust test
	# m12ui_notebook_fixture_is_current): the costs equal the model's.
	var records: RefCounted = ClassDB.instantiate("NotebookSession")
	check(records.restore_json(FileAccess.get_file_as_string("res://tests/fixtures/loc1_m12ui_notebook.json")).get("ok",false),"recorded operating conditions load")
	var operating: Dictionary = session.evaluate_recorded(conditions, records)
	check(operating.get("ok",false),"shared chemical operating conditions evaluate")
	check(operating.before.recovery != null and operating.before.recovery < operating.after.recovery,"operating conditions produce recovery without research flag")
	check(operating.before.recovery == operating.before.prediction.fraction and operating.after.recovery == operating.after.prediction.fraction,"the costs use the recorded estimates")
	# T1b.1/T1c (docs/logistics/T1b.md 11, T1c.md): the lake shore's site
	# stands 1 m above the water (0.9 km inland) and takes its fresh water from
	# the construction's default intake (OPS1). Facts that do not hang on the
	# exact data, not ranks: research keeps the city's Leblanc process best,
	# and it lowers the shore site's cost per t (its best process: Leblanc
	# before, the ammonia process after) and its gap to the best. The brine pipe (the gap shrinks further) and the
	# intake matching the construction quote are checked in chemifacta-godot
	# industry_session (`research_and_a_short_brine_pipe_at_the_shore_site`,
	# `the_location_study_carries_water_from_the_construction_intake`).
	var shore_cost := func(stage: Dictionary) -> float:
		for item: Dictionary in stage.alternatives:
			if int(item.id) == 13281 and str(item.get("route", "")) == "solvay": return float(item.total_cost_per_t)
		return INF
	check(operating.before.best_id == operating.after.best_id, "research alone keeps the best candidate")
	check(str(operating.before.best.route) == "leblanc" and str(operating.after.best.route) == "leblanc", "the best stays the Leblanc process")
	check(shore_cost.call(operating.after) < shore_cost.call(operating.before), "research lowers the Solvay cost at the shore site")
	check(shore_cost.call(operating.after) - float(operating.after.best.total_cost_per_t) < shore_cost.call(operating.before) - float(operating.before.best.total_cost_per_t), "the gap to the best shrinks with research")
	# Public screen and navigation must leave actual player world knowledge intact.
	var region := root.get_node("RegionWorkspace")
	region.ensure_data()
	var knowledge_before: String = region.session.save_json()
	view = load("res://scenes/location_study.tscn").instantiate()
	root.add_child(view)
	await settle()
	check(not view.result.is_empty(),"new screen calculates actual industry result")
	check(is_equal_approx(view.price.value, float(started.options.ammonia_price)),"screen initializes ammonia price from the native configured comparison")
	check(view.result.before.best_id == view.result.after.best_id,"without a record both screen stages use identical default conditions")
	check(view.map.size.x >= 380 and view.map.size.y >= 320,"map retains readable minimum")
	check(view.map.get_global_rect().end.x <= 1280.1 and view.map.get_global_rect().end.y <= 720.1,"map fits 1280x720")
	check(view.price_chart.get_global_rect().end.y<=720.1,"sensitivity chart fits minimum resolution")
	check(view.find_child("LocationApproximation",true,false).text == str(TranslationServer.translate("location_study.build_ui.notice")),"global warning covers displayed numbers")
	check(not view.notebook_source.disabled and view.notebook_source.get_item_text(0) == str(TranslationServer.translate("contactor_picker.labels.labels")),"absent compatible pilot record uses explicit default operating conditions")
	# CH1c-2 (LOC1 6 章 1): the screen shows the costs it can estimate. Without
	# a record only the sulfate process has costs; the ammonia process is
	# marked 「？」 and has no cost, optimum or break-even price.
	view.set_stage("before")
	check(view.result.before.best != null and str(view.result.before.best.route) == "leblanc" and view.selected_id == int(view.result.before.best_id),"before tab: the sulfate optimum only, no fabricated ammonia-process optimum")
	view.set_stage("after")
	check(view.result.after.best != null and str(view.result.after.best.route) == "leblanc" and view.selected_id == int(view.result.after.best_id),"after tab: the sulfate optimum only, no fabricated ammonia-process optimum")
	check(view.selected().get("unestimated_routes", []) == ["solvay"] and view.chart.total > 0 and view.recovery_note.text == str(TranslationServer.translate("location_study.render_stage.unestimated")),"unmeasured operation: the ammonia process has no cost, the sulfate ledger is shown")
	for stage in ["before", "after"]:
		for alternative: Dictionary in view.result[stage].alternatives:
			check(str(alternative.route) == "leblanc", stage + ": no ammonia-process ledger without measurements")
	check(view.recovery_value.text == str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_UNMEASURED")) and view.result.after.recovery == null,"screen does not expose true chemical recovery without measurements")
	var withheld := true
	for row: Dictionary in view.result.break_even:
		if not row.get("unestimated", false) or row.get("ammonia_price_per_kg") != null: withheld = false
	check(withheld,"dependent ammonia price crossing is withheld without observations")
	var other_id := -1
	for candidate: Dictionary in view.result.after.candidates:
		if candidate.id != view.selected_id:
			other_id = int(candidate.id)
			break
	view.select_candidate(other_id)
	check(view.selected_id==other_id and not view.selected().is_empty(),"map selection changes candidate detail")
	view.notebook_source.select(0)
	view.refresh()
	check(view.result.before.best_id == view.result.after.best_id,"identical operating conditions produce identical optimum")
	view.notebook_source.select(0)
	view.refresh()
	view.knowledge.button_pressed = false
	view.refresh()
	check(view.selected().is_empty() and view.selected_total.text==str(TranslationServer.translate("location_study.render_stage.selected_total_text")),"knowledge removal clears stale costs/routes")
	view.knowledge.button_pressed = true
	view.refresh()
	check(not view.selected().is_empty(),"knowledge restoration re-evaluates")
	check(region.session.save_json()==knowledge_before,"demo cannot mutate real player world or surveys")
	# Wider desktop layout is supported by the same containers.
	root.size = Vector2i(1600,900)
	await settle()
	check(view.map.size.x > 380 and view.map.get_global_rect().end.x <= 1600.1,"responsive wider desktop")
	check(view._route_name({"route": "saltworks"}) == str(TranslationServer.translate("RUST_INDUSTRY_ROUTE_SALTWORKS")), "saltworks route name")
	var sw_defaults: Dictionary = view.saltworks_conditions()
	check(is_zero_approx(float(sw_defaults.solar_fraction)) and is_equal_approx(float(sw_defaults.crystallization_water_removal_fraction), 0.85) and is_equal_approx(float(sw_defaults.bittern_purge_fraction), 1.0) and is_equal_approx(float(sw_defaults.retained_liquor_fraction), 0.10) and is_zero_approx(float(sw_defaults.wash_water_per_solid_mass)) and is_zero_approx(float(sw_defaults.drying_fraction)), "saltworks condition defaults match SaltworksConditions::traditional")
	view.free()
	# UI3 (docs/design/ui3-background-compute.md): the demo screen opens at
	# once and calculates its comparison off the main thread: the
	# synchronous comparison's table, the price of the configured comparison.
	var sandbox := root.get_node("SandboxWorkspace")
	sandbox.background_compute = true
	var ui3: Control = load("res://scenes/location_study.tscn").instantiate()
	ui3.hold_results = true
	root.add_child(ui3)
	check(ui3.computing and ui3.result.is_empty() and ui3.status.text == str(TranslationServer.translate("location_study.refresh.computing")), "UI3 the demo opens before its comparison")
	check(is_equal_approx(ui3.price.value, float(started.options.ammonia_price)), "UI3 the opening sets the configured ammonia price")
	ui3.hold_results = false
	var deadline := Time.get_ticks_msec() + 120000
	while ui3.computing and Time.get_ticks_msec() < deadline: await process_frame
	check(not ui3.computing and JSON.stringify(ui3.result, "", true, true) == JSON.stringify(ui3.session.evaluate_known(ui3.options(), root.get_node("NotebookWorkspace").notebook), "", true, true), "UI3 the demo's table is the synchronous comparison")
	check(not ui3.result.is_empty() and is_equal_approx(ui3.map.modulate.a, 1.0), "UI3 the table at full opacity once calculated")
	ui3.free()
	sandbox.background_compute = false
	print("M12UI PASS %d checks" % checks if failures==0 else "FAIL: M12UI %d / %d" % [failures,checks])
	quit(0 if failures==0 else 1)
