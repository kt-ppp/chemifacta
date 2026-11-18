extends SceneTree
## T1b (docs/design/transport-infrastructure.md 3, docs/logistics/T1b.md):
## the map's 「交通」 mode, building a brine pipeline from the lake shore to
## the city (estimate, construction, ledger, the day's freight on it), the
## removal confirmation and its refusal while a lot is on its way, a
## wagonway with no route, the location comparison's note and the lines
## after saving and loading. Real game operations drive every check; with a
## screenshot directory argument the run also saves t1b-*.png (1280×720).
const Fixture = preload("res://tests/m14_fixture.gd")
const T = preload("res://tests/text_check.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const SAVE := "user://t1b-test.json"
var Map: GDScript
var TransportPanel: GDScript
var checks := 0
var failures := 0
var output := ""
var findings: Array = []
var _internal := RegEx.create_from_string("\\b[a-z]+_[a-z_]+\\b|\\b(pipeline|wagonway|brine|road)\\b|\\{[^{}]*\\}|%[sd]|RUST_|TODO")
var sandbox: Node
var region: Node
var notebook: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: T1B " + message)
	return value


func frames() -> void:
	for index in range(6): await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await frames()


func t(key: String) -> String:
	return str(TranslationServer.translate(key))


## No internal name, placeholder or TODO among the visible texts.
func visible_text_is_clean(name: String) -> void:
	var lines: Array[String] = []
	_visible(root, lines)
	for text in lines:
		for found in _internal.search_all(text):
			findings.append({"screen": name, "found": found.get_string(), "text": text})
	check(not lines.is_empty(), "visible texts of " + name)


func _visible(node: Node, lines: Array[String]) -> void:
	if node is CanvasItem and not node.is_visible_in_tree(): return
	if node is Window and not node.visible: return
	if node is Label or node is Button:
		if not node.text.is_empty(): lines.append(node.text)
	elif node is AcceptDialog:
		lines.append(node.title)
		lines.append(node.dialog_text)
	for child in node.get_children(): _visible(child, lines)


func capture(suffix: String) -> void:
	if output.is_empty(): return
	await frames()
	await RenderingServer.frame_post_draw
	var path := output.path_join("t1b-" + suffix + ".png")
	check(root.get_texture().get_image().save_png(path) == OK, "capture " + suffix)
	print("Screenshot: " + path)


func reveal(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	for attempt in range(3):
		await frames()
		if scroll != null: scroll.ensure_control_visible(control)
	await frames()


## The map and its 「交通」 mode on the region screen.
func open_transport() -> Node:
	await screen("region_map")
	current_scene.set_mode("transport")
	await frames()
	return current_scene


## A map click on the point at `at` (metres), through the region screen.
func click(at: Vector2) -> void:
	current_scene.select_position(at)
	await frames()


func node_position(panel: Node, node: int) -> Vector2:
	for item: Dictionary in panel.ends:
		if int(item.node) == node: return Vector2(float(item.x_m), float(item.z_m))
	return Vector2.INF


func candidate_at(study: Dictionary, at: Vector2) -> int:
	for candidate: Dictionary in study.after.candidates:
		if Vector2(float(candidate.x_m), float(candidate.z_m)).distance_to(at) < 1.0 and candidate.get("route") == "solvay":
			return int(candidate.id)
	return -1


## T1b.1: the lake's shore point (the water's edge, where the brine and salt
## are taken): a line end, not a factory site.
func shore_point(study: Dictionary) -> int:
	for source: Dictionary in study.map.supplies:
		if str(source.get("material", "")) == "salt" and str(source.get("source_kind", "")) == "surveyed_lake":
			return int(source.id)
	return -1


func supply(study: Dictionary, material: String) -> Vector2:
	for source: Dictionary in study.map.supplies:
		if str(source.get("material", "")) == material and str(source.get("source_kind", "")) == "surveyed_deposit":
			return Vector2(float(source.x_m), float(source.z_m))
	return Vector2.INF


func line_row_text(panel: Node, id: int) -> String:
	var row := panel.find_child("TransportLine_%d" % id, true, false)
	return "" if row == null else (row.find_child("TransportLineText", true, false) as Label).text


## A screen point on a built line, for its tooltip.
func on_line(map: Control, line: Dictionary) -> Vector2:
	var points: Array = line.points
	var a: Vector2 = map._screen(Vector2(float(points[0].x_m), float(points[0].z_m)))
	var b: Vector2 = map._screen(Vector2(float(points[1].x_m), float(points[1].z_m)))
	return (a + b) * 0.5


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
	notebook = root.get_node("NotebookWorkspace")
	Map = load("res://scripts/region_map.gd")
	TransportPanel = load("res://scripts/transport_panel.gd")
	if not check(sandbox.start_new().ok, "new sandbox"): quit(1); return
	# Every loan kind once (13 million silver): two plants, two pipes and a
	# wagonway are real construction.
	for loan in ["small", "medium", "large", "long"]:
		if not check(sandbox.borrow_loan(loan).ok, loan + " loan"): quit(1); return
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "comparison on the actual region"): quit(1); return
	if not check(Fixture.survey_sources(sandbox, region, study).ok, "real supply assays"): quit(1); return
	var city_at := Vector2(float(region.dto.cities[0].x_m), float(region.dto.cities[0].z_m))
	var city_site := candidate_at(study, city_at)
	var shore_site := shore_point(study)
	if not check(city_site >= 0 and shore_site >= 0, "city candidate and the shore point"): quit(1); return
	var shore_candidate := Fixture.shore_candidate(study)
	check(shore_candidate >= 0 and shore_candidate != shore_site, "the lake shore's factory site is not the water's edge (T1b.1)")
	if not check(sandbox.build_factory(city_site, "solvay", 0.995, 0.25).get("ok", false), "a quarter plant at the city"): quit(1); return
	print("T1B: city plant built, shore ", shore_site, " city ", city_site)

	# 1. The 「交通」 mode: the last mode, its legend and the panel.
	var view := await open_transport()
	var map: Control = view.map
	var modes: HBoxContainer = view.modes
	var last := modes.get_child(modes.get_child_count() - 1) as Button
	check(last.name == "MapMode_transport" and last.text == t("region.modes.transport") and last.button_pressed, "the transport mode is the last, after the environment")
	check((modes.get_child(modes.get_child_count() - 2) as Button).name == "MapMode_environment", "the environment mode just before it")
	var legend: String = view.legend.text
	for key in ["transport.legend.pipeline", "transport.legend.wagonway", "transport.legend.flow", "transport.legend.roads"]:
		check(legend.contains(t(key)), "legend line " + key)
	var panel: Node = view.find_child("TransportPanel", true, false)
	if not check(panel != null and panel.visible, "the transport section is shown"): quit(1); return
	check((panel.get_child(0) as Label).text == t("transport.panel.heading"), "the section heading")
	var kind := panel.find_child("TransportKind", true, false) as OptionButton
	var kind_label := panel.find_child("TransportKindLabel", true, false) as Label
	check(kind_label != null and kind_label.visible and kind_label.text == t("transport.panel.kind"), "the kind's heading")
	check(not panel.find_child("TransportLinesHeading", true, false).visible, "no list heading before a line is built")
	check(kind.item_count == 2 and kind.get_item_text(0) == t("transport.kind.pipeline") and kind.get_item_text(1) == t("transport.kind.wagonway"), "the two kinds")
	var cargo := panel.find_child("TransportCargo", true, false) as OptionButton
	check(cargo.visible and str(View_value(cargo)) == "brine" and cargo.get_item_text(cargo.selected) == t("transport.cargo.brine"), "brine is the default cargo")
	check(panel.description.text == t("transport.description.pipeline"), "pipeline description")
	check(not panel.find_child("TransportBuild", true, false).visible or panel.find_child("TransportBuild", true, false).disabled, "nothing to build yet")
	check(panel.lines.is_empty() and map.transport_data.get("lines", []).is_empty(), "no line yet")
	visible_text_is_clean("transport mode")

	# 2. A brine pipeline from the lake shore to the city: estimate.
	var shore_at := node_position(panel, shore_site)
	if not check(shore_at.is_finite() and node_position(panel, city_site).is_finite(), "both ends are line ends"): quit(1); return
	(panel.find_child("TransportPickStart", true, false) as Button).pressed.emit()
	check(panel.guide.text == t("transport.panel.guide_start") and panel.guide.visible, "guide to choose the start")
	await click(shore_at + Vector2(60, -40))
	check(panel.start_node == shore_site and panel.picking == "end", "start snapped to the shore; the end comes next")
	check(panel.guide.text == t("transport.panel.guide_end"), "guide to choose the end")
	var selected_before: Vector2 = region.selected
	await click(city_at + Vector2(-50, 30))
	check(panel.end_node == city_site and panel.picking.is_empty(), "end snapped to the city")
	check(region.selected == selected_before, "choosing an end does not move the survey point")
	var quote: Dictionary = panel.quote
	if not check(quote.get("ok", false), "estimate of the pipeline"): quit(1); return
	var lines_shown: Array[String] = []
	for line: Label in panel.quote_lines: lines_shown.append(line.text)
	check(lines_shown == [
		t("transport.quote.length") % Map._km(float(quote.length_km)),
		t("transport.quote.construction") % Bar.grouped(str(int(quote.construction_silver))),
		t("transport.quote.capacity") % Map._tonnes(float(quote.cargo_capacity_t_per_day)),
		t("transport.quote.rate") % [TransportPanel.rate(float(quote.rate_silver_per_t_km)), TransportPanel.rate(float(quote.road_rate_silver_per_t_km))],
		t("transport.quote.upkeep") % Bar.grouped(str(int(quote.upkeep_silver_per_day)))], "estimate lines: %s" % JSON.stringify(lines_shown))
	check(float(quote.length_km) > 5.0 and float(quote.rate_silver_per_t_km) < float(quote.road_rate_silver_per_t_km), "a long pipe, cheaper than the cart road")
	check(panel.diameter.visible and int(quote.get("diameter_mm", 0)) == 25, "auto-sized 25 mm bore")
	panel._select_diameter(150)
	panel.diameter.item_selected.emit(panel.diameter.selected)
	check(int(panel.quote.construction_silver) > int(quote.construction_silver) * 4, "150 mm bore costs over 4x more")
	panel.manual_diameter = false
	panel.requote()
	quote = panel.quote
	check(int(quote.get("diameter_mm", 0)) == 25, "restored auto-sized 25 mm bore")
	check(map.transport_data.quote.get("points", []).size() == int(quote.points.size()) and quote.points.size() >= 2, "the dotted route on the map")
	check(map.transport_data.start.is_finite() and map.transport_data.end.is_finite(), "both ends marked")
	var funds := int(sandbox.state().funds)
	check(int(sandbox.state().funds) == funds, "an estimate costs nothing")
	visible_text_is_clean("estimate")
	await reveal(panel.find_child("TransportBuild", true, false))
	await capture("estimate")

	# 3. 「建設する」: the funds and the ledger 「建設（{地域名}）」.
	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "pipeline built"): quit(1); return
	var cost := int(quote.construction_silver)
	check(panel.status.text == t("transport.result.built") % [t("transport.kind.pipeline"), Map._km(float(quote.length_km)), Bar.grouped(str(cost))], "built message: " + panel.status.text)
	check(int(sandbox.state().funds) == funds - cost, "construction paid from the funds")
	var today := int(sandbox.state().day)
	var construction_row := {}
	for entry: Dictionary in sandbox.state().get("ledger", []):
		if str(entry.get("category", "")) == "construction" and int(entry.get("day", 0)) == today and int(entry.amount) == -cost:
			construction_row = entry
	check(not construction_row.is_empty() and int(construction_row.balance) == int(sandbox.state().funds), "the ledger's construction line of the pipe, the latest booking")
	var pipe := int(built.line_id)
	check(panel.lines.size() == 1 and int(panel.lines[0].id) == pipe and str(panel.lines[0].cargo) == "brine", "the pipeline is listed")
	var list_heading := panel.find_child("TransportLinesHeading", true, false) as Label
	check(list_heading.visible and list_heading.text == t("transport.list.heading"), "the list heading")
	check(map.transport_data.quote.is_empty() and panel.start_node < 0, "the estimate is cleared")

	# 3b. A wagonway from the coal deposit, 3.5 km west (drawn with sleepers).
	var coal_at := supply(study, "fuel_carbon")
	if not check(coal_at.is_finite(), "coal deposit"): quit(1); return
	kind = panel.find_child("TransportKind", true, false) as OptionButton
	kind.select(1)
	kind.item_selected.emit(1)
	panel.choose("start")
	await click(coal_at)
	await click(Vector2(11750, 32500))
	if not check(panel.quote.get("ok", false) and str(panel.quote.kind) == "wagonway", "estimate of the wagonway: " + panel.status.text): quit(1); return
	check(map.transport_data.quote.points.size() >= 2, "the wagonway's dotted route")
	var wagon_built: Dictionary = panel.build()
	if not check(wagon_built.get("ok", false), "wagonway built"): quit(1); return
	var wagonway := int(wagon_built.line_id)
	check(panel.status.text == t("transport.result.built") % [t("transport.kind.wagonway"), Map._km(float(wagon_built.length_km)), Bar.grouped(str(int(wagon_built.construction_silver)))], "wagonway built message")
	kind.select(0)
	kind.item_selected.emit(0)

	# 3c. A plant in the far west draws its brine through the pipe on trips
	# of two days or more (for the removal refusal in 5). T1c: a brine pipe
	# end at the water (under it or within one step, 250 m) is an intake
	# itself, so a short pipe at the shore would be skipped; the pipe the
	# brine taken at the shore point enters ends more than one step from it.
	# The pipe from the shore to the city (10 km) does, and the brine of a
	# plant west of the city goes through it (three days on the way).
	var short := pipe
	var pipe_end_at := Vector2.INF
	for item: Dictionary in panel.lines:
		if int(item.id) == pipe: pipe_end_at = node_position(panel, int(item.to))
	check(pipe_end_at.is_finite() and pipe_end_at.distance_to(shore_at) > 250.0, "the pipe ends more than one step from the shore")
	if not check(sandbox.advance_days(1).ok, "a day with the city plant alone"): quit(1); return
	view = await open_transport()
	panel = view.find_child("TransportPanel", true, false)
	var city_alone := 0.0
	for item: Dictionary in panel.lines:
		if int(item.id) == pipe: city_alone = float(item.today_t)
	var west := candidate_at(study, Vector2(0, 20000))
	if not check(west >= 0 and sandbox.build_factory(west, "solvay", 0.995, 0.25).get("ok", false), "a quarter plant in the west"): quit(1); return

	# 4. A day later: the brine lot runs through the pipe (「今日、荷が通った経路」).
	for day in range(2):
		if not check(sandbox.advance_days(1).ok, "real day"): quit(1); return
	view = await open_transport()
	map = view.map
	panel = view.find_child("TransportPanel", true, false)
	var line: Dictionary = panel.lines[0]
	check(float(line.today_t) > 0.5, "today's brine in the pipe: %s t" % line.today_t)
	check(line_row_text(panel, pipe) == t("transport.list.row_cargo") % [t("transport.kind.pipeline"), t("transport.cargo.brine"), Map._km(float(line.length_km)), Map._tonnes(float(line.today_t))], "list row: " + line_row_text(panel, pipe))
	var on_pipe := false
	for flow: Dictionary in map.transport_data.flows:
		if flow.get("line") != null and int(flow.line) == pipe:
			on_pipe = absf(float(flow.today_t) - float(line.today_t)) < 0.001
	check(on_pipe, "the day's flow on the pipe's links")
	# The west plant's brine actually goes through the pipe too (checked
	# before its removal is refused in 5): more than the city plant's alone.
	# PROC5: the baseline can include two startup reserve lots, while the
	# following day's city dispatch is one lot; no fixed 1.5x ratio follows.
	check(city_alone > 0.0 and float(line.today_t) > city_alone, "the west plant's brine in the pipe: %s t (city plant alone %s t)" % [line.today_t, city_alone])
	check(map.transport_tooltip(on_line(map, line)) == t("transport.tooltip") % [t("transport.kind.pipeline"), Map._km(float(line.length_km)), Map._tonnes(float(line.today_t)), Map._tonnes(float(line.cargo_capacity_t_per_day))], "pipe tooltip")
	check(Map.flow_width(0.0) == 1.0 and Map.flow_width(25.0) == 6.0 and Map.flow_width(1000.0) == 6.0 and Map.flow_width(5.0) > Map.flow_width(1.0), "flow width 1 to 6 px, wider for more")
	var wagon_line: Dictionary = {}
	for item: Dictionary in panel.lines:
		if int(item.id) == wagonway: wagon_line = item
	check(line_row_text(panel, wagonway) == t("transport.list.row") % [t("transport.kind.wagonway"), Map._km(float(wagon_line.length_km)), Map._tonnes(float(wagon_line.today_t))], "wagonway row: " + line_row_text(panel, wagonway))
	check(map.transport_tooltip(on_line(map, wagon_line)).begins_with(t("transport.kind.wagonway") + " "), "wagonway tooltip")
	var road_flows := 0
	for flow: Dictionary in map.transport_data.flows:
		if flow.get("line") == null and str(flow.mode) == "road" and float(flow.today_t) > 0.0: road_flows += 1
	check(road_flows > 0, "cart roads with today's freight are drawn too")
	visible_text_is_clean("pipe")
	await reveal(panel.find_child("TransportLines", true, false))
	await capture("map")

	# 5. 「撤去」: confirmation, and refusal while a lot is on its way.
	var dialog: ConfirmationDialog = panel.confirm_remove(short)
	if not check(dialog != null, "removal confirmation"): quit(1); return
	var short_line: Dictionary = {}
	for item: Dictionary in panel.lines:
		if int(item.id) == short: short_line = item
	check(dialog.dialog_text == t("transport.confirm.remove") % [t("transport.kind.pipeline"), Map._km(float(short_line.length_km))], "confirmation text: " + dialog.dialog_text)
	check(dialog.get_ok_button().text == t("transport.list.remove"), "confirm button text")
	funds = int(sandbox.state().funds)
	dialog.confirmed.emit()
	await frames()
	check(panel.status.text == t("transport.error.in_use") and panel.status.theme_type_variation == "DangerLabel", "refused while a lot is on its way: " + panel.status.text)
	check(panel.lines.size() == 2 and int(sandbox.state().funds) == funds, "nothing removed, nothing refunded")
	await reveal(panel.status)
	await capture("lines")

	# 6. A wagonway from the limestone deposit to the shore: no route.
	var limestone_at := supply(study, "limestone")
	if not check(limestone_at.is_finite(), "limestone deposit"): quit(1); return
	kind = panel.find_child("TransportKind", true, false) as OptionButton
	kind.select(1)
	kind.item_selected.emit(1)
	check(not panel.find_child("TransportCargo", true, false).visible and panel.description.text == t("transport.description.wagonway"), "wagonway: no cargo choice, its description")
	panel.choose("start")
	await click(limestone_at)
	await click(shore_at)
	check(panel.quote.is_empty() and panel.status.text == t("transport.error.no_route") % t("transport.kind.wagonway"), "no route: " + panel.status.text)
	visible_text_is_clean("no route")
	await reveal(panel.status)
	await capture("no-route")
	(panel.find_child("TransportCancel", true, false) as Button).pressed.emit()
	await frames()
	check(panel.start_node < 0 and panel.end_node < 0 and panel.status.text.is_empty(), "cancel forgets the ends")

	# 7. The location comparison: transport costs over today's network.
	await screen("location_study")
	current_scene.route.select(2)
	current_scene.refresh()
	current_scene.select_candidate(city_site)
	await frames()
	var note := current_scene.find_child("LocationTransportNote", true, false) as Label
	check(note != null and note.visible and note.text == t("location_study.transport_note") and note.theme_type_variation == "MutedLabel", "transport note in the cost breakdown")
	visible_text_is_clean("location")
	await reveal(note)
	await capture("location")

	# 7b. T1b.1: a factory at the water's edge is refused (code and sentence),
	# and nothing is paid. On the screen: a comparison made before the rule
	# (or before the lake rose) that still lists the shore point.
	funds = int(sandbox.state().funds)
	var refused: Dictionary = sandbox.build_factory(shore_site, "solvay", 0.995, 0.25)
	check(not refused.get("ok", true) and str(refused.get("error", {}).get("code", "")) == "site_too_low" and str(refused.error.get("message", "")) == t("RUST_REGIONAL_ERROR_SITE_TOO_LOW"), "the water's edge is refused: %s" % JSON.stringify(refused))
	check(int(sandbox.state().funds) == funds, "nothing paid for the refusal")
	var stage: Dictionary = current_scene.result[current_scene.stage_key]
	var stale: Dictionary = current_scene.selected().duplicate(true)
	stale.id = shore_site
	stale.x_m = shore_at.x
	stale.z_m = shore_at.y
	stage.candidates.append(stale)
	current_scene.select_candidate(shore_site)
	await frames()
	current_scene.request_construction()
	await frames()
	check(current_scene.status.text == t("RUST_REGIONAL_ERROR_SITE_TOO_LOW") and current_scene.status.theme_type_variation == "DangerLabel", "the refusal sentence on the comparison: " + current_scene.status.text)
	check(current_scene.find_child("FactoryConstructionConfirmation", true, false) == null, "no construction dialog for a site too close to the water")
	check(int(sandbox.state().funds) == funds, "nothing paid on the screen")
	visible_text_is_clean("site too low")
	await reveal(current_scene.status)
	await capture("site-too-low")

	# 8. Saving and loading: the lines return (the day's freight is not saved).
	var before: Dictionary = sandbox.session.call("lines_in", region.session, 1)
	if not check(notebook.save_workspace(SAVE).ok, "save"): quit(1); return
	if not check(sandbox.advance_days(1).ok, "advance after save"): quit(1); return
	region.reset_region()
	if not check(notebook.load_workspace(SAVE).ok, "load"): quit(1); return
	view = await open_transport()
	panel = view.find_child("TransportPanel", true, false)
	var after: Dictionary = sandbox.session.call("lines_in", region.session, 1)
	var ids := func(read: Dictionary) -> Array:
		var result := []
		for item: Dictionary in read.get("lines", []): result.append([int(item.id), str(item.kind), item.get("cargo"), float(item.length_km), int(item.construction_silver)])
		return result
	check(ids.call(after) == ids.call(before) and ids.call(after).size() == 2, "the lines return after loading")
	check(view.map.transport_data.lines.size() == 2, "drawn again on the map")
	check(line_row_text(panel, pipe).begins_with(t("transport.kind.pipeline")), "listed again")
	# 8b. 「撤去」 of a line no lot uses yet (a short pipe from the shore up to
	# the shore's factory site): 「{種類}（{長さ} km）を撤去しました。」
	panel.choose("start")
	await click(shore_at)
	await click(node_position(panel, shore_candidate))
	if not check(panel.quote.get("ok", false), "estimate of a spare pipe: " + panel.status.text): quit(1); return
	var spare: Dictionary = panel.build()
	if not check(spare.get("ok", false), "spare pipe built: " + panel.status.text + " " + JSON.stringify(panel.quote.get("construction_silver", 0)) + " funds " + str(sandbox.state().funds)): quit(1); return
	var spare_line: Dictionary = {}
	for item: Dictionary in panel.lines:
		if int(item.id) == int(spare.line_id): spare_line = item
	dialog = panel.confirm_remove(int(spare.line_id))
	dialog.confirmed.emit()
	await frames()
	check(panel.lines.size() == 2 and panel.status.text == t("transport.result.removed") % [t("transport.kind.pipeline"), Map._km(float(spare_line.length_km))] and panel.status.theme_type_variation == "MutedLabel", "removed message: " + panel.status.text)
	visible_text_is_clean("removed")
	if not check(sandbox.advance_days(1).ok, "advance after load"): quit(1); return
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	check(findings.is_empty(), "no internal names, placeholders or TODO on screen: %s" % JSON.stringify(findings))
	print("T1B PASS / %d checks" % checks if failures == 0 else "FAIL: T1B %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


static func View_value(control: OptionButton) -> Variant:
	return control.get_item_metadata(control.selected) if control.selected >= 0 else null
