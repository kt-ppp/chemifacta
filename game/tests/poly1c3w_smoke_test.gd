extends SceneTree
## POLY1c-3 smoke test & screenshot capture (docs/design/pet1-petroleum-polymers.md
## 「POLY1c-3 の文言」): the six resin works, the location comparisons of the
## wood distillery, the synthetic phenol works and the casein plastic works,
## the milk order, the phenolic resin and casein plastic markets, the day rows
## and the map's marks. With an output directory argument, saves the
## `poly1c3-*.png` screenshots.
const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
## The sandbox planet (8141): the hills with their coal, forest and city.
const HILLS := 3
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_FOREST := Vector2(30750, 29000)
const HILLS_CITY := Vector2(20000, 30000)
const HILLS_OVENS := Vector2(15000, 30000)
const SHOTS := 14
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
		push_error("FAIL: POLY1C3W " + message)
		print("FAIL: POLY1C3W " + message)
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


## No raw key, code or leftover format in any visible text.
func clean(node: Node, where: String) -> void:
	var text := visible_text(node)
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "location_study.", "factory_operation.", "saved_text.", "crude_rubber", "rubber_goods", "off_standard", "no_crude", "no_sulfur", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("POLY1C3W capture: ", file_name)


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


func _record(session: RefCounted, works_id: int) -> Dictionary:
	var last: Variant = _works_by_id(session, works_id).get("last")
	var found: Variant = (last as Dictionary).get("rubber") if last is Dictionary else null
	return found if found is Dictionary else {}


func _store_kg(session: RefCounted, item: String) -> float:
	for entry: Dictionary in session.call("works_in", region.session, region.region).get("store", []):
		if str(entry.item) == item: return float(entry.kg)
	return 0.0


## Days pass; the port's mine moves its yard to the depot.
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


## A works' reason lines in the inventory's list.
func _reasons(inv: Node, works_id: int) -> String:
	var reasons := inv.find_child("WorksReasons_%d" % works_id, true, false)
	return visible_text(reasons) if reasons != null else ""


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

## A party to the hills, a factory site, a coal mine and a logging camp there.
func hills_supplies() -> void:
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(HILLS).get("ok", false), "a party to the hills")
	check(W3.finish_expeditions(sandbox, [HILLS]), "its report")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "a factory site in the hills")
	check(region.set_region(HILLS).get("ok", false), "show the hills")
	region.refresh_view()
	var survey: Dictionary = region.survey(HILLS_COAL)
	if not check(survey.get("ok", false), "survey the hills' coal"): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), "until the coal survey arrives")
	region.refresh_view()
	var site: Dictionary = session.call("mine_site_in", region.session, HILLS, roundi(HILLS_COAL.x), roundi(HILLS_COAL.y))
	if not check(site.get("ok", false), "the hills' coal deposit"): return
	var mine: Dictionary = session.call("build_mine_in", region.session, HILLS, int(site.deposit_id), 4.0)
	if not check(mine.get("ok", false), "build the coal mine: " + str(mine.get("error", {}))): return
	check(session.call("set_mine_output_in", region.session, HILLS, int(mine.mine_id), "lots").get("ok", false), "coal lots")
	_advance(session, 4)
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(HILLS_FOREST)
	await settle()
	var panel: VBoxContainer = view.works_panel
	_choose(panel.kind_choice, "logging_camp")
	panel._render()
	panel.requote()
	await settle()
	var camp: Dictionary = panel.build()
	check(camp.get("ok", false), "a logging camp: " + JSON.stringify(camp.get("error", {})))


const KINDS := ["wood_distillery", "formalin_works", "tar_phenol_works", "synthetic_phenol_works", "phenolic_resin_works", "casein_plastic_works"]


