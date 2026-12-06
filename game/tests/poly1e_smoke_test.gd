extends SceneTree
## POLY1e smoke test & screenshot capture (docs/design/pet1-petroleum-polymers.md
## 「POLY1e の質問への答えと文言」):
## - the location comparison of rubber goods at home (the port's rubber with
##   its days) and in the port, and 「この場所にゴム工場を建てる」
## - the build form (the measured cures, the off-standard warning)
## - the works waiting for rubber, the port's order, its day rows and notes
## - the rubber goods and ebonite markets, a sale, an off-standard day and an
##   ebonite day
## - crude rubber sent home by its name, the map's ◐ and legend
## With an output directory argument, saves the `poly1e-*.png` screenshots.
const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
## The sandbox planet (8141): the port and its coal.
const PORT := 2
const PORT_COAL := Vector2(10250, 14750)
const SHOTS := 11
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
		push_error("FAIL: POLY1E " + message)
		print("FAIL: POLY1E " + message)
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
	print("POLY1E capture: ", file_name)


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
		for mine: Dictionary in session.call("mines_in", region.session, PORT).get("mines", []):
			if float(mine.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, PORT, int(mine.mine_id))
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

## The sentences the works' states and days show.
func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["no_crude_rubber", "works.rubber.reason.no_crude_rubber"], ["no_sulfur_road", "works.rubber.reason.no_sulfur_road"], ["no_fuel", "works.reason.no_fuel"], ["no_water", "works.reason.water_short"], ["operating_funds", "factory_operation.reason.operating_funds"]]:
		var lines: Array = panel_script.reason_lines({"kind": "rubber_works", "status": "stopped", "reason": entry[0]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "stopped %s: %s" % [entry[0], str(lines)])
	for entry: Array in [["crude_rubber", "works.nitric.reduced"], ["fuel", "works.nitric.reduced"], ["water", "works.reduced.water"], ["funds", "works.reduced.funds"]]:
		var lines: Array = panel_script.reason_lines({"kind": "rubber_works", "status": "running", "last": {"rubber": {"limit": entry[0], "off_standard_kg": 0.0}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "short day %s: %s" % [entry[0], str(lines)])
	var off: Array = panel_script.reason_lines({"kind": "rubber_works", "status": "running", "last": {"rubber": {"off_standard_kg": 40.0}}}, 0)
	check(off.size() == 1 and str(off[0][0]) == tr("works.rubber.off_standard_cure") and str(off[0][1]) == "WarningLabel", "the off-standard day: " + str(off))
	var study_script: GDScript = load("res://scripts/location_study.gd")
	check(study_script.rubber_unestimated_text({"unestimated_reason": "no_port_route"}) == tr("location_study.rubber.unestimated_port"), "no way from the port")


## A party to the port, a factory site and a coal mine there.
func port_supplies() -> void:
	var session: RefCounted = sandbox.session
	check(sandbox.send_expedition(PORT).get("ok", false), "a party to the port")
	check(W3.finish_expeditions(sandbox, [PORT]), "its report")
	check(sandbox.establish_base(PORT, "factory_site").get("ok", false), "a factory site in the port")
	check(region.set_region(PORT).get("ok", false), "show the port")
	region.refresh_view()
	var survey: Dictionary = region.survey(PORT_COAL)
	if not check(survey.get("ok", false), "survey the port's coal"): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), "until the coal survey arrives")
	region.refresh_view()
	var site: Dictionary = session.call("mine_site_in", region.session, PORT, roundi(PORT_COAL.x), roundi(PORT_COAL.y))
	if not check(site.get("ok", false), "the port's coal deposit"): return
	var mine: Dictionary = session.call("build_mine_in", region.session, PORT, int(site.deposit_id), 4.0)
	if not check(mine.get("ok", false), "build the port's coal mine: " + str(mine.get("error", {}))): return
	check(session.call("set_mine_output_in", region.session, PORT, int(mine.mine_id), "lots").get("ok", false), "coal lots")
	_advance(session, 10)


func comparisons() -> int:
	check(region.set_region(1).get("ok", false), "show region 1")
	var view: Control = await study("rubber_goods")
	var stage: Dictionary = view.result.get(view.stage_key, {})
	if not check(stage.get("best_id") != null, "home compares the rubber works: " + str(stage.get("unestimated_reason"))): return -1
	var shown := visible_text(view)
	check(shown.contains(tr("location_study.build_controls.rubber_goods")) and shown.contains(tr("location_study.rubber.per_t")), "the route and its tonne")
	var home_button := view.find_child("LocationRubberBuild", true, false) as Button
	check(home_button != null and home_button.visible and not home_button.disabled, "home's build button can be pressed")
	check(shown.contains(tr("location_study.rubber.note")) and shown.contains(tr("location_study.build_details.rubber_button")), "the note and the button")
	var transit := int(view.selected().get("transit_days", 0))
	check(transit > 0 and shown.contains(tr("location_study.petroleum.transit_days") % transit), "the port's rubber takes days: %d" % transit)
	check(shown.contains(tr("works.item.crude_rubber")), "its flows name the crude rubber")
	clean(view, "home comparison")
	await shot("poly1e-compare-home.png")
	check(region.set_region(PORT).get("ok", false), "show the port")
	view = await study("rubber_goods")
	stage = view.result.get(view.stage_key, {})
	if not check(stage.get("best_id") != null, "the port compares: " + str(stage.get("unestimated_reason"))): return -1
	shown = visible_text(view)
	check(not shown.contains(tr("location_study.petroleum.transit_days").get_slice("%", 0)), "no days in the port")
	clean(view, "port comparison")
	await shot("poly1e-compare-port.png")
	var button := view.find_child("LocationRubberBuild", true, false) as Button
	if not check(button != null and button.visible and not button.disabled, "the build button can be pressed"): return -1
	button.pressed.emit()
	await settle(10)
	var panel: VBoxContainer = current_scene.works_panel
	if not check(panel != null and str(panel.current_kind()) == "rubber_works", "the rubber works form opens"): return -1
	check(_text_of(panel, "WorksKindNote") == tr("works.rubber.description"), "its description")
	check((panel.rubber.rate as SpinBox).value == 50.0, "the compared size")
	var cure := panel.rubber.cure as OptionButton
	check(cure.item_count == 44, "the 44 measured cures: %d" % cure.item_count)
	var default_text: String = tr("works.rubber.cure_item") % ["10", 130, 180]
	check(cure.get_item_text(cure.selected) == default_text, "the default cure: " + cure.get_item_text(cure.selected))
	var form_text := visible_text(panel)
	check(form_text.contains(tr("works.rubber.rate").get_slice("%", 0).strip_edges()) and form_text.contains(tr("works.rubber.cure")) and form_text.contains(tr("works.rubber.note_cures")), "the form's words")
	check(not (panel.rubber.warning as Label).visible, "no warning at the default")
	check(_choose(cure, "10,135,150"), "an off-standard cure")
	await settle()
	check((panel.rubber.warning as Label).visible and (panel.rubber.warning as Label).text == tr("works.rubber.off_standard_cure"), "the warning")
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	await shot("poly1e-form-off-standard.png")
	check(_choose(cure, "10,130,180"), "back to the default")
	await settle()
	panel.requote()
	await settle()
	check(not panel.quote.is_empty() and int(panel.quote.crew) == 27 and int(panel.quote.construction_silver) == 750000, "the estimate: " + str(panel.quote) + panel.quote_error.text)
	await show_rows(panel, "WorksKind", "WorksQuoteLine2")
	clean(panel, "rubber build form")
	await shot("poly1e-form.png")
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build the rubber works: " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


## Waiting for rubber; the port's order; the day and its rows.
func works_flow(id: int) -> void:
	var session: RefCounted = sandbox.session
	_advance(session, 1)
	var inv: VBoxContainer = await _details(id)
	check(_reasons(inv, id).contains(tr("works.rubber.reason.no_crude_rubber")), "it waits for rubber: " + _reasons(inv, id))
	var row := _text_of(inv, "RubberFeedCrudeRow")
	check(row == tr("works.feed.crude_rubber_row") % "300", "the port's order row: " + row)
	var configure := inv.find_child("RubberFeedConfigure_crude_rubber", true, false) as Button
	if not check(configure != null, "its button"): return
	configure.pressed.emit()
	await settle()
	var dialog := inv.find_child("RubberFeedDialog", true, false) as ConfirmationDialog
	if not check(dialog != null and dialog.visible, "the order window"): return
	(dialog.find_child("RubberFeedRate", true, false) as SpinBox).value = 0.12
	check(dialog.title.contains(tr("works.item.crude_rubber")), "its title: " + dialog.title)
	clean(dialog, "order window")
	await shot("poly1e-order.png")
	dialog.confirmed.emit()
	await settle()
	check(inv.status.text.contains(tr("works.item.crude_rubber")), "the order is told: " + inv.status.text)
	var record := {}
	for _d in range(6):
		_advance(session, 1)
		record = _record(session, id)
		if float(record.get("goods_kg", 0.0)) > 40.0 and record.get("limit") == null: break
	if not check(float(record.get("goods_kg", 0.0)) > 40.0, "it makes rubber goods: " + JSON.stringify(_works_by_id(session, id))): return
	check(absf(float(record.crude_kg) - 50.0) < 0.001 and absf(float(record.loss_kg) - 8.5) < 0.001 and int(record.materials_silver) == 7800, "the day: " + str(record))
	inv = await _details(id)
	for entry: Array in [["WorksRubberSize_%d", "works.rubber.rate"], ["WorksRubberCrude_%d", "works.rubber.crude_line"], ["WorksRubberSulphur_%d", "works.rubber.sulphur_line"], ["WorksRubberCoal_%d", "works.rubber.coal_line"], ["WorksRubberWater_%d", "works.rubber.water_line"], ["WorksRubberLoss_%d", "works.rubber.loss_line"], ["WorksRubberGoods_%d", "works.rubber.goods_line"], ["WorksRubberCure_%d", "works.rubber.vulcanisation_line"], ["WorksRubberMaterials_%d", "works.rubber.materials_line"]]:
		_starts(inv, str(entry[0]) % id, str(entry[1]))
	check(_text_of(inv, "WorksRubberCure_%d" % id) == tr("works.rubber.vulcanisation_line") % ["2.75", "3.03"], "the vulcanisation: " + _text_of(inv, "WorksRubberCure_%d" % id))
	check(_text_of(inv, "WorksRubber_%dNextDay" % id) == tr("works.refinery.method_next_day"), "changes from the next day")
	var notes: Array = ["works.rubber.note_fuel", "works.rubber.note_materials", "works.rubber.note_provisional"]
	for index in notes.size():
		var named := "WorksNote_%d" % id if index == 0 else "WorksNote_%d_%d" % [id, index]
		check(_text_of(inv, named) == tr(str(notes[index])), "note %d: %s" % [index, _text_of(inv, named)])
	await show_rows(inv, "WorksRubberSize_%d" % id, "WorksRubberApply_%d" % id)
	clean(inv, "rubber works")
	await shot("poly1e-works.png")
	await show_rows(inv, "WorksRubberCrude_%d" % id, "WorksNote_%d_2" % id)
	await shot("poly1e-works-rows.png")


## The markets and a sale of the rubber goods.
func market_flow(id: int) -> void:
	var session: RefCounted = sandbox.session
	var inv: VBoxContainer = await _details(id)
	var sell := inv.find_child("WarehouseSell_rubber_goods", true, false) as Button
	check(sell != null, "rubber goods sell")
	check(inv.find_child("WarehouseSell_crude_rubber", true, false) == null, "crude rubber is not sold")
	check(_text_of(inv, "RubberGoodsIncumbentsTitle") == tr("regional_inventory.rubber_goods_market.incumbents_title"), "the goods market")
	check(_text_of(inv, "RubberGoodsMarketNote_own_incumbents") == tr("regional_inventory.rubber_goods_market.note_incumbents"), "its incumbents")
	check(_text_of(inv, "EboniteIncumbentsTitle") == tr("regional_inventory.ebonite_market.incumbents_title"), "the ebonite market")
	check(_text_of(inv, "EboniteMarketNote_own_incumbents") == tr("regional_inventory.ebonite_market.note_incumbents"), "its incumbents")
	await show_rows(inv, "WarehouseWorks_rubber_goods", "EboniteMarketNote_own_incumbents")
	clean(inv, "rubber markets")
	await shot("poly1e-market.png")
	if sell == null: return
	var held := _store_kg(session, "rubber_goods")
	sell.pressed.emit()
	await settle()
	var dialog := inv.find_child("PetroleumSaleConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null and dialog.visible, "the sale window"): return
	check(_text_of(dialog, "PetroleumSaleText").contains(tr("works.item.rubber_goods")), "the market's name: " + _text_of(dialog, "PetroleumSaleText"))
	clean(dialog, "sale window")
	await shot("poly1e-sale.png")
	dialog.confirmed.emit()
	await settle()
	check(_store_kg(session, "rubber_goods") < held - 1.0, "the goods are sold")


## An off-standard cure is dumped with a warning; a hard cure makes ebonite.
func cure_flow(id: int) -> void:
	var session: RefCounted = sandbox.session
	for entry: Array in [["10,135,150", "off_standard_kg"], ["50,138,720", "ebonite_kg"]]:
		var inv: VBoxContainer = await _details(id)
		check(_choose(inv.find_child("WorksRubber_%dCure" % id, true, false) as OptionButton, entry[0]), "choose " + str(entry[0]))
		(inv.find_child("WorksRubberApply_%d" % id, true, false) as Button).pressed.emit()
		await settle()
		var record := {}
		for _d in range(4):
			_advance(session, 1)
			record = _record(session, id)
			if float(record.get(str(entry[1]), 0.0)) > 0.0: break
		check(float(record.get(str(entry[1]), 0.0)) > 0.0, "a day of %s: %s" % [entry[1], str(record)])
		inv = await _details(id)
		if entry[1] == "off_standard_kg":
			check(_reasons(inv, id).contains(tr("works.rubber.off_standard_cure")), "the off-standard warning: " + _reasons(inv, id))
			_starts(inv, "WorksRubberOffStandard_%d" % id, "works.rubber.off_standard_line")
			check(inv.find_child("WorksRubberGoods_%d" % id, true, false) == null, "no goods row")
		else:
			_starts(inv, "WorksRubberEbonite_%d" % id, "works.rubber.ebonite_line")
			check(inv.find_child("WarehouseWorks_ebonite", true, false) != null, "ebonite is stored")
		clean(inv, str(entry[1]))


## Crude rubber sent home through the planet screen, by its name.
func send_flow() -> void:
	var session: RefCounted = sandbox.session
	check(region.set_region(PORT).get("ok", false), "show the port")
	_advance(session, 3)
	await screen("planet")
	var planet_view: Control = current_scene
	var dialog: ConfirmationDialog = planet_view.open_send_dialog(PORT)
	await settle()
	var destination := dialog.find_child("ShipDestination", true, false) as OptionButton
	for index in range(destination.item_count):
		if destination.get_item_id(index) == 1:
			destination.select(index)
			destination.item_selected.emit(index)
	var cargo := dialog.find_child("ShipCargo", true, false) as OptionButton
	var picked := -1
	for index in range(cargo.item_count):
		if str(cargo.get_item_metadata(index).get("cargo", "")) == "crude_rubber":
			picked = index
			cargo.select(index)
			cargo.item_selected.emit(index)
			break
	if not check(picked >= 0, "crude rubber in the cargo"): return
	check(cargo.get_item_text(picked).begins_with(tr("works.item.crude_rubber")), "named " + cargo.get_item_text(picked))
	(dialog.find_child("ShipAmount", true, false) as SpinBox).value = 60.0
	var mode := dialog.find_child("ShipMode", true, false) as OptionButton
	var quote := {}
	for index in range(mode.item_count):
		mode.select(index)
		mode.item_selected.emit(index)
		quote = planet_view.update_quote()
		if quote.get("ok", false): break
	if not check(quote.get("ok", false), "a quote: " + str(quote)): return
	clean(dialog, "send window")
	await shot("poly1e-send.png")
	var sent: Dictionary = planet_view.send_shipment()
	check(sent.get("ok", false), "sent: " + str(sent.get("error", {})))
	dialog.hide()
	await settle()
	_advance(session, int(quote.days))
	check(region.set_region(1).get("ok", false), "show region 1")
	check(absf(_store_kg(session, "crude_rubber") - 60.0) < 0.001, "it arrived: %f kg" % _store_kg(session, "crude_rubber"))


func map_flow() -> void:
	check(region.set_region(PORT).get("ok", false), "show the port's map")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	await settle()
	check(tr("works.legend").ends_with("◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend ends with ◐")
	check(view.legend.text.contains(tr("works.legend")), "the legend is shown")
	check(tr("works.panel.description").contains(tr("works.name.rubber_works")), "the build section names it")
	var font := view.get_theme_default_font()
	check(font.has_char("◐".unicode_at(0)), "the mark is in the font")
	view.select_position(Vector2(8000, 8000))
	await settle()
	clean(view.works_panel, "map")
	await shot("poly1e-map.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d POLY1e screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER POLY1E checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("POLY1E PASS / %d checks" % checks)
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
	port_supplies()
	var id := await comparisons()
	if id >= 0:
		await works_flow(id)
		await market_flow(id)
		await cure_flow(id)
		await send_flow()
		await map_flow()
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	finish()
