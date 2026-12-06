extends SceneTree
## ACID2d-2 smoke test & screenshot capture:
## - Coke oven split tar/liquor disposal & gas scrubber retrofit
## - Ammonium sulfate works (`硫安工場`, map mark ▷, heat note & mother liquor)
## - Quantitative ammonia assay (`アンモニアを定量する`) on FertilizerPanel
## - Generalized fertilizer sell dialog & `肥料（硫安）` N market sale
## - Leblanc HCl packed absorber confirm dialog, detail rows, water range & `塩酸`
## - Location comparison (`過リン酸石灰` vs `硫安`) gating + distinct rankings
## When passed an output directory argument, saves 5 `acid2d2-*.png` screenshots.
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var sandbox: Node
var region: Node
var notes: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: ACID2D2 " + message)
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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "fertilizer_panel.", "factory_operation.", "ammonium_sulfate_works", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ACID2D2 capture: ", file_name)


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


func _find_site_for_works(session: RefCounted, reg: int, near: Vector2, exclude: Vector2, kind: String, min_dist_from_exclude: float = 1000.0) -> Vector2:
	var candidates: Array[Vector2] = [
		near,
		Vector2(34000, 6000),
		Vector2(32000, 8000),
		Vector2(22000, 30000),
		Vector2(24000, 28000),
		Vector2(18000, 28000),
		Vector2(8000, 32000),
		Vector2(8000, 8000),
		Vector2(32000, 32000),
	]
	for pos: Vector2 in candidates:
		if pos == Vector2.INF: continue
		if exclude != Vector2.INF and pos.distance_to(exclude) < min_dist_from_exclude:
			continue
		var site: Dictionary = session.call("works_site_in", region.session, reg, roundi(pos.x), roundi(pos.y))
		if not site.get("ok", false) or not bool(site.get("land", false)):
			continue
		var q: Dictionary
		if kind == "ammonium_sulfate_works":
			q = session.call("quote_ammonium_sulfate_works_in", region.session, reg, roundi(pos.x), roundi(pos.y), 1.0, "coal", "liquor")
		else:
			q = session.call("quote_works_in", region.session, reg, kind, roundi(pos.x), roundi(pos.y), 10.0, -1)
		if q.get("ok", false):
			return pos
	return Vector2.INF


func _works_by_id(session: RefCounted, reg: int, works_id: int) -> Dictionary:
	var read: Dictionary = session.call("works_in", region.session, reg)
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == works_id:
			return w
	return {}


func _factory_by_id(_reg: int, factory_id: int) -> Dictionary:
	for f: Dictionary in sandbox.regional_state().get("factories", []):
		if int(f.get("id", -1)) == factory_id:
			return f
	return {}


func _text_of(view: Node, node_name: String) -> String:
	var node := view.find_child(node_name, true, false)
	return str(node.text) if node is Label or node is Button else ""


