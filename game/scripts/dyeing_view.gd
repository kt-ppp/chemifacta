extends VBoxContainer
## ORG1d-2 (docs/design/org1d2-screens.md): the 「染色」 tab of the organic
## experiment screen. Three columns — materials and containers (left); cutting,
## oiling, mordanting, dyeing and fastness tests, the draft queue and the
## results grouped by work (centre); the research notebook (right). The native
## DyeingSession owns the bench: colours and fastness are the old books'
## words for the recipe followed, and colour numbers are papers' measured
## reference values under their own conditions. This script renders its state
## and drafts. Its research work, estimates and locks are its own (key
## "dyeing"), apart from the distillation tabs.

const KEY := "dyeing"
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Readings = preload("res://scripts/elec_panel.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")

const KEEP := ["DyeSamplesScroll", "DyeOperationsScroll", "DyeNotebookScroll"]
## A cloth choice's first item: the newest cut cloth when the work is done
## (also one the same work cuts).
const AUTO := "auto:cloth"
## The cloth stocks, then the reagents in the design's order.
const STOCK_ORDER := ["dye-wool", "dye-cotton", "dye-madder", "dye-alizarin-paste", "dye-aluminium-sulphate",
	"dye-potash-alum", "dye-green-vitriol", "dye-tartar", "dye-lime-acetate", "dye-chalk", "dye-olive-oil",
	"dye-soap", "dye-soda-crystals", "dye-water", "dye-soda-ash"]
const REFUSALS := {
	"short": "dyeing_panel.refusal.short",
	"piece_size": "dyeing_panel.refusal.piece_size",
	"no_cloth": "dyeing_panel.refusal.no_cloth",
	"not_a_recipe": "dyeing_panel.refusal.not_a_recipe",
	"oil_only_cotton": "dyeing_panel.refusal.oil_only_cotton",
	"already_oiled": "dyeing_panel.refusal.already_oiled",
	"already_mordanted": "dyeing_panel.refusal.already_mordanted",
	"already_dyed": "dyeing_panel.refusal.already_dyed",
	"not_dyed": "dyeing_panel.refusal.not_dyed",
	"mordant_range": "dyeing_panel.refusal.mordant_range",
	"mordant_not_for_this_dye": "dyeing_panel.refusal.mordant_not_for_this_dye",
	"dye_range": "dyeing_panel.refusal.dye_range",
	"lime_range": "dyeing_panel.refusal.lime_range",
	"lime_required": "dyeing_panel.refusal.lime_required",
	"temperature_variant": "dyeing_panel.refusal.temperature_variant",
	"soap_not_in_recipe": "dyeing_panel.refusal.soap_not_in_recipe",
	"already_soaped": "dyeing_panel.refusal.already_soaped",
	"weeks": "dyeing_panel.refusal.weeks",
	"tested": "dyeing_panel.refusal.tested",
	"occupied": "dyeing_panel.refusal.occupied",
	"nothing_to_see": "dyeing_panel.refusal.nothing_to_see",
	"input": "dyeing_panel.refusal.input",
}
## Draft step kinds (also the result events') -> [work action key, name].
const STEPS := {
	"cut": ["dyeing_cut", "dyeing_panel.op.cut"],
	"oil": ["dyeing_oil", "dyeing_panel.op.oil"],
	"mordant": ["dyeing_mordant", "dyeing_panel.op.mordant"],
	"dye": ["dyeing_dye", "dyeing_panel.op.dye"],
	"soap": ["dyeing_soap", "dyeing_panel.work.soap"],
	"light_test": ["dyeing_test", "dyeing_panel.op.light_test"],
	"washing_test": ["dyeing_test", "dyeing_panel.op.washing_test"],
	"rubbing_test": ["dyeing_test", "dyeing_panel.op.rubbing_test"],
	"observe": ["dyeing_observe", "dyeing_panel.op.observe"],
}
## The first of these in the draft names the work (the session does the same).
const ACTION_RANK := ["dye", "light_test", "washing_test", "rubbing_test", "mordant", "oil", "soap", "cut", "observe"]
const TEST_KINDS := ["light_test", "washing_test", "rubbing_test"]
## A recipe's finishing -> [button's node name, its words].
const FINISHES := {
	"brighten": ["DyeBrighten", "dyeing_panel.op.brighten"],
	"soap": ["DyeSoap", "dyeing_panel.op.soap"],
	"turkey_red_clearing": ["DyeTurkeyRed", "dyeing_panel.op.turkey_red"],
}
const BASES := {
	"historical": "dyeing_panel.basis.historical",
	"converted": "dyeing_panel.basis.converted",
	"provisional": "dyeing_panel.basis.provisional",
}
const METHODS := {"pre_mordant": "dyeing_panel.reference.pre_mordant", "in_dye_bath": "dyeing_panel.reference.in_dye_bath"}
## The papers' dye materials.
const MATERIALS := {
	"supercritical_co2_madder_extract": "dyeing_panel.material.supercritical_co2_madder_extract",
	"commercial_madder_dye_alizarin_33_percent": "dyeing_panel.material.commercial_madder_dye_alizarin_33_percent",
	"moroccan_madder_root_extract": "dyeing_panel.material.moroccan_madder_root_extract",
	"madder_root_decoction_20_g_per_l": "dyeing_panel.material.madder_root_decoction_20_g_per_l",
}
## The grade items shown (staining of fibres this world does not have — the
## acrylic, polyester and nylon items — is left out).
const GRADES := {
	"change": "dyeing_panel.grade.change",
	"staining": "dyeing_panel.grade.staining",
	"change_after_5_washes": "dyeing_panel.grade.change_after_5_washes",
	"staining_after_5_washes": "dyeing_panel.grade.staining_after_5_washes",
	"wet": "dyeing_panel.grade.wet",
	"dry": "dyeing_panel.grade.dry",
	"staining_cotton": "dyeing_panel.grade.staining_cotton",
	"staining_wool": "dyeing_panel.grade.staining_wool",
}
const NOTES := ["dyeing_panel.note.historical", "dyeing_panel.note.reference", "dyeing_panel.note.uptake"]
const SHOWN_BATCHES := 3

