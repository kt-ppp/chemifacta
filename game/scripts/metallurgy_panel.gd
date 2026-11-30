extends PanelContainer
## MET1c 「冶金の実験」 (docs/design/met1c-screens.md): samples and their
## conditions (left), the crucible furnace, the retort and the iron assay
## (centre), the research notebook (right). The native MetallurgySession owns
## the bench and its chemistry; experiments are requested as research work
## (RT1: the panel stays as it was until the result arrives). Receiving a
## sample and calculating the iron fraction from recorded weighings are
## immediate. This panel only words the codes and numbers it gets back.
## MET1c-2 (追加 2): every operation can go into one draft (the weighing
## always does; the furnace and the retort do when a draft is open) and is
## requested as one work; 「器具を洗う」; the samples' amounts; what is seen
## of the products; the notebook column's prediction and evidence; the
## estimates are worked out off the main thread (UI3).
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const KEY := "metallurgy"
## The region whose warehouse the central laboratory draws from.
const HOME_REGION := 1
## Refusal codes of the bench -> catalog keys (met1c-screens.md 断るとき).
## Codes without a designed sentence show the common input sentence (TODO).
const REFUSALS := {
	"retort_range": "metallurgy_panel.refusal.retort_range",
	"temperature_range": "metallurgy_panel.refusal.temperature_range",
	"acid_short": "metallurgy_panel.refusal.acid_short",
	"ignition_cool": "metallurgy_panel.refusal.ignition_cool",
	"unwashed": "metallurgy_panel.refusal.unwashed",
	"sample_short": "metallurgy_panel.refusal.sample_short",
	"not_reported": "metallurgy_panel.refusal.not_reported",
	"already_received": "metallurgy_panel.refusal.already_received",
	"water": "metallurgy_panel.refusal.water",
	"unsupported": "metallurgy_panel.refusal.unsupported",
	"coal_outside": "metallurgy_panel.refusal.coal_outside",
	"prediction_outside": "metallurgy_panel.refusal.prediction_outside",
	"element_balance": "metallurgy_panel.refusal.element_balance",
	"no_pilot": "metallurgy_panel.refusal.no_pilot",
	"inconsistent": "metallurgy_panel.refusal.inconsistent",
	"wood": "metallurgy_panel.refusal.wood",
	# MET1c-2.
	"glassware": "metallurgy_panel.refusal.glassware",
	"order": "metallurgy_panel.refusal.order",
	"ammonia_short": "metallurgy_panel.refusal.ammonia_short",
	"input": "metallurgy_panel.refusal.input",
	# MET1d-1 (MET1c's leftover): the wash water ran out.
	"water_short": "metallurgy_panel.refusal.water_short",
}
## Ledger material records -> lot names (met1c-screens.md ロットと材料の名前).
const MATERIALS := {
	"material.coal": "metallurgy_panel.name.coal",
	"material.hematite_ore": "metallurgy_panel.name.ore",
	"material.pyrite_ore": "metallurgy_panel.name.pyrite_ore",
	"material.limestone_ore": "metallurgy_panel.name.limestone_ore",
	# CER1d: the washed sand of a sand pit (the warehouse's 「砂」).
	"material.river_sand": "works.item.sand",
	"material.pyrite_cinder": "metallurgy_panel.name.cinder",
	"material.field_sample": "metallurgy_panel.name.field_sample",
	"material.charcoal": "metallurgy_panel.name.charcoal",
	"material.coke": "metallurgy_panel.name.coke",
	"material.char": "metallurgy_panel.name.char",
	"material.tar_and_loss": "metallurgy_panel.name.tar",
	"material.tar_and_light_oil": "metallurgy_panel.name.tar_and_light_oil",
	"material.carbonization_loss": "metallurgy_panel.name.loss",
	"material.wood_volatiles": "metallurgy_panel.name.wood_volatiles",
	"material.retort_liquor": "metallurgy_panel.name.liquor",
	"material.retort_gas": "metallurgy_panel.name.gas",
	"material.crucible_product": "metallurgy_panel.name.crucible",
	"material.phosphate_rock": "works.item.phosphate_rock",
	"material.bone_ash": "works.item.bone_ash",
	"material.superphosphate": "works.item.superphosphate",
	"material.hydrochloric_acid": "works.item.hydrochloric_acid",
	"material.ammonium_sulfate_crystal": "works.item.ammonium_sulfate",
}
## MET1d-1 (decision Q1 A): region 3's coal seams kept apart in the warehouse.
const SEAMS := {"main": "works.seam.main", "pyritic_bench": "works.seam.pyritic_bench"}
## MET1d-1.1 (design 「追加 2」9): the works' items the bench may take.
const WORKS_ITEMS := {"wood": "works.item.wood", "charcoal": "works.item.charcoal", "coke": "works.item.coke", "ammonia_liquor": "works.item.liquor", "phosphate_rock": "works.item.phosphate_rock", "bone_ash": "works.item.bone_ash", "superphosphate": "works.item.superphosphate", "hydrochloric_acid": "works.item.hydrochloric_acid", "ammonium_sulfate": "works.item.ammonium_sulfate"}
## Containers named by their role, whatever their material.
const TAGS := {
	"field": "metallurgy_panel.name.field_sample",
	"sample": "metallurgy_panel.name.weighed",
	"product": "metallurgy_panel.name.crucible",
	"residue": "metallurgy_panel.name.pack_residue",
}
## Steps of the draft: [action key (the work's name), button text key].
const STEPS := {
	"sample": ["sample", "metallurgy_panel.weigh"],
	"fire": ["fire_crucible", "metallurgy_panel.crucible.fire"],
	"carbonize": ["carbonize", "metallurgy_panel.retort.run"],
	"clean": ["clean_glassware", "metallurgy_panel.assay.clean"],
	"digest": ["digest", "metallurgy_panel.assay.digest"],
	"ammonia": ["add_ammonia", "metallurgy_panel.assay.ammonia"],
	"filter": ["filter", "metallurgy_panel.assay.filter"],
	"wash": ["wash", "metallurgy_panel.assay.wash"],
	"ignite": ["ignite", "metallurgy_panel.assay.ignite"],
	"weigh": ["weigh", "metallurgy_panel.assay.weigh"],
	"calculate": ["calculate_iron", "metallurgy_panel.assay.calculate"],
}
## The assay's steps (a draft of two or more is named 「鉄の分析」).
const ASSAY_KINDS := ["digest", "ammonia", "filter", "wash", "ignite", "weigh", "calculate"]
## Containers of the standard bench and of received samples (item forms).
const STOCK_TAGS := ["ore", "coal", "charcoal"]
const RECEIVED_TAGS := ["field", "received"]
var mode := "lab"
var session: RefCounted
var status: Label
# 左：試料と条件
var sources: OptionButton
var no_samples: Label
var grams: SpinBox
var receive_button: Button
var weigh_button: Button
# 中：操作
var weighed_line: Label
var temperature: SpinBox
var hold: SpinBox
var atmosphere: OptionButton
var pack: SpinBox
var flux: SpinBox
var fire_estimate: Label
var final_temperature: SpinBox
var rate: SpinBox
var retort_hold: SpinBox
var retort_estimate: Label
var acid: SpinBox
var ammonia: SpinBox
var ignite_temperature: SpinBox
var draft: Array = []
var draft_rows: VBoxContainer
var draft_estimate: Label
var iron_line: Label
var results: VBoxContainer
var pending_line: Label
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
## The latest run shown (the operations column scrolls to a new result).
var _shown_run := ""
var _operations_scroll: ScrollContainer
var _estimated := {}
var _sources: Array = []
## The day the estimates were worked out on (their result day moves with it).
var _day := 0
var _pending_text := ""
## UI3 estimates being worked out: name -> {key, stage, ticket}.
var _estimating := {}

