extends SceneTree
## HP1d smoke test & screenshot capture (docs/design/hp1-high-pressure.md
## 「HP1d の設計」「HP1d.1」), all in region 1: the soda works is built where
## the coal's smoke has reached the water (HP1d.1):
## - 「アンモニア合成工場」 built from the map's form beside a salt electrolysis
##   works, its day rows (electric and steam), notes and stoppage sentences
## - 「触媒を入れ替える」 and its notice
## - 「硫安工場」 with 「原料」「液体アンモニア」, sized in its kg, and its stop
##   without liquid ammonia
## - the stops for want of all hydrogen or current, and the ammonia market's
##   note
## - the soda works' 「アンモニアの補給（倉庫から %s kg・商人から %s kg）」
## - the warehouse's 「液体アンモニア」 sale and the ammonia market
## - 「アンモニア（合成）」 location comparison and 「この場所にアンモニア合成工場を建てる」
## - the map's ◩ and legend
## - TXT1: the salt works' card on the terrain map (txt1-map-factories.png)
## With an output directory argument, saves the `hp1d-*.png` screenshots and
## TXT1's map.
const Fixture = preload("res://tests/m14_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const SHOTS := 10
## The region of every works here.
const PLANT := 1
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
		printerr("FAIL: HP1D " + message)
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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "location_study.", "ammonia_works", "liquid_ammonia", "ammonia_synthesis", "chlor_alkali", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("HP1D capture: ", file_name)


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


func _record(session: RefCounted, works_id: int, key: String) -> Dictionary:
	var last: Variant = _works_by_id(session, works_id).get("last")
	var found: Variant = (last as Dictionary).get(key) if last is Dictionary else null
	return found if found is Dictionary else {}


func _store_kg(session: RefCounted, item: String) -> float:
	for entry: Dictionary in session.call("works_in", region.session, PLANT).get("store", []):
		if str(entry.item) == item: return float(entry.kg)
	return 0.0


func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for mine: Dictionary in session.call("mines_in", region.session, PLANT).get("mines", []):
			if float(mine.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, PLANT, int(mine.mine_id))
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
			var site: Dictionary = session.call("works_site_in", region.session, PLANT, roundi(at.x), roundi(at.y))
			if site.get("ok", false) and bool(site.get("land", false)):
				return at
	return Vector2.INF


## The warehouse's liquid ammonia sold, if any.
func _sell_ammonia(session: RefCounted) -> void:
	if _store_kg(session, "liquid_ammonia") > 0.0:
		check(session.call("sell_ammonia_in", region.session, PLANT).get("ok", false), "sell the ammonia")


## A works' reason lines in the inventory's list.
func _reasons(inv: Node, works_id: int) -> String:
	var reasons := inv.find_child("WorksReasons_%d" % works_id, true, false)
	return visible_text(reasons) if reasons != null else ""


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d HP1d screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER HP1D checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("HP1D PASS")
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
	var notes: Node = root.get_node("NotebookWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = false
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "loan " + loan)
	var session: RefCounted = sandbox.session

	# The sources surveyed, a saltworks and a lead chamber (the sulfuric
	# acid), coal and limestone mines (lots) and a coal-fired lime kiln.
	check(region.set_region(PLANT).get("ok", false), "show R1")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "R1 survey")
	region.refresh_view()
	var conditions: Dictionary = load("res://scripts/location_study.gd").SALTWORKS_TRADITIONAL
	var salt_sites: Dictionary = sandbox.compare_saltworks_sites(conditions)
	if not check(salt_sites.get("ok", false) and not salt_sites.get("sites", []).is_empty(), "saltworks sites"): finish(); return
	check(sandbox.build_saltworks(int(salt_sites.sites[0].candidate_id), conditions).get("ok", false), "build saltworks")
	var pilot: Dictionary = notes.ensure_sulfuric().get_state().pilot_conditions
	var chamber_sites: Dictionary = sandbox.compare_lead_chamber_sites(pilot, 1.0)
	if not check(chamber_sites.get("ok", false) and not chamber_sites.get("sites", []).is_empty(), "lead chamber sites"): finish(); return
	var city_site := int(chamber_sites.sites[0].candidate_id)
	var chamber: Dictionary = sandbox.build_lead_chamber(city_site, pilot, 0.25)
	check(chamber.get("ok", false), "build lead chamber: " + JSON.stringify(chamber.get("error", {})))
	var mines := {}
	for source: Dictionary in W3.source_positions(region):
		var read: Dictionary = session.call("mine_site_in", region.session, PLANT, roundi(source.at.x), roundi(source.at.y))
		if read.get("ok", false) and str(read.get("mineral", "")) in ["limestone", "coal"] and not mines.has(str(read.mineral)):
			var built: Dictionary = session.call("build_mine_in", region.session, PLANT, int(read.deposit_id), 8.0)
			if built.get("ok", false):
				check(session.call("set_mine_output_in", region.session, PLANT, int(built.mine_id), "lots").get("ok", false), "mine lots")
				mines[str(read.mineral)] = source.at
	var lime_at: Vector2 = mines.get("limestone", Vector2.INF)
	var coal_at: Vector2 = mines.get("coal", Vector2.INF)
	if not check(lime_at != Vector2.INF and coal_at != Vector2.INF, "R1 coal and limestone mines"): finish(); return
	check(session.call("build_lime_kiln_in", region.session, PLANT, roundi(lime_at.x), roundi(lime_at.y), 1.0, "coal").get("ok", false), "build lime kiln")
	_advance(session, 20)

	# The ammonia works first, alone: no electrolysis works in its cell.
	var site := _land_near(session, coal_at + Vector2(500, 500))
	if not check(site != Vector2.INF, "a land point by the coal"): finish(); return
	var form: VBoxContainer = await _open_form(site, "ammonia_works")
	check(form.ammonia_box.visible and not (form.ammonium_sulfate_box as Control).visible, "ammonia form")
	(form.ammonia.kg as SpinBox).value = 20
	(form.ammonia.pressure as SpinBox).value = 200
	(form.ammonia.temperature as SpinBox).value = 500
	_choose(form.ammonia.drive, "electric")
	form.requote()
	await settle()
	check(not form.quote.is_empty(), "ammonia quoted: " + form.quote_error.text)
	await show_rows(form, "WorksFormAmmoniaRateBox", "WorksBuild")
	clean(form, "ammonia build form")
	await shot("hp1d-form.png")
	var nh3_id: int = await _build(form, "ammonia_works", func(_p: VBoxContainer): pass)
	if nh3_id < 0: finish(); return
	_advance(session, 1)
	var inv: VBoxContainer = await _details(nh3_id)
	check(visible_text(inv).contains(tr("works.ammonia.reason.no_electrolysis")), "no electrolysis sentence")

	# The power house and the cells (and chamber) in the same cell.
	form = await _open_form(site, "power_house")
	# Without a condenser: the site need not give a compound engine's cooling
	# water.
	var ph_id: int = await _build(form, "power_house", func(p: VBoxContainer):
		_choose(p.power.engine, "single_exhaust")
		(p.power.rating as SpinBox).value = 40)
	if ph_id < 0: finish(); return
	form = await _open_form(site, "chlor_alkali_works")
	var cells_id: int = await _build(form, "chlor_alkali_works", func(p: VBoxContainer):
		(p.cells.count as SpinBox).value = 27
		_choose(p.cells.anode, "magnetite")
		(p.cells.draw as SpinBox).value = 1.0
		_choose(p.cells.finish, "liquor"))
	if cells_id < 0: finish(); return
	check(session.call("add_bleach_chamber_in", region.session, PLANT, cells_id, 40).get("ok", false), "chamber")
	_advance(session, 6)
	var record := _record(session, nh3_id, "ammonia")
	check(float(record.get("ammonia_kg", 0.0)) > 1.0, "the ammonia works ran: " + JSON.stringify([_works_by_id(session, nh3_id), _works_by_id(session, ph_id).get("last"), _works_by_id(session, ph_id).get("reason"), _works_by_id(session, cells_id).get("reason")]))
	check(float(record.get("electric_kwh", 0.0)) > 0.0, "electric drive takes current")
	check(_store_kg(session, "liquid_ammonia") > 0.0, "liquid ammonia in the warehouse")
	inv = await _details(nh3_id)
	for row: Array in [["WorksNh3Output_%d", "works.ammonia.output_line"], ["WorksNh3Hydrogen_%d", "works.ammonia.hydrogen_line"], ["WorksNh3Power_%d", "works.ammonia.power_line"], ["WorksNh3Outlet_%d", "works.ammonia.outlet_line"], ["WorksNh3Catalyst_%d", "works.ammonia.catalyst_line"], ["WorksNh3Size_%d", "works.ammonia.rate"]]:
		_starts(inv, str(row[0]) % nh3_id, str(row[1]))
	check(_text_of(inv, "WorksNote_%d" % nh3_id) == tr("works.ammonia.note_nitrogen"), "nitrogen note")
	check(_text_of(inv, "WorksNote_%d_1" % nh3_id) == tr("works.ammonia.note_vessel"), "vessel note")
	# 27 cells give less hydrogen than 20 kg of ammonia a day takes.
	var reasons := inv.find_child("WorksReasons_%d" % nh3_id, true, false)
	check(reasons != null and visible_text(reasons).contains(tr("works.ammonia.reason.hydrogen")), "hydrogen sentence")
	await show_rows(inv, "WorksNh3Size_%d" % nh3_id, "WorksNote_%d_1" % nh3_id)
	clean(inv, "ammonia details")
	await shot("hp1d-works.png")

	# 「触媒を入れ替える」 after some days.
	var replace := inv.find_child("WorksNh3ReplaceCatalyst_%d" % nh3_id, true, false) as Button
	if check(replace != null and not replace.disabled, "the used catalyst can be replaced"):
		check(replace.text.begins_with(tr("works.ammonia.replace_button").get_slice("%s", 0)), "replace button: " + replace.text)
		var funds := int(sandbox.state().funds)
		replace.pressed.emit()
		await settle()
		check(int(sandbox.state().funds) < funds, "the catalyst is paid")
		check(visible_text(inv).contains(tr("works.ammonia.replaced").get_slice("%s", 0)), "catalyst notice")
		check(int(_works_by_id(session, nh3_id).get("ammonia_works", {}).get("catalyst_days_left", 0)) == 365, "a full new charge")
		replace = inv.find_child("WorksNh3ReplaceCatalyst_%d" % nh3_id, true, false) as Button
		check(replace != null and replace.disabled, "a new charge is not replaced")
		await show_rows(inv, "WorksNh3Catalyst_%d" % nh3_id, "WorksNotice_%d" % nh3_id)
		clean(inv, "catalyst replaced")
		await shot("hp1d-catalyst.png")

	# Steam drive: the steam row instead of the current.
	check(session.call("set_ammonia_works_in", region.session, PLANT, nh3_id, 200, 500, "steam", "electrolysis", "").get("ok", false), "to steam")
	_advance(session, 2)
	inv = await _details(nh3_id)
	_starts(inv, "WorksNh3Steam_%d" % nh3_id, "works.ammonia.steam_line")
	check(inv.find_child("WorksNh3Power_%d" % nh3_id, true, false) == null, "no current row with steam")
	check(session.call("set_ammonia_works_in", region.session, PLANT, nh3_id, 200, 500, "electric", "electrolysis", "").get("ok", false), "back to electric")
	_advance(session, 10)

	# 「硫安工場」 with 「原料」「液体アンモニア」.
	form = await _open_form(_land_near(session, site + Vector2(750, 0)), "ammonium_sulfate_works")
	check(_choose(form.ammonium_sulfate.feed, "liquid_ammonia"), "liquid ammonia feed choice")
	await settle()
	check(not (form.ammonium_sulfate.fuel_box as Control).visible, "no fuel for liquid ammonia")
	var kg_row := form.find_child("WorksFormRate_ammonium_sulfate_liquid", true, false) as SpinBox
	var liquor_row := form.find_child("WorksFormRate_ammonium_sulfate_works", true, false) as SpinBox
	check(kg_row.get_parent().get_parent().visible and not liquor_row.get_parent().get_parent().visible, "the liquid ammonia row alone")
	check(kg_row.suffix == "kg" and is_equal_approx(kg_row.min_value, 2.5) and is_equal_approx(kg_row.max_value, 1250.0), "the row in kg: %s %f %f" % [kg_row.suffix, kg_row.min_value, kg_row.max_value])
	check(visible_text(form).contains(tr("works.ammonium_sulfate.rate_liquid").get_slice("%s", 0).strip_edges()), "liquid ammonia amount label")
	await scroll_to(form.build_button)
	check(visible_text(form).contains(tr("works.ammonium_sulfate.feed")), "feed label")
	clean(form, "ammonium sulfate form")
	await shot("hp1d-as-feed.png")
	var as_id: int = await _build(form, "ammonium_sulfate_works", func(_p: VBoxContainer): pass)
	if as_id >= 0:
		var crystallized := false
		for _d in range(20):
			_advance(session, 1)
			if float(_record(session, as_id, "ammonium_sulfate").get("crystallized_t", 0.0)) > 0.0:
				crystallized = true
				break
		check(crystallized, "ammonium sulfate from liquid ammonia: " + JSON.stringify(_works_by_id(session, as_id)))
		inv = await _details(as_id)
		check(inv.find_child("WorksAsFuel_%d" % as_id, true, false) == null, "no fuel row for liquid ammonia")
		var feed_choice := inv.find_child("WorksAs_%dFeed" % as_id, true, false) as OptionButton
		check(feed_choice != null and str(feed_choice.get_item_metadata(feed_choice.selected)) == "liquid_ammonia", "the works shows its feed")
		var size_row := inv.find_child("WorksRate_%d" % as_id, true, false) as SpinBox
		check(size_row != null and size_row.suffix == "kg" and is_equal_approx(size_row.value, 25.0), "the details' size in kg: " + str(size_row.value if size_row != null else -1.0))
		check(is_equal_approx(float(_works_by_id(session, as_id).get("t_per_day", 0.0)), 0.025), "25 kg a day")
		check(session.call("pause_works_in", region.session, PLANT, as_id).get("ok", false), "pause AS works")

	# The soda works, where the smoke has reached the water, takes the
	# warehouse's ammonia first.
	_advance(session, 6)
	var soda: Dictionary = sandbox.build_factory(city_site, "solvay", 0.995, 0.25)
	if check(soda.get("ok", false), "build Solvay: " + JSON.stringify(soda.get("error", {}))):
		var soda_id := int(soda.factory_id)
		var made := {}
		for _d in range(15):
			_advance(session, 1)
			for factory: Dictionary in sandbox.regional_state(PLANT).get("factories", []):
				if int(factory.get("id", -1)) == soda_id and factory.get("ammonia_makeup") is Dictionary:
					made = factory.ammonia_makeup
			if not made.is_empty(): break
		check(not made.is_empty() and float(made.get("warehouse_kg", 0.0)) > 0.0, "the soda works took the warehouse ammonia: " + JSON.stringify(made))
		inv = await _details(soda_id)
		_starts(inv, "FactoryAmmoniaMakeup_%d" % soda_id, "regional_inventory.ammonia_makeup")
		var ammonia_name := tr("regional_inventory.market_item.ammonia")
		check(visible_text(inv).contains(tr("mine.supply.warehouse") % [ammonia_name, ammonia_name]), "supply line names the warehouse: " + visible_text(inv.factory_details))
		var makeup_row := inv.find_child("FactoryAmmoniaMakeup_%d" % soda_id, true, false) as Control
		if makeup_row != null: await scroll_to(makeup_row)
		clean(inv, "soda details")
		await shot("hp1d-soda-makeup.png")

		check(session.call("pause_factory_in", region.session, PLANT, soda_id).get("ok", false), "pause the soda works")

	# The market: the warehouse's liquid ammonia and the ammonia market.
	_advance(session, 6)
	var liquid_kg := _store_kg(session, "liquid_ammonia")
	check(liquid_kg > 5.0, "liquid ammonia stored: %f" % liquid_kg)
	inv = await _details(nh3_id)
	var sell := inv.find_child("WarehouseSell_liquid_ammonia", true, false) as Button
	if check(sell != null, "liquid ammonia sells"):
		var market_title := inv.find_child("AmmoniaIncumbentsTitle", true, false) as Control
		check(market_title != null and market_title.get_index() > sell.get_index(), "ammonia market under the liquid ammonia")
		check(_text_of(inv, "AmmoniaMarketNote_note_buyers") == tr("regional_inventory.ammonia_market.note_buyers"), "the few buyers note")
		await show_rows(inv, "WarehouseWorks_liquid_ammonia", "AmmoniaMarketNote_note_buyers")
		clean(inv, "markets")
		await shot("hp1d-market.png")
		var funds := int(sandbox.state().funds)
		sell.pressed.emit()
		await settle()
		var dialog := inv.find_child("AmmoniaSaleConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null and dialog.visible, "ammonia sale dialog"):
			check(_text_of(dialog, "AmmoniaSaleText").contains(tr("works.item.liquid_ammonia")), "sale names liquid ammonia")
			clean(dialog, "ammonia sale dialog")
			await shot("hp1d-sell.png")
			dialog.confirmed.emit()
			await settle()
			check(int(sandbox.state().funds) > funds, "ammonia sale pays")

	# Without liquid ammonia (just sold) the ammonium sulfate works stops.
	if as_id >= 0:
		check(session.call("resume_works_in", region.session, PLANT, as_id).get("ok", false), "resume AS works")
		# After the crew has re-formed (each day starts with an empty tank).
		for _d in range(20):
			if str(_works_by_id(session, as_id).get("reason", "")) == "no_liquid_ammonia": break
			_sell_ammonia(session)
			_advance(session, 1)
		inv = await _details(as_id)
		check(_reasons(inv, as_id).contains(tr("works.reason.no_liquid_ammonia")), "no liquid ammonia sentence: " + _reasons(inv, as_id))
		check(session.call("pause_works_in", region.session, PLANT, as_id).get("ok", false), "pause AS works again")

	# Without the cells there is no hydrogen at all.
	check(session.call("pause_works_in", region.session, PLANT, cells_id).get("ok", false), "pause the cells")
	_advance(session, 2)
	inv = await _details(nh3_id)
	check(_reasons(inv, nh3_id).contains(tr("works.ammonia.reason.no_hydrogen")), "no hydrogen sentence: " + _reasons(inv, nh3_id))
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	var no_current: Array = panel_script.reason_lines({"kind": "ammonia_works", "status": "stopped", "reason": "no_power"}, 0)
	check(no_current.size() == 1 and str(no_current[0][0]) == tr("works.ammonia.reason.no_power"), "no current sentence")

	# The location comparison with steam; water is read too.
	for power: String in ["water", "steam"]:
		await screen("location_study")
		var view: Control = current_scene
		check(_choose(view.route, "ammonia_synthesis"), "ammonia route")
		_choose(view.elec_power, power)
		await settle()
		view.refresh()
		await settle()
		view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
		await settle()
		var best: Dictionary = view.selected()
		if power == "steam":
			check(best.has("total_cost_per_t"), "steam estimate: " + JSON.stringify(best))
			check(view.notice.text.ends_with(tr("location_study.build_ui.notice_ammonia_synthesis").get_slice("／ ", 2)), "unit notice")
			check("anodes" in view.chart.keys, "anodes in the cost rows")
			check(view.energy.text.contains(tr("works.ammonia.drive")), "design lines: " + view.energy.text)
			var dc := tr("location_study.ammonia_synthesis.dc_line") % ("%.2f" % float(best.get("dc_mwh_per_t", 0.0)))
			check(view.energy.text.contains(dc), "direct current per tonne of ammonia: " + dc)
			clean(view, "steam comparison")
			await shot("hp1d-compare.png")
			var request: Dictionary = view.request_ammonia_build()
			check(str(request.get("kind", "")) == "ammonia_works" and request.has("drive"), "build request")
			await settle()
			var panel: VBoxContainer = current_scene.works_panel
			check(panel.current_kind() == "ammonia_works", "form takes the request")
			check(str(panel.ammonia.drive.get_item_metadata(panel.ammonia.drive.selected)) == str(request.drive), "form takes the drive")
		else:
			print("HP1D water comparison: ", best.get("total_cost_per_t", "unestimated"))
			clean(view, "water comparison")

	# The map's ◩ and the legend.
	await screen("region_map")
	current_scene.set_mode("resources")
	current_scene.select_position(site + Vector2(6000, -6000))
	await settle()
	check(tr("works.legend").ends_with("◩ " + tr("works.name.ammonia_works") + "　■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend ends with ◩")
	check(get_root().get_theme_default_font() != null, "default font")
	await shot("hp1d-map.png")

	# TXT1: the cards on the terrain map name the salt works as a salt works.
	current_scene.set_mode("terrain")
	await settle()
	var salt_cards: Array = current_scene.map._data.get("regional_factories", []).filter(func(f: Dictionary): return str(f.get("method_code", "")) == "saltworks")
	check(not salt_cards.is_empty() and salt_cards.all(func(f: Dictionary): return current_scene.map.factory_method_name(f) == tr("RUST_INDUSTRY_ROUTE_SALTWORKS")), "TXT1 the salt works' card: " + str(salt_cards.size()))
	await shot("txt1-map-factories.png")

	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of HP1D")
	finish()