var session: RefCounted
var status: Label
# Left: materials and containers
var source_choice: OptionButton
var source_items: Array = []
var container_list: VBoxContainer
var _listed := ""
# Centre
var _operations_scroll: ScrollContainer
var fibre_choice: OptionButton
var cut_grams: SpinBox
var oil_target: OptionButton
var dye_target: OptionButton
var mordant_choice: OptionButton
var mordant_percent: SpinBox
var mordant_range: Label
var tartar_percent: SpinBox
var tartar_range: Label
var mordant_button: Button
var dyestuff_choice: OptionButton
var dye_percent: SpinBox
var dye_range: Label
var lime_percent: SpinBox
var lime_range: Label
var low_temperature: CheckBox
var finish_buttons := {}
var test_target: OptionButton
var piece_grams: SpinBox
var weeks_choice: OptionButton
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var pending_line: Label
var results: VBoxContainer
# Right: research notebook
var claim: LineEdit
var role: OptionButton
var study_line: Label
var study_limits: Label
var records: VBoxContainer

var _working := false
var _preparing: Label
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
## The recipes whose amounts the inputs were last set from.
var _mordant_recipe := ""
var _dye_recipe := ""
## What the lime of the dye inputs' recipe is weighed against.
var _lime_of := ""


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == KEY and REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	session = NotebookWorkspace.ensure_dyeing()
	session.open_bench()
	add_theme_constant_override("separation", 8)
	var body := View.row(self)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 10)
	_build_samples(body)
	_build_operations(body)
	_build_notebook(body)
	status = View.label("", "DangerLabel", true)
	status.name = "DyeStatus"
	add_child(status)
	refresh()


# --- controls -----------------------------------------------------------------

func _dropdown(parent: Control, node_name: String) -> OptionButton:
	var control := OptionButton.new()
	control.name = node_name
	control.fit_to_longest_item = false
	control.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	control.clip_text = true
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 24)
	control.item_selected.connect(func(_i: int):
		control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""
		_sync_inputs()
		if not draft.is_empty(): _refresh_estimates())
	parent.add_child(control)
	return control


## A dropdown under a name heading.
func _named_choice(parent: Control, key: String, node_name: String) -> OptionButton:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label(tr(key), "NoteLabel")
	text.name = node_name + "Label"
	line.add_child(text)
	return _dropdown(line, node_name)


## A line whose label is the catalog text filled with the spin box's value (or
## what `text_of` says of it).
func _value_row(parent: Control, key: String, minimum: float, maximum: float, initial: float, node_name: String, text_of: Callable = Callable()) -> SpinBox:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var text := View.label("", "NoteLabel", true)
	text.name = node_name + "Label"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := SpinBox.new()
	control.name = node_name
	control.min_value = minimum
	control.max_value = maximum
	control.step = 0.1
	control.value = initial
	control.custom_minimum_size = Vector2(96, 26)
	line.add_child(control)
	var render := func(v: float):
		text.text = str(text_of.call(v)) if text_of.is_valid() else _number(key, v)
		if draft_estimate != null and not draft.is_empty(): _refresh_estimates()
	control.value_changed.connect(render)
	render.call(initial)
	return control


func _number(key: String, value: float) -> String:
	return tr(key) % Metallurgy._number_text(value)


## 「石灰 1.5 %（茜の根に対して）」.
func _lime_text(value: float, base: String) -> String:
	return tr("dyeing_panel.input.lime_percent") % [Metallurgy._number_text(value), base]


## What a recipe's lime is weighed against (「布」「茜の根」「ペースト」), or ""
## without a recipe or lime.
func _lime_base(recipe: Dictionary) -> String:
	match str(recipe.get("lime_base")):
		"fibre": return tr("dyeing_panel.name.cloth")
		"dyestuff": return tr("dyeing_panel.name.madder" if str(recipe.dyestuff) == "madder" else "dyeing_panel.lime_base.paste")
	return ""


func _range_line(parent: Control, node_name: String) -> Label:
	var line := View.label("", "NoteLabel", true)
	line.name = node_name
	parent.add_child(line)
	return line