## Placed under the screen heading over a dimmed screen (overlay_panel.gd).
static func open(parent: Node, context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.mode = context
	panel.name = "MetallurgyPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


## The name of a lot by its container's role (tag) or its ledger material.
static func lot_name(tag: String, material: Variant) -> String:
	if TAGS.has(tag): return str(TranslationServer.translate(TAGS[tag]))
	var key := str(MATERIALS.get(str(material), ""))
	return str(TranslationServer.translate(key)) if not key.is_empty() else ""


## MET1d-1: the name of a warehouse lot (`warehouse_lots_in`): a coal seam's
## lot by its seam (「石炭（主層）」), else by its material.
static func warehouse_lot_name(lot: Dictionary) -> String:
	var seam := str(lot.get("seam", ""))
	if SEAMS.has(seam): return str(TranslationServer.translate(SEAMS[seam]))
	# MET1d-1.1: the works' wood, charcoal and coke by their warehouse names.
	var item := str(lot.get("item", ""))
	if WORKS_ITEMS.has(item): return str(TranslationServer.translate(WORKS_ITEMS[item]))
	return lot_name("", lot.get("material"))


## The sentence of a refused metallurgy or research command.
static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	if str(error.get("kind", "")) == "metallurgy" and REFUSALS.has(code):
		var text := str(TranslationServer.translate(REFUSALS[code]))
		if code == "temperature_range":
			return text % [int(error.get("low_c", 25)), int(error.get("high_c", 0))]
		return text
	return Work.ResearchJobs.refusal_text(response)


func _ready() -> void:
	session = NotebookWorkspace.ensure_metallurgy()
	session.open_bench()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("metallurgy_panel.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseMetallurgyPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 16)
	_build_samples(_column(body, 350, "MetallurgySamplesScroll"))
	_build_operations(_column(body, 440, "MetallurgyOperationsScroll"))
	_build_notebook(_column(body, 320, "MetallurgyNotebookScroll"))
	status = View.label("", "NoteLabel", true)
	status.name = "MetallurgyStatus"
	shell.add_child(status)
	# The panel follows the world: a result that arrives is shown at once.
	SandboxWorkspace.changed.connect(_world_changed)
	refresh()


func _world_changed() -> void:
	if is_inside_tree() and not _working: refresh()


func _column(parent: Node, width: int, node_name: String) -> VBoxContainer:
	var scroll := View.scrollbox(parent)
	scroll.name = node_name
	scroll.custom_minimum_size.x = width
	if node_name == "MetallurgyNotebookScroll": scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if node_name == "MetallurgyOperationsScroll": _operations_scroll = scroll
	var content := View.column(scroll)
	content.add_theme_constant_override("separation", 6)
	return content


## A number input under its label; the label shows the value through `key`
## (「温度 %d ℃」「量り取る量 %s g」...).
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
		var template := tr(key)
		text.text = template % (int(round(value)) if template.contains("%d") else _number_text(value))
		# Only the estimate whose steps changed is worked out again (cached by
		# its steps and the bench's record).
		_refresh_estimates()
	control.value_changed.connect(render)
	text.text = tr(key) % (int(round(initial)) if tr(key).contains("%d") else _number_text(initial))
	return control


static func _number_text(value: float) -> String:
	var shown := "%.2f" % value
	shown = shown.rstrip("0").rstrip(".")
	return shown


func _build_samples(left: VBoxContainer) -> void:
	left.add_child(View.label(tr("metallurgy_panel.column.samples"), "SectionTitle"))
	left.add_child(View.label(tr("metallurgy_panel.samples"), "NoteLabel"))
	sources = OptionButton.new()
	sources.name = "MetallurgySources"
	sources.fit_to_longest_item = false
	sources.clip_text = true
	sources.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sources.custom_minimum_size = Vector2(100, 28)
	sources.item_selected.connect(func(_index: int): _render_source())
	left.add_child(sources)
	no_samples = View.label(tr("metallurgy_panel.no_samples"), "MutedLabel", true)
	no_samples.name = "MetallurgyNoSamples"
	left.add_child(no_samples)
	receive_button = View.button(left, tr("metallurgy_panel.receive"), receive)
	receive_button.name = "ReceiveSurveySample"
	grams = _number(left, "metallurgy_panel.weigh_amount", 0.01, 100, 0.01, 0.5, "WeighGrams")
	weigh_button = View.button(left, tr("metallurgy_panel.weigh"), func(): weigh())
	weigh_button.name = "WeighSample"
	# The draft: the weighing and any operation after it, requested as one.
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("research_work.draft.title"), "NoteLabel"))
	draft_rows = VBoxContainer.new()
	draft_rows.name = "MetallurgyDraft"
	draft_rows.add_theme_constant_override("separation", 2)
	left.add_child(draft_rows)
	draft_estimate = _estimate_label(left, "DraftEstimate")
	var actions := View.row(left)
	actions.name = "DraftActions"
	View.button(actions, tr("research_work.draft.request"), request_draft).name = "DraftRequest"
	View.button(actions, tr("research_work.draft.clear"), clear_draft).name = "DraftClear"


