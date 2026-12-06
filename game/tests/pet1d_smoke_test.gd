extends SceneTree
## PET1d smoke test & screenshot capture (docs/design/pet1d-refinery.md
## 「画面」):
## - the location comparisons before and after the analyses (lamp oil in the
##   coastal port, retort oil from the plateau's oil shale)
## - a well on the port's paraffinic field, a pit on the hills' cannel coal
## - in region 1 the saltworks, a lead chamber with a Glover tower, a salt
##   electrolysis works (caustic soda), mines and a lime kiln; their acid and
##   caustic soda shipped to the port
## - 「製油所」 built from the map: its form, its stops, its day rows (the
##   depot's acid strength among them), the lamp oil, wax and naphtha markets and
##   sales, and the kerosene below the standard kept apart and burned
## - PET1d-2: the port tank's crude and lamp oil sent home through the planet
##   screen, and a home refinery on the brought crude (PET1d-2.1: named by
##   its region, after the home comparison on the port's crude)
## - 「頁岩の乾留工場」 on the hills' cannel coal: its form and day rows
## - the map's ▤ ▦ and legend
## With an output directory argument, saves the `pet1d-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
## The sandbox planet (8141): the port's oil, its coal, the hills' cannel
## coal and the plateau's oil shale.
const PORT := 2
const HILLS := 3
const PLATEAU := 6
const PORT_RING := Vector2(33153, 25000)
const PORT_COAL := Vector2(10250, 14750)
const CANNEL := Vector2(12500, 39000)
const SHALE := Vector2(35500, 10250)
const SHOTS := 19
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
		printerr("FAIL: PET1D " + message)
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
	for token in ["TODO", "crude_2", "RUST_", "works.", "regional_inventory.", "location_study.", "petroleum_lab.", "factory_operation.", "pet.", "no_crude", "no_wash", "no_soda", "no_quicklime", "soda_ash", "lamp_oil", "retort_oil", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("PET1D capture: ", file_name)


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
	var read: Dictionary = session.call("works_in", region.session, region.region)
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == works_id:
			return w
	return {}


func _record(session: RefCounted, works_id: int, key: String) -> Dictionary:
	var last: Variant = _works_by_id(session, works_id).get("last")
	var found: Variant = (last as Dictionary).get(key) if last is Dictionary else null
	return found if found is Dictionary else {}


func _store_kg(session: RefCounted, item: String) -> float:
	for entry: Dictionary in session.call("works_in", region.session, region.region).get("store", []):
		if str(entry.item) == item: return float(entry.kg)
	return 0.0


## Days pass; the mines of region 1 and the port move their yards.
func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for n: int in [1, PORT]:
			for mine: Dictionary in session.call("mines_in", region.session, n).get("mines", []):
				if float(mine.get("yard_t", 0.0)) > 0.0:
					session.call("move_mine_yard_in", region.session, n, int(mine.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance a day")


## Select the point and kind on the map's 「施設を建てる」.
func _open_form(at: Vector2, kind: String) -> VBoxContainer:
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	map_view.select_position(at)
	await settle()
	var panel: VBoxContainer = map_view.works_panel
	check(_choose(panel.kind_choice, kind), kind + " in the kind choice")
	await settle()
	return panel


## Build with the open form after `inputs` (a callable of the panel).
func _build(panel: VBoxContainer, kind: String, inputs: Callable) -> int:
	inputs.call(panel)
	panel._render()
	panel.requote()
	await settle()
	if not check(not panel.quote.is_empty(), kind + " quoted: " + panel.quote_error.text):
		return -1
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build " + kind + ": " + JSON.stringify(built.get("error", {}))):
		return -1
	return int(built.works_id)


func _details(factory_id: int) -> VBoxContainer:
	await screen("region_map")
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(factory_id)
	await settle()
	return inv


## A land point near `near`.
func _land_near(session: RefCounted, near: Vector2) -> Vector2:
	for step in range(0, 40):
		for offset: Vector2 in [Vector2(step, 0), Vector2(-step, 0), Vector2(0, step), Vector2(0, -step)]:
			var at := near + offset * 250.0
			var site: Dictionary = session.call("works_site_in", region.session, region.region, roundi(at.x), roundi(at.y))
			if site.get("ok", false) and bool(site.get("land", false)):
				return at
	return Vector2.INF


## A works' reason lines in the inventory's list.
func _reasons(inv: Node, works_id: int) -> String:
	var reasons := inv.find_child("WorksReasons_%d" % works_id, true, false)
	return visible_text(reasons) if reasons != null else ""


# --- petroleum ------------------------------------------------------------

func oil_panel() -> VBoxContainer:
	return current_scene.petroleum_panel


func oil_press(node_name: String) -> void:
	var target := oil_panel().find_child(node_name, true, false) as Button
	check(target != null and target.is_visible_in_tree() and not target.disabled, "button " + node_name)
	if target != null: target.pressed.emit()
	await settle()


## Press the first petroleum button whose name starts with `prefix`.
func oil_press_first(prefix: String) -> void:
	for child: Node in oil_panel().find_children(prefix + "*", "Button", true, false):
		var button := child as Button
		if button.is_visible_in_tree() and not button.disabled:
			button.pressed.emit()
			await settle()
			return
	check(false, "no button " + prefix)


func days(count: int) -> void:
	check(W2.advance_until(sandbox, int(sandbox.state().day) + count), "advance %d days" % count)
	await settle()


func hole(id: int) -> Dictionary:
	for item: Dictionary in oil_panel().data.get("known", {}).get("holes", []):
		if int(item.id) == id: return item
	return {}


## Show region `n`'s resource map at `at`.
func resource_map(n: int, at: Vector2) -> void:
	check(region.set_region(n).get("ok", false), "show region %d" % n)
	await screen("region_map")
	current_scene.set_mode("resources")
	current_scene.select_position(at)
	await settle()


## The location study with `route`, computed.
func study(route: String) -> Control:
	await screen("location_study")
	var view: Control = current_scene
	view.View.choose(view.route, route)
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	for _i in range(900):
		await process_frame
		if view._iron_ticket < 0 and not view.result.get("after", {}).get("candidates", []).is_empty(): break
	await settle()
	return view


# --- the flows ------------------------------------------------------------

func unestimated_flow() -> void:
	check(region.set_region(1).get("ok", false), "show region 1")
	for entry: Array in [["petroleum_lamp_oil", "location_study.petroleum.unestimated_crude"], ["petroleum_lamp_oil_cracking", "location_study.petroleum.unestimated_crude"], ["petroleum_shale_oil", "location_study.petroleum.unestimated_rock"]]:
		var view: Control = await study(str(entry[0]))
		check(visible_text(view).contains(tr(str(entry[1]))), str(entry[0]) + " waits for its analysis")
		var button := view.find_child("LocationPetroleumBuild", true, false) as Button
		check(button != null and button.visible, "the build button of " + str(entry[0]))


## Parties to the port, the hills and the plateau; the outcrops observed, a
## well on the port's oil and a pit on the hills' cannel coal.
func petroleum_flow() -> void:
	for n: int in [PORT, HILLS, PLATEAU]:
		check(sandbox.send_expedition(n).get("ok", false), "a party to %d" % n)
	check(W3.finish_expeditions(sandbox, [PORT, HILLS, PLATEAU]), "their reports")
	for n: int in [PORT, HILLS, PLATEAU]:
		check(sandbox.establish_base(n, "factory_site").get("ok", false), "a factory site in %d" % n)
	await resource_map(HILLS, CANNEL)
	await oil_press("PetroleumObserve")
	await resource_map(PLATEAU, SHALE)
	await oil_press("PetroleumObserve")
	await resource_map(PORT, PORT_RING)
	oil_panel().depth_spin.value = 600
	await settle()
	await oil_press("PetroleumDrillStart")
	for _i in range(44):
		if str(hole(1).get("state", "")) == "reported": break
		await days(10)
		oil_panel().refresh()
		await settle()
	check(str(hole(1).get("result", "")) == "oil", "the port's hole strikes oil: " + str(hole(1)))
	await oil_press("PetroleumWellBuild1")
	await resource_map(HILLS, CANNEL)
	await oil_press_first("PetroleumPitBuild")


## Region 1's saltworks, Glover lead chamber, mines, lime kiln and salt
## electrolysis works making caustic soda.
func supply_flow() -> bool:
	var session: RefCounted = sandbox.session
	check(region.set_region(1).get("ok", false), "show region 1")
	region.refresh_view()
	var notes: Node = root.get_node("NotebookWorkspace")
	var comparison := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, comparison).get("ok", false), "R1 survey")
	region.refresh_view()
	var conditions: Dictionary = load("res://scripts/location_study.gd").SALTWORKS_TRADITIONAL
	var salt_sites: Dictionary = sandbox.compare_saltworks_sites(conditions)
	if not check(salt_sites.get("ok", false) and not salt_sites.get("sites", []).is_empty(), "saltworks sites"): return false
	check(sandbox.build_saltworks(int(salt_sites.sites[0].candidate_id), conditions).get("ok", false), "build saltworks")
	var pilot: Dictionary = notes.ensure_sulfuric().get_state().pilot_conditions
	pilot["glover"] = true
	var chamber_sites: Dictionary = sandbox.compare_lead_chamber_sites(pilot, 1.0)
	if not check(chamber_sites.get("ok", false) and not chamber_sites.get("sites", []).is_empty(), "lead chamber sites"): return false
	check(sandbox.build_lead_chamber(int(chamber_sites.sites[0].candidate_id), pilot, 0.25).get("ok", false), "build a Glover lead chamber")
	var mines := {}
	for source: Dictionary in W3.source_positions(region):
		var read: Dictionary = session.call("mine_site_in", region.session, 1, roundi(source.at.x), roundi(source.at.y))
		if read.get("ok", false) and str(read.get("mineral", "")) in ["limestone", "coal"] and not mines.has(str(read.mineral)):
			var built: Dictionary = session.call("build_mine_in", region.session, 1, int(read.deposit_id), 8.0)
			if built.get("ok", false):
				check(session.call("set_mine_output_in", region.session, 1, int(built.mine_id), "lots").get("ok", false), "mine lots")
				mines[str(read.mineral)] = source.at
	var lime_at: Vector2 = mines.get("limestone", Vector2.INF)
	var coal_at: Vector2 = mines.get("coal", Vector2.INF)
	if not check(lime_at != Vector2.INF and coal_at != Vector2.INF, "R1 coal and limestone mines"): return false
	check(session.call("build_lime_kiln_in", region.session, 1, roundi(lime_at.x), roundi(lime_at.y), 1.0, "coal").get("ok", false), "build lime kiln")
	_advance(session, 20)
	var site := _land_near(session, coal_at + Vector2(750, 250))
	var form: VBoxContainer = await _open_form(site, "power_house")
	await _build(form, "power_house", func(p: VBoxContainer):
		_choose(p.power.engine, "single_exhaust")
		(p.power.rating as SpinBox).value = 40)
	form = await _open_form(site, "chlor_alkali_works")
	var cells_id: int = await _build(form, "chlor_alkali_works", func(p: VBoxContainer):
		(p.cells.count as SpinBox).value = 20
		_choose(p.cells.anode, "magnetite")
		(p.cells.draw as SpinBox).value = 2.0
		_choose(p.cells.finish, "open_pan"))
	check(session.call("add_bleach_chamber_in", region.session, 1, cells_id, 200).get("ok", false), "chamber floor")
	for _d in range(12):
		_advance(session, 1)
		if _store_kg(session, "caustic_soda") >= 20.0: break
	return check(_store_kg(session, "caustic_soda") >= 5.0, "caustic soda made: %f kg" % _store_kg(session, "caustic_soda"))


## Ship `kg` of region 1's `cargo` to the port.
func ship(cargo: String, kg: float) -> void:
	var source := W2.source(W2.region(sandbox.planet_state(), 1), cargo)
	if not check(not source.is_empty(), "region 1 holds " + cargo): return
	var amount := minf(kg, floor(float(source.get("kg", 0.0)) - 1.0))
	var sent: Dictionary = sandbox.send_shipment(1, PORT, "road", str(source.source), amount)
	if not sent.get("ok", false):
		sent = sandbox.send_shipment(1, PORT, "sea", str(source.source), amount)
	check(sent.get("ok", false), "ship %s: %s" % [cargo, str(sent.get("error", {}))])


## A coal mine of the port, once its survey is in.
func port_coal() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(PORT).get("ok", false), "show the port")
	region.refresh_view()
	var survey: Dictionary = region.survey(PORT_COAL)
	if not check(survey.get("ok", false), "survey the port's coal"): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), "until the coal survey arrives")
	region.refresh_view()
	var site: Dictionary = session.call("mine_site_in", region.session, PORT, roundi(PORT_COAL.x), roundi(PORT_COAL.y))
	if not check(site.get("ok", false), "the port's coal deposit"): return
	var mine: Dictionary = session.call("build_mine_in", region.session, PORT, int(site.deposit_id), 2.0)
	if not check(mine.get("ok", false), "build the port's coal mine: " + str(mine.get("error", {}))): return
	check(session.call("set_mine_output_in", region.session, PORT, int(mine.mine_id), "lots").get("ok", false), "coal lots")
	_advance(session, 2)


