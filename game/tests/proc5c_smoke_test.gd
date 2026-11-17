extends SceneTree
## PROC5c: brine purification construction confirmation controls, factory details
## actual reagent/sludge lines (ledger-only), non-purification notice, B3
## location-comparison note, persistence across save/load, and clean UI text.
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")

const FORBIDDEN_TEXT := [
	"TODO",
	"location_study.",
	"regional_inventory.",
	"RUST_",
	"lime_soda",
	"bypass",
	"purification_",
	"actual_purification",
	"impurities",
	"extra_components",
	"charge_uncertainty",
	"{",
	"}",
	"%s",
	"%d",
]

static func fill(key: String, value: String) -> String:
	var raw := str(TranslationServer.translate(key))
	var head := raw.get_slice("{", 0)
	var tail := raw.get_slice("}", 1)
	return head + value + tail

var checks := 0
var failures := 0
var sandbox: Node
var region: Node
var notes: Node
var capture_dir := ""
var View
var Inventory

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: PROC5C " + message)
	return value

func frames(count: int = 6) -> void:
	for index in range(count):
		await process_frame

func open_scene(scene_name: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene_name + ".tscn") == OK, "open " + scene_name)
	await frames(8)

func capture(name: String) -> void:
	if capture_dir.is_empty(): return
	await frames(6)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("proc5c-" + name + ".png")) == OK, "capture " + name)

func capture_loc2(name: String) -> void:
	if capture_dir.is_empty(): return
	await frames(6)
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("loc2-" + name + ".png")) == OK, "capture loc2 " + name)

func _find_matching(text: String, open_pos: int, open_ch: String, close_ch: String) -> int:
	var depth := 0
	var in_str := false
	var escaped := false
	for i in range(open_pos, text.length()):
		var ch := text[i]
		if escaped: escaped = false; continue
		if in_str:
			if ch == "\\": escaped = true
			elif ch == "\"": in_str = false
		else:
			if ch == "\"": in_str = true
			elif ch == open_ch: depth += 1
			elif ch == close_ch:
				depth -= 1
				if depth == 0: return i
	return -1

func strip_lake_analysis(world_json: String) -> String:
	var k_pos := world_json.find("\"knowledge\":{\"reports\":[")
	if k_pos < 0: return world_json
	var arr_start := world_json.find("[", k_pos)
	var arr_stop := _find_matching(world_json, arr_start, "[", "]")
	if arr_stop < 0: return world_json
	var body := world_json.substr(arr_start + 1, arr_stop - arr_start - 1)
	var out_reports := PackedStringArray()
	var i := 0
	while i < body.length():
		var obj_start := body.find("{", i)
		if obj_start < 0: break
		var obj_stop := _find_matching(body, obj_start, "{", "}")
		if obj_stop < 0: break
		var report := body.substr(obj_start, obj_stop - obj_start + 1)
		if report.contains("\"target\":{\"Lake\":"):
			var m_key := report.find("\"measurements\":[")
			if m_key >= 0:
				var m_start := m_key + "\"measurements\":".length()
				var m_stop := _find_matching(report, m_start, "[", "]")
				if m_stop >= 0:
					var items: Array = JSON.parse_string(report.substr(m_start, m_stop - m_start + 1))
					var kept := PackedStringArray()
					for item: Dictionary in items:
						var prop: Variant = item.get("property")
						var prop_json := ""
						if prop is String and prop == "BulkSaltMgPerWaterLiter":
							prop_json = "\"BulkSaltMgPerWaterLiter\""
						elif prop is Dictionary and prop.has("MassFractionPpm"):
							prop_json = "{\"MassFractionPpm\":\"%s\"}" % str(prop["MassFractionPpm"])
						if not prop_json.is_empty():
							var est: Dictionary = item["estimate"]
							kept.append("{\"property\":%s,\"estimate\":{\"value\":%d,\"absolute_uncertainty\":%d}}" % [prop_json, int(est["value"]), int(est["absolute_uncertainty"])])
					report = report.substr(0, m_start) + "[" + ",".join(kept) + "]" + report.substr(m_stop + 1)
			report = report.replace("\"surface\":\"Water\"", "\"surface\":null")
		out_reports.append(report)
		i = obj_stop + 1
	var res := world_json.substr(0, arr_start + 1) + ",".join(out_reports) + world_json.substr(arr_stop)
	var s_key := res.find("\"samples\":[")
	if s_key < 0: return res
	var s_start := res.find("[", s_key)
	var s_stop := _find_matching(res, s_start, "[", "]")
	if s_stop < 0: return res
	var s_body := res.substr(s_start + 1, s_stop - s_start - 1)
	var out_samples := PackedStringArray()
	var j := 0
	while j < s_body.length():
		var obj_start := s_body.find("{", j)
		if obj_start < 0: break
		var obj_stop := _find_matching(s_body, obj_start, "{", "}")
		if obj_stop < 0: break
		var entry := s_body.substr(obj_start, obj_stop - obj_start + 1)
		if entry.contains("\"target\":{\"Lake\":"):
			entry = entry.replace("\"surface\":\"Water\"", "\"surface\":null")
		out_samples.append(entry)
		j = obj_stop + 1
	return res.substr(0, s_start + 1) + ",".join(out_samples) + res.substr(s_stop)

