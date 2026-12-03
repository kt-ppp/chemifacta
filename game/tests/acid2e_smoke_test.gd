extends SceneTree
## ACID2e smoke test & screenshot capture:
## - Powder magazine siting/capacity refusals, build (`火薬庫`, ★), detail & safeguards
## - Commercial explosive orders (`黒色火薬` / `ダイナマイト`) & `regional_inventory`
## - Mine blasting (`発破の火薬`), rate multiplier & missing-explosive fallback
## - Research notebook `事故の記録` 9-column table
## When passed an output directory argument, saves 7 `acid2e-*.png` screenshots and 2 `txt3-*.png` ones (the mine on a day without powder, the incident log after the safeguards are fitted).
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node


## The region seed (the sandbox home region is generated from it, and the
## accident draw uses it) whose daily draw for the first works of region 1 falls under
## the magazine accident rate on day 5 (an external fire): found by scanning
## `daily_uniform(region_seed(seed, 1), day, tag, 3_000_000_001)`.
const ACCIDENT_SEED := 24271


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
		check(shots.size() == 9, "nine ACID2e/TXT3 screenshots (%d)" % shots.size())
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

	if not check(sandbox.start_new(123, null, ACCIDENT_SEED).get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "long loan")
	var session: RefCounted = sandbox.session

	var study_r1 := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study_r1).get("ok", false), "R1 survey")
	var city_dict: Dictionary = study_r1.map.cities[0]
	var city := Vector2(float(city_dict.x_m), float(city_dict.z_m))

	# 1. Region screen: magazine siting refusals, then build PowderMagazine.
	await screen("region_map")
	var view := current_scene
	view.set_mode("resources")
	var works_panel: VBoxContainer = view.works_panel
	var kind_opt := works_panel.find_child("WorksKind", true, false) as OptionButton
	check(_choose(kind_opt, "powder_magazine"), "powder_magazine option present")
	kind_opt.item_selected.emit(kind_opt.selected)
	await settle()

	# Near city triggers 1,500 m error.
	view.select_position(city)
	works_panel.requote()
	await settle()
	var q_err := (works_panel.find_child("WorksQuoteError", true, false) as Label).text
	check(q_err.contains("1,500 m"), "city distance refusal message shown: " + q_err)

	# Move to far land -> check >500 kg wooden safeguard error, then choose masonry and build.
	var mag_pos := _find_far_land(session, 1, city)
	if not check(mag_pos != Vector2.INF, "found far land for magazine"): finish(); return
	view.select_position(mag_pos)
	await settle()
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
	await scroll_top_to(works_panel.find_child("WorksFormMagazineSize", true, false).get_parent())
	await shot("acid2e-magazine.png")
	clean(view, "region-magazine")
	var built: Dictionary = works_panel.build()
	if not check(built.get("ok", false), "build powder magazine"): finish(); return
	var mag_id := int(built.get("works_id", 0))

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
	view.select_position(mine_pos)
	await settle()
	var mine_panel: VBoxContainer = view.mine_panel
	var mine_site: Dictionary = session.call("mine_site_in", region.session, 1, roundi(mine_pos.x), roundi(mine_pos.y))
	var mb: Dictionary = session.call("build_mine_in", region.session, 1, int(mine_site.deposit_id), 5.0)
	if not check(mb.get("ok", false), "build mine " + str(mb)): finish(); return
	view.refresh()
	await settle()
	var ex_opt := mine_panel.find_child("MineExplosive", true, false) as OptionButton
	check(_choose(ex_opt, "dynamite"), "choose dynamite")
	ex_opt.item_selected.emit(ex_opt.selected)
	await settle()
	# TXT3: before a day without powder, the rate is the blasting one (「火薬なしの …倍」).
	var eff_lbl := mine_panel.find_child("MineExplosiveEfficiency", true, false) as Label
	var mine_row: Dictionary = session.call("mines_in", region.session, 1).get("mines", [{}])[0]
	var mult := float(mine_row.get("explosive_multiplier", 1.0))
	check(mult > 1.0 and not bool(mine_row.get("missing_explosive", true)), "dynamite multiplies the rate before a stockout: " + str(mine_row))
	check(eff_lbl != null and eff_lbl.visible and eff_lbl.text == TranslationServer.translate("mine.explosive.efficiency") % ["%.2f" % float(mine_row.t_per_person_day), "%.2f" % mult], "efficiency line before a day without powder: " + (eff_lbl.text if eff_lbl != null else "-"))
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day for mine stockout")
	view.refresh()
	await settle()
	# TXT3: on the day with no powder the line says what powder would give.
	var plain_row: Dictionary = session.call("mines_in", region.session, 1).get("mines", [{}])[0]
	check(bool(plain_row.get("missing_explosive", false)) and is_equal_approx(float(plain_row.t_per_person_day) * mult, float(mine_row.t_per_person_day)), "the day without powder shows the plain rate: " + str(plain_row))
	check(eff_lbl.text == TranslationServer.translate("mine.explosive.efficiency_missing") % ["%.2f" % float(plain_row.t_per_person_day), "%.2f" % mult], "efficiency line on a day without powder: " + eff_lbl.text)
	var missing_lbl := mine_panel.find_child("MineExplosiveMissing", true, false) as Label
	check(missing_lbl.visible and missing_lbl.text == TranslationServer.translate("mine.explosive.missing"), "missing explosive line shown: " + missing_lbl.text)
	await scroll_top_to(mine_panel)
	await shot("acid2e-mine.png")
	await shot("txt3-mine-no-powder.png")
	clean(view, "region-mine")

	# 3. Regional inventory: explosive orders, magazine details, safeguard retrofit.
	check(session.call("set_explosive_order_in", region.session, 1, "black_powder", 100.0).get("ok", false), "order 100 kg/day black powder")
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day to buy black powder")
	await screen("region_map")
	view = current_scene
	view.set_mode("resources")
	var inv: VBoxContainer = view.inventory
	await settle()
	inv.select_factory(mag_id)
	await settle()
	var bp_row := inv.find_child("ExplosiveOrderRow_black_powder", true, false)
	check(bp_row != null, "black powder merchant row visible")
	var inv_text := visible_text(view)
	check(inv_text.contains(TranslationServer.translate("works.name.powder_magazine")) and inv_text.contains(TranslationServer.translate("works.item.black_powder")), "inventory shows magazine & black powder")
	clean(view, "regional_inventory")

	# 3b. The accident the seed brings on the purchase day: an external fire at
	# the magazine, recorded, announced, and the works stopped until repaired.
	var inc_read: Dictionary = session.call("incidents_in", region.session)
	var inc_rows: Array = inc_read.get("incidents", [])
	check(inc_rows.size() == 1, "one incident recorded (%d)" % inc_rows.size())
	if inc_rows.size() == 1:
		var row: Dictionary = inc_rows[0]
		check(str(row.kind) == "magazine" and str(row.cause) == "external_fire" and int(row.facility_id) == mag_id, "magazine external fire: " + str(row))
		check(float(row.lost_kg) > 0.0 and (row.advice as Array).has("lightning_conductor"), "loss and applicable advice recorded")
	await screen("planet")
	view = current_scene
	if inc_rows.size() == 1:
		check(view.notices.text.contains(TranslationServer.translate("region.refresh.day_label_text") % int(inc_rows[0].day)), "the notice and the log show the same day: " + view.notices.text)
	check(view.notices.text.contains(TranslationServer.translate("incident.cause.external_fire")) and view.notices.text.contains(TranslationServer.translate("works.name.powder_magazine")), "the day's notice names the cause: " + view.notices.text)
	await shot("acid2e-notice.png")
	await screen("region_map")
	view = current_scene
	view.set_mode("resources")
	inv = view.inventory
	inv.select_factory(mag_id)
	await settle()
	var repair_btn := inv.find_child("WorksRepair_%d" % mag_id, true, false) as Button
	check(repair_btn != null and repair_btn.visible, "repair button on the damaged magazine")
	await scroll_top_to(inv.find_child("RegionalWorks_%d" % mag_id, true, false))
	check(visible_text(view).contains(TranslationServer.translate("works.reason.damaged")), "damaged state shown")
	await shot("acid2e-damaged.png")
	clean(view, "region-damaged")
	if repair_btn != null:
		await scroll_to(repair_btn)
		await shot("acid2e-repair.png")
	var repaired: Dictionary = session.call("repair_works_in", region.session, 1, mag_id)
	check(repaired.get("ok", false) and int(repaired.get("silver", 0)) > 0, "repair paid: " + str(repaired))
	var after_repair: Dictionary = session.call("works_in", region.session, 1)
	var still_damaged := false
	for w: Dictionary in after_repair.get("works", []):
		if int(w.works_id) == mag_id and w.get("damaged") != null:
			still_damaged = true
	check(not still_damaged, "the magazine is repaired")
	await screen("region_map")
	view = current_scene
	view.set_mode("resources")
	inv = view.inventory
	inv.select_factory(mag_id)
	await settle()
	check(inv.find_child("WorksRepair_%d" % mag_id, true, false) == null, "no repair button once repaired")
	check(inv.find_child("WorksMagLightningBtn_%d" % mag_id, true, false) != null and inv.find_child("WorksMagMoundBtn_%d" % mag_id, true, false) != null, "safeguard retrofit buttons shown")
	var held := inv.find_child("WorksMagBp_%d" % mag_id, true, false) as Label
	check(held != null and held.text.contains(TranslationServer.translate("works.item.black_powder")), "black powder line in the magazine detail")
	await scroll_top_to(inv.find_child("RegionalWorks_%d" % mag_id, true, false))
	await shot("acid2e-inventory.png")
	clean(view, "regional_inventory-after-repair")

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
	var lightning_line := TranslationServer.translate("incident_log.advice.lightning_conductor")
	var mound_line := TranslationServer.translate("incident_log.advice.earth_mound")
	var separate_line := TranslationServer.translate("incident_log.advice.separate_storage")
	check(inc_text.contains(lightning_line) and inc_text.contains(mound_line) and inc_text.contains(separate_line), "the log advises the safeguards the magazine has not got")
	await shot("acid2e-incidents.png")
	clean(view, "research_notebook-incidents")

	# TXT3: once the lightning conductor and the earth mound are fitted, the
	# log no longer advises them; the separate storage is still advised.
	check(session.call("add_magazine_lightning_in", region.session, 1, mag_id).get("ok", false), "lightning conductor fitted")
	check(session.call("add_magazine_mound_in", region.session, 1, mag_id).get("ok", false), "earth mound fitted")
	var inc_after: Array = session.call("incidents_in", region.session).get("incidents", [])
	check(inc_after.size() == 1 and not (inc_after[0].advice as Array).has("lightning_conductor") and not (inc_after[0].advice as Array).has("earth_mound") and (inc_after[0].advice as Array).has("separate_storage"), "the view keeps only the safeguards not fitted: " + str(inc_after))
	open_inc.pressed.emit()
	await settle()
	inc_text = visible_text(view)
	check(not inc_text.contains(lightning_line) and not inc_text.contains(mound_line) and inc_text.contains(separate_line), "the log advises only the separate storage now: " + inc_text)
	await shot("txt3-incidents-advice.png")
	clean(view, "research_notebook-incidents-after-fit")

	finish()
