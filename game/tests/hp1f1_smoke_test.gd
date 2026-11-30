extends SceneTree
## HP1f-1 smoke test & screenshot capture (docs/design/hp1-high-pressure.md
## 「HP1f の方針」 and the HP1f-1.1・1.2 texts):
## - HP1f-1.1, in region 3: 「アンモニア（石炭）」 before and after the coke
##   ovens have carbonized the coal, the build form's 「水素の出どころ」
##   「石炭の合成ガス」, the works' day rows and its stoppage sentences.
## With an output directory argument, saves the `hp1f1-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const SHOTS := 5
## The region of the coal works (its coal cokes).
const PLANT := 3
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: HP1F1 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in range(frames): await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Window and not (node as Window).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is OptionButton:
		for i in range((node as OptionButton).item_count):
			text += (node as OptionButton).get_item_text(i) + "\n"
	elif node is AcceptDialog:
		text += (node as AcceptDialog).title + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text


func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "works.", "location_study.", "hp_panel.", "coal_panel.", "ammonia_coal", "ammonia_works", "coal-", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("HP1F1 capture: ", file_name)


func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		(scroll as ScrollContainer).ensure_control_visible(control)
	await settle()


## Scroll so that `last` shows, then back so that `first` shows.
func show_rows(view: Node, first: String, last: String) -> void:
	for node_name: String in [last, first]:
		var control := view.find_child(node_name, true, false) as Control
		if control != null: await scroll_to(control)


func _choose(control: OptionButton, data: Variant) -> bool:
	for i in range(control.item_count):
		if control.get_item_metadata(i) == data:
			control.select(i)
			control.item_selected.emit(i)
			return true
	return false


func _text_of(view: Node, node_name: String) -> String:
	var node := view.find_child(node_name, true, false)
	return str(node.text) if node is Label or node is Button else ""


func _starts(view: Node, node_name: String, key: String) -> void:
	var shown := _text_of(view, node_name)
	check(shown.begins_with(tr(key).get_slice("%", 0)) and not shown.is_empty(), node_name + " shown: " + shown)


func _works_by_id(session: RefCounted, works_id: int) -> Dictionary:
	var read: Dictionary = session.call("works_in", region.session, PLANT)
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == works_id:
			return w
	return {}