func _section(parent: Control, key: String, node_name: String) -> VBoxContainer:
	if parent.get_child_count() > 0: parent.add_child(HSeparator.new())
	var box := View.column(parent)
	box.name = node_name
	box.add_theme_constant_override("separation", 5)
	var heading := View.label(tr(key), "SectionTitle")
	heading.name = node_name + "Title"
	box.add_child(heading)
	return box


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 346)
	var scroll := View.scrollbox(frame)
	scroll.name = "DyeSamplesScroll"
	var left := View.column(scroll)
	left.add_theme_constant_override("separation", 5)
	var row := View.row(left)
	row.add_theme_constant_override("separation", 4)
	source_choice = _dropdown(row, "DyeSources")
	View.button(row, tr("dyeing_panel.op.observe"), _queue_observe).name = "DyeObserve"
	left.add_child(HSeparator.new())
	container_list = View.column(left)
	container_list.name = "DyeContainers"
	container_list.add_theme_constant_override("separation", 1)


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 500)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "DyeOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 5)

	var cloth := _section(col, "dyeing_panel.section.cloth", "DyeClothSection")
	fibre_choice = _named_choice(cloth, "dyeing_panel.input.fibre", "DyeFibre")
	for code: String in ["wool", "cotton"]:
		View.add_option(fibre_choice, tr(View.DYE_FIBRES[code]), code)
	cut_grams = _value_row(cloth, "dyeing_panel.input.cut_grams", 0.1, 500.0, 5.0, "DyeCutGrams")
	View.button(cloth, tr("dyeing_panel.op.cut"), _queue_cut).name = "DyeCut"
	cloth.add_child(HSeparator.new())
	oil_target = _named_choice(cloth, "dyeing_panel.input.cloth", "DyeOilCloth")
	View.button(oil_target.get_parent(), tr("dyeing_panel.op.oil"), func(): _queue_cloth("oil", oil_target)).name = "DyeOil"
	var oil_note := View.label(tr("dyeing_panel.note.oil"), "MutedLabel", true)
	oil_note.name = "DyeOilNote"
	cloth.add_child(oil_note)

	var dyeing := _section(col, "dyeing_panel.section.dye", "DyeDyeSection")
	dye_target = _named_choice(dyeing, "dyeing_panel.input.cloth", "DyeTarget")
	mordant_choice = _named_choice(dyeing, "dyeing_panel.input.mordant", "DyeMordant")
	for code: String in ["none", "alum", "iron"]:
		View.add_option(mordant_choice, tr(View.DYE_MORDANTS[code]), code)
	View.choose(mordant_choice, "alum")
	mordant_percent = _value_row(dyeing, "dyeing_panel.input.mordant_percent", 0.0, 100.0, 7.0, "DyeMordantPercent")
	mordant_range = _range_line(dyeing, "DyeMordantRange")
	tartar_percent = _value_row(dyeing, "dyeing_panel.input.tartar_percent", 0.0, 100.0, 6.0, "DyeTartarPercent")
	tartar_range = _range_line(dyeing, "DyeTartarRange")
	mordant_button = View.button(dyeing, tr("dyeing_panel.op.mordant"), _queue_mordant)
	mordant_button.name = "DyeMordantStep"
	dyeing.add_child(HSeparator.new())
	dyestuff_choice = _named_choice(dyeing, "dyeing_panel.input.dyestuff", "DyeStuff")
	for code: String in ["madder", "alizarin_paste"]:
		View.add_option(dyestuff_choice, tr(View.DYE_STUFFS[code]), code)
	dye_percent = _value_row(dyeing, "dyeing_panel.input.dye_percent", 0.0, 500.0, 70.0, "DyeDyePercent")
	dye_range = _range_line(dyeing, "DyeDyeRange")
	lime_percent = _value_row(dyeing, "dyeing_panel.input.lime_percent", 0.0, 100.0, 0.0, "DyeLimePercent",
		func(v: float) -> String: return _lime_text(v, _lime_of))
	lime_range = _range_line(dyeing, "DyeLimeRange")
	low_temperature = CheckBox.new()
	low_temperature.name = "DyeLowTemperature"
	low_temperature.text = tr("dyeing_panel.input.low_temperature")
	low_temperature.toggled.connect(func(_on: bool):
		if not draft.is_empty(): _refresh_estimates())
	dyeing.add_child(low_temperature)
	View.button(dyeing, tr("dyeing_panel.op.dye"), _queue_dye).name = "DyeDye"
	var finishing := HFlowContainer.new()
	finishing.add_theme_constant_override("h_separation", 6)
	dyeing.add_child(finishing)
	for kind: String in FINISHES:
		var button := View.button(finishing, tr(FINISHES[kind][1]), _queue_finish.bind(kind))
		button.name = FINISHES[kind][0]
		finish_buttons[kind] = button

	var tests := _section(col, "dyeing_panel.section.test", "DyeTestSection")
	test_target = _named_choice(tests, "dyeing_panel.input.cloth", "DyeTestCloth")
	piece_grams = _value_row(tests, "dyeing_panel.input.piece_grams", 0.1, 100.0, 1.0, "DyePieceGrams")
	var light_row := View.row(tests)
	light_row.add_theme_constant_override("separation", 6)
	light_row.add_child(View.label(tr("dyeing_panel.input.weeks"), "NoteLabel"))
	weeks_choice = _dropdown(light_row, "DyeWeeks")
	View.button(light_row, tr("dyeing_panel.op.light_test"), _queue_test.bind("light_test")).name = "DyeLight"
	var other_row := View.row(tests)
	other_row.add_theme_constant_override("separation", 6)
	View.button(other_row, tr("dyeing_panel.op.washing_test"), _queue_test.bind("washing_test")).name = "DyeWashing"
	View.button(other_row, tr("dyeing_panel.op.rubbing_test"), _queue_test.bind("rubbing_test")).name = "DyeRubbing"

	col.add_child(HSeparator.new())
	col.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = View.column(col)
	draft_rows.name = "DyeDraftRows"
	draft_rows.add_theme_constant_override("separation", 2)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "DyeDraftEstimate"
	col.add_child(draft_estimate)
	var actions := View.row(col)
	actions.name = "DyeDraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "DyeDraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "DyeDraftClear"

	col.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "DyePending"
	col.add_child(pending_line)
	results = View.column(col)
	results.name = "DyeResults"
	results.add_theme_constant_override("separation", 2)
	for index in NOTES.size():
		var note := View.label(tr(NOTES[index]), "MutedLabel", true)
		note.name = "DyeNote_%d" % (index + 1)
		col.add_child(note)


# --- materials and containers -------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


func _limits() -> Dictionary:
	var limits: Variant = session.get_state().get("limits")
	return limits if limits is Dictionary else {}


static func _held_g(grams: Variant) -> String:
	return Bar.grouped("%.2f" % float(grams)) if grams != null else "—"


## What a cut cloth or a test piece is: 「羊毛・明礬・茜の根」.
static func _state_of(cloth: Dictionary) -> String:
	if not cloth.get("view") is Dictionary: return ""
	var view: Dictionary = cloth.view
	var dyestuff := str(view.dyestuff) if view.get("dyestuff") != null else ""
	var mordant := str(view.mordant) if view.get("mordant") != null else ""
	return View.dye_cloth_state(str(view.get("fibre", "")), bool(view.get("oiled", false)), mordant, dyestuff)


## The stocks in their order, then the cloths and test pieces in the order
## made, the baths in the order made and the waste.
func _containers(bench: Dictionary) -> Array:
	var stocks: Array = bench.get("stocks", []).duplicate()
	stocks.sort_custom(func(a: Dictionary, b: Dictionary): return STOCK_ORDER.find(str(a.id)) < STOCK_ORDER.find(str(b.id)))
	var liquors: Array = bench.get("liquors", [])
	var waste := liquors.filter(func(c: Dictionary): return str(c.tag) == "waste")
	var baths := liquors.filter(func(c: Dictionary): return str(c.tag) != "waste")
	var items: Array = []
	for group: Array in [["stock", stocks], ["cloth", bench.get("cloths", [])], ["liquor", baths], ["liquor", waste]]:
		for entry: Dictionary in group[1]:
			var id := str(entry.id)
			var kind := str(entry.tag) if group[0] == "cloth" else str(group[0])
			items.append({"id": id, "kind": kind, "name": View.dye_vessel(id), "grams": entry.get("grams"),
				"state": _state_of(entry) if group[0] == "cloth" else ""})
	return items


func _choice_text(item: Dictionary) -> String:
	return str(item.name) if str(item.state).is_empty() else str(item.name) + "　" + str(item.state)


## The containers of `kinds`; with `auto`, the newest cloth first.
func _fill(control: OptionButton, items: Array, kinds: Array) -> void:
	var previous := str(View.value(control)) if control.item_count > 0 else ""
	control.clear()
	View.add_option(control, View.dye_made_name("cloth"), AUTO)
	for item: Dictionary in items:
		if str(item.kind) in kinds:
			View.add_option(control, _choice_text(item), str(item.id))
	if not previous.is_empty(): View.choose(control, previous)
	if control.selected < 0 and control.item_count > 0: control.select(0)
	control.tooltip_text = control.get_item_text(control.selected) if control.selected >= 0 else ""


