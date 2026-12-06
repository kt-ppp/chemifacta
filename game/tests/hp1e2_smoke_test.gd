extends SceneTree
## HP1e-2 smoke test & screenshot capture (docs/design/hp1e-nitric.md
## 「HP1e-2」), all in region 1:
## - 「硝酸工場」 built from the map's form with 「硝石のレトルト」, its stop
##   without nitre, the warehouse's 「硝石（都市の商人から買う）」 and its window,
##   and the retort's day rows and notes
## - the warehouse's nitric acid sale and 「在来の生産者（硝酸）」
## - 「アンモニアの酸化」 beside an ammonia works: its stop without liquid
##   ammonia, its day rows and 「網を入れ替える」
## - a lead chamber's 「窒素の酸化物」 with 「アンモニアの酸化ガス」
## - 「硝酸（硝石のレトルト）」「硝酸（アンモニアの酸化）」 location comparisons
##   and 「この場所に硝酸工場を建てる」
## - the map's ■ and legend
## With an output directory argument, saves the `hp1e2-*.png` screenshots.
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
		printerr("FAIL: HP1E2 " + message)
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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "location_study.", "factory_operation.", "nitric_", "nitre_", "no_warehouse", "gauze_", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("HP1E2 capture: ", file_name)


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


func _record(session: RefCounted, works_id: int) -> Dictionary:
	var last: Variant = _works_by_id(session, works_id).get("last")
	var found: Variant = (last as Dictionary).get("nitric") if last is Dictionary else null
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


