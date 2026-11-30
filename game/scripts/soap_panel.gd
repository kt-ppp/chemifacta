extends PanelContainer
## FAT1c 「油脂の実験」 (docs/design/fat1c-screens.md): raw materials and
## container weighing + draft (left), causticizing, saponification, salting
## out, taking out, Clark's hard-water test, titrations, observation and
## weighing + results/notes (centre), and research notebook (right).
## The native SoapSession owns the bench and chemistry; every operation goes
## into one draft and is requested as research work (RT1).
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const KEY := "soap"
const HOME_REGION := 1
const STOCK_ORDER := [
	"soap-tallow",
	"soap-olive-oil",
	"soap-coconut-oil",
	"soap-soda-ash",
	"soap-slaked-lime",
	"soap-salt",
	"soap-water",
	"soap-hard-water",
	"soap-magnesia-water",
	"soap-soap-test",
]
const STOCKS := {
	"soap-tallow": "soap_panel.name.tallow",
	"soap-olive-oil": "soap_panel.name.olive_oil",
	"soap-coconut-oil": "soap_panel.name.coconut_oil",
	"soap-soda-ash": "ceramics_panel.name.soda_ash",
	"soap-slaked-lime": "ceramics_panel.name.slaked_lime",
	"soap-salt": "soap_panel.name.salt",
	"soap-water": "ceramics_panel.name.water",
	"soap-hard-water": "soap_panel.name.hard_water",
	"soap-magnesia-water": "soap_panel.name.magnesia_water",
	"soap-soap-test": "soap_panel.name.soap_test",
}
const WAREHOUSE_MATERIALS := [
	"material.tallow",
	"material.olive_oil",
	"material.coconut_oil",
	"material.soda_ash",
	"material.slaked_lime",
	"species.legacy_020",
	"material.water",
]
const MATERIALS := {
	"material.tallow": "soap_panel.name.tallow",
	"material.olive_oil": "soap_panel.name.olive_oil",
	"material.coconut_oil": "soap_panel.name.coconut_oil",
	"material.soda_ash": "ceramics_panel.name.soda_ash",
	"material.slaked_lime": "ceramics_panel.name.slaked_lime",
	"species.legacy_020": "soap_panel.name.salt",
	"material.water": "ceramics_panel.name.water",
	"material.caustic_lye": "soap_panel.name.lye",
	"material.lime_mud": "soap_panel.name.mud",
	"material.soap": "soap_panel.name.soap",
	"material.spent_lye": "soap_panel.name.spent",
	"material.soap_solution": "soap_panel.name.solution",
}
const TAG_NAMES := {
	"pot": "soap_panel.into.pot",
	"lye": "soap_panel.name.lye",
	"mud": "soap_panel.name.mud",
	"kettle": "soap_panel.into.kettle",
	"soap": "soap_panel.name.soap",
	"spent": "soap_panel.name.spent",
	"bottle": "soap_panel.into.bottle",
	"solution": "soap_panel.name.solution",
	"received": "metallurgy_panel.name.weighed",
}
const INTO_CONTAINERS := [
	["soap_panel.into.pot", "pot"],
	["soap_panel.into.kettle", "kettle"],
	["soap_panel.into.bottle", "bottle"],
]
const TITRATE_METHODS := [
	["soap_panel.method.saponification", "saponification"],
	["soap_panel.method.acid", "acid"],
	["soap_panel.method.free_alkali", "free_alkali"],
]
const REFUSALS := {
	"short": "soap_panel.refusal.short",
	"causticize_temperature": "soap_panel.refusal.causticize_temperature",
	"lye_too_strong": "soap_panel.refusal.lye_too_strong",
	"lye_unsolved": "soap_panel.refusal.lye_unsolved",
	"not_causticizing_charge": "soap_panel.refusal.not_causticizing_charge",
	"no_water": "soap_panel.refusal.no_water",
	"kettle_temperature": "soap_panel.refusal.kettle_temperature",
	"not_salt": "soap_panel.refusal.not_salt",
	"nothing_to_salt_out": "soap_panel.refusal.nothing_to_salt_out",
	"no_soap": "soap_panel.refusal.no_soap",
	"bottle_measure": "soap_panel.refusal.bottle_measure",
	"not_soap_solution": "soap_panel.refusal.not_soap_solution",
	"sample_measure": "soap_panel.refusal.sample_measure",
	"time": "soap_panel.refusal.time",
	"unsupported": "soap_panel.refusal.unsupported",
	"occupied": "soap_panel.refusal.occupied",
	"unknown_method": "soap_panel.refusal.unknown_method",
	"input": "metallurgy_panel.refusal.input",
}
const SOAP_NOTES := [
	"soap_panel.note.saponify",
	"soap_panel.note.causticize",
	"soap_panel.note.salt_out",
	"soap_panel.note.hardness",
	"soap_panel.note.clark",
	"soap_panel.note.fats",
]
const STEPS := {
	"weigh": ["weigh", "metallurgy_panel.assay.weigh"],
	"causticize": ["causticize", "soap_panel.causticize"],
	"saponify": ["saponify", "soap_panel.saponify"],
	"salt_out": ["salt_out", "soap_panel.salt_out"],
	"take_out": ["take_out", "soap_panel.take_out"],
	"dose": ["dose", "soap_panel.dose"],
	"titrate": ["titrate", "soap_panel.titrate"],
	"observe": ["observe", "ceramics_panel.observe"],
	"weigh_lot": ["weigh", "metallurgy_panel.assay.weigh"],
}
const MAIN_STEPS := ["causticize", "saponify", "salt_out", "dose", "titrate"]
const PRODUCING_STEPS := ["weigh", "causticize", "saponify", "salt_out", "take_out"]
const KEEP := ["CloseSoapPanel"]

