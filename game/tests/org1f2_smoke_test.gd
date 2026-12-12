extends SceneTree

const RT2 = preload("res://tests/rt2_done.gd")
## ORG1f-2 smoke test & screenshot capture (docs/design/org1-organic.md
## 「ORG1f の質問への答えと文言」「ORG1f-1 7.4・7.5 への答え」):
## - 「染料（合成アリザリン）」 before the coke ovens (no source of tar) and
##   after them, per kg of alizarin, and 「この場所にアリザリン工場を建てる」
## - a tar distillery at the chosen point and the alizarin works beside it
##   (acid shipped from region 1's lead chamber, soda ash from its Solvay
##   works, region 3's quicklime and limestone): their day rows and notes
## - the dye market (the madder producers) and its sale window
## - 「実験台へ送る」: refused while a dyeing is being worked, then 50 g of
##   paste to the dyeing bench, and wool dyed with it
## - the map's ▼ ✚ and legend
## With an output directory argument, saves the `org1f2-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
const SHOTS := 11
## The region of the coal, the coke ovens and the dye works.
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
		printerr("FAIL: ORG1F2 " + message)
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
	elif node is OptionButton:
		for i in range((node as OptionButton).item_count):
			text += (node as OptionButton).get_item_text(i) + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is AcceptDialog:
		text += (node as AcceptDialog).title + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text


func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "location_study.", "petroleum_lab.", "dyeing_panel.", "factory_operation.", "tar_distillery", "alizarin_works", "alizarin_paste", "crude_anthracene", "no_tar", "no_reagent", "soda_ash", "dyestuff", "{", "%s", "%d", "%%"]:
		var line := ""
		for shown: String in text.split("\n"):
			if shown.contains(token): line = shown
		check(line.is_empty(), where + " shows no internal text " + token + ": " + line)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ORG1F2 capture: ", file_name)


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


func _store_kg(session: RefCounted, item: String) -> float:
	for entry: Dictionary in session.call("works_in", region.session, PLANT).get("store", []):
		if str(entry.item) == item: return float(entry.kg)
	return 0.0


