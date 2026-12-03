extends SceneTree
## FERM1-3 works, crops, markets, location studies, map glyphs & safeguards smoke
## test (docs/design/ferm1-fermentation.md 「FERM1-3 の文言」).
## Saves docs/godot/ferm13-*.png when given an output directory argument.

const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const HILLS := 3
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_CITY := Vector2(20000, 30000)
const SHOTS := 9

var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: FERM13W " + message)
		print("FAIL: FERM13W " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	change_scene_to_file("res://scenes/%s.tscn" % scene)
	await settle(12)


func visible_text(node: Node) -> String:
	var text := ""
	if node is Label or node is Button or node is RichTextLabel:
		if node.is_visible_in_tree():
			text += str(node.text) + "\n"
	if node is OptionButton and node.is_visible_in_tree():
		for i in range(node.item_count):
			text += node.get_item_text(i) + "\n"
	if node is Window and not node.visible:
		return ""
	for child: Node in node.get_children():
		text += visible_text(child)
	return text


func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "works.ferm.", "works.name.", "regional_inventory.", "location_study.", "factory_operation.", "saved_text.", "no_grain", "no_sugar_root", "no_spirit", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("FERM13W capture: ", file_name)


func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		(scroll as ScrollContainer).ensure_control_visible(control)
	await settle()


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


func _store_kg(session: RefCounted, item: String) -> float:
	for entry: Dictionary in session.call("works_in", region.session, region.region).get("store", []):
		if str(entry.item) == item: return float(entry.kg)
	return 0.0


func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for mine: Dictionary in session.call("mines_in", region.session, HILLS).get("mines", []):
			if float(mine.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, HILLS, int(mine.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance a day")


func _details(factory_id: int) -> VBoxContainer:
	await screen("region_map")
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(factory_id)
	await settle()
	return inv


func _reasons(inv: Node, works_id: int) -> String:
	var reasons := inv.find_child("WorksReasons_%d" % works_id, true, false)
	return visible_text(reasons) if reasons != null else ""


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


func hills_setup() -> void:
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(HILLS).get("ok", false), "expedition to hills")
	check(W3.finish_expeditions(sandbox, [HILLS]), "hills surveyed")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "hills factory site")
	check(region.set_region(HILLS).get("ok", false), "show hills")
	region.refresh_view()
	var survey: Dictionary = region.survey(HILLS_COAL)
	if not check(survey.get("ok", false), "survey hills coal"): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), "coal survey arrives")
	region.refresh_view()
	var site: Dictionary = session.call("mine_site_in", region.session, HILLS, roundi(HILLS_COAL.x), roundi(HILLS_COAL.y))
	if not check(site.get("ok", false), "hills coal deposit"): return
	var mine: Dictionary = session.call("build_mine_in", region.session, HILLS, int(site.deposit_id), 4.0)
	if not check(mine.get("ok", false), "build coal mine: " + JSON.stringify(mine.get("error", {}))): return
	check(session.call("set_mine_output_in", region.session, HILLS, int(mine.mine_id), "lots").get("ok", false), "coal lots")
	_advance(session, 4)