func _select_bench_warehouse(row: Dictionary, item_key: String) -> bool:
	var src: OptionButton = row.sources
	for i in range(row.items.size()):
		var meta: Dictionary = row.items[i]
		if str(meta.get("kind", "")) == "warehouse" and str(meta.get("key", "")) == item_key:
			src.select(i)
			src.item_selected.emit(i)
			return true
	return false


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == 5, "five ACID2d-2 screenshots (%d)" % shots.size())
	print("CHECKER ACID2D2 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("ACID2D2 PASS")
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
	notes = root.get_node("NotebookWorkspace")

	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	sandbox.background_compute = false
	sandbox.research_time = false
	check(sandbox.borrow_loan("long").get("ok", false), "long loan for facilities")
	check(sandbox.borrow_loan("medium").get("ok", false), "medium loan")
	check(sandbox.borrow_loan("small").get("ok", false), "small loan")
	var session: RefCounted = sandbox.session

	# 1. Explore R2 (port) & R3 (hills), survey R1 sources, build R1 Leblanc + LeadChamber.
	check(sandbox.send_expedition(2).get("ok", false), "expedition R2")
	check(sandbox.send_expedition(3).get("ok", false), "expedition R3")
	if not check(W3.finish_expeditions(sandbox, [2, 3]), "R2 and R3 expeditions arrived"): finish(); return
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "establish R2")
	check(sandbox.establish_base(3, "factory_site").get("ok", false), "establish R3")

	var study_r1 := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study_r1).get("ok", false), "R1 survey")
	var lc_comp: Dictionary = sandbox.compare_lead_chamber_sites(notes.ensure_sulfuric().get_state().pilot_conditions, 1.0)
	if not check(lc_comp.get("ok", false) and not lc_comp.get("sites", []).is_empty(), "lead chamber sites in R1"): finish(); return
	var r1_cand := int(lc_comp.sites[0].candidate_id)
	var leb_built: Dictionary = sandbox.build_factory(r1_cand, "leblanc", 0.995, 1.0)
	if not check(leb_built.get("ok", false), "build Leblanc factory in R1: " + JSON.stringify(leb_built.get("error", {}))): finish(); return
	var leb_id := int(leb_built.factory_id)
	var lc_built: Dictionary = sandbox.build_lead_chamber(r1_cand, notes.ensure_sulfuric().get_state().pilot_conditions, 1.0)
	check(lc_built.get("ok", false), "build Lead Chamber in R1")

	# 2. Check LocationStudy gating BEFORE rock/ammonia assays and BEFORE R1 CokeOvens.
	await screen("location_study")
	var pre_study := current_scene
	_choose(pre_study.route, "superphosphate")
	pre_study.route.item_selected.emit(pre_study.route.selected)
	pre_study.refresh()
	await settle()
	check(bool(pre_study.selected().get("unestimated", false)), "SSP unestimated before rock assay")
	check(pre_study.recovery_note.text == tr("location_study.superphosphate.unestimated"), "SSP unestimated note before assay: " + pre_study.recovery_note.text)
	_choose(pre_study.route, "ammonium_sulfate")
	pre_study.route.item_selected.emit(pre_study.route.selected)
	pre_study.refresh()
	await settle()
	check(bool(pre_study.selected().get("unestimated", false)), "AS unestimated before ammonia assay")
	check(pre_study.recovery_note.text in [tr("location_study.ammonium_sulfate.unestimated_liquor"), tr("location_study.ammonium_sulfate.no_coke_ovens")], "AS unestimated note before assay: " + pre_study.recovery_note.text)

	# 3. Port R2 imports phosphate rock -> ship to R1; R1 builds far CokeOvens (on connected candidate) for later AS comparison.
	var r1_city := Vector2(float(region.dto.cities[0].x_m), float(region.dto.cities[0].z_m))
	var far_r1 := r1_city
	var max_d := -1.0
	for s_entry: Dictionary in lc_comp.sites:
		var p := Vector2(float(s_entry.x_m), float(s_entry.z_m))
		if p.distance_to(r1_city) > max_d:
			max_d = p.distance_to(r1_city)
			far_r1 = p
	check(max_d > 1000.0, "R1 far connected site found (%d m)" % roundi(max_d))
	var oven_r1: Dictionary = session.call("build_works_in", region.session, 1, "coke_ovens", roundi(far_r1.x), roundi(far_r1.y), 10.0, -1)
	check(oven_r1.get("ok", false), "build R1 coke ovens at far site")

	check(region.set_region(2).get("ok", false), "show R2 port")
	check(session.call("set_fertilizer_feed_order_in", region.session, 2, "phosphate_rock", 10.0).get("ok", false), "R2 phosphate rock buy order")
	check(sandbox.advance_days(4).get("ok", false), "advance 4 days for R2 rock import & R1 acid")
	var rock_src := W2.source(W2.region(sandbox.planet_state(), 2), "phosphate_rock")
	if not check(not rock_src.is_empty(), "R2 phosphate_rock source present"): finish(); return
	var rock_kg := minf(8000.0, floor(float(rock_src.get("kg", 0.0)) - 1.0))
	check(sandbox.send_shipment(2, 1, "road", str(rock_src.source), rock_kg).get("ok", false), "ship phosphate_rock R2 -> R1")

	# 4. Hills R3: survey & build coal mine (lots), build CokeOvens + scrubber, receive R1 sulfuric acid.
	check(region.set_region(3).get("ok", false), "show R3 hills")
	var coal_surv: Dictionary = region.survey(Vector2(12500, 30000))
	if not check(coal_surv.get("ok", false), "survey R3 coal"): finish(); return
	check(W2.advance_until(sandbox, int(coal_surv.due_day) + 1), "advance until R3 coal survey arrives")
	region.refresh_view()
	var coal_site: Dictionary = session.call("mine_site_in", region.session, 3, 12500, 30000)
	if not check(coal_site.get("ok", false), "R3 coal deposit found"): finish(); return
	var coal_mine: Dictionary = session.call("build_mine_in", region.session, 3, int(coal_site.deposit_id), 5.0)
	if not check(coal_mine.get("ok", false), "build R3 coal mine: " + JSON.stringify(coal_mine.get("error", {}))): finish(); return
	var coal_mine_id := int(coal_mine.mine_id)
	check(session.call("set_mine_output_in", region.session, 3, coal_mine_id, "lots").get("ok", false), "R3 coal mine lots")
	check(sandbox.advance_days(1).get("ok", false), "dig 1 day of R3 coal")
	check(session.call("move_mine_yard_in", region.session, 3, coal_mine_id).get("ok", false), "move R3 coal seams to warehouse")

	var hills_ovens_pos := Vector2(15000, 30000)
	var oven_r3: Dictionary = session.call("build_works_in", region.session, 3, "coke_ovens", roundi(hills_ovens_pos.x), roundi(hills_ovens_pos.y), 5.0, -1)
	if not check(oven_r3.get("ok", false), "build R3 coke ovens"): finish(); return
	var oven_r3_id := int(oven_r3.works_id)
	check(session.call("add_scrubber_in", region.session, 3, oven_r3_id).get("ok", false), "attach R3 scrubber")
	for _d in range(3):
		for m_item: Dictionary in session.call("mines_in", region.session, 3).get("mines", []):
			if float(m_item.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, 3, int(m_item.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance 1 day for R3 coke & scrubber")

	var acid_src := W2.source(W2.region(sandbox.planet_state(), 1), "sulfuric_acid")
	if not check(not acid_src.is_empty(), "R1 chamber sulfuric_acid source present"): finish(); return
	var acid_ship_kg := minf(6000.0, floor(float(acid_src.get("kg", 0.0)) - 1.0))
	check(sandbox.send_shipment(1, 3, "road", str(acid_src.source), acid_ship_kg).get("ok", false), "ship R1 sulfuric_acid R1 -> R3")

	# 5. Build Ammonium Sulfate Works in R3 via region_map WorksPanel!
	var as_pos := _find_site_for_works(session, 3, Vector2(20000, 30000), hills_ovens_pos, "ammonium_sulfate_works", 1500.0)
	if not check(as_pos != Vector2.INF, "R3 AS works land site"): finish(); return
	await screen("region_map")
	var map_view: Control = current_scene
	map_view.set_mode("resources")
	map_view.select_position(as_pos)
	await settle()
	var wpanel: VBoxContainer = map_view.works_panel
	check(_choose(wpanel.kind_choice, "ammonium_sulfate_works"), "ammonium_sulfate_works in kind_choice")
	wpanel.kind_choice.item_selected.emit(wpanel.kind_choice.selected)
	await settle()
	check(wpanel.ammonium_sulfate_box.visible, "AS fuel form visible")
	var built_as: Dictionary = wpanel.build()
	if not check(built_as.get("ok", false), "build AS works via WorksPanel: " + JSON.stringify(built_as.get("error", {}))): finish(); return
	var as_id := int(built_as.works_id)
	check(tr("works.legend").ends_with("▷ " + tr("works.name.ammonium_sulfate_works") + "　☆ " + tr("works.name.power_house") + "　❖ " + tr("works.name.chlor_alkali_works") + "　◩ " + tr("works.name.ammonia_works") + "　■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")), "legend ends with ▷ AS works and the ELEC2d marks")
	clean(map_view, "region_map after building AS works")

	# Advance until shipped R1 sulfuric acid reaches R3 AND AS works crystallizes (NH4)2SO4!
	var as_crystallized := false
	for _d in range(25):
		for m_item: Dictionary in session.call("mines_in", region.session, 3).get("mines", []):
			if float(m_item.get("yard_t", 0.0)) > 0.0:
				session.call("move_mine_yard_in", region.session, 3, int(m_item.mine_id))
		check(sandbox.advance_days(1).get("ok", false), "advance AS & shipment day")
		var w_state := _works_by_id(session, 3, as_id)
		var w_last: Variant = w_state.get("last")
		if w_last is Dictionary:
			var w_as: Variant = (w_last as Dictionary).get("ammonium_sulfate")
			if w_as is Dictionary and float((w_as as Dictionary).get("crystallized_t", 0.0)) > 0.0:
				as_crystallized = true
				break
	if not check(as_crystallized, "AS works crystallized ammonium sulfate"): finish(); return

	await screen("region_map")
	map_view = current_scene
	var inv: VBoxContainer = map_view.inventory
	inv.select_factory(as_id)
	await settle()
	check(_text_of(inv, "WorksAsOutput_%d" % as_id).begins_with(tr("works.ammonium_sulfate.output").get_slice("%s", 0)), "WorksAsOutput shown")
	check(_text_of(inv, "WorksAsFuel_%d" % as_id).contains(tr("works.ammonium_sulfate.fuel_consumed").get_slice("%s", 0)), "WorksAsFuel shown")
	check(_text_of(inv, "WorksAsMother_%d" % as_id).begins_with(tr("works.ammonium_sulfate.mother_liquor").get_slice("%s", 0)), "WorksAsMother shown")
	check(_text_of(inv, "WorksNote_%d" % as_id) == tr("works.ammonium_sulfate.note_heat"), "heat note shown")
	var as_note := inv.find_child("WorksNote_%d" % as_id, true, false) as Control
	if as_note != null: await scroll_to(as_note)
	clean(inv, "AS works details")
	await shot("acid2d2-as-works.png")

	# Verify Coke Ovens split tar / liquor disposal & scrubber row in R3 inventory!
	inv.select_factory(oven_r3_id)
	await settle()
	check(inv.find_child("WorksScrubberNh3_%d" % oven_r3_id, true, false) != null, "WorksScrubberNh3 shown on R3 coke ovens")
	var tar_btn := inv.find_child("WorksDisposeTar_%d" % oven_r3_id, true, false) as Button
	var liq_btn := inv.find_child("WorksDisposeLiquor_%d" % oven_r3_id, true, false) as Button
	check(tar_btn != null and not tar_btn.disabled, "split tar dispose active")
	check(liq_btn != null and not liq_btn.disabled, "split liquor dispose active")
	tar_btn.pressed.emit()
	await settle()
	check((inv.find_child("WorksDisposeTar_%d" % oven_r3_id, true, false) as Button).disabled, "tar disposed independently while liquor remains")
	check(not (inv.find_child("WorksDisposeLiquor_%d" % oven_r3_id, true, false) as Button).disabled, "liquor remains after tar disposal")

	# 6. Lab: Assay R3 works:ammonia_liquor & works:ammonium_sulfate + R1 works:phosphate_rock!
	await screen("lab_bench")
	var bench: Control = current_scene
	var menu_mod: GDScript = load("res://tests/bench_menu.gd")
	check(menu_mod.choose(bench, "OpenFertilizer"), "open FertilizerPanel on R3 lab_bench")
	await settle()
	var fpanel := bench.find_child("FertilizerPanel", true, false) as Control
	if not check(fpanel != null, "FertilizerPanel active"): finish(); return
	fpanel.tab_ammonium_sulfate.pressed.emit()
	await settle()
	if check(_select_bench_warehouse(fpanel.as_liquor_row, "works:ammonia_liquor"), "R3 works:ammonia_liquor selectable"):
		(fpanel.find_child("AsAmmoniaAssay", true, false) as Button).pressed.emit()
		var req_liq: Dictionary = fpanel.request_draft()
		check(req_liq.get("ok", false), "AssayAmmonia on ammonia liquor: " + fpanel.status.text)
		await settle()
		check(fpanel.find_child("AmmoniumSulfateResults_AssayNh3", true, false) != null, "NH3% result displayed")
		check(fpanel.find_child("AmmoniumSulfateResults_AssayN", true, false) != null, "N% result displayed")

	fpanel.tab_analysis.pressed.emit()
	await settle()
	if check(_select_bench_warehouse(fpanel.analysis_sample_row, "works:ammonium_sulfate"), "R3 works:ammonium_sulfate selectable"):
		(fpanel.find_child("AnalysisAmmoniaAssay", true, false) as Button).pressed.emit()
		var req_as: Dictionary = fpanel.request_draft()
		check(req_as.get("ok", false), "AssayAmmonia on ammonium sulfate: " + fpanel.status.text)
		await settle()
		check(fpanel.find_child("AnalysisResults_AssayNh3", true, false) != null, "Analysis NH3% displayed")

	# Return to R3 & sell `ammonium_sulfate` using generalized sell dialog!
	await screen("region_map")
	inv = current_scene.inventory
	var sell_as := inv.find_child("WarehouseSell_ammonium_sulfate", true, false) as Button
	if check(sell_as != null, "WarehouseSell_ammonium_sulfate button present"):
		var f_before := int(sandbox.state().funds)
		sell_as.pressed.emit()
		await settle()
		var sell_dlg := inv.find_child("FertilizerSaleConfirmation", true, false) as ConfirmationDialog
		if check(sell_dlg != null and sell_dlg.visible, "AS sell dialog opens"):
			check(_text_of(sell_dlg, "FertilizerSaleText").begins_with(tr("works.item.ammonium_sulfate")), "sell dialog names ammonium_sulfate")
			check(_text_of(sell_dlg, "FertilizerSaleComposition").contains(tr("works.fertilizer.comp_n").get_slice("%s", 0)), "AS sell dialog shows analyzed N%: " + _text_of(sell_dlg, "FertilizerSaleComposition"))
			clean(sell_dlg, "AS sell dialog")
			sell_dlg.confirmed.emit()
			await settle()
			check(int(sandbox.state().funds) > f_before, "selling AS increases silver")

	# Assay R1 works:phosphate_rock on FertilizerPanel!
	check(region.set_region(1).get("ok", false), "switch back to R1")
	await screen("lab_bench")
	bench = current_scene
	check(menu_mod.choose(bench, "OpenFertilizer"), "open FertilizerPanel on R1 lab_bench")
	await settle()
	fpanel = bench.find_child("FertilizerPanel", true, false) as Control
	fpanel.tab_analysis.pressed.emit()
	await settle()
	if check(_select_bench_warehouse(fpanel.analysis_sample_row, "works:phosphate_rock"), "R1 works:phosphate_rock selectable"):
		fpanel.analysis_mode.select(2) # acid digestion for raw phosphate rock
		(fpanel.find_child("ExtractPhosphorus", true, false) as Button).pressed.emit()
		check(fpanel.status.text.is_empty(), "extract phosphate_rock status: " + fpanel.status.text)
		(fpanel.find_child("PrecipitatePhosphorus", true, false) as Button).pressed.emit()
		(fpanel.find_child("IgnitePyrophosphate", true, false) as Button).pressed.emit()
		(fpanel.find_child("CalculatePhosphorus", true, false) as Button).pressed.emit()
		check(fpanel.request_draft().get("ok", false), "phosphate rock P2O5 assay completed: " + fpanel.status.text)
		await settle()

	# 7. Leblanc HCl Absorber in R1: confirmation modal (#2) & factory detail rows (#3) + `塩酸`!
	await screen("region_map")
	map_view = current_scene
	inv = map_view.inventory
	inv.select_factory(leb_id)
	await settle()
	var add_abs_btn := inv.find_child("FactoryAddHclAbsorber_%d" % leb_id, true, false) as Button
	if check(add_abs_btn != null, "FactoryAddHclAbsorber button visible on Leblanc factory"):
		await scroll_to(add_abs_btn)
		add_abs_btn.pressed.emit()
		await settle()
		var abs_dlg := inv.find_child("FactoryHclAbsorberConfirmation", true, false) as ConfirmationDialog
		if check(abs_dlg != null and abs_dlg.visible, "HCl absorber confirm dialog visible"):
			clean(abs_dlg, "HCl absorber confirm modal")
			await shot("acid2d2-hcl-absorber-confirm.png")
			abs_dlg.confirmed.emit()
			await settle()

	# Verify water rate range rejection in GDScript handler
	check(not inv.set_hcl_absorber_water(leb_id, 999.0, 5.0).get("ok", false), "out of range HCl absorber water rejected")

	# Ensure Leblanc has operated after attaching absorber.
	var leb_ran := false
	for _d in range(10):
		check(sandbox.advance_days(1).get("ok", false), "advance day for Leblanc HCl capture")
		var f_state := _factory_by_id(1, leb_id)
		var f_abs: Variant = f_state.get("hcl_absorber")
		if f_abs is Dictionary and float((f_abs as Dictionary).get("recovered_t_per_day", 0.0)) > 0.0:
			leb_ran = true
			break
	check(leb_ran, "Leblanc factory captured HCl after absorber attach")

	await screen("region_map")
	inv = current_scene.inventory
	inv.select_factory(leb_id)
	await settle()
	var rec_lbl := inv.find_child("FactoryHclRecovered_%d" % leb_id, true, false) as Label
	var em_lbl := inv.find_child("FactoryHclEmitted_%d" % leb_id, true, false) as Label
	check(rec_lbl != null and em_lbl != null, "HCl absorber recovered & emitted rows shown")
	var hcl_note := inv.find_child("FactoryHclNote_%d" % leb_id, true, false) as Control
	if hcl_note != null: await scroll_to(hcl_note)
	clean(inv, "Leblanc factory with HCl absorber rows")
	await shot("acid2d2-hcl-absorber-rows.png")
	check(inv.find_child("WarehouseWorks_hydrochloric_acid", true, false) != null, "recovered hydrochloric_acid in warehouse")
	check(inv.find_child("WarehouseSell_hydrochloric_acid", true, false) == null, "hydrochloric_acid has no sell button")

	# 8. Location comparison in R1: `過リン酸石灰` (#4) & `硫安` (#5)!
	await screen("location_study")
	var study: Control = current_scene
	check(_choose(study.route, "superphosphate"), "superphosphate route selectable")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	await settle()
	study.select_candidate(study._best_id(study.result.get(study.stage_key, {})))
	await settle()
	clean(study, "LocationStudy superphosphate")
	var best_ssp: Dictionary = study.selected()
	check(best_ssp.has("total_cost_per_t"), "R1 superphosphate location estimated")
	check(study.recovery_note.text == tr("location_study.superphosphate.note") + "\n" + (tr("location_study.fertilizer.pilot_scale_note") % "3.6"), "superphosphate note shown")
	await shot("acid2d2-compare-ssp.png")

	check(_choose(study.route, "ammonium_sulfate"), "ammonium_sulfate route selectable")
	study.route.item_selected.emit(study.route.selected)
	study.refresh()
	await settle()
	study.select_candidate(study._best_id(study.result.get(study.stage_key, {})))
	await settle()
	clean(study, "LocationStudy ammonium_sulfate")
	var best_as: Dictionary = study.selected()
	check(best_as.has("total_cost_per_t"), "R1 ammonium_sulfate location estimated")
	check(study.recovery_note.text == tr("location_study.ammonium_sulfate.note") + "\n" + (tr("location_study.fertilizer.pilot_scale_note") % "5.0"), "ammonium_sulfate note shown")
	check(int(best_ssp.get("id", -1)) != int(best_as.get("id", -1)), "optimal location shifts between SSP (%s) and AS (%s)" % [str(best_ssp.get("id", -1)), str(best_as.get("id", -1))])
	await shot("acid2d2-compare-as.png")

	check(sandbox.planet_audit().get("balanced", false), "planet audit balanced at end of ACID2D2")
	finish()