## A day with region 3's mines' yards taken into the warehouse.
func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for mine: Dictionary in session.call("mines_in", region.session, PLANT).get("mines", []):
			if float(mine.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, PLANT, int(mine.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance a day")


## The location study's coal comparison with steam; its view.
func _coal_study() -> Control:
	await screen("location_study")
	var view: Control = current_scene
	check(_choose(view.route, "ammonia_coal"), "the coal ammonia route")
	check(view.route.get_item_text(view.route.selected) == tr("location_study.build_controls.ammonia_coal"), "route name")
	_choose(view.elec_power, "steam")
	await settle()
	view.refresh()
	await settle()
	view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
	await settle()
	return view


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d HP1f-1 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER HP1F1 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("HP1F1 PASS")
	quit(0 if failures == 0 else 1)


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	if not output.is_empty():
		DirAccess.make_dir_recursive_absolute(output)
	TranslationServer.set_locale("ja")
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = false
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "loan " + loan)
	await coal_works()
	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of HP1F1")
	finish()


## HP1f-1.1: the coal synthesis gas works in region 3.
func coal_works() -> void:
	var notes: Node = root.get_node("NotebookWorkspace")
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(PLANT).get("ok", false), "expedition to region 3")
	if not check(W3.finish_expeditions(sandbox, [PLANT]), "region 3 surveyed"): return
	check(sandbox.establish_base(PLANT, "factory_site").get("ok", false), "establish region 3")
	# Region 1's soda ash (a Leblanc works on its lead chamber's acid).
	check(region.set_region(1).get("ok", false), "show region 1")
	check(Fixture.survey_sources(sandbox, region, Fixture.comparison(region)).get("ok", false), "region 1 survey")
	region.refresh_view()
	var pilot: Dictionary = notes.ensure_sulfuric().get_state().pilot_conditions
	var chambers: Dictionary = sandbox.compare_lead_chamber_sites(pilot, 1.0)
	if not check(chambers.get("ok", false) and not chambers.get("sites", []).is_empty(), "lead chamber sites"): return
	var city := int(chambers.sites[0].candidate_id)
	check(sandbox.build_lead_chamber(city, pilot, 0.25).get("ok", false), "build lead chamber")
	check(sandbox.build_factory(city, "leblanc", 0.995, 0.25).get("ok", false), "build Leblanc works")
	# Region 3: coal and limestone mines and a lime kiln (the coal and the
	# limestone surveyed where they lie).
	check(region.set_region(PLANT).get("ok", false), "show region 3")
	var mines := {}
	for at: Vector2 in [Vector2(12500, 30000), Vector2(28250, 25500)]:
		var survey: Dictionary = region.survey(at)
		if not check(survey.get("ok", false), "survey region 3 at %s: %s" % [at, JSON.stringify(survey.get("error", {}))]): return
		check(W2.advance_until(sandbox, int(survey.due_day) + 1), "the survey's report")
		region.refresh_view()
		var read: Dictionary = session.call("mine_site_in", region.session, PLANT, roundi(at.x), roundi(at.y))
		if not check(read.get("ok", false), "region 3 deposit at %s: %s" % [at, JSON.stringify(read)]): return
		var coal_deposit := str(read.get("mineral", "")) == "coal"
		var built: Dictionary = session.call("build_mine_in", region.session, PLANT, int(read.deposit_id), 12.0 if coal_deposit else 6.0)
		if not check(built.get("ok", false), "build a region 3 mine: " + JSON.stringify(built)): return
		check(session.call("set_mine_output_in", region.session, PLANT, int(built.mine_id), "lots").get("ok", false), "mine lots")
		mines[str(read.mineral)] = at
	if not check(mines.has("coal") and mines.has("limestone"), "region 3 coal and limestone mines: " + str(mines)): return
	var lime_at: Vector2 = mines.limestone
	var coal_at: Vector2 = mines.coal
	check(session.call("build_lime_kiln_in", region.session, PLANT, roundi(lime_at.x), roundi(lime_at.y), 2.0, "coal").get("ok", false), "build lime kiln")
	_advance(session, 2)

	# Before the coke ovens: no coke is known.
	var view: Control = await _coal_study()
	check(view.selected().get("unestimated", true), "unestimated without a coked coal")
	check(view.legend.text == tr("location_study.ammonia_coal.unestimated"), "unestimated sentence: " + view.legend.text)
	# The analysis not yet made: every point keeps 「？」.
	var before: Dictionary = view.result.get(view.stage_key, {})
	check(not before.get("candidates", []).is_empty() and before.get("candidates", []).all(func(c: Dictionary): return not c.has("site_shortage")), "no point is a cross before the coke is known")
	clean(view, "unestimated comparison")
	await shot("hp1f1-compare-unknown.png")

	var ovens: Dictionary = session.call("build_works_in", region.session, PLANT, "coke_ovens", roundi(coal_at.x), roundi(coal_at.y), 5.0, -1)
	if not check(ovens.get("ok", false), "build coke ovens: " + JSON.stringify(ovens)): return
	_advance(session, 3)

	view = await _coal_study()
	var best: Dictionary = view.selected()
	if not check(best.has("total_cost_per_t"), "a coal estimate: " + JSON.stringify(best)): return
	check(view.energy.text.contains("%s %s" % [tr("works.ammonia.source"), tr("works.ammonia.source.coal")]), "the source line: " + view.energy.text)
	check(view.energy.text.contains(tr("works.ammonia.coke_line").get_slice("%s", 0)), "coke line: " + view.energy.text)
	check(view.energy.text.contains(tr("works.ammonia.steam_coal_line").get_slice("%s", 0)), "boiler coal line")
	var materials: Array = best.get("flows", []).map(func(f: Dictionary): return str(f.material))
	check("coke" in materials and "coal" in materials and "soda_ash" in materials, "coke, coal and soda ash hauls: " + str(materials))
	check(view.ammonia_build_button.visible, "the ammonia works button")
	# A point alone without an estimate is a cross, and says what it lacks.
	var stage: Dictionary = view.result.get(view.stage_key, {})
	var without: Array = stage.get("candidates", []).filter(func(c: Dictionary): return bool(c.get("unestimated", false)))
	check(not without.is_empty() and without.all(func(c: Dictionary): return str(c.get("site_shortage", "-")) in ["water", "road", "no_place"]), "points alone are crosses")
	var dry: Array = without.filter(func(c: Dictionary): return str(c.get("site_shortage", "")) == "water")
	if check(not dry.is_empty(), "a point short of river water"):
		view.select_candidate(int(dry[0].id))
		await settle()
		var sentence := tr("location_study.ammonia_coal.no_water") % load("res://scripts/sandbox_bar.gd").grouped("%.0f" % float(dry[0].water_t_per_day))
		check(float(dry[0].water_t_per_day) > 100.0, "the day's river water: %s" % str(dry[0].water_t_per_day))
		check(view.legend.text == sentence and view.recovery_note.visible and view.recovery_note.text == sentence, "river water sentence: " + view.legend.text)
		check(view.selected_total.text.is_empty(), "no 「？」 beside a cross: " + view.selected_total.text)
		clean(view, "coal comparison, short of water")
		await shot("hp1f1-compare-water.png")
		view.select_candidate(view._best_id(stage))
		await settle()
	var roadless: Dictionary = {"site_shortage": "road"}
	check(view.ammonia_unestimated_text(stage, roadless) == tr("location_study.ammonia_coal.no_road"), "road sentence")
	check(view.ammonia_unestimated_text(stage, {"site_shortage": "no_place"}) == tr("location_study.ammonia_coal.no_place"), "no place sentence")
	clean(view, "coal comparison")
	await shot("hp1f1-compare.png")

	# 「この場所にアンモニア合成工場を建てる」 takes the source to the form.
	var request: Dictionary = view.request_ammonia_build()
	check(str(request.get("kind", "")) == "ammonia_works" and str(request.get("source", "")) == "coal", "build request: " + JSON.stringify(request))
	await settle()
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel.current_kind() == "ammonia_works", "form takes the request"): return
	check(str(panel.ammonia.source.get_item_metadata(panel.ammonia.source.selected)) == "coal", "form takes the source")
	(panel.ammonia.kg as SpinBox).value = 20
	panel.requote()
	await settle()
	if not check(not panel.quote.is_empty(), "coal works quoted: " + panel.quote_error.text): return
	var coal_construction := int(panel.quote.construction_silver)
	_choose(panel.ammonia.source, "electrolysis")
	await settle()
	check(int(panel.quote.get("construction_silver", 0)) < coal_construction, "an electrolytic works costs less to build")
	_choose(panel.ammonia.source, "coal")
	await settle()
	await scroll_to(panel.build_button)
	await scroll_to(panel.kind_choice)
	clean(panel, "coal works form")
	await shot("hp1f1-form.png")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the coal works: " + JSON.stringify(built.get("error", {}))): return
	var works_id := int(built.works_id)

	# The soda ash from region 1; the works runs once it arrives.
	var soda := {}
	for _d in range(30):
		soda = W2.source(W2.region(sandbox.planet_state(), 1), "soda_ash")
		if not soda.is_empty() and float(soda.get("kg", 0.0)) > 200.0: break
		_advance(session, 1)
	if not check(not soda.is_empty() and float(soda.get("kg", 0.0)) > 200.0, "region 1 soda ash: " + str(soda)): return
	check(sandbox.send_shipment(1, PLANT, "road", str(soda.source), minf(1000.0, floorf(float(soda.kg) - 1.0))).get("ok", false), "ship soda ash to region 3")
	var record := {}
	for _d in range(30):
		_advance(session, 1)
		var last: Variant = _works_by_id(session, works_id).get("last")
		var a: Variant = (last as Dictionary).get("ammonia") if last is Dictionary else null
		if a is Dictionary and (a as Dictionary).get("coal_gas") is Dictionary:
			record = a
			break
	if not check(not record.is_empty(), "the coal works ran: " + JSON.stringify(_works_by_id(session, works_id))): return
	check(float(record.coal_gas.coke_t) > 0.0 and float(record.coal_gas.copper_makeup_kg) > 0.0, "coke and copper make-up")
	await screen("region_map")
	region.set_region(PLANT)
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(works_id)
	await settle()
	for row: Array in [["WorksNh3Output_%d", "works.ammonia.output_line"], ["WorksNh3Coke_%d", "works.ammonia.coke_line"], ["WorksNh3SteamCoal_%d", "works.ammonia.steam_coal_line"], ["WorksNh3WashWater_%d", "works.ammonia.wash_water_line"], ["WorksNh3Copper_%d", "works.ammonia.copper_line"], ["WorksNh3Outlet_%d", "works.ammonia.outlet_line"], ["WorksNh3Catalyst_%d", "works.ammonia.catalyst_line"]]:
		_starts(inv, str(row[0]) % works_id, str(row[1]))
	check(inv.find_child("WorksNh3Hydrogen_%d" % works_id, true, false) == null, "no electrolytic hydrogen row")
	check(_text_of(inv, "WorksNh3Source_%d" % works_id).contains(tr("works.ammonia.source.coal")), "the works' source line")
	check(_text_of(inv, "WorksNote_%d" % works_id) == tr("works.ammonia.note_vessel"), "only the vessel note")
	check(inv.find_child("WorksNote_%d_1" % works_id, true, false) == null, "no nitrogen note")
	await show_rows(inv, "WorksNh3Output_%d" % works_id, "WorksNote_%d" % works_id)
	clean(inv, "coal works details")
	await shot("hp1f1-works.png")

	# The stoppage and cut-day sentences of the coal works.
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["no_coke", "works.reason.no_coke"], ["no_soda_ash", "works.reason.no_soda_ash"], ["no_quicklime", "works.reason.no_quicklime"]]:
		var lines: Array = panel_script.reason_lines({"kind": "ammonia_works", "status": "stopped", "reason": entry[0]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(entry[1]), "stop sentence " + str(entry[0]))
	for entry: Array in [["coke", "works.ammonia.reason.coke_short"], ["soda_ash", "works.ammonia.reason.causticize_short"], ["quicklime", "works.ammonia.reason.causticize_short"]]:
		var lines: Array = panel_script.reason_lines({"kind": "ammonia_works", "status": "running", "last": {"ammonia": {"limit": entry[0]}}}, 0)
		check(lines.any(func(l: Array): return str(l[0]) == tr(entry[1])), "cut-day sentence " + str(entry[0]) + ": " + str(lines))
