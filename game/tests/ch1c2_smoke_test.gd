extends SceneTree
## CH1c-2: siting and building a lead-chamber (sulfuric acid) works, its acid
## in the warehouse and at the market, the sulfate works' acid source, the
## map's SO2 / NO2, the works' days in the research notebook, the pilot's
## absorber recovery (up to 工業的に確立済み for the absorber claim) and
## the location study's remaining LOC1 items (costs on the actual screen,
## the recovery precision, the operating-limit note). With a directory
## argument it also saves the ch1c2-*.png screenshots (1280x720).
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
# Loaded after the autoloads exist (their scripts name them).
var Inventory: GDScript
var View: GDScript
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var notes: Node
var panel: Control
var works_site := -1

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: CH1C2 " + message)
	return value

func settle(frames: int = 6) -> void:
	for index in range(frames): await process_frame

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()

func shot(name: String) -> void:
	if output.is_empty(): return
	await settle()
	await RenderingServer.frame_post_draw
	var file := "ch1c2-%s.png" % name
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	shots.append(file)
	print("CH1C2 capture: ", file)

## Every text a node shows (visible controls only).
func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is OptionButton:
		for index in range((node as OptionButton).item_count): text += (node as OptionButton).get_item_text(index) + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text

func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "sulfuric_panel.", "location_study.", "regional_inventory.", "factory_operation.", "lead_chamber", "lead-chamber", "acid-factory", "factory-lead", "H2SO4", "Sulfur", "Pyrite", "Packed", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)

func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	await settle()
	if scroll != null: (scroll as ScrollContainer).ensure_control_visible(control)
	await settle()

func sulfuric() -> RefCounted:
	return notes.ensure_sulfuric()

func pilot_choice(view: Control) -> int:
	for index in range(view.lead_choice.item_count):
		if view.lead_choice.get_item_text(index).begins_with(tr("RUST_RECOVERY_CONDITIONS_PILOT").get_slice("{", 0)): return index
	return -1

func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 7, "seven CH1c-2 screenshots (%d)" % shots.size())
	print("CH1C2 PASS %d checks" % checks if failures == 0 else "FAIL: CH1C2 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)

func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	Inventory = load("res://scripts/regional_inventory.gd")
	View = load("res://scripts/research_notebook.gd")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	# RT1b-2: the panels' chemistry at once (research work is covered in r1).
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "construction finance")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")
	await siting_without_records()
	await siting_with_records()
	await works_and_warehouse()
	await environment_map()
	notebook_names()
	await pilot_absorber_recovery()
	await actual_location_costs()
	finish()

