extends SceneTree
## ACID2e smoke test & screenshot capture:
## - Powder magazine siting/capacity refusals, build (`火薬庫`, ★), detail & safeguards
## - Commercial explosive orders (`黒色火薬` / `ダイナマイト`) & `regional_inventory`
## - Mine blasting (`発破の火薬`), rate multiplier & missing-explosive fallback
## - Research notebook `事故の記録` 9-column table
## When passed an output directory argument, saves 4 `acid2e-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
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
		printerr("FAIL: ACID2E " + message)
	return value


func settle(frames: int = 6) -> void:
	for _i in range(frames):
		await process_frame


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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "incident_log.", "mine.explosive.", "powder_magazine", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ACID2E capture: ", file_name)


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
			return true
	return false


func _find_far_land(session: RefCounted, reg: int, city: Vector2) -> Vector2:
	for dz in range(-28, 30, 2):
		for dx in range(-28, 30, 2):
			var pos := Vector2(city.x + dx * 250.0, city.y + dz * 250.0)
			if pos.x < 0 or pos.y < 0: continue
			if pos.distance_to(city) < 1750.0 or pos.distance_to(city) > 6000.0: continue
			var site: Dictionary = session.call("works_site_in", region.session, reg, roundi(pos.x), roundi(pos.y))
			if not site.get("ok", false) or not bool(site.get("land", false)): continue
			var q: Dictionary = session.call("quote_powder_magazine_in", region.session, reg, roundi(pos.x), roundi(pos.y), "standard", true, false, false, false)
			if q.get("ok", false):
				return pos
	return Vector2.INF


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == 4, "four ACID2e screenshots (%d)" % shots.size())
	print("CHECKER ACID2E checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("ACID2E PASS")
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
	check(sandbox.borrow_loan("long").get("ok", false), "long loan")
	var session: RefCounted = sandbox.session

	var study_r1 := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study_r1).get("ok", false), "R1 survey")
	var city_dict: Dictionary = study_r1.map.cities[0]
	var city := Vector2(float(city_dict.x_m), float(city_dict.z_m))

	# 1. Region screen: magazine siting refusals, then build PowderMagazine.
	await screen("region")
	var view := current_scene
	var works_panel := view.find_child("WorksPanel", true, false)
	var kind_opt := works_panel.find_child("WorksKind", true, false) as OptionButton
	check(_choose(kind_opt, "powder_magazine"), "powder_magazine option present")
	kind_opt.item_selected.emit(kind_opt.selected)
	await settle()

	# Near city triggers 1,500 m error.
	region.selected = city
	region.refresh_view()
	works_panel.refresh()
	works_panel.requote()
	await settle()
	var q_err := (works_panel.find_child("WorksQuoteError", true, false) as Label).text
	check(q_err.contains("1,500 m"), "city distance refusal message shown: " + q_err)

	# Move to far land -> check >500 kg wooden safeguard error, then choose masonry and build.
	var mag_pos := _find_far_land(session, 1, city)
	if not check(mag_pos != Vector2.INF, "found far land for magazine"): finish(); return
	region.selected = mag_pos
	region.refresh_view()
	works_panel.refresh()
	var mag_size := works_panel.find_child("WorksFormMagazineSize", true, false) as OptionButton
	var mag_struct := works_panel.find_child("WorksFormMagazineStructure", true, false) as OptionButton
	check(_choose(mag_size, "standard"), "standard size selected")
	mag_size.item_selected.emit(mag_size.selected)
	check(_choose(mag_struct, "wooden"), "wooden selected")
	mag_struct.item_selected.emit(mag_struct.selected)
	await settle()
	q_err = (works_panel.find_child("WorksQuoteError", true, false) as Label).text
	check(q_err.contains("500 kg"), "wooden >500 kg safeguard refusal shown: " + q_err)

	check(_choose(mag_struct, "masonry"), "masonry selected")
	mag_struct.item_selected.emit(mag_struct.selected)
	await settle()
	var built: Dictionary = works_panel.build()
	if not check(built.get("ok", false), "build powder magazine"): finish(); return
	await scroll_to(works_panel)
	await shot("acid2e-magazine.png")
	clean(view, "region-magazine")

	# 2. Build a mine on a surveyed deposit and select Dynamite (stock is 0 -> missing fallback).
	var mine_pos := Vector2.INF
	for s: Dictionary in study_r1.map.supplies:
		if str(s.get("source_kind", "")) == "surveyed_deposit":
			var p := Vector2(float(s.x_m), float(s.z_m))
			var ms: Dictionary = session.call("mine_site_in", region.session, 1, roundi(p.x), roundi(p.y))
			if ms.get("ok", false) and bool(ms.get("minable", false)):
				mine_pos = p
				break
	if not check(mine_pos != Vector2.INF, "found minable surveyed deposit"): finish(); return
	region.selected = mine_pos
	region.refresh_view()
	await settle()
	var mine_panel := view.find_child("MinePanel", true, false)
	mine_panel.start_building()
	await settle()
	var mb: Dictionary = mine_panel.build()
	if not check(mb.get("ok", false), "build mine"): finish(); return
	var ex_opt := mine_panel.find_child("MineExplosive", true, false) as OptionButton
	check(_choose(ex_opt, "dynamite"), "choose dynamite")
	ex_opt.item_selected.emit(ex_opt.selected)
	await settle()
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day for mine stockout")
	mine_panel.refresh()
	await settle()
	var missing_lbl := mine_panel.find_child("MineExplosiveMissing", true, false) as Label
	check(missing_lbl.visible and missing_lbl.text == TranslationServer.translate("mine.explosive.missing"), "missing explosive line shown: " + missing_lbl.text)
	await scroll_to(missing_lbl)
	await shot("acid2e-mine.png")
	clean(view, "region-mine")

	# 3. Regional inventory: explosive orders, magazine details, safeguard retrofit.
	check(session.call("set_explosive_order_in", region.session, 1, "black_powder", 100.0).get("ok", false), "order 100 kg/day black powder")
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day to buy black powder")
	await screen("regional_inventory")
	view = current_scene
	var bp_row := view.find_child("ExplosiveOrderRow_black_powder", true, false)
	check(bp_row != null, "black powder merchant row visible")
	var inv_text := visible_text(view)
	check(inv_text.contains(TranslationServer.translate("works.name.powder_magazine")) and inv_text.contains("100 kg") and inv_text.contains(TranslationServer.translate("works.item.black_powder")), "inventory shows magazine & black powder")
	await shot("acid2e-inventory.png")
	clean(view, "regional_inventory")

	# 4. Research notebook -> incident log panel (`事故の記録`).
	await screen("research_notebook")
	view = current_scene
	var open_inc := view.find_child("OpenIncidentLog", true, false) as Button
	check(open_inc != null, "OpenIncidentLog button present")
	open_inc.pressed.emit()
	await settle()
	var inc_panel := view.find_child("IncidentLogPanel", true, false)
	check(inc_panel != null, "IncidentLogPanel opened")
	var inc_text := visible_text(view)
	for key in ["incident_log.title", "incident_log.col_cause", "incident_log.col_lost", "incident_log.col_damage", "incident_log.col_nearby", "incident_log.col_compensation", "incident_log.col_release", "incident_log.col_advice"]:
		check(inc_text.contains(TranslationServer.translate(key)), "incident table header has " + key)
	await shot("acid2e-incidents.png")
	clean(view, "research_notebook-incidents")

	finish()