func refinery_flow() -> int:
	var session: RefCounted = sandbox.session
	# The comparison, now with an analysed crude, and 「この場所に製油所を建てる」.
	check(region.set_region(PORT).get("ok", false), "show the port")
	var view: Control = await study("petroleum_lamp_oil")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(stage.get("best_id") != null, "the lamp oil comparison has a best site: " + str(stage.get("unestimated_reason")))
	var shown := visible_text(view)
	check(not shown.contains(tr("location_study.petroleum.note_other_regions")), "the port alone has crude")
	check(not shown.contains(tr("location_study.petroleum.transit_days").get_slice("%", 0)), "no days from other regions")
	check(shown.contains(tr("location_study.petroleum.per_t_lamp_oil")), "per tonne of lamp oil")
	check(shown.contains(tr("location_study.build_details.refinery_button")), "the refinery button")
	await shot("pet1d-compare-lamp.png")
	view.request_petroleum_build()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "refinery", "the refinery form opens"): return -1
	check(str(panel.View.value(panel.refinery.source)).begins_with("tank:"), "the estimate's well's tank: " + str(panel.View.value(panel.refinery.source)))
	check(_text_of(panel, "WorksKindNote") == tr("works.petroleum.description_refinery"), "the refinery's description")
	# The still's rows: the kerosene's cannot change, and the order holds.
	var rows: VBoxContainer = panel.refinery.cut_rows
	check(rows.get_child_count() == 3, "three rows by default")
	var kerosene := rows.get_child(1) as OptionButton
	check(kerosene.disabled and str(panel.View.value(kerosene)) == "kerosene", "the kerosene row is fixed")
	check(kerosene.get_item_text(kerosene.selected) == tr("petroleum_lab.input.cut") % [2, tr("petroleum_lab.cut.kerosene")], "row words")
	var remove: Button = panel.refinery.remove_cut
	remove.pressed.emit()
	await settle()
	check(panel.refinery.cuts == ["naphtha", "kerosene"] and remove.disabled, "the rows stop at the kerosene: " + str(panel.refinery.cuts))
	(panel.refinery.add_cut as Button).pressed.emit()
	await settle()
	var last := rows.get_child(2) as OptionButton
	check(last.is_item_disabled(0) and last.is_item_disabled(1) and not last.is_item_disabled(3), "a row after the kerosene offers what comes later")
	check(_choose(last, "heavy"), "the heavy row")
	await settle()
	check(panel.refinery.cuts == ["naphtha", "kerosene", "heavy"], "three rows again: " + str(panel.refinery.cuts))
	(panel.refinery.rate as SpinBox).value = 2.0
	panel.requote()
	await settle()
	check(not panel.quote.is_empty(), "refinery quoted: " + panel.quote_error.text)
	var form_text := visible_text(panel)
	for key: String in ["works.refinery.source", "works.refinery.rate", "works.refinery.blend", "works.refinery.sludge"]:
		check(form_text.contains(tr(key).get_slice("%", 0).strip_edges()), "form label " + key)
	for key: String in ["works.refinery.burn_naphtha", "works.refinery.press_wax", "works.refinery.sludge_discard", "works.refinery.source_retort_oil"]:
		check(form_text.contains(tr(key)), "form text " + key)
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	clean(panel, "refinery build form")
	await shot("pet1d-form.png")
	await show_rows(panel, "WorksQuoteLine2", "WorksQuoteLine2")
	await shot("pet1d-form-options.png")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the refinery: " + JSON.stringify(built.get("error", {}))): return -1
	var id := int(built.works_id)
	_advance(session, 1)
	var inv: VBoxContainer = await _details(id)
	check(_reasons(inv, id).contains(tr("works.refinery.reason.no_wash_acid")), "no strong acid yet: " + _reasons(inv, id))

	# With region 1's strong acid and caustic soda it runs.
	ship("sulfuric_acid", 800.0)
	ship("caustic_soda", 40.0)
	var record := {}
	for _d in range(30):
		_advance(session, 1)
		record = _record(session, id, "refinery")
		if float(record.get("lamp_oil_kg", 0.0)) > 100.0 and str(_works_by_id(session, id).get("status", "")) == "running" and record.get("limit") == null: break
	check(float(record.get("lamp_oil_kg", 0.0)) > 100.0, "the refinery ran: " + JSON.stringify(_works_by_id(session, id)))
	check(bool(record.get("lamp_passes", false)) and absf(float(record.get("burning_point_c", 0.0)) - 51.667) < 0.01, "straight kerosene burns at 125 F: " + str(record.get("burning_point_c")))
	inv = await _details(id)
	for row: Array in [["WorksRefinerySize_%d", "works.refinery.rate"], ["WorksRefineryDepotAcid_%d", "works.refinery.acid_strength"], ["WorksRefineryCrude_%d", "works.refinery.crude_line"], ["WorksRefineryLamp_%d", "works.refinery.lamp_line"], ["WorksRefineryWax_%d", "works.refinery.wax_line"], ["WorksRefineryNaphtha_%d", "works.refinery.naphtha_line"], ["WorksRefineryHeavy_%d", "works.refinery.heavy_line"], ["WorksRefineryCoke_%d", "works.refinery.coke_line"], ["WorksRefineryAcid_%d", "works.refinery.acid_line"], ["WorksRefinerySoda_%d", "works.refinery.soda_line"], ["WorksRefinerySludge_%d", "works.refinery.sludge_line"], ["WorksRefinerySpentSoda_%d", "works.refinery.spent_soda_line"], ["WorksRefineryOwnFuel_%d", "works.refinery.own_fuel_line"], ["WorksRefineryCoal_%d", "works.refinery.coal_line"], ["WorksRefineryChiller_%d", "works.refinery.chiller_line"]]:
		_starts(inv, str(row[0]) % id, str(row[1]))
	check(_text_of(inv, "WorksRefineryLamp_%d" % id).contains("51.7 ℃"), "the burning point: " + _text_of(inv, "WorksRefineryLamp_%d" % id))
	check(_text_of(inv, "WorksNote_%d" % id) == tr("works.refinery.note_stock_fire"), "ACID2e stock fire note")
	check(_text_of(inv, "WorksNote_%d_1" % id) == tr("works.petroleum.note_fire"), "fire note")
	check(_text_of(inv, "WorksNote_%d_2" % id) == tr("works.petroleum.note_provisional"), "provisional note")
	await show_rows(inv, "WorksRefineryCrude_%d" % id, "WorksNote_%d_1" % id)
	clean(inv, "refinery details")
	await shot("pet1d-refinery.png")
	return id


