extends SceneTree
## Integration contract: real GDExtension -> GDScript -> scene/controller.

const Display = preload("res://scripts/formula_display.gd")
var failures: Array[String] = []


func _initialize() -> void:
	call_deferred("_run")


func _check(condition: bool, message: String) -> void:
	if not condition:
		failures.append(message)
		printerr("FAIL: " + message)


func _run() -> void:
	_check(ClassDB.class_exists("ChemCore"), "ChemCore class is registered")
	if not failures.is_empty():
		quit(1)
		return
	var core: RefCounted = ClassDB.instantiate("ChemCore")
	var water: Dictionary = core.parse_formula("H2O")
	_check(water.ok, "H2O parses")
	_check(absf(float(water.get("molar_mass_g_mol", 0.0)) - 18.015) < 0.001, "H2O mass unit conversion")
	_check(water.get("composition", {}) == {"H": 2, "O": 1}, "composition dictionary conversion")
	_check(water.get("charge", 99) == 0 and water.get("molar_mass_unit") == "g/mol", "charge and unit")
	print("H2O molar mass = %.3f g/mol" % float(water.get("molar_mass_g_mol", 0.0)))
	var sulfate: Dictionary = core.parse_formula("SO4^2-")
	_check(sulfate.ok and sulfate.get("charge") == -2, "signed charge conversion")
	var hydrate: Dictionary = core.parse_formula("CuSO4·5H2O")
	_check(hydrate.ok and absf(float(hydrate.get("molar_mass_g_mol", 0.0)) - 249.677) < 0.001, "UTF-8 hydrate")
	var undefined: Dictionary = core.parse_formula("Tc")
	_check(undefined.ok and undefined.get("molar_mass_g_mol") == null, "undefined weight remains null")
	_check(not str(undefined.get("molar_mass_error", "")).is_empty(), "undefined weight carries explanation")
	for invalid: String in ["", "H0", "Xx2", "Ca(OH", "H₂O", "H2O^0+", "H".repeat(4097)]:
		var rejected: Dictionary = core.parse_formula(invalid)
		_check(not rejected.ok and rejected.has("error"), "reject input without crashing: " + invalid.left(30))
	var offset_input := "  CuSO4·5H2O? "
	var rejected: Dictionary = core.parse_formula(offset_input)
	_check(rejected.error.position_char == offset_input.find("?"), "character offset includes leading whitespace")
	_check(rejected.error.position_byte == offset_input.left(offset_input.find("?")).to_utf8_buffer().size(), "byte offset differs after middle dot")
	var table: Dictionary = core.list_elements()
	_check(table.ok and table.elements.size() == 118, "all 118 elements returned")
	var undefined_count := 0
	for index in range(table.elements.size()):
		var element: Dictionary = table.elements[index]
		_check(element.atomic_number == index + 1, "atomic-number order is deterministic")
		_check(not element.name.is_empty() and not element.source.is_empty(), "identity and provenance")
		if element.atomic_weight == null:
			undefined_count += 1
			_check(element.uncertainty == null and element.classification == "undefined", "undefined fields preserved")
	_check(undefined_count == 34, "no isotope mass-number substitution")
	for pair: Array in [["H2O", 0, "H₂O"], ["SO4^2-", -2, "SO₄²−"], ["NH4+", 1, "NH₄⁺"], ["Fe3+", 1, "Fe₃⁺"], ["[Fe(CN)6]4-", -4, "[Fe(CN)₆]⁴−"], ["CuSO4.5H2O", 0, "CuSO₄·5H₂O"]]:
		_check(Display.format_formula(pair[0], pair[1]) == pair[2], "chemical typography: " + pair[0])
	var packed: PackedScene = load("res://scenes/formula_lab.tscn")
	if packed == null:
		_check(false, "main scene loads")
		quit(1)
		return
	var view = packed.instantiate()
	root.add_child(view)
	await process_frame
	await process_frame
	_check(view.mass_label.text == "18.015" and view.formula_label.text == "H₂O", "main scene renders core result")
	var text_server := TextServerManager.get_primary_interface()
	var font: Font = view.theme.default_font
	var weight_tag := text_server.name_to_tag("wght")
	var coordinates := text_server.font_get_variation_coordinates(font.get_rids()[0])
	_check(float(coordinates.get(weight_tag, 0.0)) == 400.0, "Noto Sans JP regular weight reaches text renderer")
	_check(view.get_combined_minimum_size().x <= 1280 and view.get_combined_minimum_size().y <= 720, "1280x720 root minimum")
	_check_layout(view, Rect2(0, 0, 1280, 720))
	view.formula_input.text = "SO4^2-"
	view.submit_formula()
	_check(view.formula_label.text == "SO₄²−" and view.charge_label.text == "-2", "ion UI")
	view.formula_input.text = "H0"
	view.submit_formula(true)
	_check(not view.error_label.text.is_empty() and view.mass_label.text == "—", "error clears stale results")
	_check(view.formula_input.caret_column == 1, "error points to offending input")
	view.formula_input.text = "Tc"
	view.submit_formula()
	_check(view.mass_label.text == str(TranslationServer.translate("formula_lab.submit_formula.mass_label_text")), "undefined mass UI")
	for long_input: String in ["H".repeat(256), "H" + "x".repeat(512)]:
		view.formula_input.text = long_input
		view.submit_formula()
		await process_frame
		await process_frame
		_check_layout(view, Rect2(0, 0, 1280, 720))
	view.element_search.text = "Oganesson"
	view.element_search.text_changed.emit("Oganesson")
	_check(view.element_rows.get_child_count() == 1, "element filtering")
	view.free()
	if failures.is_empty():
		print("M2-G PASS: extension, provenance, errors, typography, scene and layout")
	quit(0 if failures.is_empty() else 1)


func _check_layout(node: Node, bounds: Rect2) -> void:
	if node is Control and not node is ScrollContainer:
		var rect: Rect2 = node.get_global_rect()
		_check(rect.position.x >= -1 and rect.position.y >= -1 and rect.end.x <= bounds.end.x + 1 and rect.end.y <= bounds.end.y + 1, "in viewport: %s %s" % [node.name, rect])
	if node is ScrollContainer:
		return  # Its content deliberately extends beyond the clipping rectangle.
	for child in node.get_children():
		_check_layout(child, bounds)
