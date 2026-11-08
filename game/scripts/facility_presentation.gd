extends Node
## Presentation adapter for Facility's generated UI; M9 owns metrics and editor logic.
var panel: Control
var toggle: Button
var last_selected := ""

func _ready() -> void:
	call_deferred("_arrange")

func _arrange() -> void:
	var view := get_parent()
	var surface: SubViewportContainer = view.surface
	var body: HBoxContainer = surface.get_parent()
	var shell: VBoxContainer = body.get_parent()
	var toolbar: HBoxContainer = shell.get_child(1)
	panel = body.get_child(1)
	# Coordinator direction: M9's controls need 300 px. Collapse preserves field area.
	panel.custom_minimum_size.x = 300
	var scroll: ScrollContainer = view.right_rows.get_parent()
	scroll.custom_minimum_size.x = 274
	body.add_theme_constant_override("separation", 8)
	var build_panel: PanelContainer = shell.get_child(3)
	var build_content: VBoxContainer = build_panel.get_child(0)
	var title: Label = build_content.get_child(0)
	title.hide()
	# The full-width metrics strip and its wrapping remain entirely owned by M9.
	view.status.clip_text = true
	view.status.custom_minimum_size.x = 0
	var help: Label = shell.get_child(shell.get_child_count() - 1)
	surface.tooltip_text = help.text
	help.hide()
	toggle = Button.new()
	toggle.name = "ToggleFacilityPanel"
	toggle.text = tr("facility_presentation.arrange.toggle_text")
	toggle.toggle_mode = true
	panel.hide()
	toggle.pressed.connect(func():
		panel.visible = toggle.button_pressed
		toggle.text = tr("facility_presentation.arrange.toggle_text_2") if panel.visible else tr("facility_presentation.arrange.toggle_text"))
	toolbar.add_child(toggle)
	view.viewport.msaa_3d = Viewport.MSAA_4X

func _process(_delta: float) -> void:
	if not is_instance_valid(toggle):
		return
	var selected: String = get_parent().selected
	if selected != last_selected and not selected.is_empty():
		panel.show()
		toggle.set_pressed_no_signal(true)
		toggle.text = tr("facility_presentation.arrange.toggle_text_2")
	last_selected = selected
