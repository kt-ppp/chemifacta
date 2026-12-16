extends PanelContainer
## CER1c 「窯業の実験」 (docs/design/cer1c-screens.md): the samples and the
## batch or mortar (left), the operations of the glass and of the lime and
## binders and porcelain benches (centre, switched by 「ガラス」「石灰と結合材」
## 「磁器」 at the top; GEO1d-3b: the porcelain bench's texts are 「（仮）」),
## the research notebook (right). The native CeramicsSession owns both
## benches and their chemistry; every operation goes into one draft and is
## requested as research work (RT1: the panel stays as it was until the
## result arrives; the estimate is worked out off the main thread, UI3).
## Receiving a survey sample or a warehouse lot is immediate. This panel only
## words the codes, readings and observations it gets back: never a lot's
## composition.
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Remote = preload("res://scripts/remote_samples.gd")
const KEY := "ceramics"
## The region whose warehouse the central laboratory draws from.
const HOME_REGION := 1
const GLASS := "glass"
const LIME := "lime"
const PORCELAIN := "porcelain"
## Refusal codes of each bench -> catalog keys (cer1c-screens.md 断るとき).
const GLASS_REFUSALS := {
	"not_melted": "ceramics_panel.glass.refusal.not_melted",
	"not_judged": "ceramics_panel.glass.refusal.not_judged",
	"viscosity_outside": "ceramics_panel.glass.refusal.viscosity_outside",
	"furnace_range": "ceramics_panel.glass.refusal.furnace_range",
	"above_furnace": "ceramics_panel.glass.refusal.above_furnace",
	"already_worked": "ceramics_panel.glass.refusal.already_worked",
	"already_cooled": "ceramics_panel.glass.refusal.already_cooled",
	"anneal_range": "ceramics_panel.glass.refusal.anneal_range",
	"unsupported": "ceramics_panel.glass.refusal.unsupported",
	"water": "ceramics_panel.glass.refusal.unsupported",
	"not_a_melt": "ceramics_panel.glass.refusal.not_a_melt",
	"occupied": "ceramics_panel.glass.refusal.occupied",
}
const LIME_REFUSALS := {
	"furnace_range": "ceramics_panel.lime.refusal.furnace_range",
	"siliceous_too_hot": "ceramics_panel.lime.refusal.siliceous_too_hot",
	"not_dry": "ceramics_panel.lime.refusal.not_dry",
	"not_quicklime": "ceramics_panel.lime.refusal.not_quicklime",
	"not_water": "ceramics_panel.lime.refusal.not_water",
	"slake_first": "ceramics_panel.lime.refusal.slake_first",
	"not_ingredient": "ceramics_panel.lime.refusal.not_ingredient",
	"no_binder": "ceramics_panel.lime.refusal.no_binder",
	"not_mortar": "ceramics_panel.lime.refusal.not_mortar",
	"mould_size": "ceramics_panel.lime.refusal.not_enough_mortar",
	"not_enough_mortar": "ceramics_panel.lime.refusal.not_enough_mortar",
	"curing_range": "ceramics_panel.lime.refusal.curing_range",
	"broken": "ceramics_panel.lime.refusal.broken",
	"in_mould": "ceramics_panel.lime.refusal.in_mould",
	"not_specimen": "ceramics_panel.lime.refusal.not_specimen",
	"nothing_to_observe": "ceramics_panel.lime.refusal.nothing_to_observe",
	"unsupported": "ceramics_panel.lime.refusal.unsupported",
	"water": "ceramics_panel.lime.refusal.unsupported",
	"occupied": "ceramics_panel.lime.refusal.occupied",
}
const PORCELAIN_REFUSALS := {
	"no_body": "ceramics_panel.porcelain.refusal.no_body",
	"no_piece": "ceramics_panel.porcelain.refusal.no_piece",
	"no_glaze": "ceramics_panel.porcelain.refusal.no_glaze",
	"kiln_range": "ceramics_panel.porcelain.refusal.kiln_range",
	"bloats": "ceramics_panel.porcelain.refusal.bloats",
	"too_much_glaze": "ceramics_panel.porcelain.refusal.too_much_glaze",
	"not_glazable": "ceramics_panel.porcelain.refusal.not_glazable",
	"unsupported": "ceramics_panel.porcelain.refusal.unsupported",
	"occupied": "ceramics_panel.porcelain.refusal.occupied",
}
## Codes both benches word alike (the survey's as the metallurgy panel).
const COMMON_REFUSALS := {
	"short": "ceramics_panel.refusal.short",
	"not_reported": "metallurgy_panel.refusal.not_reported",
	"already_received": "metallurgy_panel.refusal.already_received",
	"input": "metallurgy_panel.refusal.input",
}
## The standard stocks of both benches by container.
const STOCKS := {
	"cer-sand": "ceramics_panel.name.sand", "cer-soda-ash": "ceramics_panel.name.soda_ash",
	"cer-limestone": "ceramics_panel.name.limestone", "cer-cullet": "ceramics_panel.name.cullet",
	"lime-limestone": "ceramics_panel.name.limestone", "lime-clayey-limestone": "ceramics_panel.name.clayey_limestone",
	"lime-quicklime": "ceramics_panel.name.quicklime", "lime-hydrate": "ceramics_panel.name.slaked_lime",
	"lime-sand": "ceramics_panel.name.lime_sand", "lime-water": "ceramics_panel.name.water",
	"por-kaolin": "ceramics_panel.name.kaolin", "por-flint": "ceramics_panel.name.flint",
	"por-potash-feldspar": "ceramics_panel.name.potash_feldspar", "por-soda-feldspar": "ceramics_panel.name.soda_feldspar",
	"por-mica": "ceramics_panel.name.mica", "por-whiting": "ceramics_panel.name.whiting",
}
## Warehouse and received lots by their ledger material.
const MATERIALS := {
	"material.river_sand": "ceramics_panel.name.sand", "material.soda_ash": "ceramics_panel.name.soda_ash",
	"material.soda_lime_glass": "ceramics_panel.name.cullet", "material.argillaceous_limestone": "ceramics_panel.name.clayey_limestone",
	"material.quicklime": "ceramics_panel.name.quicklime", "material.slaked_lime": "ceramics_panel.name.slaked_lime",
	"material.pegmatite_ore": "ceramics_panel.name.pegmatite",
}
## The glass batch's rows: role, input, the stock, warehouse materials, and
## whether a land sample of a survey may go in.
const GLASS_ROWS := [
	{"role": "sand", "label": "ceramics_panel.glass.sand", "stocks": ["cer-sand"], "materials": ["material.river_sand"], "land": true, "grams": 77.0},
	{"role": "soda_ash", "label": "ceramics_panel.glass.soda_ash", "stocks": ["cer-soda-ash"], "materials": ["material.soda_ash"], "land": false, "grams": 22.2},
	{"role": "limestone", "label": "ceramics_panel.glass.limestone", "stocks": ["cer-limestone"], "materials": ["material.limestone_ore"], "land": true, "grams": 24.4},
	{"role": "cullet", "label": "ceramics_panel.glass.cullet", "stocks": ["cer-cullet"], "materials": ["material.soda_lime_glass"], "land": false, "grams": 10.0},
]
## The lime bench's sample (「原料の選択」) and the mortar's rows.
const LIME_SOURCE := {"role": "sample", "stocks": ["lime-limestone", "lime-clayey-limestone", "lime-quicklime", "lime-hydrate", "lime-sand", "lime-water"],
	"materials": ["material.limestone_ore", "material.argillaceous_limestone", "material.quicklime", "material.slaked_lime", "material.river_sand"], "land": true}