## 1. 鉛室法（硫酸） without a record of the conditions: places only.
func siting_without_records() -> void:
	await screen("location_study")
	var view: Control = current_scene
	View.choose(view.route, "lead_chamber")
	if not check(view.lead_mode(), "the route offers the lead chamber (sulfuric acid)"): return
	check(view.route.get_item_text(view.route.selected) == tr("location_study.build_controls.lead_chamber"), "route label")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await settle()
	check(view.lead_controls.visible and not view.soda_controls.visible, "the lead chamber's controls replace the soda routes'")
	var shown := visible_text(view.lead_controls)
	for key in ["sulfuric_panel.source", "location_study.lead_chamber.conditions", "sulfuric_panel.glover", "sulfuric_panel.absorber", "sulfuric_panel.tower_unused", "RUST_RECOVERY_CONDITIONS_DEFAULT"]:
		check(shown.contains(tr(key)), "lead controls show " + key)
	check(shown.contains(tr("location_study.lead_chamber.tower_used") % tr("contactor_picker.labels.labels_4")), "absorber choice: use (packed tower)")
	check(view.notice.text == tr("location_study.build_ui.notice_acid"), "per tonne of H2SO4")
	check(view.lead_prediction.text == tr("sulfuric_panel.prediction_unmeasured"), "no record: not measured yet")
	check(view.lead_product.text == tr("location_study.lead_chamber.product") % "？", "product without an estimate: 「？」")
	var stage: Dictionary = view.result.get("lead", {})
	check(not stage.get("candidates", []).is_empty(), "the sites stay on the map")
	for item: Dictionary in stage.get("candidates", []):
		check(item.get("unestimated", false) and not item.has("total_cost_per_t"), "site #%d has no cost without a record" % int(item.id))
	if stage.get("candidates", []).is_empty(): return
	view.select_candidate(int(stage.candidates[0].id))
	await settle()
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "total: unknown silver per tonne")
	check(view.recovery_note.text == tr("sulfuric_panel.prediction_unmeasured") and view.legend.text == tr("sulfuric_panel.prediction_unmeasured"), "breakdown and legend say why")
	check(not view.comparison.visible and not view.stage_buttons.after.visible, "no before/after for the lead chamber")
	clean(view, "unrecorded lead chamber")
	await shot("location-unrecorded")
	# 4. No acid without nitre or steam: the refusal, not the common error.
	for broken: Dictionary in [{"nitre_per_100_sulfur": 0.0}, {"steam_ratio": 0.0}]:
		var conditions: Dictionary = view.lead_conditions()
		conditions.merge(broken, true)
		var quote: Dictionary = sandbox.quote_lead_chamber(int(stage.candidates[0].id), conditions, 0.25)
		check(not quote.get("ok", true) and str(quote.get("error", {}).get("code", "")) == "no_acid" and str(quote.error.get("message", "")) == tr("RUST_SULFURIC_ERROR_NO_ACID"), "quote refused: %s" % JSON.stringify(quote))
		var compared: Dictionary = sandbox.compare_lead_chamber_sites(conditions, 1.0)
		check(not compared.get("ok", true) and str(compared.error.get("message", "")) == tr("RUST_SULFURIC_ERROR_NO_ACID"), "comparison refused")
		var funds := int(sandbox.state().funds)
		check(not sandbox.build_lead_chamber(int(stage.candidates[0].id), conditions, 0.25).get("ok", true) and int(sandbox.state().funds) == funds, "nothing built, nothing paid")
	# On the screen: a choice without nitre.
	var none: Dictionary = view.lead_conditions()
	none.nitre_per_100_sulfur = 0.0
	View.add_option(view.lead_choice, "x", none)
	view.lead_choice.select(view.lead_choice.item_count - 1)
	view._choice_selection = view.lead_choice.selected
	var compared: Dictionary = sandbox.compare_lead_chamber_sites(view.lead_conditions(), 1.0)
	view.result = {"ok": true, "map": view.map_data, "lead": {"candidates": [], "lead": true}}
	view._show_error(compared)
	check(view.status.text == tr("RUST_SULFURIC_ERROR_NO_ACID") and view.status.theme_type_variation == "DangerLabel", "the refusal on the screen")

