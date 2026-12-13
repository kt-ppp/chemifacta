extends SceneTree
## W3: every region with a base plays in the same screens. Open regions 2
## (factory site) and 3 (research station), read the expedition reports as
## field records in the research notebook, show region 2 from the top bar,
## survey its sources from the map (the sample travels to the central
## laboratory), compare sites and build a factory, produce, sell at the
## port's market and to its merchant (other prices and limits than region
## 1), deliver a port order from the region-2 warehouse (refused from region
## 1), and save and load all regions. W3.1: the region screen's subtitle and
## 3D legend per region (salt-lake band, sea beach), grouped numbers, city
## clients of region 1, the order's request wording and warehouse source,
## the screen headings, region-2 factory recovery readouts, and regions 4–6
## (base → region screen → subtitle and legend → survey).
const T = preload("res://tests/text_check.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Archive = preload("res://scripts/workspace_archive.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
## MET1c-2: where the hills' (region 3) pyrite deposit lies (test only).
const HILLS_PYRITE := Vector2(7000, 25000)
## MET1d-1 (test only): the hills' coal deposit, its richest forest cell and
## the city (no forest) of the sandbox planet (seed 8141).
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_FOREST := Vector2(30750, 29000)
const HILLS_CITY := Vector2(20000, 30000)
## MET1d-1.1 (test only): the kiln and the ovens apart from the camp, so their
## marks show side by side on the map.
const HILLS_KILN := Vector2(30750, 26500)
const HILLS_OVENS := Vector2(15000, 30000)
## MET1d-2 (test only): the hills' hematite and limestone deposits and the
## blast furnace's point.
const HILLS_HEMATITE := Vector2(21250, 7500)
const HILLS_LIMESTONE := Vector2(28250, 25500)
const HILLS_FURNACE := Vector2(17500, 30000)
## CER1d (test only): the lime kiln by the hills' limestone and a glassworks
## at the city's edge (the hills have no river sand).
const HILLS_LIME_KILN := Vector2(27500, 25500)
const HILLS_GLASSWORKS := Vector2(20000, 27500)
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
		check(shots.size() == 6 + 8 + 3 + 1, "six W3, eight W3.1, three SX1 merchant and one ECON1b screenshots")
	print("W3 PASS / %d checks" % checks if failures == 0 else "FAIL: W3 %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


## Save a 1280×720 screenshot (capture runs only) and its visible texts.
## `prefix` "w3_1" names the W3.1 review shots.
func shot(name: String, prefix: String = "w3") -> void:
	if output.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	var file := "%s-%s.png" % [prefix, name]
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
	# Survey parties (dispatch R4-R6 on day 1 as well to avoid a late 60-day idle wait) and field records.
	if not check(W3.survey_parties(sandbox, [4, 5, 6]), "survey parties to regions 2-6 dispatched and 2-3 report"): finish(); return
	await field_records()
	# Bases: a factory site in the port, a research station in the hills.
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in region 2")
	check(sandbox.establish_base(3, "research_station").get("ok", false), "research station in region 3")
	var listed: Array = region.regions()
	check(listed.map(func(r): return int(r.region)) == [1, 2, 3], "regions with a base: 1, 2, 3")
	check(int(region.region_info(2).analysis_days) == 2 + 15 and int(region.region_info(3).analysis_days) == 2, "analysis days: 2 + 15 road days from region 2, 2 with a research station")
	var port_state: Dictionary = sandbox.regional_state(2)
	check(int(W3.market(port_state, "Na2CO3").population) == 42000, "port market on the city's population")
	check(is_equal_approx(float(W3.market(port_state, "Na2CO3").demand_kg_per_day), 42000.0 * 0.41 * 2.0 / 365.0) and is_equal_approx(float(W3.market(port_state, "NaCl").demand_kg_per_day), 42000.0 * 11.3 * 1.5 / 365.0), "port demand: population × BAL7b per capita × the port's multipliers")
	check(is_equal_approx(float(W3.merchant(port_state).export_price_per_kg), 68.54) and float(W3.merchant(port_state).monthly_cap_kg) == 60000.0, "port merchant: 68.54 silver/kg (BAL7b: 70.74 - 1.2 - 1), 60 t a month")
	check(is_equal_approx(float(W3.merchant(home).export_price_per_kg), 70.74 - 10.026 - 1.0) and float(W3.merchant(home).monthly_cap_kg) == 20000.0, "region-1 merchant: 70.74 - 10.026 - 1 = 59.714 silver/kg (BAL7b), 20 t")
	var hills: Dictionary = sandbox.regional_state(3)
	check(is_equal_approx(float(W3.merchant(hills).export_price_per_kg), 70.74 - 15.014 - 1.0) and is_equal_approx(float(W3.market(hills, "Na2CO3").demand_kg_per_day), 28000.0 * 0.41 * 0.5 / 365.0), "hills market and merchant")
	await top_bar()
	if failures > 0: finish(); return
	await port_map()
	if failures > 0: finish(); return
	await hills_rules()
	await port_factory()
	if failures > 0: finish(); return
	await port_sales()
	await port_order()
	await ledger_heading()
	save_and_load()
	await far_regions()
	await hills_cinder()
	await iron_unestimated()
	await hills_works()
	await hills_furnace()
	await hills_location()
	await hills_kilns()
	await fat1d_soapworks()
	if failures == 0: await fat1e_glycerin()
	if failures == 0: await fat1f_coconut_salting()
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
	var r1_salt_btn := view.find_child("FocusSaltFacility", true, false) as Button
	check(r1_salt_btn != null and r1_salt_btn.visible and not r1_salt_btn.disabled, "region 1: salt-lake facility button shown")
	# W3.1: region 1 is a salt lake (white band, no beach); its city label groups digits.
	await region_view_checks(view, 1, "salt_basin", true, false)
	var city_label := tr("region_world.build_markers.label") % [tr("planet.city.salt_basin"), Bar.grouped(str(int(region.dto.cities[0].population)))]
	check(int(region.dto.cities[0].population) >= 1000 and city_label.contains(",") and _labels3d(view.world).has(city_label), "3D city label with grouped population: " + city_label)
	if not output.is_empty():
		view.overview()
		await shot("salt-basin", "w3_1")
	choice.select(1)
	choice.item_selected.emit(1)
	for index in range(8): await process_frame
	view = current_scene
	# W3.1: the port's water body is the sea: sand beach and blue sea in the legend.
	await region_view_checks(view, 2, "coastal_port", false, true)
	if not output.is_empty():
		view.overview()
		await shot("port-region", "w3_1")
	check(int(region.region) == 2 and int(region.dto.region) == 2, "region 2 shown")
	var r2_salt_btn := view.find_child("FocusSaltFacility", true, false) as Button
	check(r2_salt_btn != null and not r2_salt_btn.visible and not r2_salt_btn.disabled, "region 2: salt-lake facility button not shown")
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
## sample goes to the central laboratory (2 + 15 days).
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
			check(view.status.text == tr("region.survey.remote_text") % [source.at.x / 1000.0, source.at.y / 1000.0, today + 17], "remote analysis wording and day")
			check(view.survey_button.text == tr("region.build_ui.button_8") % 17, "survey button: 17 days in the port")
		surveyed += 1
	check(int(sandbox.state().funds) == funds - 1000 * surveyed, "survey fees")
	var fees: Array = W2.region_entries(sandbox.state(), "survey").filter(func(e): return int(e.region.region) == 2 and int(e.day) == today)
	check(fees.size() == surveyed, "survey fees booked to region 2")
	check(region.dto.pending_surveys.size() == surveyed and int(region.dto.pending_surveys[0].due_day) + 1 == today + 17, "pending analyses due in 17 days")
	check(sandbox.regional_state(1).get("factories", []).is_empty() and region.session.get_view().pending_surveys.is_empty(), "region 1 has no new sample")
	if not check(W2.advance_until(sandbox, today + 16), "advance to the day before the results"): return
	check(region.dto.pending_surveys.size() == surveyed and region.dto.knowledge.is_empty(), "no result before the 17th day")
	if not check(W2.advance_until(sandbox, today + 17), "advance to the results"): return
	check(region.dto.pending_surveys.is_empty() and region.dto.knowledge.size() == surveyed, "results arrive on the 17th day")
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
	# W3.1: built with complete ammonia-recovery operating conditions (the
	# screen's conditions path), so the factory reports actual recovery.
	var conditions: Dictionary = JSON.parse_string(notebook.ensure_recovery().improved_conditions())
	# PROC5's six-hour settler makes a quarter plant too small to meet
	# the port's population-based order before its unchanged deadline.
	# This delivery/UI fixture uses one full pilot train; real costs, finite
	# supply, product quantity/quality and financing remain in force.
	var factor := 1.0
	var quote: Dictionary = sandbox.quote_factory_conditions(id, "solvay", conditions, factor)
	check(quote.get("ok", false) and int(quote.get("region", 0)) == 2, "port factory quote: %s" % JSON.stringify(quote.get("error", {})))
	# The recovery plant costs more than the W3 plant did: a second loan.
	check(sandbox.borrow_loan("medium").get("ok", false), "medium loan for the recovery plant")
	var funds := int(sandbox.state().funds)
	var built: Dictionary = sandbox.build_factory_conditions(id, "solvay", conditions, factor)
	if not check(built.get("ok", false) and int(built.get("region", 0)) == 2, "port factory built: %s" % JSON.stringify(built.get("error", {}))): return
	var paid := funds - int(sandbox.state().funds)
	var quoted := int(quote.construction_cost)
	# LOC2: estimate uses 100 mg/L quantized water assay and omits KCl; actual build uses true stock.
	check(abs(paid - quoted) <= maxi(20, int(ceil(float(quoted) * 0.001))), "construction paid within water-assay tolerance (paid=%d quoted=%d)" % [paid, quoted])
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
	# W3.1: the port factory's own recovery readouts (region 2 only).
	var port_state: Dictionary = sandbox.regional_state(2)
	var history: Array = port_state.get("recovery_history", [])
	var factory: Dictionary = port_state.factories[0]
	check(not history.is_empty() and history.all(func(h): return int(h.region) == 2 and int(h.factory_id) == int(factory.id)), "port recovery readouts recorded for the region-2 factory")
	check(factory.get("ammonia_recovery_conditions") is Dictionary and factory.get("actual_recovery") is Dictionary, "port factory: recovery conditions and its actual readout")
	if not history.is_empty():
		var last: Dictionary = history[-1]
		check(str(last.display) == tr("RUST_ECONOMY_RECOVERY_HISTORY").replace("{:.2}", "%.2f" % (float(last.recovery_fraction) * 100.0)).replace("{}", str(int(last.start_day))), "readout wording of the recovery history")
	check(sandbox.regional_state(1).get("recovery_history", []).is_empty(), "region 1 shows no port readout")
	var imported: Dictionary = sandbox.session.call("record_factory_recovery", notebook.notebook)
	check(imported.get("ok", false) and int(imported.imported_count) == 0 and imported.recovery_history.any(func(h): return int(h.region) == 2), "port readouts already imported into the research notebook")


## Sell at the port: market (port price) and merchant (68.54 silver/kg, 60 t).
func port_sales() -> void:
	await screen("region")
	var view: Control = current_scene
	var inventory: Node = view.inventory
	inventory.refresh()
	# W3.1: the port factory's recovery panel and actual recovery in the region screen.
	var factory_id := int(sandbox.regional_state(2).factories[0].id)
	var readouts: Array = sandbox.regional_state(2).get("recovery_history", [])
	var actual := inventory.find_child("FactoryRecoveryActual_%d" % factory_id, true, false) as Label
	check(actual != null and not readouts.is_empty() and actual.text == str(readouts[0].display), "region-2 factory shows its actual recovery")
	check(_texts(inventory).contains(tr("regional_inventory.refresh.label_5")), "region-2 factory shows its ammonia recovery conditions")
	if not output.is_empty() and actual != null:
		var recovery_scroll: Node = inventory.get_parent()
		while recovery_scroll != null and not recovery_scroll is ScrollContainer:
			recovery_scroll = recovery_scroll.get_parent()
		if recovery_scroll != null:
			for index in range(2): await process_frame
			recovery_scroll.ensure_control_visible(actual)
		await shot("port-recovery", "w3_1")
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
	# ECON1 screens 2–3: the port's incumbent producers under the soda-ash row.
	var incumbents := inventory.find_child("SodaIncumbents", true, false) as Label
	check(inventory.find_child("SodaIncumbentsTitle", true, false) != null and incumbents != null and incumbents.text == tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(port_market.incumbent_supply_previous_day_kg)), roundi(float(port_market.incumbent_utilization_previous_day) * 100.0)], "the port's incumbent producers")
	for note: String in ["note_day", "note_incumbents"]:
		var label := inventory.find_child("SodaMarketNote_" + note, true, false) as Label
		check(label != null and label.theme_type_variation == "MutedLabel" and label.text == tr("regional_inventory.soda_market." + note), "soda market note " + note)
	var home_before: Dictionary = sandbox.regional_state(1)
	dialog.confirmed.emit()
	for index in range(2): await process_frame
	check(W3.warehouse_kg(sandbox, 2) == 0.0, "the port warehouse was sold")
	var after: Dictionary = W3.market(sandbox.regional_state(2), "Na2CO3")
	check(float(after.supplied_today_kg) > 0.0 and float(after.marginal_price_per_kg) < float(port_market.marginal_price_per_kg), "the port price fell with its own supply")
	check(JSON.stringify(W3.market(sandbox.regional_state(1), "Na2CO3")) == JSON.stringify(W3.market(home_before, "Na2CO3")), "region 1's market is unchanged")
	var sales: Array = sandbox.state().ledger.filter(func(e): return e.category == "transport" and e.get("region") is Dictionary and int(e.region.region) == 2)
	check(int(quote.transport_cost) == 0 or sales.size() >= 1, "freight to the port city booked to region 2")
	# Next lot to the merchant (BAL6: with the sale checks moved from SX1).
	if not check(_produce(1.0), "more port production"): return
	if not await port_merchant_sale(inventory): return
	var port_merchant: Dictionary = W3.merchant(sandbox.regional_state(2))
	check(float(port_merchant.committed_this_month_kg) > 0.0 and float(W3.merchant(sandbox.regional_state(1)).committed_this_month_kg) == 0.0, "the port merchant's month only")
	check(sandbox.planet_audit().get("balanced", false), "planet balance after the port sales")


## A port order is delivered from the region-2 warehouse even with region 1
## shown (P4a); while that warehouse is short, the design's sentence refuses it.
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
	if W3.warehouse_kg(sandbox, 2) > 0.0:
		check(sandbox.sell("Na2CO3", false, 2).get("ok", false), "clear existing port stock before empty-warehouse check")
	await screen("orders")
	var view: Control = current_scene
	check(heading(view) == "CHEMIFACTA" + tr("research_notebook.screen_title.separator") + tr("orders.ready.label"), "W3.1 orders heading")
	view.select_order(str(order.id))
	for index in range(2): await process_frame
	# W3.1: the request wording with a grouped quantity and a whole percentage.
	var request := tr("saved_text.order.soda_request").format({"client": SavedText.order(order.client), "quantity": Bar.grouped("%.0f" % float(order.minimum_mass_kg)) + " kg", "deadline": str(int(order.deadline_days)), "quality": str(roundi(float(order.minimum_purity) * 100.0)) + "%"})
	check(SavedText.order(order.request) == request and _texts(view).contains(request), "request wording: " + SavedText.order(order.request))
	# Region 1's orders name the city (セラン), on cards and in the detail.
	var home_orders: Array = sandbox.state().orders.filter(func(o): return int(o.get("region", 1)) == 1)
	var home_clients: Array = ["saved_text.order.client_salt_guild_city", "saved_text.order.client_glass_guild_city", "saved_text.order.client_soap_guild_city"].map(func(k): return tr(k).format({"city": tr("planet.city.salt_basin")}))
	check(not home_orders.is_empty() and home_orders.all(func(o): return SavedText.order(o.client) in home_clients), "region-1 clients shown with the city name")
	check(home_clients.any(func(c): return _texts(view.find_child("OrderListScroll", true, false)).contains(c)), "a region-1 client on the order cards")
	var destination := view.find_child("OrderDestination", true, false) as Label
	check(destination != null and destination.text == tr("orders.refresh.destination") % [tr("planet.city.coastal_port"), tr("planet.region.coastal_port")], "destination: the port city (region 2)")
	var texts := _texts(view)
	check(texts.contains(tr("saved_text.order.client_glass_guild_city").format({"city": tr("planet.city.coastal_port")})) or texts.contains(tr("saved_text.order.client_soap_guild_city").format({"city": tr("planet.city.coastal_port")})), "the port client shown with the city name")
	# P4a: the order is delivered from the port's warehouse whatever region is
	# shown. Region 1 stays shown for the whole delivery.
	check(region.set_region(1).get("ok", false), "show region 1")
	var wording: String = tr("orders.submit.wrong_region") % [tr("planet.city.coastal_port"), tr("planet.region.coastal_port")]
	var labelled := tr("sandbox_workspace.delivery_sources.label") % tr("planet.region.coastal_port")
	if W3.warehouse_kg(sandbox, 2) < float(order.minimum_mass_kg):
		# Not enough in the port warehouse yet: the design's sentence, refused, nothing changes.
		var funds := int(sandbox.state().funds)
		view.refresh()
		var note := view.find_child("OrderWarehouseNote", true, false) as Label
		check(note != null and note.text == wording, "the port warehouse holds no lot for the order: " + wording)
		var refused: Dictionary = view.submit_vessel("warehouse")
		check(not refused.get("ok", true) and str(refused.error.message) == wording and view.status_label.text == wording, "a short port warehouse is refused with the design wording")
		check(int(sandbox.state().funds) == funds and W3.city_order(sandbox.state(), 2, "Na2CO3").state == "accepted", "the refusal changes nothing")
		await shot("order-destination")
	else:
		check(false, "the port warehouse is short of the order before production (test premise)")
	# A bench vessel (region 1's laboratory) is not offered and is refused; while
	# the port warehouse holds no lot there is nothing to choose, while a
	# region-1 order still lists the bench vessels (transferred from P4a).
	var bench: Dictionary = sandbox.submit_order(str(order.id), "test-c")
	check(not bench.get("ok", true) and str(bench.error.message) == wording, "a bench vessel (region 1) is refused too")
	check(sandbox.delivery_sources(str(order.id)).is_empty(), "no bench vessels and no empty warehouse for a port order")
	var empty_source := view.find_child("SubmissionVessel", true, false) as OptionButton
	check(empty_source != null and empty_source.item_count == 0, "nothing to choose when port warehouse is empty")
	var first_home := {}
	for item: Dictionary in sandbox.state().get("orders", []):
		if int(item.get("region", 1)) == 1:
			first_home = item
			break
	if check(not first_home.is_empty(), "a region-1 order"):
		check(sandbox.delivery_sources(str(first_home.id)).any(func(item): return item.id != "warehouse"), "region-1 orders list the bench vessels")
	# Enough soda ash for the order in the port warehouse.
	if not check(_produce(float(order.minimum_mass_kg) * 1.05), "port stock for the order"): return
	check(int(region.region) == 1, "region 1 still shown for the delivery")
	var stock := W3.warehouse_kg(sandbox, 2)
	view.refresh()
	check(view.find_child("OrderWarehouseNote", true, false) == null, "no warehouse note once the port holds the lot")
	# W3.1: the warehouse source names its region (「倉庫（オルデ湾）」).
	var source := view.find_child("SubmissionVessel", true, false) as OptionButton
	check(source != null and range(source.item_count).any(func(i): return source.get_item_text(i) == labelled), "delivery source: " + labelled)
	if source != null:
		for index in range(source.item_count):
			if source.get_item_text(index) == labelled: source.select(index)
	await shot("order", "w3_1")
	var delivered: Dictionary = view.submit_vessel("warehouse")
	check(delivered.get("ok", false) and int(delivered.get("credited_funds", 0)) == int(order.reward), "delivered from the region-2 warehouse with region 1 shown: %s" % JSON.stringify(delivered.get("failure_messages", delivered.get("error", {}))))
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
	var view_parts := {}
	for key in region.dto: view_parts[key] = JSON.stringify(region.dto[key])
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
	if not check(JSON.stringify(region.dto) == view and region.dto.pending_surveys.size() == 1, "the port's map and pending sample return"):
		for key in region.dto:
			if JSON.stringify(region.dto[key]) != str(view_parts.get(key, "")):
				printerr("W3 dto differs: ", key)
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


