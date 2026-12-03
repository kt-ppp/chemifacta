extends PanelContainer
## POLY1b-2 (docs/design/poly1b2-screens.md): the 「高分子の実験」 screen.
## The header holds the switch between the polymer benches (「ゴム」「樹脂」「再生セルロース」) over the chosen bench's view.

const View = preload("res://scripts/research_notebook.gd")
const RubberView = preload("res://scripts/rubber_view.gd")
const ResinView = preload("res://scripts/resin_view.gd")
const RayonView = preload("res://scripts/rayon_view.gd")

const TABS := ["rubber", "resin", "cellulose"]

var active_tab := "rubber"
var tab_buttons := {}
## Tab -> the bench's view.
var views := {}


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "PolymerPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


func _ready() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 8)
	var header := View.row(shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("polymer_panel.title"), "PanelTitle"))
	var rubber_tab := View.button(header, tr("polymer_panel.tab.rubber"), select_tab.bind("rubber"))
	rubber_tab.name = "TabPolymerRubber"
	rubber_tab.toggle_mode = true
	tab_buttons["rubber"] = rubber_tab
	var resin_tab := View.button(header, tr("polymer_panel.tab.resin"), select_tab.bind("resin"))
	resin_tab.name = "TabPolymerResin"
	resin_tab.toggle_mode = true
	tab_buttons["resin"] = resin_tab
	var cellulose_tab := View.button(header, tr("polymer_panel.tab.cellulose"), select_tab.bind("cellulose"))
	cellulose_tab.name = "TabPolymerCellulose"
	cellulose_tab.toggle_mode = true
	tab_buttons["cellulose"] = cellulose_tab
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "ClosePolymerPanel"
	var rubber := RubberView.new()
	rubber.name = "RubberView"
	rubber.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(rubber)
	views["rubber"] = rubber
	var resin := ResinView.new()
	resin.name = "ResinView"
	resin.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(resin)
	views["resin"] = resin
	var cellulose := RayonView.new()
	cellulose.name = "RayonView"
	cellulose.size_flags_vertical = Control.SIZE_EXPAND_FILL
	shell.add_child(cellulose)
	views["cellulose"] = cellulose
	_sync_tabs()


func select_tab(which: String) -> void:
	if which not in TABS: return
	active_tab = which
	_sync_tabs()


func _sync_tabs() -> void:
	for tab: String in tab_buttons:
		tab_buttons[tab].set_pressed_no_signal(tab == active_tab)
		views[tab].visible = tab == active_tab