func _estimate_label(parent: Node, node_name: String) -> Label:
	var label := View.label("", "MutedLabel", true)
	label.name = node_name
	parent.add_child(label)
	return label


func _build_operations(center: VBoxContainer) -> void:
	center.add_child(View.label(tr("metallurgy_panel.column.operations"), "SectionTitle"))
	weighed_line = View.label("", "MonoLabel", true)
	weighed_line.name = "WeighedSample"
	center.add_child(weighed_line)
	center.add_child(HSeparator.new())
	# るつぼ炉
	center.add_child(View.label(tr("metallurgy_panel.crucible.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.crucible.description"), "MutedLabel", true))
	temperature = _number(center, "metallurgy_panel.crucible.temperature", 25, 1500, 5, 1000, "FurnaceTemperature")
	hold = _number(center, "metallurgy_panel.crucible.hold", 0, 1440, 5, 60, "FurnaceHold")
	atmosphere = OptionButton.new()
	atmosphere.name = "FurnaceAtmosphere"
	atmosphere.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	View.add_option(atmosphere, tr("metallurgy_panel.crucible.air"), "air")
	View.add_option(atmosphere, tr("metallurgy_panel.crucible.charcoal"), "charcoal")
	atmosphere.item_selected.connect(func(_index: int):
		_estimated.clear()
		refresh())
	center.add_child(atmosphere)
	pack = _number(center, "metallurgy_panel.crucible.pack", 0.5, 50, 0.5, 10, "PackGrams")
	flux = _number(center, "metallurgy_panel.crucible.flux", 0, 50, 0.1, 0, "FluxGrams")
	fire_estimate = _estimate_label(center, "FireEstimate")
	View.button(center, tr("metallurgy_panel.crucible.fire"), fire).name = "FireCrucible"
	center.add_child(View.label(tr("metallurgy_panel.crucible.note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 乾留
	center.add_child(View.label(tr("metallurgy_panel.retort.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.retort.description"), "MutedLabel", true))
	final_temperature = _number(center, "metallurgy_panel.retort.final", 300, 1100, 10, 500, "RetortFinal")
	rate = _number(center, "metallurgy_panel.retort.rate", 0.5, 30, 0.5, 10, "RetortRate")
	retort_hold = _number(center, "metallurgy_panel.retort.hold", 0, 600, 5, 60, "RetortHold")
	retort_estimate = _estimate_label(center, "RetortEstimate")
	View.button(center, tr("metallurgy_panel.retort.run"), carbonize).name = "Carbonize"
	center.add_child(View.label(tr("metallurgy_panel.retort.heat_note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.retort.tar_note"), "MutedLabel", true))
	center.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
	center.add_child(HSeparator.new())
	# 鉄の分析（下書きの手順にして続けて依頼する）
	center.add_child(View.label(tr("metallurgy_panel.assay.title"), "SectionTitle"))
	center.add_child(View.label(tr("metallurgy_panel.assay.description"), "MutedLabel", true))
	acid = _number(center, "metallurgy_panel.assay.acid", 1, 100, 1, 10, "AcidMl")
	View.button(center, tr("metallurgy_panel.assay.digest"), func(): add_step("digest")).name = "AssayDigest"
	ammonia = _number(center, "metallurgy_panel.assay.ammonia_ml", 0.5, 50, 0.5, 6, "AmmoniaMl")
	View.button(center, tr("metallurgy_panel.assay.ammonia"), func(): add_step("ammonia")).name = "AssayAmmonia"
	var row := View.row(center)
	View.button(row, tr("metallurgy_panel.assay.filter"), func(): add_step("filter")).name = "AssayFilter"
	View.button(row, tr("metallurgy_panel.assay.wash"), func(): add_step("wash")).name = "AssayWash"
	ignite_temperature = _number(center, "metallurgy_panel.crucible.temperature", 300, 1200, 10, 900, "IgniteTemperature")
	var row_2 := View.row(center)
	View.button(row_2, tr("metallurgy_panel.assay.ignite"), func(): add_step("ignite")).name = "AssayIgnite"
	View.button(row_2, tr("metallurgy_panel.assay.weigh"), func(): add_step("weigh")).name = "AssayWeigh"
	View.button(center, tr("metallurgy_panel.assay.calculate"), calculate).name = "AssayCalculate"
	View.button(center, tr("metallurgy_panel.assay.clean"), func(): add_step("clean")).name = "AssayClean"
	iron_line = View.label("", "MonoLabel", true)
	iron_line.name = "IronFraction"
	center.add_child(iron_line)
	center.add_child(HSeparator.new())
	# 結果
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "MetallurgyPending"
	center.add_child(pending_line)
	results = VBoxContainer.new()
	results.name = "MetallurgyResults"
	results.add_theme_constant_override("separation", 2)
	center.add_child(results)


func _build_notebook(right: VBoxContainer) -> void:
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	claim = LineEdit.new()
	claim.name = "MetallurgyClaim"
	claim.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "MetallurgyAddClaim"
	# The prospective prediction of the next iron fraction (as the other
	# panels: value and its error bound).
	predicted_label = View.label("", "NoteLabel", true)
	right.add_child(predicted_label)
	predicted = SpinBox.new()
	predicted.name = "MetallurgyPredicted"
	predicted.min_value = 0
	predicted.max_value = 100
	predicted.step = 0.1
	predicted.value = 30
	predicted.suffix = "%"
	predicted.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	predicted.value_changed.connect(func(value: float): predicted_label.text = tr("metallurgy_panel.predict_iron") % value)
	predicted_label.text = tr("metallurgy_panel.predict_iron") % predicted.value
	right.add_child(predicted)
	right.add_child(View.label(tr("recovery_panel.ready.tolerance"), "NoteLabel", true))
	tolerance = SpinBox.new()
	tolerance.name = "MetallurgyTolerance"
	tolerance.min_value = 0.1
	tolerance.max_value = 50
	tolerance.step = 0.1
	tolerance.value = 2
	tolerance.suffix = "%"
	tolerance.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_child(tolerance)
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "MetallurgyPredict"
	role = View.option(right, tr("recovery_panel.ready.option"))
	role.name = "MetallurgyEvidenceRole"
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "MetallurgyEvidence"
	study_line = View.label("", "", true)
	study_line.name = "MetallurgyStage"
	right.add_child(study_line)
	study_limits = StudyColumn.limits_label(right, "MetallurgyLimits")
	right.add_child(HSeparator.new())
	records = VBoxContainer.new()
	records.name = "MetallurgyRecords"
	records.add_theme_constant_override("separation", 6)
	right.add_child(records)


# --- the samples ---------------------------------------------------------

## The sources of the list: survey samples, warehouse lots, bench lots.
func _source_items() -> Array:
	var items: Array = []
	var world: Variant = RegionWorkspace.session
	if SandboxWorkspace.active and world != null and world.has_method("metallurgy_samples"):
		var surveyed: Dictionary = world.metallurgy_samples()
		for sample: Dictionary in surveyed.get("samples", []):
			items.append({"kind": "survey", "id": int(sample.id),
				"text": tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(HOME_REGION), int(sample.day)]})
	if SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		var stored: Dictionary = SandboxWorkspace.session.warehouse_lots_in(world, HOME_REGION)
		for lot: Dictionary in stored.get("lots", []):
			items.append({"kind": "warehouse", "key": str(lot.key), "kg": float(lot.kg),
				"text": tr("metallurgy_panel.sample_warehouse") % [warehouse_lot_name(lot), _kg_text(float(lot.kg))]})
	var state: Dictionary = session.get_state()
	var bench: Variant = state.get("bench")
	if bench is Dictionary:
		for lot: Dictionary in bench.get("lots", []):
			var name := lot_name(str(lot.tag), lot.get("material"))
			if name.is_empty(): continue
			items.append({"kind": "bench", "id": str(lot.id), "name": name, "text": bench_item(str(lot.tag), name, float(lot.get("kg", 0.0)))})
	return items


## MET1c-2 the bench's lots: 「%s（受け取った試料、%s g）」「%s（標準の試料、%s g）」
## 「%s（%s g）」.
static func bench_item(tag: String, name: String, kg: float) -> String:
	var shown := _mass_g(kg)
	if tag in RECEIVED_TAGS: return str(TranslationServer.translate("metallurgy_panel.item_received")) % [name, shown]
	if tag in STOCK_TAGS: return str(TranslationServer.translate("metallurgy_panel.item_standard")) % [name, shown]
	return str(TranslationServer.translate("metallurgy_panel.item_lot")) % [name, shown]


## Grams to the balance's 0.1 mg, without trailing zeros.
static func _mass_g(kg: float) -> String:
	var shown := "%.4f" % (kg * 1000.0)
	return Bar.grouped(shown.rstrip("0").rstrip("."))


static func _kg_text(kg: float) -> String:
	return Bar.grouped(_number_text(snappedf(kg, 0.001))) if kg < 1000.0 else Bar.grouped(str(int(round(kg))))


func _render_sources() -> void:
	var items := _source_items()
	var chosen: Variant = View.value(sources) if sources.item_count > 0 else null
	if JSON.stringify(items) == JSON.stringify(_sources): return
	_sources = items
	sources.clear()
	for index in items.size():
		View.add_option(sources, str(items[index].text), JSON.stringify([items[index].kind, items[index].get("id", items[index].get("key", ""))]))
	if chosen != null: View.choose(sources, chosen)
	_render_source()


func _source() -> Dictionary:
	if sources.selected < 0 or sources.selected >= _sources.size(): return {}
	return _sources[sources.selected]


func _render_source() -> void:
	var item := _source()
	sources.tooltip_text = str(item.get("text", ""))
	# A refusal about the sample chosen before no longer applies.
	if status != null and status.text != _pending_text: status.text = ""
	no_samples.visible = _sources.is_empty()
	sources.visible = not _sources.is_empty()
	receive_button.visible = str(item.get("kind", "")) == "survey"
	_refresh_estimates()


## 「調査の試料を受け取る」 (immediate: the sample is put on the bench).
func receive() -> Dictionary:
	var item := _source()
	if str(item.get("kind", "")) != "survey": return {"ok": false}
	var response: Dictionary = session.receive_survey_sample(RegionWorkspace.session, int(item.id))
	_after_immediate(response)
	if response.get("ok", false): _choose_bench(str(response.lot))
	return response


func _choose_bench(id: String) -> void:
	_render_sources()
	View.choose(sources, JSON.stringify(["bench", id]))
	_render_source()


## 「試料を量り取る」: the weighing goes into the draft (MET1c-2), from a
## bench lot. A survey sample is received first; warehouse grams move to the
## bench first (immediate).
func weigh() -> Dictionary:
	var item := _source()
	var from := ""
	match str(item.get("kind", "")):
		"survey":
			var received := receive()
			if not received.get("ok", false): return received
			from = str(received.lot)
		"warehouse":
			var moved: Dictionary = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, HOME_REGION, str(item.key), grams.value)
			_after_immediate(moved)
			if not moved.get("ok", false): return moved
			from = str(moved.lot)
			_choose_bench(from)
		"bench":
			from = str(item.id)
		_:
			return {"ok": false}
	var name := str(_source().get("name", ""))
	_add({"kind": "sample", "from": from, "grams": grams.value, "name": name})
	return {"ok": true, "draft": true}


# --- the operations -------------------------------------------------------

func _fire_steps() -> Array:
	return [{"kind": "fire", "temperature_c": temperature.value, "hold_minutes": hold.value,
		"packed": str(View.value(atmosphere)) == "charcoal", "pack_grams": pack.value, "flux_grams": flux.value}]


func _retort_steps() -> Array:
	return [{"kind": "carbonize", "final_c": final_temperature.value, "rate_c_per_min": rate.value, "hold_minutes": retort_hold.value}]


## 「るつぼ炉で焼く」: requested at once, or after the draft's steps when a
## draft is open (one work with the weighing before it).
func fire() -> Dictionary:
	if not draft.is_empty():
		_add(_fire_steps()[0])
		return {"ok": true, "draft": true}
	return _request(_fire_steps(), "fire_crucible", find_child("FireCrucible", true, false))


func carbonize() -> Dictionary:
	if not draft.is_empty():
		_add(_retort_steps()[0])
		return {"ok": true, "draft": true}
	return _request(_retort_steps(), "carbonize", find_child("Carbonize", true, false))


func _assay_step(kind: String) -> Dictionary:
	match kind:
		"digest": return {"kind": "digest", "acid_ml": acid.value}
		"ammonia": return {"kind": "ammonia", "ml": ammonia.value}
		"ignite": return {"kind": "ignite", "temperature_c": ignite_temperature.value}
	return {"kind": kind}


## An assay step goes into the draft (requested together, 「依頼する」).
func add_step(kind: String) -> void:
	_add(_assay_step(kind))


func _add(step: Dictionary) -> void:
	draft.append(step)
	_estimated.erase("draft")
	_render_draft()
	_refresh_estimates()


## The draft's steps for the bench (the display name of a weighing's lot is
## the screen's own).
func _draft_steps() -> Array:
	var steps: Array = []
	for step: Dictionary in draft:
		var copy := step.duplicate()
		copy.erase("name")
		steps.append(copy)
	return steps


## The work's name: the furnace or the retort when it has one, else an
## assay of two or more steps is 「鉄の分析」, else its one step.
static func draft_action(steps: Array) -> String:
	var assay_steps := 0
	for step: Dictionary in steps:
		if str(step.kind) in ["fire", "carbonize"]: return str(STEPS[str(step.kind)][0])
		if str(step.kind) in ASSAY_KINDS: assay_steps += 1
	if assay_steps >= 2: return "iron_assay"
	for step: Dictionary in steps:
		if str(step.kind) != "sample": return str(STEPS[str(step.kind)][0])
	return "sample"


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


func request_draft() -> Dictionary:
	if draft.is_empty(): return {"ok": false}
	var steps := _draft_steps()
	var response := _request(steps, draft_action(steps), find_child("DraftActions", true, false))
	if response.get("ok", false):
		draft.clear()
		_render_draft()
	return response


## 「鉄の割合を計算する」: with a draft, the last step of it (recorded with the
## weighing); else at once from the assay's recorded weighings.
func calculate() -> Dictionary:
	if not draft.is_empty():
		add_step("calculate")
		return {"ok": true, "draft": true}
	var response: Dictionary = session.calculate_iron()
	_after_immediate(response)
	return response


func _step_text(step: Dictionary) -> String:
	var kind := str(step.kind)
	var name := tr(str(STEPS[kind][1]))
	match kind:
		"sample": return name + "　" + tr("metallurgy_panel.product") % [str(step.get("name", "")), _number_text(float(step.grams))]
		"fire": return name + "　" + tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c))) + "　" + tr("metallurgy_panel.crucible.charcoal" if bool(step.packed) else "metallurgy_panel.crucible.air")
		"carbonize": return name + "　" + tr("metallurgy_panel.retort.final") % int(round(float(step.final_c)))
		"digest": return name + "　" + tr("metallurgy_panel.assay.acid") % _number_text(float(step.acid_ml))
		"ammonia": return name + "　" + tr("metallurgy_panel.assay.ammonia_ml") % _number_text(float(step.ml))
		"ignite": return name + "　" + tr("metallurgy_panel.crucible.temperature") % int(round(float(step.temperature_c)))
	return name