## W3.1: the region screen of region `number`: subtitle 「40 × 40 km ／ {地形}」
## and a legend of only what the region has (salt-lake band, sea beach).
func region_view_checks(view: Control, number: int, kind: String, salt_lake: bool, sea: bool) -> void:
	for index in range(2): await process_frame
	var subtitle := view.find_child("RegionSubtitle", true, false) as Label
	var km := str(int(float(region.dto.extent_m) / 1000.0))
	check(subtitle != null and subtitle.visible and subtitle.text == tr("region.build_ui.subtitle") % [km, km, tr("region.subtitle." + kind)], "region %d subtitle" % number)
	var water: Dictionary = region.dto.get("water_body", {})
	check(bool(water.get("salt_lake", false)) == salt_lake and bool(water.get("sea", false)) == sea, "region %d water body: salt lake %s, sea %s" % [number, salt_lake, sea])
	var legend: String = view.legend.text
	check(legend.begins_with(tr("region.legend.extent") % km) and legend.contains(tr("region.legend.city")) and legend.contains(tr("region.legend.controls")), "region %d legend frame" % number)
	check(legend.contains(tr("region.legend.salt_shore")) == salt_lake, "region %d legend: salt-lake band only with a salt lake" % number)
	check(legend.contains(tr("region.legend.sand_shore")) == sea and legend.contains(tr("region.legend.sea")) == sea, "region %d legend: beach and sea only with the sea" % number)
	check(legend.contains(tr("region.legend.facility")) == (number == 1), "region %d legend: the clickable facility only in region 1" % number)
	var shore := 2 if sea else (1 if salt_lake else 0)
	check(int(view.world.material.get_shader_parameter("shore")) == shore, "region %d 3D shore band %d" % [number, shore])


func _labels3d(node: Node) -> Array:
	var found: Array = []
	if node is Label3D:
		found.append(node.text)
	for child in node.get_children():
		found.append_array(_labels3d(child))
	return found


## W3.1: the ledger heading has the same form as the other screens.
func ledger_heading() -> void:
	await screen("ledger")
	check(heading(current_scene) == "CHEMIFACTA" + tr("research_notebook.screen_title.separator") + tr("ledger.ready.label"), "W3.1 ledger heading")
	await shot("ledger", "w3_1")
	# Leave the ledger: it rebuilds every row on each day the test advances.
	# (Back to the orders screen, where W3 saved and loaded.)
	await screen("orders")


## W3.1 (W1.2): regions 4–6 take a base; each opens in the region screen
## with its subtitle and legend and can be surveyed. A pilot base surveys but
## cannot run a factory (W3.1: the planet asks for a factory site too).
func far_regions() -> void:
	if not check(W3.finish_expeditions(sandbox, [4, 5, 6]), "reports from regions 4–6"): return
	var plans := {4: ["research_station", "volcanic_field", false], 5: ["pilot_base", "alluvial_plain", false], 6: ["factory_site", "arid_plateau", true]}
	for number: int in plans:
		var plan: Array = plans[number]
		check(sandbox.establish_base(number, plan[0]).get("ok", false), "%s in region %d" % [plan[0], number])
	check(region.regions().map(func(r): return int(r.region)) == [1, 2, 3, 4, 5, 6], "every region has a base")
	for number: int in plans:
		var plan: Array = plans[number]
		check(region.set_region(number).get("ok", false), "show region %d" % number)
		await screen("region")
		var view: Control = current_scene
		check(heading(view) == title(tr("region.build_ui.label"), "planet.region." + plan[1]), "region %d heading" % number)
		await region_view_checks(view, number, plan[1], plan[2], false)
		if not output.is_empty():
			view.overview()
			await shot("region-%d" % number, "w3_1")
		var at := Vector2(float(region.dto.cities[0].x_m) + 700.0, float(region.dto.cities[0].z_m) + 700.0)
		var today := int(sandbox.state().day)
		var days := int(region.region_info(number).analysis_days)
		# Without a research station: 2 days + the fewest route days to region 1 (17, 19, 29; BAL4 road 32 km/day).
		check(days == (2 if plan[0] == "research_station" else 2 + int({4: 17, 5: 19, 6: 29}[number])), "region %d analysis days %d" % [number, days])
		var surveyed: Dictionary = region.survey(at)
		check(surveyed.get("ok", false) and int(surveyed.due_day) + 1 == today + days and region.dto.pending_surveys.size() == 1, "region %d survey requested (result on day %d)" % [number, today + days])
		if plan[0] == "pilot_base":
			var refused: Dictionary = sandbox.build_factory(0, "solvay", 0.995, 0.25)
			check(not refused.get("ok", true) and str(refused.error.message) == tr("RUST_REGION_ERROR_FACTORY_SITE"), "a pilot base runs no factory")
	# The research station's analysis in region 4 arrives in 2 days.
	check(region.set_region(4).get("ok", false), "show region 4 for its result")
	var due := int(region.dto.pending_surveys[0].due_day) + 1 if not region.dto.pending_surveys.is_empty() else -1
	if check(due > 0 and W2.advance_until(sandbox, due), "advance to the region-4 result"):
		check(region.dto.pending_surveys.is_empty() and region.dto.knowledge.size() == 1, "region 4 result arrives")
	check(sandbox.planet_audit().get("balanced", false), "planet balance with six regions")


## BAL7b: port merchant sale checks (quote, read-only confirmation,
## dispatch, in-transit save and restore, settlement, wording and ledger).
func port_merchant_sale(inventory: Node) -> bool:
	var merchant: Dictionary = sandbox.quote_sale("Na2CO3", true)
	# ECON1b: the lot's mean remote price at the shared remote market, below
	# the first kilogram's 68.54 (70.74 - 1.2 - 1).
	check(is_equal_approx(float(W3.merchant(sandbox.regional_state(2)).export_price_per_kg), 68.54), "port merchant's first kilogram at 68.54 silver/kg")
	check(merchant.get("ok", false) and float(merchant.base_price_per_kg) > 0.0 and float(merchant.base_price_per_kg) < 68.54, "merchant quote: the lot's mean remote price, below 68.54 silver/kg")
	inventory.refresh()
	var button := inventory.find_child("WarehouseExport_Na2CO3", true, false) as Button
	if not check(button != null and not button.disabled and button.text == tr("regional_inventory.refresh.button_2"), "port export merchant action"): return false
	var money := int(sandbox.state().funds)
	var mass := W3.warehouse_kg(sandbox, 2)
	button.pressed.emit()
	for index in range(2): await process_frame
	var export_dialog := inventory.find_child("WarehouseExportConfirmation", true, false) as ConfirmationDialog
	if not check(export_dialog != null, "export confirmation"): return false
	var export_text := export_dialog.find_child("ExportText", true, false) as Label
	check(export_text != null and export_text.text == tr("regional_inventory.sell_export.dialog_dialog_text") % [inventory.Formula.format_formula("Na2CO3", 0), inventory.quantity(float(merchant.mass_kg.value)), inventory.export_price_text(float(merchant.base_price_per_kg))], "merchant wording at the lot's price")
	var port_quote: Dictionary = sandbox.quote_sale("Na2CO3", false)
	var comparison := export_dialog.find_child("ExportMarketComparison", true, false) as Label
	check(port_quote.get("ok", false) and comparison != null and comparison.text == tr("regional_inventory.sell_export.market_comparison") % [Bar.grouped(str(int(port_quote.amount))), inventory.export_price_text(float(port_quote.base_price_per_kg) * float(port_quote.demand_price_coefficient))], "the same lot at the port's market, total and per kg")
	check(float(merchant.base_price_per_kg) < 70.74 and int(sandbox.state().funds) == money and W3.warehouse_kg(sandbox, 2) == mass, "lower export price and read-only confirmation")
	await shot("export-confirmation", "sx1")
	export_dialog.confirmed.emit()
	for index in range(2): await process_frame
	check(W3.warehouse_kg(sandbox, 2) < 0.000001, "sold inventory transferred once")
	# ECON1 screens 2: the remote market took today's lot (also with an empty warehouse).
	inventory.refresh()
	var remote_row := inventory.find_child("SodaRemoteMarket", true, false) as Label
	var remote_kg := float(W3.merchant(sandbox.regional_state(2)).get("remote_supplied_today_kg", 0.0))
	check(remote_kg > 0.0 and remote_row != null and remote_row.text == tr("regional_inventory.soda_market.remote") % Bar.mass_number(remote_kg), "the remote market's trade today")
	check(inventory.find_child("SodaMarketNote_note_remote", true, false) != null, "remote market note")
	if not output.is_empty() and remote_row != null:
		var market_scroll: Node = inventory.get_parent()
		while market_scroll != null and not market_scroll is ScrollContainer:
			market_scroll = market_scroll.get_parent()
		if market_scroll != null:
			for index in range(2): await process_frame
			market_scroll.ensure_control_visible(inventory.find_child("SodaMarketNote_note_remote", true, false))
		await shot("soda-market", "econ1b")
	check(int(sandbox.state().funds) == money - int(merchant.transport_cost), "transport paid at dispatch, no early income")
	check(_merchant_receipt(2) == null, "receipt waits for city arrival")
	var reserved := W3.merchant(sandbox.regional_state(2))
	check(float(reserved.committed_this_month_kg) > 0 and float(reserved.remaining_kg) < float(reserved.monthly_cap_kg), "merchant capacity reserved while in transit")
	# A planet game saves its economy with the region-1 world (as the save does).
	var saved_world: String = region.session.save_json()
	var saved_economy: String = sandbox.session.export_workspace_json(region.session).json
	var restored_world := WorldSession.new()
	var restored: RefCounted = ClassDB.instantiate("EconomySession")
	check(restored_world.load_json(saved_world).ok and restored.restore_json(saved_economy).ok and restored.call("bind_regional_world", restored_world).get("ok", false), "export cargo and month usage restore")
	var income := int(sandbox.state().month_income)
	for day in range(int(merchant.transport_days)):
		if not check(sandbox.advance_days(1).ok, "advance sale freight"): return false
		check(restored.call("advance_regional_day", restored_world, null, 0).get("ok", false), "restored freight replay")
	var receipt: Variant = _merchant_receipt(2)
	if not check(receipt is Dictionary and int(receipt.amount) == int(merchant.amount), "export settles at quoted amount"): return false
	check(int(sandbox.state().month_income) == income + int(merchant.amount), "one export income")
	check(sandbox.session.export_workspace_json(region.session).json == restored.export_workspace_json(restored_world).json and region.session.save_json() == restored_world.save_json(), "full in-transit replay deterministic")
	inventory.refresh()
	check(inventory.status.text == tr("regional_inventory.refresh.status_text_2") % [inventory.Formula.format_formula(str(receipt.component), 0), inventory.quantity(float(receipt.mass_kg)), Bar.grouped(str(int(receipt.amount)))], "approved result wording")
	await shot("export-result", "sx1")
	await screen("ledger")
	var found := false
	for entry: Dictionary in sandbox.state().ledger:
		if str(entry.category) == "export": found = int(entry.amount) == int(merchant.amount)
	check(found and current_scene.CATEGORIES.get("export") == tr("ledger.categories.export"), "ledger export category")
	var export_label: Label
	for label: Node in current_scene.find_children("*", "Label", true, false):
		if label.text == tr("ledger.categories.export"): export_label = label; break
	check(export_label != null, "export appears in the account book")
	await shot("export-ledger", "sx1")
	# Leave the ledger: it rebuilds every row on each day the test advances.
	await screen("region")
	return true


## The newest arrived merchant sale of region `number` (none while in transit).
func _merchant_receipt(number: int) -> Variant:
	for sale: Dictionary in sandbox.state().get("latest_sales", []):
		if int(sale.get("region", 1)) == number and bool(sale.get("exported", false)):
			return sale
	return null


## MET1c-2: a pyrite-fired lead-chamber works in the hills (region 3, where
## the pyrite is): its detail has 「焼鉱を倉庫に残す」 with its note, and the
## works keeps its cinder once it is ticked.
func hills_cinder() -> void:
	check(region.set_region(3).get("ok", false), "MET1c-2 show region 3")
	sandbox.borrow_loan("medium")
	var based: Dictionary = sandbox.establish_base(3, "factory_site")
	check(based.get("ok", false), "MET1c-2 a factory site in the hills " + JSON.stringify(based.get("error", {})))
	# Test coordinates: the hills' pyrite deposit of the sandbox planet
	# (seed 8141). The surveyed comparison of W3.source_positions has no
	# lead-chamber cargo, so it lists no pyrite.
	var surveyed: Dictionary = region.survey(HILLS_PYRITE)
	check(surveyed.get("ok", false), "MET1c-2 the pyrite is surveyed")
	check(sandbox.advance_days(3).get("ok", false), "MET1c-2 the report arrives")
	var conditions: Dictionary = notebook.ensure_sulfuric().get_state().pilot_conditions.duplicate(true)
	conditions["source"] = "Pyrite"
	conditions["absorber"] = null
	var compared: Dictionary = sandbox.compare_lead_chamber_sites(conditions, 0.25)
	var candidates: Array = compared.get("sites", [])
	if not check(compared.get("ok", false) and not candidates.is_empty(), "MET1c-2 lead-chamber sites in the hills " + JSON.stringify(compared.get("error", {}))): return
	var built: Dictionary = sandbox.build_lead_chamber(int(candidates[0].candidate_id), conditions, 0.25)
	if not check(built.get("ok", false), "MET1c-2 a pyrite-fired works in the hills " + JSON.stringify(built.get("error", {}))): return
	var works: Dictionary = {}
	for factory: Dictionary in sandbox.regional_state(3).get("factories", []):
		if factory.get("method_code") == "lead_chamber": works = factory
	if not check(not works.is_empty() and bool(works.get("pyrite_fired", false)) and not bool(works.get("keep_cinder", true)), "MET1c-2 the works burns pyrite and does not keep its cinder yet"): return
	await screen("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	inventory.select_factory(int(works.id))
	for index in range(6): await process_frame
	var keep := inventory.find_child("FactoryKeepCinder_%d" % int(works.id), true, false) as CheckBox
	var note := inventory.find_child("FactoryKeepCinderNote_%d" % int(works.id), true, false) as Label
	if not check(keep != null and note != null and keep.visible, "MET1c-2 the keep-cinder check of a pyrite works"): return
	check(keep.text == tr("factory_operation.keep_cinder") and note.text == tr("factory_operation.keep_cinder_note") and note.theme_type_variation == "MutedLabel", "MET1c-2 its wording")
	keep.button_pressed = true
	for index in range(3): await process_frame
	var kept := false
	for factory: Dictionary in sandbox.regional_state(3).get("factories", []):
		if int(factory.id) == int(works.id): kept = bool(factory.get("keep_cinder", false))
	check(kept, "MET1c-2 the works keeps its cinder")
	inventory.select_factory(int(works.id))
	for index in range(6): await process_frame
	keep = inventory.find_child("FactoryKeepCinder_%d" % int(works.id), true, false) as CheckBox
	check(keep != null and keep.button_pressed, "MET1c-2 the check stays on")
	note = inventory.find_child("FactoryKeepCinderNote_%d" % int(works.id), true, false) as Label
	if not output.is_empty() and note != null:
		var scroll: Node = note.get_parent()
		while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
		if scroll != null: (scroll as ScrollContainer).ensure_control_visible(note)
		for index in range(6): await process_frame
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("met1c-lead-chamber-cinder.png")) == OK, "save met1c-lead-chamber-cinder.png")



## Bring `node` into its scroll's view and save a screenshot (capture runs).
func capture(node: Control, file: String) -> void:
	if output.is_empty() or node == null: return
	var scroll: Node = node.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	if scroll != null: (scroll as ScrollContainer).ensure_control_visible(node)
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)


## works_panel.gd's tonnes in a works row (the test cannot preload the panel).
func _t(t: float) -> String:
	# Rounded first, so 0.9999 t reads 1.00 (not 1.000).
	t = snappedf(t, 0.001)
	if t >= 100.0: return Bar.grouped("%d" % roundi(t))
	if t >= 10.0: return "%.1f" % t
	if t >= 1.0: return "%.2f" % t
	return "%.3f" % t


func _choose(control: OptionButton, data: Variant) -> void:
	for index in range(control.item_count):
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


func _text_of(view: Node, node_name: String) -> String:
	var node := view.find_child(node_name, true, false)
	return str(node.text) if node is Label or node is Button else ""


