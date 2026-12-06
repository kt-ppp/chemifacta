extends SceneTree
## ELEC2d smoke test & screenshot capture:
## - 「動力所」 (a steam engine in region 1 and a water wheel in region 2) and
##   「食塩電解工場」 with its 「さらし粉の室」 built from the map's forms
## - The cells' day rows, the notes, 「陽極を取り替える」 and the map's ☆ / ❖
## - 「さらし粉」「苛性ソーダ」 sales (their strength and NaOH lines) and their
##   markets' incumbents
## - ELEC2d.1: the forms' range refusals and 「陽極の取り替え」 in the costs
## - 「苛性ソーダ（食塩の電気分解）」 location comparison (「蒸気」「水車」) and
##   「この場所に食塩電解工場を建てる」
## With an output directory argument, saves the `elec2d-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const SHOTS := 11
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
		printerr("FAIL: ELEC2D " + message)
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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "location_study.", "chlor_alkali", "power_house", "caustic_", "bleaching_powder", "water_wheel", "single_exhaust", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ELEC2D capture: ", file_name)


func scroll_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		(scroll as ScrollContainer).ensure_control_visible(control)
	await settle()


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
	check(shown.begins_with(tr(key).get_slice("%s", 0)) and not shown.is_empty(), node_name + " shown: " + shown)


func _works_by_id(session: RefCounted, reg: int, works_id: int) -> Dictionary:
	var read: Dictionary = session.call("works_in", region.session, reg)
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == works_id:
			return w
	return {}


