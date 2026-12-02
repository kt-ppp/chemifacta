extends SceneTree
## UI2: factory detail stream names (name + conventional formula),
## ion/neutral distinction via Rust charge+phase, descending mass order,
## collapsing < 0.005 kg/day into one trace line, and save/reload persistence.
const T = preload("res://tests/text_check.gd")
const Fixture = preload("res://tests/m14_fixture.gd")

const FORBIDDEN_TEXT := [
	"TODO",
	"RUST_",
	"regional_inventory.",
	"factory_operation.",
	"location_study.",
	"{",
	"}",
	"%s",
	"%d",
	"%%",
	"nan",
	"inf",
]

const FORBIDDEN_FORMULAS := [
	"CCaO",
	"H₂MgO₂",
	"H2MgO2",
	"O₄S",
	"O4S",
	"CHO₃",
	"CHO3",
	"H₃N",
	"H3N",
	"H₄N",
	"H4N",
	"ClH",
	"ClNa",
	"CNa₂O₃",
	"CNa2O3",
	"Na₂O₄S",
	"Na2O4S",
	"HO₄S",
	"HO4S",
	"H₂O₄S",
	"H2O4S",
	"HNaO₄S",
	"HNaO4S",
	"O₂S",
	"O2S",
]

const STANDALONE_BAD_SYMBOLS := ["HO", "Ca", "Cl", "Na", "K", "Mg", "H"]

var checks := 0
var failures := 0
var sandbox: Node
var region: Node
var notes: Node
var capture_dir := ""
var Inventory

func _initialize() -> void:
	call_deferred("run")

func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: UI2 " + message)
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
	check(root.get_texture().get_image().save_png(capture_dir.path_join("ui2-" + name + ".png")) == OK, "capture " + name)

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

func detail_lines(inv: Control) -> Array[String]:
	var lines: Array[String] = []
	for child in inv.factory_details.get_children():
		if child is Label and (child as Label).visible:
			lines.append((child as Label).text)
	return lines

func parse_stream_kg(line: String) -> float:
	# Format: "<prefix> <name> <amount> kg/日"
	var parts := line.split(" ")
	if parts.size() < 4:
		return -1.0
	return float(parts[2].replace(",", ""))