var session: RefCounted
var status: Label
# 左：試料と配合
var source_choice: OptionButton
var source_items: Array = []
var weigh_grams: SpinBox
var into_container: OptionButton
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
# 中：操作
var causticize_temperature: SpinBox
var causticize_stir: SpinBox
var saponify_temperature: SpinBox
var saponify_hold: SpinBox
var salt_grams: SpinBox
var salt_rest: SpinBox
var dose_ml: SpinBox
var titrate_method: OptionButton
var titrate_grams: SpinBox
var pending_line: Label
var results: VBoxContainer
# 右：研究ノート
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton
var records: VBoxContainer
var study_line: Label
var study_limits: Label
var _working := false
var _preparing: Label
var _operations_scroll: ScrollContainer
var _left_scroll: ScrollContainer
var _shown_results := ""
var _estimated := {}
var _estimating := {}
var _day := 0
var _pending_text := ""
var _known_lots := {}
var _source_dirty := false


static func open(parent: Node, _context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "SoapPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == KEY and REFUSALS.has(code):
		var text := str(TranslationServer.translate(REFUSALS[code]))
		if code == "causticize_temperature":
			return text % [int(error.get("low_c", 15)), int(error.get("high_c", 100))]
		return text
	return Work.ResearchJobs.refusal_text(response)


static func lot_name(id: String, tag: String, material: Variant) -> String:
	if STOCKS.has(id): return str(TranslationServer.translate(STOCKS[id]))
	if TAG_NAMES.has(tag): return str(TranslationServer.translate(TAG_NAMES[tag]))
	var key := str(MATERIALS.get(str(material), ""))
	if not key.is_empty(): return str(TranslationServer.translate(key))
	return Metallurgy.lot_name("", material)


func _ready() -> void:
	session = NotebookWorkspace.ensure_soap()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("soap_panel.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseSoapPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	_build_samples(_column(body, 350, "SoapSamplesScroll"))
	_build_operations(_column(body, 440, "SoapOperationsScroll"))
	_build_notebook(_column(body, 320, "SoapNotebookScroll"))
	status = View.label("", "NoteLabel", true)
	status.name = "SoapStatus"
	shell.add_child(status)
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _column(parent: Node, width: int, node_name: String) -> VBoxContainer:
	var scroll := View.scrollbox(parent)
	scroll.name = node_name
	scroll.custom_minimum_size.x = width
	if node_name == "SoapNotebookScroll": scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if node_name == "SoapOperationsScroll": _operations_scroll = scroll
	if node_name == "SoapSamplesScroll": _left_scroll = scroll
	var content := View.column(scroll)
	content.add_theme_constant_override("separation", 6)
	return content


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
	var render := func(value: float): text.text = _filled(key, value)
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


func _build_samples(left: VBoxContainer) -> void:
	left.add_child(View.label(tr("ceramics_panel.column.samples"), "SectionTitle"))
	left.add_child(View.label(tr("soap_panel.samples"), "NoteLabel"))
	source_choice = OptionButton.new()
	source_choice.name = "SoapSources"
	source_choice.fit_to_longest_item = false
	source_choice.clip_text = true
	source_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	source_choice.custom_minimum_size = Vector2(100, 28)
	source_choice.item_selected.connect(func(_index: int): _source_chosen())
	left.add_child(source_choice)
	weigh_grams = _number(left, "soap_panel.weigh_amount", 0.01, 2000, 0.01, 100, "SoapWeighGrams")
	left.add_child(View.label(tr("soap_panel.into"), "NoteLabel"))
	into_container = _choice(left, INTO_CONTAINERS, "SoapIntoContainer")
	View.button(left, tr("metallurgy_panel.assay.weigh"), func(): weigh_into()).name = "WeighInto"
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = VBoxContainer.new()
	draft_rows.name = "SoapDraft"
	draft_rows.add_theme_constant_override("separation", 2)
	left.add_child(draft_rows)
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "SoapDraftEstimate"
	left.add_child(draft_estimate)
	var actions := View.row(left)
	actions.name = "DraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "DraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "DraftClear"


func _build_operations(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.column.operations"), "SectionTitle"))
	causticize_temperature = _number(center, "metallurgy_panel.crucible.temperature", 0, 150, 5, 25, "CausticizeTemperature")
	causticize_stir = _number(center, "soap_panel.stir_minutes", 0, 1440, 5, 60, "CausticizeStir")
	View.button(center, tr("soap_panel.causticize"), func():
		_add_making({"kind": "causticize", "temperature_c": causticize_temperature.value, "stir_minutes": causticize_stir.value})).name = "Causticize"
	center.add_child(HSeparator.new())
	saponify_temperature = _number(center, "metallurgy_panel.crucible.temperature", 0, 150, 5, 100, "SaponifyTemperature")
	saponify_hold = _number(center, "metallurgy_panel.crucible.hold", 0, 4320, 10, 120, "SaponifyHold")
	View.button(center, tr("soap_panel.saponify"), func():
		_add_making({"kind": "saponify", "temperature_c": saponify_temperature.value, "hold_minutes": saponify_hold.value})).name = "Saponify"
	center.add_child(HSeparator.new())
	salt_grams = _number(center, "soap_panel.salt_grams", 0.1, 500, 0.1, 30, "SaltOutGrams")
	salt_rest = _number(center, "soap_panel.rest_minutes", 0, 4320, 10, 1440, "SaltOutRest")
	var salting := View.row(center)
	View.button(salting, tr("soap_panel.salt_out"), func():
		_add_making({"kind": "salt_out", "grams": salt_grams.value, "rest_minutes": salt_rest.value})).name = "SaltOut"
	View.button(salting, tr("soap_panel.take_out"), func():
		_add_making({"kind": "take_out"})).name = "TakeOut"
	center.add_child(HSeparator.new())
	dose_ml = _number(center, "soap_panel.dose_ml", 0.05, 100, 0.05, 1.0, "DoseMl")
	View.button(center, tr("soap_panel.dose"), func():
		add_step({"kind": "dose", "millilitres": dose_ml.value})).name = "DoseSoap"
	center.add_child(HSeparator.new())
	titrate_method = _choice(center, TITRATE_METHODS, "SoapTitrateMethod")
	titrate_grams = _number(center, "soap_panel.sample_grams", 0.1, 10, 0.1, 2.0, "TitrateGrams")
	View.button(center, tr("soap_panel.titrate"), func(): _queue_titrate()).name = "Titrate"
	center.add_child(HSeparator.new())
	var looking := View.row(center)
	View.button(looking, tr("ceramics_panel.observe"), func(): _queue_lot_step("observe")).name = "ObserveSoap"
	View.button(looking, tr("metallurgy_panel.assay.weigh"), func(): _queue_lot_step("weigh_lot")).name = "WeighSoap"
	center.add_child(HSeparator.new())
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "SoapPending"
	center.add_child(pending_line)
	results = VBoxContainer.new()
	results.name = "SoapResults"
	results.add_theme_constant_override("separation", 2)
	center.add_child(results)


func _build_notebook(right: VBoxContainer) -> void:
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	claim = LineEdit.new()
	claim.name = "SoapClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "SoapAddClaim"
	predicted_label = View.label("", "NoteLabel", true)
	right.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = "SoapPredicted"
	predicted.min_value = 0
	predicted.max_value = 400
	predicted.step = 0.1
	predicted.suffix = "mg KOH/g"
	predicted.value = 195.0
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(_v: float): _render_prediction_label())
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "SoapTolerance"
	tolerance.min_value = 0.1
	tolerance.max_value = 100
	tolerance.step = 0.1
	tolerance.suffix = "mg KOH/g"
	tolerance.value = 5.0
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "SoapPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "SoapEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "SoapEvidence"
	study_line = View.label("", "", true)
	study_line.name = "SoapStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "SoapLimits")
	right.add_child(HSeparator.new())
	records = VBoxContainer.new()
	records.name = "SoapRecords"
	records.add_theme_constant_override("separation", 6)
	right.add_child(records)
	_render_prediction_label()


func _render_prediction_label() -> void:
	if predicted_label == null or predicted == null: return
	predicted_label.text = tr("soap_panel.predict_sv") % ("%.1f" % predicted.value)


# --- sources & weighing -------------------------------------------------------

func _bench() -> Dictionary:
	var bench: Variant = session.get_state().get("bench")
	return bench if bench is Dictionary else {}


func _items() -> Array:
	var items: Array = []
	var lots: Array = _bench().get("lots", [])
	var by_id := {}
	for lot: Dictionary in lots: by_id[str(lot.id)] = lot
	for id: String in STOCK_ORDER:
		if not by_id.has(id): continue
		var lot: Dictionary = by_id[id]
		var name := lot_name(id, str(lot.tag), lot.get("material"))
		items.append({"kind": "bench", "id": id, "tag": str(lot.tag), "name": name, "text": _item_text(id, str(lot.tag), name, float(lot.get("kg", 0.0)))})
	for lot: Dictionary in lots:
		var id := str(lot.id)
		if id in STOCK_ORDER: continue
		var tag := str(lot.tag)
		var name := lot_name(id, tag, lot.get("material"))
		items.append({"kind": "bench", "id": id, "tag": tag, "name": name, "text": _item_text(id, tag, name, float(lot.get("kg", 0.0)))})
	var world: Variant = RegionWorkspace.session
	if SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		var stored: Dictionary = SandboxWorkspace.session.warehouse_lots_in(world, HOME_REGION)
		for lot: Dictionary in stored.get("lots", []):
			if not str(lot.get("material")) in WAREHOUSE_MATERIALS: continue
			var name := Metallurgy.warehouse_lot_name(lot)
			items.append({"kind": "warehouse", "key": str(lot.key), "name": name, "kg": float(lot.kg),
				"text": tr("metallurgy_panel.sample_warehouse") % [name, Metallurgy._kg_text(float(lot.kg))]})
	return items


static func _item_text(id: String, tag: String, name: String, kg: float) -> String:
	var shown := Metallurgy._mass_g(kg)
	if STOCKS.has(id): return str(TranslationServer.translate("metallurgy_panel.item_standard")) % [name, shown]
	if tag == "received": return str(TranslationServer.translate("metallurgy_panel.item_received")) % [name, shown]
	return str(TranslationServer.translate("metallurgy_panel.item_lot")) % [name, shown]


func _render_sources() -> void:
	var items := _items()
	var fresh_product := ""
	var now_ids := {}
	for item: Dictionary in items:
		if str(item.kind) != "bench": continue
		var id := str(item.id)
		now_ids[id] = true
		if not _known_lots.is_empty() and not _known_lots.has(id) and str(item.get("tag", "")) in ["soap", "lye"]:
			fresh_product = id
	_known_lots = now_ids
	if JSON.stringify(items) != JSON.stringify(source_items):
		var chosen: Variant = View.value(source_choice) if source_choice.item_count > 0 else null
		source_items = items
		source_choice.clear()
		for item: Dictionary in items:
			View.add_option(source_choice, str(item.text), JSON.stringify([item.kind, item.get("id", item.get("key", ""))]))
		if chosen != null: View.choose(source_choice, chosen)
	if not fresh_product.is_empty():
		View.choose(source_choice, JSON.stringify(["bench", fresh_product]))
		_source_dirty = false
	source_choice.tooltip_text = source_choice.get_item_text(source_choice.selected) if source_choice.selected >= 0 else ""


func _item() -> Dictionary:
	if source_choice.selected < 0 or source_choice.selected >= source_items.size(): return {}
	return source_items[source_choice.selected]


func _source_chosen() -> void:
	_source_dirty = true
	source_choice.tooltip_text = source_choice.get_item_text(source_choice.selected) if source_choice.selected >= 0 else ""
	if status != null and status.text != _pending_text: status.text = ""


func _selected_bench_lot(grams: float = 0.0) -> Dictionary:
	var item := _item()
	if item.is_empty(): return {"ok": false, "error": {"kind": KEY, "code": "short"}}
	if str(item.kind) == "bench": return {"ok": true, "lot": str(item.id), "name": str(item.name)}
	var received: Dictionary = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, HOME_REGION, str(item.key), grams)
	_after_immediate(received)
	if not received.get("ok", false): return received
	_render_sources()
	View.choose(source_choice, JSON.stringify(["bench", str(received.lot)]))
	return {"ok": true, "lot": str(received.lot), "name": str(item.name)}


func weigh_into() -> Dictionary:
	var source := _selected_bench_lot(weigh_grams.value)
	if not source.get("ok", false):
		status.text = refusal_text(source)
		return source
	_add_making({
		"kind": "weigh",
		"from": str(source.lot),
		"into": str(View.value(into_container)),
		"grams": weigh_grams.value,
		"name": str(source.name),
	})
	return {"ok": true, "draft": true}


func _draft_has_making() -> bool:
	for step: Dictionary in draft:
		if str(step.kind) in PRODUCING_STEPS: return true
	return false


func _queue_titrate() -> Dictionary:
	var method_key := str(View.value(titrate_method))
	if _draft_has_making() and not _source_dirty:
		add_step({"kind": "titrate", "grams": titrate_grams.value, "method": method_key})
		return {"ok": true, "draft": true}
	var source := _selected_bench_lot(titrate_grams.value)
	if not source.get("ok", false):
		status.text = refusal_text(source)
		return source
	add_step({"kind": "titrate", "lot": str(source.lot), "grams": titrate_grams.value, "method": method_key, "name": str(source.name)})
	return {"ok": true, "draft": true}


func _queue_lot_step(kind: String) -> Dictionary:
	if _draft_has_making() and not _source_dirty:
		add_step({"kind": kind})
		return {"ok": true, "draft": true}
	var source := _selected_bench_lot(10.0)
	if not source.get("ok", false):
		status.text = refusal_text(source)
		return source
	add_step({"kind": kind, "lot": str(source.lot), "name": str(source.name)})
	return {"ok": true, "draft": true}


# --- the draft ---------------------------------------------------------------

func _add_making(step: Dictionary) -> void:
	_source_dirty = false
	add_step(step)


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
	_source_dirty = false
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate(true)
		copy.erase("name")
		steps.append(copy)
	return steps


static func draft_action(steps: Array) -> String:
	for step: Dictionary in steps:
		if str(step.kind) in MAIN_STEPS: return str(STEPS[str(step.kind)][0])
	return str(STEPS[str(steps[0].kind)][0]) if not steps.is_empty() else "weigh"


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("DraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_source_dirty = false
		_render_draft()
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var parts: Array[String] = [tr(str(STEPS[kind][1]))]
	match kind:
		"weigh":
			var target_name := tr("soap_panel.into." + str(step.into))
			parts.append(str(step.get("name", "")) + " " + (tr("soap_panel.grams") % Metallurgy._number_text(float(step.grams))) + " → " + target_name)
		"causticize":
			parts.append(tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c))))
			parts.append(tr("soap_panel.stir_minutes") % int(round(float(step.stir_minutes))))
		"saponify":
			parts.append(tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c))))
			parts.append(tr("metallurgy_panel.crucible.hold") % int(round(float(step.hold_minutes))))
		"salt_out":
			parts.append(tr("soap_panel.salt_grams") % Metallurgy._number_text(float(step.grams)))
			parts.append(tr("soap_panel.rest_minutes") % int(round(float(step.rest_minutes))))
		"dose":
			parts.append(tr("soap_panel.dose_ml") % Metallurgy._number_text(float(step.millilitres)))
		"titrate":
			if not str(step.get("name", "")).is_empty(): parts.append(str(step.name))
			parts.append(tr("soap_panel.method." + str(step.method)))
			parts.append(tr("soap_panel.sample_grams") % Metallurgy._number_text(float(step.grams)))
		"observe", "weigh_lot":
			if not str(step.get("name", "")).is_empty(): parts.append(str(step.name))
	return "　".join(PackedStringArray(parts))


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