## Days pass; the mines of regions 1 and 3 move their yards.
func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for n: int in [1, PLANT]:
			for mine: Dictionary in session.call("mines_in", region.session, n).get("mines", []):
				if float(mine.get("yard_t", 0.0)) > 0.0:
					session.call("move_mine_yard_in", region.session, n, int(mine.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance a day")


## The location study with 「染料（合成アリザリン）」, computed.
func _dye_study() -> Control:
	check(region.set_region(PLANT).get("ok", false), "show region 3")
	await screen("location_study")
	var view: Control = current_scene
	if not check(_choose(view.route, "dyestuff"), "the dye route"): return view
	check(view.route.get_item_text(view.route.selected) == tr("location_study.build_controls.dyestuff"), "route name")
	view.refresh()
	for _i in range(900):
		await process_frame
		if view._iron_ticket < 0 and not view.result.get("after", {}).get("candidates", []).is_empty(): break
	await settle()
	view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
	await settle()
	return view


## Region 1's lead chamber (with a Glover tower, for the acid) and Solvay
## works (soda ash); region 3's coal and limestone mines and lime kiln.
func supply_flow() -> Dictionary:
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(PLANT).get("ok", false), "expedition to region 3")
	if not check(W3.finish_expeditions(sandbox, [PLANT]), "region 3 surveyed"): return {}
	check(sandbox.establish_base(PLANT, "factory_site").get("ok", false), "establish region 3")
	check(region.set_region(1).get("ok", false), "show region 1")
	region.refresh_view()
	check(Fixture.survey_sources(sandbox, region, Fixture.comparison(region)).get("ok", false), "region 1 survey")
	region.refresh_view()
	var notes: Node = root.get_node("NotebookWorkspace")
	var pilot: Dictionary = notes.ensure_sulfuric().get_state().pilot_conditions
	pilot["glover"] = true
	var chambers: Dictionary = sandbox.compare_lead_chamber_sites(pilot, 1.0)
	if not check(chambers.get("ok", false) and not chambers.get("sites", []).is_empty(), "lead chamber sites"): return {}
	var city := int(chambers.sites[0].candidate_id)
	check(sandbox.build_lead_chamber(city, pilot, 0.5).get("ok", false), "build a Glover lead chamber")
	var soda: Dictionary = sandbox.build_factory(city, "solvay", 0.995, 0.25)
	check(soda.get("ok", false), "build a Solvay works: " + str(soda.get("error", {})))
	check(region.set_region(PLANT).get("ok", false), "show region 3")
	var mines := {}
	for at: Vector2 in [Vector2(12500, 30000), Vector2(28250, 25500)]:
		var survey: Dictionary = region.survey(at)
		if not check(survey.get("ok", false), "survey region 3 at %s: %s" % [at, JSON.stringify(survey.get("error", {}))]): return {}
		check(W2.advance_until(sandbox, int(survey.due_day) + 1), "the survey's report")
		region.refresh_view()
		var read: Dictionary = session.call("mine_site_in", region.session, PLANT, roundi(at.x), roundi(at.y))
		if not check(read.get("ok", false), "region 3 deposit at %s" % str(at)): return {}
		var coal := str(read.get("mineral", "")) == "coal"
		var built: Dictionary = session.call("build_mine_in", region.session, PLANT, int(read.deposit_id), 14.0 if coal else 6.0)
		if not check(built.get("ok", false), "build a region 3 mine: " + JSON.stringify(built)): return {}
		check(session.call("set_mine_output_in", region.session, PLANT, int(built.mine_id), "lots").get("ok", false), "mine lots")
		mines[str(read.mineral)] = at
	if not check(mines.has("coal") and mines.has("limestone"), "region 3 coal and limestone: " + str(mines)): return {}
	var lime_at: Vector2 = mines.limestone
	check(session.call("build_lime_kiln_in", region.session, PLANT, roundi(lime_at.x), roundi(lime_at.y), 2.0, "coal").get("ok", false), "build lime kiln")
	_advance(session, 2)
	return mines


## No coke ovens yet: no source of tar.
func unestimated_flow() -> void:
	var view: Control = await _dye_study()
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(view.selected().get("unestimated", true) and str(stage.get("unestimated_reason", "")) == "no_tar_source", "no tar yet: " + str(stage.get("unestimated_reason", "")))
	check(view.legend.text == tr("location_study.dyestuff.unestimated"), "the unestimated sentence: " + view.legend.text)
	check(not stage.get("candidates", []).is_empty() and stage.get("candidates", []).all(func(c: Dictionary): return not c.has("site_shortage")), "no point is a cross before there is tar")
	clean(view, "unestimated comparison")


## The comparison with tar: returns the chosen point.
func compare_flow() -> Vector2:
	var view: Control = await _dye_study()
	var best: Dictionary = view.selected()
	if not check(best.has("total_cost_per_t") and bool(best.get("unit_kg", false)), "a dye estimate per kg: " + JSON.stringify(best)): return Vector2.INF
	var design: String = view.energy.text
	for part: String in [tr("location_study.dyestuff.per_kg"), tr("works.alizarin.rate") % "5.00", tr("location_study.dyestuff.note_crude")]:
		check(design.contains(part), "design text has " + part + ": " + design)
	check(view.selected_total.text.ends_with(tr("location_study.dyestuff.total").get_slice("%s", 1)), "silver per kg: " + view.selected_total.text)
	# The units as the catalog writes them (silver a kg, silver a t).
	var per_kg := tr("location_study.dyestuff.total").get_slice("%s", 1).strip_edges()
	var per_t := tr("location_study.render_stage.selected_total_text_2").get_slice("%s", 1).strip_edges()
	check(view.legend.text.contains(per_kg) and not view.legend.text.contains(per_t), "the legend per kg: " + view.legend.text)
	check(view.comparison.text.contains(per_kg) and not view.comparison.text.contains(per_t), "the comparison per kg: " + view.comparison.text)
	var materials: Array = best.get("flows", []).map(func(f: Dictionary): return str(f.material))
	for material: String in ["crude_anthracene", "sulfuric_acid", "caustic_soda", "soda_ash", "limestone", "potassium_dichromate", "fuming_sulfuric_acid", "potassium_chlorate", "alizarin_paste"]:
		check(material in materials, "the " + material + " haul: " + str(materials))
	check(view.flow_details.text.contains(tr("works.item.crude_anthracene")) and view.flow_details.text.contains("kg/kg"), "hauls per kg: " + view.flow_details.text)
	check(view.dyestuff_build_button.visible and view.dyestuff_build_button.text == tr("location_study.dyestuff.build"), "the build button")
	var tip: String = view.map._get_tooltip(Vector2(-1000, -1000))
	for hit: Dictionary in view.map.label_hits:
		if int(hit.id) == int(best.id): tip = view.map._get_tooltip((hit.rect as Rect2).get_center())
	check(tip.contains(per_kg) and not tip.contains("Na₂CO₃"), "the map's tooltip per kg: " + tip)
	# A point alone without an estimate is a cross, and says what it lacks.
	var stage: Dictionary = view.result.get(view.stage_key, {})
	var without: Array = stage.get("candidates", []).filter(func(c: Dictionary): return bool(c.get("unestimated", false)))
	check(without.all(func(c: Dictionary): return str(c.get("site_shortage", "-")) in ["water", "road", "no_place"]), "points alone are crosses")
	for entry: Array in [["road", "location_study.ammonia_coal.no_road"], ["no_place", "location_study.ammonia_coal.no_place"]]:
		check(view.dyestuff_unestimated_text(stage, {"site_shortage": entry[0]}) == tr(entry[1]), str(entry[0]) + " sentence")
	clean(view, "dye comparison")
	await shot("org1f2-compare.png")
	var at := Vector2(float(best.x_m), float(best.z_m))
	var request: Dictionary = view.request_dyestuff_build()
	check(str(request.get("kind", "")) == "alizarin_works", "build request: " + JSON.stringify(request))
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "alizarin_works", "the alizarin form opens"): return Vector2.INF
	check(_text_of(panel, "WorksKindNote") == tr("works.dyestuff.description_alizarin"), "the alizarin works' description")
	var spin := panel.find_child("WorksFormRate_alizarin_works", true, false) as SpinBox
	check(spin.visible and is_equal_approx(spin.min_value, 0.5) and is_equal_approx(spin.max_value, 200.0) and is_equal_approx(spin.value, 5.0), "its range in kg of dye: %f %f %f" % [spin.min_value, spin.max_value, spin.value])
	check(visible_text(panel).contains(tr("works.alizarin.rate").get_slice("%s", 0).strip_edges()), "its label")
	spin.value = 1.0
	panel.requote()
	await settle()
	check(not panel.quote.is_empty(), "alizarin works quoted: " + panel.quote_error.text)
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	clean(panel, "alizarin build form")
	await shot("org1f2-form.png")
	var built: Dictionary = panel.build()
	check(built.get("ok", false), "build the alizarin works: " + JSON.stringify(built.get("error", {})))
	return at if built.get("ok", false) else Vector2.INF