func test_table_and_helpers() -> void:
	# All 31 confirmed species: name (conventional formula)
	var confirmed := [
		["H2O", 0, "liquid", "regional_inventory.species.h2o", "（H₂O）"],
		["CO2", 0, "gas", "regional_inventory.species.co2", "（CO₂）"],
		["NH3", 0, "gas", "regional_inventory.species.nh3", "（NH₃）"],
		["HCl", 0, "gas", "regional_inventory.species.hcl", "（HCl）"],
		["NaCl", 0, "solid", "regional_inventory.species.nacl", "（NaCl）"],
		["CaCl2", 0, "solid", "regional_inventory.species.cacl2", "（CaCl₂）"],
		["MgCl2", 0, "solid", "regional_inventory.species.mgcl2", "（MgCl₂）"],
		["NH4Cl", 0, "solid", "regional_inventory.species.nh4cl", "（NH₄Cl）"],
		["KCl", 0, "solid", "regional_inventory.species.kcl", "（KCl）"],
		["Na2CO3", 0, "solid", "regional_inventory.species.na2co3", "（Na₂CO₃）"],
		["NaHCO3", 0, "solid", "regional_inventory.species.nahco3", "（NaHCO₃）"],
		["CaCO3", 0, "solid", "regional_inventory.species.caco3", "（CaCO₃）"],
		["MgCO3", 0, "aqueous", "regional_inventory.species.mgco3", "（MgCO₃）"],
		["Ca(OH)2", 0, "solid", "regional_inventory.species.ca_oh_2", "（Ca(OH)₂）"],
		["Mg(OH)2", 0, "solid", "regional_inventory.species.mg_oh_2", "（Mg(OH)₂）"],
		["CaO", 0, "solid", "regional_inventory.species.cao", "（CaO）"],
		["CaSO4", 0, "solid", "regional_inventory.species.caso4", "（CaSO₄）"],
		["Na2SO4", 0, "solid", "regional_inventory.species.na2so4", "（Na₂SO₄）"],
		["MgSO4", 0, "solid", "regional_inventory.species.mgso4", "（MgSO₄）"],
		["CaS", 0, "solid", "regional_inventory.species.cas", "（CaS）"],
		["Na", 1, "aqueous", "regional_inventory.species.na_ion", "（Na⁺）"],
		["K", 1, "aqueous", "regional_inventory.species.k_ion", "（K⁺）"],
		["Ca", 2, "aqueous", "regional_inventory.species.ca_ion", "（Ca²⁺）"],
		["Mg", 2, "aqueous", "regional_inventory.species.mg_ion", "（Mg²⁺）"],
		["NH4", 1, "aqueous", "regional_inventory.species.nh4_ion", "（NH₄⁺）"],
		["H", 1, "aqueous", "regional_inventory.species.h_ion", "（H⁺）"],
		["Cl", -1, "aqueous", "regional_inventory.species.cl_ion", "（Cl−）"],
		["SO4", -2, "aqueous", "regional_inventory.species.so4_ion", "（SO₄²−）"],
		["CO3", -2, "aqueous", "regional_inventory.species.co3_ion", "（CO₃²−）"],
		["HCO3", -1, "aqueous", "regional_inventory.species.hco3_ion", "（HCO₃−）"],
		["OH", -1, "aqueous", "regional_inventory.species.oh_ion", "（OH−）"],
		["C", 0, "solid", "regional_inventory.species.c", "（C）"],
		["HSO4", -1, "aqueous", "regional_inventory.species.hso4_ion", "（HSO₄−）"],
		["N2", 0, "gas", "regional_inventory.species.n2", "（N₂）"],
		["O2", 0, "gas", "regional_inventory.species.o2", "（O₂）"],
		["NaHSO4", 0, "solid", "regional_inventory.species.nahso4", "（NaHSO₄）"],
		["NO2", 0, "gas", "regional_inventory.species.no2", "（NO₂）"],
		["NO", 0, "gas", "regional_inventory.species.no", "（NO）"],
		["N2O", 0, "gas", "regional_inventory.species.n2o", "（N₂O）"],
		["SO2", 0, "gas", "regional_inventory.species.so2", "（SO₂）"],
		["NOHSO4", 0, "solid", "regional_inventory.species.nohso4", "（NOHSO₄）"],
		["FeS2", 0, "solid", "RUST_REGIONAL_MATERIAL_PYRITE", "（FeS₂）"],
	]
	for entry: Array in confirmed:
		var got: String = Inventory.stream_name({"component": entry[0], "charge": entry[1], "phase": entry[2]})
		var expected := tr(entry[3])
		check(got == expected and expected.ends_with(entry[4]), "species %s (%d, %s) -> %s (got %s)" % [entry[0], entry[1], entry[2], expected, got])

	# Existing special names remain intact.
	check(Inventory.stream_name({"component": tr("RUST_REGIONAL_MATERIAL_NITRE"), "material": "nitre"}) == tr("regional_inventory.nitre"), "nitre special name")
	check(Inventory.stream_name({"component": "Fe2O3"}) == tr("regional_inventory.cinder"), "Fe2O3 special name")

	# Ion vs neutral distinction (never confuse neutral element/radical with aqueous ion).
	check(Inventory.stream_name({"component": "Ca", "charge": 0, "phase": "solid"}) == "Ca", "neutral Ca stays Ca")
	check(Inventory.stream_name({"component": "HO", "charge": 0, "phase": "gas"}) == "HO", "neutral HO stays HO")
	check(Inventory.stream_name({"component": "Na", "charge": 0, "phase": "solid"}) == "Na", "neutral Na stays Na")
	check(Inventory.stream_name({"component": "CO3", "charge": 0, "phase": "gas"}) == "CO₃", "neutral CO3 is not carbonate ion")
	check(Inventory.stream_name({"component": "OH", "charge": -1, "phase": "solid"}) == "OH−", "non-aqueous OH- does not use aqueous ion name")
	check(Inventory.stream_name({"component": "HSO4", "charge": 0, "phase": "gas"}) == "HSO₄", "neutral HSO4 does not use aqueous HSO4- name")

	# Unmapped species fallback: formula only, no invented name.
	check(Inventory.stream_name({"component": "Fe3", "charge": 1, "phase": "aqueous"}) == "Fe₃⁺", "unmapped charged species renders formula")
	check(Inventory.stream_name({"component": "CH4", "charge": 0, "phase": "gas"}) == "CH₄", "unmapped neutral species renders formula")

	# Phase suffix when and only when a substance appears in 2+ phases in the same list.
	var h2o_gas: String = Inventory.stream_name({"component": "H2O", "charge": 0, "phase": "gas"}, true)
	var h2o_liq: String = Inventory.stream_name({"component": "H2O", "charge": 0, "phase": "liquid"}, true)
	var nh3_gas: String = Inventory.stream_name({"component": "NH3", "charge": 0, "phase": "gas"}, true)
	var nh3_aq: String = Inventory.stream_name({"component": "NH3", "charge": 0, "phase": "aqueous"}, true)
	var caco3_sol: String = Inventory.stream_name({"component": "CaCO3", "charge": 0, "phase": "solid"}, true)
	var sep := tr("planet.list_separator")
	check(h2o_gas.ends_with("（H₂O" + sep + tr("regional_inventory.phase.gas") + "）"), "H2O gas phase suffix: " + h2o_gas)
	check(h2o_liq.ends_with("（H₂O" + sep + tr("regional_inventory.phase.liquid") + "）"), "H2O liquid phase suffix: " + h2o_liq)
	check(nh3_gas.ends_with("（NH₃" + sep + tr("regional_inventory.phase.gas") + "）"), "NH3 gas phase suffix: " + nh3_gas)
	check(nh3_aq.ends_with("（NH₃" + sep + tr("regional_inventory.phase.aqueous") + "）"), "NH3 aqueous phase suffix: " + nh3_aq)
	check(caco3_sol.ends_with("（CaCO₃" + sep + tr("regional_inventory.phase.solid") + "）"), "CaCO3 solid phase suffix: " + caco3_sol)
	var multi: Dictionary = Inventory.multi_phase_keys([
		{"component": "H2O", "charge": 0, "phase": "liquid"},
		{"component": "H2O", "charge": 0, "phase": "gas"},
		{"component": "CO2", "charge": 0, "phase": "gas"},
	])
	check(multi.has("H2O|0") and not multi.has("CO2|0"), "multi_phase_keys marks only 2+ phase species")

	# Threshold (< 0.005 kg/day) and descending sort.
	var grouped: Dictionary = Inventory.stream_rows([
		{"component": "CaS", "charge": 0, "phase": "solid", "kg_per_day": 0.00499},
		{"component": "NaCl", "charge": 0, "phase": "solid", "kg_per_day": 0.005},
		{"component": "CaCO3", "charge": 0, "phase": "solid", "kg_per_day": 35.0},
		{"component": "OH", "charge": -1, "phase": "aqueous", "kg_per_day": 0.0},
	])
	check(int(grouped.trace_count) == 2, "0.00499 and 0.0 collapse as 2 trace items")
	check(grouped.visible.size() == 2 and grouped.visible[0].component == "CaCO3" and grouped.visible[1].component == "NaCl", "visible rows sorted descending and 0.005 kept")
	var no_trace: Dictionary = Inventory.stream_rows([
		{"component": "CaCO3", "charge": 0, "phase": "solid", "kg_per_day": 10.0},
	])
	check(int(no_trace.trace_count) == 0 and no_trace.visible.size() == 1, "zero trace count when all >= 0.005")