func _render_sources(bench: Dictionary) -> void:
	var items := _containers(bench)
	var snapshot := JSON.stringify(items)
	if snapshot == _listed: return
	_listed = snapshot
	source_items = items
	View.clear(container_list)
	for item: Dictionary in items:
		var line := View.row(container_list)
		line.add_theme_constant_override("separation", 8)
		var names := View.column(line)
		names.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		names.add_theme_constant_override("separation", 0)
		names.add_child(View.label(str(item.name), "MutedLabel", true))
		if not str(item.state).is_empty():
			names.add_child(View.label("　" + str(item.state), "NoteLabel", true))
		var mass := View.label(_held_g(item.grams) + " g", "MonoLabel")
		mass.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		line.add_child(mass)
	_fill(source_choice, items, ["cloth", "piece", "liquor"])
	_fill(oil_target, items, ["cloth"])
	_fill(dye_target, items, ["cloth"])
	_fill(test_target, items, ["cloth"])


func _render_weeks() -> void:
	if weeks_choice.item_count > 0: return
	for weeks: Variant in _limits().get("light_weeks", []):
		View.add_option(weeks_choice, tr("dyeing_panel.weeks") % int(weeks), int(weeks))


# --- the recipes' ranges ------------------------------------------------------

## A cloth as it will be after the draft's steps, or its first `upto` steps
## ({} when there is none): the ranges, the finishing button and a draft
## line's lime go by it.
func _projected(target: String, upto: int = -1) -> Dictionary:
	var bench := _bench()
	var cloths := {}
	for cloth: Dictionary in bench.get("cloths", []):
		if str(cloth.tag) != "cloth" or not cloth.get("view") is Dictionary: continue
		var view: Dictionary = cloth.view
		cloths[str(cloth.id)] = {"fibre": str(view.get("fibre", "")), "oiled": bool(view.get("oiled", false)),
			"mordant": str(view.mordant) if view.get("mordant") != null else "none",
			"dyestuff": str(view.dyestuff) if view.get("dyestuff") != null else "",
			"soaped": bool(view.get("soaped", false))}
	var newest := str(bench.newest_cloth) if bench.get("newest_cloth") != null else ""
	var cut := 0
	for step: Dictionary in (draft if upto < 0 else draft.slice(0, upto)):
		var kind := str(step.kind)
		if kind == "cut":
			cut += 1
			newest = "draft:%d" % cut
			cloths[newest] = {"fibre": str(step.fibre), "oiled": false, "mordant": "none", "dyestuff": "", "soaped": false}
			continue
		var id := str(step.get("cloth", ""))
		if id == AUTO: id = newest
		if not cloths.has(id): continue
		match kind:
			"oil": cloths[id].oiled = true
			"mordant": cloths[id].mordant = str(step.mordant)
			"dye": cloths[id].dyestuff = str(step.dyestuff)
			"soap": cloths[id].soaped = true
	return cloths.get(newest if target == AUTO else target, {})


func _recipe(cloth: Dictionary, mordant: String, dyestuff: String) -> Dictionary:
	if cloth.is_empty(): return {}
	for recipe: Dictionary in _limits().get("recipes", []):
		if str(recipe.fibre) == str(cloth.fibre) and bool(recipe.oiled) == bool(cloth.oiled) and str(recipe.mordant) == mordant and str(recipe.dyestuff) == dyestuff:
			return recipe
	return {}


## 「範囲 6〜8 %（史料の範囲）」, or nothing without a range.
func _show_range(line: Label, range_percent: Variant, basis: Variant) -> void:
	var text := ""
	if range_percent is Array and float(range_percent[1]) > 0.0 and BASES.has(str(basis)):
		text = tr("dyeing_panel.range") % [Metallurgy._number_text(float(range_percent[0])), Metallurgy._number_text(float(range_percent[1])), tr(BASES[str(basis)])]
	line.text = text
	line.visible = not text.is_empty()


static func _middle(range_percent: Array) -> float:
	return snappedf((float(range_percent[0]) + float(range_percent[1])) / 2.0, 0.1)


func _locked() -> bool:
	return _working or not Work.pending(KEY).is_empty()


## The range lines, the amounts of a newly met recipe [provisional: its
## middle; an optional lime starts at 0] and what can be pressed.
func _sync_inputs() -> void:
	if dye_percent == null or dye_target.item_count == 0: return
	var cloth := _projected(str(View.value(dye_target)))
	var chosen := str(View.value(mordant_choice))
	var dyestuff := str(View.value(dyestuff_choice))
	var for_mordant := _recipe(cloth, chosen, dyestuff) if chosen != "none" else {}
	var for_dye := _recipe(cloth, str(cloth.get("mordant", "none")), dyestuff)
	_show_range(mordant_range, for_mordant.get("mordant_percent"), for_mordant.get("mordant_basis"))
	_show_range(tartar_range, for_mordant.get("tartar_percent"), for_mordant.get("tartar_basis"))
	_show_range(dye_range, for_dye.get("dye_percent"), for_dye.get("dye_basis"))
	_show_range(lime_range, for_dye.get("lime_percent"), for_dye.get("lime_basis"))
	var no_tartar := not for_mordant.is_empty() and float(for_mordant.tartar_percent[1]) <= 0.0
	var no_lime := not for_dye.is_empty() and str(for_dye.lime) == "none"
	# The lime's line names what it is weighed against; a recipe without lime
	# (or no recipe) has none to name, so the line is not shown.
	_lime_of = _lime_base(for_dye)
	var lime_line := lime_percent.get_parent() as Control
	lime_line.visible = not _lime_of.is_empty()
	if not for_mordant.is_empty() and str(for_mordant.id) != _mordant_recipe:
		_mordant_recipe = str(for_mordant.id)
		mordant_percent.value = _middle(for_mordant.mordant_percent)
		tartar_percent.value = _middle(for_mordant.tartar_percent)
	if no_tartar: tartar_percent.value = 0.0
	if not for_dye.is_empty() and str(for_dye.id) != _dye_recipe:
		_dye_recipe = str(for_dye.id)
		dye_percent.value = _middle(for_dye.dye_percent)
		lime_percent.value = _middle(for_dye.lime_percent) if str(for_dye.lime).begins_with("required") else 0.0
	if no_lime: lime_percent.value = 0.0
	(lime_line.get_child(0) as Label).text = _lime_text(lime_percent.value, _lime_of)
	if _locked(): return
	mordant_button.disabled = chosen == "none"
	mordant_percent.editable = chosen != "none"
	tartar_percent.editable = chosen != "none" and not no_tartar
	lime_percent.editable = not no_lime
	var low := bool(for_dye.get("low_temperature", false)) or for_dye.is_empty()
	low_temperature.disabled = not low
	if not low: low_temperature.button_pressed = false
	var finish := ""
	if not str(cloth.get("dyestuff", "")).is_empty() and not bool(cloth.get("soaped", false)) and for_dye.get("soaping") is Dictionary:
		# The cloth has been dyed: its finishing is its dyeing's recipe's.
		var dyed := _recipe(cloth, str(cloth.mordant), str(cloth.dyestuff))
		if dyed.get("soaping") is Dictionary: finish = str(dyed.soaping.kind)
	for kind: String in finish_buttons:
		(finish_buttons[kind] as Button).disabled = kind != finish


