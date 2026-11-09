extends SceneTree
## W3: every region with a base plays in the same screens. Open regions 2
## (factory site) and 3 (research station), read the expedition reports as
## field records in the research notebook, show region 2 from the top bar,
## survey its sources from the map (the sample travels to the central
## laboratory), compare sites and build a factory, produce, sell at the
## port's market and to its merchant (other prices and limits than region
## 1), deliver a port order from the region-2 warehouse (refused from region
## 1), and save and load all regions.
const T = preload("res://tests/text_check.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const SAVE := "user://w3-test.json"
var failures := 0
var checks := 0
## With an output folder (tools/capture-w3.sh), the same run also saves the
## review screenshots w3-*.png and their visible texts (w3-text.json).
var output := ""
var shots: Array = []
var texts := {}
var findings: Array = []
var _internal := RegEx.create_from_string("\\b[a-z]+_[a-z_]+\\b|\\{[^{}]*\\}|%[sd]|planet\\.|RUST_|TODO")
var sandbox: Node
var region: Node
var notebook: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: W3 " + message)
	return value


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "navigate " + scene)
	for index in range(6): await process_frame


func finish() -> void:
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if not output.is_empty():
		var file := FileAccess.open(output.path_join("w3-text.json"), FileAccess.WRITE)
		if file != null:
			file.store_string(JSON.stringify({"shots": shots, "texts": texts, "findings": findings}, "  "))
			file.close()
		check(findings.is_empty(), "no internal names or placeholders on screen: %s" % JSON.stringify(findings))
		check(shots.size() == 6, "six screenshots")
	print("W3 PASS / %d checks" % checks if failures == 0 else "FAIL: W3 %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


## Save a 1280×720 screenshot (capture runs only) and its visible texts.
func shot(name: String) -> void:
	if output.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	var file := "w3-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	var lines: Array[String] = []
	_visible(root, lines)
	texts[name] = lines
	for text in lines:
		for found in _internal.search_all(text):
			findings.append({"shot": name, "found": found.get_string(), "text": text})
	print("W3 capture: ", file)


func _visible(node: Node, lines: Array[String]) -> void:
	if node is CanvasItem and not node.is_visible_in_tree():
		return
	if node is Window and not node.visible:
		return
	if node is Label or node is Button:
		if not node.text.is_empty():
			lines.append(node.text)
	elif node is AcceptDialog:
		lines.append(node.title)
		lines.append(node.dialog_text)
	for child in node.get_children():
		_visible(child, lines)


func heading(view: Node) -> String:
	var row: Node = view.find_child("ScreenHeading", true, false)
	return "" if row == null else row.get_child(0).text + row.get_child(1).text


func title(screen_name: String, region_key: String) -> String:
	return "CHEMIFACTA" + tr("research_notebook.screen_title.separator") + tr("region_workspace.screen_title") % [screen_name, tr(region_key)]


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notebook = root.get_node("NotebookWorkspace")
	if not check(sandbox.start_new().ok, "new sandbox"): finish(); return
	if not check(sandbox.borrow_loan("long").ok, "long loan for the expansion"): finish(); return
	var home: Dictionary = sandbox.regional_state(1)
	# Survey parties and field records.
	if not check(W3.survey_parties(sandbox), "survey parties to regions 2 and 3 report"): finish(); return
	await field_records()
	# Bases: a factory site in the port, a research station in the hills.
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in region 2")
	check(sandbox.establish_base(3, "research_station").get("ok", false), "research station in region 3")
	var listed: Array = region.regions()
	check(listed.map(func(r): return int(r.region)) == [1, 2, 3], "regions with a base: 1, 2, 3")
	check(int(region.region_info(2).analysis_days) == 2 + 10 and int(region.region_info(3).analysis_days) == 2, "analysis days: 2 + 10 road days from region 2, 2 with a research station")
	var port_state: Dictionary = sandbox.regional_state(2)
	check(int(W3.market(port_state, "Na2CO3").population) == 42000, "port market on the city's population")
	check(is_equal_approx(float(W3.market(port_state, "Na2CO3").demand_kg_per_day), 42000.0 * 2.5 * 2.0 / 365.0) and is_equal_approx(float(W3.market(port_state, "NaCl").demand_kg_per_day), 42000.0 * 11.3 * 1.5 / 365.0), "port demand: population × BAL2 per capita × the port's multipliers")
	check(float(W3.merchant(port_state).export_price_per_kg) == 7.0 and float(W3.merchant(port_state).monthly_cap_kg) == 60000.0, "port merchant: 7 silver/kg, 60 t a month")
	check(float(W3.merchant(home).export_price_per_kg) == 6.0 and float(W3.merchant(home).monthly_cap_kg) == 20000.0, "region-1 merchant unchanged: 6 silver/kg, 20 t")
	var hills: Dictionary = sandbox.regional_state(3)
	check(float(W3.merchant(hills).export_price_per_kg) == 6.0 and is_equal_approx(float(W3.market(hills, "Na2CO3").demand_kg_per_day), 28000.0 * 2.5 * 0.5 / 365.0), "hills market and merchant")
	await top_bar()
	if failures > 0: finish(); return
	await port_map()
	if failures > 0: finish(); return
	await hills_rules()
	await port_factory()
	if failures > 0: finish(); return
	await port_sales()
	await port_order()
	save_and_load()
	finish()


## The expedition reports in the research notebook: 「現地の記録」 by date,
## the report sentence from codes, never evidence.
func field_records() -> void:
	var records: Array = sandbox.field_records()
	check(records.size() == 2 and int(records[0].region) == 3 and int(records[1].region) == 2 and int(records[0].day) <= int(records[1].day), "two field records in date order")
	await screen("research_notebook")
	var view: Control = current_scene
	var first := view.find_child("FieldRecord_1", true, false) as Button
	check(first != null and first.text == tr("research_notebook.field_record.entry") % [1, int(records[0].day), tr("planet.region.coal_iron_hills")], "field record entry wording")
	check(first != null and first.text.contains("▤") and not first.get_parent().get_children().any(func(c): return c is CheckBox), "field record mark and no evidence checkbox")
	var second := view.find_child("FieldRecord_2", true, false) as Button
	if not check(second != null, "second field record listed"): return
	var second_text := second.text
	second.pressed.emit()
	for index in range(2): await process_frame
	var body := view.find_child("FieldRecordText", true, false) as Label
	var planet: Dictionary = sandbox.planet_state()
	var port := W2.region(planet, 2)
	var expected: String = load("res://scripts/planet.gd").report_sentence("planet.region.coastal_port", port.report)
	check(body != null and body.text == expected and T.has_all(body.text, "planet.notice.surveyed"), "field record text is the expedition report sentence")
	check(view._datum.item_count == 0, "a field record offers no evidence datum")
	check(view.find_child("FieldRecordTitle", true, false).text == second_text, "field record title")
	await shot("field-records")


## 「表示中の地域」 in the top bar: regions with a base; choosing one reopens
## the regional screen for it.
func top_bar() -> void:
	await screen("region")
	var view: Control = current_scene
	var label := view.find_child("SandboxRegionLabel", true, false) as Label
	var choice := view.find_child("SandboxRegion", true, false) as OptionButton
	var planet_button := view.find_child("SandboxNav_planet", true, false) as Button
	check(label != null and label.text == tr("sandbox_bar.region.label") and label.tooltip_text == tr("sandbox_bar.region.tooltip"), "label and tooltip of the region choice")
	if not check(choice != null and choice.item_count == 3, "three regions to choose"): return
	check(choice.get_index() + 1 == planet_button.get_index() and label.get_index() + 1 == choice.get_index(), "region choice left of the planet button")
	check([choice.get_item_text(0), choice.get_item_text(1), choice.get_item_text(2)] == [tr("planet.region.salt_basin"), tr("planet.region.coastal_port"), tr("planet.region.coal_iron_hills")], "region names in the choice")
	if not output.is_empty():
		choice.show_popup()
		await shot("region-choice")
		choice.get_popup().hide()
	check(choice.selected == 0 and heading(view) == title(tr("region.build_ui.label"), "planet.region.salt_basin"), "region 1 shown first")
	choice.select(1)
	choice.item_selected.emit(1)
	for index in range(8): await process_frame
	view = current_scene
	check(int(region.region) == 2 and int(region.dto.region) == 2, "region 2 shown")
	check(heading(view) == title(tr("region.build_ui.label"), "planet.region.coastal_port"), "heading: region (port)")
	check((view.find_child("SandboxRegion", true, false) as OptionButton).selected == 1, "choice keeps region 2")
	check(int(region.dto.cities[0].population) == 42000, "port city in the region view")
	# The planet screen's 「この地域を見る」 also switches the shown region.
	await screen("planet")
	current_scene.select_region(3)
	current_scene.view_region(3)
	for index in range(8): await process_frame
	check(int(region.region) == 3 and heading(current_scene) == title(tr("region.build_ui.label"), "planet.region.coal_iron_hills"), "view region 3 from the planet screen")
	check(region.set_region(2).get("ok", false), "back to region 2")


## Survey the port's sources from the map: no research station, so each
## sample goes to the central laboratory (2 + 10 days).
func port_map() -> void:
	await screen("region_map")
	var view: Control = current_scene
	check(heading(view) == title(tr("sandbox_bar.navigation.text_2"), "planet.region.coastal_port"), "heading: map (port)")
	var sources: Array = W3.source_positions(region)
	print("W3 port sources: ", sources)
	if not check(sources.size() >= 2, "port sources to survey"): return
	var funds := int(sandbox.state().funds)
	var today := int(sandbox.state().day)
	var surveyed := 0
	for source: Dictionary in sources:
		view.select_position(source.at)
		(view.find_child("RequestRegionSurvey", true, false) as Button).pressed.emit()
		for index in range(2): await process_frame
		if surveyed == 0:
			check(view.status.text == tr("region.survey.remote_text") % [source.at.x / 1000.0, source.at.y / 1000.0, today + 12], "remote analysis wording and day")
			check(view.survey_button.text == tr("region.build_ui.button_8") % 12, "survey button: 12 days in the port")
		surveyed += 1
	check(int(sandbox.state().funds) == funds - 1000 * surveyed, "survey fees")
	var fees: Array = W2.region_entries(sandbox.state(), "survey").filter(func(e): return int(e.region.region) == 2 and int(e.day) == today)
	check(fees.size() == surveyed, "survey fees booked to region 2")
	check(region.dto.pending_surveys.size() == surveyed and int(region.dto.pending_surveys[0].due_day) + 1 == today + 12, "pending analyses due in 12 days")
	check(sandbox.regional_state(1).get("factories", []).is_empty() and region.session.get_view().pending_surveys.is_empty(), "region 1 has no new sample")
	if not check(W2.advance_until(sandbox, today + 11), "advance to the day before the results"): return
	check(region.dto.pending_surveys.size() == surveyed and region.dto.knowledge.is_empty(), "no result before the 12th day")
	if not check(W2.advance_until(sandbox, today + 12), "advance to the results"): return
	check(region.dto.pending_surveys.is_empty() and region.dto.knowledge.size() == surveyed, "results arrive on the 12th day")
	if not output.is_empty():
		await screen("region_map")
		current_scene.set_mode("resources")
		current_scene.select_position(sources[0].at)
		await shot("map")


## Region 3 has a research station but no factory site.
func hills_rules() -> void:
	check(region.set_region(3).get("ok", false), "show region 3")
	var at := Vector2(float(region.dto.cities[0].x_m) + 600.0, float(region.dto.cities[0].z_m) + 600.0)
	var today := int(sandbox.state().day)
	var surveyed: Dictionary = region.survey(at)
	check(surveyed.get("ok", false) and int(surveyed.get("analysis_days", 0)) == 2 and int(surveyed.due_day) + 1 == today + 2, "research station: result in 2 days")
	var refused: Dictionary = sandbox.build_factory(0, "solvay", 0.995, 0.25)
	check(not refused.get("ok", true) and str(refused.error.message) == tr("RUST_REGION_ERROR_FACTORY_SITE"), "no factory without a factory site")
	check(region.set_region(2).get("ok", false), "show region 2 again")


## Compare sites in the port and build an ammonia-process plant.
func port_factory() -> void:
	await screen("location_study")
	var view: Control = current_scene
	for index in range(30): await process_frame
	check(heading(view) == "CHEMIFACTA" + tr("research_notebook.screen_title.separator") + tr("region_workspace.screen_title") % [tr("location_study.build_ui.label"), tr("planet.region.coastal_port")], "heading: location study (port)")
	var city := Vector2(float(region.dto.cities[0].x_m), float(region.dto.cities[0].z_m))
	var id := W3.city_candidate(view.result, city)
	print("W3 port candidate: ", id)
	if not check(id >= 0, "port candidate from the comparison"): return
	view.selected_id = id
	view._render_stage()
	await shot("location")
	var quote: Dictionary = sandbox.quote_factory(id, "solvay", 0.995, 0.25)
	check(quote.get("ok", false) and int(quote.get("region", 0)) == 2, "port factory quote")
	var funds := int(sandbox.state().funds)
	var built: Dictionary = sandbox.build_factory(id, "solvay", 0.995, 0.25)
	if not check(built.get("ok", false) and int(built.get("region", 0)) == 2, "port factory built"): return
	check(int(sandbox.state().funds) == funds - int(quote.construction_cost), "construction paid")
	var construction: Array = W2.region_entries(sandbox.state(), "construction").filter(func(e): return int(e.region.region) == 2)
	check(construction.size() == 2, "construction booked to region 2 (site and factory)")
	check(sandbox.regional_state(2).factories.size() == 1 and sandbox.regional_state(1).factories.is_empty() and sandbox.regional_state(3).factories.is_empty(), "the factory is in region 2 only")
	var start := int(sandbox.state().day)
	var produced := false
	for day in range(40):
		if not sandbox.advance_days(1).get("ok", false): break
		if W3.warehouse_kg(sandbox, 2) > 0.0:
			produced = true
			break
	print("W3 port production from day ", sandbox.state().day, " (built ", start, ")")
	check(produced and W3.warehouse_kg(sandbox, 1) == 0.0, "soda ash in the region-2 warehouse only")
	check(sandbox.planet_audit().get("balanced", false), "planet balance with the port factory")


## Sell at the port: market (port price) and merchant (7 silver/kg, 60 t).
func port_sales() -> void:
	await screen("region")
	var view: Control = current_scene
	var inventory: Node = view.inventory
	inventory.refresh()
	var sell := inventory.find_child("WarehouseSell_Na2CO3", true, false) as Button
	if not check(sell != null, "sell button in the region-2 warehouse"): return
	var quote: Dictionary = sandbox.quote_sale("Na2CO3", false)
	var home_market: Dictionary = W3.market(sandbox.regional_state(1), "Na2CO3")
	var port_market: Dictionary = W3.market(sandbox.regional_state(2), "Na2CO3")
	check(float(port_market.demand_kg_per_day) > float(home_market.demand_kg_per_day) * 1.5, "the port's soda ash demand is larger than region 1's")
	sell.pressed.emit()
	for index in range(2): await process_frame
	var dialog := inventory.find_child("WarehouseSaleConfirmation", true, false) as ConfirmationDialog
	check(dialog != null and dialog.dialog_text == tr("regional_inventory.sell_market.dialog_dialog_text") % [inventory.Formula.format_formula("Na2CO3", 0), inventory.quantity(float(quote.mass_kg.value)), tr("planet.city.coastal_port"), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value) * 100), int(quote.transport_days)], "sale wording names the port city")
	if dialog == null: return
	if not output.is_empty():
		var panel_scroll: Node = inventory.get_parent()
		while panel_scroll != null and not panel_scroll is ScrollContainer:
			panel_scroll = panel_scroll.get_parent()
		if panel_scroll != null:
			panel_scroll.ensure_control_visible(inventory.find_child("WarehouseRows", true, false))
	await shot("warehouse-sale")
	var home_before: Dictionary = sandbox.regional_state(1)
	dialog.confirmed.emit()
	for index in range(2): await process_frame
	check(W3.warehouse_kg(sandbox, 2) == 0.0, "the port warehouse was sold")
	var after: Dictionary = W3.market(sandbox.regional_state(2), "Na2CO3")
	check(float(after.supplied_today_kg) > 0.0 and float(after.marginal_price_per_kg) < float(port_market.marginal_price_per_kg), "the port price fell with its own supply")
	check(JSON.stringify(W3.market(sandbox.regional_state(1), "Na2CO3")) == JSON.stringify(W3.market(home_before, "Na2CO3")), "region 1's market is unchanged")
	var sales: Array = sandbox.state().ledger.filter(func(e): return e.category == "transport" and e.get("region") is Dictionary and int(e.region.region) == 2)
	check(int(quote.transport_cost) == 0 or sales.size() >= 1, "freight to the port city booked to region 2")
	# Next lot to the merchant.
	if not check(_produce(1.0), "more port production"): return
	var merchant: Dictionary = sandbox.quote_sale("Na2CO3", true)
	check(merchant.get("ok", false) and float(merchant.base_price_per_kg) == 7.0, "merchant quote at 7 silver/kg")
	inventory.refresh()
	(inventory.find_child("WarehouseExport_Na2CO3", true, false) as Button).pressed.emit()
	for index in range(2): await process_frame
	var export_dialog := inventory.find_child("WarehouseExportConfirmation", true, false) as ConfirmationDialog
	check(export_dialog != null and export_dialog.dialog_text == tr("regional_inventory.sell_export.dialog_dialog_text") % [inventory.Formula.format_formula("Na2CO3", 0), inventory.quantity(float(merchant.mass_kg.value)), "7"], "merchant wording at 7 silver/kg")
	if export_dialog == null: return
	export_dialog.confirmed.emit()
	for index in range(2): await process_frame
	var port_merchant: Dictionary = W3.merchant(sandbox.regional_state(2))
	check(float(port_merchant.committed_this_month_kg) > 0.0 and float(W3.merchant(sandbox.regional_state(1)).committed_this_month_kg) == 0.0, "the port merchant's month only")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after the port sales")


