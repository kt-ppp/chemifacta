extends Control
## View/controller only. All compositions and masses come from ChemCore.

const FormulaView = preload("res://scripts/research_notebook.gd")
const Display = preload("res://scripts/formula_display.gd")

var core: RefCounted
var elements: Array = []
var element_by_symbol: Dictionary = {}
var formula_input: LineEdit
var element_search: LineEdit
var element_rows: VBoxContainer
var composition_rows: VBoxContainer
var formula_label: Label
var mass_label: Label
var charge_label: Label
var status_label: Label
var error_label: Label
var mass_note: Label
var provenance_label: Label
var last_result: Dictionary = {}


func _ready() -> void:
	# PERF4b: the parts are added while the screen is hidden (docs/perf/PERF4.md 6).
	FormulaView.build_hidden(self, _build_screen)
	# A hidden control cannot take the keyboard focus: after the screen is shown.
	if formula_input != null and not elements.is_empty():
		formula_input.grab_focus()
		formula_input.caret_column = formula_input.text.length()


func _build_screen() -> void:
	_build_ui()
	if not ClassDB.class_exists("ChemCore"):
		status_label.text = tr("formula_lab.ready.status_label_text")
		status_label.theme_type_variation = "DangerLabel"
		error_label.text = tr("formula_lab.ready.error_label_text")
		return
	core = ClassDB.instantiate("ChemCore")
	var response: Dictionary = core.list_elements()
	if not response.ok:
		error_label.text = str(response.error.message)
		return
	elements = response.elements
	for element: Dictionary in elements:
		element_by_symbol[element.symbol] = element
	provenance_label.text = tr("formula_lab.ready.provenance_label_text") % [response.dataset, response.source, response.accessed]
	provenance_label.tooltip_text = response.license_note
	_filter_elements("")
	formula_input.text = "H2O"
	submit_formula()


