extends PanelContainer
## ADV1S: 「化学の実験」 — the chemistry benches that have no screen of their
## own field (写真・ケイ素・ニッケル・銅の酸化物・放射能・膠と保存食), one tab each. A tab is any Control with a
## `refresh()`; a new bench adds a line to TABS and a case to `_make_view`.

const View = preload("res://scripts/research_notebook.gd")
const AdvBenchView = preload("res://scripts/adv_bench_view.gd")
const NuclearView = preload("res://scripts/nuclear_view.gd")

## Tab -> [tab name key, button node name].
const TABS := {
	"photo": ["adv_panel.tab.photo", "TabPhoto"],
	"silicon": ["adv_panel.tab.silicon", "TabSilicon"],
	"nickel": ["adv_panel.tab.nickel", "TabNickel"],
	"cuprous": ["adv_panel.tab.cuprous", "TabCuprous"],
	"radiation": ["nuc_panel.title", "TabRadiation"],
	"provisions": ["adv_panel.tab.provisions", "TabProvisions"],
}

var active_tab := ""
var tab_buttons := {}
var views := {}
var _shell: VBoxContainer


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "ChemPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


func _ready() -> void:
	_shell = View.column(self)
	_shell.add_theme_constant_override("separation", 8)
	var header := View.row(_shell)
	header.add_theme_constant_override("separation", 10)
	header.add_child(View.label(tr("chem_panel.title"), "PanelTitle"))
	for which: String in TABS:
		var button := View.button(header, tr(TABS[which][0]), select_tab.bind(which))
		button.name = TABS[which][1]
		button.toggle_mode = true
		tab_buttons[which] = button
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseChemPanel"
	SandboxWorkspace.changed.connect(_world_changed)
	select_tab("photo")


func _world_changed() -> void:
	if is_inside_tree(): refresh()


func _make_view(which: String) -> Control:
	if which == "radiation": return NuclearView.new()
	var view := AdvBenchView.new()
	view.tab = which
	return view


func select_tab(which: String) -> void:
	if not TABS.has(which): return
	var shown := which == active_tab
	active_tab = which
	for key: String in tab_buttons:
		tab_buttons[key].set_pressed_no_signal(key == which)
	if not views.has(which):
		var view := _make_view(which)
		view.name = str(TABS[which][1]) + "View"
		view.size_flags_vertical = Control.SIZE_EXPAND_FILL
		views[which] = view
		_shell.add_child(view)
	elif not shown:
		views[which].refresh()
	for key: String in views:
		views[key].visible = key == which


func refresh() -> void:
	if views.has(active_tab): views[active_tab].refresh()