func _after_immediate(response: Dictionary) -> void:
	_estimated.clear()
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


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


func predict() -> Dictionary:
	var item := _claim()
	if item.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.prediction_dialog.error")))
	var predictions: Array = []
	for registered: Dictionary in item.get("predictions", {}).values():
		predictions.append(registered.prediction)
	var statement := SavedText.soap_prediction_sv(predicted.value)
	var expected := View.quantity(predicted.value, "MilligramKohPerGram", 0, tolerance.value)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions), "statement": statement, "expected": {"Measurement": expected}}))


static func record_is_soap(record: Dictionary) -> bool:
	var method := str(record.metadata.get("method", ""))
	var panel_name := SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""})
	if method.begins_with(panel_name) or method == SavedText.SOAP_HARDNESS:
		return true
	for template: String in [SavedText.SOAP_CAUSTICIZE, SavedText.SOAP_SAPONIFY, SavedText.SOAP_SALT_OUT, SavedText.SOAP_TITRATE]:
		if method.begins_with(template.split("{")[0]):
			return true
	return false


func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		if not record_is_soap(record): continue
		var sv_found: Dictionary = {}
		var hardness_found: Dictionary = {}
		for step_index in range(record.steps.size() - 1, -1, -1):
			var step: Dictionary = record.steps[step_index]
			var operation: Variant = step.operation
			if not operation is Dictionary: continue
			var source := {"record": record.metadata.id, "step": step_index}
			if sv_found.is_empty() and operation.has("TitrateLot"):
				var measured: Array = step.report.get("measurements", [])
				for m_idx in measured.size():
					if str(measured[m_idx].get("instrument", "")) == "soap-saponification-value":
						sv_found = {"source": source.merged({"datum": {"Measurement": m_idx}}), "rationale": SavedText.SOAP_RATIONALE_SV}
						break
			if hardness_found.is_empty() and operation.has("DoseSoapSolution") and not step.report.get("observations", []).is_empty():
				hardness_found = {"source": source.merged({"datum": {"Observation": 0}}), "rationale": SavedText.SOAP_RATIONALE_HARDNESS}
		if not sv_found.is_empty(): return sv_found
		if not hardness_found.is_empty(): return hardness_found
	return {}


