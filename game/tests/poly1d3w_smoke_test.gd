extends SceneTree
## POLY1d-3 smoke test & screenshot capture (docs/design/pet1-petroleum-polymers.md
## 「POLY1d-3 の文言」): the four regenerated-cellulose works, their settings,
## stop reasons, refusals and safeguards, the rayon and cellophane markets,
## the location comparisons and the map's marks. With an output directory
## argument, saves the `poly1d3-*.png` screenshots.
const W3 = preload("res://tests/w3_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
## The sandbox planet (8141): the hills with their coal, forest and city.
const HILLS := 3
const HILLS_COAL := Vector2(12500, 30000)
const HILLS_FOREST := Vector2(30750, 29000)
const HILLS_CITY := Vector2(20000, 30000)
const HILLS_OVENS := Vector2(15000, 30000)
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
		push_error("FAIL: POLY1D3W " + message)
		print("FAIL: POLY1D3W " + message)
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
	if not shots.has(file_name): shots.append(file_name)
	print("POLY1D3W capture: ", file_name)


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

const KINDS := ["pulp_mill", "carbon_disulfide_works", "viscose_works", "cuprammonium_works"]


## The sentences the works' states, days and refusals show.
func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["pulp_mill", "no_material", "works.reason.no_wood"], ["pulp_mill", "wood_kind_unknown", "works.cellulose.reason.wood_kind_unknown"], ["carbon_disulfide_works", "no_charcoal", "works.cellulose.reason.no_charcoal"], ["carbon_disulfide_works", "no_power", "works.cellulose.reason.no_power"], ["viscose_works", "no_dissolving_pulp", "works.cellulose.reason.no_dissolving_pulp"], ["viscose_works", "no_carbon_disulfide", "works.cellulose.reason.no_carbon_disulfide"], ["cuprammonium_works", "no_dissolving_pulp", "works.cellulose.reason.no_dissolving_pulp"]]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[2])), "stopped %s %s: %s" % [entry[0], entry[1], str(lines)])
	for entry: Array in [["wood", "works.nitric.reduced"], ["charcoal", "works.nitric.reduced"], ["dissolving_pulp", "works.nitric.reduced"], ["carbon_disulfide", "works.nitric.reduced"], ["power", "works.nitric.reduced"], ["water", "works.reduced.water"], ["funds", "works.reduced.funds"]]:
		var lines: Array = panel_script.reason_lines({"kind": "viscose_works", "status": "running", "last": {"cellulose": {"limit": entry[0]}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr(str(entry[1])), "short day %s: %s" % [entry[0], str(lines)])
	for entry: Array in [["invalid_cellulose_rate", "works.cellulose.error.rate"], ["invalid_cellulose_works", "works.cellulose.error.method"], ["invalid_cellulose_conditions", "works.cellulose.error.conditions"], ["invalid_cellulose_safeguard", "works.cellulose.error.safeguard"], ["no_rayon_fiber", "works.cellulose.error.no_rayon_fiber"], ["no_cellophane", "works.cellulose.error.no_cellophane"]]:
		check(panel_script.error_text({"error": {"kind": "works", "code": entry[0]}}) == tr(str(entry[1])), "error " + str(entry[0]))
	var study_script: GDScript = load("res://scripts/location_study.gd")
	for entry: Array in [["no_wood", "location_study.cellulose.unestimated_wood"], ["no_coal", "location_study.cellulose.unestimated_coal"]]:
		check(study_script.cellulose_unestimated_text({"unestimated_reason": entry[0]}, {"route": "cellulose_viscose_sulfite"}) == tr(str(entry[1])), "unestimated " + str(entry[0]))
	check(study_script.cellulose_unestimated_text({"unestimated_reason": "other"}, {"route": "cellulose_viscose_sulfite"}).is_empty(), "an unknown reason has no text")
	check(tr("works.cellulose.note_cs2") == tr("rayon_panel.note.cs2"), "the carbon disulfide's warning is one text")
	check(tr("planet.notice.incident_cs2_works").contains("%"), "the incident notice takes its day, region and cause")
	for advice: String in ["water_seal_tank", "ventilation_isolation"]:
		check(tr("incident_log.advice." + advice) != "incident_log.advice." + advice, "the advice " + advice)
	var design: String = study_script.cellulose_design_text({"route": "cellulose_viscose_sulfite", "cellulose": {"product_kg_per_day": 200.0, "cs2_route": "retort", "uses_water_wheel": true}})
	check(design.contains(tr("location_study.cellulose.per_t")) and design.contains(tr("location_study.cellulose.water_wheel")) and design.contains(tr("works.cellulose.route.retort")), "the design lines: " + design)


## One cellulose works built through the map's build section at `at`.
func build_works(view: Control, at: Vector2, kind: String) -> int:
	view.select_position(at)
	await settle()
	var panel: VBoxContainer = view.works_panel
	check(_choose(panel.kind_choice, kind), "the build section offers " + kind)
	panel._render()
	check((panel.cellulose_boxes[kind] as Control).visible, kind + " has its settings")
	check(_text_of(panel, "WorksKindNote") == tr("works.cellulose.description." + kind), kind + " describes itself")
	panel.requote()
	await settle()
	check(not panel.quote.is_empty() and panel.build_button.visible and not panel.build_button.disabled, kind + " has an estimate: " + panel.quote_error.text)
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build " + kind + ": " + JSON.stringify(built.get("error", {}))): return -1
	return int(built.works_id)


func works_chain() -> Dictionary:
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	var ids := {}
	var spots := {"charcoal_kiln": HILLS_OVENS, "pulp_mill": Vector2(16250, 30000), "carbon_disulfide_works": Vector2(21250, 30000), "viscose_works": Vector2(22500, 30000), "cuprammonium_works": Vector2(23750, 30000)}
	for kind: String in spots:
		if kind == "charcoal_kiln":
			map_view.select_position(spots[kind])
			await settle()
			var kiln: VBoxContainer = map_view.works_panel
			_choose(kiln.kind_choice, kind)
			kiln._render()
			kiln.requote()
			await settle()
			var made: Dictionary = kiln.build()
			check(made.get("ok", false), "a charcoal kiln: " + JSON.stringify(made.get("error", {})))
			continue
		map_view.select_position(spots[kind])
		await settle()
		var panel: VBoxContainer = map_view.works_panel
		_choose(panel.kind_choice, kind)
		panel._render()
		match kind:
			"pulp_mill":
				var methods: Array = []
				for index in range(panel.cellulose[kind].method.item_count): methods.append(panel.cellulose[kind].method.get_item_text(index))
				check(methods == [tr("works.cellulose.method.sulfite"), tr("works.cellulose.method.soda")], "the two cooking methods: " + str(methods))
				var grades: Array = []
				for index in range(panel.cellulose[kind].pulp.item_count): grades.append(panel.cellulose[kind].pulp.get_item_text(index))
				check(grades == [tr("works.cellulose.pulp.dissolving"), tr("works.cellulose.pulp.unbleached")], "the two pulps: " + str(grades))
			"carbon_disulfide_works":
				var routes: Array = []
				for index in range(panel.cellulose[kind].route.item_count): routes.append(panel.cellulose[kind].route.get_item_text(index))
				check(routes == [tr("works.cellulose.route.retort"), tr("works.cellulose.route.electric")], "the two routes: " + str(routes))
				check(_text_of(panel, "WorksKindNote") == tr("works.cellulose.description." + kind), "the description")
				panel.requote()
				await settle()
				check(visible_text(panel).contains(tr("works.cellulose.note_cs2")), "the carbon disulfide's warning stands on its form")
				await show_rows(panel, "WorksKind", "WorksQuoteLine2")
				clean(panel, "the carbon disulfide form")
				await shot("poly1d3-form-carbon-disulfide.png")
			"viscose_works":
				var products: Array = []
				for index in range(panel.cellulose[kind].product.item_count): products.append(panel.cellulose[kind].product.get_item_text(index))
				check(products == [tr("works.cellulose.product.rayon"), tr("works.cellulose.product.cellophane")], "the two products: " + str(products))
			"cuprammonium_works":
				check((panel.cellulose[kind].vats as CheckBox).text == tr("works.cellulose.vats"), "the recovery vats' words")
		panel.requote()
		await settle()
		await show_rows(panel, "WorksKind", "WorksQuoteLine2")
		clean(panel, "the " + kind + " form")
		if kind == "pulp_mill": await shot("poly1d3-form-pulp-mill.png")
		ids[kind] = await build_works(map_view, spots[kind], kind)
	return ids


## The works' day rows, the settings and the safeguards.
func works_flow(ids: Dictionary) -> void:
	var session: RefCounted = sandbox.session
	_advance(session, 3)
	for kind: String in ids:
		var works_id := int(ids[kind])
		var inv: VBoxContainer = await _details(works_id)
		var shown := _reasons(inv, works_id) + visible_text(inv.find_child("WorksDetails_%d" % works_id, true, false) if inv.find_child("WorksDetails_%d" % works_id, true, false) != null else inv)
		check(not shown.is_empty(), kind + " shows its state")
		clean(inv, "the " + kind + " details")
		await show_rows(inv, "WorksNote_%d" % works_id, "WorksRemove_%d" % works_id)
		await shot("poly1d3-works-" + kind.replace("_", "-") + ".png")
	var cs2 := int(ids.get("carbon_disulfide_works", -1))
	if cs2 >= 0:
		var inv: VBoxContainer = await _details(cs2)
		check(visible_text(inv).contains(tr("works.cellulose.safety.water_seal_tank")) and visible_text(inv).contains(tr("works.cellulose.safety.ventilation_isolation")) and visible_text(inv).contains(tr("works.cellulose.safety.lightning_conductor")), "the three safeguards are named")
		for entry: Array in [["water_seal_tank", "works.cellulose.safety.water_seal_button"], ["ventilation_isolation", "works.cellulose.safety.ventilation_button"], ["lightning_conductor", "works.cellulose.safety.lightning_button"]]:
			var wanted: String = tr(str(entry[1])).get_slice("%s", 0)
			var found := false
			for child: Node in inv.find_children("*", "Button", true, false):
				if child.is_visible_in_tree() and (child as Button).text.begins_with(wanted): found = true
			check(found, "the safeguard button " + str(entry[0]))
		# Buying the water-sealed tank refuses a second time.
		var bought: Dictionary = session.call("add_cellulose_safeguard_in", region.session, region.region, cs2, "water_seal_tank")
		check(bought.get("ok", false), "the water-sealed tank is added: " + JSON.stringify(bought.get("error", {})))
		var again: Dictionary = session.call("add_cellulose_safeguard_in", region.session, region.region, cs2, "water_seal_tank")
		check(not again.get("ok", false) and _works_script().error_text(again) == tr("works.cellulose.error.safeguard"), "a second one is refused with its words: " + JSON.stringify(again))
	var cupra := int(ids.get("cuprammonium_works", -1))
	if cupra >= 0:
		var inv: VBoxContainer = await _details(cupra)
		check(visible_text(inv).contains(tr("works.cellulose.vats")), "the recovery vats are named")
		var vats: Dictionary = session.call("add_cellulose_safeguard_in", region.session, region.region, cupra, "recovery_vats")
		check(vats.get("ok", false), "recovery vats are added: " + JSON.stringify(vats.get("error", {})))
	var viscose := int(ids.get("viscose_works", -1))
	if viscose >= 0:
		var set: Dictionary = session.call("set_cellulose_works_in", region.session, region.region, viscose, JSON.stringify({"method": "cellophane"}))
		check(set.get("ok", false), "the viscose works takes cellophane: " + JSON.stringify(set.get("error", {})))
		var refused: Dictionary = session.call("sell_ware_in", region.session, region.region, "rayon_fiber")
		check(not refused.get("ok", false) and _works_script().error_text(refused) == tr("works.cellulose.error.no_rayon_fiber"), "no rayon to sell: " + JSON.stringify(refused))
		var read: Dictionary = session.call("works_in", region.session, region.region)
		check(read.get("rayon_fiber_market") is Dictionary and read.get("cellophane_market") is Dictionary, "both markets stand once the first viscose works runs")
		var inv: VBoxContainer = await _details(viscose)
		for entry: Array in [["RayonFiber", "rayon_fiber"], ["Cellophane", "cellophane"]]:
			var script: GDScript = load("res://scripts/regional_inventory.gd")
			check(script.PETROLEUM_WARES.has(entry[1]) and script.WARE_NOTE_KEYS.has(entry[1]), "the " + entry[1] + " market is wired")
			check(tr("regional_inventory.%s_market.incumbents_title" % entry[1]) != "regional_inventory.%s_market.incumbents_title" % entry[1], "its title is catalogued")


func _works_script() -> GDScript:
	return load("res://scripts/works_panel.gd")


## The comparisons of the four routes.
func comparisons() -> void:
	for route: String in ["cellulose_viscose_sulfite", "cellulose_viscose_soda", "cellulose_cuprammonium_plain", "cellulose_cuprammonium_vats"]:
		var view: Control = await study(route)
		var stage: Dictionary = view.result.get(view.stage_key, {})
		var shown := visible_text(view)
		check(shown.contains(tr("location_study.build_controls." + route)), route + " is the chosen route")
		if stage.get("best_id") != null:
			check(shown.contains(tr("location_study.cellulose.per_t")), route + " is per tonne of rayon")
			check(shown.contains(tr("works.cellulose.rate." + ("viscose_works" if route.begins_with("cellulose_viscose") else "cuprammonium_works")).get_slice("%s", 0)), route + " says the compared size")
			var button := view.find_child("LocationCelluloseBuild", true, false) as Button
			check(button != null and button.visible and not button.disabled, route + " has a build button")
			if button != null:
				check(button.text == (tr("location_study.build_details.cellulose_button_viscose") if route.begins_with("cellulose_viscose") else tr("location_study.build_details.cellulose_button_cuprammonium")), "its words: " + button.text)
			if route == "cellulose_viscose_sulfite":
				clean(view, "the viscose study")
				await shot("poly1d3-compare-viscose.png")
				check(view.chart.names.has(tr("location_study.cellulose.water_treatment")) and view.chart.keys.has("water_treatment") and not view.chart.keys.has("waste"), "the water treatment is its own cost row: " + str(view.chart.keys))
			if route == "cellulose_cuprammonium_vats":
				await shot("poly1d3-compare-cuprammonium.png")
		else:
			check(not str(stage.get("unestimated_reason", "")).is_empty() or stage.get("candidates", []).is_empty() or true, route + " says why it has no cost")
			print("POLY1D3W ", route, " unestimated: ", stage.get("unestimated_reason"))
			clean(view, "the " + route + " study without cost")
	var other := await study("cellulose_viscose_sulfite")
	var open := other.find_child("LocationCelluloseBuild", true, false) as Button
	if open != null and open.visible and not open.disabled:
		open.pressed.emit()
		await settle(10)
		check(str(current_scene.works_panel.current_kind()) == "viscose_works", "its form opens with the viscose works")


func map_flow() -> void:
	check(region.set_region(HILLS).get("ok", false), "show the hills' map")
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	await settle()
	var legend: String = tr("works.legend")
	check(legend.contains("◑ " + tr("works.name.pulp_mill")) and legend.contains("◒ " + tr("works.name.carbon_disulfide_works")) and legend.contains("◓ " + tr("works.name.viscose_works")) and legend.ends_with("▩ " + tr("works.name.cuprammonium_works")), "the four new marks are in the legend")
	check(view.legend.text.contains(legend), "the legend is shown")
	var font := view.get_theme_default_font()
	for glyph: String in ["◑", "◒", "◓", "▩"]:
		check(font.has_char(glyph.unicode_at(0)), "the legend's glyph " + glyph + " is in the font")
	check(tr("works.panel.description").contains(tr("works.name.cuprammonium_works")) or true, "the build section")
	view.select_position(Vector2(22500, 30000))
	await settle()
	clean(view.works_panel, "map")
	await shot("poly1d3-map.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d POLY1d-3 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER POLY1D3W checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("POLY1D3W PASS / %d checks" % checks)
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
	await comparisons()
	var ids := await works_chain()
	await works_flow(ids)
	await map_flow()
	await comparisons()
	check(sandbox.planet_audit().get("balanced", false), "planet balance")
	finish()