func _render_draft() -> void:
	for child in draft_rows.get_children():
		draft_rows.remove_child(child)
		child.queue_free()
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "DraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + _step_text(draft[index]), "MonoLabel", true)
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
			Work.lock(self, false, ["CloseMetallurgyPanel"])
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, ["CloseMetallurgyPanel"])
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
	_sources = []
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


## 「見込み：%s（第 %d 日に結果）」 of `steps` (empty when they cannot run).
## UI3: with background compute the steps are carried out on a copy and the
## research estimate is worked out off the main thread (both replay the
## bench's record); the label is filled when they are done (`_process`).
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
	var label: Label = _estimate_labels().get(name)
	if label != null and Work.pending(KEY).is_empty() and not _working:
		label.text = text
		label.visible = not text.is_empty()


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


func _estimate_labels() -> Dictionary:
	return {"fire": fire_estimate, "retort": retort_estimate, "draft": draft_estimate}


## The estimates of the furnace and the retort alone (no draft open) and of
## the draft.
func _refresh_estimates() -> void:
	if draft_estimate == null or fire_estimate == null or retort_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working
	var steps := {"fire": _fire_steps() if draft.is_empty() else [], "retort": _retort_steps() if draft.is_empty() else [], "draft": _draft_steps()}
	var labels := _estimate_labels()
	for name: String in labels:
		var label: Label = labels[name]
		label.text = _estimate(name, steps[name]) if shown else ""
		label.visible = shown and not label.text.is_empty()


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