func market_flow(id: int) -> void:
	var session: RefCounted = sandbox.session
	var inv: VBoxContainer = await _details(id)
	for ware: String in ["lamp_oil", "paraffin_wax", "naphtha"]:
		check(inv.find_child("WarehouseWorks_" + ware, true, false) != null, ware + " in the warehouse")
		var ware_sell := inv.find_child("WarehouseSell_" + ware, true, false) as Button
		check(ware_sell != null, ware + " sells")
	check(_text_of(inv, "LampOilIncumbentsTitle") == tr("regional_inventory.lamp_oil_market.incumbents_title"), "lamp oil market title")
	check(_text_of(inv, "LampOilMarketNote_note_standard") == tr("regional_inventory.lamp_oil_market.note_standard"), "the standard note")
	check(_text_of(inv, "LampOilMarketNote_note_unmeasured") == tr("regional_inventory.lamp_oil_market.note_unmeasured"), "the unmeasured note")
	check(_text_of(inv, "NaphthaIncumbentsTitle") == tr("regional_inventory.naphtha_market.incumbents_title"), "naphtha market title")
	await show_rows(inv, "WarehouseWorks_lamp_oil", "LampOilMarketNote_note_unmeasured")
	clean(inv, "markets")
	await shot("pet1d-market.png")
	var held := _store_kg(session, "lamp_oil")
	var sell := inv.find_child("WarehouseSell_lamp_oil", true, false) as Button
	if sell == null: return
	sell.pressed.emit()
	await settle()
	var dialog := inv.find_child("PetroleumSaleConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null and dialog.visible, "the sale window"):
		check(_text_of(dialog, "PetroleumSaleText").contains(tr("works.market_item.lamp_oil")), "the market's name: " + _text_of(dialog, "PetroleumSaleText"))
		clean(dialog, "sale window")
		await shot("pet1d-sale.png")
		dialog.confirmed.emit()
		await settle()
		check(_store_kg(session, "lamp_oil") < held - 1.0, "the lamp oil is sold")
		check(inv.status.text.contains(tr("works.market_item.lamp_oil")), "the sale is told: " + inv.status.text)

	# All the naphtha blended in: below the standard, kept as its own item.
	inv = await _details(id)
	(inv.find_child("WorksRefinery_%dBlend" % id, true, false) as SpinBox).value = 100
	(inv.find_child("WorksRefineryApply_%d" % id, true, false) as Button).pressed.emit()
	await settle()
	_advance(session, 1)
	inv = await _details(id)
	check(_reasons(inv, id).contains(tr("works.refinery.reason.off_spec")), "off the standard: " + _reasons(inv, id))
	check(inv.find_child("WorksRefineryLamp_%d" % id, true, false) == null, "no lamp oil row")
	_starts(inv, "WorksRefineryOffSpec_%d" % id, "works.refinery.off_spec_line")
	check(_store_kg(session, "off_spec_lamp_oil") > 100.0 and _store_kg(session, "lamp_oil") == 0.0, "kept apart: %f kg" % _store_kg(session, "off_spec_lamp_oil"))
	check(inv.find_child("WarehouseWorks_off_spec_lamp_oil", true, false) != null and inv.find_child("WarehouseSell_off_spec_lamp_oil", true, false) == null, "its own item, not sold")
	check(visible_text(inv).contains(tr("works.item.off_spec_lamp_oil")), "named in the warehouse")
	# The works' state in the list, with its reason.
	await show_rows(inv, "WorksReasons_%d" % id, "WorksReasons_%d" % id)
	clean(inv, "off the standard")
	await shot("pet1d-offspec.png")
	await show_rows(inv, "WorksRefineryOffSpec_%d" % id, "WorksRefineryDepotAcid_%d" % id)
	clean(inv, "off-specification rows")
	await shot("pet1d-offspec-rows.png")

	# Straight kerosene again: the stored kerosene fires the still first.
	(inv.find_child("WorksRefinery_%dBlend" % id, true, false) as SpinBox).value = 0
	(inv.find_child("WorksRefineryApply_%d" % id, true, false) as Button).pressed.emit()
	await settle()
	var before := _store_kg(session, "off_spec_lamp_oil")
	_advance(session, 1)
	var record := _record(session, id, "refinery")
	check(bool(record.get("lamp_passes", false)) and float(record.get("off_spec_burnt_kg", 0.0)) > 0.0, "the stored kerosene burns: " + str(record))
	check(_store_kg(session, "off_spec_lamp_oil") < before - 1.0, "less of it is held")


## PET1e: the cracked comparison and its build form; then the port's refinery
## distils slowly for a day and goes back to straight.
func cracking_flow(id: int) -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(PORT).get("ok", false), "show the port")
	var view: Control = await study("petroleum_lamp_oil_cracking")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(stage.get("best_id") != null, "the cracked comparison has a best site: " + str(stage.get("unestimated_reason")))
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.build_controls.petroleum_lamp_oil_cracking")), "its route")
	check(shown.contains(tr("location_study.petroleum.per_t_lamp_oil")) and shown.contains(tr("location_study.build_details.refinery_button")), "per tonne of lamp oil, the refinery button")
	await shot("pet1d-compare-cracking.png")
	view.request_petroleum_build()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "refinery", "the cracking refinery form"): return
	check(str(panel.View.value(panel.refinery.method)) == "cracking", "the form chooses cracking")
	_cracking_controls(panel.refinery, "the build form")
	check(panel.find_child("WorksFormRefineryMethodNextDay", true, false) == null, "no next-day line before building")
	(panel.refinery.rate as SpinBox).value = 2.0
	panel.requote()
	await settle()
	check(not panel.quote.is_empty(), "cracking refinery quoted: " + panel.quote_error.text)
	var form_text := visible_text(panel)
	for key: String in ["works.refinery.method", "works.refinery.method_cracking", "works.petroleum.note_cracked_standard", "works.petroleum.note_cracked_price"]:
		check(form_text.contains(tr(key)), "form text " + key)
	await show_rows(panel, "WorksFormRefineryMethod", "WorksFormRefinerySludge")
	clean(panel, "cracking build form")
	await shot("pet1d-cracking-form.png")

	var inv: VBoxContainer = await _details(id)
	check(_text_of(inv, "WorksRefinery_%dMethodNextDay" % id) == tr("works.refinery.method_next_day"), "changes from the next day")
	var method := inv.find_child("WorksRefinery_%dMethod" % id, true, false) as OptionButton
	if not check(method != null and _choose(method, "cracking"), "choose cracking"): return
	await settle()
	for name_end: String in ["AddCut", "RemoveCut", "PressWax"]:
		check((inv.find_child("WorksRefinery_%d%s" % [id, name_end], true, false) as BaseButton).disabled, name_end + " held")
	for row: Node in inv.find_child("WorksRefinery_%dCuts" % id, true, false).get_children():
		check((row as OptionButton).disabled, "the cracking rows are fixed")
	check((inv.find_child("WorksRefinery_%dNoteCrackedStandard" % id, true, false) as Label).visible, "the standard note")
	(inv.find_child("WorksRefineryApply_%d" % id, true, false) as Button).pressed.emit()
	await settle()
	var record := {}
	for _d in range(5):
		_advance(session, 1)
		record = _record(session, id, "refinery")
		if bool(record.get("cracked", false)) and float(record.get("crude_t", 0.0)) > 0.5: break
	if not check(bool(record.get("cracked", false)), "it distilled slowly: " + JSON.stringify(_works_by_id(session, id))): return
	check(bool(record.get("lamp_passes", false)) and absf(float(record.get("burning_point_c", 0.0)) - 43.333) < 0.01, "cracked kerosene burns at 110 F: " + str(record.get("burning_point_c")))
	var share := float(record.get("lamp_oil_kg", 0.0)) / (float(record.get("crude_t", 0.0)) * 1000.0)
	check(share > 0.74 and share < 0.76, "three quarters of the crude is lamp oil: %f" % share)
	check(float(record.get("wax_kg", 0.0)) == 0.0 and float(record.get("cracked_gas_burnt_kg", 0.0)) > 0.0, "no wax, its gas in the furnaces: " + str(record))
	inv = await _details(id)
	check(str(inv.View.value(inv.find_child("WorksRefinery_%dMethod" % id, true, false))) == "cracking", "the built works keeps cracking")
	_starts(inv, "WorksRefineryCrackedGas_%d" % id, "works.refinery.cracked_gas_line")
	check(inv.find_child("WorksRefineryWax_%d" % id, true, false) == null, "no wax row")
	check(inv.find_child("WorksRefineryChiller_%d" % id, true, false) == null, "no chiller row")
	await show_rows(inv, "WorksRefinery_%dMethod" % id, "WorksRefinery_%dSludge" % id)
	clean(inv, "cracking refinery")
	await shot("pet1d-cracking.png")
	await show_rows(inv, "WorksRefineryCrude_%d" % id, "WorksRefineryCoal_%d" % id)
	await shot("pet1d-cracking-rows.png")

	method = inv.find_child("WorksRefinery_%dMethod" % id, true, false) as OptionButton
	check(_choose(method, "straight"), "back to straight")
	await settle()
	check(not (inv.find_child("WorksRefinery_%dPressWax" % id, true, false) as BaseButton).disabled, "wax can be pressed again")
	check(not (inv.find_child("WorksRefinery_%dNoteCrackedStandard" % id, true, false) as Label).visible, "the note goes")
	(inv.find_child("WorksRefineryApply_%d" % id, true, false) as Button).pressed.emit()
	await settle()
	_advance(session, 1)
	record = _record(session, id, "refinery")
	check(not bool(record.get("cracked", false)) and absf(float(record.get("burning_point_c", 0.0)) - 51.667) < 0.01, "straight again: " + str(record))