const MORTAR_ROWS := [
	{"role": "binder", "label": "ceramics_panel.lime.binder", "stocks": ["lime-hydrate"], "tags": ["slaked"], "materials": ["material.slaked_lime"], "land": false, "grams": 30.0},
	{"role": "sand", "label": "ceramics_panel.lime.sand", "stocks": ["lime-sand"], "materials": ["material.river_sand"], "land": true, "grams": 170.0},
	{"role": "water", "label": "ceramics_panel.lime.water", "stocks": ["lime-water"], "materials": [], "land": false, "grams": 30.0},
]
## GEO1d-3b: the porcelain bench's rows (the body's and the glaze's), by role: the label of
## the row, its stock, the warehouse materials and whether a land sample may go in, and the
## grams the row starts with (a hard-paste body of kaolin, flint and potash feldspar 2:1:1;
## a feldspar and whiting glaze: a starting recipe, not a result of the model).
const BODY_ROWS := [
	{"role": "kaolin", "label": "ceramics_panel.porcelain.kaolin", "stocks": ["por-kaolin"], "materials": [], "land": true, "grams": 500.0},
	{"role": "flint", "label": "ceramics_panel.porcelain.flint", "stocks": ["por-flint"], "materials": ["material.river_sand"], "land": true, "grams": 250.0},
	{"role": "potash_feldspar", "label": "ceramics_panel.porcelain.potash_feldspar", "stocks": ["por-potash-feldspar"], "materials": ["material.pegmatite_ore"], "land": true, "grams": 250.0},
	{"role": "soda_feldspar", "label": "ceramics_panel.porcelain.soda_feldspar", "stocks": ["por-soda-feldspar"], "materials": [], "land": false, "grams": 0.0},
	{"role": "mica", "label": "ceramics_panel.porcelain.mica", "stocks": ["por-mica"], "materials": [], "land": false, "grams": 0.0},
	{"role": "whiting", "label": "ceramics_panel.porcelain.whiting", "stocks": ["por-whiting"], "materials": [], "land": false, "grams": 0.0},
]
const GLAZE_ROWS := [
	{"role": "potash_feldspar", "label": "ceramics_panel.porcelain.potash_feldspar", "stocks": ["por-potash-feldspar"], "materials": [], "land": false, "grams": 40.0},
	{"role": "flint", "label": "ceramics_panel.porcelain.flint", "stocks": ["por-flint"], "materials": [], "land": false, "grams": 15.0},
	{"role": "whiting", "label": "ceramics_panel.porcelain.whiting", "stocks": ["por-whiting"], "materials": [], "land": false, "grams": 8.0},
	{"role": "soda_feldspar", "label": "ceramics_panel.porcelain.soda_feldspar", "stocks": ["por-soda-feldspar"], "materials": [], "land": false, "grams": 0.0},
	{"role": "kaolin", "label": "ceramics_panel.porcelain.kaolin", "stocks": ["por-kaolin"], "materials": [], "land": false, "grams": 0.0},
]
## Lots by their container's role.
const TAG_NAMES := {
	"melt": "metallurgy_panel.name.crucible", "piece": "ceramics_panel.tab.glass", "field": "metallurgy_panel.name.field_sample",
	"burnt": "ceramics_panel.name.burnt", "slaked": "ceramics_panel.name.slaked", "charge": "metallurgy_panel.name.weighed",
}
## Steps of the draft: [action key (the work's name), button text key].
const STEPS := {
	"batch": ["batch", "ceramics_panel.glass.weigh_batch"],
	"melt": ["melt", "ceramics_panel.glass.melt"],
	"form": ["form", "ceramics_panel.form"],
	"anneal": ["anneal", "ceramics_panel.glass.anneal"],
	"cool_in_air": ["cool_in_air", "ceramics_panel.glass.cool_in_air"],
	"observe_glass": ["observe", "ceramics_panel.observe"],
	"weigh_glass": ["weigh", "metallurgy_panel.assay.weigh"],
	"sample": ["sample", "metallurgy_panel.weigh"],
	"calcine": ["calcine", "ceramics_panel.lime.calcine"],
	"slake": ["slake", "ceramics_panel.lime.slake"],
	"mortar": ["mortar", "ceramics_panel.lime.mortar"],
	"mould": ["mould", "ceramics_panel.form"],
	"cure": ["cure", "ceramics_panel.lime.cure"],
	"test": ["test", "ceramics_panel.lime.test"],
	"observe_lime": ["observe", "ceramics_panel.observe"],
	"weigh_lime": ["weigh", "metallurgy_panel.assay.weigh"],
	"body": ["body", "ceramics_panel.porcelain.weigh_body"],
	"glaze_mix": ["glaze_mix", "ceramics_panel.porcelain.weigh_glaze"],
	"fire_body": ["fire_body", "ceramics_panel.porcelain.fire_body"],
	"fire_glaze": ["fire_glaze", "ceramics_panel.porcelain.fire_glaze"],
	"observe_porcelain": ["observe", "ceramics_panel.observe"],
	"weigh_porcelain": ["weigh", "metallurgy_panel.assay.weigh"],
	"absorption": ["absorption", "ceramics_panel.porcelain.absorption"],
}
## The work is named by its first of these, else by its first step.
const MAIN_STEPS := ["melt", "form", "anneal", "cool_in_air", "calcine", "slake", "mould", "cure", "test", "fire_body", "fire_glaze", "absorption"]
const SHAPES := [["ceramics_panel.lime.shape.briquette", "briquette"], ["ceramics_panel.lime.shape.prism", "prism"],
	["ceramics_panel.lime.shape.cylinder", "cylinder"], ["ceramics_panel.lime.shape.slab_one", "slab_one"], ["ceramics_panel.lime.shape.slab_two", "slab_two"]]
const PLACES := [["ceramics_panel.lime.place.air", "air"], ["ceramics_panel.lime.place.moist", "moist"],
	["ceramics_panel.lime.place.sealed", "sealed"], ["ceramics_panel.lime.place.water", "water"]]
const MODES := [["ceramics_panel.lime.mode.tension", "tension"], ["ceramics_panel.lime.mode.compression", "compression"]]
const GLASS_NOTES := ["ceramics_panel.glass.note.liquidus", "ceramics_panel.glass.note.stones", "ceramics_panel.glass.note.heat",
	"ceramics_panel.glass.note.crack", "ceramics_panel.glass.note.color"]
const LIME_NOTES := ["ceramics_panel.lime.note.decomposition", "ceramics_panel.lime.note.hydraulic", "ceramics_panel.lime.note.slaking",
	"ceramics_panel.lime.note.carbonation", "ceramics_panel.lime.note.strength"]
const PORCELAIN_NOTES := ["ceramics_panel.porcelain.note.liquid", "ceramics_panel.porcelain.note.absorption", "ceramics_panel.porcelain.note.glaze",
	"ceramics_panel.porcelain.note.amount", "ceramics_panel.porcelain.note.heat"]
## The controls the lock leaves (closing and switching the view).
const KEEP := ["CloseCeramicsPanel", "CeramicsTabGlass", "CeramicsTabLime", "CeramicsTabPorcelain"]