# --- the draft ----------------------------------------------------------------

## [value, the words shown for it] of a cloth or container choice.
func _chosen(control: OptionButton) -> Array:
	if control.item_count == 0 or control.selected < 0: return ["", ""]
	var id := str(View.value(control))
	for item: Dictionary in source_items:
		if str(item.id) == id: return [id, str(item.name)]
	return [id, control.get_item_text(control.selected)]


func _queue_cut() -> void:
	add_step({"kind": "cut", "fibre": str(View.value(fibre_choice)), "grams": snappedf(cut_grams.value, 0.1)})


func _queue_cloth(kind: String, control: OptionButton, extra: Dictionary = {}) -> void:
	var chosen := _chosen(control)
	var step := {"kind": kind, "cloth": chosen[0], "name": chosen[1]}
	step.merge(extra)
	add_step(step)


func _queue_mordant() -> void:
	_queue_cloth("mordant", dye_target, {"mordant": str(View.value(mordant_choice)),
		"mordant_percent": snappedf(mordant_percent.value, 0.1), "tartar_percent": snappedf(tartar_percent.value, 0.1)})


func _queue_dye() -> void:
	_queue_cloth("dye", dye_target, {"dyestuff": str(View.value(dyestuff_choice)),
		"percent": snappedf(dye_percent.value, 0.1), "lime_percent": snappedf(lime_percent.value, 0.1),
		"low_temperature": low_temperature.button_pressed})


func _queue_finish(kind: String) -> void:
	_queue_cloth("soap", dye_target, {"finish": kind})


func _queue_test(kind: String) -> void:
	var extra := {"grams": snappedf(piece_grams.value, 0.1)}
	if kind == "light_test":
		extra["weeks"] = int(View.value(weeks_choice)) if weeks_choice.item_count > 0 else 1
	_queue_cloth(kind, test_target, extra)


func _queue_observe() -> void:
	var chosen := _chosen(source_choice)
	add_step({"kind": "observe", "target": chosen[0], "name": chosen[1]})


func add_step(step: Dictionary) -> void:
	draft.append(step)
	_draft_changed()


func remove_step(index: int) -> void:
	if index < 0 or index >= draft.size(): return
	draft.remove_at(index)
	_draft_changed()


func clear_draft() -> void:
	draft.clear()
	_draft_changed()


func _draft_changed() -> void:
	_estimated.erase("draft")
	_render_draft()
	_sync_inputs()
	_refresh_estimates()


## The steps as the session takes them (without the screen's own words).
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		copy.erase("name")
		copy.erase("finish")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for kind: String in ACTION_RANK:
		for step: Dictionary in steps:
			if str(step.kind) == kind: return str(STEPS[kind][0])
	return str(STEPS["observe"][0])


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("DyeDraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
		_sync_inputs()
	return response


## Draft line `index`.
func _step_text(index: int) -> String:
	var step: Dictionary = draft[index]
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(FINISHES[step.finish][1] if step.has("finish") else STEPS[kind][1]))]
	if kind == "cut":
		parts.append(tr(View.DYE_FIBRES[str(step.fibre)]))
		parts.append(_number("dyeing_panel.input.cut_grams", float(step.grams)))
		return "　".join(PackedStringArray(parts))
	parts.append(str(step.get("name", "")))
	match kind:
		"mordant":
			parts.append(tr(View.DYE_MORDANTS[str(step.mordant)]))
			parts.append(_number("dyeing_panel.input.mordant_percent", float(step.mordant_percent)))
			if float(step.tartar_percent) > 0.0:
				parts.append(_number("dyeing_panel.input.tartar_percent", float(step.tartar_percent)))
		"dye":
			parts.append(tr(View.DYE_STUFFS[str(step.dyestuff)]))
			parts.append(_number("dyeing_panel.input.dye_percent", float(step.percent)))
			if float(step.lime_percent) > 0.0:
				var dyed := _projected(str(step.cloth), index)
				var base := _lime_base(_recipe(dyed, str(dyed.get("mordant", "none")), str(step.dyestuff)))
				if not base.is_empty():
					parts.append(_lime_text(float(step.lime_percent), base))
			if bool(step.low_temperature):
				parts.append(tr("dyeing_panel.input.low_temperature"))
		"light_test", "washing_test", "rubbing_test":
			parts.append(_number("dyeing_panel.input.piece_grams", float(step.grams)))
			if step.has("weeks"): parts.append(tr("dyeing_panel.weeks") % int(step.weeks))
	return "　".join(PackedStringArray(parts))


func _render_draft() -> void:
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "DyeDraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(index), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
		View.button(line, tr("research_work.draft.remove"), remove_step.bind(index)).name = "DyeDraftRemove_%d" % (index + 1)


# --- research work & estimates ------------------------------------------------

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
	if response.get("ok", false):
		status.text = ""
		refresh()
	else:
		refresh()
		status.text = refusal_text(response)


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

func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 300)
	var scroll := View.scrollbox(frame)
	scroll.name = "DyeNotebookScroll"
	var right := View.column(scroll)
	right.add_theme_constant_override("separation", 5)
	claim = LineEdit.new()
	claim.name = "DyeClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "DyeAddClaim"
	# No prediction before a work: the bench's only number is the balance.
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "DyeEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "DyeEvidence"
	study_line = View.label("", "NoteLabel", true)
	study_line.name = "DyeStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "DyeLimits")
	right.add_child(HSeparator.new())
	records = View.column(right)
	records.name = "DyeRecords"
	records.add_theme_constant_override("separation", 6)


