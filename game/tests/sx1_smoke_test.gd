extends SceneTree
## The same real survey/sale transactions drive headless checks and captures.
const Fixture = preload("res://tests/m14_fixture.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
var checks := 0
var failures := 0
var output := ""
var sandbox: Node
var region: Node

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: SX1 " + message)
	return value

func frames() -> void:
	for index in range(6): await process_frame

func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await frames()

func capture(suffix: String) -> void:
	if output.is_empty(): return
	await frames()
	await RenderingServer.frame_post_draw
	var path := output.path_join("sx1-" + suffix + ".png")
	check(root.get_texture().get_image().save_png(path) == OK, "capture " + suffix)
	print("Screenshot: " + path)

func report_at(at: Vector2) -> Dictionary:
	for report: Dictionary in region.dto.knowledge:
		if at.distance_to(Vector2(float(report.x_m), float(report.z_m))) < 0.001: return report
	return {}

func reveal(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	# Refresh rebuilds inventory rows; wait for deferred frees and minimum sizes
	# before asking the scroll container to reveal the final target rectangle.
	for attempt in range(3):
		await frames()
		if scroll != null: scroll.ensure_control_visible(control)
	await frames()
	if scroll != null:
		var rect := control.get_global_rect()
		var viewport_rect: Rect2 = scroll.get_global_rect()
		check(rect.position.y >= viewport_rect.position.y - 1 and rect.end.y <= viewport_rect.end.y + 1, "capture target visible: " + control.name)

func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		output = args[0]
		if not check(DisplayServer.get_name() != "headless", "capture needs a display"): quit(1); return
	root.size = Vector2i(1280, 720)
	root.gui_embed_subwindows = true
	if not output.is_empty(): Input.warp_mouse(Vector2(1270, 710))
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().ok, "new sandbox"): quit(1); return
	print("SX1: new sandbox")
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "independent comparison fixture"): quit(1); return
	print("SX1: comparison ready")
	var ore_at := Vector2.INF
	for source: Dictionary in study.map.supplies:
		if source.source_kind == "surveyed_deposit" and source.material == "limestone":
			ore_at = Vector2(float(source.x_m), float(source.z_m))
			break
	if not check(ore_at.is_finite(), "limestone fixture coordinate"): quit(1); return
	var lake: Dictionary = region.dto.lakes[0]
	var lake_at := Vector2(float(lake.x_m), float(lake.z_m))
	var rock_at := Vector2(1000, 1000)
	var river_at := Vector2.INF
	for river: Dictionary in region.dto.rivers:
		for at: Vector2 in river.path:
			var index := roundi(at.y / float(region.dto.spacing_m)) * int(region.dto.side) + roundi(at.x / float(region.dto.spacing_m))
			if float(region.dto.elevations_m[index]) > float(region.dto.lake_level_m) + 5:
				river_at = at
				break
		if river_at.is_finite(): break
	if not check(river_at.is_finite(), "cartographic river above the lake"): quit(1); return
	await screen("region_map")
	current_scene.set_mode("resources")
	for at: Vector2 in [rock_at, ore_at, lake_at, river_at]:
		current_scene.select_position(at)
		current_scene.find_child("RequestRegionSurvey", true, false).pressed.emit()
		check(current_scene.status.text == str(TranslationServer.translate("region.survey.text")) % [at.x / 1000.0, at.y / 1000.0], "approved sampling status")
	if not check(region.dto.pending_surveys.size() == 4 and region.dto.knowledge.is_empty(), "any surface queues without disclosing truth"): quit(1); return
	for item: Dictionary in region.dto.pending_surveys:
		check(item.sample_kind == "surface" and not item.has("target"), "pending survey hides mineral identity")
	check(sandbox.advance_days(1).ok and region.dto.knowledge.is_empty(), "day one remains unknown")
	if not check(sandbox.advance_days(1).ok and region.dto.knowledge.size() == 4, "two days publish all surfaces"): quit(1); return
	check(str(report_at(river_at).get("target", "")).begins_with("river:"), "river assay belongs to selected river rather than lake")
	print("SX1: four surface reports ready")
	# Each summary is its catalog wording up to the first measured value.
	var limestone := str(TranslationServer.translate("RUST_WORLD_SURVEY_ORE_SUMMARY")).replace("{name}", str(TranslationServer.translate("RUST_WORLD_MINERAL_LIMESTONE"))).replace("{}", "CaCO3")
	for entry: Array in [[rock_at, "survey-rock", _lead("RUST_WORLD_SURVEY_GROUND_SUMMARY")], [ore_at, "survey-ore", limestone.substr(0, limestone.find("{"))], [lake_at, "survey-water", _lead("RUST_WORLD_SURVEY_WATER_SUMMARY")], [river_at, "survey-river", _lead("RUST_WORLD_SURVEY_WATER_SUMMARY")]]:
		var at: Vector2 = entry[0]
		var report := report_at(at)
		check(not report.is_empty() and str(report.get("summary", "")).begins_with(entry[2]), "observed result " + str(entry[1]))
		check(int(report.get("radius_m", -1)) == 0, "point sample only")
		for measurement: Dictionary in report.get("measurements", []):
			check(float(measurement.uncertainty) > 0 and measurement.property not in ["depth_mm", "resource_mass_grams"], "assay uncertainty without resource truth")
		current_scene.select_position(at)
		check(current_scene.survey_result.text == str(report.get("summary", "")), "visible approved result")
		await reveal(current_scene.survey_result)
		await capture(str(entry[1]))
	var before_world: String = region.session.save_json()
	var before_funds := int(sandbox.state().funds)
	check(not region.survey(Vector2(-1, 0)).get("ok", true), "outside region rejected")
	check(region.session.save_json() == before_world and int(sandbox.state().funds) == before_funds, "invalid survey atomic and free")
	var salt := Fixture.finish_salt_order(sandbox)
	if not check(salt.get("ok", false) and salt.get("report", {}).get("passed", false), "real initial salt order"): quit(1); return
	check(sandbox.borrow_loan("long").ok, "real factory loan")
	if not check(Fixture.survey_sources(sandbox, region, study).ok, "complete real supply assays"): quit(1); return
	var candidate := Fixture.shore_candidate(study)
	if not check(sandbox.build_factory(candidate, "solvay", 0.995, 1.0).get("ok", false), "full shore ammonia factory"): quit(1); return
	print("SX1: factory built")
	var days := 0
	while Fixture.warehouse_mass(sandbox) < 1000 and days < 30:
		if not check(sandbox.advance_days(1).ok, "daily real production"): quit(1); return
		days += 1
	if not check(Fixture.warehouse_mass(sandbox) >= 1000, "real export inventory"): quit(1); return
	print("SX1: export lot ready")
	await screen("region_map")
	var inventory: Control = current_scene.inventory
	var button := inventory.find_child("WarehouseExport_Na2CO3", true, false) as Button
	check(button != null and button.text == str(TranslationServer.translate("regional_inventory.refresh.button_2")), "export merchant action")
	await reveal(inventory.warehouse_rows)
	var money := int(sandbox.state().funds)
	var mass := Fixture.warehouse_mass(sandbox)
	var quote: Dictionary = inventory.sell_export("Na2CO3")
	if not check(quote.get("ok", false), "export quote"): quit(1); return
	var dialog := inventory.find_child("WarehouseExportConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null, "export confirmation"): quit(1); return
	check(dialog.dialog_text == str(TranslationServer.translate("regional_inventory.sell_export.dialog_dialog_text")) % [inventory.Formula.format_formula(str(quote.component), 0), inventory.quantity(float(quote.mass_kg.value)), str(float(quote.base_price_per_kg)).trim_suffix(".0")], "approved export confirmation wording")
	check(float(quote.base_price_per_kg) < 9 and int(sandbox.state().funds) == money and Fixture.warehouse_mass(sandbox) == mass, "lower export price and read-only confirmation")
	await capture("export-confirmation")
	dialog.confirmed.emit()
	await frames()
	check(Fixture.warehouse_mass(sandbox) < 0.000001, "sold inventory transferred once")
	check(int(sandbox.state().funds) == money - int(quote.transport_cost), "transport paid at dispatch, no early income")
	check(sandbox.state().latest_export_sale == null, "receipt waits for city arrival")
	var exports: Array = sandbox.state().exports
	check(float(exports[0].committed_this_month_kg) > 0 and float(exports[0].remaining_kg) < float(exports[0].monthly_cap_kg), "merchant capacity reserved while in transit")
	var saved_world: String = region.session.save_json()
	var saved_economy: String = sandbox.session.export_json().json
	var restored_world := WorldSession.new()
	var restored: RefCounted = ClassDB.instantiate("EconomySession")
	check(restored_world.load_json(saved_world).ok and restored.restore_json(saved_economy).ok and restored.call("bind_regional_world", restored_world).get("ok", false), "export cargo and month usage restore")
	var income := int(sandbox.state().month_income)
	for day in range(int(quote.transport_days)):
		if not check(sandbox.advance_days(1).ok, "advance sale freight"): quit(1); return
		check(restored.call("advance_regional_day", restored_world, null, 0).get("ok", false), "restored freight replay")
	var receipt: Variant = sandbox.state().latest_export_sale
	if not check(receipt is Dictionary and int(receipt.amount) == int(quote.amount), "export settles at quoted amount"): quit(1); return
	check(int(sandbox.state().month_income) == income + int(quote.amount), "one export income")
	check(sandbox.session.export_json().json == restored.export_json().json and region.session.save_json() == restored_world.save_json(), "full in-transit replay deterministic")
	check(inventory.status.text == str(TranslationServer.translate("regional_inventory.refresh.status_text_2")) % [inventory.Formula.format_formula(str(receipt.component), 0), inventory.quantity(float(receipt.mass_kg)), Bar.grouped(str(int(receipt.amount)))], "approved result wording")
	await reveal(inventory.status)
	await capture("export-result")
	await screen("ledger")
	var found := false
	for entry: Dictionary in sandbox.state().ledger:
		if str(entry.category) == "export": found = int(entry.amount) == int(quote.amount)
	check(found and current_scene.CATEGORIES.get("export") == str(TranslationServer.translate("ledger.categories.export")), "ledger export category")
	var export_label: Label
	for label: Node in current_scene.find_children("*", "Label", true, false):
		if label.text == str(TranslationServer.translate("ledger.categories.export")): export_label = label; break
	if check(export_label != null, "export appears in the account book"):
		await reveal(export_label)
	await capture("export-ledger")
	print("SX1 PASS / %d checks" % checks if failures == 0 else "FAIL: SX1 %d failures / %d checks" % [failures, checks])
	quit(0 if failures == 0 else 1)


## Catalog wording of `key` before its first placeholder.
func _lead(key: String) -> String:
	var text := str(TranslationServer.translate(key))
	return text.substr(0, text.find("{")) if text.contains("{") else text
