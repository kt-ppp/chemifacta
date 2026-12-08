extends SceneTree
## TXT2 (docs/design/txt2-small-fixes.md) smoke test and screenshot capture:
## - every non-ASCII character of the texts and sources the game shows is in
##   the bundled fonts (the theme's body font, with its bundled fallback);
## - the legends' marks are in the fonts and none repeats another's;
## - every route of the location comparison has the top band
##   (「△ 価格と費用は … ／ 比較のための計算で … ／ <単位>」);
## - the rubber and dye comparisons show the band and why they have no cost.
## With an output directory argument, saves the `txt2-*.png` screenshots.
const W3 = preload("res://tests/w3_fixture.gd")
## The sandbox planet (8141): the coastal port.
const PORT := 2
const SHOTS := 2
const BAND_KEY := "location_study.build_ui.notice"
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
		push_error("FAIL: TXT2 " + message)
		print("FAIL: TXT2 " + message)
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
	print("TXT2 capture: ", file_name)


# --- the fonts ------------------------------------------------------------

## The folders and file endings that hold text the player can read: the
## screens and their catalog, the data's names, the adapter's texts.
func source_files() -> Array[String]:
	var game := ProjectSettings.globalize_path("res://").simplify_path()
	var repo := game.path_join("..").simplify_path()
	var found: Array[String] = []
	for entry: Array in [[game.path_join("scripts"), ".gd"], [game.path_join("scenes"), ".tscn"], [game.path_join("text"), ".csv"],
			[repo.path_join("data"), ".toml"], [repo.path_join("data"), ".json"], [repo.path_join("crates/chemifacta-godot/src"), ".rs"]]:
		_collect(str(entry[0]), str(entry[1]), found)
	found.sort()
	return found


func _collect(folder: String, ending: String, found: Array[String]) -> void:
	var dir := DirAccess.open(folder)
	if dir == null: return
	for name in dir.get_files():
		if name.ends_with(ending): found.append(folder.path_join(name))
	for name in dir.get_directories():
		var child := folder.path_join(name)
		if child.ends_with("/data/ledger"): continue
		_collect(child, ending, found)


func font_flow() -> void:
	var theme: Theme = load("res://themes/instrument.tres")
	var body: Font = theme.default_font
	var mono: Font = theme.get_font("font", "FormulaLabel")
	check(body != null and mono != null, "the theme has its body and formula fonts")
	# The method itself: a character no font has, and ones the fonts have.
	check(not body.has_char(0x2B21) and not body.has_char(0x2B22), "the hexagons (U+2B21, U+2B22) are not in the fonts")
	check(body.has_char(0x3042) and body.has_char("₂".unicode_at(0)) and body.has_char("⁺".unicode_at(0)), "the body font has kana, a subscript digit and a superscript plus")
	var files := source_files()
	check(files.size() > 200, "the sources are found: %d files" % files.size())
	var missing := {}
	var seen := 0
	for path in files:
		var text := FileAccess.get_file_as_string(path)
		var done := {}
		for index in text.length():
			var code := text.unicode_at(index)
			if code < 128 or done.has(code): continue
			done[code] = true
			seen += 1
			if not body.has_char(code) and not mono.has_char(code): missing[code] = path.get_file()
	for code: int in missing:
		check(false, "U+%04X %s is in no bundled font (%s)" % [code, char(code), missing[code]])
	check(seen > 1000, "characters were checked: %d" % seen)
	print("TXT2 fonts: %d files, %d characters checked, %d missing" % [files.size(), seen, missing.size()])


## The glyph of each entry of a legend: 「△ 伐採所　□ 炭焼き窯」 and 「●：観測報告 ／ ◇：調査予定」.
func legend_glyphs(text: String) -> Array[String]:
	var found: Array[String] = []
	for line in text.split("\n"):
		for entry in line.replace("　", " ／ ").split(" ／ ", false):
			var glyph := entry.strip_edges().get_slice("：", 0).get_slice(" ", 0)
			if glyph.length() == 1 and glyph.unicode_at(0) < 0x3000: found.append(glyph)
	return found


