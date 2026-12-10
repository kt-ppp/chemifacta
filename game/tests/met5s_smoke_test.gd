extends SceneTree
## MET5S (docs/process/MET5S.md): the tin and mercury tabs of the metallurgy screen, the tin
## smelter, bronze foundry, tinplate works and mercury works, and their markets through the
## screens. With an output directory argument, saves the docs/godot/met5s-*.png screenshots.
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const REGION_SEED := 8141
const SHOTS := 8
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var workspace: Node
var PanelWork: GDScript
var hills_mine := -1
var coal_arrival := 0


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: MET5S " + message)
		print("FAIL: MET5S " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in frames:
		await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/%s.tscn" % scene) == OK, "navigate " + scene)
	await settle(12)


## Scroll so that `control` is at the top of its scroll box (for the captures).
func scroll_top_to(control: Control) -> void:
	var scroll: Node = control.get_parent()
	while scroll != null and not scroll is ScrollContainer:
		scroll = scroll.get_parent()
	await settle()
	if scroll != null:
		var box := scroll as ScrollContainer
		box.scroll_vertical = maxi(0, box.scroll_vertical + int(control.global_position.y - box.global_position.y) - 6)
	await settle()


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("MET5S capture: ", file_name)


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child: Node in node.get_children(): text += visible_text(child)
	return text


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == SHOTS, "%d MET5S screenshots (%d)" % [SHOTS, shots.size()])
	print("CHECKER MET5S checks=%d failures=%d" % [checks, failures])
	if failures == 0: print("MET5S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func choose(control: OptionButton, data: Variant) -> void:
	for index in control.item_count:
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


## The panel's source with the item text beginning with `name`.
func pick(panel: Control, name: String) -> bool:
	var sources: OptionButton = panel.sources
	for index in sources.item_count:
		if sources.get_item_text(index).begins_with(name):
			sources.select(index)
			panel._render_source()
			return true
	return false


## Requests the drafted work and passes the days to its result.
func deliver(panel: Control, what: String) -> bool:
	var response: Dictionary = panel.request_draft()
	if not check(response.get("ok", false), what + " is requested " + str(panel.status.text)): return false
	var job: Dictionary = PanelWork.pending("metallurgy")
	if not job.is_empty():
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), what + " days pass")
	panel.refresh()
	await settle(4)
	return check(PanelWork.pending("metallurgy").is_empty(), what + " has arrived")


## Weighs `grams` of the source named `name`, runs `kind` on it and passes the days.
func operate(panel: Control, name: String, grams: float, kind: String) -> bool:
	if not check(pick(panel, name), "listed: " + name): return false
	panel.grams.value = grams
	panel.weigh()
	check(panel.lead_step(kind).get("draft", false), kind + " joins the draft")
	return await deliver(panel, kind)


