extends SceneTree
## ACID2d-1: fertilizer market ("肥料" N/P2O5/K2O, soil deficiency wording),
## phosphate rock & bone ash feedstock supply, superphosphate works
## (build form, map mark ◁ and legend, curing den, HF gas, stop reasons,
## simplified/fluorine notes), warehouse items, and sell dialog before and
## after warehouse superphosphate assay on the FertilizerPanel.
## When passed an output directory argument, saves acid2d1-*.png (1280x720).
const Fixture = preload("res://tests/m14_fixture.gd")
const W2 = preload("res://tests/w2_fixture.gd")
const W3 = preload("res://tests/w3_fixture.gd")
var PanelWork: GDScript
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
		printerr("FAIL: ACID2D1 " + message)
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
	for token in ["TODO", "RUST_", "works.", "regional_inventory.", "fertilizer_panel.", "superphosphate_works", "phosphate_rock", "bone_ash", "{", "%s", "%d", "%%"]:
		check(not text.contains(token), where + " shows no internal text " + token)


func shot(file_name: String) -> void:
	if output.is_empty(): return
	if DisplayServer.get_name() == "headless": return
	await settle(8)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(output.path_join(file_name)) == OK, "save " + file_name)
	shots.append(file_name)
	print("ACID2D1 capture: ", file_name)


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


func _find_works_site(session: RefCounted, reg: int, exclude: Vector2) -> Vector2:
	for pos: Vector2 in [
		Vector2(24000, 32000),
		Vector2(22000, 28000),
		Vector2(25000, 25000),
		Vector2(18000, 26000),
		Vector2(28000, 28000),
		Vector2(20000, 30000),
	]:
		if pos.distance_to(exclude) < 1000.0: continue
		var site: Dictionary = session.call("works_site_in", region.session, reg, roundi(pos.x), roundi(pos.y))
		if not site.get("ok", false) or not bool(site.get("land", false)): continue
		var q: Dictionary = session.call("quote_superphosphate_works_in", region.session, reg, roundi(pos.x), roundi(pos.y), 3.6, "phosphate_rock", 14)
		if q.get("ok", false):
			return pos
	return Vector2.INF


func _works_by_id(session: RefCounted, reg: int, works_id: int) -> Dictionary:
	var read: Dictionary = session.call("works_in", region.session, reg)
	for w: Dictionary in read.get("works", []):
		if int(w.works_id) == works_id:
			return w
	return {}


