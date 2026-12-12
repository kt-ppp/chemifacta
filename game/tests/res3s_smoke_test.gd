extends "res://tests/fix9s_smoke_test.gd"
## RES3a (docs/process/RES3.md): the water bench. A water sample of region 1 (a lake), of
## region 3 (no research station: it travels with its analysis) and of region 6 (a station:
## it is sent by hand) is taken onto the bench through the panel; analyses of a lot take
## days, show a value with its uncertainty and never the composition; the bench is saved and
## restored byte for byte.


func run() -> void:
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	check(sandbox.start_new().get("ok", false), "RES3 new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "RES3 loan " + loan)
	sandbox.background_compute = false
	sandbox.research_time = false
	if not ok(W3.survey_parties(sandbox, [PLATEAU]), "RES3 survey parties"): finish(); return
	check(W3.finish_expeditions(sandbox, [HILLS, PLATEAU]), "RES3 expeditions arrived")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "RES3 base in region 3")
	check(sandbox.establish_base(PLATEAU, "research_station").get("ok", false), "RES3 research station in region 6")
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	# One water sample in each region (the lake of the region).
	var taken := {}
	for number in [1, HILLS, PLATEAU]:
		check(regions.set_region(number).get("ok", false), "RES3 show region %d" % number)
		var lakes: Array = regions.dto.lakes
		if not ok(not lakes.is_empty(), "RES3 region %d has a lake" % number): finish(); return
		var survey: Dictionary = regions.survey(Vector2(float(lakes[0].x_m), float(lakes[0].z_m)))
		if not ok(survey.get("ok", false), "RES3 survey in region %d %s" % [number, JSON.stringify(survey.get("error", {}))]): finish(); return
		taken[number] = survey
	var last_due := 0
	for number in taken:
		last_due = maxi(last_due, int(taken[number].get("due_day", int(sandbox.state().day) + 2)))
	check(W2.advance_until(sandbox, last_due + 1), "RES3 the reports arrive")
	await water_bench()
	finish()


func finish() -> void:
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("RES3S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func open_water() -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenWater"), "RES3 the water bench opens from the menu")
	await frames()
	var panel: Control = current_scene.find_child("WaterPanel", true, false)
	ok(panel != null, "RES3 the panel is there")
	return panel


func lines(box: Node) -> Array:
	var out := []
	for child in box.get_children():
		if child is Label: out.append(child.text)
	return out


