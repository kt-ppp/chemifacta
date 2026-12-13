extends "res://tests/sandbox_smoke_test.gd"
## FERM3S (docs/process/FERM3S.md): the 「膠と保存食」 tab and the glue and
## preserving works through their screens. Hide is limed, boiled and dried into
## gelatin, a tuber gives starch and meat is salted; no grade is named before
## its tests; a refused step changes nothing and the bench survives a save.
## The two works are built on the map, the animal supplies are ordered and the
## four markets read as the design has them. With a directory as the first
## argument it saves docs/godot/ferm3s-*.png.

const HOME := 1
const KINDS := ["glue_works", "preserving_works"]
const WARES := ["animal_glue", "edible_gelatin", "starch", "preserved_food"]
const REFUSALS := {"animal_glue": "no_animal_glue", "edible_gelatin": "no_edible_gelatin", "starch": "no_starch", "preserved_food": "no_preserved_food"}

var regions: Node
var bench_view: Control


func run() -> void:
	root.size = Vector2i(1280, 720)
	var arguments := OS.get_cmdline_user_args()
	if not arguments.is_empty(): capture_dir = arguments[0]
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	check(sandbox.start_new().get("ok", false), "FERM3S new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "FERM3S loan " + loan)
	PanelWork = load("res://scripts/research_panel_work.gd")
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	sandbox.research_time = true
	sandbox.background_compute = false
	await bench_flow()
	await transfer_flow()
	save_flow()
	sandbox.research_time = false
	sentences()
	await works_flow()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("FERM3S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


func shot(name: String) -> void:
	if capture_dir.is_empty() or DisplayServer.get_name() == "headless": return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ferm3s-" + name + ".png")) == OK, "FERM3S capture " + name)


## Internal text. The five undecided sentences read 「TODO(FERM3S)」 and are not
## looked for here.
func clean(node: Node, where: String) -> void:
	var text := met1c_text(node)
	for token in ["adv_panel.", "works.ferm3", "works.item.", "saved_text.", "regional_inventory.", "RUST_", "auto:", "%s", "%d", "{", "null"]:
		check(not text.contains(token), "FERM3S %s shows no internal text %s" % [where, token])


func press(view: Control, button: String) -> void:
	var control: Button = view.find_child(button, true, false)
	check(control != null and not control.disabled, "FERM3S %s can be pressed" % button)
	if control != null: control.pressed.emit()


func choose(view: Control, node_name: String, id: String) -> void:
	var control: OptionButton = view.find_child(node_name, true, false)
	check(control != null, "FERM3S the choice " + node_name)
	if control == null: return
	for index in control.item_count:
		if str(control.get_item_metadata(index)) == id:
			control.select(index)
			control.item_selected.emit(index)
			return
	var offered: Array = range(control.item_count).map(func(i: int): return str(control.get_item_metadata(i)))
	check(false, "FERM3S %s offers %s: %s" % [node_name, id, str(offered)])


func put(view: Control, node_name: String, value: float) -> void:
	var control: SpinBox = view.find_child(node_name, true, false)
	check(control != null, "FERM3S the value " + node_name)
	if control != null: control.value = value


func bring(control: Control) -> void:
	if control == null: return
	var node: Node = control.get_parent()
	while node != null:
		if node is ScrollContainer:
			await frames()
			(node as ScrollContainer).scroll_vertical += int(control.get_global_rect().position.y - (node as ScrollContainer).get_global_rect().position.y) - 8
		node = node.get_parent()
	await frames()


func work(view: Control, what: String) -> bool:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "FERM3S %s is requested: %s" % [what, view.status.text])
	if not response.get("ok", false):
		view.clear_draft()
		return false
	var job: Dictionary = PanelWork.pending(view.key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "FERM3S %s is done today" % what)
	else:
		check(job.get("expected_day") != null, "FERM3S %s is pending" % what)
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "FERM3S days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(view.key).is_empty(), "FERM3S %s has arrived" % what)
	check(not met1c_text(view.results).is_empty() and not met1c_text(view.records).is_empty(), "FERM3S %s is read and noted" % what)
	clean(view.results, what + " results")
	clean(view.records, what + " notebook")
	return true


func examine(view: Control, test: String) -> bool:
	choose(view, "AdvPvTest", test)
	press(view, "Adv_pv_examine")
	return await work(view, "the " + test + " test")


## The words of a grade or a keeping result that must wait for its tests.
func verdict_shown(view: Control) -> bool:
	return view.results.find_children("Adv*_Verdict", "", true, false).size() > 0


func bench_flow() -> void:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, "OpenChemistry"), "FERM3S the chemistry screen opens")
	await frames()
	var panel: Control = current_scene.find_child("ChemPanel", true, false)
	check(panel != null, "FERM3S the chemistry panel")
	if panel == null: return
	var tab: Button = panel.find_child("TabProvisions", true, false)
	check(tab != null and tab.text == tr("adv_panel.tab.provisions"), "FERM3S the tab")
	if tab == null: return
	tab.pressed.emit()
	await frames()
	var view: Control = panel.find_child("TabProvisionsView", true, false)
	check(view != null and view.visible, "FERM3S the tab's view")
	if view == null: return
	bench_view = view
	check(met1c_text(view).contains(tr("adv_panel.description.provisions")), "FERM3S the description")
	for col in ["AdvSamplesScroll", "AdvOperationsScroll", "AdvNotebookScroll"]:
		var scroll: Control = view.find_child(col, true, false)
		check(scroll != null and scroll.get_global_rect().end.x <= 1281 and scroll.size.x > 200, "FERM3S column fits: " + col)
	clean(view, "the bench")
	await shot("bench")

	# A refusal changes nothing.
	var before: String = view.session.export_json()
	choose(view, "AdvPvStock", "pv-hide")
	put(view, "AdvPvLimeTemperature", 95.0)
	press(view, "Adv_pv_lime")
	var refused: Dictionary = view.request_draft()
	check(not refused.get("ok", false) and view.status.text != "", "FERM3S a hot lime pit is refused: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending(view.key).is_empty(), "FERM3S the refusal changed nothing")
	view.clear_draft()
	put(view, "AdvPvLimeTemperature", 10.0)

	# Hide to gelatin.
	press(view, "Adv_pv_wash")
	press(view, "Adv_pv_lime")
	press(view, "Adv_pv_delime")
	put(view, "AdvPvWashWater", 400000.0)
	press(view, "Adv_pv_wash")
	if not await work(view, "the preparation"): return
	choose(view, "AdvPvBoilStock", "pv-hide")
	press(view, "Adv_pv_boil")
	if not await work(view, "the boil"): return
	press(view, "Adv_pv_clarify")
	press(view, "Adv_pv_clarify")
	if not await work(view, "the clarifying"): return
	press(view, "Adv_pv_evaporate")
	if not await work(view, "the thickening"): return
	press(view, "Adv_pv_dry_gelatin")
	if not await work(view, "the drying"): return
	check(not verdict_shown(view), "FERM3S no grade before the tests")
	var sheets := newest(view, "AdvPvSample", "-m-liquor-")
	choose(view, "AdvPvSample", sheets)
	if not await examine(view, "jelly"): return
	check(not verdict_shown(view), "FERM3S no grade after the jelly test alone")
	choose(view, "AdvPvSample", sheets)
	if not await examine(view, "ash"): return
	check(verdict_shown(view), "FERM3S the grade after both tests")
	await bring(view.results)
	await shot("gelatin")

	# Tuber to starch.
	press(view, "Adv_pv_rasp")
	if not await work(view, "the rasping"): return
	press(view, "Adv_pv_settle")
	if not await work(view, "the settling"): return
	choose(view, "AdvPvMilk", newest(view, "AdvPvMilk", ""))
	press(view, "Adv_pv_dry_starch")
	if not await work(view, "the starch drying"): return

	# Salted meat.
	choose(view, "AdvPvFood", "pv-meat")
	press(view, "Adv_pv_cure")
	if not await work(view, "the salting"): return
	check(not verdict_shown(view), "FERM3S no keeping result before a test")
	choose(view, "AdvPvSample", newest(view, "AdvPvSample", "-m-cured-"))
	if not await examine(view, "water_activity"): return
	check(verdict_shown(view), "FERM3S the keeping result after the test")
	await bring(view.results)
	await shot("curing")


## FIX5: the packed photographic gelatin goes to the plate bench, as research
## work both benches wait for.
func transfer_flow() -> void:
	var view := bench_view
	if view == null: return
	check(RT2.queue_everything(sandbox), "RT2 every request waits for this part")
	var sheets := newest(view, "AdvPvSample", "-m-liquor-")
	choose(view, "AdvPvLiquor", sheets)
	press(view, "Adv_pv_pack")
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "FIX5 the gelatin is packed: " + view.status.text)
	var job: Dictionary = PanelWork.pending("provisions")
	if not job.is_empty(): sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day)))
	view.refresh()
	await frames()
	var button: Button = view.find_child("AdvTransfer", true, false)
	check(button != null and button.text == tr("adv_panel.transfer.button"), "FIX5 the button")
	check(met1c_text(view).contains(tr("adv_panel.transfer.destination")), "FIX5 the destination label")
	choose(view, "AdvSources", "pv-lime")
	check(button.disabled, "FIX5 a supply jar stays")
	var packed := newest(view, "AdvSources", "-m-gelatin-")
	choose(view, "AdvSources", packed)
	var photo: RefCounted = workspace.ensure_adv("photo")
	var before: String = view.session.export_json()
	choose(view, "AdvDestination", "silicon")
	press(view, "AdvTransfer")
	check(view.status.text == tr("adv_panel.refusal.unsupported"), "FIX5 the silicon bench cannot take it: " + view.status.text)
	check(view.session.export_json() == before and PanelWork.pending("provisions").is_empty(), "FIX5 the refusal changed nothing")
	choose(view, "AdvDestination", "photo")
	press(view, "AdvTransfer")
	job = PanelWork.pending("provisions")
	check(not job.is_empty() and not PanelWork.pending("photo").is_empty(), "FIX5 both benches wait: " + view.status.text)
	if job.is_empty(): return
	check(view.session.export_json() == before and button.disabled, "FIX5 nothing has moved yet")
	check(workspace.save_workspace(SAVE).get("ok", false), "FIX5 saves while carrying")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "FIX5 loads while carrying: " + str(loaded.get("error", "")))
	check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "FIX5 days pass")
	check(PanelWork.pending("provisions").is_empty() and PanelWork.pending("photo").is_empty(), "FIX5 it has arrived")
	var ids := func(panel: String) -> Array:
		return workspace.ensure_adv(panel).get_state().get("bench", {}).get("lots", []).map(func(lot: Dictionary): return str(lot.id))
	check(not packed in ids.call("provisions"), "FIX5 the glue bench no longer has it")
	var moved: Array = ids.call("photo").filter(func(id: String): return id.begins_with("ph-m-moved-"))
	check(moved.size() == 1, "FIX5 the plate bench has it")
	var script: GDScript = load("res://scripts/adv_bench_view.gd")
	for tab: String in ["provisions", "photo"]:
		var shown: Control = script.new()
		shown.tab = tab
		root.add_child(shown)
		await frames()
		var noted := met1c_text(shown.records).contains(tr("saved_text.adv.bench_transfer"))
		check(noted == (tab == "provisions"), "FIX5 the record is the glue bench's: " + tab)
		if tab == "provisions":
			check(met1c_text(shown.records).contains(tr("adv_panel.transfer.route") % [tr("adv_panel.tab.provisions"), tr("adv_panel.tab.photo")]), "FIX6 the record names both benches: " + met1c_text(shown.records).replace("\n", " | ").left(300))
		clean(shown, "the %s bench after carrying" % tab)
		if tab == "photo" and moved.size() == 1:
			choose(shown, "AdvGelatin", str(moved[0]))
		shown.free()