## A point with plenty of river water, for the distillery's cooling water: the
## coal ammonia comparison's cheapest (it draws hundreds of tonnes a day).
func _wet_point() -> Vector2:
	check(region.set_region(PLANT).get("ok", false), "show region 3")
	await screen("location_study")
	var view: Control = current_scene
	check(_choose(view.route, "ammonia_coal"), "the coal ammonia route")
	view.refresh()
	for _i in range(900):
		await process_frame
		if view._iron_ticket < 0 and not view.result.get("after", {}).get("candidates", []).is_empty(): break
	await settle()
	var stage: Dictionary = view.result.get(view.stage_key, {})
	view.select_candidate(view._best_id(stage))
	var item: Dictionary = view.selected()
	check(item.has("total_cost_per_t"), "a wet point")
	return Vector2(float(item.get("x_m", 0)), float(item.get("z_m", 0)))


## Build a tar distillery of `t_per_day` at `at`.
func _build_distillery(at: Vector2, t_per_day: float) -> int:
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	map_view.select_position(at)
	await settle()
	var panel: VBoxContainer = map_view.works_panel
	if not check(_choose(panel.kind_choice, "tar_distillery"), "the tar distillery in the kind choice"): return -1
	await settle()
	check(_text_of(panel, "WorksKindNote") == tr("works.dyestuff.description_tar"), "the distillery's description")
	var spin := panel.find_child("WorksFormRate_tar_distillery", true, false) as SpinBox
	check(is_equal_approx(spin.min_value, 0.1) and is_equal_approx(spin.max_value, 200.0), "its range in t of tar")
	spin.value = t_per_day
	panel.requote()
	await settle()
	if not check(not panel.quote.is_empty(), "tar distillery quoted: " + panel.quote_error.text): return -1
	clean(panel, "tar distillery form")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the tar distillery: " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