## MET1d-1 (docs/design/met1d-iron-industry.md 「画面（MET1d-1）」): in the hills
## (region 3, its factory site from hills_cinder) the coal is dug seam by seam
## and moved to the warehouse; 「施設を建てる」 builds a logging camp, a charcoal
## kiln and coke ovens; their details, the warehouse items and the disposal of
## the byproducts.
func hills_works() -> void:
	check(region.set_region(3).get("ok", false), "MET1d-1 show region 3")
	# The coal mine's shafts: a small loan on top of the medium and long ones.
	check(sandbox.borrow_loan("small").get("ok", false), "MET1d-1 a small loan for the coal mine")
	check(region.survey(HILLS_COAL).get("ok", false), "MET1d-1 the coal is surveyed")
	check(sandbox.advance_days(3).get("ok", false), "MET1d-1 the report arrives")
	var session: RefCounted = sandbox.session
	var site: Dictionary = session.call("mine_site_in", region.session, 3, int(HILLS_COAL.x), int(HILLS_COAL.y))
	if not check(site.get("ok", false), "MET1d-1 the coal deposit " + JSON.stringify(site.get("error", {}))): return
	var mine: Dictionary = session.call("build_mine_in", region.session, 3, int(site.deposit_id), 2.0)
	if not check(mine.get("ok", false), "MET1d-1 a coal mine " + JSON.stringify(mine.get("error", {}))): return
	var mine_id := int(mine.mine_id)
	check(session.call("set_mine_output_in", region.session, 3, mine_id, "lots").get("ok", false), "MET1d-1 the coal is kept as lots")
	check(sandbox.advance_days(1).get("ok", false), "MET1d-1 a day of digging")
	check(session.call("move_mine_yard_in", region.session, 3, mine_id).get("ok", false), "MET1d-1 the seams go to the warehouse")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_CITY)
	for index in range(6): await process_frame
	var panel: VBoxContainer = view.works_panel
	if not check(panel != null and panel.visible, "MET1d-1 the build section in the resources mode"): return
	check(panel.heading.text == tr("works.panel.heading") and panel.description.text == tr("works.panel.description") and panel.description.theme_type_variation == "MutedLabel", "MET1d-1 the section's wording")
	var names: Array = []
	for index in range(panel.kind_choice.item_count): names.append(panel.kind_choice.get_item_text(index))
	check(names == [tr("works.name.logging_camp"), tr("works.name.charcoal_kiln"), tr("works.name.coke_ovens"), tr("works.name.blast_furnace"), tr("works.name.glassworks"), tr("works.name.lime_kiln"), tr("works.name.porcelain_kiln"), tr("works.name.soap_works"), tr("works.name.superphosphate_works"), tr("works.name.ammonium_sulfate_works"), tr("works.name.power_house"), tr("works.name.chlor_alkali_works"), tr("works.name.ammonia_works"), tr("works.name.nitric_works"), tr("works.name.shale_retort_works"), tr("works.name.refinery"), tr("works.name.tar_distillery"), tr("works.name.alizarin_works"), tr("works.name.rubber_works"), tr("works.name.powder_magazine"), tr("works.name.wood_distillery"), tr("works.name.formalin_works"), tr("works.name.tar_phenol_works"), tr("works.name.synthetic_phenol_works"), tr("works.name.phenolic_resin_works"), tr("works.name.casein_plastic_works"), tr("works.name.starch_sugar_works"), tr("works.name.alcohol_distillery"), tr("works.name.vinegar_works"), tr("works.name.pulp_mill"), tr("works.name.carbon_disulfide_works"), tr("works.name.viscose_works"), tr("works.name.cuprammonium_works"), tr("works.name.lead_reverberatory_works"), tr("works.name.lead_blast_furnace_works"), tr("works.name.wet_copper_works"), tr("works.name.fire_refinery"), tr("works.name.electrolytic_refinery"), tr("works.name.copper_smelter_works"), tr("works.name.silver_refinery"), tr("works.name.zinc_smelter_works"), tr("works.name.tin_smelter_works"), tr("works.name.bronze_foundry"), tr("works.name.tinplate_works"), tr("works.name.mercury_works"), tr("works.name.pharma_works"), tr("works.name.solvent_works"), tr("works.name.sugar_refinery"), tr("works.name.accumulator_works"), tr("works.name.photo_works"), tr("works.name.silicon_furnace_works"), tr("works.name.chlorosilane_works"), tr("works.name.uranium_works"), tr("works.name.monazite_works"), tr("works.name.radium_room"), tr("works.name.aluminium_works"), tr("works.name.alumina_works"), tr("works.name.anode_works"), tr("works.name.fluoride_works"), tr("works.name.glue_works"), tr("works.name.preserving_works"), tr("works.name.silver_patio_works")], "MET6S the silver patio works (appended last); MET1d-1 the facility names (FERM3S: the glue and preserving works; ELEC4-5S: anode and fluoride works; NUC1S: the three radioactive works, aluminium and alumina; ADV1S: the four field-j works; MET3S: the lead reverberatory and blast furnace works; MET1d-2: blast furnace; CER1d: glassworks & lime kiln; GEO1d-5: porcelain kiln; FAT1d: soap works; ACID2d-1: superphosphate works; ACID2d-2: ammonium sulfate works; ELEC2d: power house & salt electrolysis works; HP1d: ammonia works; HP1e-2: nitric acid works; PET1d: shale retort works and refinery; ORG1f-2: tar distillery and alizarin works; POLY1e: rubber works; POLY1c-3: the six resin works; FERM1-3: the three fermentation works; POLY1d-3: the four cellulose works) " + str(names))
	_choose(panel.kind_choice, "logging_camp")
	panel._render()
	panel.requote()
	check(panel.no_forest.visible and panel.no_forest.text == tr("works.error.no_forest") and not panel.form.visible, "MET1d-1 no forest at the city")
	view.select_position(HILLS_FOREST)
	for index in range(6): await process_frame
	check(not panel.no_forest.visible and panel.form.visible and panel.quote_lines[0].visible and not panel.build_button.disabled, "MET1d-1 a camp's estimate at the forest " + panel.quote_error.text)
	check(panel.quote_lines[1].text == tr("mine.quote.crew") % 1, "MET1d-1 the camp's crew (mines' sentence)")
	var camp_rate := panel.find_child("WorksFormRate_logging_camp", true, false) as SpinBox
	var rate_box := camp_rate.get_parent().get_parent()
	var rate_text := tr("works.camp.rate").split("%s")
	check((rate_box.get_child(0) as Label).text == rate_text[0].strip_edges() and camp_rate.suffix == rate_text[1].strip_edges(), "MET1d-1 the camp's amount as an input (label and unit around the number)")
	camp_rate.value = 2.0
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "MET1d-1 a logging camp " + JSON.stringify(built.get("error", {}))): return
	var camp := int(built.works_id)
	# MET1d-1.1 (design 「追加 2」1): 「%sを建てました（%s）。」 with the place.
	check(panel.result.visible and panel.result.text == tr("works.result.built") % [tr("works.name.logging_camp"), tr("works.result.place") % ["30.75", "29.00"]] and panel.result.theme_type_variation == "MutedLabel", "MET1d-1.1 the built sentence: " + panel.result.text)
	var works_script: GDScript = panel.get_script()
	check(works_script.error_text({"error": {"kind": "works", "code": "not_land"}}) == tr("works.error.not_land"), "MET1d-1.1 the not-land refusal")
	check(works_script.error_text({"error": {"kind": "works", "code": "invalid_temperature"}}, [250, 300, 400, 500]) == tr("works.error.temperature") % [250, 500], "MET1d-1.1 the temperature refusal with its range")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_material", "kind": "charcoal_kiln"}, 3) == [[tr("works.reason.no_wood"), "MutedLabel"]] and works_script.reason_lines({"status": "stopped", "reason": "no_material", "kind": "coke_ovens"}, 3) == [[tr("works.reason.no_coal"), "MutedLabel"]], "MET1d-1.1 the no-material lines")
	view.select_position(HILLS_KILN)
	for index in range(6): await process_frame
	check(panel.result.text.is_empty(), "MET1d-1.1 the built sentence goes at another point")
	_choose(panel.kind_choice, "charcoal_kiln")
	panel._render()
	panel.requote()
	check(panel.temperature_choice.visible and panel.temperature_choice.get_item_text(panel.temperature_choice.selected) == tr("works.kiln.temperature") % 400, "MET1d-1 the kiln at 400 C")
	await capture(panel.build_button, "met1d1-build.png")
	built = panel.build()
	if not check(built.get("ok", false), "MET1d-1 a charcoal kiln " + JSON.stringify(built.get("error", {}))): return
	var kiln := int(built.works_id)
	view.select_position(HILLS_OVENS)
	for index in range(6): await process_frame
	_choose(panel.kind_choice, "coke_ovens")
	panel._render()
	panel.requote()
	built = panel.build()
	if not check(built.get("ok", false), "MET1d-1 coke ovens " + JSON.stringify(built.get("error", {}))): return
	var ovens := int(built.works_id)
	# MET1d-1.1 (design 「追加 2」6): the marks △ □ ◆ and the legend's line.
	for index in range(6): await process_frame
	var marks: Array = view.map._data.get("works", [])
	check(marks.map(func(w): return str(w.kind)) == ["logging_camp", "charcoal_kiln", "coke_ovens"], "MET1d-1.1 the works' marks on the map")
	check(view.legend.text.contains(tr("works.legend")), "MET1d-1.1 the legend's line")
	# An empty point, so the selection's ring covers no mark in the shots.
	view.select_position(Vector2(25000, 15000))
	for index in range(6): await process_frame
	await capture(view.legend, "met1d1-map.png")
	check(sandbox.advance_days(1).get("ok", false), "MET1d-1 a day of the works")
	for index in range(6): await process_frame
	var inventory: VBoxContainer = view.inventory
	var read: Dictionary = session.call("works_in", region.session, 3)
	var by_id := {}
	for item: Dictionary in read.get("works", []): by_id[int(item.works_id)] = item
	# The camp: the cell's forest after a day's cut.
	inventory.select_factory(camp)
	for index in range(6): await process_frame
	var camp_view: Dictionary = by_id[camp]
	check(_text_of(inventory, "RegionalWorks_%d" % camp) == "%s · %s" % [tr("works.name.logging_camp"), tr("regional_inventory.refresh.running")], "MET1d-1 the camp's row")
	check(_text_of(inventory, "WorksForestStock_%d" % camp) == tr("works.camp.stock") % _t(float(camp_view.forest_stock_t)) and _text_of(inventory, "WorksForestGrowth_%d" % camp) == tr("works.camp.growth") % _t(float(camp_view.forest_growth_t_per_year)), "MET1d-1 the forest stock and growth rows")
	# FOR1: the switch (on for a camp built now), the days left and the moving line.
	var move_on := inventory.find_child("WorksAutoMove_%d" % camp, true, false) as CheckBox
	check(move_on != null and move_on.button_pressed and move_on.text == tr("works.camp.auto_move"), "FOR1 the camp's moving switch, on")
	check(_text_of(inventory, "WorksForestDays_%d" % camp) == tr("works.camp.days_left") % int(camp_view.forest_days_left) and int(camp_view.forest_days_left) > 0, "FOR1 the days of wood left in the cell")
	check(works_script.camp_moved_text(750.0, 3) == tr("works.camp.moved") % [tr("works.camp.distance_m") % 750, 3] and works_script.reason_lines({"status": "reassembling", "moving": {"distance_m": 1300, "days": 2}}, 3) == [[tr("works.camp.moved") % [tr("works.camp.distance_km") % "1.3", 2], "NoteLabel"]], "FOR1 the moving sentence")
	check(works_script.reason_lines({"status": "stopped", "reason": "no_forest_nearby", "kind": "logging_camp"}, 3) == [[tr("works.reason.no_forest_nearby"), "WarningLabel"]], "FOR1 no forest within reach")
	move_on.button_pressed = false
	for index in range(6): await process_frame
	move_on = inventory.find_child("WorksAutoMove_%d" % camp, true, false) as CheckBox
	check(move_on != null and not move_on.button_pressed, "FOR1 the switch turned off")
	move_on.button_pressed = true
	for index in range(6): await process_frame
	var simplified := inventory.find_child("WorksNote_%d" % camp, true, false) as Label
	check(simplified != null and simplified.text == tr("works.note.simplified") and simplified.theme_type_variation == "MutedLabel", "MET1d-1.1 the simplifications' note")
	# 「変更する」: 「次の日から新しい量で動かします。」
	var camp_spin := inventory.find_child("WorksRate_%d" % camp, true, false) as SpinBox
	camp_spin.value = 1.5
	(inventory.find_child("WorksRateApply_%d" % camp, true, false) as Button).pressed.emit()
	for index in range(6): await process_frame
	check(_text_of(inventory, "WorksNotice_%d" % camp) == tr("works.result.rate_changed"), "MET1d-1.1 the rate-change sentence")
	await capture(inventory.find_child("WorksNotice_%d" % camp, true, false), "met1d1-camp.png")
	# The kiln: charcoal at 0.8 of the USGS pine yield at 400 C (22.5 %).
	inventory.select_factory(kiln)
	for index in range(6): await process_frame
	check(_text_of(inventory, "WorksYield_%d" % kiln) == tr("works.kiln.yield") % 18.0, "MET1d-1 the charcoal yield 18.0 percent " + _text_of(inventory, "WorksYield_%d" % kiln))
	check(_text_of(inventory, "WorksWood_%d" % kiln) == tr("works.kiln.wood") % "1.00" and _text_of(inventory, "WorksCharcoal_%d" % kiln) == tr("works.kiln.charcoal") % "0.180", "MET1d-1 the wood 1.00 t and charcoal 0.180 t rows")
	await capture(inventory.find_child("WorksYield_%d" % kiln, true, false), "met1d1-kiln.png")
	# The ovens: B510 No. 390 at 900 C.
	inventory.select_factory(ovens)
	for index in range(6): await process_frame
	var last: Dictionary = by_id[ovens].last
	check(_text_of(inventory, "WorksCoke_%d" % ovens) == tr("works.ovens.coke") % _t(float(last.outputs_t.coke)) and float(last.outputs_t.coke) > 0.7, "MET1d-1 the coke row")
	check(_text_of(inventory, "WorksTar_%d" % ovens) == tr("works.ovens.tar") % _t(float(last.outputs_t.tar)) and _text_of(inventory, "WorksLiquor_%d" % ovens) == tr("works.ovens.liquor") % _t(float(last.outputs_t.ammonia_liquor)) and _text_of(inventory, "WorksCoal_%d" % ovens) == tr("works.ovens.coal") % "1.00", "MET1d-1 the tar, liquor and coal rows")
	check(_text_of(inventory, "WorksGas_%d" % ovens) == tr("works.ovens.gas") % [Bar.grouped("%d" % roundi(float(last.gas_m3))), Bar.grouped("%d" % roundi(float(last.heating_gas_m3)))], "MET1d-1 the gas row")
	var note := inventory.find_child("WorksByproductNote_%d" % ovens, true, false) as Label
	check(note != null and note.text == tr("works.ovens.note") and note.theme_type_variation == "MutedLabel", "MET1d-1 the byproducts' note")
	var dispose_tar := inventory.find_child("WorksDisposeTar_%d" % ovens, true, false) as Button
	var dispose_liquor := inventory.find_child("WorksDisposeLiquor_%d" % ovens, true, false) as Button
	check(dispose_tar != null and not dispose_tar.disabled and dispose_tar.text == tr("works.ovens.dispose_tar") % Bar.grouped(str(int(read.tar_disposal_silver))), "MET1d-1/ACID2d-2 tar disposal button with cost")
	check(dispose_liquor != null and not dispose_liquor.disabled and dispose_liquor.text == tr("works.ovens.dispose_liquor") % Bar.grouped(str(int(read.liquor_disposal_silver))), "MET1d-1/ACID2d-2 liquor disposal button with cost")
	await capture(dispose_tar, "met1d1-ovens.png")
	# The warehouse: the works' items and the two seams of the coal.
	for item in ["wood_conifer", "charcoal", "coke", "tar", "ammonia_liquor"]:
		check(inventory.find_child("WarehouseWorks_" + item, true, false) != null, "MET1d-1 warehouse row " + item)
	check(_text_of(inventory, "WarehouseWorks_wood_conifer").begins_with(tr("works.item.wood_conifer") + "  ") and _text_of(inventory, "WarehouseWorks_ammonia_liquor").begins_with(tr("works.item.liquor") + "  "), "MET1d-1 the items' names")
	check(_text_of(inventory, "WarehouseLot_mine_%d_main" % mine_id).begins_with(tr("works.seam.main") + "  ") and _text_of(inventory, "WarehouseLot_mine_%d_pyritic_bench" % mine_id).begins_with(tr("works.seam.pyritic_bench") + "  "), "MET1d-1 the two coal seams by name")
	await capture(inventory.find_child("WarehouseWorks_ammonia_liquor", true, false), "met1d1-warehouse.png")
	var funds := float(sandbox.state().funds)
	var tar_silver := float(read.tar_disposal_silver)
	var liq_silver := float(read.liquor_disposal_silver)
	dispose_tar.pressed.emit()
	for index in range(6): await process_frame
	check(inventory.find_child("WarehouseWorks_tar", true, false) == null and inventory.find_child("WarehouseWorks_ammonia_liquor", true, false) != null, "MET1d-1/ACID2d-2 tar disposed while liquor remains")
	check(_text_of(inventory, "WorksNotice_%d" % ovens) == tr("works.result.disposed_tar") % Bar.grouped(str(int(tar_silver))), "MET1d-1.1/ACID2d-2 tar disposal sentence")
	dispose_liquor = inventory.find_child("WorksDisposeLiquor_%d" % ovens, true, false) as Button
	dispose_liquor.pressed.emit()
	for index in range(6): await process_frame
	check(inventory.find_child("WarehouseWorks_ammonia_liquor", true, false) == null, "MET1d-1/ACID2d-2 liquor disposed")
	check(is_equal_approx(float(sandbox.state().funds), funds - tar_silver - liq_silver), "MET1d-1 the disposal is paid")
	check(_text_of(inventory, "WorksNotice_%d" % ovens) == tr("works.result.disposed_liquor") % Bar.grouped(str(int(liq_silver))), "MET1d-1.1/ACID2d-2 liquor disposal sentence")
	# 「休止」 of the kiln: the row's button.
	inventory.select_factory(kiln)
	for index in range(3): await process_frame
	var pause := inventory.find_child("WorksPause_%d" % kiln, true, false) as Button
	if check(pause != null, "MET1d-1 the kiln's pause button"):
		pause.pressed.emit()
		for index in range(6): await process_frame
		check(inventory.find_child("WorksResume_%d" % kiln, true, false) != null and _text_of(inventory, "RegionalWorks_%d" % kiln).ends_with(tr("factory_operation.status.paused")), "MET1d-1 the kiln is paused")
	# MET1d-1.1 (design 「追加 2」5): 「撤去する」 with its confirmation.
	inventory.select_factory(kiln)
	for index in range(3): await process_frame
	var remove := inventory.find_child("WorksRemove_%d" % kiln, true, false) as Button
	if check(remove != null and remove.text == tr("works.button.remove"), "MET1d-1.1 the remove button"):
		remove.pressed.emit()
		for index in range(3): await process_frame
		var dialog := inventory.find_child("WorksRemoveConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null and dialog.dialog_text == tr("works.confirm.remove") % tr("works.name.charcoal_kiln"), "MET1d-1.1 the removal's confirmation"):
			if not output.is_empty():
				for index in range(6): await process_frame
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(output.path_join("met1d1-remove.png")) == OK, "save met1d1-remove.png")
			dialog.confirmed.emit()
			for index in range(6): await process_frame
			check(inventory.find_child("RegionalWorks_%d" % kiln, true, false) == null and not session.call("works_in", region.session, 3).works.any(func(w): return int(w.works_id) == kiln), "MET1d-1.1 the kiln is removed")