## A works' reason lines in the inventory's list.
func _reasons(inv: Node, works_id: int) -> String:
	var reasons := inv.find_child("WorksReasons_%d" % works_id, true, false)
	return visible_text(reasons) if reasons != null else ""


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d HP1e-2 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER HP1E2 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("HP1E2 PASS")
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
	if not check(chamber.get("ok", false), "build lead chamber: " + JSON.stringify(chamber.get("error", {}))): finish(); return
	var chamber_id := int(chamber.factory_id)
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

	# 「硝酸工場」 with 「硝石のレトルト」.
	var site := _land_near(session, coal_at + Vector2(500, 500))
	if not check(site != Vector2.INF, "a land point by the coal"): finish(); return
	var form: VBoxContainer = await _open_form(site, "nitric_works")
	check(form.nitric_box.visible and not form.ammonia_box.visible, "nitric form")
	_choose(form.nitric.method, "retort")
	(form.nitric.kg as SpinBox).value = 60
	form.requote()
	await settle()
	check(not form.quote.is_empty(), "retort quoted: " + form.quote_error.text)
	var form_text := visible_text(form)
	for key: String in ["works.nitric.method", "works.nitric.rate", "works.nitric.towers", "works.nitric.water"]:
		check(form_text.contains(tr(key).get_slice("%", 0).strip_edges()), "form label " + key)
	check(form_text.contains(tr("works.nitric.soda_check")), "soda check")
	await show_rows(form, "WorksFormNitric", "WorksQuoteLine2")
	clean(form, "nitric build form")
	await shot("hp1e2-form.png")
	var retort_id: int = await _build(form, "nitric_works", func(_p: VBoxContainer): pass)
	if retort_id < 0: finish(); return
	_advance(session, 1)
	var inv: VBoxContainer = await _details(retort_id)
	check(_reasons(inv, retort_id).contains(tr("works.reason.no_nitre")), "no nitre sentence: " + _reasons(inv, retort_id))

	# 「硝石（都市の商人から買う）」 and its window.
	check(_text_of(inv, "NitreFeedRow") == tr("works.feed.nitre_row"), "nitre row")
	var configure := inv.find_child("NitreFeedConfigure", true, false) as Button
	if check(configure != null, "nitre order button"):
		await show_rows(inv, "NitreFeedRow", "NitreFeedConfigure")
		configure.pressed.emit()
		await settle()
		var dialog := inv.find_child("NitreFeedDialog", true, false) as ConfirmationDialog
		if check(dialog != null and dialog.visible, "nitre window"):
			check(dialog.find_child("NitreFeedAvailable", true, false) == null, "no yearly limit line")
			(dialog.find_child("NitreFeedRate", true, false) as SpinBox).value = 0.1
			await settle()
			clean(dialog, "nitre window")
			await shot("hp1e2-nitre-order.png")
			dialog.confirmed.emit()
			await settle()
			var order: Dictionary = session.call("works_in", region.session, PLANT).get("nitre_order", {})
			check(is_equal_approx(float(order.get("kg_per_day", 0.0)), 100.0), "100 kg a day ordered: " + JSON.stringify(order))

	# The retort's days.
	var record := {}
	for _d in range(15):
		_advance(session, 1)
		record = _record(session, retort_id)
		if float(record.get("nitric_kg", 0.0)) > 1.0 and str(_works_by_id(session, retort_id).get("status", "")) == "running": break
	check(float(record.get("nitric_kg", 0.0)) > 1.0, "the retort ran: " + JSON.stringify(_works_by_id(session, retort_id)))
	inv = await _details(retort_id)
	for row: Array in [["WorksNitricOutput_%d", "works.nitric.output_line"], ["WorksNitricNitre_%d", "works.nitric.nitre_line"], ["WorksNitricAcid_%d", "works.nitric.acid_line"], ["WorksNitricCake_%d", "works.nitric.cake_line"], ["WorksNitricOxides_%d", "works.nitric.oxides_line"], ["WorksNitricFuel_%d", "works.nitric.fuel_line"], ["WorksNitricConcentration_%d", "works.nitric.concentration_line"], ["WorksNitricSize_%d", "works.nitric.rate"]]:
		_starts(inv, str(row[0]) % retort_id, str(row[1]))
	check(inv.find_child("WorksNitricGauze_%d" % retort_id, true, false) == null, "no gauze row for a retort")
	check(inv.find_child("WorksNitricReplaceGauze_%d" % retort_id, true, false) == null, "no gauze button for a retort")
	check(_text_of(inv, "WorksNote_%d" % retort_id) == tr("works.nitric.note_toxic"), "toxicity note")
	check(_text_of(inv, "WorksNote_%d_1" % retort_id) == tr("works.nitric.note_leak"), "leak note")
	check(_text_of(inv, "WorksNitricAcid_%d" % retort_id).begins_with(tr("works.nitric.acid_line").get_slice("%s", 0)), "the chamber acid line: " + _text_of(inv, "WorksNitricAcid_%d" % retort_id))
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for limit: String in ["nitre", "sulfuric_acid", "ammonia", "fuel"]:
		var cut: Array = panel_script.reason_lines({"kind": "nitric_works", "status": "running", "last": {"nitric": {"limit": limit}}}, 0)
		check(cut.size() == 1 and str(cut[0][0]) == tr("works.nitric.reduced"), "reduced day sentence " + limit)
	for entry: Array in [["nitric_works", "nitric"], ["chlor_alkali_works", "chlor_alkali"], ["ammonia_works", "ammonia"]]:
		var short_money: Array = panel_script.reason_lines({"kind": entry[0], "status": "running", "last": {entry[1]: {"limit": "funds"}}}, 0)
		check(short_money.size() == 1 and str(short_money[0][0]) == tr("works.reduced.funds"), entry[0] + " reduced by the funds sentence")
	for entry: Array in [["nitric_works", "nitric"], ["chlor_alkali_works", "chlor_alkali"], ["ammonia_works", "ammonia"]]:
		var wet: Array = panel_script.reason_lines({"kind": entry[0], "status": "running", "last": {entry[1]: {"limit": "water"}}}, 0)
		check(wet.size() == 1 and str(wet[0][0]) == tr("works.reduced.water"), entry[0] + " reduced by the river sentence")
	for kind: String in ["chlor_alkali_works", "ammonia_works", "nitric_works"]:
		var dry: Array = panel_script.reason_lines({"kind": kind, "status": "stopped", "reason": "no_water"}, 0)
		check(dry.size() == 1 and str(dry[0][0]) == tr("works.reason.water_short"), kind + " short water sentence")
	await show_rows(inv, "WorksNitricOutput_%d" % retort_id, "WorksNote_%d_1" % retort_id)
	clean(inv, "retort details")
	await shot("hp1e2-retort.png")

	# The market: the warehouse's nitric acid and its incumbents.
	var hno3_kg := _store_kg(session, "nitric_acid")
	check(hno3_kg > 1.0, "nitric acid stored: %f" % hno3_kg)
	inv = await _details(retort_id)
	var sell := inv.find_child("WarehouseSell_nitric_acid", true, false) as Button
	if check(sell != null, "nitric acid sells"):
		var market_title := inv.find_child("NitricIncumbentsTitle", true, false) as Control
		check(market_title != null and market_title.get_index() > sell.get_index(), "nitric market under the acid")
		check(_text_of(inv, "NitricIncumbentsTitle") == tr("regional_inventory.nitric_market.incumbents_title"), "market title")
		check(_text_of(inv, "NitricMarketNote_note_outside") == tr("regional_inventory.sulfuric_acid_market.note_outside"), "outside note")
		check(_text_of(inv, "NitricMarketPureNote") == tr("works.nitric.pure_note"), "pure basis note in the market")
		await show_rows(inv, "WarehouseWorks_nitric_acid", "NitricMarketNote_note_outside")
		clean(inv, "markets")
		await shot("hp1e2-market.png")
		var funds := int(sandbox.state().funds)
		sell.pressed.emit()
		await settle()
		var dialog := inv.find_child("NitricSaleConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null and dialog.visible, "nitric sale dialog"):
			check(_text_of(dialog, "NitricSaleText").contains(tr("works.item.nitric_acid")), "sale names nitric acid")
			check(_text_of(dialog, "NitricSalePureNote") == tr("works.nitric.pure_note"), "pure basis note on the sale")
			clean(dialog, "nitric sale dialog")
			await shot("hp1e2-sell.png")
			dialog.confirmed.emit()
			await settle()
			check(int(sandbox.state().funds) > funds, "nitric acid sale pays")
	check(session.call("pause_works_in", region.session, PLANT, retort_id).get("ok", false), "pause the retort")

	# 「アンモニアの酸化」 first without liquid ammonia, at the retort's point
	# (its river has the water the power house and the works draw).
	var oxi_site := site
	form = await _open_form(oxi_site, "nitric_works")
	var oxi_id: int = await _build(form, "nitric_works", func(p: VBoxContainer):
		_choose(p.nitric.method, "oxidation")
		(p.nitric.kg as SpinBox).value = 40
		(p.nitric.towers as SpinBox).value = 6)
	if oxi_id < 0: finish(); return
	_advance(session, 1)
	inv = await _details(oxi_id)
	check(_reasons(inv, oxi_id).contains(tr("works.reason.no_liquid_ammonia")), "no liquid ammonia sentence: " + _reasons(inv, oxi_id))

	# The lead chamber's ammonia without liquid ammonia either.
	inv = await _details(chamber_id)
	var nox := inv.find_child("FactoryNoxSource_%d" % chamber_id, true, false) as OptionButton
	if check(nox != null, "the chamber's nitrogen oxides choice"):
		check(str(nox.get_item_metadata(nox.selected)) == "pot", "on the nitre pot")
		check(_choose(nox, "ammonia"), "choose the ammonia")
		await settle()
		_advance(session, 8)
		inv = await _details(chamber_id)
		check(visible_text(inv).contains(tr("works.reason.no_liquid_ammonia")), "chamber waits for ammonia: " + visible_text(inv.factory_rows))

	# An ammonia works in the oxidation works' cell on a salt electrolysis.
	form = await _open_form(oxi_site, "power_house")
	var ph_id: int = await _build(form, "power_house", func(p: VBoxContainer):
		_choose(p.power.engine, "single_exhaust")
		(p.power.rating as SpinBox).value = 40)
	if ph_id < 0: finish(); return
	form = await _open_form(oxi_site, "chlor_alkali_works")
	var cells_id: int = await _build(form, "chlor_alkali_works", func(p: VBoxContainer):
		(p.cells.count as SpinBox).value = 27
		_choose(p.cells.anode, "magnetite")
		(p.cells.draw as SpinBox).value = 1.0
		_choose(p.cells.finish, "liquor"))
	if cells_id < 0: finish(); return
	check(session.call("add_bleach_chamber_in", region.session, PLANT, cells_id, 40).get("ok", false), "chamber floor")
	form = await _open_form(oxi_site, "ammonia_works")
	var nh3_id: int = await _build(form, "ammonia_works", func(p: VBoxContainer):
		(p.ammonia.kg as SpinBox).value = 20
		_choose(p.ammonia.drive, "electric"))
	if nh3_id < 0: finish(); return
	var oxidized := {}
	for _d in range(8):
		_advance(session, 1)
		var day := _record(session, oxi_id)
		if float(day.get("liquid_ammonia_kg", 0.0)) > 0.5 and str(_works_by_id(session, oxi_id).get("status", "")) == "running":
			oxidized = day
			break
	check(not oxidized.is_empty(), "the oxidation works ran: " + JSON.stringify([_works_by_id(session, oxi_id), _works_by_id(session, nh3_id).get("reason"), _works_by_id(session, cells_id).get("reason")]))
	inv = await _details(oxi_id)
	for row: Array in [["WorksNitricOutput_%d", "works.nitric.output_line"], ["WorksNitricAmmonia_%d", "works.nitric.ammonia_line"], ["WorksNitricOxides_%d", "works.nitric.oxides_line"], ["WorksNitricGauze_%d", "works.nitric.gauze_line"]]:
		_starts(inv, str(row[0]) % oxi_id, str(row[1]))
	check(inv.find_child("WorksNitricFuel_%d" % oxi_id, true, false) == null, "no furnace fuel row")
	check(inv.find_child("WorksNote_%d_1" % oxi_id, true, false) == null, "no leak note")
	var replace := inv.find_child("WorksNitricReplaceGauze_%d" % oxi_id, true, false) as Button
	if check(replace != null and not replace.disabled, "the used gauze can be replaced"):
		check(replace.text.begins_with(tr("works.nitric.replace_button").get_slice("%s", 0)), "replace button: " + replace.text)
		var funds := int(sandbox.state().funds)
		replace.pressed.emit()
		await settle()
		check(int(sandbox.state().funds) < funds, "the gauze is paid")
		check(visible_text(inv).contains(tr("works.nitric.replaced").get_slice("%s", 0)), "gauze notice")
		check(int(_works_by_id(session, oxi_id).get("nitric_works", {}).get("gauze_days_left", 0)) == 180, "a new gauze")
		replace = inv.find_child("WorksNitricReplaceGauze_%d" % oxi_id, true, false) as Button
		check(replace != null and replace.disabled, "a new gauze is not replaced")
		await show_rows(inv, "WorksNitricOutput_%d" % oxi_id, "WorksNotice_%d" % oxi_id)
		clean(inv, "oxidation details")
		await shot("hp1e2-oxidation.png")

	# The chamber on the ammonia works' liquid (the nitric works paused).
	check(session.call("pause_works_in", region.session, PLANT, oxi_id).get("ok", false), "pause the oxidation works")
	_advance(session, 6)
	inv = await _details(chamber_id)
	check(_text_of(inv, "FactoryNoxAmmonia_%d" % chamber_id).begins_with(tr("factory_operation.nox.ammonia_line").get_slice("%s", 0)), "ammonia line: " + _text_of(inv, "FactoryNoxAmmonia_%d" % chamber_id))
	var chosen := inv.find_child("FactoryNoxSource_%d" % chamber_id, true, false) as OptionButton
	check(chosen != null and str(chosen.get_item_metadata(chosen.selected)) == "ammonia", "the chamber keeps its choice")
	await show_rows(inv, "FactoryNoxSource_%d" % chamber_id, "FactoryNoxAmmonia_%d" % chamber_id)
	var chamber_text := visible_text(inv.factory_details)
	var nitre_name := tr("works.item.nitre")
	check(not chamber_text.contains(nitre_name + "：") and not chamber_text.contains(tr("regional_inventory.market_item.sulfuric_acid") + "："), "no nitre or pot acid supply line on ammonia: " + chamber_text)
	check(inv.find_child("FactoryMerchantAverage_%d_sulfuric_acid" % chamber_id, true, false) == null, "no pot acid purchase line on ammonia")
	clean(inv, "chamber details")
	await shot("hp1e2-chamber.png")

	# The two location comparisons and the build button.
	for method: String in ["oxidation", "retort"]:
		await screen("location_study")
		var view: Control = current_scene
		check(_choose(view.route, "nitric_" + method), method + " route")
		await settle()
		view.refresh()
		await settle()
		view.select_candidate(view._best_id(view.result.get(view.stage_key, {})))
		await settle()
		var best: Dictionary = view.selected()
		check(best.has("total_cost_per_t"), method + " estimate: " + JSON.stringify(best))
		check(view.energy.text.begins_with(tr("location_study.nitric.per_t")), "unit note: " + view.energy.text)
		check(view.energy.text.contains(tr("works.nitric.method." + method)), "method line: " + view.energy.text)
		check(view.nitric_build_button.visible and view.nitric_build_button.text == tr("location_study.build_details.nitric_button"), "nitric build button")
		clean(view, method + " comparison")
		await shot("hp1e2-compare-%s.png" % method)
		if method == "retort":
			var request: Dictionary = view.request_nitric_build()
			check(str(request.get("kind", "")) == "nitric_works" and str(request.get("method", "")) == "retort", "build request: " + JSON.stringify(request))
			await settle()
			var panel: VBoxContainer = current_scene.works_panel
			check(panel.current_kind() == "nitric_works", "form takes the request")
			check(str(panel.nitric.method.get_item_metadata(panel.nitric.method.selected)) == "retort", "form takes the method")

	# The map's ■ and the legend.
	await screen("region_map")
	current_scene.set_mode("resources")
	current_scene.select_position(site + Vector2(6000, -6000))
	await settle()
	check(tr("works.legend").ends_with("■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend ends with ■ ▤ ▦ ▼ ✚ ◐")
	check(tr("works.panel.description").contains(tr("works.name.nitric_works")), "the build section names the nitric works")
	await shot("hp1e2-map.png")

	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of HP1E2")
	finish()