func link_evidence() -> Dictionary:
	var item := _claim()
	var source := evidence_source()
	if item.is_empty() or source.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error")))
	var evidence: Array = item.get("evidence", {}).values()
	var first: Variant = null
	for linked: Dictionary in evidence:
		if first == null or int(linked.id) < int(first): first = int(linked.id)
	var latest: Variant = null
	for registered: Dictionary in item.get("predictions", {}).values():
		if latest == null or int(registered.prediction.id) > int(latest): latest = int(registered.prediction.id)
	var chosen: Variant = "Observation"
	match str(View.value(role)):
		"validation":
			if first == null or latest == null: return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_2")))
			chosen = {"Validation": {"prediction": latest, "baseline": first, "control": null}}
		"reproduction":
			if first == null: return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.link_selected_evidence.error_3")))
			chosen = {"Reproduction": {"baseline": StudyColumn.reproduction_baseline(NotebookWorkspace.notebook, item)}}
	return _notebook_result(NotebookWorkspace.notebook.link_evidence(int(item.id), {
		"id": NotebookWorkspace.next_id(evidence), "source": source.source, "stance": "Supports",
		"rationale": source.rationale, "role": chosen}))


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
		if not record_is_soap(record): continue
		var id := int(record.metadata.id)
		var line := View.label(SavedText.display(str(record.metadata.method)), "", true)
		line.name = "SoapRecord_%d" % id
		records.add_child(line)
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			var when := View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel")
			when.name = "SoapRecordDates_%d" % id
			records.add_child(when)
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