func legend_flow() -> void:
	var body: Font = (load("res://themes/instrument.tres") as Theme).default_font
	var works := legend_glyphs(tr("works.legend"))
	var oil := legend_glyphs(tr("pet.map.legend"))
	var region: Array[String] = []
	for key in ["region_map.legend_text.text_4", "region_map.legend_text.text_5"]:
		region.append_array(legend_glyphs(tr(key)))
	check(works.size() == 55 and oil.size() == 5 and region.size() >= 5, "the legends' marks are read: %d works, %d oil, %d region" % [works.size(), oil.size(), region.size()])
	var all: Array[String] = []
	all.append_array(works)
	all.append_array(oil)
	all.append_array(region)
	for glyph in all:
		check(body.has_char(glyph.unicode_at(0)), "legend mark %s is in the bundled fonts" % glyph)
	# No two works (or oil marks) share a mark; a new mark names none of the others'.
	var drawn := {}
	for glyph in works + oil:
		check(not drawn.has(glyph), "the mark %s appears once among the works' and oil marks" % glyph)
		drawn[glyph] = true
	for glyph in ["◩", "■", "❖"]:
		check(works.has(glyph) and not oil.has(glyph) and not region.has(glyph), "the new mark %s is the works' alone" % glyph)
	for code in [0x25C8, 0x2B21, 0x2B22]:
		check(not all.has(char(code)), "the old mark U+%04X is gone" % code)
	var bar_script: GDScript = load("res://scripts/sandbox_bar.gd")
	for label: String in bar_script.SPEED_LABELS:
		for index in label.length():
			check(body.has_char(label.unicode_at(index)), "speed label %s is in the bundled fonts" % label)
	for key in ["planet.legend.rumor", "planet.legend.surveyed", "planet.legend.established",
			"planet.legend.road", "planet.legend.sea", "planet.legend.shipment", "planet.legend.expedition"]:
		for index in tr(key).length():
			var code := tr(key).unicode_at(index)
			if code >= 128: check(body.has_char(code), "planet legend %s char U+%04X is in the bundled fonts" % [key, code])


## TEST1: the split sandbox suites partition `sandbox_smoke_test.gd`'s parts
## without missing or repeating any part, and only one counts the common start.
func split_flow() -> void:
	var whole: GDScript = load("res://tests/sandbox_smoke_test.gd")
	var expected: Array = whole.PART_ORDER
	var seen := {}
	var ordered: Array[String] = []
	var start_counters := 0
	for path in ["res://tests/sandbox_1_smoke_test.gd", "res://tests/sandbox_2_smoke_test.gd", "res://tests/sandbox_3_smoke_test.gd"]:
		var suite: GDScript = load(path)
		if suite.COUNTS_COMMON_START: start_counters += 1
		for name: String in suite.SUITE_PARTS:
			check(not seen.has(name), "split part %s appears once (%s)" % [name, path])
			seen[name] = true
			ordered.append(name)
	check(start_counters == 1, "exactly one split suite counts the common start (%d)" % start_counters)
	check(ordered.size() == expected.size() and expected.all(func(name: String) -> bool: return seen.has(name)),
		"the split suites cover all %d sandbox parts (%d)" % [expected.size(), ordered.size()])


# --- the band --------------------------------------------------------------