func create_claim() -> Dictionary:
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null or claim.text.strip_edges().is_empty(): return {"ok": false}
	var id := NotebookWorkspace.next_id(notebook.get_state().get("claims", []))
	var response: Dictionary = StudyColumn.add_claim(notebook, id, claim.text)
	if response.get("ok", false):
		claim.text = ""
		session.set_claim(id)
	refresh()
	return response


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	var id := _claim_id()
	if id == 0 or NotebookWorkspace.notebook == null: return {}
	for item: Dictionary in NotebookWorkspace.notebook.get_state().get("claims", []):
		if int(item.id) == id: return item
	return {}


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


static func record_is_dyeing(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	return method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})) \
		or method.begins_with(SavedText.DYEING_DYE.split("{")[0]) \
		or method.begins_with(SavedText.DYEING_TEST.split("{")[0])


## The newest observation of `part` ("cloth": a dyed cloth's colour,
## "fastness": a test's result) in a record, or {}.
static func _observed(record: Dictionary, part: String) -> Dictionary:
	for step_index in range(record.steps.size() - 1, -1, -1):
		var seen: Array = record.steps[step_index].report.get("observations", [])
		for index in range(seen.size() - 1, -1, -1):
			var kind: Variant = seen[index].get("kind")
			if not kind is Dictionary or not kind.get("Dye") is Dictionary: continue
			var view: Variant = kind.Dye.get(part)
			if not view is Dictionary or (part == "cloth" and not view.get("shade") is Dictionary): continue
			return {"record": record.metadata.id, "step": step_index, "datum": {"Observation": index}}
	return {}


## The newest dyeing record's colour or fastness, whichever its method names
## (a record named by its work offers its colour, else its test).
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_dyeing(record): continue
		var method := str(record.metadata.get("method", ""))
		var parts := ["cloth", "fastness"]
		if method.begins_with(SavedText.DYEING_DYE.split("{")[0]): parts = ["cloth"]
		elif method.begins_with(SavedText.DYEING_TEST.split("{")[0]): parts = ["fastness"]
		for part: String in parts:
			var source := _observed(record, part)
			if not source.is_empty():
				return {"source": source, "rationale": SavedText.DYEING_RATIONALE_DYE if part == "cloth" else SavedText.DYEING_RATIONALE_TEST}
	return {}


func link_evidence() -> Dictionary:
	var item := _claim()
	var source := evidence_source()
	if item.is_empty() or source.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error")))
	var evidence: Array = item.get("evidence", {}).values()
	var first: Variant = null
	for linked: Dictionary in evidence:
		if first == null or int(linked.id) < int(first): first = int(linked.id)
	var chosen: Variant = "Observation"
	if str(View.value(role)) == "reproduction":
		if first == null: return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_3")))
		chosen = {"Reproduction": {"baseline": StudyColumn.reproduction_baseline(NotebookWorkspace.notebook, item)}}
	return _notebook_result(NotebookWorkspace.notebook.link_evidence(int(item.id), {
		"id": NotebookWorkspace.next_id(evidence), "source": source.source, "stance": "Supports",
		"rationale": source.rationale, "role": chosen}))


func _record_dates() -> Dictionary:
	return SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}


func _dyeing_records() -> Array:
	if NotebookWorkspace.notebook == null: return []
	return NotebookWorkspace.notebook.get_state().get("records", []).filter(record_is_dyeing)


func _render_records() -> void:
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates := _record_dates()
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_dyeing(record): continue
		var box := View.column(records)
		box.add_theme_constant_override("separation", 2)
		var id := int(record.metadata.id)
		box.add_child(View.label("#%d  %s" % [id, SavedText.display(record.metadata.get("method", ""))], "NoteLabel", true))
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			box.add_child(View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel"))
		for step: Dictionary in record.steps:
			var op_line := View.operation_text(step.operation)
			if not op_line.is_empty(): box.add_child(View.label(op_line, "MutedLabel", true))
			for reading: Dictionary in step.report.get("measurements", []):
				box.add_child(View.label(View.quantity_text(reading), "MonoLabel", true))
			for seen: Dictionary in step.report.get("observations", []):
				var line := View.observation_text(seen.kind, str(seen.vessel))
				if not line.is_empty(): box.add_child(View.label(line, "NoteLabel", true))
		shown += 1
		if shown >= 6: break
	var item := _claim()
	study_line.text = ""
	if not item.is_empty():
		var assessed: Dictionary = notebook.assess_claim(int(item.id))
		var stage := str(assessed.get("assessment", {}).get("stage", "Unobserved"))
		study_line.text = str(View.STAGES.get(stage, "")) + "\n" + str(item.statement)
	study_line.visible = not study_line.text.is_empty()
	StudyColumn.render_limits(study_limits, notebook, item)


# --- the bench and results ----------------------------------------------------

func refresh() -> void:
	if session == null or status == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, KEEP)
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	var bench := _bench()
	_render_weeks()
	_render_sources(bench)
	_sync_inputs()
	_render_results(bench)
	var snapshot := JSON.stringify(bench.get("batches"))
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	for _i in range(2): await get_tree().process_frame
	if is_instance_valid(_operations_scroll) and is_instance_valid(results):
		_operations_scroll.scroll_vertical = maxi(0, int(results.position.y) - 8)