# --- the bench ----------------------------------------------------------------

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
	_render_sources()
	var bench := _bench()
	_render_results(bench)
	var snapshot := JSON.stringify([bench.get("seen"), bench.get("hardness"), bench.get("titration"), bench.get("weighed")])
	if snapshot != _shown_results and not _shown_results.is_empty():
		_scroll_to_results.call_deferred()
	_shown_results = snapshot
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	for index in range(2): await get_tree().process_frame
	if is_instance_valid(_operations_scroll):
		_operations_scroll.scroll_vertical = int(_operations_scroll.get_v_scroll_bar().max_value)


func _result(text: String, variation: String, node_name: String) -> void:
	if text.is_empty(): return
	var line := View.label(text, variation, true)
	line.name = node_name
	results.add_child(line)


func _render_results(bench: Dictionary) -> void:
	View.clear(results)
	var seen: Variant = bench.get("seen")
	if seen is Dictionary and seen.get("kind") is Dictionary and seen.kind.get("Soap") is Dictionary:
		var name := lot_name(str(seen.id), str(seen.tag), null)
		_result(View.soap_observation_text(name, seen.kind.Soap), "NoteLabel", "SoapObservation")
	var hardness: Variant = bench.get("hardness")
	if hardness is Dictionary:
		var lather_map := {"none": "None", "breaks": "Breaks", "persists": "Persists"}
		var lather_enum := str(lather_map.get(str(hardness.get("lather", "none")), "None"))
		_result(View.soap_observation_text(tr("soap_panel.into.bottle"), {"Lather": {"lather": lather_enum, "curd": bool(hardness.get("curd", false))}}), "NoteLabel", "SoapHardnessObs")
		if hardness.get("clark_degrees") != null:
			_result(tr("soap_panel.reading.clark") % ("%.1f" % float(hardness.clark_degrees)), "MonoLabel", "SoapHardnessClark")
		_result(tr("soap_panel.reading.burette") % ("%.2f" % float(hardness.get("total_ml", 0.0))), "MonoLabel", "SoapHardnessBurette")
	var titration: Variant = bench.get("titration")
	if titration is Dictionary:
		var sample := lot_name(str(titration.get("lot", "")), str(titration.get("tag", "")), null)
		if bool(titration.get("at_once", false)) and titration.get("kind") is Dictionary and titration.kind.get("Soap") is Dictionary:
			_result(View.soap_observation_text(sample, titration.kind.Soap), "NoteLabel", "SoapTitrationObs")
		else:
			if titration.get("sv") is Dictionary:
				_result(tr("soap_panel.reading.sv") % ("%.1f" % float(titration.sv.value)), "MonoLabel", "SoapTitrationSV")
			if titration.get("av") is Dictionary:
				_result(tr("soap_panel.reading.av") % ("%.1f" % float(titration.av.value)), "MonoLabel", "SoapTitrationAV")
			if titration.get("free_alkali") is Dictionary:
				_result(tr("soap_panel.reading.free_alkali") % ("%.2f" % (float(titration.free_alkali.value) * 100.0)), "MonoLabel", "SoapTitrationFreeAlkali")
		if titration.get("burette") is Dictionary:
			_result(tr("soap_panel.reading.burette") % ("%.2f" % (float(titration.burette.value) * 1e6)), "MonoLabel", "SoapTitrationBurette")
		if titration.get("blank") is Dictionary:
			_result(tr("soap_panel.reading.burette") % ("%.2f" % (float(titration.blank.value) * 1e6)), "MonoLabel", "SoapTitrationBlank")
		if titration.get("balance") is Dictionary:
			_result(tr("soap_panel.reading.balance") % Metallurgy._grams(titration.balance), "MonoLabel", "SoapTitrationBalance")
	var weighed: Variant = bench.get("weighed")
	if weighed is Dictionary and weighed.get("reading") is Dictionary:
		_result(tr("soap_panel.reading.balance") % Metallurgy._grams(weighed.reading), "MonoLabel", "SoapWeighed")
	for key: String in SOAP_NOTES:
		results.add_child(View.label(tr(key), "MutedLabel", true))