## The last container offered whose name holds the given tag.
func newest(view: Control, node_name: String, tag: String) -> String:
	var control: OptionButton = view.find_child(node_name, true, false)
	if control == null: return ""
	var found := ""
	for index in control.item_count:
		var id := str(control.get_item_metadata(index))
		if tag.is_empty() or (id.contains(tag) and id.get_slice(tag, 1).is_valid_int()): found = id
	return found
	check(RT2.usual_day(sandbox), "RT2 the usual working day again")


func save_flow() -> void:
	var held: String = workspace.ensure_adv("provisions").export_json()
	check(workspace.save_workspace(SAVE).get("ok", false), "FERM3S the workspace saves")
	var loaded: Dictionary = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false), "FERM3S the workspace loads: " + str(loaded.get("error", "")))
	check(workspace.ensure_adv("provisions").export_json() == held, "FERM3S the bench is identical after reload")
	var decoded: Dictionary = Archive.decode(FileAccess.get_file_as_string(SAVE))
	var payload: Dictionary = JSON.parse_string(str(decoded.payload)) if decoded.payload is String else decoded.payload
	check(payload.erase("provisions_bench_json"), "FERM3S the save holds the bench")
	var older := FileAccess.open(SAVE, FileAccess.WRITE)
	older.store_string(str(Archive.encode(JSON.stringify(payload)).get("json", "")))
	older.close()
	loaded = workspace.load_workspace(SAVE)
	check(loaded.get("ok", false) and workspace.ensure_adv("provisions").get_state().get("bench") == null, "FERM3S a save without it loads with a new bench")