func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [
		["starch_sugar_works", "no_grain", "works.ferm.reason.no_grain"],
		["starch_sugar_works", "no_sugar_root", "works.ferm.reason.no_sugar_root"],
		["starch_sugar_works", "no_tuber", "works.ferm.reason.no_tuber"],
		["alcohol_distillery", "no_malt", "works.ferm.reason.no_malt"],
		["alcohol_distillery", "no_dried_starch", "works.ferm.reason.no_dried_starch"],
		["alcohol_distillery", "no_sugar_syrup", "works.ferm.reason.no_sugar_syrup"],
		["vinegar_works", "no_spirit", "works.ferm.reason.no_spirit"],
		["vinegar_works", "methanol_in_spirit", "works.ferm.reason.methanol_in_spirit"],
		["alcohol_distillery", "no_fuel", "works.reason.no_fuel"],
		["alcohol_distillery", "no_water", "works.reason.water_short"],
		["alcohol_distillery", "no_reagent_funds", "works.alizarin.reason.no_reagent_funds"],
		["alcohol_distillery", "no_reagent_road", "works.alizarin.reason.no_reagent_road"],
		["alcohol_distillery", "operating_funds", "factory_operation.reason.operating_funds"],
	]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "stopped %s %s" % [entry[0], entry[1]])
	for entry: Array in [
		["water", "works.reduced.water"],
		["funds", "works.reduced.funds"],
		["reagent_road", "works.ferm.reduced_reagent_road"],
		["grain", "works.nitric.reduced"],
	]:
		var lines: Array = panel_script.reason_lines({"kind": "alcohol_distillery", "status": "running", "last": {"ferm": {"limit": entry[0]}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "short day " + str(entry[0]))
	for entry: Array in [
		["invalid_ferm_rate", "works.ferm.error.rate"],
		["invalid_ferm_works", "works.ferm.error.method"],
		["invalid_ferm_safeguard", "works.ferm.error.safeguard"],
		["no_ethanol", "works.ferm.error.no_ethanol"],
		["no_acetic_acid", "works.ferm.error.no_acetic_acid"],
		["no_pressed_yeast", "works.ferm.error.no_pressed_yeast"],
		["methanol_in_spirit", "works.ferm.error.methanol_in_spirit"],
	]:
		check(panel_script.error_text({"error": {"kind": "works", "code": entry[0]}}) == tr(str(entry[1])), "error " + str(entry[0]))
	var inc_script: GDScript = load("res://scripts/incident_panel.gd")
	check(inc_script._facility_label({"region": 1, "kind": "distillery"}).contains(tr("works.name.alcohol_distillery")), "distillery incident facility label")
	check((tr("planet.notice.incident_distillery") % [5, tr("planet.city.salt_basin"), tr("incident.cause.external_fire")]).contains(tr("works.name.alcohol_distillery")), "distillery notice wording")


func build_works(view: Control, at: Vector2, kind: String, rate_kg: float = -1.0) -> int:
	view.select_position(at)
	await settle()
	var panel: VBoxContainer = view.works_panel
	check(_choose(panel.kind_choice, kind), "build form offers " + kind)
	panel._render()
	if rate_kg > 0.0 and panel._rate_rows.has(kind):
		(panel._rate_rows[kind] as SpinBox).value = rate_kg
	panel.requote()
	await settle()
	check(not panel.quote.is_empty() and panel.build_button.visible and not panel.build_button.disabled, kind + " quoted: " + panel.quote_error.text)
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build " + kind + ": " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


func ferm_chain() -> void:
	var session: RefCounted = sandbox.session
	# 1. Vinegar location study unestimated before distillery exists; ethanol study estimated.
	var view := await study("ferm_acetic")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(stage.get("best_id") == null and str(stage.get("unestimated_reason", "")) == "no_spirit_source", "vinegar unestimated before distillery: " + str(stage.get("unestimated_reason")))
	check(visible_text(view).contains(tr("location_study.ferm.unestimated_acetic")), "unestimated vinegar wording")
	clean(view, "compare-acetic-unestimated")
	await shot("ferm13-compare-acetic-unestimated.png")

	view = await study("ferm_ethanol")
	stage = view.result.get(view.stage_key, {})
	if not check(stage.get("best_id") != null, "ethanol compared: " + str(stage.get("unestimated_reason"))): return
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.build_controls.ferm_ethanol")) and shown.contains(tr("location_study.ferm.per_t_ethanol")), "ethanol route and per-t label")
	var build_btn := view.find_child("LocationFermBuild", true, false) as Button
	if not check(build_btn != null and build_btn.visible and build_btn.text == tr("location_study.build_details.ferm_button_ethanol"), "build distillery button"): return
	clean(view, "compare-ethanol")
	await shot("ferm13-compare-ethanol.png")

	build_btn.pressed.emit()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "alcohol_distillery", "distillery form opened"): return
	check(_text_of(panel, "WorksKindNote") == tr("works.ferm.description.alcohol_distillery"), "distillery description")
	panel.requote()
	await settle()
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	clean(panel, "form-distillery")
	await shot("ferm13-form-distillery.png")
	var built_dist: Dictionary = panel.build()
	if not check(built_dist.get("ok", false), "build distillery: " + JSON.stringify(built_dist)): return
	var dist_id := int(built_dist.works_id)

	var map_view: Control = current_scene
	map_view.set_mode("resources")
	var pre_id := await build_works(map_view, Vector2(21250, 30000), "starch_sugar_works", 500.0)
	var vin_id := await build_works(map_view, Vector2(22500, 30000), "vinegar_works", 100.0)

	# 2. Crop orders, distillery day rows, safeguards, markets & sale.
	_advance(session, 2)
	var inv: VBoxContainer = await _details(dist_id)
	check(_reasons(inv, dist_id).contains(tr("works.ferm.reason.no_grain")), "distillery stopped for grain")
	check(_text_of(inv, "CropOrderTitle") == tr("regional_inventory.crop.title"), "crop order title shown")
	for crop: String in ["grain", "root", "tuber"]:
		check(inv.find_child("CropOrderKg_" + crop, true, false) != null, "crop order input for " + crop)
	clean(inv, "crop-order")
	await show_rows(inv, "CropOrderTitle", "CropToday_tuber")
	await shot("ferm13-crop-order.png")

	inv.crop_order_spins["grain"].value = 4000.0
	(inv.find_child("CropOrderApply_grain", true, false) as Button).pressed.emit()
	await settle()
	check(float(session.call("works_in", region.session, region.region).crop_order.crops[0].order_kg_per_day) == 4000.0, "grain order saved")

	for _d in range(6): _advance(session, 1)
	inv = await _details(dist_id)
	_starts(inv, "WorksFermSize_%d" % dist_id, "works.ferm.rate.alcohol_distillery")
	_starts(inv, "WorksFermFeed_%d" % dist_id, "works.ferm.row.used")
	_starts(inv, "WorksFermStrength_%d" % dist_id, "works.ferm.row.strength")
	_starts(inv, "WorksFermBeerStrength_%d" % dist_id, "works.ferm.row.beer_strength")
	check(inv.find_child("WorksDistilleryBundBtn_%d" % dist_id, true, false) != null, "bund safeguard retrofit button shown")
	check(inv.find_child("WorksDistilleryLightningBtn_%d" % dist_id, true, false) != null, "lightning safeguard retrofit button shown")
	await show_rows(inv, "WorksFermSize_%d" % dist_id, "WorksDistilleryLightningBtn_%d" % dist_id)
	clean(inv, "works-distillery")
	await shot("ferm13-works-distillery.png")

	# Retrofit bund & switch distillery method check.
	check(session.call("add_distillery_bund_in", region.session, HILLS, dist_id).get("ok", false), "install distillery bund")
	check(session.call("set_ferm_works_in", region.session, HILLS, dist_id, "alcohol_distillery", "grain", "acid", "brewing_2_cold").get("ok", false), "update distillery strain preserves bund")
	check(bool(_works_by_id(session, dist_id).ferm_works.bund), "bund preserved after strain change")

	inv = await _details(vin_id)
	_starts(inv, "WorksFermFeed_%d" % vin_id, "works.ferm.row.used")
	await show_rows(inv, "WorksFermSize_%d" % vin_id, "WorksFermWater_%d" % vin_id)
	clean(inv, "works-vinegar")
	await shot("ferm13-works-vinegar.png")

	check(_store_kg(session, "ethanol") > 0.0 and _store_kg(session, "acetic_acid") > 0.0 and _store_kg(session, "pressed_yeast") > 0.0, "ethanol, acetic_acid and pressed_yeast produced")
	check(_text_of(inv, "EthanolIncumbentsTitle") == tr("regional_inventory.ethanol_market.incumbents_title"), "ethanol market shown")
	check(_text_of(inv, "AceticAcidIncumbentsTitle") == tr("regional_inventory.acetic_acid_market.incumbents_title"), "acetic acid market shown")
	check(_text_of(inv, "PressedYeastIncumbentsTitle") == tr("regional_inventory.pressed_yeast_market.incumbents_title"), "pressed yeast market shown")
	await show_rows(inv, "EthanolIncumbentsTitle", "PressedYeastMarketNote_own_incumbents")
	clean(inv, "ferm-markets")
	await shot("ferm13-market.png")

	var sell := inv.find_child("WarehouseSell_ethanol", true, false) as Button
	check(sell != null, "ethanol sell button")
	if sell != null:
		var held := _store_kg(session, "ethanol")
		sell.pressed.emit()
		await settle()
		var dialog := inv.find_child("PetroleumSaleConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null and dialog.visible, "ethanol sale dialog"):
			dialog.confirmed.emit()
			await settle()
			check(_store_kg(session, "ethanol") < held - 0.5, "ethanol sold on market")

	# 3. Vinegar study estimated now that distillery exists.
	view = await study("ferm_acetic")
	stage = view.result.get(view.stage_key, {})
	if check(stage.get("best_id") != null, "vinegar estimated with distillery: " + str(stage.get("unestimated_reason"))):
		check(visible_text(view).contains(tr("location_study.ferm.per_t_acetic")), "acetic per-t shown")
		clean(view, "compare-acetic")
		await shot("ferm13-compare-acetic.png")

	# 4. Map glyphs and legend.
	check(region.set_region(HILLS).get("ok", false), "show hills map")
	await screen("region_map")
	map_view = current_scene
	map_view.set_mode("resources")
	await settle()
	var legend: String = tr("works.legend")
	for glyph: String in ["◧", "◨", "◪"]:
		check(legend.contains(glyph) and map_view.get_theme_default_font().has_char(glyph.unicode_at(0)), "legend has font glyph " + glyph)
	check(map_view.legend.text.contains(legend), "legend visible on map")
	clean(map_view, "map")
	await shot("ferm13-map.png")
	check(pre_id > 0, "pre-treatment works built")


func run() -> void:
	for argument in OS.get_cmdline_user_args():
		if not str(argument).begins_with("-"):
			output = str(argument)
			DirAccess.make_dir_recursive_absolute(output)
			break
	TranslationServer.set_locale("ja")
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	sandbox.background_compute = false
	sandbox.research_time = false
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "loan " + loan)
	sentences()
	hills_setup()
	await ferm_chain()
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d FERM1-3 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER FERM13W checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("FERM13W PASS")
	else: print("FERM13W FAIL")
	quit(0 if failures == 0 else 1)