## A port order is delivered from the region-2 warehouse; region 1's
## warehouse is refused with the design's sentence.
func port_order() -> void:
	var order := {}
	for day in range(80):
		order = W3.city_order(sandbox.state(), 2, "Na2CO3")
		if not order.is_empty(): break
		if not sandbox.advance_days(1).get("ok", false): break
	print("W3 port order: ", order.get("id", ""), " on day ", sandbox.state().day)
	if not check(not order.is_empty(), "a soda ash order from the port"): return
	var city_clients: Array = ["saved_text.order.client_salt_guild_city", "saved_text.order.client_glass_guild_city", "saved_text.order.client_soap_guild_city"].map(func(k): return tr(k).format({"city": tr("planet.city.coastal_port")}))
	check(SavedText.order(order.client) in city_clients and not str(order.client) in city_clients, "the port order's client: a region-numbered original shown with the city name")
	check(sandbox.accept_order(str(order.id)).get("ok", false), "accept the port order")
	await screen("orders")
	var view: Control = current_scene
	view.select_order(str(order.id))
	for index in range(2): await process_frame
	var destination := view.find_child("OrderDestination", true, false) as Label
	check(destination != null and destination.text == tr("orders.refresh.destination") % [tr("planet.city.coastal_port"), tr("planet.region.coastal_port")], "destination: the port city (region 2)")
	var texts := _texts(view)
	check(texts.contains(tr("saved_text.order.client_glass_guild_city").format({"city": tr("planet.city.coastal_port")})) or texts.contains(tr("saved_text.order.client_soap_guild_city").format({"city": tr("planet.city.coastal_port")})), "the port client shown with the city name")
	# Enough soda ash for the order in the port warehouse.
	if not check(_produce(float(order.minimum_mass_kg) * 1.05), "port stock for the order"): return
	# From region 1: refused, nothing changes.
	check(region.set_region(1).get("ok", false), "show region 1")
	var funds := int(sandbox.state().funds)
	var wording: String = tr("orders.submit.wrong_region") % [tr("planet.city.coastal_port"), tr("planet.region.coastal_port")]
	var refused: Dictionary = view.submit_vessel("warehouse")
	check(not refused.get("ok", true) and str(refused.error.message) == wording and view.status_label.text == wording, "a region-1 lot is refused with the design wording")
	check(int(sandbox.state().funds) == funds and W3.city_order(sandbox.state(), 2, "Na2CO3").state == "accepted", "the refusal changes nothing")
	await shot("order-destination")
	var bench: Dictionary = sandbox.submit_order(str(order.id), "test-c")
	check(not bench.get("ok", true) and str(bench.error.message) == refused.error.message, "a bench vessel (region 1) is refused too")
	# From region 2: delivered.
	check(region.set_region(2).get("ok", false), "show region 2 for the delivery")
	var stock := W3.warehouse_kg(sandbox, 2)
	view.refresh()
	var delivered: Dictionary = view.submit_vessel("warehouse")
	check(delivered.get("ok", false) and int(delivered.get("credited_funds", 0)) == int(order.reward), "delivered from the region-2 warehouse: %s" % JSON.stringify(delivered.get("failure_messages", delivered.get("error", {}))))
	check(stock > 0.0 and W3.warehouse_kg(sandbox, 2) == 0.0, "the region-2 lot was consumed")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after the delivery")