func scroll_to(control: Control) -> void:
	await frames(3)
	var holder: Node = control.get_parent()
	while holder != null and not holder is ScrollContainer:
		holder = holder.get_parent()
	if holder != null:
		(holder as ScrollContainer).ensure_control_visible(control)
	await frames(3)

func visible_text(node: Node) -> String:
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	var text := ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	elif node is LineEdit: text += (node as LineEdit).placeholder_text + "\n"
	if node is OptionButton:
		var ob := node as OptionButton
		if ob.selected >= 0: text += ob.get_item_text(ob.selected) + "\n"
	for child in node.get_children():
		text += visible_text(child)
	return text

func clean_text(where: String, node: Node) -> void:
	var text := visible_text(node)
	for token in FORBIDDEN_TEXT:
		check(not text.contains(token), "%s shows no forbidden token %s" % [where, token])

func find_factory(id: int) -> Dictionary:
	for item: Variant in sandbox.regional_state().get("factories", []):
		if item is Dictionary and int(item.get("id", 0)) == id:
			return item
	return {}

func test_comparison_note_and_non_solvay_dialogs(shore: int) -> void:
	await open_scene("location_study")
	var view: Control = current_scene
	View.choose(view.route, "both")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	view.select_candidate(shore)
	await frames(4)

	var note := view.find_child("LocationBrineComparisonNote", true, false) as Label
	if check(note != null, "B3 comparison note label exists"):
		check(note.visible, "B3 note visible in both-route comparison")
		check(note.text == tr("location_study.brine_comparison_note"), "B3 note has exact approved wording")
		var details_scroll: ScrollContainer = view.explanation.get_parent() as ScrollContainer
		while details_scroll == null and view.explanation != null:
			var p: Node = view.explanation.get_parent()
			while p != null and not p is ScrollContainer:
				p = p.get_parent()
			details_scroll = p as ScrollContainer
			break
		if details_scroll != null:
			check(note.get_index() > details_scroll.get_index(), "B3 note sits below detail scroll column")
		check(note.get_global_rect().end.y <= 720.0, "B3 note is visible at 1280x720 without scrolling")
	clean_text("location comparison both", view)
	await capture("comparison-note")

	for code: String in ["leblanc", "solvay", "lead_chamber"]:
		View.choose(view.route, code)
		view.route.item_selected.emit(view.route.selected)
		view.refresh()
		await frames(4)
		check(note != null and not note.visible, "B3 note hidden for route " + code)

	# Non-Solvay construction confirmations must not show brine purification UI.
	View.choose(view.route, "leblanc")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	view.select_candidate(shore)
	view.capacity_factor = 0.1
	var leblanc_quote: Dictionary = view.request_construction()
	if check(leblanc_quote.get("ok", false), "leblanc construction confirmation opens"):
		var leblanc_dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
		if check(leblanc_dialog != null, "leblanc confirmation dialog exists"):
			check(leblanc_dialog.find_child("FactoryPurificationSection", true, false) == null, "leblanc confirmation hides purification controls")
			leblanc_dialog.canceled.emit()
			await frames(4)

	View.choose(view.route, "lead_chamber")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	var lead_candidates: Array = view.result.get("lead", {}).get("candidates", [])
	var lead_site: int = int(lead_candidates[0].id) if not lead_candidates.is_empty() else shore
	view.select_candidate(lead_site)
	view.capacity_factor = 0.1
	var lead_quote: Dictionary = view.request_construction()
	if check(lead_quote.get("ok", false), "lead chamber construction confirmation opens"):
		var lead_dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
		if check(lead_dialog != null, "lead chamber confirmation dialog exists"):
			check(lead_dialog.find_child("FactoryPurificationSection", true, false) == null, "lead chamber confirmation hides purification controls")
			lead_dialog.canceled.emit()
			await frames(4)

	# Switch back to both and confirm B3 note returns.
	View.choose(view.route, "both")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	check(note != null and note.visible, "B3 note visible again on both")

