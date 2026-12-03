extends SceneTree
## HP1f-2.1 smoke test & screenshot capture (docs/design/hp1-high-pressure.md
## 「HP1f-2.1 の文言」):
## - in region 3: 「アンモニア（コークス炉ガス）」 before and after coke ovens
##   stand, the build form's 「水素の出どころ」「コークス炉ガス」 and 「窒素の出どころ」
##   「空気の分離」, the works' day rows, its stoppage sentences and the
##   warehouse's 「酸素」「エチレン留分」.
## With an output directory argument, saves the `hp1f21-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const SHOTS := 4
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
		printerr("FAIL: HP1F21 " + message)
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
	for token in ["TODO", "RUST_", "works.", "location_study.", "hp_panel.", "coal_panel.", "ammonia_coal", "ammonia_coke_oven", "ammonia_works", "coal-", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("HP1F21 capture: ", file_name)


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


## The location study's coke-oven gas comparison with steam; its view.
func _oven_study() -> Control:
	await screen("location_study")
	var view: Control = current_scene
	check(_choose(view.route, "ammonia_coke_oven"), "the coke-oven gas ammonia route")
	check(view.route.get_item_text(view.route.selected) == tr("location_study.build_controls.ammonia_coke_oven"), "route name")
	_choose(view.elec_power, "steam")
	await settle()
	view.refresh()
	await settle()
	view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
	await settle()
	return view


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d HP1f-2.1 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER HP1F21 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("HP1F21 PASS")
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
	await oven_works()
	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of HP1F21")
	finish()


## HP1f-2.1: the coke-oven gas works in region 3.
func oven_works() -> void:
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
	# Region 3: coal and limestone mines and a lime kiln.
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

	# Before any coke oven: no point can be costed.
	var view: Control = await _oven_study()
	check(view.selected().get("unestimated", true), "unestimated without coke ovens")
	check(view.legend.text == tr("location_study.ammonia_coke_oven.unestimated"), "unestimated sentence: " + view.legend.text)
	clean(view, "unestimated comparison")
	await shot("hp1f21-compare-unknown.png")

	# Coke ovens at the first point whose cell has river water enough for the
	# works (the coal field here has none of its own).
	var points: Array = view.result.get(view.stage_key, {}).get("candidates", [])
	check(not points.is_empty(), "candidate points")
	var stage: Dictionary = {}
	var best: Dictionary = {}
	var tried := 0
	for point: Dictionary in points:
		if tried >= 12: break
		var built_ovens: Dictionary = session.call("build_works_in", region.session, PLANT, "coke_ovens", roundi(float(point.x_m)), roundi(float(point.z_m)), 5.0, -1)
		if not built_ovens.get("ok", false): continue
		tried += 1
		_advance(session, 3)
		view = await _oven_study()
		stage = view.result.get(view.stage_key, {})
		best = view.selected()
		if best.has("total_cost_per_t"): break
	if not check(best.has("total_cost_per_t"), "a coke-oven gas estimate after %d coke ovens: %s" % [tried, JSON.stringify(stage.get("candidates", []).filter(func(c: Dictionary): return str(c.get("site_shortage", "")) != "no_coke_ovens"))]): return
	var text: String = view.energy.text
	check(text.contains("%s %s" % [tr("works.ammonia.source"), tr("works.ammonia.source.coke_oven_gas")]), "the source line: " + text)
	check(text.contains("%s %s" % [tr("works.ammonia.nitrogen"), tr("works.ammonia.nitrogen.air_separation")]), "the nitrogen line: " + text)
	for key: String in ["works.ammonia.coke_gas_line", "works.ammonia.returned_gas_line", "works.ammonia.liquid_oxygen_line", "works.ammonia.ethylene_line", "works.ammonia.separation_power_line"]:
		check(text.contains(tr(key).get_slice("%s", 0)), key + " in the estimate: " + text)
	check(view.recovery_note.visible and view.recovery_note.text == tr("location_study.ammonia_coke_oven.note_separation_power"), "separation power note: " + view.recovery_note.text)
	var materials: Array = best.get("flows", []).map(func(f: Dictionary): return str(f.material))
	check("coal" in materials and "soda_ash" in materials and "quicklime" in materials, "coal, soda ash and lime hauls: " + str(materials))
	check(view.ammonia_build_button.visible, "the ammonia works button")
	# A point of another cell has no coke oven of its own: a cross with its sentence.
	var alone: Array = stage.get("candidates", []).filter(func(c: Dictionary): return str(c.get("site_shortage", "")) == "no_coke_ovens")
	check(not alone.is_empty(), "points without a coke oven in their cell")
	if not alone.is_empty():
		view.select_candidate(int(alone[0].id))
		await settle()
		check(view.legend.text == tr("location_study.ammonia_coke_oven.unestimated"), "no coke oven sentence: " + view.legend.text)
		view.select_candidate(view._best_id(stage))
		await settle()
	clean(view, "coke-oven comparison")
	await shot("hp1f21-compare.png")

	# 「この場所にアンモニア合成工場を建てる」 takes the source and the nitrogen to the form.
	var request: Dictionary = view.request_ammonia_build()
	check(str(request.get("kind", "")) == "ammonia_works" and str(request.get("source", "")) == "coke_oven_gas" and str(request.get("nitrogen_source", "")) == "air_separation", "build request: " + JSON.stringify(request))
	var site_at: Vector2 = Vector2(float(best.x_m), float(best.z_m))
	await settle()
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel.current_kind() == "ammonia_works", "form takes the request"): return
	check(str(panel.ammonia.source.get_item_metadata(panel.ammonia.source.selected)) == "coke_oven_gas", "form takes the source")
	check(str(panel.ammonia.nitrogen.get_item_metadata(panel.ammonia.nitrogen.selected)) == "air_separation" and panel.ammonia.nitrogen.disabled, "form takes the nitrogen and fixes it")
	(panel.ammonia.kg as SpinBox).value = 20
	panel.requote()
	await settle()
	if not check(not panel.quote.is_empty(), "coke-oven works quoted: " + panel.quote_error.text): return
	var oven_construction := int(panel.quote.construction_silver)
	# The nitrogen is free to choose with salt electrolysis only.
	_choose(panel.ammonia.source, "electrolysis")
	await settle()
	check(not panel.ammonia.nitrogen.disabled, "salt electrolysis chooses its nitrogen")
	check(_choose(panel.ammonia.nitrogen, "air_separation"), "choose air separation")
	await settle()
	var air_construction := int(panel.quote.get("construction_silver", 0))
	check(air_construction > 0 and air_construction != oven_construction, "air separation quote differs: %d %d" % [air_construction, oven_construction])
	_choose(panel.ammonia.source, "coal")
	await settle()
	check(str(panel.ammonia.nitrogen.get_item_metadata(panel.ammonia.nitrogen.selected)) == "hydrogen_combustion" and panel.ammonia.nitrogen.disabled, "coal fixes the producer gas's nitrogen")
	_choose(panel.ammonia.source, "coke_oven_gas")
	await settle()
	await scroll_to(panel.build_button)
	await scroll_to(panel.kind_choice)
	clean(panel, "coke-oven works form")
	await shot("hp1f21-form.png")

	# A power house of the cell for the separation, then the works.
	var power: Dictionary = session.call("build_power_house_in", region.session, PLANT, roundi(site_at.x), roundi(site_at.y), "compound", 100, "coal")
	if not check(power.get("ok", false), "build power house: " + JSON.stringify(power)): return
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the coke-oven gas works: " + JSON.stringify(built.get("error", {}))): return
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
		if a is Dictionary and (a as Dictionary).get("coke_oven_gas") is Dictionary:
			record = a
			break
	if not check(not record.is_empty(), "the coke-oven gas works ran: " + JSON.stringify(_works_by_id(session, works_id))): return
	check(float(record.air_separation.liquid_oxygen_kg) > 0.0 and float(record.coke_oven_gas.ethylene_kg) > 0.0 and float(record.coke_oven_gas.returned_gas_m3) > 0.0, "oxygen, ethylene cut and returned gas")
	await screen("region_map")
	region.set_region(PLANT)
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(works_id)
	await settle()
	for row: Array in [["WorksNh3Output_%d", "works.ammonia.output_line"], ["WorksNh3CokeGas_%d", "works.ammonia.coke_gas_line"], ["WorksNh3ReturnedGas_%d", "works.ammonia.returned_gas_line"], ["WorksNh3Ethylene_%d", "works.ammonia.ethylene_line"], ["WorksNh3Air_%d", "works.ammonia.air_line"], ["WorksNh3LiquidOxygen_%d", "works.ammonia.liquid_oxygen_line"], ["WorksNh3SeparationPower_%d", "works.ammonia.separation_power_line"], ["WorksNh3Outlet_%d", "works.ammonia.outlet_line"], ["WorksNh3Catalyst_%d", "works.ammonia.catalyst_line"]]:
		_starts(inv, str(row[0]) % works_id, str(row[1]))
	check(inv.find_child("WorksNh3Hydrogen_%d" % works_id, true, false) == null, "no electrolytic hydrogen row")
	check(_text_of(inv, "WorksNh3Source_%d" % works_id).contains(tr("works.ammonia.source.coke_oven_gas")), "the works' source line")
	check(_text_of(inv, "WorksNh3Nitrogen_%d" % works_id).contains(tr("works.ammonia.nitrogen.air_separation")), "the works' nitrogen line")
	check(_text_of(inv, "WorksNote_%d" % works_id) == tr("works.ammonia.note_vessel"), "only the vessel note")
	check(inv.find_child("WorksNote_%d_1" % works_id, true, false) == null, "no nitrogen note")
	await show_rows(inv, "WorksNh3Output_%d" % works_id, "WorksNote_%d" % works_id)
	clean(inv, "coke-oven works details")
	await shot("hp1f21-works.png")

	# The warehouse holds the oxygen and the ethylene cut by name.
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	check(panel_script.item_name("oxygen") == tr("works.item.oxygen"), "oxygen's name")
	check(panel_script.item_name("ethylene_fraction") == tr("works.item.ethylene_fraction"), "ethylene cut's name")
	var store: Array = session.call("works_in", region.session, PLANT).get("store", [])
	var held := store.map(func(e: Dictionary): return str(e.get("item", "")))
	check("oxygen" in held and "ethylene_fraction" in held and "liquid_ammonia" in held, "the warehouse holds the products: " + str(held))

	# The stoppage and cut-day sentences of the coke-oven gas works.
	for entry: Array in [["no_coke_ovens", "works.ammonia.reason.no_coke_ovens"], ["no_coke_oven_gas", "works.ammonia.reason.no_coke_oven_gas"]]:
		var lines: Array = panel_script.reason_lines({"kind": "ammonia_works", "status": "stopped", "reason": entry[0]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(entry[1]), "stop sentence " + str(entry[0]) + ": " + str(lines))
	var cut: Array = panel_script.reason_lines({"kind": "ammonia_works", "status": "running", "last": {"ammonia": {"limit": "coke_oven_gas"}}}, 0)
	check(cut.any(func(l: Array): return str(l[0]) == tr("works.ammonia.reason.coke_oven_gas_short")), "cut-day sentence: " + str(cut))