func verify_factory_detail(inv: Control, id: int, label: String, expected_names: Array[String]) -> Array[String]:
	inv.select_factory(id)
	inv.refresh()
	await frames(4)
	var lines := detail_lines(inv)
	var joined := "\n".join(lines)
	clean_text(label, inv)
	for bad in FORBIDDEN_FORMULAS:
		check(not joined.contains(bad), "%s shows no internal formula %s" % [label, bad])

	var input_prefix := tr("regional_inventory.refresh.label_3").get_slice("%s", 0)
	var emission_prefix := tr("regional_inventory.refresh.label_4").get_slice("%s", 0)
	var zero_stream_tail := " 0.00 " + tr("regional_inventory.refresh.label_4").get_slice("%s", 2)
	check(not joined.contains(zero_stream_tail), "%s shows no 0.00 kg/day stream row" % label)
	var prev_input := INF
	var prev_emission := INF
	var input_count := 0
	var emission_count := 0
	var trace_index := -1
	var last_emission_index := -1

	var seen_emission_names: Dictionary = {}
	for idx in range(lines.size()):
		var line := lines[idx]
		var is_input := line.begins_with(input_prefix)
		var is_emission := line.begins_with(emission_prefix)
		if is_input or is_emission:
			var parts := line.split(" ")
			if check(parts.size() >= 4, "%s stream line format: %s" % [label, line]):
				var stream_label := parts[1]
				for bad_sym in STANDALONE_BAD_SYMBOLS:
					check(stream_label != bad_sym, "%s does not show bare %s (%s)" % [label, bad_sym, line])
				if is_emission:
					check(not seen_emission_names.has(stream_label), "%s emission name is unique in list: %s" % [label, stream_label])
					seen_emission_names[stream_label] = true
			var kg := parse_stream_kg(line)
			if is_input:
				input_count += 1
				check(kg <= prev_input + 0.01, "%s inputs sorted descending (%s <= %s): %s" % [label, kg, prev_input, line])
				prev_input = kg
			else:
				emission_count += 1
				last_emission_index = idx
				check(kg <= prev_emission + 0.01, "%s emissions sorted descending (%s <= %s): %s" % [label, kg, prev_emission, line])
				prev_emission = kg
		elif line.begins_with(tr("regional_inventory.refresh.trace_streams").get_slice("%d", 0)):
			trace_index = idx

	check(input_count > 0 and emission_count > 0, "%s has visible input and emission rows (%d, %d)" % [label, input_count, emission_count])

	# Verify against DTO quantities & trace count.
	var dto := find_factory(id)
	var expected_trace := 0
	for list_key in ["inputs", "emissions"]:
		var prev_dto := INF
		for item: Dictionary in dto.get(list_key, []):
			var kg := float(item.get("kg_per_day", 0.0))
			check(kg <= prev_dto + 1e-12, "%s DTO %s sorted descending" % [label, list_key])
			prev_dto = kg
			if kg < 0.005:
				expected_trace += 1

	var trace_label := inv.find_child("FactoryTraceStreams_%d" % id, true, false) as Label
	if expected_trace > 0:
		check(trace_label != null and trace_label.visible, "%s shows trace summary label" % label)
		if trace_label != null:
			check(trace_label.theme_type_variation == "NoteLabel", "%s trace label uses NoteLabel" % label)
			check(trace_label.text == tr("regional_inventory.refresh.trace_streams") % expected_trace, "%s trace count %d (%s)" % [label, expected_trace, trace_label.text])
		check(trace_index == last_emission_index + 1, "%s trace line sits directly after emissions" % label)
	else:
		check(trace_label == null, "%s hides trace line when 0 trace species" % label)

	for expected_name in expected_names:
		check(joined.contains(expected_name), "%s shows %s" % [label, expected_name])
	return lines