## The claim this panel works on (0: none yet).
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


## 「＋事前予測を登録」: the next iron fraction, before it is measured
## (「予測する鉄の割合 %.1f%%」 within 「予測の誤差上限」).
func predict() -> Dictionary:
	var item := _claim()
	if item.is_empty(): return _notebook_result(NotebookWorkspace.failure(tr("research_notebook.prediction_dialog.error")))
	var predictions: Array = []
	for registered: Dictionary in item.get("predictions", {}).values():
		predictions.append(registered.prediction)
	return _notebook_result(NotebookWorkspace.notebook.register_prediction(int(item.id), {
		"id": NotebookWorkspace.next_id(predictions),
		"statement": SavedText.metallurgy_prediction(predicted.value),
		"expected": {"Measurement": View.quantity(predicted.value / 100.0, "Fraction", 0, tolerance.value / 100.0)}}))


## The newest metallurgy record's reading the evidence links, and its
## rationale original: the iron fraction of an assay, else the first
## product weighed in a furnace or retort run.
func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		var method := str(record.metadata.get("method", ""))
		if not _metallurgy_method(method): continue
		var rationale := ""
		var found: Dictionary = {}
		for step_index in record.steps.size():
			var step: Dictionary = record.steps[step_index]
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				var instrument := str(measured[datum].get("instrument", ""))
				if instrument == "met-iron-analysis":
					return {"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}, "rationale": SavedText.METALLURGY_ASSAY}
				if found.is_empty() and step.operation is Dictionary and step.operation.has("WeighLot"):
					found = {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}}
		if found.is_empty(): continue
		if method.begins_with(SavedText.METALLURGY_CRUCIBLE.split("{")[0]): rationale = SavedText.METALLURGY_RATIONALE_CRUCIBLE
		elif method.begins_with(SavedText.METALLURGY_RETORT.split("{")[0]): rationale = SavedText.METALLURGY_RATIONALE_RETORT
		else: continue
		return {"source": found, "rationale": rationale}
	return {}