## The sentences the works' states, days and refusals show.
func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["wood_distillery", "no_methanol", "works.resin.reason.no_methanol"], ["formalin_works", "no_methanol", "works.resin.reason.no_methanol"], ["tar_phenol_works", "no_middle_oil", "works.resin.reason.no_middle_oil"], ["synthetic_phenol_works", "no_light_oil", "works.resin.reason.no_light_oil"], ["phenolic_resin_works", "no_phenol", "works.resin.reason.no_phenol"], ["phenolic_resin_works", "no_formalin", "works.resin.reason.no_formalin"], ["casein_plastic_works", "no_skim_milk", "works.resin.reason.no_skim_milk"], ["casein_plastic_works", "no_formalin", "works.resin.reason.no_formalin"], ["phenolic_resin_works", "no_liquid_ammonia", "works.reason.no_liquid_ammonia"], ["wood_distillery", "no_fuel", "works.reason.no_fuel"], ["wood_distillery", "no_water", "works.reason.water_short"], ["synthetic_phenol_works", "no_reagent_funds", "works.alizarin.reason.no_reagent_funds"], ["synthetic_phenol_works", "no_reagent_road", "works.alizarin.reason.no_reagent_road"], ["wood_distillery", "operating_funds", "factory_operation.reason.operating_funds"]]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "stopped %s %s: %s" % [entry[0], entry[1], str(lines)])
	for entry: Array in [["wood", "works.nitric.reduced"], ["methanol", "works.nitric.reduced"], ["phenol", "works.nitric.reduced"], ["skim_milk", "works.nitric.reduced"], ["water", "works.reduced.water"], ["funds", "works.reduced.funds"], ["reagent_funds", "works.reduced.funds"], ["reagent_road", "works.resin.reduced_reagent_road"]]:
		var lines: Array = panel_script.reason_lines({"kind": "formalin_works", "status": "running", "last": {"resin": {"limit": entry[0]}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "short day %s: %s" % [entry[0], str(lines)])
	for entry: Array in [["invalid_resin_rate", "works.resin.error.rate"], ["invalid_resin_works", "works.resin.error.method"], ["no_phenolic_resin", "works.resin.error.no_phenolic_resin"], ["no_casein_plastic", "works.resin.error.no_casein_plastic"]]:
		check(panel_script.error_text({"error": {"kind": "works", "code": entry[0]}}) == tr(str(entry[1])), "error " + str(entry[0]))
	var study_script: GDScript = load("res://scripts/location_study.gd")
	for entry: Array in [["resin_methanol", "no_coal", "location_study.resin.unestimated_coal"], ["resin_methanol", "no_wood", "location_study.resin.unestimated_wood"], ["resin_phenol", "no_tar_source", "location_study.resin.unestimated_tar"], ["resin_casein", "no_formalin_source", "location_study.resin.unestimated_formalin"], ["resin_casein", "no_milk_supply", "location_study.resin.unestimated_milk"]]:
		check(study_script.resin_unestimated_text({"unestimated_reason": entry[1]}, {"route": entry[0]}) == tr(str(entry[2])), "unestimated " + str(entry[1]))
	check(study_script.resin_unestimated_text({"unestimated_reason": "no_road"}, {"route": "resin_methanol"}).is_empty(), "no road keeps the study's own legend")


## One resin works built through the map's build section at `at`.
func build_works(view: Control, at: Vector2, kind: String, rate: float = -1.0) -> int:
	view.select_position(at)
	await settle()
	var panel: VBoxContainer = view.works_panel
	check(_choose(panel.kind_choice, kind), "the build section offers " + kind)
	panel._render()
	if rate > 0.0: (panel._rate_rows[kind] as SpinBox).value = rate
	panel.requote()
	await settle()
	check(not panel.quote.is_empty() and panel.build_button.visible and not panel.build_button.disabled, kind + " has an estimate: " + panel.quote_error.text)
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build " + kind + ": " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


## The comparison of the three routes before the chain exists.
func comparisons_before() -> int:
	var view: Control = await study("resin_phenol")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	check(stage.get("best_id") == null and str(stage.get("unestimated_reason", "")) == "no_tar_source", "phenol has no tar here: " + str(stage.get("unestimated_reason")))
	check(visible_text(view).contains(tr("location_study.resin.unestimated_tar")), "the reason is said")
	clean(view, "the phenol study without tar")
	await shot("poly1c3-compare-phenol-unestimated.png")
	view = await study("resin_casein")
	stage = view.result.get(view.stage_key, {})
	check(stage.get("best_id") == null and str(stage.get("unestimated_reason", "")) == "no_formalin_source", "casein has no formalin here: " + str(stage.get("unestimated_reason")))
	check(visible_text(view).contains(tr("location_study.resin.unestimated_formalin")), "the reason is said")
	clean(view, "the casein study without formalin")
	view = await study("resin_methanol")
	stage = view.result.get(view.stage_key, {})
	if not check(stage.get("best_id") != null, "the hills compare the wood distillery: " + str(stage.get("unestimated_reason"))): return -1
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.build_controls.resin_methanol")) and shown.contains(tr("location_study.resin.per_t_methanol")), "the route and its tonne")
	check(shown.contains(tr("works.resin.rate.wood_distillery").get_slice("%s", 0)), "the compared size is said")
	var button := view.find_child("LocationResinBuild", true, false) as Button
	if not check(button != null and button.visible and not button.disabled, "the build button can be pressed"): return -1
	check(button.text == tr("location_study.build_details.resin_button_methanol"), "its words: " + button.text)
	for other: String in ["LocationRubberBuild"]:
		var found := view.find_child(other, true, false) as Button
		check(found == null or not found.visible, other + " stays hidden")
	clean(view, "the methanol study")
	await shot("poly1c3-compare-methanol.png")
	button.pressed.emit()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "wood_distillery", "the wood distillery form opens"): return -1
	check(is_equal_approx((panel._rate_rows["wood_distillery"] as SpinBox).value, 1.0), "the wood distillery starts at 1 t/day: %s" % str((panel._rate_rows["wood_distillery"] as SpinBox).value))
	check(_text_of(panel, "WorksKindNote") == tr("works.resin.description.wood_distillery"), "its description")
	panel.requote()
	await settle()
	check(not panel.quote.is_empty(), "the estimate: " + panel.quote_error.text)
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	clean(panel, "the wood distillery form")
	await shot("poly1c3-form-wood-distillery.png")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the wood distillery: " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


func works_chain(first: int) -> Dictionary:
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	var ids := {"wood_distillery": first}
	var spots := {"coke_ovens": HILLS_OVENS, "tar_distillery": Vector2(16250, 30000), "formalin_works": Vector2(21250, 30000), "synthetic_phenol_works": Vector2(22500, 30000), "phenolic_resin_works": Vector2(23750, 30000), "casein_plastic_works": Vector2(25000, 30000), "tar_phenol_works": Vector2(26250, 30000)}
	for kind: String in spots:
		if kind == "phenolic_resin_works":
			map_view.select_position(spots[kind])
			await settle()
			var panel: VBoxContainer = map_view.works_panel
			_choose(panel.kind_choice, kind)
			panel._render()
			check(panel.resin_box.visible, "the phenolic resin form has its method and filling")
			var methods: Array = []
			for index in range(panel.resin.method.item_count): methods.append(panel.resin.method.get_item_text(index))
			check(methods == [tr("works.resin.method.resol"), tr("works.resin.method.novolak_hexa")], "the two methods: " + str(methods))
			check((panel.resin.filled as CheckBox).text == tr("works.resin.filled"), "the filling's words")
			panel.requote()
			await settle()
			await show_rows(panel, "WorksKind", "WorksQuoteLine2")
			clean(panel, "the phenolic resin form")
			await shot("poly1c3-form-phenolic-resin.png")
		elif kind != "coke_ovens" and kind != "tar_distillery":
			map_view.select_position(spots[kind])
			await settle()
			var panel: VBoxContainer = map_view.works_panel
			_choose(panel.kind_choice, kind)
			panel._render()
			check(not panel.resin_box.visible, kind + " has no method")
			check(_text_of(panel, "WorksKindNote") == tr("works.resin.description." + kind), kind + " describes itself")
		ids[kind] = await build_works(map_view, spots[kind], kind)
	return ids


## The works' day rows, the milk order and the markets.
func works_flow(ids: Dictionary) -> void:
	var session: RefCounted = sandbox.session
	var casein := int(ids.casein_plastic_works)
	_advance(session, 2)
	var inv: VBoxContainer = await _details(casein)
	check(_reasons(inv, casein).contains(tr("works.resin.reason.no_skim_milk")), "the casein works waits for milk: " + _reasons(inv, casein))
	# The milk order of the region (the works' row names the city).
	var order: Dictionary = session.call("works_in", region.session, region.region).get("milk_order", {})
	check(bool(order.get("started", false)) and float(order.get("daily_cap_kg", 0.0)) > 0.0, "the milk order is open: " + str(order))
	check(inv.find_child("MilkOrderTitle", true, false) != null and _text_of(inv, "MilkOrderTitle") == tr("regional_inventory.milk.title"), "its title")
	check(_text_of(inv, "MilkPrice") == tr("regional_inventory.milk.price") % ("%.2f" % float(order.price_per_kg)), "the price row: " + _text_of(inv, "MilkPrice"))
	check(_text_of(inv, "MilkCap").begins_with(tr("regional_inventory.milk.cap").get_slice("%s", 0)), "the cap row")
	check(_text_of(inv, "MilkToday").begins_with(tr("regional_inventory.milk.today").get_slice("%s", 0)), "today's row")
	var zones := {"hyper_arid": "regional_inventory.milk.climate_hyper_arid", "arid": "regional_inventory.milk.climate_arid", "semi_arid": "regional_inventory.milk.climate_semi_arid", "dry_subhumid": "regional_inventory.milk.climate_dry_subhumid", "humid": "regional_inventory.milk.climate_humid"}
	check(_text_of(inv, "MilkClimate") == tr("regional_inventory.milk.climate") % tr(str(zones[str(order.climate_zone)])), "the climate row: " + _text_of(inv, "MilkClimate"))
	check(inv.milk_order_spin != null and inv.milk_order_spin.value == 0.0, "no standing order yet")
	clean(inv, "the milk order")
	await show_rows(inv, "MilkOrderTitle", "MilkClimate")
	await shot("poly1c3-milk-order.png")
	inv.milk_order_spin.value = 1000.0
	var apply := inv.find_child("MilkOrderApply", true, false) as Button
	check(apply != null, "the order can be set")
	if apply != null: apply.pressed.emit()
	await settle()
	check(float(session.call("works_in", region.session, region.region).milk_order.order_kg_per_day) == 1000.0, "the order is kept")
	for _d in range(10): _advance(session, 1)
	var wood := int(ids.wood_distillery)
	inv = await _details(wood)
	_starts(inv, "WorksResinSize_%d" % wood, "works.resin.rate.wood_distillery")
	check(_text_of(inv, "WorksResinSize_%d" % wood).contains("1"), "the wood distillery is 1 t/day: " + _text_of(inv, "WorksResinSize_%d" % wood))
	_starts(inv, "WorksResinFeed_%d" % wood, "works.resin.row.wood")
	for item: String in ["charcoal", "methanol", "acetic_acid", "wood_tar"]:
		_starts(inv, "WorksResinOut_%s_%d" % [item, wood], "works.resin.row." + item)
	_starts(inv, "WorksResinCoal_%d" % wood, "works.resin.row.coal")
	_starts(inv, "WorksResinWater_%d" % wood, "works.resin.row.water")
	await show_rows(inv, "WorksResinSize_%d" % wood, "WorksResinWater_%d" % wood)
	clean(inv, "the wood distillery")
	await shot("poly1c3-works-wood-distillery.png")
	var formalin := int(ids.formalin_works)
	inv = await _details(formalin)
	_starts(inv, "WorksResinFeed_%d" % formalin, "works.resin.row.methanol")
	_starts(inv, "WorksResinOut_formalin_%d" % formalin, "works.resin.row.formalin")
	_starts(inv, "WorksResinCoal_%d" % formalin, "works.resin.row.coal")
	_starts(inv, "WorksResinWater_%d" % formalin, "works.resin.row.water")
	check(_reasons(inv, formalin).contains(tr("works.nitric.reduced")) or _reasons(inv, formalin).contains(tr("works.reduced.water")), "a short day is said: " + _reasons(inv, formalin))
	var synthetic := int(ids.synthetic_phenol_works)
	inv = await _details(synthetic)
	_starts(inv, "WorksResinFeed_%d" % synthetic, "works.resin.row.benzene")
	_starts(inv, "WorksResinOut_phenol_%d" % synthetic, "works.resin.row.phenol")
	_starts(inv, "WorksResinCoal_%d" % synthetic, "works.resin.row.coal")
	_starts(inv, "WorksResinWater_%d" % synthetic, "works.resin.row.water")
	_starts(inv, "WorksResinSilver_%d" % synthetic, "works.resin.row.merchant_silver")
	check(inv.find_child("WorksResinReagent_sulfuric_acid_%d" % synthetic, true, false) != null, "the merchants' sulfuric acid is a row")
	await show_rows(inv, "WorksResinSize_%d" % synthetic, "WorksResinSilver_%d" % synthetic)
	clean(inv, "the synthetic phenol works")
	await shot("poly1c3-works-synthetic-phenol.png")
	var resin := int(ids.phenolic_resin_works)
	inv = await _details(resin)
	_starts(inv, "WorksResinFeed_%d" % resin, "works.resin.row.phenol")
	_starts(inv, "WorksResinFormalin_%d" % resin, "works.resin.row.formalin")
	_starts(inv, "WorksResinOut_phenolic_resin_%d" % resin, "works.resin.row.phenolic_resin")
	_starts(inv, "WorksResinCoal_%d" % resin, "works.resin.row.coal")
	_starts(inv, "WorksResinWater_%d" % resin, "works.resin.row.water")
	check(_text_of(inv, "WorksResin_%dNextDay" % resin) == tr("works.refinery.method_next_day"), "changes from the next day")
	await show_rows(inv, "WorksResinSize_%d" % resin, "WorksResin_%dNextDay" % resin)
	clean(inv, "the phenolic resin works")
	await shot("poly1c3-works-phenolic-resin.png")
	# The method and the filling, from the next day.
	check(_choose(inv.find_child("WorksResin_%dMethod" % resin, true, false) as OptionButton, "novolak_hexa"), "the two-stage method")
	(inv.find_child("WorksResin_%dFilled" % resin, true, false) as CheckBox).button_pressed = true
	(inv.find_child("WorksResinApply_%d" % resin, true, false) as Button).pressed.emit()
	await settle()
	var state: Dictionary = _works_by_id(session, resin).get("resin_works", {})
	check(str(state.get("method", "")) == "novolak_hexa" and bool(state.get("filled", false)), "the method is kept: " + str(state))
	for _d in range(3): _advance(session, 1)
	check(float(_store_kg(session, "phenolic_resin")) > 0.0, "a resin is stored")
	inv = await _details(casein)
	_starts(inv, "WorksResinFeed_%d" % casein, "works.resin.row.skim_milk")
	var made := _store_kg(session, "casein_plastic")
	check(made > 0.0, "casein plastic is stored: %f kg" % made)
	if made > 0.0: _starts(inv, "WorksResinOut_casein_plastic_%d" % casein, "works.resin.row.casein_plastic")
	_starts(inv, "WorksResinCoal_%d" % casein, "works.resin.row.coal")
	_starts(inv, "WorksResinWater_%d" % casein, "works.resin.row.water")
	await show_rows(inv, "WorksResinSize_%d" % casein, "WorksResinWater_%d" % casein)
	clean(inv, "the casein plastic works")
	await shot("poly1c3-works-casein.png")
	check(_text_of(inv, "MilkLastBuy").begins_with(tr("regional_inventory.milk.result_bought").get_slice("%s", 0)), "the last buy is told: " + _text_of(inv, "MilkLastBuy"))
	# The markets and a sale.
	for entry: Array in [["PhenolicResin", "phenolic_resin"], ["CaseinPlastic", "casein_plastic"]]:
		check(_text_of(inv, entry[0] + "IncumbentsTitle") == tr("regional_inventory.%s_market.incumbents_title" % entry[1]), "the %s market" % entry[1])
		check(_text_of(inv, entry[0] + "MarketNote_own_incumbents") == tr("regional_inventory.%s_market.note_incumbents" % entry[1]), "its incumbents")
		check(inv.find_child("WarehouseSell_" + entry[1], true, false) != null, entry[1] + " sells")
	await show_rows(inv, "PhenolicResinIncumbentsTitle", "CaseinPlasticMarketNote_own_incumbents")
	clean(inv, "the resin markets")
	await shot("poly1c3-market.png")
	var sell := inv.find_child("WarehouseSell_phenolic_resin", true, false) as Button
	var held := _store_kg(session, "phenolic_resin")
	sell.pressed.emit()
	await settle()
	var dialog := inv.find_child("PetroleumSaleConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null and dialog.visible, "the sale window"): return
	check(_text_of(dialog, "PetroleumSaleText").contains(tr("works.item.phenolic_resin")), "the market's name: " + _text_of(dialog, "PetroleumSaleText"))
	clean(dialog, "sale window")
	await shot("poly1c3-sale.png")
	dialog.confirmed.emit()
	await settle()
	check(_store_kg(session, "phenolic_resin") < held - 0.5, "the resin is sold")


## The comparisons with the chain standing.
func comparisons_after() -> void:
	var view: Control = await study("resin_phenol")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	if check(stage.get("best_id") != null, "phenol compares with a tar distillery: " + str(stage.get("unestimated_reason"))):
		var shown := visible_text(view)
		check(shown.contains(tr("location_study.build_controls.resin_phenol")) and shown.contains(tr("location_study.resin.per_t_phenol")), "the route and its tonne")
		var button := view.find_child("LocationResinBuild", true, false) as Button
		check(button != null and button.visible and button.text == tr("location_study.build_details.resin_button_phenol"), "the phenol build button")
		clean(view, "the phenol study")
		await shot("poly1c3-compare-phenol.png")
		button.pressed.emit()
		await settle(10)
		check(str(current_scene.works_panel.current_kind()) == "synthetic_phenol_works", "its form opens")
	view = await study("resin_casein")
	stage = view.result.get(view.stage_key, {})
	if check(stage.get("best_id") != null, "casein compares with formalin and milk: " + str(stage.get("unestimated_reason"))):
		var shown := visible_text(view)
		check(shown.contains(tr("location_study.build_controls.resin_casein")) and shown.contains(tr("location_study.resin.per_t_casein")), "the route and its tonne")
		var button := view.find_child("LocationResinBuild", true, false) as Button
		check(button != null and button.visible and button.text == tr("location_study.build_details.resin_button_casein"), "the casein build button")
		clean(view, "the casein study")
		await shot("poly1c3-compare-casein.png")


func map_flow() -> void:
	check(region.set_region(HILLS).get("ok", false), "show the hills' map")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	await settle()
	var legend: String = tr("works.legend")
	check(legend.contains("◇ " + tr("works.name.wood_distillery")) and legend.contains("◉ " + tr("works.name.formalin_works")) and legend.contains("▨ " + tr("works.name.tar_phenol_works")) and legend.contains("⊗ " + tr("works.name.synthetic_phenol_works")) and legend.contains("▥ " + tr("works.name.phenolic_resin_works")) and legend.contains("⊘ " + tr("works.name.casein_plastic_works")), "the legend names the six marks")
	check(view.legend.text.contains(legend), "the legend is shown")
	var font := view.get_theme_default_font()
	for glyph: String in ["◇", "◉", "▨", "⊗", "▥", "⊘"]:
		check(font.has_char(glyph.unicode_at(0)), "the legend's glyph " + glyph + " is in the font")
	check(tr("works.panel.description").contains(tr("works.name.casein_plastic_works")), "the build section names them")
	view.select_position(Vector2(23750, 30000))
	await settle()
	clean(view.works_panel, "map")
	await shot("poly1c3-map.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d POLY1c-3 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER POLY1C3W checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("POLY1C3W PASS / %d checks" % checks)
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
	await hills_supplies()
	sentences()
	var first := await comparisons_before()
	if first >= 0:
		var ids := await works_chain(first)
		await works_flow(ids)
		await comparisons_after()
		await map_flow()
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	finish()