## MET1d-2 (docs/design/met1d-iron-industry.md 「画面（MET1d-2）」): in the hills
## a hematite mine (lots only) and a limestone quarry feed a blast furnace on
## the coke of hills_works' ovens; the build form, the map's ▲, the furnace's
## details, its states, the warehouse's pig iron and slag, the pig iron market
## (sale and incumbents) and the stove retrofit.
func hills_furnace() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(3).get("ok", false), "MET1d-2 show region 3")
	check(region.survey(HILLS_HEMATITE).get("ok", false), "MET1d-2 the hematite is surveyed")
	check(region.survey(HILLS_LIMESTONE).get("ok", false), "MET1d-2 the limestone is surveyed")
	check(sandbox.advance_days(3).get("ok", false), "MET1d-2 the reports arrive")
	var mine_ids: Array = []
	for at: Vector2 in [HILLS_HEMATITE, HILLS_LIMESTONE]:
		var site: Dictionary = session.call("mine_site_in", region.session, 3, int(at.x), int(at.y))
		if not check(site.get("ok", false), "MET1d-2 the deposit at %s %s" % [at, JSON.stringify(site.get("error", {}))]): return
		var mine: Dictionary = session.call("build_mine_in", region.session, 3, int(site.deposit_id), 2.0)
		if not check(mine.get("ok", false), "MET1d-2 a mine at %s %s" % [at, JSON.stringify(mine.get("error", {}))]): return
		mine_ids.append(int(mine.mine_id))
	# The hematite mine keeps lots only: no choice, no separation.
	var hematite: Dictionary = {}
	for m: Dictionary in session.call("mines_in", region.session, 3).get("mines", []):
		if int(m.mine_id) == int(mine_ids[0]): hematite = m
	check(bool(hematite.get("lots_only", false)) and str(hematite.get("output", "")) == "lots", "MET1d-2 the hematite mine keeps lots")
	check(not session.call("set_mine_output_in", region.session, 3, int(mine_ids[0]), "separated").get("ok", false), "MET1d-2 a hematite mine cannot separate")
	check(session.call("set_mine_output_in", region.session, 3, int(mine_ids[1]), "lots").get("ok", false), "MET1d-2 the limestone is kept as lots")
	check(sandbox.advance_days(1).get("ok", false), "MET1d-2 a day of digging")
	for id: int in mine_ids:
		check(session.call("move_mine_yard_in", region.session, 3, id).get("ok", false), "MET1d-2 the yard %d goes to the warehouse" % id)
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_FURNACE)
	for index in range(6): await process_frame
	var panel: VBoxContainer = view.works_panel
	_choose(panel.kind_choice, "blast_furnace")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	for index in range(6): await process_frame
	var site: Dictionary = session.call("works_site_in", region.session, 3, int(HILLS_FURNACE.x), int(HILLS_FURNACE.y))
	var ambient := roundf(float(site.get("ambient_c", 0.0)))
	check(panel.furnace_box.visible and not panel.temperature_choice.visible and panel.form.visible, "MET1d-2 the furnace's inputs")
	var rate: SpinBox = panel._rate_rows["blast_furnace"]
	var rate_text: PackedStringArray = tr("works.furnace.rate").split("%s")
	check((rate.get_parent().get_parent().get_child(0) as Label).text == rate_text[0].strip_edges() and rate.suffix == rate_text[1].strip_edges(), "MET1d-2 the ore amount's label and unit")
	var fuel: OptionButton = panel.furnace.fuel
	var fuels: Array = []
	for index in range(fuel.item_count): fuels.append(fuel.get_item_text(index))
	check(fuels == [tr("works.item.charcoal"), tr("works.item.coke")] and str(fuel.get_item_metadata(fuel.selected)) == "coke", "MET1d-2 the fuel choice " + str(fuels))
	check(panel.furnace_box.get_children().any(func(c): return c is Label and c.text == tr("works.furnace.fuel")), "MET1d-2 the fuel choice's label")
	var limestone: SpinBox = panel.furnace.limestone
	var limestone_text: PackedStringArray = tr("works.furnace.limestone").split("%s")
	check((limestone.get_parent().get_parent().get_child(0) as Label).text == limestone_text[0].strip_edges() and limestone.suffix == limestone_text[1].strip_edges() and limestone.value == 1.0, "MET1d-2 the limestone's label, unit and 1 t")
	var blast: SpinBox = panel.furnace.blast
	var blast_text: PackedStringArray = tr("works.furnace.blast").split("%d")
	check((blast.get_parent().get_parent().get_child(0) as Label).text == blast_text[0].strip_edges() and blast.suffix == blast_text[1].strip_edges(), "MET1d-2 the blast's label and unit")
	check(not blast.editable and blast.value == ambient and panel.furnace.cold.visible and panel.furnace.cold.text == tr("works.furnace.cold_blast") and panel.furnace.cold.theme_type_variation == "MutedLabel", "MET1d-2 a cold blast at the outside air (%s C)" % ambient)
	var stove: CheckBox = panel.furnace.stove
	check(not panel.quote.is_empty() and stove.text == tr("works.furnace.stove_check") % Bar.grouped(str(int(panel.quote.stove_silver))), "MET1d-2 the stove's choice with its cost " + stove.text)
	var cold_cost := int(panel.quote.get("construction_silver", 0))
	stove.button_pressed = true
	for index in range(6): await process_frame
	check(blast.editable and blast.value == 200.0 and not panel.furnace.cold.visible and int(panel.quote.get("construction_silver", 0)) == cold_cost + int(panel.quote.stove_silver), "MET1d-2 with a stove the blast starts at 200 C and the stove is paid")
	stove.button_pressed = false
	for index in range(6): await process_frame
	check(not blast.editable and blast.value == ambient and int(panel.quote.get("construction_silver", 0)) == cold_cost, "MET1d-2 without the stove again")
	check(panel.quote_lines[0].visible and not panel.build_button.disabled, "MET1d-2 the furnace's estimate " + panel.quote_error.text)
	await capture(panel.build_button, "met1d2-build.png")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "MET1d-2 a blast furnace " + JSON.stringify(built.get("error", {}))): return
	var furnace := int(built.works_id)
	check(panel.result.text == tr("works.result.built") % [tr("works.name.blast_furnace"), tr("works.result.place") % ["17.50", "30.00"]], "MET1d-2 the built sentence " + panel.result.text)
	for index in range(6): await process_frame
	var marks: Array = view.map._data.get("works", [])
	check(marks.any(func(w): return str(w.kind) == "blast_furnace"), "MET1d-2 the furnace's mark on the map")
	check(tr("works.legend").contains("▲ " + tr("works.name.blast_furnace")) and view.legend.text.contains(tr("works.legend")), "MET1d-2 the legend's ▲")
	view.select_position(Vector2(25000, 15000))
	for index in range(6): await process_frame
	await capture(view.legend, "met1d2-map.png")
	# The refusals and states from their codes.
	var works_script: GDScript = panel.get_script()
	check(works_script.error_text({"error": {"kind": "works", "code": "invalid_blast"}, "limits": {"min_blast_c": 100, "max_blast_c": 800}}) == tr("works.error.temperature") % [100, 800], "MET1d-2 the blast refusal with its range")
	for code: String in ["no_ore", "no_fuel", "no_limestone"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "blast_furnace"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "MET1d-2 the reason " + code)
	for code: String in ["ore_out_of_range", "furnace_out_of_range"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "blast_furnace"}, 3) == [[tr("works.reason." + code), "WarningLabel"]], "MET1d-2 the refusal " + code)
	check(works_script.reason_lines({"status": "running", "kind": "blast_furnace", "last": {"furnace": {"slag_stiff": true, "heat_short": true}}}, 3) == [[tr("works.furnace.slag_stiff"), "MutedLabel"], [tr("works.furnace.heat_short"), "MutedLabel"]], "MET1d-2 the stiff slag and short heat lines")
	check(works_script.reason_lines({"status": "running", "kind": "blast_furnace", "last": {"furnace": {"slag_out_of_range": true}}}, 3) == [[tr("works.furnace.slag_out_of_range"), "MutedLabel"]], "MET1d-2b the slag outside the measured range")
	check(sandbox.advance_days(1).get("ok", false), "MET1d-2 a day of the furnace")
	for index in range(6): await process_frame
	var inventory: VBoxContainer = view.inventory
	inventory.select_factory(furnace)
	for index in range(6): await process_frame
	var read: Dictionary = session.call("works_in", region.session, 3)
	var item: Dictionary = {}
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == furnace: item = w
	if not check(item.get("last") is Dictionary and item.last.get("furnace") is Dictionary, "MET1d-2 the furnace worked " + str(item.get("reason"))): return
	var f: Dictionary = item.last.furnace
	var outputs: Dictionary = item.last.outputs_t
	check(_text_of(inventory, "RegionalWorks_%d" % furnace).begins_with(tr("works.name.blast_furnace") + " · "), "MET1d-2 the furnace's row")
	check(_text_of(inventory, "WorksPigIron_%d" % furnace) == tr("works.furnace.pig_iron") % _t(float(outputs.pig_iron)) and float(outputs.pig_iron) > 0.0, "MET1d-2 the pig iron row")
	check(_text_of(inventory, "WorksSlag_%d" % furnace) == tr("works.furnace.slag") % _t(float(outputs.slag)), "MET1d-2 the slag row")
	check(_text_of(inventory, "WorksFuel_%d" % furnace) == tr("works.furnace.fuel_line") % [_t(float(f.fuel_t)), "%.2f" % float(f.fuel_t_per_t_pig)], "MET1d-2 the fuel row " + _text_of(inventory, "WorksFuel_%d" % furnace))
	check(_text_of(inventory, "WorksLimestone_%d" % furnace) == tr("works.furnace.limestone_line") % _t(float(f.limestone_t)), "MET1d-2 the limestone row")
	check(_text_of(inventory, "WorksTopGas_%d" % furnace) == tr("works.furnace.top_gas") % [Bar.grouped("%d" % roundi(float(f.top_gas_m3))), "0"], "MET1d-2 the top gas row (no stove)")
	# MET1d-3 (decision 1): the ore lies at its mine, the limestone at its
	# quarry and the coke at the ovens: the day's haul is in 「1 日の費用」.
	var daily := int(item.last.get("wages_silver", 0)) + int(item.get("upkeep_per_day", 0)) + int(item.last.get("haul_silver", 0))
	check(int(item.last.get("haul_silver", 0)) > 0, "MET1d-3 the furnace pays the haul of its materials")
	check(_text_of(inventory, "WorksDaily_%d" % furnace) == tr("works.detail.daily") % Bar.grouped(str(daily)), "MET1d-3 the furnace's daily cost with the haul " + _text_of(inventory, "WorksDaily_%d" % furnace))
	await capture(inventory.find_child("WorksDaily_%d" % furnace, true, false), "met1d3-furnace-daily.png")
	for pair: Array in [["WorksNote_%d" % furnace, "works.furnace.note_model"], ["WorksNote_%d_1" % furnace, "works.furnace.note_liquidus"]]:
		var note := inventory.find_child(str(pair[0]), true, false) as Label
		check(note != null and note.text == tr(str(pair[1])) and note.theme_type_variation == "MutedLabel", "MET1d-2 the note " + str(pair[1]))
	var cold_note := inventory.find_child("WorksFurnace_%dColdBlast" % furnace, true, false) as Label
	check(cold_note != null and cold_note.visible and cold_note.text == tr("works.furnace.cold_blast"), "MET1d-2 the cold blast's note in the details")
	var stove_button := inventory.find_child("WorksStove_%d" % furnace, true, false) as Button
	check(stove_button != null and stove_button.text == tr("works.furnace.stove_button"), "MET1d-2 the stove's button")
	await capture(inventory.find_child("WorksTopGas_%d" % furnace, true, false), "met1d2-furnace.png")
	# MET1d-2b.1: the liquidus note is the second and last note.
	check(inventory.find_child("WorksNote_%d_2" % furnace, true, false) == null, "MET1d-2b.1 two notes only (the composition-window note is gone)")
	await capture(inventory.find_child("WorksNote_%d_1" % furnace, true, false), "met1d2b-notes.png")
	# The warehouse: pig iron (sold at the city market) and slag.
	check(_text_of(inventory, "WarehouseWorks_pig_iron").begins_with(tr("works.item.pig_iron") + "  ") and _text_of(inventory, "WarehouseWorks_slag").begins_with(tr("works.item.slag") + "  "), "MET1d-2 the pig iron and slag in the warehouse")
	var market: Dictionary = read.get("pig_iron_market", {})
	check(_text_of(inventory, "PigIronIncumbentsTitle") == tr("regional_inventory.pig_iron_market.incumbents_title"), "MET1d-2 the pig iron incumbents' heading names the product")
	check(tr("regional_inventory.pig_iron_market.incumbents_title") != tr("regional_inventory.soda_market.incumbents_title"), "MET1d-2 the two incumbents' headings differ")
	check(_text_of(inventory, "PigIronIncumbents") == tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)], "MET1d-2 the pig iron incumbents' row " + _text_of(inventory, "PigIronIncumbents"))
	var sell := inventory.find_child("WarehouseSell_pig_iron", true, false) as Button
	if not check(sell != null and sell.text == tr("regional_inventory.refresh.button"), "MET1d-2 the sell button for pig iron"): return
	await capture(inventory.find_child("PigIronMarketNote_note_incumbents", true, false), "met1d2-warehouse.png")
	var quote: Dictionary = session.call("quote_pig_iron_in", region.session, 3)
	sell.pressed.emit()
	for index in range(6): await process_frame
	var dialog := inventory.find_child("PigIronSaleConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null and _text_of(dialog, "PigIronSaleText") == tr("works.pig_iron.sell_dialog") % [Bar.mass_text(float(quote.mass_kg)), region.city_name(3), Bar.grouped(str(int(quote.amount))), str(snappedf(float(quote.price_per_kg), 0.001)).trim_suffix(".0")], "MET1d-2 the pig iron sale's confirmation " + (_text_of(dialog, "PigIronSaleText") if dialog != null else "")):
		# MET1d-3.1 (design 「MET1d-3 の文言とデザイン」3): the freight from the
		# furnace to the city, out of the receipt.
		var freight := int(quote.get("freight_silver", 0))
		var freight_line := dialog.find_child("PigIronSaleFreight", true, false) as Label
		check(freight > 0 and freight_line != null and freight_line.text == tr("works.pig_iron.sell_freight") % Bar.grouped(str(freight)) and freight_line.theme_type_variation == "MutedLabel", "MET1d-3.1 the freight line of the sale " + (freight_line.text if freight_line != null else ""))
		if not output.is_empty():
			await RenderingServer.frame_post_draw
			check(root.get_texture().get_image().save_png(output.path_join("met1d2-sale.png")) == OK, "save met1d2-sale.png")
		var funds_before := float(sandbox.state().funds)
		dialog.confirmed.emit()
		for index in range(6): await process_frame
		check(inventory.find_child("WarehouseWorks_pig_iron", true, false) == null and inventory.status.text == tr("regional_inventory.refresh.status_text") % [tr("works.item.pig_iron"), Bar.mass_text(float(quote.mass_kg)), Bar.money(int(quote.amount))], "MET1d-2 the pig iron is sold " + inventory.status.text)
		check(is_equal_approx(float(sandbox.state().funds), funds_before + float(quote.amount) - float(freight)), "MET1d-3.1 the receipt less the freight")
	# MET1d-2b 「スラグを処分する（%s 銀）」 under the warehouse's slag row.
	var slag_silver := int(read.get("slag_disposal_silver", 0))
	var dispose_slag := inventory.find_child("WarehouseDispose_slag", true, false) as Button
	if check(dispose_slag != null and dispose_slag.text == tr("works.slag.dispose") % Bar.grouped(str(slag_silver)) and slag_silver > 0, "MET1d-2b the slag's disposal button " + (dispose_slag.text if dispose_slag != null else "")):
		await capture(dispose_slag, "met1d2b-slag.png")
		var before := float(sandbox.state().funds)
		dispose_slag.pressed.emit()
		for index in range(6): await process_frame
		check(inventory.status.text == tr("works.result.slag_disposed") % Bar.grouped(str(slag_silver)), "MET1d-2b the slag is disposed of " + inventory.status.text)
		check(inventory.find_child("WarehouseWorks_slag", true, false) == null and inventory.find_child("WarehouseDispose_slag", true, false) == null, "MET1d-2b the slag row is gone")
		check(is_equal_approx(float(sandbox.state().funds), before - float(slag_silver)), "MET1d-2b the disposal is paid")
	# 「熱風炉をつける」 on the built furnace.
	inventory.select_factory(furnace)
	for index in range(6): await process_frame
	stove_button = inventory.find_child("WorksStove_%d" % furnace, true, false) as Button
	if not check(stove_button != null, "MET1d-2 the stove's button again"): return
	var funds := float(sandbox.state().funds)
	stove_button.pressed.emit()
	for index in range(6): await process_frame
	var stove_dialog := inventory.find_child("WorksStoveConfirmation", true, false) as ConfirmationDialog
	var silver := int(item.furnace.stove_silver)
	if check(stove_dialog != null and stove_dialog.dialog_text == tr("works.furnace.stove_confirm") % Bar.grouped(str(silver)), "MET1d-2 the stove's confirmation"):
		stove_dialog.confirmed.emit()
		for index in range(6): await process_frame
		check(_text_of(inventory, "WorksNotice_%d" % furnace) == tr("works.result.stove") % [Bar.grouped(str(silver)), 200], "MET1d-2 the stove's sentence " + _text_of(inventory, "WorksNotice_%d" % furnace))
		check(is_equal_approx(float(sandbox.state().funds), funds - float(silver)), "MET1d-2 the stove is paid")
		var hot := inventory.find_child("WorksFurnace_%dBlast" % furnace, true, false) as SpinBox
		check(hot != null and hot.editable and hot.value == 200.0 and inventory.find_child("WorksStove_%d" % furnace, true, false) == null, "MET1d-2 the blast can be set with the stove")
		await capture(inventory.find_child("WorksNotice_%d" % furnace, true, false), "met1d2-stove.png")


## MET1d-3 (design 「MET1d-3 の設計」 画面): the location comparison's
## 「製鉄（木炭）」「製鉄（コークス）」 (not estimated in the port, where no ore
## is surveyed; estimated in the hills, whose ovens and kiln carbonized their
## coal and wood), the conditions in the left column, the breakdown's rows
## and slag, before and after (cold and hot blast); the shipments' new
## sources on the planet screen.
## MET1d-3: before any kiln or ovens ran (and no laboratory retort of wood),
## the iron comparison is not estimated: 「？」 and the design's sentence; the
## left column's conditions.
func iron_unestimated() -> void:
	check(region.set_region(3).get("ok", false), "MET1d-3 show region 3 (nothing carbonized)")
	await screen("location_study")
	var view: Control = current_scene
	for index in range(6): await process_frame
	_choose(view.route, "iron_coke")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	for index in range(6): await process_frame
	check(view.notice.text == tr("location_study.build_ui.notice_iron"), "MET1d-3 the unit note (pig iron)")
	check(view.iron_controls.visible and not view.soda_controls.visible and not view.build_button.visible, "MET1d-3 the iron conditions, no soda controls, no build button")
	check(view.iron_build_button.visible and view.iron_build_button.text == tr("location_study.build_details.iron_button"), "MET1d-3.1 the furnace's build button")
	var blast_text: PackedStringArray = tr("works.furnace.blast").split("%d")
	var limestone_text: PackedStringArray = tr("works.furnace.limestone").split("%s")
	check((view.iron_blast.get_parent().get_parent().get_child(0) as Label).text == blast_text[0].strip_edges() and view.iron_blast.suffix == blast_text[1].strip_edges(), "MET1d-3 the blast temperature input")
	check((view.iron_limestone.get_parent().get_parent().get_child(0) as Label).text == limestone_text[0].strip_edges() and view.iron_limestone.suffix == limestone_text[1].strip_edges() and view.iron_limestone.value == 1.0, "MET1d-3 the limestone per tonne of ore input")
	var stage: Dictionary = view.result.get("after", {})
	check(bool(stage.get("iron", false)) and bool(stage.get("unestimated", false)) and not stage.get("candidates", []).is_empty(), "MET1d-3 nothing carbonized: not estimated")
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？" and view.recovery_note.text == tr("location_study.iron.unestimated"), "MET1d-3 the not-estimated sentence " + view.recovery_note.text)
	await capture(view.recovery_note, "met1d3-location-unestimated.png")


func hills_location() -> void:
	var view: Control
	var stage: Dictionary
	check(region.set_region(3).get("ok", false), "MET1d-3 show region 3")
	await screen("location_study")
	view = current_scene
	for index in range(6): await process_frame
	_choose(view.route, "iron_coke")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	for index in range(6): await process_frame
	stage = view.result.get("after", {})
	var item: Dictionary = view.selected()
	if not check(not bool(stage.get("unestimated", true)) and item.has("total_cost_per_t"), "MET1d-3 the hills: coke estimated " + JSON.stringify(stage).left(300)): return
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % view.whole_silver(float(item.total_cost_per_t)), "MET1d-3 the cost per tonne of pig iron")
	check(view.energy.text == tr("location_study.iron.slag") % ("%.2f" % float(item.slag_t_per_t)) and float(item.slag_t_per_t) > 0.0, "MET1d-3 the slag per tonne of pig iron " + view.energy.text)
	check(view.recovery_note.text == tr("location_study.iron.quartz_note"), "MET1d-3 the quartz note")
	check(view.chart.visible and view.chart.keys.size() == 7 and view.chart.names == [tr("location_cost_chart.names.names"), tr("location_cost_chart.names.names_2"), tr("location_cost_chart.names.names_4"), tr("location_cost_chart.names.names_6"), tr("ledger.categories.wages"), tr("ledger.categories.upkeep"), tr("location_study.iron.capital")], "MET1d-3 the breakdown's seven rows")
	var groups: Dictionary = item.get("iron_groups", {})
	var sum := 0.0
	for key in groups: sum += float(groups[key])
	check(absf(sum - float(item.total_cost_per_t)) <= 1e-6 * sum and float(groups.get("transport", 0.0)) > 0.0, "MET1d-3 the rows add up to the total, with the freight")
	check(view.flow_details.text.contains(tr("metallurgy_panel.name.ore")) and view.flow_details.text.contains(tr("works.item.coke")), "MET1d-3 the inputs' lines " + view.flow_details.text)
	check(view.stage_buttons.after.visible and view.stage_buttons.before.visible and view.iron_blast.editable and view.iron_blast.value == 200.0, "MET1d-3 after research: the hot blast is set (200 C)")
	await capture(view.recovery_note, "met1d3-location-coke.png")
	var hot_total := float(item.total_cost_per_t)
	view.set_stage("before")
	for index in range(6): await process_frame
	var cold_item: Dictionary = view.selected()
	check(not view.iron_blast.editable and is_equal_approx(view.iron_blast.value, roundf(float(view.result.before.blast_c))), "MET1d-3 before research: the outside air, not editable")
	check(cold_item.has("total_cost_per_t") and float(cold_item.total_cost_per_t) != hot_total, "MET1d-3 the cold blast costs differently")
	await capture(view.iron_blast, "met1d3-location-before.png")
	view.set_stage("after")
	_choose(view.route, "iron_charcoal")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	for index in range(6): await process_frame
	item = view.selected()
	check(item.has("total_cost_per_t") and view.flow_details.text.contains(tr("works.item.charcoal")), "MET1d-3 the hills' charcoal (the kiln carbonized its wood)")
	await capture(view.recovery_note, "met1d3-location-charcoal.png")
	# MET1d-3.1 (design 「MET1d-3 の文言とデザイン」2): 「この場所に高炉を建てる」
	# opens the map's 「施設を建てる」 on the point with the conditions.
	var chosen: Dictionary = view.selected()
	view.iron_build_button.pressed.emit()
	for index in range(12): await process_frame
	var map_view: Control = current_scene
	var works: VBoxContainer = map_view.get("works_panel") if map_view != null else null
	if check(works != null and works.visible, "MET1d-3.1 the map's build section opens"):
		check(region.selected == Vector2(float(chosen.x_m), float(chosen.z_m)), "MET1d-3.1 at the candidate's point")
		check(works.current_kind() == "blast_furnace" and str(works.furnace.fuel.get_item_metadata(works.furnace.fuel.selected)) == "charcoal" and works.furnace.limestone.value == 1.0, "MET1d-3.1 the furnace with the comparison's fuel and limestone")
		check(works.furnace.stove.button_pressed and works.furnace.blast.editable and works.furnace.blast.value == 200.0, "MET1d-3.1 after research: the hot blast with its stove (200 C kept after before) %s %s %s" % [works.furnace.stove.button_pressed, works.furnace.blast.editable, works.furnace.blast.value])
		check(region.pending_works.is_empty(), "MET1d-3.1 the request is taken once")
		await capture(works.build_button, "met1d3-build-from-study.png")
	# MET1d-3.1 (design 5): lots of one name with their places.
	var inventory_script: GDScript = load("res://scripts/regional_inventory.gd")
	var lots := [{"key": "mine:1", "material": "material.hematite_ore", "kg": 1.0, "x_m": 21250, "z_m": 7500}, {"key": "received:3:mine:2", "material": "material.hematite_ore", "kg": 2.0, "x_m": 20000, "z_m": 30000}, {"key": "mine:3", "material": "material.limestone_ore", "kg": 1.0, "x_m": 28250, "z_m": 25500}]
	var named: Array = inventory_script.lot_names_with_places(lots)
	check(named[0] == tr("works.lot_place") % [tr("metallurgy_panel.name.ore"), "21.25", "7.50"] and named[1] == tr("works.lot_place") % [tr("metallurgy_panel.name.ore"), "20.00", "30.00"] and named[2] == tr("metallurgy_panel.name.limestone_ore"), "MET1d-3.1 lots of the same name with their places " + str(named))
	# MET1d-3 (decision 2): the warehouse's lots and fuel go to other regions.
	var planet: Dictionary = sandbox.planet_state()
	var hills := W2.region(planet, 3)
	var cargos: Array = hills.get("sources", []).map(func(source): return str(source.cargo))
	check(cargos.has("hematite_ore") or cargos.has("limestone") or cargos.has("coke"), "MET1d-3 the hills can send ore, limestone or coke " + str(cargos))
	for source: Dictionary in hills.get("sources", []):
		if str(source.cargo) == "hematite_ore": check(str(source.label) == tr("metallurgy_panel.name.ore"), "MET1d-3 the ore's name in the send dialog")
		if str(source.cargo) == "coke": check(str(source.label) == tr("works.item.coke"), "MET1d-3 the coke's name in the send dialog")