func _alizarin_id(session: RefCounted) -> int:
	for w: Dictionary in session.call("works_in", region.session, PLANT).get("works", []):
		if str(w.kind) == "alizarin_works": return int(w.works_id)
	return -1


func _record(session: RefCounted, works_id: int, key: String) -> Dictionary:
	var last: Variant = _works_by_id(session, works_id).get("last")
	var found: Variant = (last as Dictionary).get(key) if last is Dictionary else null
	return found if found is Dictionary else {}


## Region 1's `cargo` to region 3, once it holds `kg`.
func _ship(session: RefCounted, cargo: String, kg: float) -> bool:
	var source := {}
	for _d in range(40):
		source = W2.source(W2.region(sandbox.planet_state(), 1), cargo)
		if not source.is_empty() and float(source.get("kg", 0.0)) > kg + 1.0: break
		_advance(session, 1)
	if not check(not source.is_empty() and float(source.get("kg", 0.0)) > kg + 1.0, "region 1 holds %s: %s" % [cargo, str(source)]): return false
	var sent: Dictionary = sandbox.send_shipment(1, PLANT, "road", str(source.source), kg)
	if not sent.get("ok", false):
		sent = sandbox.send_shipment(1, PLANT, "sea", str(source.source), kg)
	return check(sent.get("ok", false), "ship %s: %s" % [cargo, str(sent.get("error", {}))])


func _details(factory_id: int) -> VBoxContainer:
	check(region.set_region(PLANT).get("ok", false), "show region 3")
	await screen("region_map")
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(factory_id)
	await settle()
	return inv