func test_unanalysed_construction_and_build(shore: int) -> void:
	var full_world_json: String = region.session.save_json()
	var full_eco_json: String = str(sandbox.session.export_workspace_json(region.session).json)
	check(region.session.load_json(strip_lake_analysis(full_world_json)).get("ok", false), "LOC2: load BulkSalt-only lake world")
	check(sandbox.session.restore_json(full_eco_json).get("ok", false) and sandbox.session.bind_regional_world(region.session).get("ok", false), "LOC2: bind unanalysed world")
	region.refresh_view()

	await open_scene("location_study")
	var view: Control = current_scene
	View.choose(view.route, "solvay")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	var after: Dictionary = view.result.get("after", {})
	check(bool(after.get("unestimated", false)) and after.get("missing_estimates", []).has("brine") and after.get("brine_analysis_day") == null, "LOC2: unanalysed comparison missing brine")
	view.select_candidate(shore)
	await frames(2)
	check(not view.brine_note.visible, "LOC2: no brine analysis note when unanalysed")
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "LOC2: candidate total shows 「？」")
	check(view.recovery_note.text.contains(tr("location_study.render_stage.unestimated_brine")), "LOC2: recovery note includes unestimated_brine")
	check(view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "LOC2: legend includes brine composition reason")
	check(view.explanation.text.contains(tr("RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED")), "LOC2: explanation includes brine unanalysed sentence")

	view.capacity_factor = 1.0
	var un_quote: Dictionary = view.request_construction()
	if check(un_quote.get("ok", false), "LOC2: unanalysed Solvay confirmation quote succeeds"):
		check(not bool(un_quote.get("brine_estimated", true)), "LOC2: quote brine_estimated false")
		check(un_quote.get("construction_cost") == null and un_quote.get("product_kg_per_day") == null and un_quote.get("water_m3_per_day") == null, "LOC2: unanalysed quote nulls construction cost, product rate, and water rate")
		check(un_quote.get("intakes", ["x"]).is_empty(), "LOC2: unanalysed quote hides intake choices")
		var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
		if check(dialog != null, "LOC2: unanalysed confirmation dialog opens"):
			var picker := dialog.find_child("FactoryCapacity", true, false) as OptionButton
			var method := dialog.find_child("FactoryPurificationMethod", true, false) as OptionButton
			var intake_ctrl := dialog.find_child("FactoryIntake", true, false) as Control
			var warn := dialog.find_child("FactoryPurificationUnanalysed", true, false) as Label
			check(picker != null and picker.get_item_text(picker.selected) == tr("location_study.request_construction.scale_only") % [str(1.0)], "LOC2: scale picker shows scale only without kg/day (%s)" % (picker.get_item_text(picker.selected) if picker != null else ""))
			check(dialog.dialog_text.contains("？" + str(TranslationServer.translate("sandbox_bar.money.text"))), "LOC2: construction cost shows unknown money placeholder")
			check(intake_ctrl == null or not intake_ctrl.visible, "LOC2: intake selector hidden when unanalysed")
			check(warn != null and warn.visible and warn.text == tr("location_study.purification.unanalysed"), "LOC2: lime_soda shows unanalysed brine purification notice")
			clean_text("LOC2 confirmation unanalysed", dialog)
			await scroll_to(warn)
			await capture_loc2("confirm-unanalysed")
			if method != null:
				method.select(1)
				method.item_selected.emit(1)
				await frames(4)
				check(warn != null and warn.visible and warn.text == tr("location_study.purification.unanalysed"), "LOC2: bypass also shows unanalysed brine purification notice")
				method.select(0)
				method.item_selected.emit(0)
				await frames(4)
			dialog.confirmed.emit()
			await frames(6)
			check(sandbox.regional_state().factories.size() == 1, "LOC2: unanalysed factory still builds using true lake stock")

	check(region.session.load_json(full_world_json).get("ok", false), "LOC2: restore full world json")
	check(sandbox.session.restore_json(full_eco_json).get("ok", false) and sandbox.session.bind_regional_world(region.session).get("ok", false), "LOC2: restore full economy json")
	region.refresh_view()
	check(sandbox.regional_state().factories.is_empty(), "LOC2: restored pre-build clean surveyed state")