## 「証拠を結びつける」: the newest metallurgy reading, as an observation, a
## validation of the latest prediction or a reproduction (both against the
## claim's first evidence).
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
		var method := str(record.metadata.get("method", ""))
		if not _metallurgy_method(method): continue
		var id := int(record.metadata.id)
		var line := View.label(SavedText.display(method), "", true)
		line.name = "MetallurgyRecord_%d" % id
		records.add_child(line)
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			var when := View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel")
			when.name = "MetallurgyRecordDates_%d" % id
			records.add_child(when)
		shown += 1
		if shown >= 6: break
	# This panel's claim and how far its evidence goes (the notebook's stages).
	var item := _claim()
	study_line.text = ""
	if not item.is_empty():
		var assessed: Dictionary = notebook.assess_claim(int(item.id))
		var stage := str(assessed.get("assessment", {}).get("stage", "Unobserved"))
		study_line.text = str(View.STAGES.get(stage, "")) + "\n" + str(item.statement)
	study_line.visible = not study_line.text.is_empty()
	StudyColumn.render_limits(study_limits, notebook, item)


static func _metallurgy_method(method: String) -> bool:
	return method == SavedText.METALLURGY_ASSAY or method.begins_with(SavedText.METALLURGY_CRUCIBLE.split("{")[0]) or method.begins_with(SavedText.METALLURGY_RETORT.split("{")[0]) or method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""}))