## CER1d (docs/design/cer1-ceramics.md 「CER1d の設計」画面): in the hills a
## lime kiln burns the quarry's limestone with coal (its details, the
## warehouse's quicklime, the lime market's incumbents and the sale), a
## glassworks waits for sand (its batch, its fuel, 「蓄熱式の窯にする」 and its
## confirmation), the marks ◎ ▽ and the legend, and the location
## comparison's 「ガラス」「石灰」.
func hills_kilns() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(3).get("ok", false), "CER1d show region 3")
	check(sandbox.borrow_loan("large").get("ok", false), "CER1d a large loan for the kilns")
	for m: Dictionary in session.call("mines_in", region.session, 3).get("mines", []):
		if float(m.get("yard_t", 0.0)) > 0.0: session.call("move_mine_yard_in", region.session, 3, int(m.mine_id))
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_LIME_KILN)
	for index in range(6): await process_frame
	var panel: VBoxContainer = view.works_panel
	_choose(panel.kind_choice, "lime_kiln")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	for index in range(6): await process_frame
	check(panel.lime_box.visible and not panel.glass_box.visible and not panel.furnace_box.visible, "CER1d the lime kiln's inputs")
	# CER1d.1 (design 「CER1d の文言」2): the section's description names the kilns.
	check(panel.description.text == tr("works.panel.description") and tr("works.panel.description").contains(tr("works.name.glassworks")) and tr("works.panel.description").contains(tr("works.name.lime_kiln")), "CER1d.1 the build section's description")
	await capture(panel.description, "cer1d-build-description.png")
	var rate: SpinBox = panel._rate_rows["lime_kiln"]
	var rate_text: PackedStringArray = tr("works.lime.rate").split("%s")
	check((rate.get_parent().get_parent().get_child(0) as Label).text == rate_text[0].strip_edges() and rate.suffix == rate_text[1].strip_edges() and rate.value == 4.0, "CER1d the limestone amount's label, unit and 4 t")
	var fuel: OptionButton = panel.lime.fuel
	var fuels: Array = []
	for index in range(fuel.item_count): fuels.append(fuel.get_item_text(index))
	check(fuels == [tr("works.kiln_fuel.coal"), tr("works.item.charcoal"), tr("works.item.wood")] and str(fuel.get_item_metadata(fuel.selected)) == "coal", "CER1d the kiln fuels " + str(fuels))
	check(panel.quote_lines[0].visible and not panel.build_button.disabled, "CER1d the lime kiln's estimate " + panel.quote_error.text)
	await capture(panel.build_button, "cer1d-build-lime.png")
	# A small kiln the test's funds keep running (1 t of limestone a day).
	rate.value = 1.0
	for index in range(6): await process_frame
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "CER1d a lime kiln " + JSON.stringify(built.get("error", {}))): return
	var kiln := int(built.works_id)
	check(panel.result.text == tr("works.result.built") % [tr("works.name.lime_kiln"), tr("works.result.place") % ["27.50", "25.50"]], "CER1d the built sentence " + panel.result.text)
	view.select_position(HILLS_GLASSWORKS)
	for index in range(6): await process_frame
	_choose(panel.kind_choice, "glassworks")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	for index in range(6): await process_frame
	check(panel.glass_box.visible and not panel.lime_box.visible, "CER1d the glassworks' inputs")
	var glass_rate: SpinBox = panel._rate_rows["glassworks"]
	var glass_text: PackedStringArray = tr("works.glass.rate").split("%s")
	check((glass_rate.get_parent().get_parent().get_child(0) as Label).text == glass_text[0].strip_edges() and glass_rate.suffix == glass_text[1].strip_edges() and glass_rate.value == 0.5, "CER1d the batch amount's label, unit and 0.5 t")
	for entry: Array in [["sand", "works.glass.sand", 0.62], ["soda_ash", "works.glass.soda_ash", 0.19], ["limestone", "works.glass.limestone", 0.19], ["cullet", "works.glass.cullet", 0.0]]:
		var part: SpinBox = panel.glass.parts[str(entry[0])]
		var part_text: PackedStringArray = tr(str(entry[1])).split("%s")
		check((part.get_parent().get_parent().get_child(0) as Label).text == part_text[0].strip_edges() and part.suffix == part_text[1].strip_edges() and is_equal_approx(part.value, float(entry[2])), "CER1d the batch part " + str(entry[0]))
	check(panel.quote_lines[0].visible and not panel.build_button.disabled, "CER1d the glassworks' estimate " + panel.quote_error.text)
	await capture(panel.build_button, "cer1d-build-glassworks.png")
	# A small glassworks the test's funds pay for (0.1 t of batch a day).
	glass_rate.value = 0.1
	for index in range(6): await process_frame
	built = panel.build()
	if not check(built.get("ok", false), "CER1d a glassworks " + JSON.stringify(built.get("error", {}))): return
	var glassworks := int(built.works_id)
	for index in range(6): await process_frame
	var marks: Array = view.map._data.get("works", [])
	check(marks.any(func(w): return str(w.kind) == "glassworks") and marks.any(func(w): return str(w.kind) == "lime_kiln"), "CER1d the marks on the map")
	check(tr("works.legend").contains("◎ " + tr("works.name.glassworks") + "　▽ " + tr("works.name.lime_kiln") + "　○ " + tr("works.name.soap_works") + "　◁ " + tr("works.name.superphosphate_works")) and tr("works.legend").contains("▷ " + tr("works.name.ammonium_sulfate_works") + "　☆ " + tr("works.name.power_house") + "　❖ " + tr("works.name.chlor_alkali_works") + "　◩ " + tr("works.name.ammonia_works") + "　■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")) and view.legend.text.contains(tr("works.legend")), "CER1d ◎ ▽, FAT1d ○, ACID2d-1 ◁, ACID2d-2 ▷, ELEC2d ☆ ❖ in legend")
	view.select_position(Vector2(25000, 15000))
	for index in range(6): await process_frame
	await capture(view.legend, "cer1d-map.png")
	# The reasons from their codes.
	var works_script: GDScript = panel.get_script()
	for code: String in ["no_sand", "no_soda_ash"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "glassworks"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "CER1d the reason " + code)
	check(works_script.reason_lines({"status": "stopped", "reason": "not_melting", "kind": "glassworks"}, 3) == [[tr("works.reason.not_melting"), "WarningLabel"]], "CER1d the batch that does not melt")
	# GEO1d-5: the porcelain kiln's reasons and its form's defaults.
	for code: String in ["no_feldspar_ore", "no_kaolin"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "porcelain_kiln"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "GEO1d-5 the reason " + code)
	check(works_script.reason_lines({"status": "stopped", "reason": "not_firing", "kind": "porcelain_kiln"}, 3) == [[tr("works.reason.not_firing"), "WarningLabel"]], "GEO1d-5 the body that does not fire to porcelain")
	var porcelain_form: Array = works_script.porcelain_args(panel.porcelain)
	check(porcelain_form.size() == 6 and is_equal_approx(float(porcelain_form[0]), 0.45) and is_equal_approx(float(porcelain_form[3]), 1300.0) and is_equal_approx(float(porcelain_form[4]), 8.0) and str(porcelain_form[5]) == "coal" and not panel.porcelain_box.visible, "GEO1d-5 the porcelain form's defaults, hidden for another kind")
	# CER1d.1 (design 「CER1d の文言」5, 1): a kiln short of heat; 「濃い緑」.
	check(works_script.reason_lines({"status": "running", "kind": "lime_kiln", "last": {"kiln": {"heat_short": true}}}, 3) == [[tr("works.kiln.heat_short"), "MutedLabel"]] and works_script.reason_lines({"status": "running", "kind": "lime_kiln", "last": {"kiln": {"heat_short": false}}}, 3) == [], "CER1d.1 the kiln short of heat")
	check(works_script.glass_color_name("dark_green") == tr("ceramics_panel.glass.color.dark_green") and works_script.glass_color_name("green") == tr("lab_bench.color_names.green"), "CER1d.1 the dark green glass's name")
	check(sandbox.advance_days(1).get("ok", false), "CER1d a day of the kilns")
	for index in range(6): await process_frame
	var inventory: VBoxContainer = view.inventory
	inventory.select_factory(kiln)
	for index in range(6): await process_frame
	var read: Dictionary = session.call("works_in", region.session, 3)
	var item: Dictionary = {}
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == kiln: item = w
	if not check(item.get("last") is Dictionary and item.last.get("kiln") is Dictionary, "CER1d the lime kiln worked %s (funds %s)" % [str(item.get("reason")), str(sandbox.state().funds)]): return
	var k: Dictionary = item.last.kiln
	check(_text_of(inventory, "RegionalWorks_%d" % kiln).begins_with(tr("works.name.lime_kiln") + " · "), "CER1d the lime kiln's row")
	check(_text_of(inventory, "WorksQuicklime_%d" % kiln) == tr("works.lime.quicklime") % _t(float(item.last.outputs_t.quicklime)) and float(item.last.outputs_t.quicklime) > 0.0, "CER1d the quicklime row")
	check(_text_of(inventory, "WorksKilnFuel_%d" % kiln) == tr("works.lime.fuel_line") % [_t(float(k.fuel_t)), "%.2f" % float(k.fuel_t_per_t)], "CER1d the fuel row " + _text_of(inventory, "WorksKilnFuel_%d" % kiln))
	for pair: Array in [["WorksNote_%d" % kiln, "works.kiln.note_heat"], ["WorksNote_%d_1" % kiln, "works.lime.note_burn"]]:
		var note := inventory.find_child(str(pair[0]), true, false) as Label
		check(note != null and note.text == tr(str(pair[1])) and note.theme_type_variation == "MutedLabel", "CER1d the note " + str(pair[1]))
	check(inventory.find_child("WorksKiln_%dFuel" % kiln, true, false) != null and inventory.find_child("WorksKilnApply_%d" % kiln, true, false) != null, "CER1d the kiln's fuel and its apply button")
	await capture(inventory.find_child("WorksNote_%d_1" % kiln, true, false), "cer1d-lime-kiln.png")
	# The warehouse's quicklime, the lime market's incumbents and the sale.
	check(_text_of(inventory, "WarehouseWorks_quicklime").begins_with(tr("works.item.quicklime") + "  "), "CER1d the quicklime in the warehouse")
	check(_text_of(inventory, "LimeIncumbentsTitle") == tr("regional_inventory.lime_market.incumbents_title") and _text_of(inventory, "GlassIncumbentsTitle") == tr("regional_inventory.glass_market.incumbents_title"), "CER1d the glass and lime incumbents' headings")
	var lime_market: Dictionary = read.get("lime_market", {})
	check(_text_of(inventory, "LimeIncumbents") == tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(lime_market.get("incumbent_supply_previous_day_kg", 0.0))), roundi(float(lime_market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)], "CER1d the lime incumbents' row " + _text_of(inventory, "LimeIncumbents"))
	var sell := inventory.find_child("WarehouseSell_quicklime", true, false) as Button
	if check(sell != null and sell.text == tr("regional_inventory.refresh.button"), "CER1d the sell button for quicklime"):
		await capture(inventory.find_child("LimeMarketNote_note_incumbents", true, false), "cer1d-warehouse.png")
		var quote: Dictionary = session.call("quote_ware_in", region.session, 3, "lime")
		sell.pressed.emit()
		for index in range(6): await process_frame
		var dialog := inventory.find_child("WareSaleConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null and _text_of(dialog, "WareSaleText") == tr("works.lime.sell_dialog") % [Bar.mass_text(float(quote.mass_kg)), region.city_name(3), Bar.grouped(str(int(quote.amount))), str(snappedf(float(quote.price_per_kg), 0.001)).trim_suffix(".0")], "CER1d the quicklime sale's confirmation " + (_text_of(dialog, "WareSaleText") if dialog != null else "")):
			var freight := int(quote.get("freight_silver", 0))
			check(_text_of(dialog, "WareSaleFreight") == tr("works.pig_iron.sell_freight") % Bar.grouped(str(freight)) and dialog.find_child("WareSaleGrade", true, false) == null, "CER1d the freight line, no grade for lime")
			if not output.is_empty():
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(output.path_join("cer1d-lime-sale.png")) == OK, "save cer1d-lime-sale.png")
			var funds_before := float(sandbox.state().funds)
			dialog.confirmed.emit()
			for index in range(6): await process_frame
			check(inventory.find_child("WarehouseWorks_quicklime", true, false) == null and inventory.status.text == tr("regional_inventory.refresh.status_text") % [tr("works.item.quicklime"), Bar.mass_text(float(quote.mass_kg)), Bar.money(int(quote.amount))], "CER1d the quicklime is sold " + inventory.status.text)
			check(is_equal_approx(float(sandbox.state().funds), funds_before + float(quote.amount) - float(freight)), "CER1d the receipt less the freight")
	# CER1d.1: the glass sale's window, laid out from a test quote (the hills
	# have no sand, so no glass): its 「品位の係数」 line.
	var glass_quote := {"mass_kg": 120.0, "amount": 2040, "price_per_kg": 17.0, "quality_coefficient": 0.85, "freight_silver": 35}
	var glass_dialog: ConfirmationDialog = inventory.ware_sale_dialog("glass", glass_quote)
	for index in range(6): await process_frame
	check(_text_of(glass_dialog, "WareSaleText") == tr("works.glass.sell_dialog") % [Bar.mass_text(120.0), region.city_name(3), Bar.grouped("2040"), "17"] and _text_of(glass_dialog, "WareSaleGrade") == tr("works.glass.grade") % "0.85" and _text_of(glass_dialog, "WareSaleFreight") == tr("works.pig_iron.sell_freight") % Bar.grouped("35"), "CER1d.1 the glass sale's window " + _text_of(glass_dialog, "WareSaleText"))
	if not output.is_empty():
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("cer1d-glass-sale.png")) == OK, "save cer1d-glass-sale.png")
	glass_dialog.canceled.emit()
	for index in range(3): await process_frame
	# The glassworks waits for sand; its batch, fuel and the retrofit.
	inventory.select_factory(glassworks)
	for index in range(6): await process_frame
	read = session.call("works_in", region.session, 3)
	item = {}
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == glassworks: item = w
	check(str(item.get("reason", "")) == "no_sand", "CER1d the hills have no sand " + str(item.get("reason")))
	var reasons := inventory.find_child("WorksReasons_%d" % glassworks, true, false)
	check(reasons != null and _texts(reasons).contains(tr("works.reason.no_sand")), "CER1d the no-sand line under the glassworks")
	for part: String in ["sand", "soda_ash", "limestone", "cullet"]:
		check(inventory.find_child("WorksKiln_%dPart_%s" % [glassworks, part], true, false) != null, "CER1d the detail's batch part " + part)
	var note := inventory.find_child("WorksNote_%d" % glassworks, true, false) as Label
	check(note != null and note.text == tr("works.kiln.note_heat") and inventory.find_child("WorksNote_%d_1" % glassworks, true, false) == null, "CER1d the glassworks' note")
	var silver := int(item.get("glassworks", {}).get("regenerative_silver", 0))
	var rebuild := inventory.find_child("WorksRegenerative_%d" % glassworks, true, false) as Button
	if not check(rebuild != null and rebuild.text == tr("works.glass.regenerative_button") % Bar.grouped(str(silver)) and silver > 0, "CER1d the retrofit's button " + (rebuild.text if rebuild != null else "")): return
	await capture(rebuild, "cer1d-glassworks.png")
	var funds := float(sandbox.state().funds)
	rebuild.pressed.emit()
	for index in range(6): await process_frame
	var confirm := inventory.find_child("WorksRegenerativeConfirmation", true, false) as ConfirmationDialog
	if check(confirm != null and confirm.dialog_text == tr("works.glass.regenerative_confirm") % Bar.grouped(str(silver)), "CER1d the retrofit's confirmation"):
		check(confirm.get_ok_button().text == tr("works.glass.regenerative_ok"), "CER1d.1 the retrofit's OK button " + confirm.get_ok_button().text)
		if not output.is_empty():
			await RenderingServer.frame_post_draw
			check(root.get_texture().get_image().save_png(output.path_join("cer1d-regenerative.png")) == OK, "save cer1d-regenerative.png")
		confirm.confirmed.emit()
		for index in range(6): await process_frame
		check(_text_of(inventory, "WorksNotice_%d" % glassworks) == tr("works.result.regenerative") % Bar.grouped(str(silver)), "CER1d the retrofit's sentence " + _text_of(inventory, "WorksNotice_%d" % glassworks))
		check(is_equal_approx(float(sandbox.state().funds), funds - float(silver)), "CER1d the retrofit is paid")
		check(inventory.find_child("WorksRegenerative_%d" % glassworks, true, false) == null, "CER1d no retrofit button after it")
	# The location comparison's 「ガラス」 and 「石灰」.
	await screen("location_study")
	var study: Control = current_scene
	for index in range(6): await process_frame
	_choose(study.route, "lime")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(6): await process_frame
	check(study.notice.text == tr("location_study.build_ui.notice_lime") and not study.kiln_controls.visible and not study.build_button.visible and not study.iron_build_button.visible, "CER1d the lime comparison's unit note and controls")
	var lime_item: Dictionary = study.selected()
	if check(lime_item.has("total_cost_per_t"), "CER1d the hills' lime estimated " + JSON.stringify(study.result.get("after", {})).left(300)):
		check(study.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % study.whole_silver(float(lime_item.total_cost_per_t)) and study.flow_details.text.contains(tr("location_study.material_name.limestone")) and study.flow_details.text.contains(tr("works.item.quicklime")), "CER1d the lime's cost and its lines " + study.flow_details.text)
		# CER1d.1 (design 「CER1d の文言」3, 4): the note and the build button.
		# CER1d.2: the lime's note names the limestone only.
		check(study.energy.text.is_empty() and study.recovery_note.text == tr("location_study.kiln.quartz_note_lime") and study.recovery_note.visible, "CER1d.2 the lime estimate's note " + study.recovery_note.text)
		check(study.kiln_note({"route": "glass"}) == tr("location_study.kiln.quartz_note"), "CER1d.2 the glass estimate's note")
		check(study.kiln_build_button.visible and not study.kiln_build_button.disabled and study.kiln_build_button.text == tr("location_study.build_details.lime_button"), "CER1d.1 the build-a-lime-kiln-here button")
		await capture(study.kiln_build_button, "cer1d-location-lime.png")
		await capture(study.flow_details, "cer1d-location-lime-flows.png")
	_choose(study.route, "glass")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(6): await process_frame
	check(study.notice.text == tr("location_study.build_ui.notice_glass") and study.kiln_controls.visible, "CER1d the glass comparison's unit note and kiln line")
	check(study.kiln_label.text == tr("location_study.glass.kiln_regenerative"), "CER1d after research: the regenerative furnace")
	study.set_stage("before")
	for index in range(6): await process_frame
	check(study.kiln_label.text == tr("location_study.glass.kiln_crucible"), "CER1d before research: the crucible furnace")
	# No sand is surveyed in the regions the hills know: not estimated.
	check(bool(study.result.get("before", {}).get("unestimated", false)) and study.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "CER1d glass without surveyed sand: not estimated")
	check(study.recovery_note.text == tr("location_study.kiln.unestimated_glass") and study.legend.text == tr("location_study.kiln.unestimated_glass"), "CER1d.1 why glass is not estimated " + study.recovery_note.text)
	check(study.kiln_build_button.visible and study.kiln_build_button.text == tr("location_study.build_details.glass_button"), "CER1d.1 the build-a-glassworks-here button")
	check(study.kiln_unestimated_text({"route": "lime"}) == tr("location_study.kiln.unestimated_lime"), "CER1d.1 why lime is not estimated")
	check(not study.intake_title.visible and not study.intake_note.visible and not study.investment.visible, "CER1d no water intake or investment lines for the kilns")
	await capture(study.kiln_label, "cer1d-location-glass.png")
	# CER1d.1 (design 「CER1d の文言」4): 「この場所に石灰窯を建てる」 opens the
	# map's 「施設を建てる」 on the point with 「石灰窯」 and the estimate's fuel.
	_choose(study.route, "lime")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(6): await process_frame
	var chosen: Dictionary = study.selected()
	if not check(chosen.has("fuel"), "CER1d.1 the lime estimate's fuel " + JSON.stringify(chosen).left(200)): return
	study.kiln_build_button.pressed.emit()
	for index in range(12): await process_frame
	var map_view: Control = current_scene
	var works: VBoxContainer = map_view.get("works_panel") if map_view != null else null
	if check(works != null and works.visible, "CER1d.1 the map's build section opens"):
		check(region.selected == Vector2(float(chosen.x_m), float(chosen.z_m)), "CER1d.1 at the candidate's point")
		check(works.current_kind() == "lime_kiln" and str(works.lime.fuel.get_item_metadata(works.lime.fuel.selected)) == str(chosen.fuel) and works.lime_box.visible, "CER1d.1 the lime kiln with the comparison's fuel " + str(chosen.fuel))
		check(region.pending_works.is_empty(), "CER1d.1 the request is taken once")
		await capture(works.build_button, "cer1d-build-from-study.png")