## The rows and 「蝋を搾る」 held for cracking, and its notes.
func _cracking_controls(inputs: Dictionary, where: String) -> void:
	check(inputs.cuts == ["naphtha", "kerosene", "heavy"], where + " has the record's rows: " + str(inputs.cuts))
	check((inputs.press_wax as CheckBox).disabled and (inputs.add_cut as Button).disabled and (inputs.remove_cut as Button).disabled, where + " holds the rows")
	for note: Label in inputs.cracked_notes:
		check(note.visible, where + " notes")


func retort_flow() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(HILLS).get("ok", false), "show the hills")
	var site := _land_near(session, CANNEL + Vector2(500, -500))
	var form: VBoxContainer = await _open_form(site, "shale_retort_works")
	check(form.retort_box.visible and not form.refinery_box.visible, "retort form")
	check(_text_of(form, "WorksKindNote") == tr("works.petroleum.description_retort"), "the retort's description")
	_choose(form.retort.rock, "cannel_coal")
	(form.retort.rate as SpinBox).value = 10
	form.requote()
	await settle()
	check(not form.quote.is_empty(), "retort quoted: " + form.quote_error.text)
	var form_text := visible_text(form)
	for key: String in ["works.retort.rock", "works.retort.rate"]:
		check(form_text.contains(tr(key).get_slice("%", 0).strip_edges()), "form label " + key)
	check(form_text.contains(tr("pet.bed.oil_shale")) and form_text.contains(tr("pet.bed.cannel_coal")), "the two rocks")
	await show_rows(form, "WorksKind", "WorksQuoteLine2")
	clean(form, "retort build form")
	await shot("pet1d-retort-form.png")
	var id: int = await _build(form, "shale_retort_works", func(_p: VBoxContainer): pass)
	if id < 0: return
	var record := {}
	for _d in range(5):
		_advance(session, 1)
		record = _record(session, id, "shale_retort")
		if float(record.get("oil_kg", 0.0)) > 0.0: break
	check(float(record.get("oil_kg", 0.0)) > 0.0, "the retort works ran: " + JSON.stringify(_works_by_id(session, id)))
	# Cannel coal's gas is more than its retorts take; the rest burns.
	check(float(record.get("gas_flared_kg", 0.0)) > 0.0 and float(record.get("coal_t", 1.0)) == 0.0, "the gas alone: " + str(record))
	var inv: VBoxContainer = await _details(id)
	for row: Array in [["WorksRetortSize_%d", "works.retort.rate"], ["WorksRetortRock_%d", "works.retort.rock_line"], ["WorksRetortOil_%d", "works.retort.oil_line"], ["WorksRetortLiquor_%d", "works.retort.liquor_line"], ["WorksRetortSpent_%d", "works.retort.spent_line"], ["WorksRetortGas_%d", "works.retort.gas_line"], ["WorksRetortFlared_%d", "works.retort.flared_line"], ["WorksRetortCoal_%d", "works.retort.coal_line"], ["WorksRetortWater_%d", "works.retort.water_line"]]:
		_starts(inv, str(row[0]) % id, str(row[1]))
	check(_text_of(inv, "WorksNote_%d" % id) == tr("works.petroleum.note_provisional"), "provisional note")
	check(inv.find_child("WarehouseWorks_retort_crude_oil", true, false) != null, "the retort oil is stored")
	await show_rows(inv, "WorksRetortRock_%d" % id, "WorksNote_%d" % id)
	clean(inv, "retort details")
	await shot("pet1d-retort.png")

	check(region.set_region(PLATEAU).get("ok", false), "show the plateau")
	var view: Control = await study("petroleum_shale_oil")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(stage.get("best_id") != null, "the shale oil comparison has a best site: " + str(stage.get("unestimated_reason")))
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.petroleum.per_t_shale_oil")), "per tonne of retort oil")
	check(shown.contains(tr("location_study.build_details.retort_button")), "the retort button")
	await shot("pet1d-compare-shale.png")