func _advance(session: RefCounted, days: int) -> void:
	for _d in range(days):
		for reg in [1]:
			for mine: Dictionary in session.call("mines_in", region.session, reg).get("mines", []):
				if float(mine.get("yard_t", 0.0)) > 0.0:
					session.call("move_mine_yard_in", region.session, reg, int(mine.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance a day")


## Build on the map from the form: select the point and kind, set the inputs.
func _build_on_map(at: Vector2, kind: String, inputs: Callable) -> int:
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	map_view.select_position(at)
	await settle()
	var panel: VBoxContainer = map_view.works_panel
	check(_choose(panel.kind_choice, kind), kind + " in the kind choice")
	await settle()
	inputs.call(panel)
	panel.requote()
	await settle()
	if not check(not panel.quote.is_empty(), kind + " quoted: " + panel.quote_error.text):
		return -1
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build " + kind + ": " + JSON.stringify(built.get("error", {}))):
		return -1
	return int(built.works_id)


## A land point near `near` where `quote` (a callable of the point) is accepted.
func _land_near(session: RefCounted, reg: int, near: Vector2) -> Vector2:
	for step in range(0, 40):
		for offset: Vector2 in [Vector2(step, 0), Vector2(-step, 0), Vector2(0, step), Vector2(0, -step)]:
			var at := near + offset * 250.0
			var site: Dictionary = session.call("works_site_in", region.session, reg, roundi(at.x), roundi(at.y))
			if site.get("ok", false) and bool(site.get("land", false)):
				return at
	return Vector2.INF


## ELEC2d.1 (design 10 章): each form's own sentence for a value outside it.
func _check_refusals(session: RefCounted) -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	var at := Vector2i(14000, 31250)
	var power: Dictionary = session.call("quote_power_house_in", region.session, 1, at.x, at.y, "single_exhaust", 5, "coal")
	check(panel_script.error_text(power) == tr("works.error.power_range") % ["10", "40"], "power range: " + panel_script.error_text(power))
	var many: Dictionary = session.call("quote_chlor_alkali_in", region.session, 1, at.x, at.y, 0, "magnetite", 1.5, "liquor")
	check(panel_script.error_text(many) == tr("works.error.cells_range") % [1, 1000], "cells range: " + panel_script.error_text(many))
	var strong: Dictionary = session.call("quote_chlor_alkali_in", region.session, 1, at.x, at.y, 27, "magnetite", 2.5, "liquor")
	check(panel_script.error_text(strong) == tr("works.error.draw_range"), "draw range: " + panel_script.error_text(strong))
	check(panel_script.error_text({"ok": false, "error": {"kind": "works", "code": "no_head"}}) == tr("works.power.error.no_head"), "no head sentence")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d ELEC2d screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER ELEC2D checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("ELEC2D PASS")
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
	var session: RefCounted = sandbox.session

	# Region 2 for the water wheel later; region 1's sources surveyed, with a
	# saltworks, a coal mine (lots), a limestone mine (lots) and a lime kiln.
	check(sandbox.send_expedition(2).get("ok", false), "expedition R2")
	if not check(W3.finish_expeditions(sandbox, [2]), "R2 expedition arrived"): finish(); return
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "establish R2")
	check(region.set_region(1).get("ok", false), "show R1")
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "R1 survey")
	region.refresh_view()
	# Loaded at run time: the screen's script names the autoloads.
	var conditions: Dictionary = load("res://scripts/location_study.gd").SALTWORKS_TRADITIONAL
	var salt_sites: Dictionary = sandbox.compare_saltworks_sites(conditions)
	if not check(salt_sites.get("ok", false) and not salt_sites.get("sites", []).is_empty(), "saltworks sites"): finish(); return
	var salt_built: Dictionary = sandbox.build_saltworks(int(salt_sites.sites[0].candidate_id), conditions)
	if not check(salt_built.get("ok", false), "build saltworks: " + JSON.stringify(salt_built.get("error", {}))): finish(); return
	var mines := {}
	for source: Dictionary in W3.source_positions(region):
		var read: Dictionary = session.call("mine_site_in", region.session, 1, roundi(source.at.x), roundi(source.at.y))
		if read.get("ok", false) and str(read.get("mineral", "")) in ["limestone", "coal"] and not mines.has(str(read.mineral)):
			var built: Dictionary = session.call("build_mine_in", region.session, 1, int(read.deposit_id), 4.0)
			if built.get("ok", false):
				check(session.call("set_mine_output_in", region.session, 1, int(built.mine_id), "lots").get("ok", false), "mine lots")
				mines[str(read.get("mineral", source.material))] = source.at
	print("ELEC2D mines: ", mines.keys())
	_check_refusals(session)
	var lime_at: Vector2 = mines.get("limestone", Vector2.INF)
	var coal_at: Vector2 = mines.get("coal", Vector2.INF)
	if not check(lime_at != Vector2.INF and coal_at != Vector2.INF, "R1 coal and limestone mines"): finish(); return
	var kiln: Dictionary = session.call("build_lime_kiln_in", region.session, 1, roundi(lime_at.x), roundi(lime_at.y), 1.0, "coal")
	check(kiln.get("ok", false), "build lime kiln: " + JSON.stringify(kiln.get("error", {})))
	_advance(session, 25)

	# The power house and the cells on one cell of the land by the coal.
	var site := _land_near(session, 1, coal_at + Vector2(500, 500))
	if not check(site != Vector2.INF, "a land point by the coal"): finish(); return
	var ph_id: int = await _build_on_map(site, "power_house", func(panel: VBoxContainer):
		_choose(panel.power.engine, "single_exhaust")
		(panel.power.rating as SpinBox).value = 15)
	if ph_id < 0: finish(); return
	var form_panel: VBoxContainer = current_scene.works_panel
	check(_choose(form_panel.kind_choice, "chlor_alkali_works"), "cells in the kind choice")
	await settle()
	(form_panel.cells.count as SpinBox).value = 27
	_choose(form_panel.cells.anode, "magnetite")
	(form_panel.cells.draw as SpinBox).value = 1.5
	_choose(form_panel.cells.finish, "open_pan")
	form_panel.requote()
	await settle()
	await scroll_to(form_panel.build_button)
	clean(form_panel, "cells build form")
	await shot("elec2d-cells-form.png")
	var cells_built: Dictionary = form_panel.build()
	if not check(cells_built.get("ok", false), "build cells: " + JSON.stringify(cells_built.get("error", {}))): finish(); return
	var cells_id := int(cells_built.works_id)

	# The chamber from the details, through its confirmation.
	_advance(session, 1)
	await screen("region_map")
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(cells_id)
	await settle()
	check(visible_text(inv).contains(tr("works.elec.reason.no_chamber")), "no chamber reason shown")
	var attach := inv.find_child("WorksAddChamber_%d" % cells_id, true, false) as Button
	if not check(attach != null, "chamber button"): finish(); return
	await scroll_to(attach)
	attach.pressed.emit()
	await settle()
	var dialog := inv.find_child("WorksChamberConfirmation", true, false) as ConfirmationDialog
	if check(dialog != null and dialog.visible, "chamber confirmation"):
		clean(dialog, "chamber confirmation")
		await shot("elec2d-chamber-confirm.png")
		var floor_refused: Dictionary = session.call("add_bleach_chamber_in", region.session, 1, cells_id, 0)
		var floor_text: String = load("res://scripts/works_panel.gd").error_text(floor_refused)
		check(floor_text == tr("works.error.floor_range") % ["1", "20,000"], "floor range: " + floor_text)
		dialog.confirmed.emit()
		await settle()
	_advance(session, 3)
	await screen("region_map")
	inv = current_scene.inventory
	inv.select_factory(cells_id)
	await settle()
	var cells := _works_by_id(session, 1, cells_id)
	var record: Variant = (cells.get("last", {}) as Dictionary).get("chlor_alkali") if cells.get("last") is Dictionary else null
	check(record is Dictionary and float(record.get("hours", 0.0)) > 1.0, "the cells ran: " + JSON.stringify(cells))
	for row: Array in [["WorksCellsNaoh_%d", "works.elec.naoh_line"], ["WorksCellsBleach_%d", "works.elec.bleach_line"], ["WorksCellsSalt_%d", "works.elec.salt_line"], ["WorksCellsDc_%d", "works.elec.dc_line"], ["WorksCellsEfficiency_%d", "works.elec.efficiency_line"], ["WorksCellsHours_%d", "works.elec.hours_line"], ["WorksCellsAnodeLeft_%d", "works.elec.anode_line"], ["WorksChamberChlorine_%d", "works.chamber.chlorine_line"], ["WorksChamberLime_%d", "works.chamber.quicklime_line"]]:
		_starts(inv, str(row[0]) % cells_id, str(row[1]))
	check(_text_of(inv, "WorksNote_%d" % cells_id) == tr("works.elec.note_hydrogen"), "hydrogen note")
	check(_text_of(inv, "WorksNote_%d_1" % cells_id) == tr("works.elec.note_voltage"), "voltage note")
	var replace := inv.find_child("WorksReplaceAnodes_%d" % cells_id, true, false) as Button
	check(replace != null and not replace.disabled, "anodes can be replaced")
	# The last note first, then back up to the first row: both ends show.
	for row_name: String in ["WorksNote_%d_1" % cells_id, "WorksCellsNaoh_%d" % cells_id]:
		var row_control := inv.find_child(row_name, true, false) as Control
		if row_control != null: await scroll_to(row_control)
	clean(inv, "cells details")
	await shot("elec2d-cells.png")
	replace.pressed.emit()
	await settle()
	check(visible_text(inv).contains(tr("works.elec.replaced").get_slice("%s", 0)), "anodes replaced notice")

	inv.select_factory(ph_id)
	await settle()
	for row: Array in [["WorksPowerDc_%d", "works.power.dc_line"], ["WorksPowerFuelLine_%d", "works.power.fuel_line"], ["WorksPowerWater_%d", "works.power.water_line"], ["WorksPowerExhaust_%d", "works.power.exhaust_line"]]:
		_starts(inv, str(row[0]) % ph_id, str(row[1]))
	check(_text_of(inv, "WorksNote_%d" % ph_id) == tr("works.power.note"), "power house note")
	for row_name: String in ["WorksNote_%d" % ph_id, "WorksPowerDc_%d" % ph_id]:
		var row_control := inv.find_child(row_name, true, false) as Control
		if row_control != null: await scroll_to(row_control)
	clean(inv, "steam power house details")
	await shot("elec2d-power-steam.png")

	# The markets: bleaching powder and caustic soda sales.
	var sell := inv.find_child("WarehouseSell_bleaching_powder", true, false) as Button
	if check(sell != null, "bleaching powder sells"):
		await scroll_to(sell)
		var funds := int(sandbox.state().funds)
		sell.pressed.emit()
		await settle()
		var sale_dialog := inv.find_child("ElecSaleConfirmation", true, false) as ConfirmationDialog
		if check(sale_dialog != null and sale_dialog.visible, "bleach sale dialog"):
			var grade := _text_of(sale_dialog, "ElecSaleGrade")
			check(grade.begins_with(tr("works.elec.sell_bleach_grade").get_slice("%s", 0)) and grade.contains("36 %"), "bleach strength line: " + grade)
			clean(sale_dialog, "bleach sale dialog")
			await shot("elec2d-sell-bleach.png")
			sale_dialog.confirmed.emit()
			await settle()
			check(int(sandbox.state().funds) > funds, "bleach sale pays")
	var caustic_title := inv.find_child("CausticIncumbentsTitle", true, false) as Control
	if check(caustic_title != null, "caustic incumbents"):
		await scroll_to(inv.find_child("CausticMarketNote_note_price", true, false) as Control)
		clean(inv, "markets")
		await shot("elec2d-market.png")
	var sell_caustic := inv.find_child("WarehouseSell_caustic_soda", true, false) as Button
	if check(sell_caustic != null, "caustic soda sells"):
		var funds := int(sandbox.state().funds)
		sell_caustic.pressed.emit()
		await settle()
		var sale_dialog := inv.find_child("ElecSaleConfirmation", true, false) as ConfirmationDialog
		if check(sale_dialog != null and sale_dialog.visible, "caustic sale dialog"):
			check(_text_of(sale_dialog, "ElecSaleGrade") == tr("works.elec.sell_pure_note"), "caustic NaOH line")
			clean(sale_dialog, "caustic sale dialog")
			await shot("elec2d-sell-caustic.png")
			sale_dialog.confirmed.emit()
			await settle()
			check(int(sandbox.state().funds) > funds, "caustic sale pays")

	# The location comparison in region 1 (steam) and region 2 (water).
	await screen("location_study")
	var view: Control = current_scene
	check(_choose(view.route, "caustic_soda"), "caustic soda route")
	await settle()
	view.refresh()
	await settle()
	view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
	await settle()
	var best_steam: Dictionary = view.selected()
	check(best_steam.has("total_cost_per_t"), "steam estimate")
	check(view.recovery_note.text.begins_with(tr("location_study.caustic.note_history")), "historical note: " + view.recovery_note.text)
	check("anodes" in view.chart.keys and tr("location_study.caustic.anodes") in view.chart.names, "anodes apart in the cost rows")
	check(float(best_steam.get("iron_groups", {}).get("anodes", 0.0)) > 0.0, "anode cost shown")
	check(view.notice.text.ends_with(tr("location_study.build_ui.notice_caustic").get_slice("／ ", 2)), "unit notice")
	clean(view, "steam comparison")
	await shot("elec2d-compare-steam.png")
	check(region.set_region(2).get("ok", false), "show R2")
	await screen("location_study")
	view = current_scene
	_choose(view.route, "caustic_soda")
	_choose(view.elec_power, "water")
	await settle()
	view.refresh()
	await settle()
	view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
	await settle()
	var best_water: Dictionary = view.selected()
	check(best_water.has("total_cost_per_t") and best_water.get("head_m") != null, "water estimate with a head")
	check(view.recovery_note.text.contains(tr("location_study.caustic.history_line").get_slice("%s", 0)), "water history figures: " + view.recovery_note.text)
	clean(view, "water comparison")
	await shot("elec2d-compare-water.png")

	# 「この場所に食塩電解工場を建てる」 hands the point to the map; a wheel
	# stands there too.
	var water_at := Vector2(float(best_water.get("x_m", 0.0)), float(best_water.get("z_m", 0.0)))
	var request: Dictionary = view.request_caustic_build()
	check(str(request.get("kind", "")) == "chlor_alkali_works", "build request")
	await settle()
	var map_view: Control = current_scene
	var panel: VBoxContainer = map_view.works_panel
	check(panel.current_kind() == "chlor_alkali_works", "form takes the request")
	var wheel_id: int = await _build_on_map(water_at, "power_house", func(p: VBoxContainer):
		_choose(p.power.engine, "water_wheel")
		(p.power.rating as SpinBox).value = 15)
	if wheel_id >= 0:
		_advance(session, 2)
		await screen("region_map")
		inv = current_scene.inventory
		inv.select_factory(wheel_id)
		await settle()
		_starts(inv, "WorksPowerDc_%d" % wheel_id, "works.power.dc_line")
		_starts(inv, "WorksPowerHead_%d" % wheel_id, "works.power.head_line")
		var head_line := inv.find_child("WorksPowerHead_%d" % wheel_id, true, false) as Control
		if head_line != null: await scroll_to(head_line)
		clean(inv, "water wheel details")
		await shot("elec2d-power-wheel.png")

	# Region 1's map with ☆ and ❖ and the legend.
	check(region.set_region(1).get("ok", false), "back to R1")
	await screen("region_map")
	current_scene.set_mode("resources")
	current_scene.select_position(site)
	await settle()
	check(tr("works.legend").ends_with("❖ " + tr("works.name.chlor_alkali_works") + "　◩ " + tr("works.name.ammonia_works") + "　■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend has ❖ before ◩")
	await shot("elec2d-map.png")

	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of ELEC2D")
	finish()