func _line(parent: Control, text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var label := View.label(text, variation, true)
	label.name = node_name
	parent.add_child(label)


static func _cloth_in(bench: Dictionary, id: String) -> Dictionary:
	for cloth: Dictionary in bench.get("cloths", []):
		if str(cloth.id) == id: return cloth
	return {}


## The finishing a cloth's recipe has, by the button's words.
func _finish_name(bench: Dictionary, id: String) -> String:
	var dyed: Variant = _cloth_in(bench, id).get("dyeing")
	if dyed is Dictionary:
		for recipe: Dictionary in _limits().get("recipes", []):
			if str(recipe.id) == str(dyed.recipe) and recipe.get("soaping") is Dictionary:
				return tr(FINISHES[str(recipe.soaping.kind)][1])
	return tr(STEPS["soap"][1])


## What was done, then the balance reading and what was seen.
func _render_event(group: Control, bench: Dictionary, event: Dictionary, prefix: String) -> void:
	var kind := str(event.get("kind", ""))
	if not STEPS.has(kind): return
	var containers: Array = event.get("containers", [])
	var title: Array[String] = [_finish_name(bench, str(containers[0].id)) if kind == "soap" else tr(STEPS[kind][1])]
	if not containers.is_empty():
		title.append(View.dye_vessel(str(containers[0].id)))
	if kind in TEST_KINDS and containers.size() > 1:
		title.append(View.dye_vessel(str(containers[1].id)))
	var seen: Array = event.get("seen", [])
	for entry: Dictionary in seen:
		var tested: Variant = entry.get("view", {}).get("fastness")
		if tested is Dictionary and tested.get("weeks") != null:
			title.append(tr("dyeing_panel.weeks") % int(tested.weeks))
	_line(group, "　".join(PackedStringArray(title)), "MutedLabel", prefix + "Step")
	var balance: Variant = event.get("balance")
	if balance is Dictionary:
		_line(group, View.dye_vessel(str(balance.container.id)) + "　" + tr("elec_panel.reading.balance") % Readings._measure_text(balance, 1000.0, 2), "MonoLabel", prefix + "Balance")
	var number := 0
	for entry: Dictionary in seen:
		number += 1
		var view: Dictionary = entry.get("view", {})
		var name := View.dye_vessel(str(entry.id))
		if view.get("cloth") is Dictionary:
			var cloth: Dictionary = view.cloth
			var colour := View.dye_colour_line(cloth.get("shade"))
			if colour.is_empty():
				var mordant := str(cloth.mordant) if cloth.get("mordant") != null else ""
				_line(group, tr("dyeing_panel.result.pair") % [name, View.dye_cloth_state(str(cloth.get("fibre", "")), bool(cloth.get("oiled", false)), mordant, "")], "NoteLabel", prefix + "State")
			else:
				_line(group, colour, "", prefix + "Colour")
		elif view.get("liquor") is Dictionary:
			_line(group, View.dye_bath_line(name, view.liquor), "NoteLabel", prefix + "Bath")
		elif view.get("fastness") is Dictionary:
			var statement := 0
			for line: String in View.dye_fastness_lines(view.fastness):
				statement += 1
				_line(group, line, "", "%sFastness_%d" % [prefix, statement])


## The mordant reagent a paper used on a row with `mordant`.
func _reagent(code: String, mordant: String) -> String:
	match code:
		"aluminium_sulphate": return tr("dyeing_panel.name.aluminium_sulphate")
		"potash_alum": return tr("dyeing_panel.name.potash_alum")
		"alum_or_ferrous_sulphate": return tr("dyeing_panel.mordant.alum" if mordant == "alum" else "dyeing_panel.name.green_vitriol")
		"potash_alum_or_ferrous_sulphate_heptahydrate": return tr("dyeing_panel.name.potash_alum" if mordant == "alum" else "dyeing_panel.name.green_vitriol")
	return ""


## 「条件：…」 of one row: the dye material, how it was mordanted and with what,
## the amounts, the light and observer a colour was read under, the dye bath.
## A condition the paper does not state is left out.
func _conditions(study: Dictionary, row: Dictionary, colour: bool) -> String:
	var parts: Array[String] = []
	if MATERIALS.has(str(study.get("material", ""))): parts.append(tr(MATERIALS[str(study.material)]))
	var mordant := str(row.get("mordant", "none"))
	if mordant != "none":
		if METHODS.has(str(study.get("mordant_method", ""))): parts.append(tr(METHODS[str(study.mordant_method)]))
		var reagent := _reagent(str(study.get("mordant_reagent", "")), mordant)
		if not reagent.is_empty(): parts.append(reagent)
	if mordant != "none" and row.get("mordant_percent_owf") != null:
		parts.append(_number("dyeing_panel.input.mordant_percent", float(row.mordant_percent_owf)))
	if row.get("dye_percent_owf") != null:
		parts.append(_number("dyeing_panel.input.dye_percent", float(row.dye_percent_owf)))
	var illuminant := str(study.get("illuminant", ""))
	if colour and not illuminant.is_empty():
		var observer := int(study.get("observer_deg", 0))
		parts.append(tr("dyeing_panel.reference.illuminant_observer") % [illuminant, observer] if observer > 0 else illuminant)
	var ph: Variant = row.get("ph") if row.get("ph") != null else study.get("dye_bath_ph")
	if ph != null: parts.append(_number("dyeing_panel.reference.ph", float(ph)))
	if study.get("dye_temperature_c") != null:
		parts.append(_number("dyeing_panel.reference.temperature", float(study.dye_temperature_c)))
	return tr("dyeing_panel.reference.conditions") % tr("dyeing_panel.list_separator").join(PackedStringArray(parts))


func _render_colour(parent: Control, colour: Dictionary, prefix: String) -> void:
	var line := View.row(parent)
	line.add_theme_constant_override("separation", 6)
	var rgb: Variant = colour.get("srgb")
	if bool(colour.get("swatch", false)) and rgb is Array and rgb.size() == 3:
		var swatch := ColorRect.new()
		swatch.name = prefix + "Swatch"
		swatch.color = Color(float(rgb[0]), float(rgb[1]), float(rgb[2]))
		swatch.custom_minimum_size = Vector2(36, 16)
		swatch.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		line.add_child(swatch)
	var lab: Variant = colour.get("lab")
	var numbers: Array = lab if lab is Array else colour.get("lch", [])
	if numbers.size() != 3: return
	# A paper that gives L*, C* and h is shown as it gives them.
	var key := "dyeing_panel.reference.lab" if lab is Array else "dyeing_panel.reference.lch"
	var text := View.label(tr(key) % numbers.map(func(v: Variant): return Metallurgy._number_text(float(v))), "MonoLabel", true)
	text.name = prefix + "Values"
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	_line(parent, _conditions(colour.conditions, colour, true), "NoteLabel", prefix + "Conditions")


static func _grade_text(grade: Array) -> String:
	return str(int(grade[0])) if int(grade[0]) == int(grade[1]) else "%d-%d" % [int(grade[0]), int(grade[1])]


## One paper's grades of one dyeing, a line for each test with the standard as
## the paper names it.
func _render_grade(parent: Control, grade: Dictionary, prefix: String) -> void:
	_line(parent, _conditions(grade.conditions, grade, false), "NoteLabel", prefix + "Conditions")
	for test: String in ["light", "washing", "rubbing"]:
		var items: Array[String] = []
		for item: Dictionary in grade.get("items", []):
			if str(item.test) == test and GRADES.has(str(item.item)):
				items.append(tr("dyeing_panel.reference.grade") % [tr(GRADES[str(item.item)]), _grade_text(item.grade)])
		if items.is_empty(): continue
		var standards: Array[String] = []
		for standard: Dictionary in grade.conditions.get("standards", []):
			if str(standard.test) == test: standards.append(str(standard.name))
		var separator := tr("dyeing_panel.list_separator")
		var named := tr("dyeing_panel.reference.standards") % [tr(View.DYE_TESTS[test]), separator.join(PackedStringArray(standards))]
		_line(parent, named + "　" + separator.join(PackedStringArray(items)), "NoteLabel", prefix + test.capitalize())


static func _gap(parent: Control) -> void:
	var space := Control.new()
	space.custom_minimum_size = Vector2(0, 4)
	parent.add_child(space)


## A line with an author's name in it: drawn in the mono font, which has the
## accented Latin letters the body font lacks (the body font would stack the
## accent beside its letter).
func _names(label: Label) -> void:
	label.add_theme_font_override("font", get_theme_font("font", "MonoLabel"))


## The paper, with its DOI and licence address in the tooltip.
func _render_source(parent: Control, paper: Dictionary, prefix: String) -> void:
	var line := View.label(tr("dyeing_panel.reference.source") % [str(paper.get("attribution", "")), str(paper.get("licence", ""))], "NoteLabel", true)
	line.name = prefix + "Source"
	_names(line)
	line.tooltip_text = "doi:%s\n%s" % [str(paper.get("doi", "")), str(paper.get("licence_url", ""))]
	line.mouse_filter = Control.MOUSE_FILTER_PASS
	parent.add_child(line)


## 「参照の色（論文の条件）」 of a dyed cloth: its colours and grades, paper by
## paper; of a test piece, the grades of its test. False when there is
## nothing to say.
func _render_references(group: Control, bench: Dictionary, id: String, prefix: String) -> bool:
	var cloth := _cloth_in(bench, id)
	var references: Variant = cloth.get("references")
	if not references is Dictionary: return false
	var piece := str(cloth.get("tag", "")) == "piece"
	var colours: Array = [] if piece else references.get("colours", [])
	var grades: Array = references.get("grades", []).filter(func(g: Dictionary):
		return g.get("items", []).any(func(i: Dictionary): return GRADES.has(str(i.item))))
	if piece and grades.is_empty(): return false
	_gap(group)
	var box := View.column(group)
	box.name = prefix
	box.add_theme_constant_override("separation", 2)
	_line(box, tr("dyeing_panel.reference.title"), "", prefix + "Title")
	_line(box, View.dye_vessel(id) + "　" + _state_of(cloth), "MutedLabel", prefix + "Cloth")
	if not piece and not bool(references.get("colour_measured", false)):
		_line(box, tr("dyeing_panel.reference.none"), "NoteLabel", prefix + "None")
		var unoiled: Array = references.get("unoiled_papers", [])
		if not unoiled.is_empty():
			var papers := unoiled.map(func(p: Dictionary): return str(p.attribution))
			_line(box, tr("dyeing_panel.reference.unoiled") % tr("dyeing_panel.list_separator").join(PackedStringArray(papers)), "NoteLabel", prefix + "Unoiled")
			_names(box.find_child(prefix + "Unoiled", false, false))
	var studies: Array = []
	var papers := {}
	for row: Dictionary in colours + grades:
		var study := str(row.study)
		if not studies.has(study):
			studies.append(study)
			papers[study] = row.conditions.get("paper", {})
	var number := 0
	for study: String in studies:
		number += 1
		box.add_child(HSeparator.new())
		var at := "%sStudy%d_" % [prefix, number]
		var row_number := 0
		for colour: Dictionary in colours:
			if str(colour.study) != study: continue
			row_number += 1
			_render_colour(box, colour, "%sColour%d_" % [at, row_number])
		var coloured := row_number > 0
		row_number = 0
		for grade: Dictionary in grades:
			if str(grade.study) != study: continue
			# The grades set apart from the paper's colours above them.
			if row_number == 0 and coloured: _gap(box)
			row_number += 1
			_render_grade(box, grade, "%sGrade%d_" % [at, row_number])
		_render_source(box, papers[study], at)
	return true


## 「%s（第 %d 日）」 with the day the work's record was completed.
func _batch_heading(batch: Dictionary, own: Array, dates: Dictionary) -> String:
	var action := str(batch.get("action", ""))
	var work_name := tr("research_work.job.panel_name") % [tr("organic_panel.title"), SavedText.action_name(action)]
	var day := _day
	var index := int(batch.get("batch_index", -1))
	var count := int(batch.get("batch_count", 0))
	if index >= 0 and count > 0 and own.size() >= count:
		var record: Dictionary = own[own.size() - count + index]
		var span: Variant = dates.get("records", {}).get(str(int(record.metadata.id)))
		if span is Dictionary: day = int(span.completed_day)
	return tr("elec_panel.result_group") % [work_name, day]


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var batches: Array = bench.get("batches", [])
	if batches.is_empty(): return
	var own := _dyeing_records()
	var dates := _record_dates()
	var referenced := {}
	for index in mini(SHOWN_BATCHES, batches.size()):
		if index > 0: results.add_child(HSeparator.new())
		var group := View.column(results)
		group.name = "DyeBatch_%d" % index
		group.add_theme_constant_override("separation", 2)
		_line(group, _batch_heading(batches[index], own, dates), "NoteLabel", "DyeBatchHeading_%d" % index)
		var events: Array = batches[index].get("events", [])
		var last_test := -1
		for at in events.size():
			if str(events[at].get("kind", "")) in TEST_KINDS: last_test = at
		var cloths: Array = []
		for at in events.size():
			var event: Dictionary = events[at]
			_render_event(group, bench, event, "Dye%d_%d_" % [index, at + 1])
			# A test's words are the old books', not a measurement of this piece.
			if at == last_test:
				_line(group, tr("dyeing_panel.note.test_result"), "MutedLabel", "Dye%d_TestNote" % index)
			var containers: Array = event.get("containers", [])
			var shown := 1 if str(event.get("kind", "")) in TEST_KINDS else 0
			if containers.size() > shown: cloths.append(str(containers[shown].id))
		# Reference values once for each cloth, under its newest work.
		for id: String in cloths:
			if not referenced.has(id) and _render_references(group, bench, id, "Dye%d_Ref%d" % [index, referenced.size() + 1]):
				referenced[id] = true