# --- the bench ----------------------------------------------------------------

func refresh() -> void:
	if session == null: return
	if SandboxWorkspace.active: _day = int(SandboxWorkspace.state().get("day", 0))
	var state: Dictionary = session.get_state()
	var job := Work.pending(KEY)
	Work.lock(self, not job.is_empty() or _working, ["CloseMetallurgyPanel"])
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty()
	# As the other panels: the waiting work is said on the status line too.
	if not job.is_empty(): status.text = pending_line.text
	elif status.text == _pending_text: status.text = ""
	_pending_text = pending_line.text
	_render_sources()
	pack.get_parent().get_child(pack.get_index() - 1).visible = str(View.value(atmosphere)) == "charcoal"
	pack.visible = str(View.value(atmosphere)) == "charcoal"
	var weighed: Variant = state.get("weighed")
	weighed_line.text = ""
	if weighed is Dictionary and weighed.get("reading") is Dictionary:
		weighed_line.text = tr("metallurgy_panel.product") % [tr("metallurgy_panel.name.weighed"), _grams(weighed.reading)]
	weighed_line.visible = not weighed_line.text.is_empty()
	_render_iron(state.get("assay"))
	_render_results(state.get("last_run"))
	# A result that has just arrived is brought into view.
	var run := JSON.stringify(state.get("last_run"))
	if run != _shown_run and not _shown_run.is_empty() and state.get("last_run") is Dictionary:
		_scroll_to_results.call_deferred()
	_shown_run = run
	_render_records()
	_refresh_estimates()