## FAT1d's soap works and R2 mines, which FAT1e goes on with.
var fat1d_soap_id := -1
var fat1d_mines: Array = []


func _soap_works_state(session: RefCounted) -> Dictionary:
	for w: Dictionary in session.call("works_in", region.session, 2).get("works", []):
		if int(w.works_id) == fat1d_soap_id: return w
	return {}


func _no_internal_text(node: Node, where: String) -> void:
	var lines: Array[String] = []
	_visible(node, lines)
	var text := "\n".join(lines)
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "glycerin", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


## FAT1e (docs/design/fat1-soap.md, 「FAT1e の設計」): sulfuric acid from a
## region-1 lead chamber shipped to the port, 「グリセリンの回収を付ける」 on
## the FAT1d soap works, a batch recovered from its spent lye, the glycerin
## market's incumbents and the sale of the crude.
func fat1e_glycerin() -> void:
	var session: RefCounted = sandbox.session
	var works_script: GDScript = load("res://scripts/works_panel.gd")
	# Coconut oil (the warehouse holds it) with 20 % tallow, bought daily.
	# BUG2: weighed by its free lime, the quicklime causticizes all the soda
	# ash, so no spare soda ash stays in the lye as salt. A coconut-only kettle
	# here then falls just short of graining (2.18 of 2.22 mol Na per kg
	# [provisional thresholds]), and further once the port's soda works rests
	# and its salts leave the river (about 2.06): it keeps its lye. With 20 %
	# tallow (a threshold of about 2.01) it grains, and its spent lye can be
	# recovered.
	check(session.call("set_soap_feed_order_in", region.session, 2, "tallow", 0.05).get("ok", false), "FAT1e buy tallow")
	check(session.call("set_soapworks_in", region.session, 2, fat1d_soap_id, 0.5, 20, "coal").get("ok", false), "FAT1e batches of coconut with tallow")
	# Attach the recovery in the port (the confirmation, then the notice).
	check(region.set_region(2).get("ok", false), "FAT1e port")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	var inventory: VBoxContainer = view.inventory
	inventory.select_factory(fat1d_soap_id)
	for index in range(6): await process_frame
	var w := _soap_works_state(session)
	var silver := int(w.get("soapworks", {}).get("recovery_silver", 0))
	var attach := inventory.find_child("WorksGlycerinAttach_%d" % fat1d_soap_id, true, false) as Button
	if not check(attach != null and attach.text == tr("works.glycerin.attach_button") % Bar.grouped(str(silver)) and silver == 625, "FAT1e attach button (0.125 t fat a day, 625 silver) %d" % silver): return
	var note := inventory.find_child("WorksNote_%d_1" % fat1d_soap_id, true, false) as Label
	check(note != null and note.text == tr("works.soap.note_glycerin"), "FAT1e note before attaching")
	attach.pressed.emit()
	for index in range(6): await process_frame
	var confirmation := inventory.find_child("WorksGlycerinConfirmation", true, false) as ConfirmationDialog
	if not check(confirmation != null and confirmation.dialog_text == tr("works.glycerin.confirm") % Bar.grouped(str(silver)) and confirmation.get_ok_button().text == tr("works.glycerin.ok"), "FAT1e confirmation"): return
	_no_internal_text(confirmation, "FAT1e confirmation")
	if not output.is_empty():
		for index in range(6): await process_frame
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("../fat1e-confirm.png")) == OK, "save fat1e-confirm.png")
	confirmation.confirmed.emit()
	for index in range(8): await process_frame
	inventory = current_scene.inventory
	inventory.select_factory(fat1d_soap_id)
	for index in range(6): await process_frame
	check(_text_of(inventory, "WorksNotice_%d" % fat1d_soap_id) == tr("works.glycerin.attached") % Bar.grouped(str(silver)), "FAT1e attached notice: " + _text_of(inventory, "WorksNotice_%d" % fat1d_soap_id))
	check(inventory.find_child("WorksGlycerinAttach_%d" % fat1d_soap_id, true, false) == null, "FAT1e no second attach button")
	note = inventory.find_child("WorksNote_%d_1" % fat1d_soap_id, true, false) as Label
	check(note != null and note.text == tr("works.glycerin.note_recovered"), "FAT1e note after attaching")

	# Without acid in the port the next batch goes without recovery.
	var short_shown := false
	for day in range(8):
		for mid: int in fat1d_mines: session.call("move_mine_yard_in", region.session, 2, mid)
		check(sandbox.advance_days(1).get("ok", false), "FAT1e day without acid")
		if bool(_soap_works_state(session).get("soapworks", {}).get("recovery", {}).get("acid_short", false)):
			short_shown = true
			break
	if not check(short_shown, "FAT1e a batch short of acid " + JSON.stringify(_soap_works_state(session))): return
	await screen("region_map")
	inventory = current_scene.inventory
	inventory.select_factory(fat1d_soap_id)
	for index in range(6): await process_frame
	check(_text_of(inventory, "WorksGlycerinNoAcid_%d" % fat1d_soap_id) == tr("works.glycerin.reason.no_acid"), "FAT1e short of acid line: " + _text_of(inventory, "WorksGlycerinNoAcid_%d" % fat1d_soap_id))

	check(region.set_region(1).get("ok", false), "FAT1e back to region 1")
	var study := Fixture.comparison(region)
	Fixture.survey_sources(sandbox, region, study)
	sandbox.borrow_loan("medium")
	var conditions: Dictionary = notebook.ensure_sulfuric().get_state().pilot_conditions.duplicate(true)
	var compared: Dictionary = sandbox.compare_lead_chamber_sites(conditions, 0.25)
	if not check(compared.get("ok", false) and not compared.get("sites", []).is_empty(), "FAT1e lead chamber sites " + JSON.stringify(compared.get("error", {}))): return
	var acid_built: Dictionary = sandbox.build_lead_chamber(int(compared.sites[0].candidate_id), conditions, 0.25)
	if not check(acid_built.get("ok", false), "FAT1e lead chamber in region 1 " + JSON.stringify(acid_built.get("error", {}))): return
	var acid := {}
	for day in range(40):
		check(sandbox.advance_days(1).get("ok", false), "FAT1e acid day")
		acid = W2.source(W2.region(sandbox.planet_state(), 1), "sulfuric_acid")
		if float(acid.get("kg", 0.0)) >= 100.0: break
	if not check(float(acid.get("kg", 0.0)) >= 100.0, "FAT1e acid made " + JSON.stringify(acid)): return
	var sent: Dictionary = sandbox.send_shipment(1, 2, "road", str(acid.source), 100.0)
	if not sent.get("ok", false):
		sent = sandbox.send_shipment(1, 2, "sea", str(acid.source), 100.0)
	if not check(sent.get("ok", false) and int(sent.get("days", 0)) > 0, "FAT1e acid shipped " + JSON.stringify(sent)): return
	# The money is needed for the days after: every factory but the
	# saltworks (the port's soda works spends the most), the lime kiln, and
	# the other regions' works and mines rest (the soap works uses their
	# stocks), and the soap works while the acid is on its way.
	for n: int in [1, 2, 3]:
		for factory: Dictionary in sandbox.regional_state(n).get("factories", []):
			if str(factory.get("method_code", "")) != "saltworks":
				check(sandbox.pause_factory(n, int(factory.id)).get("ok", false), "FAT1e pause factory %d" % int(factory.id))
	for n: int in [1, 3, 4, 5, 6]:
		for other: Dictionary in session.call("works_in", region.session, n).get("works", []):
			session.call("pause_works_in", region.session, n, int(other.works_id))
		for mine: Dictionary in session.call("mines_in", region.session, n).get("mines", []):
			session.call("pause_mine_in", region.session, n, int(mine.mine_id))
	for other: Dictionary in session.call("works_in", region.session, 2).get("works", []):
		if str(other.kind) == "lime_kiln":
			check(session.call("pause_works_in", region.session, 2, int(other.works_id)).get("ok", false), "FAT1e pause lime kiln")
	sandbox.borrow_loan("short")
	check(session.call("pause_works_in", region.session, 2, fat1d_soap_id).get("ok", false), "FAT1e pause soap works")
	check(sandbox.advance_days(int(sent.days) + 1).get("ok", false), "FAT1e acid arrives")
	session.call("sell_soap_in", region.session, 2)
	check(session.call("resume_works_in", region.session, 2, fat1d_soap_id).get("ok", false), "FAT1e resume soap works")

	check(region.set_region(2).get("ok", false), "FAT1e port again")
	var made := {}
	for day in range(60):
		for mid: int in fat1d_mines: session.call("move_mine_yard_in", region.session, 2, mid)
		if not check(sandbox.advance_days(1).get("ok", false), "FAT1e day"): return
		w = _soap_works_state(session)
		var last: Variant = w.get("last")
		if last is Dictionary and (last as Dictionary).get("soap") is Dictionary:
			var soap: Dictionary = (last as Dictionary).soap
			if bool(soap.get("batch_complete", false)) and soap.get("glycerin") is Dictionary:
				made = soap.glycerin
				break
	if not check(not made.is_empty(), "FAT1e a recovered batch " + JSON.stringify(_soap_works_state(session)) + JSON.stringify(session.call("works_in", region.session, 2).get("store", []))): return
	check(float(made.purity_percent) > 75.0 and float(made.purity_percent) <= 80.1 and float(made.salt_kg) > 0.0 and float(made.acid_kg) > 0.0, "FAT1e batch numbers " + JSON.stringify(made))

	await screen("region_map")
	view = current_scene
	view.set_mode("resources")
	inventory = view.inventory
	inventory.select_factory(fat1d_soap_id)
	for index in range(6): await process_frame
	var rows := {
		"WorksGlycerinCrude_%d": tr("works.glycerin.crude_line") % ["%.1f" % float(made.crude_kg), "%.1f" % float(made.purity_percent)],
		"WorksGlycerinAcid_%d": tr("works.glycerin.acid_line") % ("%.1f" % float(made.acid_kg)),
		"WorksGlycerinSalt_%d": tr("works.glycerin.salt_line") % ("%.1f" % float(made.salt_kg)),
		"WorksGlycerinFuel_%d": tr("works.glycerin.fuel_line") % works_script.tonnes(float(made.fuel_t)),
	}
	for key: String in rows:
		check(_text_of(inventory, key % fat1d_soap_id) == rows[key], "FAT1e row %s: %s" % [key, _text_of(inventory, key % fat1d_soap_id)])
	_no_internal_text(inventory, "FAT1e soap works details")
	await capture(inventory.find_child("WorksNote_%d_1" % fat1d_soap_id, true, false), "../fat1e-soapworks.png")

	# The warehouse's crude and the glycerin market under it.
	var read: Dictionary = session.call("works_in", region.session, 2)
	var market: Variant = read.get("glycerin_market")
	if not check(market is Dictionary, "FAT1e glycerin market"): return
	check(_text_of(inventory, "WarehouseWorks_crude_glycerin").begins_with(tr("works.item.crude_glycerin") + "  "), "FAT1e crude in warehouse")
	check(_text_of(inventory, "GlycerinIncumbentsTitle") == tr("regional_inventory.glycerin_market.incumbents_title"), "FAT1e incumbents title")
	check(_text_of(inventory, "GlycerinIncumbents") == tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.incumbent_supply_previous_day_kg)), roundi(float(market.incumbent_utilization_previous_day) * 100.0)], "FAT1e incumbents row: " + _text_of(inventory, "GlycerinIncumbents"))
	check(_text_of(inventory, "GlycerinMarketNote_pure") == tr("works.glycerin.sell_pure_note"), "TXT1 the market counts pure glycerol")
	await capture(inventory.find_child("GlycerinMarketNote_pure", true, false), "../fat1e-market.png")

	# Its sale: by the crude's own mass; the composition not analysed.
	var sell := inventory.find_child("WarehouseSell_crude_glycerin", true, false) as Button
	if not check(sell != null, "FAT1e sell button"): return
	var quote: Dictionary = session.call("quote_ware_in", region.session, 2, "glycerin")
	check(quote.get("ok", false) and absf(float(quote.mass_kg) - float(read.store.filter(func(i): return str(i.item) == "crude_glycerin")[0].kg)) < 1e-6, "FAT1e quote by the crude's mass " + JSON.stringify(quote))
	sell.pressed.emit()
	for index in range(6): await process_frame
	var sale := inventory.find_child("GlycerinSaleConfirmation", true, false) as ConfirmationDialog
	if not check(sale != null and _text_of(sale, "GlycerinSaleComposition") == tr("works.glycerin.sell_composition"), "FAT1e sale window"): return
	check(_text_of(sale, "GlycerinSaleText").begins_with(tr("works.item.crude_glycerin")), "FAT1e sale names the crude: " + _text_of(sale, "GlycerinSaleText"))
	_no_internal_text(sale, "FAT1e sale window")
	if not output.is_empty():
		for index in range(6): await process_frame
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("../fat1e-sell.png")) == OK, "save fat1e-sell.png")
	var funds := int(sandbox.state().funds)
	sale.confirmed.emit()
	for index in range(8): await process_frame
	check(int(sandbox.state().funds) > funds, "FAT1e sale paid")
	check(current_scene.inventory.status.text.begins_with(tr("works.market_item.glycerin")), "FAT1e sold sentence: " + current_scene.inventory.status.text)
	check(current_scene.inventory.status.text.ends_with("\n" + tr("works.glycerin.sell_pure_note")), "TXT1 the sale's notice counts pure glycerol: " + current_scene.inventory.status.text)
	await capture(current_scene.inventory.status, "../txt1-glycerin-sold.png")
	await txt1_soap_removal(current_scene.inventory)
	check(session.call("set_soap_feed_order_in", region.session, 2, "tallow", 0.0).get("ok", false), "FAT1e stop buying tallow")
	check(sandbox.planet_audit().get("balanced", false), "FAT1e planet conservation")


