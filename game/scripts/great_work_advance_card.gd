extends CanvasLayer
## PH1d: the card in the middle of the screen when the phase advances
## (docs/design/ph1d-screens.md 6). The sandbox keeps it over screen changes.

const View = preload("res://scripts/research_notebook.gd")
const Words = preload("res://scripts/great_works_text.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")


## `data` is the session's great works of today; `phase` the one just opened.
func build(data: Dictionary, phase: int) -> void:
	name = "GreatWorkPhaseCard"
	# Above the tutorial's overlay.
	layer = 45
	var dim := ColorRect.new()
	dim.color = Color(0.0, 0.0, 0.0, 0.5)
	add_child(dim)
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var centre := CenterContainer.new()
	centre.theme = InstrumentTheme
	add_child(centre)
	centre.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var panel := PanelContainer.new()
	panel.custom_minimum_size.x = 420
	centre.add_child(panel)
	var box := View.column(panel)
	box.add_theme_constant_override("separation", 8)
	var title := View.label(Words.phase_title(phase), "", true)
	title.name = "GreatWorkPhaseCardTitle"
	title.add_theme_font_size_override("font_size", 18)
	box.add_child(title)
	box.add_child(View.label(tr("great_work.advance.body"), "", true))
	var names: Dictionary = data.get("region_name_keys", {})
	var region_name := func(number: int) -> String: return tr(str(names.get(str(number), "")))
	for row: String in Words.opening_rows(data.get("phases", []), phase - 1, region_name):
		box.add_child(View.label(row, "", true))
	var actions := View.row(box)
	actions.alignment = BoxContainer.ALIGNMENT_END
	var see := View.button(actions, tr("great_work.advance.see"), func():
		queue_free()
		get_tree().change_scene_to_file("res://scenes/great_works.tscn"))
	see.name = "GreatWorkPhaseSee"
	see.theme_type_variation = "AccentButton"
	View.button(actions, tr("great_work.advance.close"), queue_free).name = "GreatWorkPhaseClose"