func run() -> void:
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	root.gui_embed_subwindows = true
	if not capture_dir.is_empty():
		Input.warp_mouse(Vector2(1270, 710))
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	View = load("res://scripts/research_notebook.gd")
	Inventory = load("res://scripts/regional_inventory.gd")

	if not check(sandbox.start_new().get("ok", false), "start sandbox"):
		quit(1); return
	if not check(sandbox.borrow_loan("long").get("ok", false) and sandbox.borrow_loan("medium").get("ok", false), "borrow construction loans"):
		quit(1); return
	var study := Fixture.comparison(region)
	if not check(study.get("ok", false), "comparison fixture"):
		quit(1); return
	if not check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "survey sources"):
		quit(1); return
	var shore := Fixture.shore_candidate(study)

	await test_unanalysed_construction_and_build(shore)

	await test_comparison_note_and_non_solvay_dialogs(shore)

	# Solvay construction confirmation: controls, bounds, live quote, build purifying + bypass works.
	var view: Control = current_scene
	View.choose(view.route, "solvay")
	view.route.item_selected.emit(view.route.selected)
	view.refresh()
	await frames(4)
	view.select_candidate(shore)
	check(not view.brine_note.visible, "LOC2: no brine analysis day note while recovery is still unmeasured")
	view.capacity_factor = 0.1
	var solvay_quote: Dictionary = view.request_construction()
	if not check(solvay_quote.get("ok", false), "solvay confirmation quote"):
		quit(1); return
	for forbidden_key in ["impurities_kg_per_kg_nacl", "extra_components_kg_per_kg_nacl", "charge_uncertainty_c_per_mol_nacl", "lime_kg_per_t", "wet_sludge_kg_per_t"]:
		check(not JSON.stringify(solvay_quote).contains(forbidden_key), "quote does not disclose " + forbidden_key)

	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null, "solvay confirmation dialog open"):
		quit(1); return
	var section := dialog.find_child("FactoryPurificationSection", true, false) as Control
	var method := dialog.find_child("FactoryPurificationMethod", true, false) as OptionButton
	var inputs := dialog.find_child("FactoryPurificationInputs", true, false) as Control
	var lime := dialog.find_child("FactoryPurificationLime", true, false) as SpinBox
	var soda := dialog.find_child("FactoryPurificationSoda", true, false) as SpinBox
	var settling := dialog.find_child("FactoryPurificationSettling", true, false) as SpinBox
	var lime_label := dialog.find_child("FactoryPurificationLimeLabel", true, false) as Label
	var soda_label := dialog.find_child("FactoryPurificationSodaLabel", true, false) as Label
	var settling_label := dialog.find_child("FactoryPurificationSettlingLabel", true, false) as Label
	var desc := dialog.find_child("FactoryPurificationDescription", true, false) as Label

	if not check(section != null and method != null and inputs != null and lime != null and soda != null and settling != null, "purification confirmation widgets present"):
		quit(1); return

	check(method.item_count == 2, "two purification method options")
	check(method.selected == 0 and method.get_item_text(0) == tr("location_study.purification.method_lime_soda") and str(method.get_item_metadata(0)) == "lime_soda", "default method is lime_soda")
	check(method.get_item_text(1) == tr("location_study.purification.method_bypass") and str(method.get_item_metadata(1)) == "bypass", "second method is bypass")
	check(inputs.visible, "inputs visible when lime_soda selected")
	check(is_equal_approx(lime.min_value, 1.0) and is_equal_approx(lime.max_value, 1.5) and is_equal_approx(lime.step, 0.01) and is_equal_approx(lime.value, 1.05), "lime spin bounds and default")
	check(is_equal_approx(soda.min_value, 1.0) and is_equal_approx(soda.max_value, 1.5) and is_equal_approx(soda.step, 0.01) and is_equal_approx(soda.value, 1.05), "soda spin bounds and default")
	check(is_equal_approx(settling.min_value, 1.0) and is_equal_approx(settling.max_value, 24.0) and is_equal_approx(settling.step, 1.0) and is_equal_approx(settling.value, 6.0), "settling spin bounds and default")
	check(lime_label.text == fill("location_study.purification.lime_ratio", "1.05") and T.has_all(lime_label.text, "location_study.purification.lime_ratio"), "default lime label wording")
	check(soda_label.text == fill("location_study.purification.soda_ratio", "1.05") and T.has_all(soda_label.text, "location_study.purification.soda_ratio"), "default soda label wording")
	check(settling_label.text == fill("location_study.purification.settling_time", "6") and T.has_all(settling_label.text, "location_study.purification.settling_time"), "default settling label wording")
	check(desc.text == tr("location_study.purification.description"), "purification description exact wording")

	# Check clamping on out-of-range assignment then set chosen values.
	lime.value = 0.5
	check(is_equal_approx(lime.value, 1.0), "lime clamps below 1.00")
	lime.value = 2.0
	check(is_equal_approx(lime.value, 1.5), "lime clamps above 1.50")
	settling.value = 0.0
	check(is_equal_approx(settling.value, 1.0), "settling clamps below 1 h")
	settling.value = 30.0
	check(is_equal_approx(settling.value, 24.0), "settling clamps above 24 h")

	lime.value = 1.25
	soda.value = 1.15
	settling.value = 12.0
	await frames(4)
	check(lime_label.text == fill("location_study.purification.lime_ratio", "1.25"), "updated lime label wording")
	check(soda_label.text == fill("location_study.purification.soda_ratio", "1.15"), "updated soda label wording")
	check(settling_label.text == fill("location_study.purification.settling_time", "12"), "updated settling label wording")
	var purify_cost := int(view.construction_quote.construction_cost)
	var unanalysed_ok := dialog.find_child("FactoryPurificationUnanalysed", true, false) as CanvasItem
	check(bool(view.construction_quote.get("brine_estimated", false)) and (unanalysed_ok == null or not unanalysed_ok.visible), "LOC2: analysed confirmation hides unanalysed brine warning")
	clean_text("construction dialog lime_soda", dialog)
	await scroll_to(desc)
	await capture("construction-purify")
	await capture_loc2("confirm-analysed")

	# Toggle to bypass: inputs hide, quote updates cleanly, description remains visible.
	method.select(1)
	method.item_selected.emit(1)
	await frames(4)
	check(not inputs.visible, "inputs hidden when bypass selected")
	check(desc.visible, "description stays visible under bypass")
	var bypass_cost := int(view.construction_quote.construction_cost)
	check(bypass_cost < purify_cost, "bypass construction cost differs from lime_soda (%d < %d)" % [bypass_cost, purify_cost])
	clean_text("construction dialog bypass", dialog)
	await scroll_to(section)
	await capture("construction-bypass")

	# Return to lime_soda and build custom factory.
	method.select(0)
	method.item_selected.emit(0)
	await frames(4)
	check(inputs.visible and is_equal_approx(lime.value, 1.25) and is_equal_approx(soda.value, 1.15) and is_equal_approx(settling.value, 12.0), "lime_soda keeps entered values when re-selected")
	dialog.confirmed.emit()
	await frames(6)

	var built_factories: Array = sandbox.regional_state().factories
	if not check(built_factories.size() == 1, "custom purifying factory built"):
		quit(1); return
	var id1 := int(built_factories[0].id)
	var f1 := find_factory(id1)
	check(bool(f1.get("purification_active", false)), "built factory activates purification")
	var cfg1: Dictionary = f1.get("purification_settings", {})
	check(str(cfg1.get("method", "")) == "lime_soda", "built factory stores lime_soda method")
	check(is_equal_approx(float(cfg1.get("lime_stoichiometric_ratio", 0.0)), 1.25), "built factory stores lime ratio 1.25")
	check(is_equal_approx(float(cfg1.get("soda_stoichiometric_ratio", 0.0)), 1.15), "built factory stores soda ratio 1.15")
	check(is_equal_approx(float(cfg1.get("settling_time_s", 0.0)), 43200.0), "built factory stores 12 h settling time")
	check(is_equal_approx(float(cfg1.get("liquid_depth_m", 0.0)), 1.0) and is_equal_approx(float(cfg1.get("settling_velocity_m_s", 0.0)), 0.0001) and is_equal_approx(float(cfg1.get("filter_solid_capture", 0.0)), 0.99) and is_equal_approx(float(cfg1.get("sludge_liquid_fraction", 0.0)), 0.01) and is_equal_approx(float(cfg1.get("wash_water_kg_per_kg_dry_solid", 0.0)), 1.0), "non-UI PurificationSettings fields retain bundled defaults")
	check(f1.get("actual_purification") == null, "no pre-production actual_purification before produced_days > 0")

	# Build a second Solvay factory choosing bypass.
	view.request_construction()
	var dialog2 := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	var method2 := dialog2.find_child("FactoryPurificationMethod", true, false) as OptionButton
	method2.select(1)
	method2.item_selected.emit(1)
	await frames(4)
	dialog2.confirmed.emit()
	await frames(6)

	var built_factories2: Array = sandbox.regional_state().factories
	if not check(built_factories2.size() == 2, "second bypass factory built"):
		quit(1); return
	var id2 := -1
	for row: Dictionary in built_factories2:
		if int(row.id) != id1: id2 = int(row.id)
	var f2 := find_factory(id2)
	check(not bool(f2.get("purification_active", true)), "bypass factory reports purification_active false")
	check(str(f2.get("purification_settings", {}).get("method", "")) == "bypass", "bypass factory stores bypass method")
	check(f2.get("actual_purification") == null, "bypass factory never has actual_purification")

	# Open region_map: check factory details BEFORE production, then AFTER production.
	await open_scene("region_map")
	var inv: Control = current_scene.inventory
	var regional_json := JSON.stringify(sandbox.regional_state())
	for hidden in ["impurities_kg_per_kg_nacl", "extra_components_kg_per_kg_nacl", "charge_uncertainty_c_per_mol_nacl"]:
		check(not regional_json.contains(hidden), "regional state omits " + hidden)

	inv.select_factory(id1)
	await frames(4)
	check(inv.find_child("FactoryPurificationLime_%d" % id1, true, false) == null, "purifying factory shows no pre-production lime usage")
	check(inv.find_child("FactoryPurificationSoda_%d" % id1, true, false) == null, "purifying factory shows no pre-production soda usage")
	check(inv.find_child("FactoryPurificationSludge_%d" % id1, true, false) == null, "purifying factory shows no pre-production sludge")
	clean_text("inventory purifying before production", inv)
	inv.select_factory(id2)
	await frames(4)
	var none_pre := inv.find_child("FactoryPurificationNone_%d" % id2, true, false) as Label
	check(none_pre != null and none_pre.visible and none_pre.text == tr("regional_inventory.purification.none"), "bypass factory shows bypass wording immediately")
	clean_text("inventory bypass before production", inv)
	inv.select_factory(id1)

	# Advance until both factories have produced at least once.
	var both_produced := false
	for _day in range(20):
		if not check(sandbox.advance_days(1).get("ok", false), "advance regional day"): break
		var a1 := find_factory(id1)
		var a2 := find_factory(id2)
		if bool(a1.get("has_actual_operation", false)) and bool(a2.get("has_actual_operation", false)):
			both_produced = true
			break
	if not check(both_produced, "both factories produced within 20 days (f1=%s f2=%s)" % [JSON.stringify(find_factory(id1).get("reasons", [])), JSON.stringify(find_factory(id2).get("reasons", []))]):
		quit(1); return

	inv.select_factory(id1)
	inv.refresh()
	await frames(6)
	var prod1 := find_factory(id1)
	var actual: Variant = prod1.get("actual_purification")
	if not check(actual is Dictionary, "purifying factory records actual_purification after production"):
		quit(1); return
	var u: Dictionary = actual
	check(float(u.get("lime_kg_per_day", 0.0)) > 0.0 and float(u.get("soda_recycled_kg_per_day", 0.0)) > 0.0 and float(u.get("sludge_kg_per_day", 0.0)) > 0.0, "actual purification masses are positive")
	var lime_row := inv.find_child("FactoryPurificationLime_%d" % id1, true, false) as Label
	var soda_row := inv.find_child("FactoryPurificationSoda_%d" % id1, true, false) as Label
	var sludge_row := inv.find_child("FactoryPurificationSludge_%d" % id1, true, false) as Label
	check(lime_row != null and lime_row.text == fill("regional_inventory.purification.lime", Inventory.quantity(float(u.lime_kg_per_day))), "lime detail row wording & quantity")
	check(soda_row != null and soda_row.text == fill("regional_inventory.purification.soda", Inventory.quantity(float(u.soda_recycled_kg_per_day))), "soda detail row wording & quantity")
	check(sludge_row != null and sludge_row.text == fill("regional_inventory.purification.sludge", Inventory.quantity(float(u.sludge_kg_per_day))), "sludge detail row wording & quantity")

	# Check MINE1b unit formatting rules (< 10 kg two decimals, >= 10 kg grouped whole kg).
	var sample_rows: Array = Inventory.purification_lines({
		"method_code": "ammonia",
		"purification_active": true,
		"actual_purification": {
			"lime_kg_per_day": 1234.6,
			"soda_recycled_kg_per_day": 3.25,
			"sludge_kg_per_day": 9.99,
		},
	})
	check(sample_rows.size() == 3 and sample_rows[0].text == fill("regional_inventory.purification.lime", "1,235 kg") and sample_rows[1].text == fill("regional_inventory.purification.soda", "3.25 kg") and sample_rows[2].text == fill("regional_inventory.purification.sludge", "9.99 kg"), "MINE1b formatting rule in purification lines")

	var expected_lime_text := lime_row.text if lime_row != null else ""
	clean_text("inventory purifying after production", inv)
	if lime_row != null:
		await scroll_to(sludge_row if sludge_row != null else lime_row)
		await capture("factory-details")

	inv.select_factory(id2)
	await frames(4)
	var none_post := inv.find_child("FactoryPurificationNone_%d" % id2, true, false) as Label
	check(none_post != null and none_post.text == tr("regional_inventory.purification.none"), "bypass factory keeps bypass text after production")
	check(inv.find_child("FactoryPurificationLime_%d" % id2, true, false) == null, "bypass factory shows no usage rows")
	clean_text("inventory bypass after production", inv)
	if none_post != null:
		await scroll_to(none_post)
		await capture("factory-bypass")

	# Save workspace, advance more days, load saved workspace, and verify persistence.
	var save_path := "user://proc5c_smoke_test.cfw"
	var abs_save := ProjectSettings.globalize_path(save_path)
	if FileAccess.file_exists(save_path):
		DirAccess.remove_absolute(abs_save)
	check(notes.save_workspace(save_path).get("ok", false), "save workspace")
	check(sandbox.advance_days(2).get("ok", false), "advance extra days after save")
	check(notes.load_workspace(save_path).get("ok", false), "reload saved workspace")
	if FileAccess.file_exists(save_path):
		DirAccess.remove_absolute(abs_save)

	await open_scene("region_map")
	var inv_reloaded: Control = current_scene.inventory
	var rel1 := find_factory(id1)
	var rel2 := find_factory(id2)
	check(bool(rel1.get("purification_active", false)) and is_equal_approx(float(rel1.get("purification_settings", {}).get("lime_stoichiometric_ratio", 0.0)), 1.25), "reloaded factory keeps purification settings")
	var rel_u: Variant = rel1.get("actual_purification")
	check(rel_u is Dictionary and int(rel_u.get("day", -1)) == int(u.get("day", -2)) and is_equal_approx(float(rel_u.get("lime_kg_per_day", 0.0)), float(u.get("lime_kg_per_day", -1.0))) and is_equal_approx(float(rel_u.get("soda_recycled_kg_per_day", 0.0)), float(u.get("soda_recycled_kg_per_day", -1.0))) and is_equal_approx(float(rel_u.get("sludge_kg_per_day", 0.0)), float(u.get("sludge_kg_per_day", -1.0))), "reloaded factory preserves actual_purification exactly")
	check(not bool(rel2.get("purification_active", true)) and str(rel2.get("purification_settings", {}).get("method", "")) == "bypass", "reloaded bypass factory keeps bypass setting")
	inv_reloaded.select_factory(id1)
	await frames(4)
	var rel_lime := inv_reloaded.find_child("FactoryPurificationLime_%d" % id1, true, false) as Label
	check(rel_lime != null and not expected_lime_text.is_empty() and rel_lime.text == expected_lime_text, "reloaded factory renders identical actual usage line")
	clean_text("inventory purifying after reload", inv_reloaded)
	inv_reloaded.select_factory(id2)
	await frames(4)
	var rel_none := inv_reloaded.find_child("FactoryPurificationNone_%d" % id2, true, false) as Label
	check(rel_none != null and rel_none.text == tr("regional_inventory.purification.none"), "reloaded bypass factory renders bypass line")
	clean_text("inventory bypass after reload", inv_reloaded)

	print("PROC5C PASS / %d checks" % checks if failures == 0 else "PROC5C FAILED / %d failures" % failures)
	quit(0 if failures == 0 else 1)
