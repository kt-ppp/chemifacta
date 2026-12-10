extends PanelContainer
## RES3a: 「水の分析台」. Opened from the bench header's screen menu. The left
## column lists the water samples of the field (region 1, and the other
## regions once they are at the central laboratory) and takes one onto the bench;
## the right column holds the water on the bench, the analysis to start (the
## method and the aliquot) and the results. Every calculation runs in
## `WaterBenchSession` (`crates/chemifacta-godot/src/water_bench_session.rs`);
## a result shows its value with the uncertainty and the detection limit, and
## never the composition. The sentences are TODOs ("（仮）") for the coordinator
## (docs/process/RES3.md 6).

const View = preload("res://scripts/research_notebook.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const Remote = preload("res://scripts/remote_samples.gd")

const PANEL_WIDTH := 1100.0
const METHOD_KEYS := {
	"residue": "water_panel.method.residue",
	"chloride": "water_panel.method.chloride",
	"hardness": "water_panel.method.hardness",
	"sulfate": "water_panel.method.sulfate",
	"density": "water_panel.method.density",
	"hardness_permanent": "water_panel.method.hardness_permanent",
}
const REFUSALS := {
	"not_reported": "water_panel.refusal.not_reported",
	"already_received": "water_panel.refusal.already_received",
	"land": "water_panel.refusal.land",
	"aliquot_range": "water_panel.refusal.aliquot_range",
	"short": "water_panel.refusal.short",
	"full": "water_panel.refusal.full",
	"lot": "water_panel.refusal.lot",
}
const ResearchJobs = preload("res://scripts/research_jobs.gd")
const REFUSED := {
	"too_concentrated": "water_panel.result.refused.too_concentrated",
	"aliquot_range": "water_panel.result.refused.aliquot_range",
}
const FLAGS := {
	"much_soap": "water_panel.flag.much_soap",
	"solubility_loss": "water_panel.flag.solubility_loss",
}

var session: RefCounted
var status: Label
var sample_box: VBoxContainer
var lot_box: VBoxContainer
var result_box: VBoxContainer
var lot_option: OptionButton
var method_option: OptionButton
var aliquot: SpinBox
var estimate_label: Label
var _state: Dictionary = {}
var _items: Array = []


static func open(parent: Node, _origin: String = "lab") -> Control:
	if parent == null: return null
	var panel: Control = load("res://scripts/water_panel.gd").new()
	panel.theme = InstrumentTheme
	panel.name = "WaterPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


func close_panel() -> void:
	var owner_screen := get_parent().get_parent() if get_parent() != null else null
	if owner_screen != null and owner_screen.has_method("refresh"):
		owner_screen.refresh()
	if get_parent() != null:
		get_parent().queue_free()
	else:
		queue_free()


func _ready() -> void:
	theme = InstrumentTheme
	custom_minimum_size.x = PANEL_WIDTH
	session = NotebookWorkspace.ensure_water()
	if SandboxWorkspace.has_signal("changed"):
		SandboxWorkspace.changed.connect(refresh)
	_build_ui()
	refresh()


func today() -> int:
	return int(SandboxWorkspace.state().get("day", 0)) if SandboxWorkspace.active else 0


func _build_ui() -> void:
	var outer := View.column(self)
	outer.add_theme_constant_override("separation", 6)
	var header := View.row(outer)
	var title := View.label(tr("water_panel.title"), "PanelTitle")
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	View.button(header, tr("recovery_panel.ready.button"), close_panel).name = "CloseWaterPanel"
	status = View.label("", "DangerLabel", true)
	status.name = "WaterStatus"
	outer.add_child(status)
	var columns := View.row(outer)
	columns.size_flags_vertical = Control.SIZE_EXPAND_FILL
	columns.add_theme_constant_override("separation", 10)
	var left := View.panel(columns, tr("water_panel.samples.title"), 440)
	sample_box = View.column(View.scrollbox(left))
	sample_box.name = "WaterSamples"
	var right := View.panel(columns, tr("water_panel.bench.title"), 620)
	lot_box = View.column(right)
	lot_box.name = "WaterLots"
	lot_option = View.option(right, tr("water_panel.lot.choose"))
	lot_option.name = "WaterLotOption"
	method_option = View.option(right, tr("water_panel.method.choose"))
	method_option.name = "WaterMethodOption"
	method_option.item_selected.connect(func(_i): _sync_aliquot())
	right.add_child(View.label(tr("water_panel.aliquot.label"), "NoteLabel"))
	aliquot = SpinBox.new()
	aliquot.name = "WaterAliquot"
	aliquot.step = 1.0
	aliquot.custom_minimum_size.x = 120
	right.add_child(aliquot)
	aliquot.value_changed.connect(func(_v): _show_estimate())
	lot_option.item_selected.connect(func(_i): _show_estimate())
	estimate_label = View.label("", "MutedLabel", true)
	estimate_label.name = "WaterEstimate"
	right.add_child(estimate_label)
	View.button(right, tr("water_panel.analyze"), analyze).name = "WaterAnalyze"
	result_box = View.column(View.scrollbox(right))
	result_box.name = "WaterResults"


func _clear(box: Node) -> void:
	for child in box.get_children():
		box.remove_child(child)
		child.queue_free()


## The samples that can still be taken onto the bench: region 1's and the other
## regions' (reported ones), each with its place.
func sample_items() -> Array:
	var items: Array = []
	if RegionWorkspace.session != null:
		var here: Dictionary = RegionWorkspace.session.metallurgy_samples()
		for sample: Dictionary in here.get("samples", []):
			if bool(sample.get("land", true)) or not bool(sample.get("reported", false)): continue
			items.append({"kind": "survey", "region": 1, "survey_id": int(sample.id), "day": int(sample.day), "place": "center"})
	if SandboxWorkspace.active and SandboxWorkspace.session != null:
		var elsewhere: Dictionary = SandboxWorkspace.session.remote_water_samples()
		for sample: Dictionary in elsewhere.get("samples", []):
			if not bool(sample.get("reported", false)): continue
			items.append({"kind": "remote", "region": int(sample.region), "survey_id": int(sample.id), "day": int(sample.day), "place": str(sample.place), "arrive_day": int(sample.arrive_day)})
	return items


func refresh() -> void:
	if not is_inside_tree() or session == null: return
	var economy: Variant = SandboxWorkspace.session if SandboxWorkspace.active else null
	_state = session.state_with_work(economy, today()) if economy != null else session.state(today())
	_items = sample_items()
	_clear(sample_box)
	for item: Dictionary in _items:
		var row := View.column(sample_box)
		var line := tr("adv_panel.remote.sample") % [tr("water_panel.name.sample"), RegionWorkspace.region_name(int(item.region)), int(item.day), Remote.place_text(item)]
		row.add_child(View.label(line, "", true))
		var buttons := View.row(row)
		var take := View.button(buttons, tr("water_panel.receive"), take_sample.bind(item))
		take.name = "WaterReceive"
		take.disabled = str(item.place) != "center"
		if str(item.kind) == "remote" and str(item.place) == "station":
			View.button(buttons, Remote.ship_text(item), ship_sample.bind(item)).name = "WaterShip"
	if _items.is_empty():
		sample_box.add_child(View.label(tr("water_panel.samples.none"), "NoteLabel", true))
	_render_lots()


func _render_lots() -> void:
	var chosen: Variant = View.value(lot_option) if lot_option.item_count > 0 else null
	lot_option.clear()
	_clear(lot_box)
	_clear(result_box)
	for lot: Dictionary in _state.get("lots", []):
		var line := tr("water_panel.lot.line") % [int(lot.id), RegionWorkspace.region_name(int(lot.region)), int(lot.taken_day), int(round(float(lot.remaining_ml)))]
		lot_box.add_child(View.label(line, "", true))
		if bool(lot.get("coarse", false)):
			lot_box.add_child(View.label(tr("water_panel.lot.coarse"), "NoteLabel", true))
		View.add_option(lot_option, line, int(lot.id))
		for assay: Dictionary in lot.get("assays", []):
			result_box.add_child(View.label(assay_text(int(lot.id), assay), "", true))
			for flag in assay.get("flags", []):
				if FLAGS.has(str(flag)):
					result_box.add_child(View.label(tr(FLAGS[str(flag)]), "NoteLabel", true))
	if chosen != null: View.choose(lot_option, chosen)
	if method_option.item_count == 0:
		for m: Dictionary in _state.get("methods", []):
			View.add_option(method_option, tr(METHOD_KEYS[str(m.method)]), m)
		_sync_aliquot()
	for lot: Dictionary in _state.get("lots", []):
		if lot.has("temporary_hardness"):
			var t: Dictionary = lot.temporary_hardness
			result_box.add_child(View.label(tr("water_panel.hardness.temporary") % [number_text(float(t.value)), number_text(float(t.uncertainty)), str(t.unit)], "", true))
	_show_estimate()


func method_meta() -> Dictionary:
	var value: Variant = View.value(method_option)
	return value if value is Dictionary else {}


func _sync_aliquot() -> void:
	var meta := method_meta()
	if meta.is_empty(): return
	aliquot.min_value = float(meta.min_ml)
	aliquot.max_value = float(meta.max_ml)
	aliquot.editable = float(meta.max_ml) > float(meta.min_ml)
	aliquot.value = clampf(70.0, aliquot.min_value, aliquot.max_value)
	_show_estimate()


## 「見込み」: the day of the result and the cost of the materials, from the
## research queue's own estimate (nothing of the water's composition).
func _show_estimate() -> void:
	if estimate_label == null: return
	estimate_label.text = ""
	if not SandboxWorkspace.active or SandboxWorkspace.session == null: return
	if lot_option.item_count == 0 or method_option.item_count == 0: return
	var meta := method_meta()
	if meta.is_empty(): return
	var estimate: Dictionary = session.estimate(SandboxWorkspace.session, int(View.value(lot_option)), str(meta.method), aliquot.value, today())
	if estimate.get("ok", false):
		estimate_label.text = tr("water_panel.estimate.line") % [int(estimate.result_day), str(estimate.cost)]


## A number as the panel prints it: three significant digits.
static func number_text(value: float) -> String:
	if value == 0.0: return "0"
	var digits := maxi(0, 2 - int(floor(log(absf(value)) / log(10.0))))
	return String.num(value, digits)


func assay_text(lot: int, assay: Dictionary) -> String:
	var name := tr(METHOD_KEYS[str(assay.method)])
	var volume := number_text(float(assay.aliquot_ml))
	if not bool(assay.get("ready", false)):
		if assay.has("job"):
			var work: Dictionary = assay.get("work", {})
			if str(work.get("status", "")) == "running" and work.get("expected_day") != null:
				return tr("water_panel.result.working") % [lot, name, volume, int(work.expected_day)]
			return tr("water_panel.result.queued") % [lot, name, volume, ResearchJobs.wait_text(work.get("waiting"))]
		return tr("water_panel.result.pending") % [lot, name, volume, int(assay.ready_day)]
	if assay.has("refused"):
		return tr(REFUSED.get(str(assay.refused), "water_panel.result.refused.too_concentrated")) % [lot, name, volume]
	var unit := str(assay.unit)
	if assay.value == null:
		return tr("water_panel.result.below") % [lot, name, volume, number_text(float(assay.detection_limit)), unit]
	var text := tr("water_panel.result.value") % [lot, name, volume, number_text(float(assay.value)), number_text(float(assay.uncertainty)), unit]
	if assay.has("clark_degrees"):
		text += tr("water_panel.result.clark") % number_text(float(assay.clark_degrees))
	return text


func refusal_text(response: Dictionary) -> String:
	var code := str(response.get("error", {}).get("code", ""))
	var remote := Remote.refusal_text(response)
	if not remote.is_empty(): return remote
	if REFUSALS.has(code): return tr(REFUSALS[code])
	var research: String = ResearchJobs.refusal_text(response)
	return research if ResearchJobs.REFUSALS.has(code) else tr("water_panel.refusal.input")


func _report(response: Dictionary) -> void:
	status.text = "" if response.get("ok", false) else refusal_text(response)


func take_sample(item: Dictionary) -> Dictionary:
	var response: Dictionary
	if str(item.kind) == "survey":
		response = session.receive_survey_sample(RegionWorkspace.session, int(item.survey_id), today())
	else:
		response = session.receive_remote_sample(SandboxWorkspace.session, int(item.region), int(item.survey_id), today())
	_report(response)
	refresh()
	return response


func ship_sample(item: Dictionary) -> Dictionary:
	var response := Remote.ship(item)
	if not response.get("ok", false):
		status.text = refusal_text(response)
	else:
		status.text = ""
	if SandboxWorkspace.has_signal("changed"): SandboxWorkspace.changed.emit()
	refresh()
	return response


func analyze() -> Dictionary:
	var lot: Variant = View.value(lot_option) if lot_option.item_count > 0 else null
	if lot == null:
		status.text = tr("water_panel.refusal.lot")
		return {"ok": false}
	var meta := method_meta()
	if not SandboxWorkspace.active or SandboxWorkspace.session == null:
		status.text = tr("water_panel.refusal.laboratory")
		return {"ok": false}
	var response: Dictionary = session.analyze(SandboxWorkspace.session, int(lot), str(meta.method), aliquot.value, today())
	if response.get("ok", false):
		SandboxWorkspace.research_after()
		if SandboxWorkspace.has_signal("changed"): SandboxWorkspace.changed.emit()
	_report(response)
	refresh()
	return response