var session: RefCounted
var side := GLASS
var status: Label
var tab_glass: Button
var tab_lime: Button
var tab_porcelain: Button
# 左：試料と配合
var glass_left: VBoxContainer
var lime_left: VBoxContainer
var porcelain_left: VBoxContainer
var body_rows: Array = []
var glaze_rows: Array = []
var body_line: Label
var glaze_line: Label
## Rows of a batch or a mortar: {"spec", "grams": SpinBox, "sources": OptionButton, "items": Array}.
var batch_rows: Array = []
var mortar_rows: Array = []
var lime_source: Dictionary = {}
var lime_grams: SpinBox
var batch_line: Label
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
# 中：操作
var glass_center: VBoxContainer
var lime_center: VBoxContainer
var porcelain_center: VBoxContainer
var fire_temperature: SpinBox
var fire_hold: SpinBox
var glaze_temperature: SpinBox
var glaze_hold: SpinBox
var melt_temperature: SpinBox
var melt_hold: SpinBox
var form_temperature: SpinBox
var anneal_temperature: SpinBox
var anneal_hold: SpinBox
var calcine_temperature: SpinBox
var calcine_hold: SpinBox
var calcine_lid: OptionButton
var slake_water: SpinBox
var slake_wait: SpinBox
var mould_shape: OptionButton
var mould_count: SpinBox
var mould_demould: SpinBox
var cure_place: OptionButton
var cure_days: SpinBox
var test_mode: OptionButton
var receive_button: Button
var ship_button: Button
var pending_line: Label
var glass_results: VBoxContainer
var lime_results: VBoxContainer
var porcelain_results: VBoxContainer
# 右：研究ノート
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var records: VBoxContainer
var study_line: Label
var study_limits: Label
var study_column: RefCounted
var _working := false
var _preparing: Label
var _operations_scroll: ScrollContainer
var _left_scroll: ScrollContainer
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
var _listed := ""