func _produce(kg: float) -> bool:
	for day in range(60):
		if W3.warehouse_kg(sandbox, 2) >= kg: return true
		if not sandbox.advance_days(1).get("ok", false): return false
	return W3.warehouse_kg(sandbox, 2) >= kg


## Save with a pending port sample; every region, sample and market returns.
func save_and_load() -> void:
	check(region.set_region(2).get("ok", false), "region 2 shown when saving")
	var at := Vector2(float(region.dto.cities[0].x_m) + 900.0, float(region.dto.cities[0].z_m))
	check(region.survey(at).get("ok", false), "a pending port sample when saving")
	var planet := W2.comparable(sandbox.planet_state())
	var port := JSON.stringify(sandbox.regional_state(2))
	var view := JSON.stringify(region.dto)
	var funds := int(sandbox.state().funds)
	var world: String = region.session.save_json()
	if not check(notebook.save_workspace(SAVE).ok, "save"): return
	var archive := Archive.decode(FileAccess.get_file_as_string(SAVE))
	var economy: String = archive.get("payload", {}).get("economy_json", "")
	check(economy.contains("planet_json") and economy.contains("region_samples"), "planet document with the port's samples")
	check(sandbox.advance_days(1).ok, "advance after save")
	var next_planet := W2.comparable(sandbox.planet_state())
	var next_port := JSON.stringify(sandbox.regional_state(2))
	region.reset_region()
	if not check(notebook.load_workspace(SAVE).ok, "load"): return
	check(int(region.region) == 2, "the shown region returns")
	check(W2.comparable(sandbox.planet_state()) == planet and JSON.stringify(sandbox.regional_state(2)) == port and int(sandbox.state().funds) == funds and region.session.save_json() == world, "all regions, markets and the economy return")
	check(JSON.stringify(region.dto) == view and region.dto.pending_surveys.size() == 1, "the port's map and pending sample return")
	check(sandbox.advance_days(1).ok, "advance after load")
	check(W2.comparable(sandbox.planet_state()) == next_planet and JSON.stringify(sandbox.regional_state(2)) == next_port, "the same next day after load")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after load")


func _texts(node: Node) -> String:
	var lines: Array = []
	_collect(node, lines)
	return "\n".join(lines)


func _collect(node: Node, lines: Array) -> void:
	if node is Label or node is Button:
		lines.append(node.text)
	for child in node.get_children():
		_collect(child, lines)