func run() -> void:
	var args := OS.get_cmdline_user_args()
	output = args[0] if not args.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	if not check(sandbox.start_new(123, null, REGION_SEED).get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = true
	if not check(sandbox.borrow_loan("long").get("ok", false), "a long loan"): finish(); return
	# MET5S2: the coal's freight from the hills and the running of four works need more capital.
	check(sandbox.borrow_loan("medium").get("ok", false), "a medium loan")
	check(sandbox.borrow_loan("small").get("ok", false), "a small loan")
	await bench_flow()
	sandbox.research_time = false
	await works_flow()
	finish()


func bench_flow() -> void:
	await screen("lab_bench")
	var bench: Control = current_scene
	check(BenchMenu.choose(bench, "OpenMetallurgy"), "the metallurgy screen opens from the menu")
	await settle()
	var panel: Control = bench.find_child("MetallurgyPanel", true, false)
	if not check(panel != null, "the panel opens"): return
	check(panel.operation_tabs.get_tab_title(2) == "スズ" and panel.operation_tabs.get_tab_title(3) == "水銀" and panel.operation_tabs.current_tab == 0, "the tin and mercury tabs follow the zinc tab")
	check(not (panel.find_child("CalcineTin", true, false) as Control).is_visible_in_tree() and not (panel.find_child("RoastCinnabar", true, false) as Control).is_visible_in_tree(), "their items wait on their tabs")
	panel.operation_tabs.current_tab = 2
	await settle()
	check((panel.find_child("CalcineTin", true, false) as Control).is_visible_in_tree() and not (panel.find_child("RoastZinc", true, false) as Control).is_visible_in_tree() and not (panel.find_child("RoastCinnabar", true, false) as Control).is_visible_in_tree(), "the tin tab shows the tin items only")
	var text := visible_text(panel)
	check(text.contains("錫石を焼いて不純物を飛ばし、炭で還元してスズを取り出します。銅と合わせると青銅に、鉄板にかけるとブリキになります。"), "the tin tab's description")
	for entry: Array in [["CalcineTin", "鉱石を焙焼する"], ["SmeltTin", "炭で還元する"], ["SmeltTinSlag", "からみを製錬し直す"], ["RefineTin", "スズを精錬する"], ["CastBronze", "青銅を鋳込む"], ["DipTinplate", "鉄板をスズに浸す"], ["AssayTin", "スズを分析する"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == str(entry[1]), "the button " + str(entry[0]))
	check(text.contains("焙焼でヒ素の白い煙が出ます。猛毒です。吸い込まず、煙を外へ逃がしてください。") and text.contains("焙焼で二酸化硫黄が出ます。") and text.contains("レトルトの口から一酸化炭素が出ます。"), "the tin hazards")
	check(not panel.tin_line.visible and not panel.tin_class_line.visible, "no tin fraction and no class before an assay")
	for token in ["met-", "material.", "metallurgy_panel.", "RUST_", "%s", "%d", "{", "tin-", "mercury-"]:
		check(not text.contains(token), "no internal text " + token)
	for name: String in ["砂錫", "錫石の鉱石", "木炭", "くず鉄", "石灰", "銅", "黒い鉄板", "酸洗いの液", "品位の高い辰砂", "品位の低い辰砂", "水銀", "硫黄"]:
		check(pick(panel, name), "the stock " + name)
	for action: String in ["calcine_tin", "smelt_tin", "smelt_tin_slag", "refine_tin", "cast_bronze", "dip_tinplate", "assay_tin", "roast_cinnabar", "assay_mercury", "grind_ethiops", "sublime_vermilion"]:
		check(SavedText.WORK_ACTIONS.has(action), "the action is named for the notebook: " + action)
	await shot("met5s-bench-tin-tab.png")
	# A furnace outside the printed range is refused with the range.
	check(pick(panel, "錫石の鉱石"), "the lode")
	panel.grams.value = 10.0
	panel.weigh()
	panel.tin_calcine_temperature.value = 500.0
	panel.lead_step("calcine_tin")
	var refused: Dictionary = panel.request_draft()
	check(not refused.get("ok", true) and panel.status.text.contains("℃"), "a cold calciner is refused with its range: " + panel.status.text)
	panel.clear_draft()
	panel.tin_calcine_temperature.value = 700.0
	# The tin works: calcine, smelt, refine, bronze, tinplate, assay.
	if not await operate(panel, "錫石の鉱石", 40.0, "calcine_tin"): return
	check(visible_text(panel.results).contains("焙焼した鉱石"), "the roasted ore is weighed: " + visible_text(panel.results))
	if not await operate(panel, "焙焼した鉱石", 30.0, "smelt_tin"): return
	var made := visible_text(panel.results)
	check(made.contains("粗スズ") and made.contains("からみ") and not made.contains("%"), "the furnace's products by weight only: " + made.replace("\n", " | "))
	if await operate(panel, "からみ（", 2.0, "smelt_tin_slag"):
		made = visible_text(panel.results)
		check(made.contains("からみからのスズ") and made.contains("捨てるからみ"), "the slag furnace's products: " + made.replace("\n", " | "))
	if not await operate(panel, "粗スズ（", 5.0, "refine_tin"): return
	made = visible_text(panel.results)
	check(made.contains("精錬したスズ") and made.contains("スズのかす"), "the liquation's products: " + made.replace("\n", " | "))
	panel.tin_copper.value = 1.0
	if not await operate(panel, "精錬したスズ（", 0.2, "cast_bronze"): return
	made = visible_text(panel.results)
	check(made.contains("青銅") and made.contains("すくい取ったかす"), "the bronze: " + made.replace("\n", " | "))
	check(not panel.tin_class_line.visible, "the bronze's class is not told before an assay")
	if await operate(panel, "精錬したスズ（", 2.0, "dip_tinplate"):
		made = visible_text(panel.results)
		check(made.contains("ブリキ") and made.contains("使った酸洗いの液"), "the tinplate: " + made.replace("\n", " | "))
	if not await operate(panel, "青銅（", 0.3, "assay_tin"): return
	check(panel.tin_line.visible and panel.tin_line.text.begins_with("スズの割合 ") and panel.tin_line.text.ends_with(" %"), "the tin fraction from the weighings: " + panel.tin_line.text)
	check(panel.tin_class_line.visible and panel.tin_class_note.visible and ["砲金", "鐘の青銅", "鏡の青銅", "そのほかの青銅"].has(panel.tin_class_line.text), "the bronze's class from that fraction: " + panel.tin_class_line.text)
	check(visible_text(panel).contains("青銅の区分は、スズの割合で決まります。"), "the class note")
	await shot("met5s-bench-tin-assay.png")
	# Mercury.
	panel.operation_tabs.current_tab = 3
	await settle()
	check((panel.find_child("RoastCinnabar", true, false) as Control).is_visible_in_tree() and not (panel.find_child("CalcineTin", true, false) as Control).is_visible_in_tree(), "the mercury tab shows the mercury items only")
	text = visible_text(panel)
	check(text.contains("辰砂を焼くと水銀が蒸気になって出てきます。冷やして集めます。水銀と硫黄から朱をつくることもできます。"), "the mercury tab's description")
	check(text.contains("水銀は常温でも蒸発し、熱するとさらに多く出ます。吸い込むと神経を冒します。"), "the mercury hazard")
	for entry: Array in [["RoastCinnabar", "辰砂を焼いて水銀を集める"], ["AssayMercury", "水銀を分析する"], ["GrindEthiops", "水銀と硫黄をすり合わせる"], ["SublimeVermilion", "昇華させて朱にする"]]:
		var button := panel.find_child(str(entry[0]), true, false) as Button
		check(button != null and button.text == str(entry[1]), "the button " + str(entry[0]))
	check(not panel.hg_line.visible, "no mercury fraction before an assay")
	await shot("met5s-bench-mercury-tab.png")
	if not await operate(panel, "品位の高い辰砂", 50.0, "roast_cinnabar"): return
	made = visible_text(panel.results)
	check(made.contains("集めた水銀") and made.contains("焼いた後の鉱石") and not made.contains("%"), "the roast's products by weight only: " + made.replace("\n", " | "))
	if not await operate(panel, "品位の高い辰砂", 1.0, "assay_mercury"): return
	check(panel.hg_line.visible and panel.hg_line.text.begins_with("水銀の割合 ") and panel.hg_line.text.ends_with(" %"), "the mercury fraction from the weighings: " + panel.hg_line.text)
	panel.hg_sulfur.value = 1.0
	if not await operate(panel, "水銀（", 5.0, "grind_ethiops"): return
	check(visible_text(panel.results).contains("黒い硫化水銀"), "the black mass: " + visible_text(panel.results))
	if not await operate(panel, "黒い硫化水銀", 3.0, "sublime_vermilion"): return
	made = visible_text(panel.results)
	check(made.contains("朱"), "the vermilion: " + made.replace("\n", " | "))
	await shot("met5s-bench-mercury-run.png")
	var records := visible_text(panel.records)
	check(not records.is_empty() and not records.contains("metallurgy_panel.") and not records.contains("CalcineTinOre"), "the notebook names the works: " + records.replace("\n", " | ").left(300))


func works_flow() -> void:
	var works_script: GDScript = load("res://scripts/works_panel.gd")
	for pair: Array in [["tin_smelter_works", "スズの製錬所"], ["bronze_foundry", "青銅の鋳造所"], ["tinplate_works", "ブリキの工場"], ["mercury_works", "水銀の製錬所"]]:
		check(works_script.kind_name(str(pair[0])) == str(pair[1]) and works_script.KINDS.has(str(pair[0])), "the works' name " + str(pair[1]))
	check(tr("works.legend").contains("♠ スズの製錬所") and tr("works.legend").contains("⌘ 青銅の鋳造所") and tr("works.legend").contains("♁ ブリキの工場") and tr("works.legend").contains("♂ 水銀の製錬所"), "the legend's marks")
	for kind: String in ["tin_smelter_works", "bronze_foundry", "tinplate_works", "mercury_works"]:
		check(works_script.reason_lines({"status": "stopped", "reason": "no_tin", "kind": kind}, 3) == [["倉庫にスズがないため、止まっています。", "MutedLabel"]], "the stop reason: no tin " + kind)
		check(works_script.reason_lines({"status": "stopped", "reason": "merchant_cap", "kind": kind}, 3) == [["街の商人から今年買える量を使い切ったため、止まっています。", "WarningLabel"]], "the stop reason: the merchants' yearly cap " + kind)
	for entry: Array in [["no_tin", "スズの在庫がありません。"], ["no_bronze", "青銅の在庫がありません。"], ["no_tinplate", "ブリキの在庫がありません。"], ["no_mercury", "水銀の在庫がありません。"], ["no_vermilion", "朱の在庫がありません。"], ["invalid_mercury_works", "この工場は水銀の製錬所ではありません。"]]:
		check(works_script.error_text({"ok": false, "error": {"kind": "works", "code": str(entry[0])}}) == str(entry[1]), "the refusal " + str(entry[0]))
	await works_built(2, Vector2(13500, 25000), Vector2(13500, 23500), ["tin_smelter_works", "bronze_foundry", "tinplate_works"])
	await works_built(4, Vector2(28750, 24250), Vector2(29750, 25250), ["mercury_works"])


## Builds a mine on the deposit at `deposit` in `number`, then the `codes` works at `site` through
## the screens, runs them and reads their days.
func works_built(number: int, deposit: Vector2, site: Vector2, codes: Array) -> void:
	var session: RefCounted = sandbox.session
	if number == 2:
		if not check(W3.survey_parties(sandbox, [4]), "survey parties"): return
	if not check(W3.finish_expeditions(sandbox, [number]), "the party of region %d arrives" % number): return
	# MET5S2: neither region has coal of its own, so the fuel comes from the coal hills (region 3)
	# by road, through the shipment screens' own calls.
	check(sandbox.establish_base(number, "factory_site").get("ok", false), "factory site in region %d" % number)
	if not await coal_from_hills(number): return
	check(region.set_region(number).get("ok", false), "show region %d" % number)
	var coal := Vector2(-1, -1)
	for source: Dictionary in W3.source_positions(region):
		if str(source.material) == "fuel_carbon": coal = source.at
	var due := 0
	for at: Vector2 in [deposit, coal]:
		if at.x < 0: continue
		var survey: Dictionary = region.survey(at)
		if not check(survey.get("ok", false), "survey %s" % JSON.stringify(survey)): return
		due = maxi(due, int(survey.due_day) + 1)
	check(W2.advance_until(sandbox, due), "the survey reports arrive")
	var coal_mine := -1
	if coal.x >= 0:
		var coal_site: Dictionary = session.call("mine_site_in", region.session, number, int(coal.x), int(coal.y))
		if check(coal_site.get("ok", false), "the coal " + JSON.stringify(coal_site.get("error", {}))):
			var dug: Dictionary = session.call("build_mine_in", region.session, number, int(coal_site.deposit_id), 4.0)
			if check(dug.get("ok", false), "a coal mine " + JSON.stringify(dug.get("error", {}))):
				coal_mine = int(dug.mine_id)
	region.refresh_view()
	var found: Dictionary = session.call("mine_site_in", region.session, number, int(deposit.x), int(deposit.y))
	if not check(found.get("ok", false), "the deposit " + JSON.stringify(found.get("error", {}))): return
	print("MET5S mineral ", number, " ", found.get("mineral"))
	var mine: Dictionary = session.call("build_mine_in", region.session, number, int(found.deposit_id), 4.0)
	if not check(mine.get("ok", false), "a mine " + JSON.stringify(mine.get("error", {}))): return
	check(sandbox.advance_days(2).get("ok", false), "two days of digging")
	for id: int in [int(mine.mine_id), coal_mine]:
		if id >= 0: session.call("move_mine_yard_in", region.session, number, id)
	await screen("region_map")
	var view: Control = current_scene
	view.set_mode("resources")
	view.select_position(site)
	await settle()
	var panel: VBoxContainer = view.works_panel
	var ids := {}
	for code: String in codes:
		choose(panel.kind_choice, code)
		panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
		await settle()
		# MET5S2: the works run in kind order, so a small bronze foundry leaves tin for the tinplate works.
		(panel._rate_rows[code] as SpinBox).value = 0.1 if code == "bronze_foundry" else 1.0
		await settle()
		check(not panel.kind_note.text.is_empty() and not panel.quote.is_empty(), "the " + code + " form and estimate " + panel.quote_error.text)
		var built: Dictionary = panel.build()
		if not check(built.get("ok", false), "the " + code + " is built " + JSON.stringify(built.get("error", {}))): return
		ids[code] = int(built.works_id)
	var read_works := func(wanted: int) -> Dictionary:
		for w: Dictionary in session.call("works_in", region.session, number).get("works", []):
			if int(w.works_id) == wanted: return w
		return {}
	while int(sandbox.state().day) < coal_arrival + 1:
		var one: Dictionary = sandbox.advance_days(1)
		if not check(one.get("ok", false), "a day on the way, day %d" % int(sandbox.state().day)): break
	for _round in 6:
		var step: Dictionary = sandbox.advance_days(2)
		check(step.get("ok", false), "two days " + JSON.stringify(step.get("error", {})).left(200))
		for id: int in [int(mine.mine_id), coal_mine]:
			if id >= 0: session.call("move_mine_yard_in", region.session, number, id)
	for code: String in codes:
		var w: Dictionary = read_works.call(int(ids[code]))
		print("MET5S works ", code, " ", w.get("status"), " ", w.get("reason"), " ", JSON.stringify(w.get("last")).left(300))
		view.inventory.select_factory(int(ids[code]))
		await settle()
		var shown := visible_text(view.inventory)
		print("MET5S shown ", code, " ", shown.replace("\n", " | ").left(700))
		var first_line: Control = find_label(view.inventory, tr({"tin_smelter_works": "works.zinc.ore", "bronze_foundry": "works.tin.tin", "tinplate_works": "works.tin.black_plate", "mercury_works": "works.zinc.ore"}[code]).get_slice("%s", 0))
		if first_line != null: await scroll_top_to(first_line)
		await shot("met5s2-works-%s.png" % code)


## MET5S2: a coal mine in region 3 (the coal hills) and `kg` of its coal shipped to `number`.
## Returns false when a step failed.
func coal_from_hills(number: int, kg: float = 30000.0) -> bool:
	var session: RefCounted = sandbox.session
	if not check(W3.finish_expeditions(sandbox, [3]), "the party of region 3 arrives"): return false
	if str(W2.region(sandbox.planet_state(), 3).get("stage", "")) != "established":
		check(sandbox.establish_base(3, "factory_site").get("ok", false), "factory site in region 3")
	check(region.set_region(3).get("ok", false), "show region 3")
	if hills_mine < 0:
		var coal := Vector2(-1, -1)
		for source: Dictionary in W3.source_positions(region):
			if str(source.material) == "fuel_carbon": coal = source.at
		if not check(coal.x >= 0, "region 3 has coal"): return false
		var survey: Dictionary = region.survey(coal)
		if not check(survey.get("ok", false), "survey the coal " + JSON.stringify(survey)): return false
		check(W2.advance_until(sandbox, int(survey.due_day) + 1), "the coal survey arrives")
		var site: Dictionary = session.call("mine_site_in", region.session, 3, int(coal.x), int(coal.y))
		if not check(site.get("ok", false), "the coal site " + JSON.stringify(site.get("error", {}))): return false
		var dug: Dictionary = session.call("build_mine_in", region.session, 3, int(site.deposit_id), 4.0)
		if not check(dug.get("ok", false), "a coal mine " + JSON.stringify(dug.get("error", {}))): return false
		hills_mine = int(dug.mine_id)
		session.call("set_mine_output_in", region.session, 3, hills_mine, "lots")
	for _round in 5:
		check(sandbox.advance_days(2).get("ok", false), "two days of digging")
		session.call("move_mine_yard_in", region.session, 3, hills_mine)
	# Region 4 lies beyond region 1 (no road from the hills): the coal goes 3 -> 1 -> 4.
	var hop := 1 if number == 4 else number
	var first: Dictionary = ship_coal(3, hop, kg)
	if first.is_empty(): return false
	coal_arrival = int(first.arrival_day)
	if hop != number:
		while int(sandbox.state().day) < coal_arrival + 1:
			if not check(sandbox.advance_days(1).get("ok", false), "a day on the way to region %d" % hop): return false
		var second: Dictionary = ship_coal(hop, number, kg)
		if second.is_empty(): return false
		coal_arrival = int(second.arrival_day)
	print("MET5S coal ", number, " arrives day ", coal_arrival)
	return true


## Ships `kg` of the largest coal lot of region `from` to `to` by road, through the screens' calls.
## Returns the quote (empty when it failed).
func ship_coal(from: int, to: int, kg: float) -> Dictionary:
	var row := {}
	for item: Dictionary in W2.region(sandbox.planet_state(), from).get("sources", []):
		if item.cargo == "coal" and float(item.get("kg", 0.0)) > float(row.get("kg", 0.0)): row = item
	if not check(not row.is_empty(), "coal can be shipped from region %d" % from): return {}
	var amount := minf(kg, floor(float(row.kg)) - 1.0)
	var sent: Dictionary = sandbox.send_shipment(from, to, "road", str(row.source), amount)
	if not check(sent.get("ok", false), "ship the coal %d -> %d: %s" % [from, to, JSON.stringify(sent.get("error", {})).left(300)]): return {}
	return sent


## The first visible label whose text begins with `prefix`.
func find_label(node: Node, prefix: String) -> Control:
	if node is CanvasItem and not (node as CanvasItem).visible: return null
	if node is Label and (node as Label).text.begins_with(prefix): return node as Control
	for child: Node in node.get_children():
		var found := find_label(child, prefix)
		if found != null: return found
	return null