func works_flow(tar_id: int) -> int:
	var session: RefCounted = sandbox.session
	var dye_id := _alizarin_id(session)
	if not check(dye_id >= 0, "the alizarin works stands"): return -1
	_advance(session, 1)
	var inv: VBoxContainer = await _details(dye_id)
	var reasons := inv.find_child("WorksReasons_%d" % dye_id, true, false)
	check(reasons != null and not visible_text(reasons).is_empty(), "the works waits at first")
	if not _ship(session, "sulfuric_acid", 400.0): return -1
	if not _ship(session, "soda_ash", 100.0): return -1
	var tar := {}
	var dye := {}
	for _d in range(40):
		_advance(session, 1)
		tar = _record(session, tar_id, "tar_distillery")
		dye = _record(session, dye_id, "alizarin")
		if tar.get("limit") == null and not tar.is_empty() and dye.get("limit") == null and float(dye.get("paste_kg", 0.0)) > 4.9 and str(_works_by_id(session, dye_id).get("status", "")) == "running": break
	if not check(float(dye.get("paste_kg", 0.0)) > 4.9, "a full dye day: " + JSON.stringify(_works_by_id(session, dye_id))): return -1
	check(tar.get("limit") == null and float(tar.get("crude_anthracene_kg", 0.0)) > 0.0, "a full tar day: " + JSON.stringify(tar))
	inv = await _details(tar_id)
	for row: Array in [["WorksTarCharged_%d", "works.tar_distillery.tar"], ["WorksCrudeAnthracene_%d", "works.tar_distillery.crude"], ["WorksMotherLiquor_%d", "works.tar_distillery.mother_liquor"], ["WorksTarLightOil_%d", "works.tar_distillery.light_oil"], ["WorksTarMiddleOil_%d", "works.tar_distillery.middle_oil"], ["WorksTarHeavyOil_%d", "works.tar_distillery.heavy_oil"], ["WorksPitch_%d", "works.tar_distillery.pitch"], ["WorksTarOwnFuel_%d", "works.tar_distillery.own_fuel"], ["WorksTarCoal_%d", "works.tar_distillery.coal"], ["WorksTarWater_%d", "works.tar_distillery.water"]]:
		_starts(inv, str(row[0]) % tar_id, str(row[1]))
	check(_text_of(inv, "WorksCrudeAnthracene_%d" % tar_id).ends_with(tr("works.tar_distillery.crude").get_slice("%s", 1).replace("%%", "%")), "the cake's strength: " + _text_of(inv, "WorksCrudeAnthracene_%d" % tar_id))
	check(_text_of(inv, "WorksNote_%d" % tar_id) == tr("works.tar_distillery.note_aggregate") and _text_of(inv, "WorksNote_%d_1" % tar_id) == tr("works.dyestuff.note_provisional"), "the distillery's notes")
	check(inv.find_child("WorksRateApply_%d" % tar_id, true, false) != null, "its size changes")
	await show_rows(inv, "WorksTarCharged_%d" % tar_id, "WorksNote_%d_1" % tar_id)
	clean(inv, "tar distillery details")
	await shot("org1f2-tar-distillery.png")
	await show_rows(inv, "WorksNote_%d_1" % tar_id, "WorksNote_%d_1" % tar_id)
	await shot("org1f2-tar-distillery-notes.png")
	inv = await _details(dye_id)
	for row: Array in [["WorksAlizarinCrude_%d", "works.alizarin.crude"], ["WorksDichromate_%d", "works.alizarin.dichromate"], ["WorksChamberAcid_%d", "works.alizarin.acid"], ["WorksOleum_%d", "works.alizarin.oleum"], ["WorksCausticizingSoda_%d", "works.alizarin.soda_ash"], ["WorksAlizarinQuicklime_%d", "works.alizarin.quicklime"], ["WorksNeutralizingSoda_%d", "works.alizarin.neutralizing_soda"], ["WorksAlizarinLimestone_%d", "works.alizarin.limestone"], ["WorksChlorate_%d", "works.alizarin.chlorate"], ["WorksReagentSilver_%d", "works.alizarin.reagent_silver"], ["WorksPaste_%d", "works.alizarin.paste"], ["WorksChromeLiquor_%d", "works.alizarin.chrome_liquor"], ["WorksAlizarinCoal_%d", "works.alizarin.coal"], ["WorksAlizarinWater_%d", "works.alizarin.water"]]:
		_starts(inv, str(row[0]) % dye_id, str(row[1]))
	check(inv.find_child("WorksAlizarinCaustic_%d" % dye_id, true, false) == null, "no warehouse caustic soda: no such row")
	var rate := inv.find_child("WorksRate_%d" % dye_id, true, false) as SpinBox
	check(rate != null and is_equal_approx(rate.value, 1.0) and is_equal_approx(rate.max_value, 200.0), "its size in kg of dye")
	for index in 4:
		var key: String = ["works.alizarin.note_recipe", "works.alizarin.note_prices", "works.alizarin.note_toxic", "works.dyestuff.note_provisional"][index]
		check(_text_of(inv, ("WorksNote_%d" % dye_id) + ("" if index == 0 else "_%d" % index)) == tr(key), "the alizarin note " + key)
	await show_rows(inv, "WorksAlizarinCrude_%d" % dye_id, "WorksNote_%d_3" % dye_id)
	clean(inv, "alizarin works details")
	await shot("org1f2-alizarin-works.png")
	await show_rows(inv, "WorksNote_%d_3" % dye_id, "WorksNote_%d_3" % dye_id)
	await shot("org1f2-alizarin-works-notes.png")
	return dye_id


