extends SceneTree
## TXT3 (docs/design/txt2-small-fixes.md, 「TXT3」3) smoke test and screenshot capture:
## the 「？」 a location comparison shows where it cannot estimate carries the
## comparison's own unit (銀/t, and 銀/kg for the dye). The mine's and the
## incident log's TXT3 changes are checked by the ACID2e suite.
## With an output directory argument, saves the `txt3-*.png` screenshot.
const W3 = preload("res://tests/w3_fixture.gd")
## The sandbox planet (8141): the coastal port.
const PORT := 2
const SHOTS := 1
const KG_TOTAL_KEY := "location_study.dyestuff.total"
const T_TOTAL_KEY := "location_study.render_stage.selected_total_text_2"
## The routes whose comparison is the plain one (no `iron_stage`).
const PLAIN_ROUTES := ["both", "leblanc", "solvay", "lead_chamber", "saltworks"]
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
		push_error("FAIL: TXT3 " + message)
		print("FAIL: TXT3 " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	change_scene_to_file("res://scenes/%s.tscn" % scene)
	await settle(12)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("TXT3 capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is Label or node is Button or node is RichTextLabel:
		if node.is_visible_in_tree(): text += str(node.text) + "\n"
	for child: Node in node.get_children():
		text += visible_text(child)
	return text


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


## Every route's 「？」 total is in the unit its band names (「1 kg あたり」 →
## 銀/kg, otherwise 銀/t).
func unit_flow() -> void:
	check(sandbox.start_new().get("ok", false), "new sandbox")
	sandbox.background_compute = false
	sandbox.research_time = false
	await screen("location_study")
	var view: Control = current_scene
	var location_study: GDScript = view.get_script()
	var per_kg_band := tr("location_study.dyestuff.per_kg")
	var kg_routes := 0
	var codes: Array[String] = []
	for index in view.route.item_count:
		view.route.select(index)
		view._sync_route()
		var code := str(view.route.get_item_metadata(index))
		codes.append(code)
		var band_unit: String = view.notice.text.get_slice(" ／ ", 2)
		var band_kg := band_unit.contains("1 kg")
		var where := "route %s (%s)" % [code, band_unit]
		check(band_kg or band_unit.contains("1 t"), where + " names kg or t")
		if band_kg: kg_routes += 1
		var unit_kg := band_kg
		if not PLAIN_ROUTES.has(code):
			var fake := {"sites": [{"candidate_id": 1, "x_m": 0.0, "z_m": 0.0, "unestimated": true}], "unestimated_reason": "no_tar_source" if code == "dyestuff" else "x"}
			var stage: Dictionary = location_study.iron_stage(fake, code, true)
			var item: Dictionary = stage.candidates[0]
			unit_kg = bool(item.get("unit_kg", false))
			check(unit_kg == band_kg, where + " carries its unit onto the unestimated point")
		var total := tr(location_study.selected_total_key(unit_kg)) % "？"
		check(total == (tr(KG_TOTAL_KEY) if band_kg else tr(T_TOTAL_KEY)) % "？", where + " shows the question-mark total in its unit: " + total)
	check(kg_routes == 2 and codes.has("dyestuff") and codes.has("silver_bullion"), "only the dye and the silver bullion are per kg (%d)" % kg_routes)
	print("TXT3 units: %d routes" % codes.size())


## The dye comparison before any coke ovens: 「？ 銀/kg」; the rubber's: 「？ 銀/t」.
func screens_flow() -> void:
	check(sandbox.send_expedition(PORT).get("ok", false), "a party to the port")
	check(W3.finish_expeditions(sandbox, [PORT]), "its report")
	check(sandbox.establish_base(PORT, "factory_site").get("ok", false), "a factory site in the port")
	check(region.set_region(PORT).get("ok", false), "show the port")
	var rubber := await study("rubber_goods")
	check(rubber.selected_total.text == tr(T_TOTAL_KEY) % "？", "the rubber comparison's question-mark total: " + rubber.selected_total.text)
	var dye := await study("dyestuff")
	check(dye.selected_total.text == tr(KG_TOTAL_KEY) % "？", "the dye comparison's question-mark total: " + dye.selected_total.text)
	var shown := visible_text(dye)
	check(shown.contains(tr("location_study.dyestuff.unestimated")), "the dye comparison says why it has no cost")
	check(not shown.contains(tr(T_TOTAL_KEY) % "？"), "the dye comparison shows no per-t question-mark total")
	await shot("txt3-dye-no-tar.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d TXT3 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER TXT3 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("TXT3 PASS / %d checks" % checks)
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
	await unit_flow()
	await screens_flow()
	finish()