func band_flow() -> void:
	check(sandbox.start_new().get("ok", false), "new sandbox")
	sandbox.background_compute = false
	sandbox.research_time = false
	await screen("location_study")
	var view: Control = current_scene
	var parts := tr(BAND_KEY).split(" ／ ")
	check(parts.size() == 3, "the band has three parts: " + tr(BAND_KEY))
	var head := parts[0] + " ／ " + parts[1] + " ／ "
	var codes: Array[String] = []
	for index in view.route.item_count:
		view.route.select(index)
		view._sync_route()
		var code := str(view.route.get_item_metadata(index))
		codes.append(code)
		var shown: String = view.notice.text
		var where := "route %s (%s)" % [code, view.route.get_item_text(index)]
		# FERM2 routes price from early-20th-century sources; the band says so.
		var ferm_parts := tr("location_study.build_ui.notice_ferm_salicylic").split(" ／ ")
		var route_head := head if shown.begins_with(head) else ferm_parts[0] + " ／ " + ferm_parts[1] + " ／ "
		check(shown.begins_with(route_head) and shown.length() > route_head.length(), where + " has the band: " + shown)
		var unit := shown.substr(route_head.length())
		check(not unit.contains("TODO") and not unit.contains("location_study.") and not unit.contains("{"), where + " has a unit note: " + unit)
		var per_unit := tr("location_study.rubber.per_t").rsplit(" ", false, 1)[1]
		check(unit.contains(per_unit), where + " says its unit: " + unit)
		if code == "dyestuff": check(unit == tr("location_study.dyestuff.per_kg"), where + " says the dye's unit: " + unit)
		if code.begins_with("nitric_"): check(unit == tr("location_study.nitric.per_t"), where + " says the nitric acid's unit: " + unit)
	for code in ["both", "leblanc", "solvay", "lead_chamber", "saltworks", "iron_charcoal", "iron_coke", "glass", "lime", "soap", "superphosphate", "ammonium_sulfate",
			"caustic_soda", "ammonia_synthesis", "ammonia_coal", "nitric_retort", "nitric_oxidation", "dyestuff", "rubber_goods"]:
		check(codes.has(code), "the route " + code + " is among the routes")
	check(codes.any(func(code: String): return code.begins_with("petroleum_")), "a petroleum route is among the routes")
	print("TXT2 band: %d routes: %s" % [codes.size(), ", ".join(codes)])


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


func visible_text(node: Node) -> String:
	var text := ""
	if node is Label or node is Button or node is RichTextLabel:
		if node.is_visible_in_tree(): text += str(node.text) + "\n"
	for child: Node in node.get_children():
		text += visible_text(child)
	return text


## The rubber comparison before any coal is surveyed, and the dye comparison
## before any coke ovens: the band and the reason they have no cost.
func screens_flow() -> void:
	var band := tr(BAND_KEY).get_slice(" ／ ", 0)
	# The port is reached and has a factory site, but no coal is surveyed.
	check(sandbox.send_expedition(PORT).get("ok", false), "a party to the port")
	check(W3.finish_expeditions(sandbox, [PORT]), "its report")
	check(sandbox.establish_base(PORT, "factory_site").get("ok", false), "a factory site in the port")
	check(region.set_region(PORT).get("ok", false), "show the port")
	var rubber := await study("rubber_goods")
	var stage: Dictionary = rubber.result.get(rubber.stage_key, {})
	check(str(stage.get("unestimated_reason", "")) == "no_coal", "no coal is surveyed: " + str(stage.get("unestimated_reason", "")))
	var shown := visible_text(rubber)
	check(rubber.notice.visible and rubber.notice.text.begins_with(band) and rubber.notice.text.ends_with(tr("location_study.rubber.per_t")), "the rubber comparison's band: " + rubber.notice.text)
	check(shown.contains(tr("location_study.rubber.unestimated_coal")), "the rubber comparison says why it has no cost")
	await shot("txt2-rubber-no-coal.png")
	var dye := await study("dyestuff")
	stage = dye.result.get(dye.stage_key, {})
	check(str(stage.get("unestimated_reason", "")) == "no_tar_source", "no tar source: " + str(stage.get("unestimated_reason", "")))
	shown = visible_text(dye)
	check(dye.notice.visible and dye.notice.text.begins_with(band) and dye.notice.text.ends_with(tr("location_study.dyestuff.per_kg")), "the dye comparison's band: " + dye.notice.text)
	check(shown.contains(tr("location_study.dyestuff.unestimated")), "the dye comparison says why it has no cost")
	for token in ["TODO", "RUST_", "location_study.", "{", "%s", "%d"]:
		check(not shown.contains(token), "the dye comparison shows no internal text " + token)
	await shot("txt2-dye-no-tar.png")


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d TXT2 screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER TXT2 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("TXT2 PASS / %d checks" % checks)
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
	font_flow()
	legend_flow()
	split_flow()
	await band_flow()
	await screens_flow()
	finish()