func sentences() -> void:
	var panel_script: GDScript = load("res://scripts/works_panel.gd")
	for entry: Array in [["glue_works", "no_hide_pieces"], ["glue_works", "no_animal_bone"], ["preserving_works", "no_animal_meat"]]:
		var lines: Array = panel_script.reason_lines({"kind": entry[0], "status": "stopped", "reason": entry[1]}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr("works.ferm3.reason." + str(entry[1])), "FERM3S stopped %s %s" % [entry[0], entry[1]])
	for code in ["hide_pieces", "animal_bone", "animal_meat"]:
		var lines: Array = panel_script.reason_lines({"kind": "glue_works", "status": "running", "last": {"ferm": {"limit": code}}}, 0)
		check(lines.size() == 1 and str(lines[0][0]) == tr("works.nitric.reduced"), "FERM3S short day " + code)
	check(panel_script.error_text({"error": {"kind": "works", "code": "off_specification", "ware": "starch"}}) == tr("works.ferm3.error.off_specification"), "FERM3S off the specification")
	for kind: String in KINDS:
		check(tr("works.legend").contains(tr("works.name." + kind)), "FERM3S the legend names " + kind)


func land_near(near: Vector2) -> Vector2:
	for step in range(0, 60):
		for offset: Vector2 in [Vector2(step, 0), Vector2(-step, 0), Vector2(0, step), Vector2(0, -step)]:
			var at := near + offset * 250.0
			var site: Dictionary = sandbox.session.call("works_site_in", regions.session, HOME, roundi(at.x), roundi(at.y))
			if site.get("ok", false) and bool(site.get("land", false)):
				return at
	return Vector2.INF