## Placed under the screen heading over a dimmed screen (overlay_panel.gd).
static func open(parent: Node, context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "CeramicsPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


## The sentence of a refused ceramics or research command.
static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	var kind := str(error.get("kind", ""))
	var remote := Remote.refusal_text(response)
	if not remote.is_empty(): return remote
	var own: Dictionary = {GLASS: GLASS_REFUSALS, LIME: LIME_REFUSALS, PORCELAIN: PORCELAIN_REFUSALS}.get(kind, {})
	if kind in [GLASS, LIME, PORCELAIN]:
		if own.has(code): return str(TranslationServer.translate(own[code]))
		if COMMON_REFUSALS.has(code): return str(TranslationServer.translate(COMMON_REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


## The name of a lot by its container (standard stocks, roles) or material.
static func lot_name(id: String, tag: String, material: Variant) -> String:
	if STOCKS.has(id): return str(TranslationServer.translate(STOCKS[id]))
	if id.begins_with("por-") and tag in ["body", "glaze", "piece"]: return View.ceramics_vessel(id)
	if tag == "specimen": return View.ceramics_vessel(id)
	if TAG_NAMES.has(tag): return str(TranslationServer.translate(TAG_NAMES[tag]))
	var key := str(MATERIALS.get(str(material), ""))
	if not key.is_empty(): return str(TranslationServer.translate(key))
	return Metallurgy.lot_name("", material)


func _ready() -> void:
	session = NotebookWorkspace.ensure_ceramics()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("ceramics_panel.title"), "PanelTitle"))
	# 「ガラス」「石灰と結合材」: which bench the columns show.
	var group := ButtonGroup.new()
	tab_glass = _tab(header, tr("ceramics_panel.tab.glass"), GLASS, group, "CeramicsTabGlass")
	tab_lime = _tab(header, tr("ceramics_panel.tab.lime"), LIME, group, "CeramicsTabLime")
	tab_porcelain = _tab(header, tr("ceramics_panel.tab.porcelain"), PORCELAIN, group, "CeramicsTabPorcelain")
	tab_glass.button_pressed = true
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseCeramicsPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	_build_samples(_column(body, 350, "CeramicsSamplesScroll"))
	_build_operations(_column(body, 440, "CeramicsOperationsScroll"))
	_build_notebook(_column(body, 320, "CeramicsNotebookScroll"))
	status = View.label("", "NoteLabel", true)
	status.name = "CeramicsStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	show_side(GLASS)


func _tab(parent: Node, text: String, key: String, group: ButtonGroup, node_name: String) -> Button:
	var button := Button.new()
	button.toggle_mode = true
	button.button_group = group
	button.name = node_name
	button.pressed.connect(func(): show_side(key))
	parent.add_child(button)
	button.text = text
	return button


## Show the glass, the lime and binders or the porcelain bench (the draft stays).
func show_side(key: String) -> void:
	side = key
	tab_glass.set_pressed_no_signal(key == GLASS)
	tab_lime.set_pressed_no_signal(key == LIME)
	tab_porcelain.set_pressed_no_signal(key == PORCELAIN)
	for node: Control in [glass_left, glass_center, glass_results]: node.visible = key == GLASS
	for node: Control in [lime_left, lime_center, lime_results]: node.visible = key == LIME
	for node: Control in [porcelain_left, porcelain_center, porcelain_results]: node.visible = key == PORCELAIN
	_render_prediction()
	if status != null and status.text != _pending_text: status.text = ""
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _column(parent: Node, width: int, node_name: String) -> VBoxContainer:
	var scroll := View.scrollbox(parent)
	scroll.name = node_name
	scroll.custom_minimum_size.x = width
	if node_name == "CeramicsNotebookScroll": scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if node_name == "CeramicsOperationsScroll": _operations_scroll = scroll
	if node_name == "CeramicsSamplesScroll": _left_scroll = scroll
	var content := View.column(scroll)
	content.add_theme_constant_override("separation", 6)
	return content


## A number input under its label; the label shows the value through `key`
## (「温度 %d ℃」「川砂 %s g」...).
func _number(parent: Node, key: String, minimum: float, maximum: float, increment: float, initial: float, node_name: String) -> SpinBox:
	var text := View.label("", "NoteLabel", true)
	parent.add_child(text)
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = increment
	control.value = initial
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	var render := func(value: float):
		text.text = _filled(key, value)
	control.value_changed.connect(render)
	text.text = _filled(key, initial)
	return control


func _filled(key: String, value: float) -> String:
	var template := tr(key)
	return template % (int(round(value)) if template.contains("%d") else Metallurgy._number_text(value))


func _choice(parent: Node, entries: Array, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for entry: Array in entries: View.add_option(control, tr(entry[0]), entry[1])
	parent.add_child(control)
	return control


## A row of a batch or a mortar: its grams and where they come from.
func _row(parent: Node, spec: Dictionary, prefix: String) -> Dictionary:
	var grams := _number(parent, str(spec.label), 0, 2000, 0.1, float(spec.grams), prefix + "Grams_" + str(spec.role))
	var sources := OptionButton.new()
	sources.name = prefix + "Source_" + str(spec.role)
	sources.fit_to_longest_item = false
	sources.clip_text = true
	sources.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sources.custom_minimum_size = Vector2(100, 28)
	sources.item_selected.connect(func(_index: int): _source_chosen())
	parent.add_child(sources)
	return {"spec": spec, "grams": grams, "sources": sources, "items": []}


func _build_samples(left: VBoxContainer) -> void:
	left.add_child(View.label(tr("ceramics_panel.column.samples"), "SectionTitle"))
	# ガラス：配合
	glass_left = View.column(left)
	glass_left.add_theme_constant_override("separation", 6)
	glass_left.add_child(View.label(tr("ceramics_panel.glass.batch"), "NoteLabel"))
	for spec: Dictionary in GLASS_ROWS: batch_rows.append(_row(glass_left, spec, "Batch"))
	View.button(glass_left, tr("ceramics_panel.glass.weigh_batch"), func(): weigh_batch()).name = "WeighBatch"
	batch_line = View.label("", "MutedLabel", true)
	batch_line.name = "BatchGuide"
	glass_left.add_child(batch_line)
	# 石灰と結合材：原料の選択
	lime_left = View.column(left)
	lime_left.add_theme_constant_override("separation", 6)
	lime_left.add_child(View.label(tr("metallurgy_panel.samples"), "NoteLabel"))
	var sources := OptionButton.new()
	sources.name = "LimeSources"
	sources.fit_to_longest_item = false
	sources.clip_text = true
	sources.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sources.custom_minimum_size = Vector2(100, 28)
	sources.item_selected.connect(func(_index: int): _source_chosen())
	lime_left.add_child(sources)
	lime_source = {"spec": LIME_SOURCE, "sources": sources, "items": []}
	lime_grams = _number(lime_left, "metallurgy_panel.weigh_amount", 0.01, 2000, 0.01, 50, "LimeSampleGrams")
	lime_source["grams"] = lime_grams
	View.button(lime_left, tr("metallurgy_panel.weigh"), func(): sample()).name = "LimeSample"
	# 磁器：素地と釉の配合
	porcelain_left = View.column(left)
	porcelain_left.add_theme_constant_override("separation", 6)
	porcelain_left.add_child(View.label(tr("ceramics_panel.porcelain.body"), "NoteLabel"))
	for spec: Dictionary in BODY_ROWS: body_rows.append(_row(porcelain_left, spec, "Body"))
	View.button(porcelain_left, tr("ceramics_panel.porcelain.weigh_body"), func(): weigh_body()).name = "WeighBody"
	body_line = View.label("", "MutedLabel", true)
	body_line.name = "BodyGuide"
	porcelain_left.add_child(body_line)
	porcelain_left.add_child(HSeparator.new())
	porcelain_left.add_child(View.label(tr("ceramics_panel.porcelain.glaze"), "NoteLabel"))
	for spec: Dictionary in GLAZE_ROWS: glaze_rows.append(_row(porcelain_left, spec, "Glaze"))
	View.button(porcelain_left, tr("ceramics_panel.porcelain.weigh_glaze"), func(): weigh_glaze()).name = "WeighGlaze"
	glaze_line = View.label("", "MutedLabel", true)
	glaze_line.name = "GlazeGuide"
	porcelain_left.add_child(glaze_line)
	# The draft: every operation, requested as one work.
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = VBoxContainer.new()
	draft_rows.name = "CeramicsDraft"
	draft_rows.add_theme_constant_override("separation", 2)
	left.add_child(draft_rows)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "DraftEstimate"
	left.add_child(draft_estimate)
	var actions := View.row(left)
	actions.name = "DraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "DraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "DraftClear"


func _build_operations(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.column.operations"), "SectionTitle"))
	# ガラス
	glass_center = View.column(center)
	glass_center.add_theme_constant_override("separation", 6)
	melt_temperature = _number(glass_center, "metallurgy_panel.crucible.temperature", 25, 1600, 5, 1450, "MeltTemperature")
	melt_hold = _number(glass_center, "metallurgy_panel.crucible.hold", 0, 4320, 10, 60, "MeltHold")
	View.button(glass_center, tr("ceramics_panel.glass.melt"), func(): add_step({"kind": "melt", "temperature_c": melt_temperature.value, "hold_minutes": melt_hold.value})).name = "Melt"
	glass_center.add_child(HSeparator.new())
	form_temperature = _number(glass_center, "ceramics_panel.glass.form_temperature", 25, 1600, 5, 1000, "FormTemperature")
	View.button(glass_center, tr("ceramics_panel.form"), func(): add_step({"kind": "form", "temperature_c": form_temperature.value})).name = "FormGlass"
	glass_center.add_child(HSeparator.new())
	anneal_temperature = _number(glass_center, "ceramics_panel.glass.anneal_temperature", 25, 1000, 5, 550, "AnnealTemperature")
	anneal_hold = _number(glass_center, "metallurgy_panel.crucible.hold", 0, 1440, 5, 60, "AnnealHold")
	var cooling := View.row(glass_center)
	View.button(cooling, tr("ceramics_panel.glass.anneal"), func(): add_step({"kind": "anneal", "hold_c": anneal_temperature.value, "hold_minutes": anneal_hold.value})).name = "Anneal"
	View.button(cooling, tr("ceramics_panel.glass.cool_in_air"), func(): add_step({"kind": "cool_in_air"})).name = "CoolInAir"
	glass_center.add_child(HSeparator.new())
	var looking := View.row(glass_center)
	View.button(looking, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe_glass"})).name = "ObserveGlass"
	View.button(looking, tr("metallurgy_panel.assay.weigh"), func(): add_step({"kind": "weigh_glass"})).name = "WeighGlass"
	# 石灰と結合材
	lime_center = View.column(center)
	lime_center.add_theme_constant_override("separation", 6)
	calcine_temperature = _number(lime_center, "metallurgy_panel.crucible.temperature", 25, 1600, 5, 1000, "CalcineTemperature")
	calcine_hold = _number(lime_center, "metallurgy_panel.crucible.hold", 0, 4320, 10, 120, "CalcineHold")
	calcine_lid = _choice(lime_center, [["ceramics_panel.lime.furnace_air", "air"], ["ceramics_panel.lime.covered", "covered"]], "CalcineLid")
	View.button(lime_center, tr("ceramics_panel.lime.calcine"), func(): add_step({"kind": "calcine", "temperature_c": calcine_temperature.value,
		"hold_minutes": calcine_hold.value, "covered": str(View.value(calcine_lid)) == "covered"})).name = "Calcine"
	lime_center.add_child(HSeparator.new())
	slake_water = _number(lime_center, "ceramics_panel.lime.water", 0.1, 2000, 0.1, 100, "SlakeWater")
	slake_wait = _number(lime_center, "ceramics_panel.lime.wait", 0, 4320, 10, 1440, "SlakeWait")
	View.button(lime_center, tr("ceramics_panel.lime.slake"), func(): add_step({"kind": "slake", "water_grams": slake_water.value, "wait_minutes": slake_wait.value})).name = "Slake"
	lime_center.add_child(HSeparator.new())
	for spec: Dictionary in MORTAR_ROWS: mortar_rows.append(_row(lime_center, spec, "Mortar"))
	View.button(lime_center, tr("ceramics_panel.lime.mortar"), func(): mix_mortar()).name = "MixMortar"
	lime_center.add_child(HSeparator.new())
	mould_shape = _choice(lime_center, SHAPES, "MouldShape")
	mould_count = _number(lime_center, "ceramics_panel.lime.count", 1, 12, 1, 2, "MouldCount")
	mould_demould = _number(lime_center, "ceramics_panel.lime.demould", 0, 240, 1, 24, "MouldDemould")
	View.button(lime_center, tr("ceramics_panel.form"), func(): add_step({"kind": "mould", "shape": str(View.value(mould_shape)),
		"count": int(mould_count.value), "demould_hours": mould_demould.value})).name = "Mould"
	lime_center.add_child(HSeparator.new())
	cure_place = _choice(lime_center, PLACES, "CurePlace")
	cure_days = _number(lime_center, "ceramics_panel.lime.days", 0, 365, 1, 28, "CureDays")
	View.button(lime_center, tr("ceramics_panel.lime.cure"), func(): add_step({"kind": "cure", "place": str(View.value(cure_place)), "days": cure_days.value})).name = "Cure"
	lime_center.add_child(HSeparator.new())
	test_mode = _choice(lime_center, MODES, "TestMode")
	View.button(lime_center, tr("ceramics_panel.lime.test"), func(): add_step({"kind": "test", "mode": str(View.value(test_mode))})).name = "TestStrength"
	lime_center.add_child(HSeparator.new())
	var lime_looking := View.row(lime_center)
	View.button(lime_looking, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe_lime"})).name = "ObserveLime"
	View.button(lime_looking, tr("metallurgy_panel.assay.weigh"), func(): add_step({"kind": "weigh_lime"})).name = "WeighLime"
	# 磁器
	porcelain_center = View.column(center)
	porcelain_center.add_theme_constant_override("separation", 6)
	fire_temperature = _number(porcelain_center, "metallurgy_panel.crucible.temperature", 25, 1520, 5, 1000, "FireTemperature")
	fire_hold = _number(porcelain_center, "metallurgy_panel.crucible.hold", 0, 4320, 10, 180, "FireHold")
	View.button(porcelain_center, tr("ceramics_panel.porcelain.fire_body"), func(): add_step({"kind": "fire_body", "temperature_c": fire_temperature.value, "hold_minutes": fire_hold.value})).name = "FireBody"
	porcelain_center.add_child(HSeparator.new())
	glaze_temperature = _number(porcelain_center, "metallurgy_panel.crucible.temperature", 25, 1520, 5, 1300, "GlazeTemperature")
	glaze_hold = _number(porcelain_center, "metallurgy_panel.crucible.hold", 0, 4320, 10, 120, "GlazeHold")
	View.button(porcelain_center, tr("ceramics_panel.porcelain.fire_glaze"), func(): add_step({"kind": "fire_glaze", "temperature_c": glaze_temperature.value, "hold_minutes": glaze_hold.value})).name = "FireGlaze"
	porcelain_center.add_child(HSeparator.new())
	var porcelain_looking := View.row(porcelain_center)
	View.button(porcelain_looking, tr("ceramics_panel.observe"), func(): add_step({"kind": "observe_porcelain"})).name = "ObservePorcelain"
	View.button(porcelain_looking, tr("metallurgy_panel.assay.weigh"), func(): add_step({"kind": "weigh_porcelain"})).name = "WeighPorcelain"
	View.button(porcelain_center, tr("ceramics_panel.porcelain.absorption"), func(): add_step({"kind": "absorption"})).name = "TestAbsorption"
	# 調査の試料を受け取る (the land samples chosen on the left).
	receive_button = View.button(center, tr("metallurgy_panel.receive"), receive)
	receive_button.name = "ReceiveSurveySample"
	ship_button = View.button(center, tr("adv_panel.remote.ship"), ship)
	ship_button.name = "ShipRemoteSample"
	ship_button.visible = false
	center.add_child(HSeparator.new())
	# 結果
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "CeramicsPending"
	center.add_child(pending_line)
	glass_results = VBoxContainer.new()
	glass_results.name = "GlassResults"
	glass_results.add_theme_constant_override("separation", 2)
	center.add_child(glass_results)
	lime_results = VBoxContainer.new()
	lime_results.name = "LimeResults"
	lime_results.add_theme_constant_override("separation", 2)
	center.add_child(lime_results)
	porcelain_results = VBoxContainer.new()
	porcelain_results.name = "PorcelainResults"
	porcelain_results.add_theme_constant_override("separation", 2)
	center.add_child(porcelain_results)


func _build_notebook(right: VBoxContainer) -> void:
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	study_column = StudyColumn.new(_study_spec())
	study_column.build(right)
	_alias_study_column()
	right.add_child(HSeparator.new())
	records = VBoxContainer.new()
	records.name = "CeramicsRecords"
	records.add_theme_constant_override("separation", 6)
	right.add_child(records)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "CeramicsClaim", "add": "CeramicsAddClaim", "predicted": "CeramicsPredicted", "tolerance": "CeramicsTolerance", "predict": "CeramicsPredict", "role": "CeramicsEvidenceRole", "link": "CeramicsEvidence", "stage": "CeramicsStage", "limits": "CeramicsLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(side, id),
		"result": _notebook_result,
		"own": func(record: Dictionary): return record_side(record) == side,
		"source": evidence_source,
		"number": {"spin": {"min": 0, "max": 5000, "step": 0.1, "suffix": "g", "value": 110},
			"tolerance": {"min": 0.1, "max": 500, "step": 0.1, "suffix": "g", "value": 1},
			"label": func(v: float): return tr("ceramics_panel.lime.predict") % ("%.2f" % v) if side == LIME else tr("ceramics_panel.glass.predict" if side == GLASS else "ceramics_panel.porcelain.predict") % ("%.1f" % v),
			"statement": func(v: float): return SavedText.ceramics_prediction_strength(v) if side == LIME else (SavedText.ceramics_prediction_glass_mass(v) if side == GLASS else SavedText.ceramics_prediction_porcelain_mass(v)),
			"unit": func(): return "Pascal" if side == LIME else "Kilogram",
			"scale": func(): return 1.0e6 if side == LIME else 0.001},
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


## The prediction's input for the bench shown: ℃ (whole) or MPa.
func _render_prediction() -> void:
	if predicted == null: return
	var glass := side != LIME
	# CER1c-2: the glass's mass, g (the balance reads it), or the strength, MPa
	# (GEO1d-3b: the fired piece's mass, g, a little under the body's).
	predicted.min_value = 0
	predicted.max_value = 5000 if glass else 10
	predicted.step = 0.1 if glass else 0.01
	predicted.suffix = "g" if glass else "MPa"
	predicted.set_value_no_signal((930 if side == PORCELAIN else 110) if glass else 0.2)
	tolerance.min_value = 0.1 if glass else 0.01
	tolerance.max_value = 500 if glass else 5
	tolerance.step = 0.1 if glass else 0.01
	tolerance.suffix = "g" if glass else "MPa"
	# NOTE2d: within 10 % of the default prediction.
	tolerance.value = 1 if glass else 0.02
	if study_column != null: study_column.render()


# --- the samples ---------------------------------------------------------

func _bench(key: String) -> Dictionary:
	var bench: Variant = session.get_state().get(key)
	return bench if bench is Dictionary else {}


## What may go in a row: the bench's lots of the row, the surveys' land
## samples and the warehouse's lots of the row's materials.
func _items_for(key: String, spec: Dictionary) -> Array:
	var items: Array = []
	for lot: Dictionary in _bench(key).get("lots", []):
		var id := str(lot.id)
		var tag := str(lot.tag)
		var take: bool = id in spec.get("stocks", []) or tag in spec.get("tags", [])
		take = take or (tag == "received" and str(lot.get("material")) in spec.materials) or (tag == "field" and bool(spec.land))
		if not take: continue
		var name := lot_name(id, tag, lot.get("material"))
		items.append({"kind": "bench", "id": id, "name": name, "text": bench_item(id, tag, name, float(lot.get("kg", 0.0)))})
	var world: Variant = RegionWorkspace.session
	if bool(spec.land) and SandboxWorkspace.active and world != null and world.has_method("metallurgy_samples"):
		var surveyed: Dictionary = world.metallurgy_samples()
		for sampled: Dictionary in surveyed.get("samples", []):
			items.append({"kind": "survey", "id": int(sampled.id), "name": tr("metallurgy_panel.name.field_sample"),
				"text": tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(HOME_REGION), int(sampled.day)]})
	if bool(spec.land):
		items.append_array(Remote.items(tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name))
	if not spec.materials.is_empty() and SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		var stored: Dictionary = SandboxWorkspace.session.warehouse_lots_in(world, HOME_REGION)
		for lot: Dictionary in stored.get("lots", []):
			if not str(lot.get("material")) in spec.materials: continue
			var name := Metallurgy.warehouse_lot_name(lot)
			items.append({"kind": "warehouse", "key": str(lot.key), "name": name, "kg": float(lot.kg),
				"text": tr("metallurgy_panel.sample_warehouse") % [name, Metallurgy._kg_text(float(lot.kg))]})
	return items


## 「%s（標準の試料、%s g）」「%s（受け取った試料、%s g）」「%s（%s g）」.
static func bench_item(id: String, tag: String, name: String, kg: float) -> String:
	var shown := Metallurgy._mass_g(kg)
	if STOCKS.has(id): return str(TranslationServer.translate("metallurgy_panel.item_standard")) % [name, shown]
	if tag in ["field", "received"]: return str(TranslationServer.translate("metallurgy_panel.item_received")) % [name, shown]
	return str(TranslationServer.translate("metallurgy_panel.item_lot")) % [name, shown]


func _all_rows() -> Array:
	return batch_rows + [lime_source] + mortar_rows + body_rows + glaze_rows


## The bench a row of the samples belongs to.
func _bench_of(row: Dictionary) -> String:
	if row in batch_rows: return GLASS
	if row in body_rows or row in glaze_rows: return PORCELAIN
	return LIME


func _render_sources() -> void:
	var listed := ""
	for row: Dictionary in _all_rows():
		var items := _items_for(_bench_of(row), row.spec)
		listed += JSON.stringify(items)
		var control: OptionButton = row.sources
		if JSON.stringify(items) == JSON.stringify(row.items): continue
		var chosen: Variant = View.value(control) if control.item_count > 0 else null
		row["items"] = items
		control.clear()
		for item: Dictionary in items:
			View.add_option(control, str(item.text), JSON.stringify([item.kind, item.get("id", item.get("key", ""))]))
		if chosen != null: View.choose(control, chosen)
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""
	_listed = listed
	_render_receive()


func _item(row: Dictionary) -> Dictionary:
	var control: OptionButton = row.sources
	if control.selected < 0 or control.selected >= row.items.size(): return {}
	return row.items[control.selected]


func _source_chosen() -> void:
	for row: Dictionary in _all_rows():
		var control: OptionButton = row.sources
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""
	if status != null and status.text != _pending_text: status.text = ""
	_render_receive()


## 「調査の試料を受け取る」 is shown when a land sample of a survey is chosen.
func _render_receive() -> void:
	if receive_button == null: return
	var any := false
	var shipping: Dictionary = {}
	for row: Dictionary in _rows_of(side):
		var item := _item(row)
		if str(item.get("kind", "")) == "survey" or Remote.is_remote(item): any = true
		if shipping.is_empty() and Remote.at_station(item): shipping = item
	receive_button.visible = any
	ship_button.visible = not shipping.is_empty()
	ship_button.text = Remote.ship_text(shipping)


## RES2b 「送る」: the first sample kept at a research station among the rows
## of the bench shown goes to the central laboratory.
func ship() -> Dictionary:
	for row: Dictionary in _rows_of(side):
		if Remote.at_station(_item(row)):
			var response := Remote.ship(_item(row))
			_after_immediate(response)
			return response
	return {"ok": false}


func _rows_of(key: String) -> Array:
	if key == PORCELAIN: return body_rows + glaze_rows
	return batch_rows if key == GLASS else [lime_source] + mortar_rows


## Receive the survey samples chosen in the rows of the bench shown
## (immediate: each is put on the bench as 「地面の試料」).
func receive() -> Dictionary:
	var response := {"ok": false}
	for row: Dictionary in _rows_of(side):
		var kind := str(_item(row).get("kind", ""))
		if kind != "survey" and kind != "remote": continue
		response = _receive_into(row, side)
		if not response.get("ok", false): return response
	return response


func _receive_into(row: Dictionary, key: String) -> Dictionary:
	var item := _item(row)
	var response: Dictionary
	match str(item.get("kind", "")):
		"survey":
			response = session.receive_survey_sample(RegionWorkspace.session, int(item.id), key)
		"remote":
			response = session.receive_remote_sample(SandboxWorkspace.session, int(item.region), int(item.survey_id), key)
		"warehouse":
			var grams: SpinBox = row.grams
			response = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, HOME_REGION, str(item.key), grams.value, key)
		_:
			return {"ok": true, "lot": str(item.get("id", ""))}
	_after_immediate(response)
	if response.get("ok", false):
		_render_sources()
		View.choose(row.sources, JSON.stringify(["bench", str(response.lot)]))
		_source_chosen()
	return response


## The bench lot of a row, a survey sample or warehouse grams received first.
func _source_lot(row: Dictionary, key: String) -> Dictionary:
	var item := _item(row)
	if item.is_empty(): return {"ok": false, "error": {"kind": key, "code": "short"}}
	if str(item.kind) == "bench": return {"ok": true, "lot": str(item.id), "name": str(item.name)}
	var received := _receive_into(row, key)
	if not received.get("ok", false): return received
	return {"ok": true, "lot": str(received.lot), "name": str(item.name)}


## 「配合を量る」: the rows with grams into a new batch (into the draft).
func weigh_batch() -> Dictionary:
	return _weigh_rows(batch_rows, GLASS, "batch")


## 「練る」: the rows with grams into a new mortar (into the draft).
func mix_mortar() -> Dictionary:
	return _weigh_rows(mortar_rows, LIME, "mortar")


func _weigh_rows(rows: Array, key: String, kind: String) -> Dictionary:
	var weighed: Array = []
	for row: Dictionary in rows:
		var grams: SpinBox = row.grams
		if grams.value <= 0.0: continue
		var source := _source_lot(row, key)
		if not source.get("ok", false):
			status.text = refusal_text(source)
			return source
		weighed.append({"from": str(source.lot), "grams": grams.value, "role": str(row.spec.role), "label": str(row.spec.label)})
	if weighed.is_empty():
		status.text = refusal_text({"error": {"kind": key, "code": "input"}})
		return {"ok": false}
	add_step({"kind": kind, "rows": weighed})
	return {"ok": true, "draft": true}


## 「素地を量る」「釉を量る」: the rows with grams into a new body or glaze (into the draft).
func weigh_body() -> Dictionary:
	return _weigh_rows(body_rows, PORCELAIN, "body")


func weigh_glaze() -> Dictionary:
	return _weigh_rows(glaze_rows, PORCELAIN, "glaze_mix")


## 「試料を量り取る」 from the lime bench's chosen lot (into the draft).
func sample() -> Dictionary:
	var source := _source_lot(lime_source, LIME)
	if not source.get("ok", false):
		status.text = refusal_text(source)
		return source
	add_step({"kind": "sample", "from": str(source.lot), "grams": lime_grams.value, "name": str(source.name)})
	return {"ok": true, "draft": true}


# --- the draft ---------------------------------------------------------------

func add_step(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


func clear_draft() -> void:
	draft.clear()
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


## The draft's steps for the benches (the screen's names and labels removed).
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		copy.erase("name")
		if copy.has("rows"):
			for weighed: Dictionary in copy.rows: weighed.erase("label")
		steps.append(copy)
	return steps


## The work's name: its first melt, forming, cooling, burn, slaking,
## moulding, curing or test, else its first step.
static func draft_action(steps: Array) -> String:
	for step: Dictionary in steps:
		if str(step.kind) in MAIN_STEPS: return str(STEPS[str(step.kind)][0])
	return str(STEPS[str(steps[0].kind)][0]) if not steps.is_empty() else "sample"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("DraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1]))]
	match kind:
		"batch", "mortar", "body", "glaze_mix":
			for weighed: Dictionary in step.rows: parts.append(tr(str(weighed.label)) % Metallurgy._number_text(float(weighed.grams)))
		"sample": parts.append(tr("metallurgy_panel.product") % [str(step.get("name", "")), Metallurgy._number_text(float(step.grams))])
		"melt", "calcine", "fire_body", "fire_glaze":
			parts.append(tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c))))
			parts.append(tr("metallurgy_panel.crucible.hold") % int(round(float(step.hold_minutes))))
			if kind == "calcine": parts.append(tr("ceramics_panel.lime.covered" if bool(step.covered) else "ceramics_panel.lime.furnace_air"))
		"form": parts.append(tr("ceramics_panel.glass.form_temperature") % int(round(float(step.temperature_c))))
		"anneal":
			parts.append(tr("ceramics_panel.glass.anneal_temperature") % int(round(float(step.hold_c))))
			parts.append(tr("metallurgy_panel.crucible.hold") % int(round(float(step.hold_minutes))))
		"slake": parts.append(tr("ceramics_panel.lime.water") % Metallurgy._number_text(float(step.water_grams)))
		"mould":
			parts.append(_option_text(SHAPES, str(step.shape)))
			parts.append(tr("ceramics_panel.lime.count") % int(step.count))
		"cure":
			parts.append(_option_text(PLACES, str(step.place)))
			parts.append(tr("ceramics_panel.lime.days") % int(round(float(step.days))))
		"test": parts.append(_option_text(MODES, str(step.mode)))
	return "　".join(PackedStringArray(parts))


func _option_text(entries: Array, value: String) -> String:
	for entry: Array in entries:
		if entry[1] == value: return tr(entry[0])
	return ""


func _render_draft() -> void:
	for child in draft_rows.get_children():
		draft_rows.remove_child(child)
		child.queue_free()
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "DraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		var remove := View.button(line, tr("research_work.draft.remove"), remove_step.bind(index))
		remove.name = "DraftRemove_%d" % (index + 1)


# --- research work ------------------------------------------------------------

## Request `steps` as research work named by `action` (RT1). Outside the
## sandbox's research time the steps are carried out at once.
func _request(steps: Array, action: String, anchor: Control = null) -> Dictionary:
	var text := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(text)
		if worked.get("ok", false):
			worked = session.restore_json(str(worked.stages.back()), NotebookWorkspace.notebook)
		_worked(worked)
		return worked
	if SandboxWorkspace.background_compute:
		var begun := Work.start_request(session, KEY, "steps", [text], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, KEEP)
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, KEEP)
			_preparing = Work.ResearchJobs.preparing_label(anchor if anchor != null else pending_line)
		else:
			status.text = refusal_text(begun)
		return begun
	var worked: Dictionary = session.work_now(text)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(KEY, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	_estimated.clear()
	# The status line then says when the work arrives (refresh).
	if response.get("ok", false):
		status.text = ""
		refresh()
	else:
		refresh()
		status.text = refusal_text(response)


func _after_immediate(response: Dictionary) -> void:
	_estimated.clear()
	for row: Dictionary in _all_rows(): row["items"] = []
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


## 「見込み：%s（第 %d 日に結果）」 of the draft (empty when it cannot run).
## UI3: with background compute the steps are carried out on a copy and the
## research estimate is worked out off the main thread (`_process`).
func _estimate(name: String, steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate(name)
		return ""
	var key := JSON.stringify(steps) + str(session.export_json().length()) + "@" + str(_day)
	if _estimated.has(name) and _estimated[name][0] == key: return _estimated[name][1]
	if SandboxWorkspace.background_compute and SandboxWorkspace.session != null:
		if str(_estimating.get(name, {}).get("key", "")) == key: return ""
		_discard_estimate(name)
		var begun: Dictionary = session.start_estimate(JSON.stringify(steps))
		if begun.get("ok", false):
			_estimating[name] = {"key": key, "stage": "steps", "ticket": int(begun.ticket)}
			set_process(true)
		return ""
	var text := ""
	var worked: Dictionary = session.work_now(JSON.stringify(steps))
	if worked.get("ok", false):
		text = Work.estimate_text(SandboxWorkspace.research_estimate_panel(KEY, str(worked.before), worked.stages))
	_estimated[name] = [key, text]
	return text


func _process(_delta: float) -> void:
	if _estimating.is_empty():
		set_process(false)
		return
	for name: String in _estimating.keys():
		var running: Dictionary = _estimating[name]
		if str(running.stage) == "steps":
			var worked: Dictionary = session.poll_estimate(int(running.ticket))
			if worked.get("pending", false): continue
			var begun: Dictionary = SandboxWorkspace.session.start_research_estimate_panel(KEY, 1, str(worked.get("before", "")), JSON.stringify(worked.get("stages", []))) if worked.get("ok", false) else {}
			if not begun.get("ok", false):
				_estimated_done(name, str(running.key), "")
				continue
			running["stage"] = "research"
			running["ticket"] = int(begun.ticket)
		else:
			var estimate: Dictionary = SandboxWorkspace.session.poll_research_estimate_panel(int(running.ticket))
			if estimate.get("pending", false): continue
			_estimated_done(name, str(running.key), Work.estimate_text(estimate))


func _estimated_done(name: String, key: String, text: String) -> void:
	_estimating.erase(name)
	_estimated[name] = [key, text]
	if name == "draft" and Work.pending(KEY).is_empty() and not _working:
		draft_estimate.text = text
		draft_estimate.visible = not text.is_empty()


func _discard_estimate(name: String) -> void:
	var running: Dictionary = _estimating.get(name, {})
	if running.is_empty(): return
	_estimating.erase(name)
	if str(running.stage) == "steps":
		session.discard_estimate(int(running.ticket))
	elif SandboxWorkspace.session != null:
		SandboxWorkspace.session.discard_research_estimate_panel(int(running.ticket))


func _exit_tree() -> void:
	for name: String in _estimating.keys().duplicate(): _discard_estimate(name)


func _refresh_estimates() -> void:
	if draft_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working
	draft_estimate.text = _estimate("draft", _draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- the notebook -------------------------------------------------------------

func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


## The claim the bench shown works on (0: none yet).
func _claim_id() -> int:
	var id: Variant = session.get_state().get(side + "_claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


## Whether a notebook record is this panel's, and of which bench.
static func record_side(record: Dictionary) -> String:
	var method := str(record.metadata.get("method", ""))
	var panel_name := SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})
	var ours := method.begins_with(panel_name) or method == SavedText.LIME_SLAKE
	for template: String in [SavedText.GLASS_MELT, SavedText.GLASS_FORM, SavedText.GLASS_ANNEAL, SavedText.LIME_CALCINE,
			SavedText.LIME_MOULD, SavedText.LIME_CURE, SavedText.LIME_TEST,
			SavedText.PORCELAIN_FIRE, SavedText.PORCELAIN_GLAZE, SavedText.PORCELAIN_ABSORPTION]:
		if method.begins_with(template.split("{")[0]): ours = true
	if not ours: return ""
	var steps := JSON.stringify(record.get("steps", []))
	if steps.contains("\"cer-"): return GLASS
	if steps.contains("\"lime-"): return LIME
	if steps.contains("\"por-"): return PORCELAIN
	return ""


## The newest record of the bench shown with a reading, its datum and the
## rationale's original (CER1c-2): the glass weighed with 「量る」 (「ガラスの
## 重さの測定」); the testing machine's reading of a lime strength test, else
## a burn's weighing or what was seen of it.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if record_side(record) != side: continue
		var weighed: Dictionary = {}
		var seen_burnt: Dictionary = {}
		var burnt := false
		for step_index in record.steps.size():
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary: continue
			burnt = burnt or operation.has("CalcineLot")
			var source := {"record": record.metadata.id, "step": step_index}
			var measured: Array = step.report.get("measurements", [])
			if side == GLASS and operation.has("WeighLot") and not measured.is_empty():
				weighed = source.merged({"datum": {"Measurement": 0}})
			# GEO1d-3b: the piece's mass, from a weighing or the dry reading of the absorption test.
			if side == PORCELAIN and (operation.has("WeighLot") or operation.has("TestAbsorption")) and not measured.is_empty():
				weighed = source.merged({"datum": {"Measurement": 0}})
			if side == LIME and operation.has("TestStrength") and not measured.is_empty():
				return {"source": source.merged({"datum": {"Measurement": 0}}), "rationale": SavedText.CERAMICS_RATIONALE_STRENGTH}
			if side == LIME and operation.has("WeighLot") and not measured.is_empty():
				weighed = source.merged({"datum": {"Measurement": 0}})
			if side == LIME and operation.has("ObserveLime") and not step.report.get("observations", []).is_empty() and seen_burnt.is_empty():
				seen_burnt = source.merged({"datum": {"Observation": 0}})
		if side == GLASS and not weighed.is_empty():
			return {"source": weighed, "rationale": SavedText.CERAMICS_RATIONALE_GLASS_MASS}
		if side == PORCELAIN and not weighed.is_empty():
			return {"source": weighed, "rationale": SavedText.CERAMICS_RATIONALE_PORCELAIN_MASS}
		if side == LIME and burnt:
			var found := weighed if not weighed.is_empty() else seen_burnt
			if not found.is_empty(): return {"source": found, "rationale": SavedText.CERAMICS_RATIONALE_CALCINE}
	return {}


func _render_records() -> void:
	for child in records.get_children():
		records.remove_child(child)
		child.queue_free()
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if record_side(record) != side: continue
		var id := int(record.metadata.id)
		var line := View.label(SavedText.display(str(record.metadata.method)), "", true)
		line.name = "CeramicsRecord_%d" % id
		records.add_child(line)
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			var when := View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel")
			when.name = "CeramicsRecordDates_%d" % id
			records.add_child(when)
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- the benches --------------------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	# As the other panels: the waiting work is said on the status line too.
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	_render_sources()
	var glass := _bench(GLASS)
	var batch: Variant = glass.get("batch")
	batch_line.text = tr("ceramics_panel.glass.batch_guide") % [Metallurgy._number_text(snappedf(float(batch.grams), 0.1)), Metallurgy._number_text(snappedf(float(batch.glass_grams), 0.1))] if batch is Dictionary else ""
	batch_line.visible = not batch_line.text.is_empty()
	var porcelain := _bench(PORCELAIN)
	var body: Variant = porcelain.get("body")
	body_line.text = tr("ceramics_panel.porcelain.body_guide") % Metallurgy._number_text(snappedf(float(body.grams), 0.1)) if body is Dictionary else ""
	body_line.visible = not body_line.text.is_empty()
	var glaze_mix: Variant = porcelain.get("glaze")
	glaze_line.text = tr("ceramics_panel.porcelain.glaze_guide") % Metallurgy._number_text(snappedf(float(glaze_mix.grams), 0.1)) if glaze_mix is Dictionary else ""
	glaze_line.visible = not glaze_line.text.is_empty()
	_render_glass_results(glass)
	_render_lime_results(_bench(LIME))
	_render_porcelain_results(porcelain)
	# A result that has just arrived is brought into view.
	var results := JSON.stringify([glass.get("seen"), glass.get("weighed"), _bench(LIME).get("seen"), _bench(LIME).get("strength"), _bench(LIME).get("weighed"),
		porcelain.get("seen"), porcelain.get("weighed"), porcelain.get("absorption")])
	if results != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = results
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	for index in range(2):
		if not is_inside_tree(): return
		await get_tree().process_frame
	if is_instance_valid(_operations_scroll):
		_operations_scroll.scroll_vertical = int(_operations_scroll.get_v_scroll_bar().max_value)


func _result(parent: Node, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var line := View.label(text, variation, true)
	line.name = node_name
	parent.add_child(line)


## Whether a lot is the one the bench works on (a specimen: of its set).
static func _current(lot: Variant, current: Variant) -> bool:
	if not lot is Dictionary or not current is Dictionary: return false
	var id := str(lot.get("id", ""))
	var now := str(current.get("id", ""))
	if id == now: return true
	return str(lot.get("tag", "")) == "specimen" and str(current.get("tag", "")) == "specimen" and id.rsplit("-", true, 1)[0] == now.rsplit("-", true, 1)[0]


## The latest weighing, while its lot is still the one the bench works on.
func _weighed_text(weighed: Variant, current: Variant) -> String:
	if not weighed is Dictionary or not weighed.get("reading") is Dictionary: return ""
	if not _current(weighed, current): return ""
	var name := lot_name(str(weighed.id), str(weighed.tag), null)
	return tr("metallurgy_panel.product") % [name, Metallurgy._grams(weighed.reading)]


func _render_glass_results(glass: Dictionary) -> void:
	View.clear(glass_results)
	var seen: Variant = glass.get("seen")
	if _current(seen, glass.get("current")) and seen.get("kind") is Dictionary and seen.kind.get("Glass") is Dictionary:
		_result(glass_results, View.glass_observation_text(lot_name(str(seen.id), str(seen.tag), null), seen.kind.Glass), "NoteLabel", "GlassObservation")
	_result(glass_results, _weighed_text(glass.get("weighed"), glass.get("current")), "MonoLabel", "GlassWeighed")
	for key: String in GLASS_NOTES: glass_results.add_child(View.label(tr(key), "MutedLabel", true))


func _render_lime_results(lime: Dictionary) -> void:
	View.clear(lime_results)
	var seen: Variant = lime.get("seen")
	if _current(seen, lime.get("current")) and seen.get("kind") is Dictionary and seen.kind.get("Lime") is Dictionary:
		_result(lime_results, View.lime_observation_text(lot_name(str(seen.id), str(seen.tag), null), seen.kind.Lime), "NoteLabel", "LimeObservation")
	var index := 0
	for tested: Dictionary in lime.get("strength", []):
		index += 1
		var data: Variant = tested.get("kind", {}).get("Lime", {}).get("Strength")
		if data is Dictionary:
			_result(lime_results, View.strength_text(View.ceramics_vessel(str(tested.id)), data), "MonoLabel", "LimeStrength_%d" % index)
			# CER1c-2: what the indicator shows on the broken face.
			_result(lime_results, View.front_text(data), "NoteLabel", "LimeFront_%d" % index)
	_result(lime_results, _weighed_text(lime.get("weighed"), lime.get("current")), "MonoLabel", "LimeWeighed")
	for key: String in LIME_NOTES: lime_results.add_child(View.label(tr(key), "MutedLabel", true))


## 「焼いた素地」: what is seen and heard of the newest piece, the balance's readings of it
## and the absorption test's two readings with the absorption they give (GEO1d-3b).
func _render_porcelain_results(porcelain: Dictionary) -> void:
	View.clear(porcelain_results)
	var seen: Variant = porcelain.get("seen")
	if _current(seen, porcelain.get("current")) and seen.get("kind") is Dictionary and seen.kind.get("Porcelain") is Dictionary:
		_result(porcelain_results, View.porcelain_observation_text(lot_name(str(seen.id), str(seen.tag), null), seen.kind.Porcelain), "NoteLabel", "PorcelainObservation")
	_result(porcelain_results, _weighed_text(porcelain.get("weighed"), porcelain.get("current")), "MonoLabel", "PorcelainWeighed")
	var soaked: Variant = porcelain.get("absorption")
	if soaked is Dictionary and _current(soaked, porcelain.get("current")):
		_result(porcelain_results, tr("ceramics_panel.porcelain.absorption_result") % [lot_name(str(soaked.id), "piece", null),
			Metallurgy._grams(soaked.dry), Metallurgy._grams(soaked.wet), "%.2f" % float(soaked.percent)], "MonoLabel", "PorcelainAbsorption")
	for key: String in PORCELAIN_NOTES: porcelain_results.add_child(View.label(tr(key), "MutedLabel", true))