## The sentences the works' states and days show.
func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["refinery", "no_crude", "works.refinery.reason.no_crude"], ["refinery", "no_wash_acid", "works.refinery.reason.no_wash_acid"], ["refinery", "no_soda_ash", "works.reason.no_soda_ash"], ["refinery", "no_quicklime", "works.reason.no_quicklime"], ["refinery", "no_fuel", "works.reason.no_fuel"], ["refinery", "no_water", "works.reason.water_short"], ["shale_retort_works", "no_rock", "works.retort.reason.no_rock"], ["shale_retort_works", "no_fuel", "works.reason.no_fuel"], ["shale_retort_works", "no_water", "works.reason.water_short"]]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "%s %s: %s" % [entry[0], entry[1], str(lines)])
	var short := {"crude": "works.nitric.reduced", "wash_acid": "works.nitric.reduced", "rock": "works.nitric.reduced", "fuel": "works.nitric.reduced", "soda_ash": "works.refinery.reduced_causticize", "quicklime": "works.refinery.reduced_causticize", "water": "works.reduced.water", "funds": "works.reduced.funds"}
	for entry: Array in [["refinery", "refinery", ["crude", "wash_acid", "soda_ash", "quicklime", "fuel", "water", "funds"]], ["shale_retort_works", "shale_retort", ["rock", "fuel", "water", "funds"]]]:
		for limit: String in entry[2]:
			var cut: Array = panel_script.reason_lines({"kind": entry[0], "status": "running", "last": {entry[1]: {"limit": limit, "lamp_oil_kg": 0.0}}}, 0)
			check(cut.size() == 1 and str(cut[0][0]) == tr(str(short[limit])), "reduced day sentence %s %s: %s" % [entry[0], limit, str(cut)])
	var strength: String = tr("works.refinery.acid_strength") % "64.5"
	check(strength.contains("64.5 %") and strength.contains("74 %") and not strength.contains("%%"), "the strength sentence: " + strength)
	# PET1d-2.1: the causticized soda ash and quicklime.
	var day := {"crude_t": 2.0, "lamp_passes": true, "lamp_oil_kg": 1080.0, "own_fuel_t": 0.1, "coal_t": 0.0, "soda_ash_kg": 1.8, "quicklime_kg": 1.0}
	var shown_rows := {}
	for line: Array in panel_script.refinery_lines({"last": {"refinery": day}}):
		shown_rows[str(line[0])] = tr(str(line[1])) % line[2]
	for entry: Array in [["WorksRefinerySodaAsh_%d", "works.refinery.soda_ash_line"], ["WorksRefineryQuicklime_%d", "works.refinery.quicklime_line"]]:
		var row := str(shown_rows.get(str(entry[0]), ""))
		check(row.begins_with(tr(str(entry[1])).get_slice("%", 0)) and row.ends_with(tr(str(entry[1])).get_slice("%s", 1)), "the causticized " + str(entry[1]) + ": " + str(shown_rows))
	# The depot's strength shows while a refinery waits.
	var waiting: Array = panel_script.refinery_lines({"wash_acid_percent": 64.5})
	check(waiting.size() == 1 and str(waiting[0][0]) == "WorksRefineryDepotAcid_%d" and str(waiting[0][2][0]) == "64.5", "the strength alone: " + str(waiting))
	check(tr("works.refinery.reason.no_wash_acid").contains("74 %"), "the acid's strength")
	# PET1e: a crude without the cracking record runs straight and says so.
	var straight: Array = panel_script.reason_lines({"kind": "refinery", "status": "running", "last": {"refinery": {"no_cracking_record": true, "lamp_oil_kg": 0.0}}}, 0)
	check(straight.size() == 1 and str(straight[0][0]) == tr("works.refinery.reason.no_cracking_record"), "no cracking record: " + str(straight))
	var cracked := {}
	for line: Array in panel_script.refinery_lines({"last": {"refinery": {"crude_t": 2.0, "lamp_passes": true, "lamp_oil_kg": 1500.0, "own_fuel_t": 0.0, "coal_t": 0.1, "cracked_gas_burnt_kg": 50.0, "cracked_gas_flared_kg": 8.0}}}):
		cracked[str(line[0])] = tr(str(line[1])) % line[2]
	check(str(cracked.get("WorksRefineryCrackedGas_%d", "")) == tr("works.refinery.cracked_gas_line") % "50", "the cracked gas row: " + str(cracked))
	check(str(cracked.get("WorksRefineryCrackedFlared_%d", "")) == tr("works.refinery.cracked_flared_line") % "8.00", "the flared gas row: " + str(cracked))
	var study_script: GDScript = load("res://scripts/location_study.gd")
	var lacking: String = study_script.petroleum_unestimated_text({"unestimated_reason": "no_cracking_record"}, {"route": "petroleum_lamp_oil_cracking"})
	check(lacking == tr("location_study.petroleum.unestimated_cracking"), "no record to estimate: " + lacking)