func finish() -> void:
	if not output.is_empty() and DisplayServer.get_name() != "headless":
		check(shots.size() == 6, "six ACID2d-1 screenshots (%d)" % shots.size())
	print("ACID2D1 PASS %d checks" % checks if failures == 0 else "FAIL: ACID2D1 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")

	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	check(sandbox.borrow_loan("long").get("ok", false), "long loan for acid and superphosphate works")
	check(sandbox.borrow_loan("medium").get("ok", false), "medium loan")
	var session: RefCounted = sandbox.session

	# Survey R1 sources for LeadChamber siting & find a land site for SuperphosphateWorks.
	var study := Fixture.comparison(region)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "R1 survey")
	var site_pos := _find_works_site(session, 1, Vector2.INF)
	if not check(site_pos != Vector2.INF, "R1 superphosphate works land site"): finish(); return

	# Dispatch expedition to Port R2 early (rock import).
	check(sandbox.send_expedition(2).get("ok", false), "dispatch R2 expedition")

	# 1. Build panel UI + map legend/mark + build SuperphosphateWorks in R1.
	await screen("region_map")
	var view: Control = current_scene
	if not check(view != null and view.has_method("set_mode"), "region_map loaded cleanly"): finish(); return
	view.set_mode("resources")
	view.select_position(site_pos)
	await settle()
	var panel: VBoxContainer = view.get("works_panel")
	if not check(panel != null, "works_panel exists"): finish(); return
	var WorksScript := load("res://scripts/works_panel.gd") as GDScript
	var list_sep := tr("planet.list_separator")
	check(panel.description.text == tr("works.panel.description") and panel.description.text.contains(tr("works.name.lime_kiln") + list_sep + tr("works.name.soap_works") + list_sep + tr("works.name.superphosphate_works")), "works.panel.description names lime_kiln, soap_works, and superphosphate_works")
	check(_choose(panel.kind_choice, "superphosphate_works"), "superphosphate_works in kind_choice")
	panel.kind_choice.item_selected.emit(panel.kind_choice.selected)
	await settle()
	check(panel.superphosphate_box.visible and not panel.lime_box.visible, "superphosphate form visible")
	var sp_rate: SpinBox = panel._rate_rows["superphosphate_works"]
	var rate_parts: PackedStringArray = tr("works.superphosphate.rate").split("%s")
	check((sp_rate.get_parent().get_parent().get_child(0) as Label).text == rate_parts[0].strip_edges() and sp_rate.suffix == rate_parts[1].strip_edges() and is_equal_approx(sp_rate.value, 3.6) and is_equal_approx(sp_rate.max_value, 36.0), "rate label, unit, default 3.6, max 36")
	var feed_btn: OptionButton = panel.superphosphate.feed
	var feed_texts := []
	for i in range(feed_btn.item_count): feed_texts.append(feed_btn.get_item_text(i))
	check(feed_texts == [tr("works.item.phosphate_rock"), tr("works.item.bone_ash")], "feed options are phosphate rock and bone ash (Decision 1): " + str(feed_texts))
	var days_spin: SpinBox = panel.superphosphate.days
	check(int(days_spin.value) == 14 and int(days_spin.min_value) == 1 and int(days_spin.max_value) == 365, "curing days default 14 (1..365)")
	check(panel.quote_lines[0].visible and not panel.build_button.disabled, "superphosphate quote shown: " + panel.quote_error.text)

	var built: Dictionary = panel.build()
	if not check(built.get("ok", false), "build superphosphate works: " + JSON.stringify(built.get("error", {}))): finish(); return
	var sp_id := int(built.works_id)
	check(panel.result.text.contains(tr("works.name.superphosphate_works")), "built sentence names superphosphate works")
	check(tr("works.legend").contains("◁ " + tr("works.name.superphosphate_works")) and tr("works.legend").ends_with("▷ " + tr("works.name.ammonium_sulfate_works") + "　☆ " + tr("works.name.power_house") + "　❖ " + tr("works.name.chlor_alkali_works") + "　◩ " + tr("works.name.ammonia_works") + "　■ " + tr("works.name.nitric_works") + "　▤ " + tr("works.name.shale_retort_works") + "　▦ " + tr("works.name.refinery") + "　▼ " + tr("works.name.tar_distillery") + "　✚ " + tr("works.name.alizarin_works") + "　◇ " + tr("works.name.wood_distillery") + "　◉ " + tr("works.name.formalin_works") + "　▨ " + tr("works.name.tar_phenol_works") + "　⊗ " + tr("works.name.synthetic_phenol_works") + "　▥ " + tr("works.name.phenolic_resin_works") + "　⊘ " + tr("works.name.casein_plastic_works") + "　◐ " + tr("works.name.rubber_works") + "　★ " + tr("works.name.powder_magazine") + "　◧ " + tr("works.name.starch_sugar_works") + "　◨ " + tr("works.name.alcohol_distillery") + "　◪ " + tr("works.name.vinegar_works") + "　◑ " + tr("works.name.pulp_mill") + "　◒ " + tr("works.name.carbon_disulfide_works") + "　◓ " + tr("works.name.viscose_works") + "　▩ " + tr("works.name.cuprammonium_works") + "　◔ " + tr("works.name.lead_reverberatory_works") + "　◕ " + tr("works.name.lead_blast_furnace_works") + "　▢ " + tr("works.name.wet_copper_works") + "　◫ " + tr("works.name.fire_refinery") + "　⊠ " + tr("works.name.electrolytic_refinery") + "　◊ " + tr("works.name.copper_smelter_works") + "　▧ " + tr("works.name.silver_refinery")) and view.legend.text.contains(tr("works.legend")), "legend includes superphosphate works mark")
	clean(view, "region map with superphosphate build panel")
	await scroll_to(view.legend)
	await shot("acid2d1-map.png")

	# 2. Stop reasons & supply flow:
	# - initially no_phosphate_rock
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day (no rock)")
	var w_rock := _works_by_id(session, 1, sp_id)
	check(str(w_rock.get("reason", "")) == "no_phosphate_rock", "stop reason no_phosphate_rock: " + str(w_rock.get("reason", "")))
	await screen("region_map")
	var inv: VBoxContainer = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	check(_text_of(inv, "RegionalWorks_%d" % sp_id).begins_with(tr("works.name.superphosphate_works") + " · "), "works row prefix")
	check(visible_text(inv).contains(tr("works.reason.no_phosphate_rock")), "no_phosphate_rock sentence visible")

	# - switch to bone_ash -> no_bone_ash
	var detail_feed := inv.find_child("WorksSuperphosphate_%dFeed" % sp_id, true, false) as OptionButton
	var detail_apply := inv.find_child("WorksSuperphosphateApply_%d" % sp_id, true, false) as Button
	check(detail_feed != null and detail_apply != null, "superphosphate settings controls in details")
	_choose(detail_feed, "bone_ash")
	detail_apply.pressed.emit()
	await settle()
	check(sandbox.advance_days(1).get("ok", false), "advance 1 day (no bone ash)")
	check(str(_works_by_id(session, 1, sp_id).get("reason", "")) == "no_bone_ash", "stop reason no_bone_ash")
	inv = current_scene.inventory
	check(visible_text(inv).contains(tr("works.reason.no_bone_ash")), "no_bone_ash sentence visible")
	var r1_fert: Dictionary = session.call("works_in", region.session, 1).get("fertilizer_market", {})
	check(_text_of(inv, "FertilizerFeedBoneAshRow") == tr("works.feed.bone_ash_row") % WorksScript.tonnes(float(r1_fert.get("bone_ash_annual_cap_t", 0.0))), "R1 bone_ash cap row")
	check(inv.find_child("FertilizerFeedRockRow", true, false) == null, "R1 non-port has no phosphate_rock row")
	await _configure_feed_via_ui(inv, WorksScript, "bone_ash", region.city_name(1), 0.5)

	# 3. Establish R2 port base, configure phosphate_rock via FAT1d feed dialog (screenshot), buy phosphate_rock in R2 & ship to R1 BEFORE LeadChamber -> no_sulfuric_acid!
	check(W3.finish_expeditions(sandbox, [2]), "R2 expedition arrived")
	check(sandbox.establish_base(2, "factory_site").get("ok", false), "factory site in port R2")
	check(sandbox.advance_days(1).get("ok", false), "R2 port receives day 1 rock quota before opening feed dialog")
	check(region.set_region(2).get("ok", false), "switch displayed region to port R2")
	await screen("region_map")
	inv = current_scene.inventory
	var r2_fert: Dictionary = session.call("works_in", region.session, 2).get("fertilizer_market", {})
	check(_text_of(inv, "FertilizerFeedRockRow") == tr("works.feed.phosphate_rock_row") % WorksScript.tonnes(float(r2_fert.get("phosphate_rock_annual_cap_t", 0.0))), "R2 phosphate_rock port row: " + _text_of(inv, "FertilizerFeedRockRow"))
	check(_text_of(inv, "FertilizerFeedBoneAshRow") == tr("works.feed.bone_ash_row") % WorksScript.tonnes(float(r2_fert.get("bone_ash_annual_cap_t", 0.0))), "R2 bone_ash row")
	await _configure_feed_via_ui(inv, WorksScript, "phosphate_rock", region.city_name(2), 10.0, "acid2d1-feed-dialog.png")
	check(sandbox.advance_days(3).get("ok", false), "R2 buys phosphate_rock")
	var rock_src := W2.source(W2.region(sandbox.planet_state(), 2), "phosphate_rock")
	if not check(not rock_src.is_empty(), "R2 planet sources include phosphate_rock"): finish(); return
	check(str(rock_src.label) == tr("works.item.phosphate_rock"), "phosphate_rock shipment label matches item")
	var ship_kg := minf(8000.0, floor(float(rock_src.get("kg", 0.0)) - 1.0))
	var ship_res: Dictionary = sandbox.send_shipment(2, 1, "road", str(rock_src.source), ship_kg)
	check(ship_res.get("ok", false), "ship phosphate_rock R2 -> R1 (rock=" + JSON.stringify(rock_src) + ", res=" + JSON.stringify(ship_res) + ")")
	check(region.set_region(1).get("ok", false), "switch displayed region back to R1")
	await screen("region_map")

	# Switch R1 works back to phosphate_rock (3.6 t/day, 14 curing days).
	inv = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	detail_feed = inv.find_child("WorksSuperphosphate_%dFeed" % sp_id, true, false) as OptionButton
	detail_apply = inv.find_child("WorksSuperphosphateApply_%d" % sp_id, true, false) as Button
	_choose(detail_feed, "phosphate_rock")
	detail_apply.pressed.emit()
	await settle()

	# Wait 16 days so rock arrives in R1 (no LeadChamber yet -> stops with no_sulfuric_acid!).
	check(sandbox.advance_days(16).get("ok", false), "rock arrives in R1 without sulfuric acid")
	check(str(_works_by_id(session, 1, sp_id).get("reason", "")) == "no_sulfuric_acid", "stop reason no_sulfuric_acid: " + str(_works_by_id(session, 1, sp_id).get("reason", "")))
	await screen("region_map")
	inv = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	check(visible_text(inv).contains(tr("works.reason.no_sulfuric_acid")), "no_sulfuric_acid sentence visible")
	var rock_row := inv.find_child("WarehouseWorks_phosphate_rock", true, false) as Label
	check(rock_row != null and rock_row.text.begins_with(tr("works.item.phosphate_rock")), "warehouse displays phosphate rock")
	check(inv.find_child("WarehouseSell_phosphate_rock", true, false) == null, "phosphate_rock has no market sell button")

	# 4. Build LeadChamber in R1 (capacity factor 1.0), lower rate to 1.5 t/day via UI, and run until den accumulates!
	var sulf_cond: Dictionary = notes.ensure_sulfuric().get_state().pilot_conditions
	var lc_comp: Dictionary = sandbox.compare_lead_chamber_sites(sulf_cond, 1.0)
	if not check(lc_comp.get("ok", false) and not lc_comp.get("sites", []).is_empty(), "lead chamber sites in R1: " + JSON.stringify(lc_comp.get("error", {}))): finish(); return
	var lc_built: Dictionary = sandbox.build_lead_chamber(int(lc_comp.sites[0].candidate_id), sulf_cond, 1.0)
	check(lc_built.get("ok", false), "build LeadChamber x1 in R1")
	inv = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	var detail_rate := inv.find_child("WorksRate_%d" % sp_id, true, false) as SpinBox
	var detail_rate_apply := inv.find_child("WorksRateApply_%d" % sp_id, true, false) as Button
	check(detail_rate != null and detail_rate_apply != null and is_equal_approx(detail_rate.max_value, 36.0), "detail rate spin max 36")
	detail_rate.value = 1.5
	detail_rate_apply.pressed.emit()
	await settle()
	view = current_scene

	var w_running := {}
	for _d in range(15):
		if not check(sandbox.advance_days(1).get("ok", false), "advance day waiting for acid & mix"): break
		w_running = _works_by_id(session, 1, sp_id)
		if w_running.get("last") != null and float(w_running.get("superphosphate", {}).get("den_t", 0.0)) > 1.0:
			break
	check(w_running.get("last") != null and float(w_running.get("superphosphate", {}).get("den_t", 0.0)) > 1.0, "den accumulating superphosphate: " + JSON.stringify(w_running))
	await screen("region_map")
	view = current_scene
	inv = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	for child_name in ["WorksSuperphosphate_%d" % sp_id, "WorksAcid_%d" % sp_id, "WorksDen_%d" % sp_id, "WorksFluorine_%d" % sp_id, "WorksNote_%d" % sp_id, "WorksNote_%d_1" % sp_id]:
		check(inv.find_child(child_name, true, false) != null, "details contain " + child_name)
	check(_text_of(inv, "WorksNote_%d" % sp_id) == tr("works.superphosphate.note_power"), "note_power wording")
	check(_text_of(inv, "WorksNote_%d_1" % sp_id) == tr("works.superphosphate.note_fluorine"), "note_fluorine wording")
	clean(view, "works details while curing")
	var detail_scroll := inv.find_child("WorksNote_%d_1" % sp_id, true, false) as Control
	await scroll_to(detail_scroll)
	var detail_apply_ctl := inv.find_child("WorksSuperphosphateApply_%d" % sp_id, true, false) as Control
	if detail_apply_ctl != null:
		var sc: Node = detail_apply_ctl.get_parent()
		while sc != null and not sc is ScrollContainer: sc = sc.get_parent()
		if sc is ScrollContainer:
			var apply_top := int((detail_apply_ctl.get_global_rect().position.y - (sc as ScrollContainer).get_global_rect().position.y) + (sc as ScrollContainer).scroll_vertical)
			(sc as ScrollContainer).scroll_vertical = maxi((sc as ScrollContainer).scroll_vertical, apply_top - 4)
			await settle(4)
	await shot("acid2d1-works-detail.png")

	# 4. Advance until cured superphosphate enters R1 warehouse!
	check(sandbox.advance_days(14).get("ok", false), "curing finishes and superphosphate enters warehouse")
	inv = current_scene.inventory
	inv.select_factory(sp_id)
	await settle()
	var ssp_row := inv.find_child("WarehouseWorks_superphosphate", true, false) as Label
	var sell_btn := inv.find_child("WarehouseSell_superphosphate", true, false) as Button
	if not check(ssp_row != null and ssp_row.text.begins_with(tr("works.item.superphosphate")) and sell_btn != null, "warehouse shows superphosphate and sell button"): finish(); return
	for market_node in ["FertilizerMarketTitle", "FertilizerPrice_n", "FertilizerPrice_p2o5", "FertilizerPrice_k2o", "FertilizerDeficiency", "FertilizerMarketNote", "FertilizerFeedBoneAshRow", "FertilizerFeedConfigure_bone_ash", "FertilizerIncumbentsTitle", "FertilizerIncumbents"]:
		check(inv.find_child(market_node, true, false) != null, "market section contains " + market_node)
	check(_text_of(inv, "FertilizerMarketTitle") == tr("regional_inventory.fertilizer_market.title"), "market title matches fertilizer")
	check(_text_of(inv, "FertilizerIncumbentsTitle") == tr("regional_inventory.fertilizer_market.incumbents_title"), "incumbents subheading")
	var expected_r1_def := tr("regional_inventory.fertilizer_market.deficiency") % (tr("regional_inventory.fertilizer_market.nutrient_n") + tr("planet.list_separator") + tr("regional_inventory.fertilizer_market.nutrient_p2o5"))
	check(_text_of(inv, "FertilizerDeficiency") == expected_r1_def, "R1 soil deficiency: " + _text_of(inv, "FertilizerDeficiency"))
	# Also verify deficiency wording when empty.
	var empty_def_msg := tr("regional_inventory.fertilizer_market.deficiency") % tr("regional_inventory.fertilizer_market.deficiency_none")
	check(empty_def_msg.ends_with(tr("regional_inventory.fertilizer_market.deficiency_none")), "empty deficiency wording: " + empty_def_msg)
	clean(view, "regional inventory and fertilizer market")
	await scroll_to(inv.find_child("FertilizerIncumbents", true, false) as Control)
	await shot("acid2d1-market.png")

	# 5. Unassayed sell dialog check + screenshot.
	var unassayed_dlg: ConfirmationDialog
	sell_btn.pressed.emit()
	await settle()
	unassayed_dlg = inv.find_child("FertilizerSaleConfirmation", true, false) as ConfirmationDialog
	if not check(unassayed_dlg != null and unassayed_dlg.visible, "unassayed sell confirmation opens"): finish(); return
	check(_text_of(unassayed_dlg, "FertilizerSaleComposition") == tr("works.fertilizer.sell_unassayed"), "unassayed sell dialog notice: " + _text_of(unassayed_dlg, "FertilizerSaleComposition"))
	check(visible_text(unassayed_dlg).contains(tr("works.pig_iron.sell_freight").get_slice("%s", 0).strip_edges()), "unassayed dialog includes freight")
	clean(unassayed_dlg, "unassayed sell dialog")
	await shot("acid2d1-sell-unassayed.png")
	unassayed_dlg.canceled.emit()
	await settle()

	# 6. Assay works:superphosphate on FertilizerPanel (water-soluble P2O5).
	sandbox.research_time = false
	sandbox.background_compute = false
	await screen("lab_bench")
	var bench: Control = current_scene
	var menu_mod: GDScript = load("res://tests/bench_menu.gd")
	check(menu_mod.choose(bench, "OpenFertilizer"), "open FertilizerPanel on lab_bench")
	await settle()
	var fert_panel := bench.find_child("FertilizerPanel", true, false) as Control
	if not check(fert_panel != null, "FertilizerPanel active"): finish(); return
	fert_panel.tab_analysis.pressed.emit()
	await settle()
	var sample_src: OptionButton = fert_panel.analysis_sample_row.sources
	var chosen_ssp := false
	for i in range(sample_src.item_count):
		var meta: Dictionary = fert_panel.analysis_sample_row.items[i] if i < fert_panel.analysis_sample_row.items.size() else {}
		if str(meta.get("kind", "")) == "warehouse" and str(meta.get("key", "")) == "works:superphosphate":
			sample_src.select(i)
			sample_src.item_selected.emit(i)
			check(sample_src.get_item_text(i).begins_with(tr("works.item.superphosphate")), "bench dropdown names superphosphate: " + sample_src.get_item_text(i))
			chosen_ssp = true
			break
	if not check(chosen_ssp, "select works:superphosphate sample on bench"): finish(); return
	fert_panel.analysis_mode.select(0) # water-soluble
	(fert_panel.find_child("ExtractPhosphorus", true, false) as Button).pressed.emit()
	(fert_panel.find_child("PrecipitatePhosphorus", true, false) as Button).pressed.emit()
	(fert_panel.find_child("IgnitePyrophosphate", true, false) as Button).pressed.emit()
	(fert_panel.find_child("CalculatePhosphorus", true, false) as Button).pressed.emit()
	var assay_req: Dictionary = fert_panel.request_draft()
	if not check(assay_req.get("ok", false), "warehouse P2O5 assay completed: " + fert_panel.status.text): finish(); return
	await settle()

	# 7. Return to region_map, reopen sell dialog -> shows analyzed water-soluble P2O5% only!
	await screen("region_map")
	inv = current_scene.inventory
	var sell_after := inv.find_child("WarehouseSell_superphosphate", true, false) as Button
	if not check(sell_after != null, "sell button after assay"): finish(); return
	sell_after.pressed.emit()
	await settle()
	var assayed_dlg := inv.find_child("FertilizerSaleConfirmation", true, false) as ConfirmationDialog
	if not check(assayed_dlg != null and assayed_dlg.visible, "assayed sell dialog opens"): finish(); return
	var comp_line := _text_of(assayed_dlg, "FertilizerSaleComposition")
	var sep := tr("planet.list_separator")
	var comp_head := tr("works.fertilizer.sell_composition").get_slice("%s", 0)
	var p_head := tr("works.fertilizer.comp_p2o5").get_slice("%s", 0)
	check(comp_line.begins_with(comp_head + p_head) and comp_line.contains(tr("fertilizer_panel.reading.from.water")) and not comp_line.contains(tr("regional_inventory.fertilizer_market.nutrient_n")) and not comp_line.contains(tr("regional_inventory.fertilizer_market.nutrient_k2o")), "Decision 4 composition line (only measured P2O5): " + comp_line)
	clean(assayed_dlg, "assayed sell dialog")
	await shot("acid2d1-sell-assayed.png")

	# Confirm sale and verify silver increases + planet audit remains balanced.
	var funds_before := int(sandbox.state().funds)
	assayed_dlg.confirmed.emit()
	await settle()
	check(int(sandbox.state().funds) > funds_before, "sale increases silver")
	check(sandbox.planet_audit().get("balanced", false), "planet conservation audit balanced after full flow")

	# Stop R1 bone_ash feed order via UI and verify notice_stopped.
	await _configure_feed_via_ui(inv, WorksScript, "bone_ash", region.city_name(1), 0.0)

	# Quick check on RegionalInventory percentage formatting helper (Decision 4 zero rule).
	var inv_script: GDScript = load("res://scripts/regional_inventory.gd")
	var expected_all := tr("works.fertilizer.sell_composition") % sep.join([
		tr("works.fertilizer.comp_n") % "0",
		tr("works.fertilizer.comp_p2o5") % ["17.3", tr("fertilizer_panel.reading.from.citrate")],
		tr("works.fertilizer.comp_k2o") % "0",
	])
	check(inv_script.fertilizer_composition_text({"analyzed": true, "n_percent": 0.0, "p2o5_percent": 17.26, "p2o5_mode": "citrate", "k2o_percent": 0.0}) == expected_all, "Decision 4 zero & separator formatting")

	finish()