func water_bench() -> void:
	var panel := await open_water()
	if panel == null: return
	var items: Array = panel.sample_items()
	var places := {}
	for item: Dictionary in items: places[int(item.region)] = str(item.place)
	# The station's water waits at the station; the others are at the laboratory.
	check(places.get(1, "") == "center" and places.get(HILLS, "") == "center", "RES3 regions 1 and 3 are at the laboratory: " + str(places))
	check(places.get(PLATEAU, "") == "station", "RES3 region 6 waits at its station: " + str(places))
	# The station sample cannot be taken in, but can be sent.
	var plateau: Dictionary = items.filter(func(i): return int(i.region) == PLATEAU)[0]
	var early: Dictionary = panel.take_sample(plateau)
	check(not early.get("ok", false) and str(early.error.code) == "at_station", "RES3 taking it in at the station is refused: " + JSON.stringify(early))
	check(panel.status.text == tr("adv_panel.refusal.at_station"), "RES3 the refusal is told: " + panel.status.text)
	var sent: Dictionary = panel.ship_sample(plateau)
	if not ok(sent.get("ok", false), "RES3 the water is sent " + JSON.stringify(sent)): return
	# Region 1 and region 3: take them in.
	for number in [1, HILLS]:
		var item: Dictionary = panel.sample_items().filter(func(i): return int(i.region) == number)[0]
		var taken: Dictionary = panel.take_sample(item)
		check(taken.get("ok", false), "RES3 the bench takes the water of region %d in %s" % [number, JSON.stringify(taken.get("error", {}))])
		var again: Dictionary = panel.session.receive_remote_sample(sandbox.session, number, int(item.survey_id), 1) if number != 1 else panel.session.receive_survey_sample(regions.view_session(), int(item.survey_id), 1)
		check(not again.get("ok", false), "RES3 once only (region %d)" % number)
	var state: Dictionary = panel.session.state(int(sandbox.state().day))
	check(state.lots.size() == 2, "RES3 two lots are on the bench")
	check(state.lots[0].remaining_ml == 10000.0, "RES3 a lot holds the 10 L")
	check(not JSON.stringify(state).contains("composition") and not JSON.stringify(state).contains("salts"), "RES3 the screen is not told a composition")
	# RES3b: an analysis is research work of the laboratory. It is asked for with the
	# economy, the aliquot leaves the lot now, and the result is told when the work ends.
	var day := int(sandbox.state().day)
	var lot_id := int(state.lots[0].id)
	# RT2: a titration is told the same day, a standing precipitate the next.
	var today: Dictionary = panel.session.estimate(sandbox.session, lot_id, "chloride", 10.0, day)
	var tomorrow: Dictionary = panel.session.estimate(sandbox.session, lot_id, "sulfate", 200.0, day)
	check(today.get("ok", false) and int(today.result_day) == day and tomorrow.get("ok", false) and int(tomorrow.result_day) == day + 1, "RT2 the water analyses' days " + JSON.stringify([today, tomorrow]))
	# The rest is the waiting screen's: no working day, so every request waits.
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	var quote: Dictionary = panel.session.estimate(sandbox.session, lot_id, "chloride", 10.0, day)
	check(quote.get("ok", false) and int(quote.result_day) > day and int(quote.cost) > 0, "RES3b the analysis is quoted " + JSON.stringify(quote))
	var first: Dictionary = panel.session.analyze(sandbox.session, lot_id, "chloride", 10.0, day)
	check(first.get("ok", false), "RES3b the chloride analysis is asked for " + JSON.stringify(first.get("error", {})))
	var lot: Dictionary = first.lots[0]
	check(float(lot.remaining_ml) == 9990.0, "RES3b the aliquot left the lot")
	var assay: Dictionary = lot.assays[0]
	check(not assay.ready and not assay.has("value") and assay.has("job"), "RES3b no result until the work ends: " + JSON.stringify(assay))
	check(panel.session.has_pending(), "RES3b the bench waits for the work")
	var second: Dictionary = panel.session.analyze(sandbox.session, lot_id, "chloride", 10.0, day)
	check(second.get("ok", false), "RES3b the analysis is repeated")
	# The sulfate (evaporation and standing) and the hardness after boiling.
	var sulfate: Dictionary = panel.session.analyze(sandbox.session, lot_id, "sulfate", 200.0, day)
	check(sulfate.get("ok", false), "RES3b the sulfate analysis is asked for")
	var permanent: Dictionary = panel.session.analyze(sandbox.session, lot_id, "hardness_permanent", 50.0, day)
	check(permanent.get("ok", false), "RES3b the boiled hardness is asked for " + JSON.stringify(permanent.get("error", {})))
	# A wrong aliquot is refused and nothing is asked for.
	var wrong: Dictionary = panel.session.analyze(sandbox.session, lot_id, "chloride", 500.0, day)
	check(not wrong.get("ok", false) and str(wrong.error.code) == "aliquot_range", "RES3 an aliquot outside the glassware is refused")
	# The days pass: the work ends, the results come in, each leaves one notebook record.
	var guard := 0
	while panel.session.has_pending() and guard < 30:
		check(sandbox.advance_days(1).get("ok", false), "RES3b a day passes")
		guard += 1
	check(not panel.session.has_pending() and guard > 0, "RES3b the analyses end after %d days" % guard)
	var done: Dictionary = panel.session.state(int(sandbox.state().day))
	var assays: Array = done.lots[0].assays
	check(assays.size() == 4 and assays.all(func(a): return a.ready), "RES3b every result is told: " + JSON.stringify(assays))
	check(not JSON.stringify(done).contains("composition") and not JSON.stringify(done).contains("salts"), "RES3b the screen is still not told a composition")
	# The panel shows the results as sentences.
	panel.refresh()
	check(panel.result_box.get_child_count() >= 3, "RES3 the results are listed")
	# Saved and restored: the same bytes.
	var saved: String = panel.session.export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "RES3 the workspace saves")
	var restored: RefCounted = ClassDB.instantiate("WaterBenchSession")
	check(restored.restore_json(saved).get("ok", false), "RES3 the bench restores")
	check(restored.export_json() == saved, "RES3 the restored bench has the same bytes")
	var audit: Dictionary = sandbox.planet_audit()
	check(audit.get("ok", false), "RES3 the planet's books balance")
	# The sent water arrives and is taken in.
	check(W2.advance_until(sandbox, int(sent.arrive_day) + 1), "RES3 the sent water arrives")
	panel = await open_water()
	var arrived: Array = panel.sample_items().filter(func(i): return int(i.region) == PLATEAU)
	if not ok(arrived.size() == 1 and str(arrived[0].place) == "center", "RES3 it is at the laboratory: " + str(arrived)): return
	check(panel.take_sample(arrived[0]).get("ok", false), "RES3 the bench takes it in")
	check(panel.session.state(int(sandbox.state().day)).lots.size() == 3, "RES3 three lots")