## FAT1f (docs/design/fat1-soap.md 「FAT1f」): salt-short warning in list and
## detail as WarningLabel, and a 100 % coconut-oil kettle salting until it
## grains so it recovers glycerin.
func fat1f_coconut_salting() -> void:
	var session: RefCounted = sandbox.session
	var works_script: GDScript = load("res://scripts/works_panel.gd")
	var read: Dictionary = session.call("works_in", region.session, 2)
	var mock_short := {
		"works_id": fat1d_soap_id,
		"kind": "soap_works",
		"x_m": 20000,
		"z_m": 20000,
		"status": "running",
		"t_per_day": 0.125,
		"soapworks": {"input": {"batch_fat_t": 0.5, "tallow_percent": 0, "fuel": "coal"}, "recovery_silver": 625},
		"last": {"soap": {"batch_complete": true, "soap_t": 1.57, "active_fraction": 0.26, "mud_scum_t": 0.5, "hardness_loss_soap_kg": 0.1, "causticizers": 2, "fuel_t": 0.05, "days_total": 4, "fuel_t_per_t": 0.12, "salt_short": true}},
	}
	check(works_script.reason_lines(mock_short, 3) == [[tr("works.soap.reason.salt_short"), "WarningLabel"]], "FAT1f reason_lines salt_short WarningLabel")
	var box := VBoxContainer.new()
	works_script.add_details(box, mock_short, read, 2)
	var detail_lbl := box.find_child("WorksSoapSaltShort_%d" % fat1d_soap_id, true, false) as Label
	check(detail_lbl != null and detail_lbl.text == tr("works.soap.reason.salt_short") and detail_lbl.theme_type_variation == "WarningLabel", "FAT1f detail salt_short WarningLabel")
	box.free()

	# Sell the soap left from FAT1e for operating silver, switch the port soap
	# works to 100 % coconut oil (0 % tallow), buy coconut oil, and verify a
	# batch grains (`!salt_short`) and recovers glycerin.
	session.call("sell_soap_in", region.session, 2)
	check(session.call("set_soap_feed_order_in", region.session, 2, "coconut_oil", 0.5).get("ok", false), "FAT1f buy coconut oil")
	check(session.call("set_soapworks_in", region.session, 2, fat1d_soap_id, 0.5, 0, "coal").get("ok", false), "FAT1f 100% coconut batch")
	for day in range(4):
		for mid: int in fat1d_mines: session.call("move_mine_yard_in", region.session, 2, mid)
		check(sandbox.advance_days(1).get("ok", false), "FAT1f collect coconut oil")
	# ECON2c: the warehouse now holds a batch's coconut oil; the batch burns 0.125 t
	# of fat a day, so the order drops to that (the cash here is only a few
	# tens of thousands of silver, and a day of the 0.5 t order costs 17,500).
	check(session.call("set_soap_feed_order_in", region.session, 2, "coconut_oil", 0.125).get("ok", false), "FAT1f buy a day's coconut oil")
	var made := {}
	var last_soap := {}
	for day in range(20):
		for mid: int in fat1d_mines: session.call("move_mine_yard_in", region.session, 2, mid)
		if not check(sandbox.advance_days(1).get("ok", false), "FAT1f coconut batch day"): return
		var w := _soap_works_state(session)
		var last: Variant = w.get("last")
		if last is Dictionary and (last as Dictionary).get("soap") is Dictionary:
			var sp: Dictionary = (last as Dictionary).soap
			if bool(sp.get("batch_complete", false)) and int(sp.get("tallow_percent", -1)) == 0:
				last_soap = sp
				if sp.get("glycerin") is Dictionary:
					made = sp.glycerin
					break
	if not check(not made.is_empty(), "FAT1f coconut-only kettle grained and recovered glycerin: " + JSON.stringify(last_soap) + " state=" + JSON.stringify(_soap_works_state(session))): return
	check(not bool(last_soap.get("salt_short", true)) and float(last_soap.get("active_fraction", 0.0)) > 0.45, "FAT1f coconut active & !salt_short: " + JSON.stringify(last_soap))
	check(float(made.crude_kg) > 0.0 and float(made.purity_percent) > 75.0, "FAT1f coconut glycerin numbers: " + JSON.stringify(made))
	check(session.call("set_soap_feed_order_in", region.session, 2, "coconut_oil", 0.0).get("ok", false), "FAT1f stop buying coconut oil")
	check(sandbox.planet_audit().get("balanced", false), "FAT1f planet conservation")