## Stoppage, cut-day and refusal sentences.
func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["tar_distillery", "no_tar", "works.tar_distillery.reason.no_tar"], ["alizarin_works", "no_crude_anthracene", "works.alizarin.reason.no_crude_anthracene"], ["alizarin_works", "no_sulfuric_acid", "works.reason.no_sulfuric_acid"], ["alizarin_works", "no_reagent_funds", "works.alizarin.reason.no_reagent_funds"], ["alizarin_works", "no_reagent_road", "works.alizarin.reason.no_reagent_road"], ["alizarin_works", "no_limestone", "works.reason.no_limestone"]]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(entry[2]), "stop sentence %s %s: %s" % [entry[0], entry[1], str(lines)])
	for entry: Array in [["tar_distillery", "tar", "works.nitric.reduced"], ["tar_distillery", "water", "works.reduced.water"], ["alizarin", "reagent_funds", "works.reduced.funds"], ["alizarin", "soda_ash", "works.refinery.reduced_causticize"]]:
		var kind: String = "tar_distillery" if entry[0] == "tar_distillery" else "alizarin_works"
		var lines: Array = panel_script.reason_lines({"kind": kind, "status": "running", "last": {entry[0]: {"limit": entry[1]}}}, 0)
		check(lines.any(func(l: Array): return str(l[0]) == tr(entry[2])), "cut-day sentence %s: %s" % [entry[1], str(lines)])
	for entry: Array in [["invalid_tar_distillery", "works.error.tar_distillery_range"], ["invalid_alizarin_works", "works.error.alizarin_range"], ["no_alizarin_paste", "works.error.no_alizarin_paste"]]:
		check(panel_script.error_text({"ok": false, "error": {"kind": "works", "code": entry[0]}}) == tr(entry[1]), "refusal " + str(entry[0]))
	var dyeing: GDScript = load("res://scripts/dyeing_view.gd")
	check(dyeing.paste_send_error_text({"ok": false, "error": {"kind": "works", "code": "bench"}}) == tr("petroleum_lab.refusal.bench"), "the bench refusal")
	check(tr("works.panel.description").contains(tr("works.name.tar_distillery")) and tr("works.panel.description").contains(tr("works.name.alizarin_works")), "the build section names them")


func market_flow(dye_id: int) -> void:
	var inv: VBoxContainer = await _details(dye_id)
	var sell := inv.find_child("WarehouseSell_alizarin_paste", true, false) as Button
	check(sell != null and inv.find_child("WarehouseSend_alizarin_paste", true, false) != null, "the paste sells and goes to the bench")
	check(_text_of(inv, "DyeIncumbentsTitle") == tr("regional_inventory.dye_market.incumbents_title"), "the madder producers' title")
	_starts(inv, "DyeIncumbents", "regional_inventory.soda_market.incumbents")
	for entry: Array in [["DyeMarketNote_note_day", "regional_inventory.soda_market.note_day"], ["DyeMarketNote_note_madder", "regional_inventory.dye_market.note_madder"], ["DyeMarketNote_note_unit", "regional_inventory.dye_market.note_unit"]]:
		check(_text_of(inv, str(entry[0])) == tr(entry[1]), "market note " + str(entry[1]))
	await show_rows(inv, "WarehouseWorks_alizarin_paste", "DyeMarketNote_note_unit")
	clean(inv, "dye market")
	await shot("org1f2-market.png")
	var quote: Dictionary = inv.sell_dye()
	await settle()
	var dialog := inv.find_child("DyeSaleConfirmation", true, false) as ConfirmationDialog
	if not check(quote.get("ok", false) and dialog != null, "the sale window: " + str(quote.get("error", {}))): return
	check(_text_of(dialog, "DyeSaleText").contains(tr("works.market_item.dye")) and _text_of(dialog, "DyeSaleUnit") == tr("regional_inventory.dye_market.note_unit"), "sold as dye by its alizarin: " + _text_of(dialog, "DyeSaleText"))
	var paste := _store_kg(sandbox.session, "alizarin_paste")
	check(absf(float(quote.mass_kg) - paste * 0.2) < paste * 0.01, "the quoted mass is the alizarin: %f of %f" % [float(quote.mass_kg), paste])
	clean(dialog, "dye sale")
	await shot("org1f2-sell.png")
	dialog.hide()
	dialog.canceled.emit()
	await settle()
	check(inv.sale_notice("dye", "x").ends_with(tr("regional_inventory.dye_market.note_unit")), "the sale's notice")