func run() -> void:
	Inventory = load("res://scripts/regional_inventory.gd")
	var args := OS.get_cmdline_user_args()
	if not args.is_empty(): capture_dir = args[0]
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")

	if not check(sandbox.start_new().get("ok", false), "new sandbox"): quit(1); return
	test_table_and_helpers()

	if not check(sandbox.borrow_loan("long").get("ok", false) and sandbox.borrow_loan("medium").get("ok", false), "borrow construction loans"):
		quit(1); return

	var industry: RefCounted = ClassDB.instantiate("IndustrySession")
	if not check(industry.call("start_comparison", region.session).get("ok", false), "start comparison"):
		quit(1); return
	var study: Dictionary = industry.evaluate({"route": "both", "recovery_after": 0.995})
	if not check(study.get("ok", false), "both-route comparison"):
		quit(1); return
	if not check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "survey sources"):
		quit(1); return

	var shore := Fixture.shore_candidate(study)
	var default_conditions: Dictionary = notes.ensure_recovery().get_state().default_conditions

	var b_purify: Dictionary = sandbox.build_factory_conditions(shore, "solvay", default_conditions, 0.1, -1, {"method": "lime_soda"})
	var b_bypass: Dictionary = sandbox.build_factory_conditions(shore, "solvay", default_conditions, 0.1, -1, {"method": "bypass"})
	var b_sulfate: Dictionary = sandbox.build_factory(shore, "leblanc", 0.995, 0.25)
	if not check(b_purify.get("ok", false) and b_bypass.get("ok", false) and b_sulfate.get("ok", false), "build all 3 factories"):
		quit(1); return

	var id_purify := int(b_purify.factory_id)
	var id_bypass := int(b_bypass.factory_id)
	var id_sulfate := int(b_sulfate.factory_id)

	# Pre-production factory has no trace line.
	await open_scene("region_map")
	var inv_pre: Control = current_scene.inventory
	inv_pre.select_factory(id_purify)
	await frames(3)
	check(inv_pre.find_child("FactoryTraceStreams_%d" % id_purify, true, false) == null, "no trace line before production")

	# Advance days until all 3 factories have operated.
	var all_operated := false
	for _day in range(25):
		if not check(sandbox.advance_days(1).get("ok", false), "advance day"): break
		if bool(find_factory(id_purify).get("has_actual_operation", false)) \
				and bool(find_factory(id_bypass).get("has_actual_operation", false)) \
				and bool(find_factory(id_sulfate).get("has_actual_operation", false)):
			all_operated = true
			break
	if not check(all_operated, "all 3 factories produced"):
		quit(1); return

	await open_scene("region_map")
	var inv: Control = current_scene.inventory

	var h2o_liq: String = Inventory.stream_name({"component": "H2O", "charge": 0, "phase": "liquid"}, true)
	var h2o_gas: String = Inventory.stream_name({"component": "H2O", "charge": 0, "phase": "gas"}, true)
	var nh3_gas: String = Inventory.stream_name({"component": "NH3", "charge": 0, "phase": "gas"}, true)
	var nh3_aq: String = Inventory.stream_name({"component": "NH3", "charge": 0, "phase": "aqueous"}, true)

	var expected_purify: Array[String] = [
		h2o_liq, h2o_gas, tr("regional_inventory.species.co2"), tr("regional_inventory.species.caco3"),
		tr("regional_inventory.species.cl_ion"), tr("regional_inventory.species.ca_ion"), tr("regional_inventory.species.na_ion"),
		tr("regional_inventory.species.mg_oh_2"), tr("regional_inventory.species.so4_ion"), nh3_gas, nh3_aq,
	]
	var expected_bypass: Array[String] = [
		h2o_liq, h2o_gas, tr("regional_inventory.species.co2"), tr("regional_inventory.species.cl_ion"),
		tr("regional_inventory.species.ca_ion"), tr("regional_inventory.species.caco3"), tr("regional_inventory.species.so4_ion"),
		tr("regional_inventory.species.na_ion"), tr("regional_inventory.species.mg_ion"), nh3_gas, nh3_aq,
	]
	var expected_sulfate: Array[String] = [
		tr("regional_inventory.species.co2"), tr("regional_inventory.species.h2o"), tr("regional_inventory.species.hcl"),
		tr("regional_inventory.species.cas"), tr("regional_inventory.species.caco3"), tr("regional_inventory.species.c"),
		tr("regional_inventory.species.nacl"), tr("regional_inventory.species.na2co3"), tr("regional_inventory.species.na2so4"),
		tr("regional_inventory.species.na_ion"), tr("regional_inventory.species.oh_ion"),
	]

	var sep := tr("planet.list_separator")
	var lines_purify := await verify_factory_detail(inv, id_purify, "ammonia purified", expected_purify)
	var joined_purify := "\n".join(lines_purify)
	check(not joined_purify.contains("（CaCO₃" + sep), "single-phase CaCO3 omits phase suffix in ammonia purified")
	var trace_purify := inv.find_child("FactoryTraceStreams_%d" % id_purify, true, false) as Control
	if trace_purify != null: await scroll_to(trace_purify)
	await capture("ammonia-purified")

	var lines_bypass := await verify_factory_detail(inv, id_bypass, "ammonia bypass", expected_bypass)
	var joined_bypass := "\n".join(lines_bypass)
	check(not joined_bypass.contains("（CaCO₃" + sep), "single-phase CaCO3 omits phase suffix in ammonia bypass")
	var trace_bypass := inv.find_child("FactoryTraceStreams_%d" % id_bypass, true, false) as Control
	if trace_bypass != null: await scroll_to(trace_bypass)
	await capture("ammonia-bypass")

	var lines_sulfate := await verify_factory_detail(inv, id_sulfate, "sulfate", expected_sulfate)
	var joined_sulfate := "\n".join(lines_sulfate)
	for pkey in ["gas", "liquid", "aqueous", "solid"]:
		check(not joined_sulfate.contains(sep + tr("regional_inventory.phase." + pkey)), "sulfate has no multi-phase species so omits phase suffix (%s)" % pkey)
	var trace_sulfate := inv.find_child("FactoryTraceStreams_%d" % id_sulfate, true, false) as Control
	if trace_sulfate != null: await scroll_to(trace_sulfate)
	await capture("sulfate")

	# Save and reload, then verify identical rendered factory details.
	var save_path := "user://ui2_smoke_test.cfw"
	var abs_save := ProjectSettings.globalize_path(save_path)
	if FileAccess.file_exists(save_path):
		DirAccess.remove_absolute(abs_save)
	check(notes.save_workspace(save_path).get("ok", false), "save workspace")
	check(sandbox.advance_days(2).get("ok", false), "advance after save")
	check(notes.load_workspace(save_path).get("ok", false), "load saved workspace")
	if FileAccess.file_exists(save_path):
		DirAccess.remove_absolute(abs_save)

	await open_scene("region_map")
	var inv_reloaded: Control = current_scene.inventory
	var rel_purify := await verify_factory_detail(inv_reloaded, id_purify, "reloaded ammonia purified", expected_purify)
	var rel_bypass := await verify_factory_detail(inv_reloaded, id_bypass, "reloaded ammonia bypass", expected_bypass)
	var rel_sulfate := await verify_factory_detail(inv_reloaded, id_sulfate, "reloaded sulfate", expected_sulfate)
	check(rel_purify == lines_purify, "reloaded ammonia purified lines match")
	check(rel_bypass == lines_bypass, "reloaded ammonia bypass lines match")
	check(rel_sulfate == lines_sulfate, "reloaded sulfate lines match")
	check(inv_reloaded.method_name("saltworks") == tr("RUST_INDUSTRY_ROUTE_SALTWORKS"), "saltworks factory label uses catalog route")
	# TXT1: the map's factory cards name each method as the factory list does.
	var card_names := {"sulfate": tr("regional_inventory.method_name.text_2"), "ammonia": tr("regional_inventory.method_name.text"), "lead_chamber": tr("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER"), "saltworks": tr("RUST_INDUSTRY_ROUTE_SALTWORKS")}
	for code: String in card_names:
		check(current_scene.map.factory_method_name({"method_code": code}) == card_names[code], "TXT1 map card " + code)
	check(inv_reloaded.component_name("NaCl") == tr("RUST_REGIONAL_MATERIAL_SALT"), "warehouse salt label uses catalog name")

	print("UI2 PASS %d checks" % checks if failures == 0 else "FAIL: UI2 %d/%d" % [failures, checks])
	quit(0 if failures == 0 else 1)