## TXT1: removing a soap works says what its kettle and recovery lose
## (cancelled, so the works stays).
func txt1_soap_removal(inventory: VBoxContainer) -> void:
	inventory.select_factory(fat1d_soap_id)
	for index in range(3): await process_frame
	var remove := inventory.find_child("WorksRemove_%d" % fat1d_soap_id, true, false) as Button
	if not check(remove != null, "TXT1 the soap works' remove button"): return
	remove.pressed.emit()
	for index in range(3): await process_frame
	var dialog := inventory.find_child("WorksRemoveConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null and dialog.dialog_text == tr("works.confirm.remove") % tr("works.name.soap_works") + "\n" + tr("works.soap.confirm_remove_loss"), "TXT1 the soap works' removal confirmation"): return
	if not output.is_empty():
		for index in range(6): await process_frame
		await RenderingServer.frame_post_draw
		check(root.get_texture().get_image().save_png(output.path_join("../txt1-soap-remove.png")) == OK, "save txt1-soap-remove.png")
	dialog.canceled.emit()
	for index in range(3): await process_frame
	check(inventory.find_child("RegionalWorks_%d" % fat1d_soap_id, true, false) != null, "TXT1 cancelled, the soap works stays")


## FAT1d (docs/design/fat1-soap.md): soapworks (4-day kettle cycle, hold-up,
## mud disposal, ○ map mark), tallow & R2 coconut-oil feedstock purchase dialogs,
## wash-demand soap market with unanalyzed vs analyzed city water hardness, and
## location comparison (unestimated water before analysis -> ranked after).
func fat1d_soapworks() -> void:
	var session: RefCounted = sandbox.session
	# First check Region 3 (hills, where no rivers/lakes are surveyed yet) for 「石けん」 location study:
	# unanalyzed water must refuse hardness estimation rather than guessing.
	check(region.set_region(3).get("ok", false), "FAT1d start in R3 (water unanalyzed)")
	await screen("location_study")
	var study: Control = current_scene
	for index in range(6): await process_frame
	_choose(study.route, "soap")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(8): await process_frame
	check(study.notice.text == tr("location_study.build_ui.notice_soap") and study.soap_build_button.visible, "FAT1d soap study notice and build button")
	check(bool(study.result.get("before", {}).get("unestimated", false)) and study.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "FAT1d soap unestimated before water analysis")
	check(study.recovery_note.text == tr("location_study.soap.unestimated_water") and study.legend.text == tr("location_study.soap.unestimated_water"), "FAT1d unestimated water note and legend")
	await capture(study.legend, "fat1d-location-unestimated.png")

	# Switch to port R2 (which already has surveyed limestone, coal, sea, and a soda works).
	check(region.set_region(2).get("ok", false), "FAT1d switch to port R2")
	await screen("location_study")
	study = current_scene
	for index in range(6): await process_frame
	_choose(study.route, "saltworks")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(8): await process_frame
	var sw_site: Dictionary = study.selected()
	var sw_cond: Dictionary = study.saltworks_conditions()
	sw_cond["solar_fraction"] = 1.0
	sw_cond["drying_fraction"] = 0.0
	var sw_built: Dictionary = sandbox.build_saltworks(int(sw_site.get("id", 0)), sw_cond, 1.0)
	if not check(sw_built.get("ok", false), "FAT1d solar saltworks in R2: " + JSON.stringify(sw_built.get("error", {}))): return

	# Build R2 limestone & coal mines + a lime kiln (all already surveyed by port_map) so R2 is self-sufficient.
	var r2_sources: Array = W3.source_positions(region)
	var r2_lime_at := Vector2.INF
	var r2_coal_at := Vector2.INF
	for src: Dictionary in r2_sources:
		if str(src.get("material", "")) == "limestone": r2_lime_at = src.at
		elif str(src.get("material", "")) == "fuel_carbon": r2_coal_at = src.at
	check(r2_lime_at.is_finite() and r2_coal_at.is_finite(), "FAT1d R2 limestone and coal surveyed coordinates")
	var r2_mines: Array = []
	for pt: Vector2 in [r2_lime_at, r2_coal_at]:
		var msite: Dictionary = session.call("mine_site_in", region.session, 2, int(pt.x), int(pt.y))
		if check(msite.get("ok", false), "FAT1d R2 mine site at %s" % str(pt)):
			var built_m: Dictionary = session.call("build_mine_in", region.session, 2, int(msite.deposit_id), 6.0)
			if check(built_m.get("ok", false), "FAT1d R2 mine built"):
				var mid := int(built_m.mine_id)
				check(session.call("set_mine_output_in", region.session, 2, mid, "lots").get("ok", false), "FAT1d R2 mine lots mode")
				r2_mines.append(mid)
	check(session.call("build_lime_kiln_in", region.session, 2, int(r2_lime_at.x), int(r2_lime_at.y), 3.0, "coal").get("ok", false), "FAT1d R2 lime kiln built")

	# Pick up to 2 rivers nearest to R2 city so intake river water is surveyed within pending-survey limit (16).
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	var city_pt := Vector2(float(region.dto.cities[0].x_m), float(region.dto.cities[0].z_m)) if not region.dto.get("cities", []).is_empty() else Vector2(20000, 20000)
	var river_entries: Array = []
	for rv: Dictionary in region.dto.get("rivers", []):
		var path: Array = rv.get("path", [])
		if not path.is_empty():
			var mid: Vector2 = path[path.size() / 2]
			var best_d := INF
			var best_pt := mid
			for p: Vector2 in path:
				var d := p.distance_to(city_pt)
				if d < best_d:
					best_d = d
					best_pt = p
			river_entries.append({"d": best_d, "pt": best_pt, "mid": mid})
	river_entries.sort_custom(func(a: Dictionary, b: Dictionary): return float(a.d) < float(b.d))
	check(not river_entries.is_empty(), "FAT1d R2 has rivers to sample")
	# FIX14: the town's intake is marked on the map; a sample taken there
	# reads the town's water. A click on the dot picks the intake itself.
	var intake: Dictionary = region.dto.get("intake", {})
	if not check(not intake.is_empty(), "FIX14 R2 town intake on the map"): return
	for index in range(4): await process_frame
	check(view.map._pick_position(view.map.intake_mark()) == intake.position, "FIX14 the intake dot picks the intake")
	view.select_position(intake.position)
	for index in range(4): await process_frame
	check(view.details.text.contains(tr("region_map.location_text.town_intake") % region.city_name(2)), "FIX14 intake text: " + view.details.text)
	check(view.legend.text.contains(tr("region_map.legend_text.town_intake")), "FIX14 intake legend")
	await capture(view.details, "fix14-map-intake.png")
	check(region.survey(intake.position).get("ok", false), "FIX14 survey R2 town intake")
	for idx in range(mini(2, river_entries.size())):
		check(region.survey(river_entries[idx].pt).get("ok", false), "FAT1d survey R2 river #%d" % idx)

	# Choose soap_works in build panel at a valid riverside point (try city then river midpoints).
	var panel: VBoxContainer = view.works_panel
	_choose(panel.kind_choice, "soap_works")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	var site_ok := false
	var candidates_try: Array = [city_pt]
	for entry: Dictionary in river_entries:
		candidates_try.append(entry.pt)
		candidates_try.append(entry.mid)
	for pt: Vector2 in candidates_try:
		view.select_position(pt)
		for index in range(6): await process_frame
		if panel.quote_lines[0].visible and not panel.build_button.disabled:
			site_ok = true
			break
	if not check(site_ok, "FAT1d valid riverside point for soapworks " + panel.quote_error.text): return

	check(panel.description.text.contains(tr("works.name.soap_works")), "FAT1d build description names soapworks")
	check(panel.soap_box.visible and not panel.glass_box.visible and not panel.lime_box.visible, "FAT1d soapworks form box visible")
	var soap_rate: SpinBox = panel._rate_rows["soap_works"]
	var soap_rate_text := tr("works.soap.rate").split("%s")
	check((soap_rate.get_parent().get_parent().get_child(0) as Label).text == soap_rate_text[0].strip_edges() and soap_rate.suffix == soap_rate_text[1].strip_edges() and is_equal_approx(soap_rate.value, 1.36), "FAT1d batch fat rate label, unit and 1.36 t default")
	var tallow_spin: SpinBox = panel.soap.tallow
	check(tallow_spin.suffix == "%" and roundi(tallow_spin.value) == 60, "FAT1d tallow percent default 60%% with % suffix")
	check(_text_of(panel.soap_box, "WorksFormSoapTallowNote") == tr("works.soap.tallow_note"), "FAT1d tallow remainder note")
	var fuel_opt: OptionButton = panel.soap.fuel
	check(str(fuel_opt.get_item_metadata(fuel_opt.selected)) == "wood", "FAT1d default fuel wood")
	await capture(panel.build_button, "fat1d-build-soap.png")
	# Use a 0.5 t batch with R2 coal so daily tallow supply (initial +197 kg/d + excess) covers 300 kg on day 1.
	soap_rate.value = 0.5
	_choose(fuel_opt, "coal")
	for index in range(4): await process_frame

	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "FAT1d build soapworks " + JSON.stringify(built.get("error", {}))): return
	var soap_id := int(built.works_id)
	fat1d_soap_id = soap_id
	fat1d_mines = r2_mines
	for index in range(6): await process_frame
	var marks: Array = view.map._data.get("works", [])
	check(marks.any(func(w): return str(w.kind) == "soap_works"), "FAT1d ○ mark on map")
	check(tr("works.legend").contains("○ " + tr("works.name.soap_works")) and view.legend.text.contains(tr("works.legend")), "FAT1d legend ○")
	check(view.legend.autowrap_mode != TextServer.AUTOWRAP_OFF and not view.legend.clip_text and view.legend.get_line_count() >= 2 and view.legend.get_visible_line_count() == view.legend.get_line_count(), "FAT1d legend wraps without clipping (%d/%d lines)" % [view.legend.get_visible_line_count(), view.legend.get_line_count()])
	await capture(view.legend, "fat1d-map.png")

	# Reason code translations for soap works.
	var works_script: GDScript = panel.get_script()
	for code: String in ["no_fat", "no_tallow", "no_coconut_oil", "no_quicklime", "no_salt", "no_water"]:
		check(works_script.reason_lines({"status": "stopped", "reason": code, "kind": "soap_works"}, 3) == [[tr("works.reason." + code), "MutedLabel"]], "FAT1d reason " + code)

	# Advance 18 days (moving mine yards after day 1 & day 10) so river surveys, quicklime, coal and salt accumulate.
	check(sandbox.advance_days(1).get("ok", false), "FAT1d R2 mines dig day 1")
	for mid: int in r2_mines: session.call("move_mine_yard_in", region.session, 2, mid)
	check(sandbox.advance_days(9).get("ok", false), "FAT1d advance 9 days")
	for mid: int in r2_mines: session.call("move_mine_yard_in", region.session, 2, mid)
	check(sandbox.advance_days(8).get("ok", false), "FAT1d finish 18-day R2 survey & production prep")
	for index in range(6): await process_frame

	# Check R2 inventory: feedstock rows (both tallow & R2 coconut oil) and soap incumbent row.
	var inventory: VBoxContainer = view.inventory
	var read: Dictionary = session.call("works_in", region.session, 2)
	var mkt: Dictionary = read.get("soap_market", {})
	check(bool(mkt.get("started", false)) and bool(mkt.get("water_analyzed", false)) and bool(mkt.get("coconut_oil_port", false)), "FAT1d R2 soap market started, port & river water analyzed")
	check(_text_of(inventory, "SoapFeedTallowRow") == tr("works.feed.tallow_row") % _t(float(mkt.tallow_annual_cap_t)), "FAT1d tallow row: " + _text_of(inventory, "SoapFeedTallowRow"))
	check(_text_of(inventory, "SoapFeedCoconutRow") == tr("works.feed.coconut_row") % _t(float(mkt.coconut_oil_annual_cap_t)), "FAT1d coconut row: " + _text_of(inventory, "SoapFeedCoconutRow"))
	check(_text_of(inventory, "SoapIncumbentsTitle") == tr("regional_inventory.soap_market.incumbents_title"), "FAT1d soap incumbents title")
	check(_text_of(inventory, "SoapIncumbents") == tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(mkt.incumbent_wet_kg_per_day)), roundi(float(mkt.incumbent_utilization_previous_day) * 100.0)], "FAT1d soap incumbents row")

	# Configure standing daily purchases via dialog for both tallow and coconut oil.
	var tallow_btn := inventory.find_child("SoapFeedConfigure_tallow", true, false) as Button
	if check(tallow_btn != null and tallow_btn.text == tr("works.feed.configure_button"), "FAT1d tallow buy button"):
		tallow_btn.pressed.emit()
		for index in range(6): await process_frame
		var fdlg := inventory.find_child("SoapFeedDialog", true, false) as ConfirmationDialog
		if check(fdlg != null and fdlg.title == tr("works.feed.dialog_title") % [tr("works.item.tallow"), region.city_name(2)], "FAT1d tallow dialog title"):
			check(_text_of(fdlg, "SoapFeedStopNote") == tr("works.feed.stop_note"), "FAT1d dialog stop note")
			check(fdlg.get_ok_button().text == tr("works.feed.confirm_button"), "FAT1d dialog OK button")
			var frate := fdlg.find_child("SoapFeedRate", true, false) as SpinBox
			frate.value = 1.0
			fdlg.confirmed.emit()
			for index in range(6): await process_frame
			check(inventory.status.text == tr("works.feed.notice_set") % [tr("works.item.tallow"), _t(1.0)], "FAT1d tallow order set: " + inventory.status.text)
	var coco_btn := inventory.find_child("SoapFeedConfigure_coconut_oil", true, false) as Button
	if check(coco_btn != null, "FAT1d coconut buy button"):
		coco_btn.pressed.emit()
		for index in range(6): await process_frame
		var fdlg := inventory.find_child("SoapFeedDialog", true, false) as ConfirmationDialog
		if check(fdlg != null, "FAT1d coconut dialog open"):
			var frate := fdlg.find_child("SoapFeedRate", true, false) as SpinBox
			frate.value = 1.0
			for index in range(6): await process_frame
			if not output.is_empty():
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(output.path_join("fat1d-feed-dialog.png")) == OK, "save fat1d-feed-dialog.png")
			fdlg.confirmed.emit()
			for index in range(6): await process_frame
			check(inventory.status.text == tr("works.feed.notice_set") % [tr("works.item.coconut_oil"), _t(1.0)], "FAT1d coconut order set")

	# Advance 2 days of buying so >= 300 kg tallow (394 kg) & >= 200 kg coconut oil arrive,
	# then stop ongoing orders (also verifying short-supply & stop notices) before starting Batch 1.
	var pre_mkt: Variant = session.call("works_in", region.session, 2).get("soap_market")
	check(sandbox.advance_days(2).get("ok", false), "FAT1d days 1-2 purchase feedstocks")
	var post_buy_read: Dictionary = session.call("works_in", region.session, 2)
	check(post_buy_read.get("store", []).any(func(i): return str(i.item) == "tallow") and post_buy_read.get("store", []).any(func(i): return str(i.item) == "coconut_oil"), "FAT1d tallow and coconut oil arrived in store (pre=%s post=%s store=%s)" % [JSON.stringify(pre_mkt), JSON.stringify(post_buy_read.get("soap_market")), JSON.stringify(post_buy_read.get("store"))])
	# Stop ongoing feed orders now so no further daily buying happens while Batch 1 runs.
	for feed_name: String in ["tallow", "coconut_oil"]:
		var btn := inventory.find_child("SoapFeedConfigure_" + feed_name, true, false) as Button
		btn.pressed.emit()
		for index in range(4): await process_frame
		var fdlg := inventory.find_child("SoapFeedDialog", true, false) as ConfirmationDialog
		(fdlg.find_child("SoapFeedRate", true, false) as SpinBox).value = 0.0
		fdlg.confirmed.emit()
		for index in range(4): await process_frame
		check(inventory.status.text == tr("works.feed.notice_stopped") % tr("works.item." + feed_name), "FAT1d stop feed notice for " + feed_name)

	# Advance 1 day -> batch starts (in_batch day 1 of 4).
	check(sandbox.advance_days(1).get("ok", false), "FAT1d day 1 of kettle batch")
	inventory.select_factory(soap_id)
	for index in range(6): await process_frame
	var mid_read: Dictionary = session.call("works_in", region.session, 2)
	var mid_soap := {}
	for w: Dictionary in mid_read.get("works", []):
		if int(w.works_id) == soap_id: mid_soap = w
	check(inventory.find_child("WorksSoapInBatch_%d" % soap_id, true, false) != null and inventory.find_child("WorksSoapNextEnd_%d" % soap_id, true, false) != null, "FAT1d mid-batch status and next_end shown (works=%s store=%s funds=%s)" % [JSON.stringify(mid_soap), JSON.stringify(mid_read.get("store", [])), str(sandbox.state().funds)])

	# Advance 3 days -> 4-day batch completes, producing soap & mud_scum!
	check(sandbox.advance_days(3).get("ok", false), "FAT1d batch completes on day 4")
	inventory.select_factory(soap_id)
	for index in range(6): await process_frame
	read = session.call("works_in", region.session, 2)
	var soap_w := {}
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == soap_id: soap_w = w
	var last_val: Variant = soap_w.get("last")
	var sp: Dictionary = (last_val as Dictionary).get("soap", {}) if last_val is Dictionary else {}
	if not check(bool(sp.get("batch_complete", false)) and float(sp.get("soap_t", 0.0)) > 0.0, "FAT1d completed soap batch recorded " + JSON.stringify(soap_w)): return
	check(inventory.find_child("WorksSoap_%d" % soap_id, true, false) != null and inventory.find_child("WorksSoapMud_%d" % soap_id, true, false) != null and inventory.find_child("WorksSoapHardnessLoss_%d" % soap_id, true, false) != null, "FAT1d soap, mud and hardness loss lines")
	var sp_per_t := float(sp.get("fuel_t_per_t", 0.0))
	var expected_per_t := float(sp.get("fuel_t", 0.0)) * float(sp.get("days_total", 4)) / float(sp.get("soap_t", 1.0))
	check(absf(sp_per_t - expected_per_t) <= 1e-6 * maxf(1.0, expected_per_t), "FAT1d fuel_t_per_t uses daily soap (got=%.6f expected=%.6f)" % [sp_per_t, expected_per_t])
	var hardness_lbl := inventory.find_child("WorksSoapHardnessLoss_%d" % soap_id, true, false) as Label
	var fuel_lbl := inventory.find_child("WorksSoapFuel_%d" % soap_id, true, false) as Label
	check(hardness_lbl != null and hardness_lbl.text == tr("works.soap.hardness_loss") % ("%.1f" % float(sp.get("hardness_loss_soap_kg", 0.0))), "FAT1d hardness loss text: " + (hardness_lbl.text if hardness_lbl != null else "null"))
	check(fuel_lbl != null and fuel_lbl.text == tr("works.soap.fuel_line") % [works_script.tonnes(float(sp.get("fuel_t", 0.0))), "%.2f" % sp_per_t], "FAT1d fuel line text: " + (fuel_lbl.text if fuel_lbl != null else "null"))
	for pair: Array in [["WorksNote_%d" % soap_id, "works.soap.note_heat"], ["WorksNote_%d_1" % soap_id, "works.soap.note_glycerin"]]:
		var n := inventory.find_child(str(pair[0]), true, false) as Label
		check(n != null and n.text == tr(str(pair[1])) and n.theme_type_variation == "MutedLabel", "FAT1d note " + str(pair[1]))
	await capture(inventory.find_child("WorksNote_%d_1" % soap_id, true, false), "fat1d-soapworks.png")

	# Dispose mud_scum, verify warehouse soap, test both unanalyzed & analyzed sale dialogs.
	check(_text_of(inventory, "WarehouseWorks_soap").begins_with(tr("works.item.soap") + "  "), "FAT1d soap in warehouse")
	check(_text_of(inventory, "WarehouseWorks_mud_scum").begins_with(tr("works.item.mud_scum") + "  "), "FAT1d mud_scum in warehouse")
	await capture(inventory.find_child("SoapMarketNote_note_incumbents", true, false), "fat1d-warehouse.png")
	var mud_btn := inventory.find_child("WarehouseDispose_mud_scum", true, false) as Button
	if check(mud_btn != null, "FAT1d dispose mud button"):
		var mud_silver := int(read.get("mud_scum_disposal_silver", 0))
		mud_btn.pressed.emit()
		for index in range(6): await process_frame
		check(inventory.find_child("WarehouseWorks_mud_scum", true, false) == null and inventory.status.text == tr("works.result.mud_disposed") % Bar.grouped(str(mud_silver)), "FAT1d mud disposed: " + inventory.status.text)

	# Unanalyzed city water hardness dialog check.
	var mock_unanalyzed := {"mass_kg": 100.0, "silver": 3600, "effective_price_per_kg": 36.0, "active_fraction": 0.61, "water_analyzed": false, "washes": 4000.0, "freight_silver": 50}
	var udlg: ConfirmationDialog = inventory.soap_sale_dialog(mock_unanalyzed)
	for index in range(4): await process_frame
	check(_text_of(udlg, "SoapSaleHardness") == tr("works.soap.sell_hardness_unmeasured") and udlg.find_child("SoapSaleWashes", true, false) == null and _text_of(udlg, "SoapSaleActive") == tr("works.soap.sell_active") % 61, "FAT1d unanalyzed city water dialog")
	udlg.canceled.emit()
	for index in range(3): await process_frame

	# Real sale dialog with analyzed city water hardness.
	var sell_btn := inventory.find_child("WarehouseSell_soap", true, false) as Button
	if check(sell_btn != null, "FAT1d sell soap button"):
		var sq: Dictionary = session.call("quote_soap_sale_in", region.session, 2)
		sell_btn.pressed.emit()
		for index in range(6): await process_frame
		var sdlg := inventory.find_child("SoapSaleConfirmation", true, false) as ConfirmationDialog
		if check(sdlg != null and _text_of(sdlg, "SoapSaleActive") == tr("works.soap.sell_active") % roundi(float(sq.active_fraction) * 100.0) and _text_of(sdlg, "SoapSaleHardness") == tr("works.soap.sell_hardness") % ("%.1f" % float(sq.water_hardness_mg_l)) and _text_of(sdlg, "SoapSaleWashes") == tr("works.soap.sell_washes") % Bar.grouped(str(roundi(float(sq.washes)))), "FAT1d analyzed city hardness & washes in sale dialog"):
			if not output.is_empty():
				await RenderingServer.frame_post_draw
				check(root.get_texture().get_image().save_png(output.path_join("fat1d-soap-sale.png")) == OK, "save fat1d-soap-sale.png")
			sdlg.confirmed.emit()
			for index in range(6): await process_frame
			check(inventory.find_child("WarehouseWorks_soap", true, false) == null and inventory.status.text == tr("regional_inventory.refresh.status_text") % [tr("works.item.soap"), Bar.mass_text(float(sq.mass_kg)), Bar.money(int(sq.silver))], "FAT1d soap sold: " + inventory.status.text)

	# Analyzed Location Comparison for 「石けん」 in R2, then open build form from chosen site.
	await screen("location_study")
	study = current_scene
	for index in range(6): await process_frame
	_choose(study.route, "soap")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	for index in range(8): await process_frame
	var sitem: Dictionary = study.selected()
	if check(sitem.has("total_cost_per_t"), "FAT1d R2 soap location estimated after river survey: " + JSON.stringify(study.result.get("after", {})).left(300)):
		check(study.energy.text == tr("location_study.soap.hardness_line") % ("%.1f" % float(sitem.water_hardness_mg_l)) and study.recovery_note.text == tr("location_study.soap.feedstock_note"), "FAT1d location hardness and feedstock notes")
		await capture(study.soap_build_button, "fat1d-location-soap.png")
		study.soap_build_button.pressed.emit()
		for index in range(12): await process_frame
		var map_after: Control = current_scene
		var p_after: VBoxContainer = map_after.get("works_panel") if map_after != null else null
		if check(p_after != null and p_after.visible, "FAT1d build form opens from soap comparison"):
			check(p_after.current_kind() == "soap_works" and roundi((p_after.soap.tallow as SpinBox).value) == int(sitem.tallow_percent) and str(p_after.soap.fuel.get_item_metadata(p_after.soap.fuel.selected)) == str(sitem.fuel), "FAT1d pre-filled soap_works from location study")
			await capture(p_after.build_button, "fat1d-build-from-study.png")