## The dyeing view of the bench's organic screen.
func _dyeing_view() -> Control:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenOrganic"), "the organic screen opens")
	await settle()
	var organic: Control = bench.find_child("OrganicPanel", true, false)
	if not check(organic != null, "the organic panel"): return null
	(organic.find_child("TabDyeing", true, false) as Button).pressed.emit()
	await settle()
	return organic.find_child("DyeingView", true, false)


func _paste_amount(view: Control) -> String:
	for item: Dictionary in view.source_items:
		if str(item.name) == tr("dyeing_panel.name.alizarin_paste"): return JSON.stringify(item)
	return ""


func _press(view: Control, button: String) -> void:
	var control: Button = view.find_child(button, true, false)
	check(control != null and not control.disabled, button + " can be pressed")
	if control != null: control.pressed.emit()


func _pick(control: OptionButton, value: Variant, what: String) -> void:
	check(_choose(control, value), what + " can be chosen")


func send_flow(dye_id: int) -> void:
	var work: GDScript = load("res://scripts/research_panel_work.gd")
	# A dyeing being worked: the send is refused, with the petroleum bench's
	# sentence.
	sandbox.research_time = true
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	var view: Control = await _dyeing_view()
	if view == null: return
	var before := _paste_amount(view)
	_press(view, "DyeCut")
	check(view.request_draft().get("ok", false), "a dyeing work is requested: " + view.status.text)
	var job: Dictionary = work.pending("dyeing")
	check(not job.is_empty(), "the dyeing is pending")
	var inv: VBoxContainer = await _details(dye_id)
	(inv.find_child("WarehouseSend_alizarin_paste", true, false) as Button).pressed.emit()
	await settle()
	var dialog := inv.find_child("SendToBenchDialog", true, false) as ConfirmationDialog
	if not check(dialog != null, "the send window"): return
	check(_text_of(dialog, "SendToBenchRefusal") == tr("petroleum_lab.refusal.bench") and dialog.get_ok_button().disabled, "refused while the bench works: " + _text_of(dialog, "SendToBenchRefusal"))
	dialog.hide()
	dialog.canceled.emit()
	await settle()
	var held := _store_kg(sandbox.session, "alizarin_paste")
	var dyeing: GDScript = load("res://scripts/dyeing_view.gd")
	check(not dyeing.send_paste(PLANT, 10).get("ok", false) and is_equal_approx(_store_kg(sandbox.session, "alizarin_paste"), held), "nothing leaves the warehouse")
	check(sandbox.advance_days(maxi(1, int(job.get("expected_day", 0)) - int(sandbox.state().day))).get("ok", false), "the work's days")
	view = await _dyeing_view()
	view.refresh()
	await settle()
	check(work.pending("dyeing").is_empty(), "the dyeing has arrived")
	check(RT2.usual_day(sandbox), "RT2 the usual working day again")
	sandbox.research_time = false

	# 50 g to the bench.
	inv = await _details(dye_id)
	held = _store_kg(sandbox.session, "alizarin_paste")
	(inv.find_child("WarehouseSend_alizarin_paste", true, false) as Button).pressed.emit()
	await settle()
	dialog = inv.find_child("SendToBenchDialog", true, false) as ConfirmationDialog
	if not check(dialog != null and not dialog.get_ok_button().disabled, "the send window opens"): return
	(dialog.find_child("SendToBenchAmount", true, false) as SpinBox).value = 50
	await settle()
	clean(dialog, "send window")
	await shot("org1f2-send.png")
	dialog.get_ok_button().pressed.emit()
	await settle()
	var sent := tr("petroleum_lab.sent") % [tr("dyeing_panel.name.alizarin_paste"), "50"]
	check(inv.status.text == sent, "the sent sentence: " + inv.status.text)
	check(absf(held - _store_kg(sandbox.session, "alizarin_paste") - 0.05) < 1e-6, "50 g left the warehouse")

	# Wool, alum and the sent paste.
	view = await _dyeing_view()
	if view == null: return
	check(_paste_amount(view) != before, "the bench's paste grew: %s → %s" % [before, _paste_amount(view)])
	_pick(view.fibre_choice, "wool", "wool")
	_press(view, "DyeCut")
	await settle()
	_pick(view.mordant_choice, "alum", "alum")
	_pick(view.dyestuff_choice, "alizarin_paste", "the paste")
	_press(view, "DyeMordantStep")
	await settle()
	_press(view, "DyeDye")
	check(view.request_draft().get("ok", false), "dyeing with the paste: " + view.status.text)
	await settle(10)
	view.refresh()
	await settle()
	var colour := view.results.find_child("Dye0_*_Colour", true, false) as Label
	check(colour != null and colour.text.begins_with(tr("dyeing_panel.result.colour").get_slice("%s", 0)), "a colour in a book's words: " + (colour.text if colour != null else "none"))
	var text := visible_text(view.results)
	check(text.contains(tr("dyeing_panel.name.alizarin_paste")) or visible_text(view.records).contains(tr("dyeing_panel.name.alizarin_paste")), "dyed with the alizarin paste")
	var scroll: ScrollContainer = view._operations_scroll
	var results := view.find_child("DyeResults", true, false) as Control
	scroll.scroll_vertical += int(results.get_global_rect().position.y - scroll.get_global_rect().position.y) - 4
	await settle()
	await shot("org1f2-dyed.png")