## Pick `source` rows of the send dialog by `matches`.
func _pick_cargo(cargo: OptionButton, matches: Callable) -> int:
	for index in range(cargo.item_count):
		if matches.call(cargo.get_item_metadata(index)):
			cargo.select(index)
			cargo.item_selected.emit(index)
			return index
	return -1


## Send from the port home through the planet screen's window: returns the
## days on the way, or 0.
func _send_home(planet_view: Control, matches: Callable, kg: float, label: String, screenshot: String) -> int:
	var dialog: ConfirmationDialog = planet_view.open_send_dialog(PORT)
	await settle()
	var destination := dialog.find_child("ShipDestination", true, false) as OptionButton
	for index in range(destination.item_count):
		if destination.get_item_id(index) == 1:
			destination.select(index)
			destination.item_selected.emit(index)
	var cargo := dialog.find_child("ShipCargo", true, false) as OptionButton
	var picked := _pick_cargo(cargo, matches)
	if not check(picked >= 0, "the cargo " + label): return 0
	check(cargo.get_item_text(picked).begins_with(label), "named " + cargo.get_item_text(picked))
	var amount := dialog.find_child("ShipAmount", true, false) as SpinBox
	amount.value = kg
	var quote := {}
	var mode := dialog.find_child("ShipMode", true, false) as OptionButton
	for index in range(mode.item_count):
		mode.select(index)
		mode.item_selected.emit(index)
		quote = planet_view.update_quote()
		if quote.get("ok", false): break
	if not check(quote.get("ok", false), "a quote for %s: %s" % [label, str(quote)]): return 0
	clean(dialog, "send window")
	if not screenshot.is_empty(): await shot(screenshot)
	var sent: Dictionary = planet_view.send_shipment()
	check(sent.get("ok", false), "send " + label + ": " + str(sent.get("error", {})))
	dialog.hide()
	await settle()
	return int(quote.days)