func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	preload("res://scripts/sandbox_bar.gd").install(self, "formula_lab", margin)
	var shell := VBoxContainer.new()
	shell.add_theme_constant_override("separation", 8)
	margin.add_child(shell)
	var header := HBoxContainer.new()
	shell.add_child(header)
	preload("res://scripts/research_notebook.gd").screen_title(header, tr("formula_lab.build_ui.label"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	header.add_child(_label("M2-G", "MonoLabel"))
	var body := HBoxContainer.new()
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	shell.add_child(body)
	_build_elements(body)
	_build_workbench(body)
	_build_results(body)
	_build_footer(shell)


func _build_elements(parent: Control) -> void:
	var content := _panel(parent, tr("formula_lab.build_elements.content"), 272)
	content.add_child(_label(tr("formula_lab.build_elements.label"), "NoteLabel"))
	element_search = LineEdit.new()
	element_search.placeholder_text = tr("formula_lab.build_elements.element_search_placeholder_text")
	element_search.custom_minimum_size.y = 36
	element_search.text_changed.connect(_filter_elements)
	content.add_child(element_search)
	var legend := _label(tr("formula_lab.build_elements.legend"), "NoteLabel")
	legend.tooltip_text = tr("formula_lab.build_elements.legend_tooltip_text")
	content.add_child(legend)
	var scroll := ScrollContainer.new()
	scroll.name = "ElementScroll"
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	content.add_child(scroll)
	element_rows = VBoxContainer.new()
	element_rows.add_theme_constant_override("separation", 0)
	element_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(element_rows)
	content.add_child(_label(tr("formula_lab.build_elements.label_2"), "WarningLabel"))


func _build_workbench(parent: Control) -> void:
	var content := _panel(parent, tr("formula_lab.build_workbench.content"))
	content.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.add_child(_label(tr("formula_lab.build_workbench.label"), "MutedLabel"))
	var input_row := HBoxContainer.new()
	content.add_child(input_row)
	formula_input = LineEdit.new()
	formula_input.name = "FormulaInput"
	formula_input.placeholder_text = tr("formula_lab.build_workbench.formula_input_placeholder_text")
	formula_input.max_length = 4096
	formula_input.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	formula_input.custom_minimum_size = Vector2(120, 40)
	formula_input.add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
	formula_input.text_submitted.connect(func(_text: String): submit_formula(true))
	formula_input.text_changed.connect(func(_text: String): submit_formula())
	input_row.add_child(formula_input)
	var calculate := Button.new()
	calculate.theme_type_variation = "AccentButton"
	calculate.custom_minimum_size.x = 64
	calculate.pressed.connect(func(): submit_formula(true))
	input_row.add_child(calculate)
	calculate.text = tr("formula_lab.build_workbench.calculate_text")
	var examples := HBoxContainer.new()
	content.add_child(examples)
	for example: String in ["H2O", "Ca(OH)2", "CuSO4·5H2O", "SO4^2-"]:
		var button := Button.new()
		button.add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
		button.add_theme_font_size_override("font_size", 12)
		button.pressed.connect(_use_example.bind(example))
		examples.add_child(button)
		button.text = example
	var hint := _label(tr("formula_lab.build_workbench.hint"), "NoteLabel")
	content.add_child(hint)
	content.add_child(HSeparator.new())
	status_label = _label(tr("formula_lab.build_workbench.status_label"), "MutedLabel")
	content.add_child(status_label)
	error_label = _label("", "DangerLabel")
	error_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	error_label.max_lines_visible = 2
	error_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	content.add_child(error_label)
	content.add_child(_label(tr("formula_lab.build_workbench.label_2"), "SectionTitle"))
	content.add_child(_label(tr("formula_lab.build_workbench.label_3"), "NoteLabel"))
	var scroll := ScrollContainer.new()
	scroll.name = "CompositionScroll"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content.add_child(scroll)
	composition_rows = VBoxContainer.new()
	composition_rows.add_theme_constant_override("separation", 0)
	composition_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(composition_rows)
	var note := _label(tr("formula_lab.build_workbench.note"), "NoteLabel")
	note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	content.add_child(note)


func _build_results(parent: Control) -> void:
	var content := _panel(parent, tr("formula_lab.build_results.content"), 296)
	content.add_child(_label(tr("formula_lab.build_results.label"), "MutedLabel"))
	formula_label = _label("—", "FormulaLabel")
	formula_label.name = "RenderedFormula"
	formula_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
	formula_label.max_lines_visible = 1
	formula_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	formula_label.custom_minimum_size.y = 36
	content.add_child(formula_label)
	content.add_child(HSeparator.new())
	content.add_child(_label(tr("formula_lab.build_results.label_2"), "SectionTitle"))
	mass_label = _label("—", "NumberLabel")
	mass_label.name = "MolarMass"
	mass_label.autowrap_mode = TextServer.AUTOWRAP_ARBITRARY
	mass_label.max_lines_visible = 1
	mass_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	content.add_child(mass_label)
	content.add_child(_label("g/mol", "MutedLabel"))
	mass_note = _label("", "WarningLabel")
	mass_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	content.add_child(mass_note)
	content.add_child(HSeparator.new())
	content.add_child(_label(tr("formula_lab.build_results.label_3"), "SectionTitle"))
	charge_label = _label("—", "NumberLabel")
	content.add_child(charge_label)
	var charge_note := _label(tr("formula_lab.build_results.charge_note"), "NoteLabel")
	charge_note.tooltip_text = tr("formula_lab.build_results.charge_note_tooltip_text")
	content.add_child(charge_note)
	var spacer := Control.new()
	spacer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	content.add_child(spacer)
	var caution := _label(tr("formula_lab.build_results.caution"), "WarningLabel")
	caution.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	content.add_child(caution)


func _build_footer(parent: Control) -> void:
	var content := _panel(parent, tr("formula_lab.build_footer.content"))
	content.add_theme_constant_override("separation", 4)
	provenance_label = _label("", "NoteLabel")
	provenance_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	content.add_child(provenance_label)
	var limits := _label(tr("formula_lab.build_footer.limits"), "WarningLabel")
	limits.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	content.add_child(limits)


func submit_formula(focus_error: bool = false) -> void:
	if core == null:
		return
	last_result = core.parse_formula(formula_input.text)
	_clear_rows(composition_rows)
	error_label.text = ""
	error_label.tooltip_text = ""
	if not last_result.ok:
		status_label.text = tr("formula_lab.submit_formula.status_label_text")
		status_label.theme_type_variation = "DangerLabel"
		var error: Dictionary = last_result.error
		if error.position_char != null:
			error_label.text = tr("formula_lab.submit_formula.error_label_text") % [int(error.position_char) + 1, error.position_byte, error.message]
			if focus_error:
				formula_input.grab_focus()
				formula_input.caret_column = error.position_char
				formula_input.select(error.position_char, mini(error.position_char + 1, formula_input.text.length()))
		else:
			error_label.text = str(error.message)
		error_label.tooltip_text = error_label.text
		formula_label.text = "—"
		formula_label.tooltip_text = ""
		mass_label.text = "—"
		mass_label.tooltip_text = ""
		charge_label.text = "—"
		mass_note.text = tr("formula_lab.submit_formula.mass_note_text")
		return
	status_label.text = tr("formula_lab.submit_formula.status_label_text_2")
	status_label.theme_type_variation = "SuccessLabel"
	formula_label.text = Display.format_formula(last_result.formula, last_result.charge)
	formula_label.tooltip_text = last_result.formula
	charge_label.text = "%+d" % int(last_result.charge) if last_result.charge != 0 else "0"
	if last_result.molar_mass_g_mol == null:
		mass_label.text = tr("formula_lab.submit_formula.mass_label_text")
		mass_label.tooltip_text = str(last_result.molar_mass_error)
		mass_note.text = "! " + str(last_result.molar_mass_error)
	else:
		mass_label.text = "%.3f" % float(last_result.molar_mass_g_mol)
		mass_label.tooltip_text = mass_label.text + " g/mol"
		mass_note.text = tr("formula_lab.submit_formula.mass_note_text_2")
	var index := 0
	for symbol: String in last_result.composition:
		var row := _data_row(composition_rows, index)
		row.add_child(_label(symbol, "MonoLabel"))
		var name_label := _label(element_by_symbol[symbol].name, "MutedLabel")
		name_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		row.add_child(name_label)
		row.add_child(_label(str(last_result.composition[symbol]), "MonoLabel"))
		index += 1


func _filter_elements(query: String) -> void:
	_clear_rows(element_rows)
	var index := 0
	for element: Dictionary in elements:
		var haystack := "%s %s %d" % [element.symbol, element.name, element.atomic_number]
		if not query.is_empty() and not query.to_lower() in haystack.to_lower():
			continue
		var row := _data_row(element_rows, index)
		var button := Button.new()
		button.flat = true
		button.add_theme_font_override("font", theme.get_font("font", "MonoLabel"))
		button.custom_minimum_size = Vector2(80, 28)
		button.pressed.connect(_insert_element.bind(element.symbol))
		row.add_child(button)
		button.text = "%3d  %-2s" % [element.atomic_number, element.symbol]
		var details := VBoxContainer.new()
		details.add_theme_constant_override("separation", 0)
		details.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(details)
		var name_label := _label(element.name, "NoteLabel")
		name_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		details.add_child(name_label)
		var weight := tr("formula_lab.filter_elements.weight")
		if element.atomic_weight != null:
			weight = "%s ± %s" % [str(element.atomic_weight), str(element.uncertainty)]
			if element.classification == "conventional":
				weight = "△ " + weight
		var weight_label := _label(weight, "NoteLabel")
		weight_label.tooltip_text = "%s\n%s" % [element.source, str(element.notes)]
		details.add_child(weight_label)
		index += 1
	if index == 0:
		element_rows.add_child(_label(tr("formula_lab.filter_elements.label"), "MutedLabel"))


func _use_example(value: String) -> void:
	formula_input.text = value
	submit_formula()
	formula_input.grab_focus()
	formula_input.caret_column = value.length()


func _insert_element(symbol: String) -> void:
	formula_input.insert_text_at_caret(symbol)
	formula_input.grab_focus()
	submit_formula()


func _panel(parent: Control, title: String, width: int = 0) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = width
	parent.add_child(panel)
	var content := VBoxContainer.new()
	panel.add_child(content)
	content.add_child(_label(title, "PanelTitle"))
	return content


func _label(value: String, variant: String = "") -> Label:
	var label := Label.new()
	label.text = value
	label.theme_type_variation = variant
	return label


func _data_row(parent: Control, index: int) -> HBoxContainer:
	var panel := PanelContainer.new()
	panel.theme_type_variation = "DataRow" if index % 2 == 0 else "DataRowAlt"
	panel.custom_minimum_size.y = 28
	parent.add_child(panel)
	var row := HBoxContainer.new()
	panel.add_child(row)
	return row


func _clear_rows(parent: Node) -> void:
	for child in parent.get_children():
		parent.remove_child(child)
		child.queue_free()