func map_flow(at: Vector2) -> void:
	check(region.set_region(PLANT).get("ok", false), "show region 3's map")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	await settle()
	check(tr("works.legend").contains("▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works")), "legend names ▼ ✚ before ◐")
	check(view.legend.text.contains(tr("works.legend")), "the legend is shown")
	var font := view.get_theme_default_font()
	check(font.has_char("▼".unicode_at(0)) and font.has_char("✚".unicode_at(0)), "the marks are in the font")
	# The cursor away from the works, so that their marks show.
	view.select_position(at + Vector2(-6000, -6000))
	await settle()
	clean(view.works_panel, "map")
	await scroll_to(view.legend)
	await shot("org1f2-map.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d ORG1F2 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER ORG1F2 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("ORG1F2 PASS / %d checks" % checks)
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
	sentences()
	var mines: Dictionary = await supply_flow()
	if mines.is_empty(): finish(); return
	await unestimated_flow()
	var session: RefCounted = sandbox.session
	var coal_at: Vector2 = mines.coal
	var ovens: Dictionary = session.call("build_works_in", region.session, PLANT, "coke_ovens", roundi(coal_at.x), roundi(coal_at.y), 10.0, -1)
	if not check(ovens.get("ok", false), "build coke ovens: " + JSON.stringify(ovens)): finish(); return
	for _d in range(12):
		_advance(session, 1)
		if _store_kg(session, "tar") > 200.0: break
	check(_store_kg(session, "tar") > 100.0, "the ovens' tar: %f kg" % _store_kg(session, "tar"))
	var at: Vector2 = await compare_flow()
	if at == Vector2.INF: finish(); return
	var wet: Vector2 = await _wet_point()
	check(wet.distance_to(at) > 354.0, "the distillery stands apart: %s %s" % [str(wet), str(at)])
	# About the ovens' tar a day.
	var tar_id: int = await _build_distillery(wet, 0.45)
	if tar_id < 0: finish(); return
	var dye_id: int = await works_flow(tar_id)
	if dye_id >= 0:
		await market_flow(dye_id)
		await send_flow(dye_id)
	await map_flow(at)
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	finish()
