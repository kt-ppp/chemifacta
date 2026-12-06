extends PanelContainer
## FERM2-4 (docs/design/ferm2-screens-texts.md): the 「医薬の実験」 screen (and,
## through ferm2_food_panel.gd, the 「食品の実験」 one). The header and the
## close button here; the three columns are ferm2_view.gd's.

const View = preload("res://scripts/research_notebook.gd")
const Ferm2View = preload("res://scripts/ferm2_view.gd")
const Work = preload("res://scripts/research_panel_work.gd")

var mode := "pharma"
var inner: Control


static func open(parent: Node, _context: String = "lab") -> Control:
	return _mount(parent, new(), "pharma")


static func _mount(parent: Node, panel: Control, which: String) -> Control:
	panel.mode = which
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "PharmaPanel" if which == "pharma" else "FoodPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


func _ready() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("ferm2_panel.title." + mode), "PanelTitle"))
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "ClosePharmaPanel" if mode == "pharma" else "CloseFoodPanel"
	inner = Ferm2View.new()
	inner.mode = mode
	inner.name = "PharmaView" if mode == "pharma" else "FoodView"
	inner.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(inner)


## The screens' own controls, for the tests.
func view() -> Control:
	return inner