func works_flow() -> void:
	check(regions.set_region(HOME).get("ok", false), "FERM3S show home")
	regions.refresh_view()
	await navigate("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	await frames()
	var legend: String = tr("works.legend")
	for glyph: String in ["♨", "⌂"]:
		check(legend.count(glyph) == 1, "FERM3S the glyph %s is used once" % glyph)
	var at := land_near(Vector2(12000, 12000))
	check(at != Vector2.INF, "FERM3S a land point")
	if at == Vector2.INF: return
	map_view.select_position(at)
	await frames()
	var panel: VBoxContainer = map_view.works_panel
	var built := {}
	for kind: String in KINDS:
		var listed := false
		for index in panel.kind_choice.item_count:
			if panel.kind_choice.get_item_metadata(index) == kind:
				panel.kind_choice.select(index)
				panel.kind_choice.item_selected.emit(index)
				listed = true
		check(listed, "FERM3S the build form offers " + kind)
		await frames()
		check(panel.kind_note.text == tr("works.ferm3.description." + kind), "FERM3S the description of " + kind)
		if kind == "preserving_works":
			var cure: OptionButton = panel.ferm.cure
			# PH1g: the form starts on tubers.
			check(not cure.disabled and not (panel.ferm.meat_note as Control).visible, "FERM3S the form starts on tubers")
			choose(panel, "WorksFormFermPreserveFood", "meat")
			check(cure.disabled and (panel.ferm.meat_note as Control).visible, "FERM3S meat is only salted")
			choose(panel, "WorksFormFermPreserveFood", "tuber")
			check(not cure.disabled and not (panel.ferm.meat_note as Control).visible, "FERM3S a tuber may be pickled")
			choose(panel, "WorksFormFermPreserveFood", "meat")
		panel.requote()
		await frames()
		check(not panel.quote.is_empty(), "FERM3S %s is quoted: %s" % [kind, panel.quote_error.text])
		clean(panel, "the form of " + kind)
		if panel.quote.is_empty(): continue
		await bring(panel.kind_choice)
		await shot("form-" + kind.trim_suffix("_works"))
		var reply: Dictionary = panel.build()
		check(reply.get("ok", false), "FERM3S build %s: %s" % [kind, JSON.stringify(reply.get("error", {}))])
		if reply.get("ok", false): built[kind] = int(reply.works_id)
		await frames()
	check(sandbox.advance_days(40).get("ok", false), "FERM3S forty days")
	await navigate("region_map")
	var inventory: VBoxContainer = current_scene.inventory
	inventory.refresh()
	await frames()
	var title: Label = inventory.find_child("AnimalOrderTitle", true, false)
	check(title != null and title.text == tr("regional_inventory.animal.title"), "FERM3S the order heading")
	var amounts := {"hide": 500.0, "bone": 100.0, "meat": 500.0}
	for code: String in amounts:
		var spin: SpinBox = inventory.find_child("AnimalOrderKg_" + code, true, false)
		check(spin != null, "FERM3S the order of " + code)
		if spin != null:
			spin.value = amounts[code]
			check(inventory.set_animal_order(code, spin).get("ok", false), "FERM3S order %s: %s" % [code, inventory.status.text])
	await frames()
	var refused: Dictionary = sandbox.session.call("set_animal_order_in", regions.session, HOME, "horn", 1.0)
	check(not refused.get("ok", false), "FERM3S an unknown supply is refused")
	check(sandbox.advance_days(20).get("ok", false), "FERM3S twenty days of supply")
	await navigate("region_map")
	inventory = current_scene.inventory
	inventory.refresh()
	await frames()
	check(inventory.find_child("AnimalLastBuy_hide", true, false) != null, "FERM3S yesterday's purchase")
	await bring(inventory.find_child("AnimalOrderTitle", true, false))
	await shot("orders")
	for kind: String in built:
		inventory.select_factory(built[kind])
		await frames()
		var shown := met1c_text(inventory)
		check(shown.contains(tr("works.name." + kind)), "FERM3S the list names " + kind)
		# The preserving works runs; the glue works shows its day or why it stopped
		# (it needs coal to boil, which this region may not have).
		var day_shown := inventory.find_child("WorksFermFeed_%d" % built[kind], true, false) != null
		if kind == "preserving_works":
			check(day_shown, "FERM3S the preserving works shows its day")
		else:
			var stopped := ["no_hide_pieces", "no_animal_bone"].any(func(code: String): return shown.contains(tr("works.ferm3.reason." + code)))
			check(day_shown or stopped or shown.contains(tr("works.reason.no_fuel")), "FERM3S the glue works shows its day or its stop")
		clean(inventory, "the details of " + kind)
		await bring(inventory.find_child("WorksFermSize_%d" % built[kind], true, false))
		await shot("details-" + kind.trim_suffix("_works"))
	# The markets, and a sale of what the warehouse holds.
	var read: Dictionary = sandbox.session.works_in(regions.session, HOME)
	for ware: String in WARES:
		inventory.petroleum_market_rows(read, ware)
		var market: Label = inventory.find_child(str(inventory.PETROLEUM_WARES[ware].node) + "IncumbentsTitle", true, false)
		if ware != "starch":
			check(market != null and market.text == tr("works.item." + ware), "FERM3S the market of " + ware)
	var starch_reply: Dictionary = inventory.sell_petroleum("starch")
	check(not starch_reply.get("ok", false) and inventory.status.text == tr("works.ferm3.error.no_starch"), "FERM3S no starch to sell: " + inventory.status.text)
	await bring(inventory.find_child("AnimalGlueIncumbentsTitle", true, false))
	await shot("markets")