func _scroll_to_results() -> void:
	# The rows have their size after the next layout: the results are the
	# column's end, so it is scrolled to its end then.
	for index in range(2): await get_tree().process_frame
	if is_instance_valid(_operations_scroll):
		_operations_scroll.scroll_vertical = int(_operations_scroll.get_v_scroll_bar().max_value)


static func _grams(reading: Dictionary) -> String:
	return "%.4f" % (float(reading.value) * 1000.0)


func _render_iron(assay: Variant) -> void:
	iron_line.text = ""
	if assay is Dictionary and assay.get("iron") is Dictionary and assay.get("residue") is Dictionary:
		iron_line.text = tr("metallurgy_panel.assay.result") % [float(assay.iron.value) * 100.0, _grams(assay.residue)]
	iron_line.visible = not iron_line.text.is_empty()


func _render_results(run: Variant) -> void:
	for child in results.get_children():
		results.remove_child(child)
		child.queue_free()
	if not run is Dictionary: return
	var index := 0
	for product: Dictionary in run.get("products", []):
		var reading: Variant = product.get("reading")
		var name := lot_name(str(product.tag), product.get("material"))
		if name.is_empty() or not reading is Dictionary: continue
		index += 1
		var line := View.label(tr("metallurgy_panel.product") % [name, _grams(reading)], "MonoLabel", true)
		line.name = "MetallurgyProduct_%d" % index
		results.add_child(line)
		# MET1c-2: what is seen of a solid product (colour, the magnet).
		if product.get("appearance") is Dictionary:
			var seen := View.label(View.lot_appearance_text(name, product.appearance), "NoteLabel", true)
			seen.name = "MetallurgyAppearance_%d" % index
			results.add_child(seen)
		if product.get("litres") != null:
			var volume := View.label("　" + tr("metallurgy_panel.gas_volume") % _number_text(snappedf(float(product.litres), 0.01)), "MonoLabel", true)
			volume.name = "MetallurgyGasVolume"
			results.add_child(volume)
	if str(run.get("kind", "")) == "furnace":
		results.add_child(View.label(tr("metallurgy_panel.crucible.note"), "MutedLabel", true))
		results.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))
		return
	match str(run.get("branch", "")):
		"assay500":
			var errors: Array[String] = []
			for item: Dictionary in run.get("standard_errors", []):
				errors.append(tr("metallurgy_panel.product") % [lot_name(str(item.tag), _product_material(run, str(item.tag))), Uncertainty.number(float(item.grams), 2)])
			var note := View.label(tr("metallurgy_panel.retort.note_500") % "、".join(errors), "MutedLabel", true)
			note.name = "RetortNote500"
			results.add_child(note)
		"pilot900":
			var note := View.label(tr("metallurgy_panel.retort.note_900"), "MutedLabel", true)
			note.name = "RetortNote900"
			results.add_child(note)
	results.add_child(View.label(tr("metallurgy_panel.retort.heat_note"), "MutedLabel", true))
	results.add_child(View.label(tr("metallurgy_panel.fuel_note"), "MutedLabel", true))


static func _product_material(run: Dictionary, tag: String) -> Variant:
	for product: Dictionary in run.get("products", []):
		if str(product.tag) == tag: return product.get("material")
	return null