## PET1d-2.1: home has no oil, so its comparison takes the port's analysed
## crude, notes the freight between regions, and its build form takes that
## crude before it is brought.
func home_comparison(crude_name: String) -> void:
	check(region.set_region(1).get("ok", false), "show region 1")
	var view: Control = await study("petroleum_lamp_oil")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	if not check(stage.get("best_id") != null, "home compares on the port's crude: " + str(stage.get("unestimated_reason"))): return
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.petroleum.note_other_regions")), "the other regions' note")
	var transit := int(view.selected().get("transit_days", 0))
	check(transit > 0 and shown.contains(tr("location_study.petroleum.transit_days") % transit), "the days from the port: %d" % transit)
	check(str(view.selected().get("stored", "")) == "crude_2_paraffinic", "its crude is the port's: " + str(view.selected()))
	await shot("pet1d-compare-home.png")
	view.request_petroleum_build()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "refinery", "the home refinery form"): return
	var source := panel.refinery.source as OptionButton
	check(str(panel.View.value(source)) == "crude_2_paraffinic" and source.get_item_text(source.selected) == crude_name, "the form takes it: " + source.get_item_text(source.selected))
	check(region.set_region(PORT).get("ok", false), "back to the port")


func transport_flow(refinery_id: int) -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(PORT).get("ok", false), "show the port")
	for _d in range(40):
		var tanks: Array = session.call("works_in", region.session, PORT).get("crude_sources", {}).get("tanks", [])
		if not tanks.is_empty() and float(tanks[0].kg) >= 2500.0 and _store_kg(session, "lamp_oil") >= 600.0: break
		_advance(session, 1)
	var tank: Dictionary = session.call("works_in", region.session, PORT).get("crude_sources", {}).get("tanks", [{}])[0]
	if not check(float(tank.get("kg", 0.0)) >= 2000.0 and _store_kg(session, "lamp_oil") >= 500.0, "crude in the tank and lamp oil in the port: " + str(tank)): return
	var crude_name: String = tr("works.item.crude_from") % region.region_name(PORT)
	await home_comparison(crude_name)
	await screen("planet")
	var planet_view: Control = current_scene
	var tank_label := tr("works.refinery.source_tank").get_slice("%", 0)
	var days := await _send_home(planet_view, func(source: Dictionary): return source.has("tank_x_m"), 2000.0, tank_label, "pet1d-send.png")
	var lamp_days := await _send_home(planet_view, func(source: Dictionary): return str(source.cargo) == "lamp_oil", 500.0, tr("works.item.lamp_oil"), "")
	if days <= 0 or lamp_days <= 0: return
	# The port refinery may rest while the crude travels.
	session.call("pause_works_in", region.session, PORT, refinery_id)
	_advance(session, maxi(days, lamp_days))
	check(region.set_region(1).get("ok", false), "show region 1")
	var crude := _store_kg(session, "crude_2_paraffinic")
	check(absf(crude - 2000.0) < 0.001, "the crude arrived: %f kg" % crude)
	check(_store_kg(session, "lamp_oil") >= 500.0 - 0.001, "the lamp oil arrived")
	# Beside the electrolysis works, which the roads reach.
	var cells := {}
	for w: Dictionary in session.call("works_in", region.session, 1).get("works", []):
		if str(w.kind) == "chlor_alkali_works": cells = w
	if not check(not cells.is_empty(), "region 1's electrolysis works"): return
	var site := _land_near(session, Vector2(float(cells.x_m), float(cells.z_m)) + Vector2(250, 250))
	var form: VBoxContainer = await _open_form(site, "refinery")
	check(str(form.View.value(form.refinery.source)) == "crude_2_paraffinic", "the brought crude is the form's source: " + str(form.View.value(form.refinery.source)))
	var source := form.refinery.source as OptionButton
	check(source.get_item_text(source.selected) == crude_name, "named by its region: " + source.get_item_text(source.selected))
	(form.refinery.rate as SpinBox).value = 1.0
	form.requote()
	await settle()
	var built: Dictionary = form.build()
	if not check(built.get("ok", false), "build the home refinery: " + JSON.stringify(built.get("error", {}))): return
	var id := int(built.works_id)
	var record := {}
	for _d in range(10):
		_advance(session, 1)
		record = _record(session, id, "refinery")
		if float(record.get("lamp_oil_kg", 0.0)) > 100.0: break
	check(float(record.get("lamp_oil_kg", 0.0)) > 100.0 and bool(record.get("lamp_passes", false)), "the home refinery ran on it: " + JSON.stringify(_works_by_id(session, id)))
	check(_store_kg(session, "crude_2_paraffinic") < crude - 100.0, "its crude is used")
	var inv: VBoxContainer = await _details(id)
	check(str(inv.View.value(inv.find_child("WorksRefinery_%dSource" % id, true, false))) == "crude_2_paraffinic", "the built works keeps its source")
	check(visible_text(inv).contains(crude_name), "the warehouse names it: " + crude_name)
	await show_rows(inv, "WorksRefinerySize_%d" % id, "WorksRefineryDepotAcid_%d" % id)
	clean(inv, "home refinery")
	await shot("pet1d-brought-crude.png")


func map_flow() -> void:
	check(region.set_region(PORT).get("ok", false), "show the port's map")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	await settle()
	check(tr("works.legend").ends_with("▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend ends with ▤ ▦ ▼ ✚ ◐")
	check(view.legend.text.contains(tr("works.legend")), "the legend is shown")
	check(tr("works.panel.description").contains(tr("works.name.refinery")) and tr("works.panel.description").contains(tr("works.name.shale_retort_works")), "the build section names them")
	var font := view.get_theme_default_font()
	check(font.has_char("▤".unicode_at(0)) and font.has_char("▦".unicode_at(0)), "the marks are in the font")
	# The cursor away from the works, so that its mark shows.
	view.select_position(Vector2(8000, 8000))
	await settle()
	clean(view.works_panel, "map")
	await shot("pet1d-map.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d PET1d screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER PET1D checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("PET1D PASS / %d checks" % checks)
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
	await unestimated_flow()
	await petroleum_flow()
	if not await supply_flow(): finish(); return
	port_coal()
	var id := await refinery_flow()
	if id >= 0:
		await market_flow(id)
		await cracking_flow(id)
		# Before the retort works, which spends most of the funds.
		await transport_flow(id)
	await retort_flow()
	await map_flow()
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	finish()