## 1b. A recorded pilot day: estimate, costs, product strength; 3. build.
func siting_with_records() -> void:
	# A smaller chamber (4 m³ per 10 kg sulfur a day): cheaper, but part of
	# the sulfur dioxide leaves unconverted (it shows on the SO2 map).
	var conditions: Dictionary = sulfuric().get_state().pilot_conditions
	conditions.chamber_volume_m3 = 4.0
	check(sulfuric().run_pilot(JSON.stringify(conditions), int(notes.day)).get("ok", false), "pilot day")
	check(sulfuric().record_pilot(notes.notebook).get("ok", false), "pilot day recorded")
	await screen("location_study")
	var view: Control = current_scene
	View.choose(view.route, "lead_chamber")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await settle()
	var index := pilot_choice(view)
	if not check(index > 0, "the recorded pilot day is a choice"): return
	check(view.lead_choice.get_item_text(index) == tr("RUST_RECOVERY_CONDITIONS_PILOT").replace("{}", str(int(sulfuric().get_state().pilot.day))), "the pilot day choice label")
	view.lead_choice.select(index)
	view.lead_choice.item_selected.emit(index)
	view.refresh()
	await settle()
	var estimate: Dictionary = view.result.lead.prediction
	if not check(str(estimate.get("status", "")) == "estimate", "estimate from the record: %s" % JSON.stringify(estimate)): return
	check(view.lead_prediction.text == tr("sulfuric_panel.prediction_estimate") % ["%.1f" % (float(estimate.conversion) * 100.0), Uncertainty.number(float(estimate.standard_uncertainty) * 100.0), "%.2f" % float(estimate.nitre_per_100_sulfur)], "the records' estimate: " + view.lead_prediction.text)
	var fraction: Variant = view.result.lead.product_acid_mass_fraction
	check(fraction != null and float(fraction) > 0.5 and float(fraction) < 0.8, "product strength at the recorded conversion")
	check(view.lead_product.text == tr("location_study.lead_chamber.product") % ("%.1f" % (float(fraction) * 100.0)), "the product line: " + view.lead_product.text)
	var best: Variant = view.result.lead.best_id
	if not check(best != null, "a cheapest site with costs"): return
	view.select_candidate(int(best))
	await settle()
	var item: Dictionary = view.selected()
	check(item.has("total_cost_per_t") and view.chart.visible and float(item.total_cost_per_t) > 0, "breakdown with costs")
	check(view.selected_title.text.contains(tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER")) and view.selected_title.text.contains(tr("location_study.render_stage.text").strip_edges()), "the cheapest lead chamber site")
	check(view.recovery_note.text == view.lead_prediction.text, "the breakdown's estimate")
	check(not view.flow_details.text.is_empty(), "freight lines")
	check(view.energy.text.is_empty(), "no energy ledger for the lead chamber")
	clean(view, "recorded lead chamber")
	await shot("location-recorded")
	# 3. Build: the confirmation states the product, the design and the estimate.
	view.capacity_factor = 0.25
	var quote: Dictionary = view.request_construction()
	if not check(quote.get("ok", false), "lead chamber quote " + JSON.stringify(quote.get("error", {}))): return
	check(quote.get("method_code") == "lead_chamber" and quote.get("prediction", {}).get("status") == "estimate", "the quote carries the records' estimate")
	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null, "construction confirmation"): return
	await settle()
	var message := visible_text(dialog)
	check(message.contains(view.lead_product.text), "confirmation: product")
	check(message.contains(tr("sulfuric_panel.source") + "：" + tr("sulfuric_panel.source_sulfur")), "confirmation: sulfur source")
	check(message.contains(tr("sulfuric_panel.glover") + "：" + tr("sulfuric_panel.tower_unused")), "confirmation: no Glover tower")
	check(message.contains(view.lead_prediction.text), "confirmation: the estimate")
	var scale_head: String = (tr("location_study.request_construction.lead_chamber_scale") % ["0.25", "x"]).get_slice("（", 0)
	check(message.contains(scale_head), "confirmation: the sulfur rating " + scale_head)
	check(message.contains((tr("location_study.construction_text.text") % [tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER"), 0.0, 0.0, "", ""]).get_slice("、", 0)), "confirmation: the lead-chamber works sentence")
	clean(dialog, "construction confirmation")
	await shot("construction")
	var funds := int(sandbox.state().funds)
	dialog.confirmed.emit()
	check(view.status.text == tr("location_study.request_construction.status_text") % [tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER"), int(quote.start_day)], "built: " + view.status.text)
	await settle()
	check(int(sandbox.state().funds) < funds, "construction paid")
	works_site = int(best)
	# Before the works has acid, a sulfate works buys it from the merchant.
	var soda: Dictionary = sandbox.quote_factory_conditions(works_site, "leblanc", notes.ensure_recovery().get_state().default_conditions, 0.25)
	if check(soda.get("ok", false), "sulfate works quote"):
		check(str(soda.get("acid_supply", {}).get("kind", "")) == "merchant", "no own acid yet: the merchant's " + JSON.stringify(soda.get("acid_supply")))
	check(Inventory.acid_supply_text({"kind": "merchant", "silver_per_kg": 6.0}, region.city_name()) == tr("factory_operation.acid_supply.merchant") % [region.city_name(), "6"], "acid source line: the city merchant at 6 silver/kg")
	check(Inventory.acid_supply_text({"kind": "depot"}, region.city_name()) == tr("factory_operation.acid_supply.depot"), "acid source line: acid from other regions")
	check(Inventory.acid_supply_text(null, region.city_name()).is_empty(), "no line for a works without acid")

## 2. The works' acid in the warehouse, sold at the city's market.
func works_and_warehouse() -> void:
	check(sandbox.advance_days(4).get("ok", false), "the works runs four days")
	var state: Dictionary = sandbox.regional_state()
	var works: Dictionary = {}
	for factory: Dictionary in state.get("factories", []):
		if factory.get("method_code") == "lead_chamber": works = factory
	if not check(not works.is_empty(), "the lead chamber is listed"): return
	await screen("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	inventory.select_factory(int(works.id))
	await settle()
	var rows := visible_text(inventory.factory_rows)
	check(rows.contains(tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER")), "the factory row names the lead chamber")
	var details := visible_text(inventory.factory_details)
	check(details.contains(tr("regional_inventory.nitre")), "feed: nitre: " + details)
	check(Inventory.stream_name({"component": "Fe2O3"}) == tr("regional_inventory.cinder"), "emission: cinder (iron oxide)")
	var acid := inventory.find_child("WarehouseAcid", true, false) as Label
	var lot: Dictionary = {}
	for row: Dictionary in sandbox.regional_state().get("warehouse", []):
		if row.get("component") == "H2SO4": lot = row
	if not check(acid != null and not lot.is_empty(), "the warehouse holds the works' acid"): return
	check(acid.text.begins_with(Inventory.acid_text(float(lot.h2so4_mass_fraction))) and acid.text.begins_with(tr("regional_inventory.acid").get_slice("%s", 0)), "warehouse acid row: " + acid.text)
	clean(inventory, "warehouse")
	await scroll_to(acid)
	await shot("warehouse-acid")
	# The sulfate works now takes the region's own acid (warehouse first).
	var soda: Dictionary = sandbox.quote_factory_conditions(works_site, "leblanc", notes.ensure_recovery().get_state().default_conditions, 0.25)
	if check(soda.get("ok", false), "sulfate works quote with own acid"):
		check(str(soda.get("acid_supply", {}).get("kind", "")) == "warehouse", "a sulfate works takes the warehouse acid: " + JSON.stringify(soda.get("acid_supply")))
		check(Inventory.acid_supply_text(soda.acid_supply, region.city_name()) == tr("factory_operation.acid_supply.warehouse"), "acid source line: the warehouse acid")
	# On the location study's construction confirmation of a sulfate works.
	await screen("location_study")
	var study: Control = current_scene
	View.choose(study.route, "leblanc")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	await settle()
	study.select_candidate(works_site)
	study.capacity_factor = 0.25
	var opened_quote: Dictionary = study.request_construction()
	var confirmation := study.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if check(opened_quote.get("ok", false) and confirmation != null, "sulfate works confirmation"):
		check(confirmation.dialog_text.contains(tr("factory_operation.acid_supply.warehouse")), "the confirmation names the acid source: " + confirmation.dialog_text)
		confirmation.canceled.emit()
	await screen("region_map")
	inventory = current_scene.inventory
	inventory.select_factory(int(works.id))
	await settle()
	# The works' days are prediction bases in the notebook (each once).
	var records := 0
	for record: Dictionary in notes.notebook.get_state().get("records", []):
		for step: Dictionary in record.get("steps", []):
			if step.get("operation", {}).has("RecordLeadChamberFactory"): records += 1
	check(records > 0, "the works' days are in the research notebook (%d)" % records)
	# Sell the acid at the city's market (the existing operation).
	var quote: Dictionary = sandbox.quote_sale("H2SO4", false)
	if not check(quote.get("ok", false), "market quote for the acid " + JSON.stringify(quote.get("error", {}))): return
	var funds := int(sandbox.state().funds)
	var opened: Dictionary = inventory.sell_market("H2SO4")
	var dialog := inventory.find_child("WarehouseSaleConfirmation", true, false) as ConfirmationDialog
	if not check(opened.get("ok", false) and dialog != null, "sale confirmation"): return
	check(dialog.dialog_text.contains(region.city_name()), "sold at the city: " + dialog.dialog_text)
	dialog.confirmed.emit()
	await settle()
	check(inventory.status.text.is_empty(), "the sale is accepted: " + inventory.status.text)
	check(sandbox.advance_days(int(quote.transport_days) + 1).get("ok", false), "the lot arrives")
	var sold := false
	for sale: Dictionary in sandbox.state().get("latest_sales", []):
		if sale.get("component") == "H2SO4": sold = true
	check(sold, "the acid was sold at the market")

## Map: 「空気の二酸化硫黄」「空気の二酸化窒素」 and the legend's references.
func environment_map() -> void:
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("environment")
	var works := Vector2.INF
	for factory: Dictionary in sandbox.regional_state().get("factories", []):
		if factory.get("method_code") == "lead_chamber": works = Vector2(float(factory.x_m), float(factory.z_m))
	for entry in [["air_so2", "region.environment_modes.air_so2", "region_map.environment_text.so2", 40.0], ["air_no2", "region.environment_modes.air_no2", "region_map.environment_text.no2", 25.0]]:
		check(view.environment_buttons.has(entry[0]) and view.environment_buttons[entry[0]].text == tr(entry[1]), "toggle " + tr(entry[1]))
		view.set_environment_mode(entry[0])
		await settle()
		check(view.environment_buttons[entry[0]].button_pressed, "toggle pressed " + entry[0])
		var points: Array = view.map.environment_data.get("points", [])
		var valued := 0
		for point: Dictionary in points:
			if point.get("ug_m3") == null: continue
			valued += 1
			check(float(point.reference_ug_m3) == entry[3], "WHO 2021 24-hour reference %s" % entry[0])
			var text: String = view.map.environment_text(point)
			check(text.begins_with(tr(entry[2]) % [view.map._number(float(point.ug_m3)), "%s µg/m³" % view.map._number(float(point.reference_ug_m3))]), "point text: " + text)
		check(valued > 0, "%s has values near the works (%d)" % [entry[0], valued])
		check(view.legend.text.contains(tr("region_map.environment_note.environment_note")), "legend note")
	# The legend's references: chloride, HCl, and WHO 2021's 24-hour SO2
	# (40 µg/m³) and NO2 (25 µg/m³).
	var note := tr("region_map.environment_note.environment_note")
	check(note.contains("40 µg/m³（WHO 2021") and note.contains("25 µg/m³（WHO 2021") and note.contains(tr("region.environment_modes.air_so2")) and note.contains(tr("region.environment_modes.air_no2")) and note.contains("250 mg/L") and note.contains("20 µg/m³"), "the references of the legend")
	view.set_environment_mode("air_so2")
	# The point of the highest SO2 (downwind of the works).
	var highest: Dictionary = {}
	for point: Dictionary in view.map.environment_data.get("points", []):
		if point.get("ug_m3") != null and (highest.is_empty() or float(point.ug_m3) > float(highest.ug_m3)): highest = point
	check(not highest.is_empty() and float(highest.ug_m3) > 0.0, "SO2 from the works' unconverted gas")
	if not highest.is_empty(): view.select_position(Vector2(float(highest.x_m), float(highest.z_m)))
	elif works.is_finite(): view.select_position(works + Vector2(100, 0))
	await settle()
	clean(view, "map SO2")
	await shot("map-so2")

## 5. The works' record in the research notebook.
func notebook_names() -> void:
	check(View.operation_text({"RecordLeadChamberFactory": {}}) == tr("research_notebook.operation_text.lead_chamber_factory"), "operation name of the works day")
	check(View.instrument_name("factory-lead-chamber-conversion") == tr("sulfuric_panel.instrument_conversion"), "reading name: conversion")
	check(View.instrument_name("factory-lead-chamber-nitre") == tr("sulfuric_panel.instrument_nitre"), "reading name: nitre")
	check(View.instrument_name("lead-chamber-pilot-nox-recovery") == tr("sulfuric_panel.instrument_nox_recovery"), "reading name: NOx recovery")
	check(View.vessel_name("acid-factory-3-day-5") == tr("sulfuric_panel.lead_chamber") and View.vessel_name("region-2-acid-factory-3-day-5") == tr("sulfuric_panel.lead_chamber"), "the works' readout vessel")

## 6. The pilot's absorber recovery establishes the absorber claim.
func pilot_absorber_recovery() -> void:
	await screen("facility")
	panel = load("res://scripts/sulfuric_panel.gd").open(current_scene, "absorber")
	await settle()
	panel.tabs.current_tab = panel.TAB_ABSORBER
	panel.test_design.load_design({"Packed": {"height_m": 2.0}})
	panel.test_blank.button_pressed = false
	check(panel.run_absorber_test().get("ok", false) and panel.record_absorber_test().get("ok", false), "absorber test recorded")
	panel.claim.text = "NOx absorber claim"
	check(panel.create_claim().get("ok", false), "absorber claim")
	# NOTE2c: a prediction within 10 % of the value, around the first reading.
	var first_recovery := 0.0
	for record: Dictionary in notes.notebook.get_state().records:
		for step: Dictionary in record.steps:
			for reading: Dictionary in step.report.get("measurements", []):
				if str(reading.instrument) == "nitrous-test-recovery": first_recovery = float(reading.value) * 100.0
	panel.expected.value = snappedf(first_recovery, 0.1)
	panel.tolerance.value = 5
	check(panel.predict().get("ok", false), "prospective test prediction")
	check(sandbox.advance_days(1).get("ok", false), "next day")
	panel.test_blank.button_pressed = true
	check(panel.run_absorber_test().get("ok", false) and panel.record_absorber_test().get("ok", false), "blank control")
	panel.test_blank.button_pressed = false
	check(panel.run_absorber_test().get("ok", false) and panel.record_absorber_test().get("ok", false), "validation test")
	panel.role.select(1)
	check(panel.link_evidence().get("ok", false), "link the validation")
	check(sandbox.advance_days(1).get("ok", false), "next day")
	check(panel.run_absorber_test().get("ok", false) and panel.record_absorber_test().get("ok", false), "reproduction test")
	panel.role.select(2)
	check(panel.link_evidence().get("ok", false), "link the reproduction")
	check(str(sulfuric().study_state(notes.notebook).stage) == "Reproducible", "absorber claim reproducible")
	# The pilot with the test tower's internals, after its prediction.
	panel.tabs.current_tab = panel.TAB_PILOT
	panel.pilot_nitre.value = 4
	panel.glover.button_pressed = true
	panel.absorber_design.load_design({"Packed": {"height_m": 2.0}})
	panel._design_changed()
	panel.expected.value = 70
	panel.tolerance.value = 30
	check(panel.predict().get("ok", false), "prospective pilot prediction")
	check(panel.run_pilot().get("ok", false), "pilot with the absorber")
	var recovery: Variant = sulfuric().get_state().pilot.get("nox_recovery")
	if not check(recovery is Dictionary, "the pilot reads the absorber's recovery"): return
	var line := tr("sulfuric_panel.result_nox_recovery") % ["%.1f" % (float(recovery.value) * 100.0), Uncertainty.number(float(recovery.standard_uncertainty) * 100.0, 2)]
	check(panel.pilot_result.text.contains(line), "the pilot recovery line: " + panel.pilot_result.text)
	var recorded: Dictionary = panel.record_pilot()
	check(recorded.get("ok", false) and recorded.get("evidence", false), "the pilot recovery is pilot evidence")
	check(str(sulfuric().study_state(notes.notebook).stage) == "IndustrialEstablished", "absorber claim: industrially established")
	clean(panel, "pilot absorber recovery")
	# The left column shows the absorber the pilot ran with.
	await scroll_to(panel.absorber_design)
	await shot("pilot-recovery")
	# Without an absorber the pilot shows no recovery line.
	panel.absorber_design.load_design(null)
	panel._design_changed()
	check(panel.run_pilot().get("ok", false) and not panel.pilot_result.text.contains(tr("sulfuric_panel.instrument_nox_recovery")), "no absorber, no recovery line")
	panel.get_parent().queue_free()
	await settle()

## 7. LOC1 6 章: the actual screen's costs, the recovery precision, the
## operating-limit note.
func actual_location_costs() -> void:
	await screen("location_study")
	var view: Control = current_scene
	View.choose(view.route, "both")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await settle()
	check(view.result.get("economics_available", false) and view.result.scope == "notebook_measurements", "the actual screen compares costs")
	var best: Variant = view.result.after.best_id
	if not check(best != null, "a cheapest site on the actual screen"): return
	view.select_candidate(int(best))
	await settle()
	check(view.selected().has("total_cost_per_t") and view.chart.visible, "the actual screen's breakdown")
	check(view.status.text != view.recovery_value.text, "the status line is the comparison's")
	clean(view, "actual costs")
	await scroll_to(view.selected_total)
	await shot("actual-costs")
	# The operating-limit note (warning colour) on an ammonia-route site.
	var stage: Dictionary = view.result.after.duplicate(true)
	stage.above_operating_limit = true
	stage.recovery_estimate_text = "99.90%（±0.03%）"
	stage.candidates = [{"id": 1, "x_m": 0.0, "z_m": 0.0, "route": "solvay", "total_cost_per_t": 1.0, "cost_groups": {}, "energy_gj_per_t": 0.0, "co2_kg_per_t": 0.0}]
	view.result.after = stage
	view.selected_id = 1
	view._render_stage()
	check(view.limit_note.visible and view.limit_note.theme_type_variation == "WarningLabel" and view.limit_note.text == tr("location_study.render_stage.above_operating_limit"), "the limit note")
	check(view.recovery_note.text == tr("location_study.render_stage.recovery_estimate") % "99.90%（±0.03%）", "the recovery row")
	stage.above_operating_limit = false
	view._render_stage()
	check(not view.limit_note.visible, "no limit note within the limit")
	# The breakdown's recovery has the left column's precision (「±0.02%」).
	var value := tr("RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE")
	check(value.contains("{:.2}%（±{:.2}%）"), "recovery precision: " + value)