func _configure_feed_via_ui(
	inv: VBoxContainer,
	works_script: GDScript,
	feed_code: String,
	city: String,
	tonnes_per_day: float,
	shot_name: String = "",
) -> void:
	var btn := inv.find_child("FertilizerFeedConfigure_" + feed_code, true, false) as Button
	if not check(btn != null and btn.text == tr("works.feed.configure_button"), "%s buy button present" % feed_code): return
	btn.pressed.emit()
	await settle()
	var dlg := inv.find_child("FertilizerFeedDialog", true, false) as ConfirmationDialog
	if not check(dlg != null and dlg.title == tr("works.feed.dialog_title") % [tr("works.item." + feed_code), city], "%s dialog title" % feed_code): return
	check(_text_of(dlg, "FertilizerFeedStopNote") == tr("works.feed.stop_note"), "%s dialog stop note" % feed_code)
	check(dlg.get_ok_button().text == tr("works.feed.confirm_button"), "%s dialog confirm button" % feed_code)
	check(visible_text(dlg).contains(city), "%s dialog shows destination city" % feed_code)
	(dlg.find_child("FertilizerFeedRate", true, false) as SpinBox).value = tonnes_per_day
	await settle()
	clean(dlg, "%s feed dialog" % feed_code)
	if not shot_name.is_empty():
		await shot(shot_name)
	dlg.confirmed.emit()
	await settle()
	var expected := (tr("works.feed.notice_stopped") % tr("works.item." + feed_code)) if tonnes_per_day <= 0.0 else (tr("works.feed.notice_set") % [tr("works.item." + feed_code), works_script.tonnes(tonnes_per_day)])
	check(inv.status.text == expected, "%s notice (%s): %s" % [feed_code, expected, inv.status.text])


func _text_of(view: Node, node_name: String) -> String:
	var node := view.find_child(node_name, true, false)
	return str(node.text) if node is Label or node is Button else ""
