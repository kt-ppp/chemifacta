extends PanelContainer
## ACID2c (docs/design/acid2c-screens.md): 「酸と肥料の実験」. Opened from the
## bench header, with five top switches (「塩酸」「過リン酸石灰」「硫安」「リンの分析」
## 「硝酸」) and three columns (「試料と配合」「操作」「研究ノート」). Every
## calculation runs in `FertilizerSession`
## (`crates/chemifacta-godot/src/fertilizer_session.rs`); in the sandbox each
## draft is requested as research work (`fertilizer`). HP1e-3: the 「硝酸」 tab
## is nitric_view.gd with its own bench, work and notebook column.

const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const SavedText = preload("res://scripts/saved_text.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const Work = preload("res://scripts/research_panel_work.gd")
const Metallurgy = preload("res://scripts/metallurgy_panel.gd")
const Remote = preload("res://scripts/remote_samples.gd")
const NitricView = preload("res://scripts/nitric_view.gd")

const KEY := "fertilizer"
const DIM_COLOR := Color(0.0667, 0.0824, 0.1059, 0.6)
const PANEL_WIDTH := 1240.0
const MARGIN := 12.0

const REFUSALS := {
	"short": "fertilizer_panel.refusal.short",
	"generator_temperature": "fertilizer_panel.refusal.generator_temperature",
	"not_salt": "fertilizer_panel.refusal.not_salt",
	"not_sulfuric_acid": "fertilizer_panel.refusal.not_sulfuric_acid",
	"absorber_temperature": "fertilizer_panel.refusal.absorber_temperature",
	"no_hcl_gas": "fertilizer_panel.refusal.no_hcl_gas",
	"not_absorbent": "fertilizer_panel.refusal.not_absorbent",
	"invalid_ntu": "fertilizer_panel.refusal.invalid_ntu",
	"not_phosphate_feed": "fertilizer_panel.refusal.not_phosphate_feed",
	"not_superphosphate": "fertilizer_panel.refusal.not_superphosphate",
	"curing_days": "fertilizer_panel.refusal.curing_days",
	"not_ammonia_liquor": "fertilizer_panel.refusal.not_ammonia_liquor",
	"evaporate_range": "fertilizer_panel.refusal.evaporate_range",
	"crystallize_temperature": "fertilizer_panel.refusal.crystallize_temperature",
	"sample_measure": "fertilizer_panel.refusal.sample_measure",
	"not_phosphate_extract": "fertilizer_panel.refusal.not_phosphate_extract",
	"not_precipitate": "fertilizer_panel.refusal.not_precipitate",
	"ignition_temperature": "fertilizer_panel.refusal.ignition_temperature",
	"reading_overflow": "fertilizer_panel.refusal.reading_overflow",
	"unsupported": "fertilizer_panel.refusal.unsupported",
	"occupied": "fertilizer_panel.refusal.occupied",
	"input": "fertilizer_panel.refusal.input",
	"not_reported": "metallurgy_panel.refusal.not_reported",
	"already_received": "metallurgy_panel.refusal.already_received",
	"water": "metallurgy_panel.refusal.water",
}

const LOT_NAMES := {
	"salt": "fertilizer_panel.name.salt",
	"chamber_acid": "fertilizer_panel.name.chamber_acid",
	"strong_acid": "fertilizer_panel.name.strong_acid",
	"water": "fertilizer_panel.name.water",
	"bone_ash": "fertilizer_panel.name.bone_ash",
	"sc_phosphate_rock": "fertilizer_panel.name.sc_phosphate_rock",
	"fl_phosphate_rock": "fertilizer_panel.name.fl_phosphate_rock",
	"ammonia_liquor": "fertilizer_panel.name.ammonia_liquor",
	"salt_cake": "fertilizer_panel.name.salt_cake",
	"hcl_gas": "fertilizer_panel.name.hcl_gas",
	"hydrochloric_acid": "fertilizer_panel.name.hydrochloric_acid",
	"tail_gas": "fertilizer_panel.name.tail_gas",
	"superphosphate": "fertilizer_panel.name.superphosphate",
	"ammonium_sulfate": "fertilizer_panel.name.ammonium_sulfate",
	"mother_liquor": "fertilizer_panel.name.mother_liquor",
	"extract": "fertilizer_panel.name.extract",
	"precipitate": "fertilizer_panel.name.precipitate",
	"ignited": "fertilizer_panel.name.ignited",
	"field": "metallurgy_panel.name.field_sample",
}

const STOCK_IDS := [
	"fert-salt",
	"fert-chamber-acid",
	"fert-strong-acid",
	"fert-water",
	"fert-bone-ash",
	"fert-sc-phosphate-rock",
	"fert-fl-phosphate-rock",
	"fert-ammonia-liquor",
]

const FROM_MODES := {
	"water": "fertilizer_panel.reading.from.water",
	"citrate": "fertilizer_panel.reading.from.citrate",
	"acid": "fertilizer_panel.reading.from.acid",
}

var session: RefCounted
var active_tab := "hcl"
var status: Label
var pending_line: Label
var _pending_text := ""
var tab_hcl: Button
var tab_superphosphate: Button
var tab_ammonium_sulfate: Button
var tab_analysis: Button
var tab_nitric: Button
## HP1e-3: the nitric tab, made when it is first shown.
var nitric: NitricView
var _shell: VBoxContainer
var _columns: HBoxContainer

var hcl_left: VBoxContainer
var ssp_left: VBoxContainer
var as_left: VBoxContainer
var analysis_left: VBoxContainer
var hcl_center: VBoxContainer
var ssp_center: VBoxContainer
var as_center: VBoxContainer
var analysis_center: VBoxContainer
var _left_scroll: ScrollContainer
var _operations_scroll: ScrollContainer

var hcl_salt_row: Dictionary = {}
var hcl_acid_row: Dictionary = {}
var hcl_water_row: Dictionary = {}
var ssp_phosphate_row: Dictionary = {}
var ssp_acid_row: Dictionary = {}
var as_liquor_row: Dictionary = {}
var as_acid_row: Dictionary = {}
var as_recycle_grams: SpinBox
var analysis_sample_row: Dictionary = {}
## N2d.1: the batches of this screen's products it has listed. A new one
## becomes the analysis sample (the player may then choose another).
const PRODUCT_TAGS := ["superphosphate", "ammonium_sulfate"]
var _seen_products: Dictionary = {}
var titrate_grams: SpinBox
var receive_button: Button
var ship_button: Button

var hcl_temperature: SpinBox
var hcl_temperature_label: Label
var hcl_inlet_temperature: SpinBox
var hcl_inlet_label: Label
var hcl_contact_ntu: SpinBox
var hcl_contact_label: Label
var hcl_results: VBoxContainer

var ssp_cure_days: SpinBox
var ssp_cure_label: Label
var ssp_results: VBoxContainer

var as_evaporate: SpinBox
var as_evaporate_label: Label
var as_temperature: SpinBox
var as_temperature_label: Label
var as_results: VBoxContainer

var analysis_mode: OptionButton
var analysis_ignite_temperature: SpinBox
var analysis_ignite_label: Label
var analysis_results: VBoxContainer

var draft: Array[Dictionary] = []
var draft_box: VBoxContainer
var draft_rows: VBoxContainer
var draft_estimate: Label

var records: VBoxContainer
var study_line: Label
var study_limits: Label
var study_column: RefCounted
## NOTE2d: 「空試験も行う」 of the phosphorus calculation and the titration.
var phosphorus_blank: CheckBox
var titration_blank: CheckBox
var claim: LineEdit
var predicted: SpinBox
var predicted_label: Label
var tolerance: SpinBox
var role: OptionButton

var _working := false
var _preparing: Label
var _day := 0
var _estimated: Dictionary = {}
var _estimating: Dictionary = {}


static func open(parent: Node, _origin: String = "lab") -> Control:
	if parent == null: return null
	var panel: Control = load("res://scripts/fertilizer_panel.gd").new()
	panel.theme = InstrumentTheme
	panel.name = "FertilizerPanel"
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
	set_process(false)
	session = NotebookWorkspace.ensure_fertilizer()
	session.open_bench()
	if SandboxWorkspace.has_signal("changed"):
		SandboxWorkspace.changed.connect(_on_world_changed)
	_build_ui()
	refresh()


func _on_world_changed() -> void:
	if not is_inside_tree(): return
	if SandboxWorkspace.active and int(SandboxWorkspace.state().get("day", 0)) != _day:
		_estimated.clear()
	refresh()


func _build_ui() -> void:
	var outer := View.column(self)
	outer.add_theme_constant_override("separation", 6)
	var header := View.row(outer)
	var title := View.label(tr("fertilizer_panel.title"), "PanelTitle")
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	var switches := View.row(header)
	switches.name = "FertilizerTabs"
	tab_hcl = View.button(switches, tr("fertilizer_panel.tab.hcl"), select_tab.bind("hcl"))
	tab_hcl.name = "TabHcl"
	tab_hcl.toggle_mode = true
	tab_superphosphate = View.button(switches, tr("fertilizer_panel.tab.superphosphate"), select_tab.bind("superphosphate"))
	tab_superphosphate.name = "TabSuperphosphate"
	tab_superphosphate.toggle_mode = true
	tab_ammonium_sulfate = View.button(switches, tr("fertilizer_panel.tab.ammonium_sulfate"), select_tab.bind("ammonium_sulfate"))
	tab_ammonium_sulfate.name = "TabAmmoniumSulfate"
	tab_ammonium_sulfate.toggle_mode = true
	tab_analysis = View.button(switches, tr("fertilizer_panel.tab.analysis"), select_tab.bind("analysis"))
	tab_analysis.name = "TabAnalysis"
	tab_analysis.toggle_mode = true
	tab_nitric = View.button(switches, tr("nitric_panel.tab"), select_tab.bind("nitric"))
	tab_nitric.name = "TabNitric"
	tab_nitric.toggle_mode = true
	View.button(header, tr("recovery_panel.ready.button"), close_panel).name = "CloseFertilizerPanel"
	pending_line = View.label("", "NoteLabel", true)
	pending_line.name = "FertilizerPending"
	pending_line.visible = false
	outer.add_child(pending_line)
	status = View.label("", "DangerLabel", true)
	status.name = "FertilizerStatus"
	outer.add_child(status)
	var columns := View.row(outer)
	columns.size_flags_vertical = Control.SIZE_EXPAND_FILL
	columns.add_theme_constant_override("separation", 10)
	_shell = outer
	_columns = columns
	_build_samples(columns)
	_build_operations(columns)
	_build_notebook(columns)
	_sync_tabs()


func select_tab(which: String) -> void:
	if which not in ["hcl", "superphosphate", "ammonium_sulfate", "analysis", "nitric"] or which == active_tab: return
	active_tab = which
	status.text = ""
	if which == "nitric" and nitric == null:
		nitric = NitricView.new()
		nitric.name = "NitricView"
		nitric.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_shell.add_child(nitric)
	_sync_tabs()
	refresh()


func _sync_tabs() -> void:
	if tab_hcl == null: return
	tab_hcl.set_pressed_no_signal(active_tab == "hcl")
	tab_superphosphate.set_pressed_no_signal(active_tab == "superphosphate")
	tab_ammonium_sulfate.set_pressed_no_signal(active_tab == "ammonium_sulfate")
	tab_analysis.set_pressed_no_signal(active_tab == "analysis")
	tab_nitric.set_pressed_no_signal(active_tab == "nitric")
	_columns.visible = active_tab != "nitric"
	status.visible = active_tab != "nitric"
	if nitric != null: nitric.visible = active_tab == "nitric"
	if active_tab == "nitric":
		pending_line.visible = false
		return
	hcl_left.visible = active_tab == "hcl"
	ssp_left.visible = active_tab == "superphosphate"
	as_left.visible = active_tab == "ammonium_sulfate"
	analysis_left.visible = active_tab == "analysis"
	hcl_center.visible = active_tab == "hcl"
	ssp_center.visible = active_tab == "superphosphate"
	as_center.visible = active_tab == "ammonium_sulfate"
	analysis_center.visible = active_tab == "analysis"


func _build_samples(parent: Control) -> void:
	var frame := View.panel(parent, tr("ceramics_panel.column.samples"), 340)
	_left_scroll = View.scrollbox(frame)
	_left_scroll.name = "FertilizerSamplesScroll"
	var col := View.column(_left_scroll)
	col.add_theme_constant_override("separation", 6)

	hcl_left = View.column(col)
	hcl_left.name = "HclLeft"
	hcl_left.add_theme_constant_override("separation", 4)
	hcl_salt_row = _build_source_row(hcl_left, "HclSalt", "salt", tr("fertilizer_panel.name.salt"), 120.0, 500.0)
	hcl_acid_row = _build_source_row(hcl_left, "HclAcid", "strong_acid", tr("fertilizer_panel.name.strong_acid"), 130.0, 1000.0)
	hcl_water_row = _build_source_row(hcl_left, "HclWater", "water", tr("fertilizer_panel.hcl.water"), 200.0, 1000.0, true)

	ssp_left = View.column(col)
	ssp_left.name = "SuperphosphateLeft"
	ssp_left.add_theme_constant_override("separation", 4)
	ssp_phosphate_row = _build_source_row(ssp_left, "SspPhosphate", "phosphate", tr("fertilizer_panel.name.fl_phosphate_rock"), 250.0, 1000.0)
	ssp_acid_row = _build_source_row(ssp_left, "SspAcid", "chamber_acid", tr("fertilizer_panel.name.chamber_acid"), 250.0, 1000.0)

	as_left = View.column(col)
	as_left.name = "AmmoniumSulfateLeft"
	as_left.add_theme_constant_override("separation", 4)
	as_liquor_row = _build_source_row(as_left, "AsLiquor", "ammonia_liquor", tr("fertilizer_panel.name.ammonia_liquor"), 800.0, 2000.0)
	as_acid_row = _build_source_row(as_left, "AsAcid", "chamber_acid", tr("fertilizer_panel.name.chamber_acid"), 95.0, 1000.0)
	as_recycle_grams = _spin(as_left, tr("fertilizer_panel.name.mother_liquor"), 0.0, 1000.0, 1.0, 20.0, "AsRecycleGrams", "g")

	analysis_left = View.column(col)
	analysis_left.name = "AnalysisLeft"
	analysis_left.add_theme_constant_override("separation", 4)
	analysis_sample_row = _build_source_row(analysis_left, "AnalysisSample", "analysis_sample", tr("fertilizer_panel.name.superphosphate"), 10.0, 100.0)

	receive_button = View.button(col, tr("metallurgy_panel.receive"), receive)
	receive_button.name = "ReceiveSurvey"
	receive_button.visible = false
	ship_button = View.button(col, tr("adv_panel.remote.ship"), ship)
	ship_button.name = "ShipRemoteSample"
	ship_button.visible = false
	col.add_child(HSeparator.new())
	titrate_grams = _spin(col, tr("fertilizer_panel.titrate"), 0.0, 100.0, 0.5, 5.0, "TitrateGrams", "g")
	var actions := View.row(col)
	View.button(actions, tr("fertilizer_panel.titrate"), add_titrate).name = "TitrateAcid"
	View.button(actions, tr("fertilizer_panel.observe"), add_observe).name = "ObserveFertilizer"
	View.button(actions, tr("fertilizer_panel.weigh"), add_weigh).name = "WeighFertilizer"
	titration_blank = StudyColumn.blank_check(col, "TitrateBlank")


func _build_source_row(parent: Control, node_name: String, role_key: String, title_text: String, initial_g: float, max_g: float, formatted_label: bool = false) -> Dictionary:
	var label := View.label("", "MutedLabel", true)
	label.name = node_name + "Label"
	parent.add_child(label)
	var sources := OptionButton.new()
	sources.name = node_name + "Source"
	sources.fit_to_longest_item = false
	sources.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	sources.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	sources.custom_minimum_size = Vector2(100, 28)
	parent.add_child(sources)
	var grams := SpinBox.new()
	grams.name = node_name + "Grams"
	grams.min_value = 0
	grams.max_value = max_g
	grams.step = 0.5
	grams.value = initial_g
	grams.suffix = "g"
	grams.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(grams)
	var update := func(_v: float):
		if formatted_label:
			label.text = title_text % ("%.1f" % grams.value)
		else:
			label.text = "%s %.1f g" % [title_text, grams.value]
		_refresh_estimates()
	grams.value_changed.connect(update)
	update.call(initial_g)
	sources.item_selected.connect(func(_i: int): _source_chosen())
	return {"role": role_key, "label": label, "sources": sources, "grams": grams, "items": []}


func _build_operations(parent: Control) -> void:
	var frame := View.panel(parent, tr("metallurgy_panel.column.operations"), 460)
	frame.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_operations_scroll = View.scrollbox(frame)
	_operations_scroll.name = "FertilizerOperationsScroll"
	var col := View.column(_operations_scroll)
	col.add_theme_constant_override("separation", 4)

	# 1. 塩酸
	hcl_center = View.column(col)
	hcl_center.name = "HclCenter"
	hcl_center.add_theme_constant_override("separation", 4)
	var gen_pair := _formatted_spin(hcl_center, "fertilizer_panel.hcl.temperature", 0, 1000, 10, 550, "HclTemperature")
	hcl_temperature = gen_pair[0]
	hcl_temperature_label = gen_pair[1]
	View.button(hcl_center, tr("fertilizer_panel.hcl.generate"), add_generate_hcl).name = "GenerateHcl"
	hcl_center.add_child(HSeparator.new())
	var inlet_pair := _formatted_spin(hcl_center, "fertilizer_panel.hcl.inlet_temperature", -20, 100, 1, 20, "HclInletTemperature")
	hcl_inlet_temperature = inlet_pair[0]
	hcl_inlet_label = inlet_pair[1]
	var ntu_pair := _formatted_float_spin(hcl_center, "fertilizer_panel.hcl.contact_ntu", -1.0, 20.0, 0.5, 5.0, "HclContactNtu")
	hcl_contact_ntu = ntu_pair[0]
	hcl_contact_label = ntu_pair[1]
	hcl_center.add_child(View.label(tr("fertilizer_panel.hcl.contact_note"), "MutedLabel", true))
	View.button(hcl_center, tr("fertilizer_panel.hcl.absorb"), add_absorb_hcl).name = "AbsorbHcl"
	hcl_center.add_child(HSeparator.new())
	hcl_results = View.column(hcl_center)
	hcl_results.name = "HclResults"
	hcl_results.add_theme_constant_override("separation", 2)

	# 2. 過リン酸石灰
	ssp_center = View.column(col)
	ssp_center.name = "SuperphosphateCenter"
	ssp_center.add_theme_constant_override("separation", 4)
	View.button(ssp_center, tr("fertilizer_panel.superphosphate.mix"), add_mix_superphosphate).name = "MixSuperphosphate"
	ssp_center.add_child(HSeparator.new())
	var cure_pair := _formatted_spin(ssp_center, "fertilizer_panel.superphosphate.days", 0, 400, 1, 14, "SspCureDays")
	ssp_cure_days = cure_pair[0]
	ssp_cure_label = cure_pair[1]
	View.button(ssp_center, tr("fertilizer_panel.superphosphate.cure"), add_cure_superphosphate).name = "CureSuperphosphate"
	ssp_center.add_child(HSeparator.new())
	ssp_results = View.column(ssp_center)
	ssp_results.name = "SuperphosphateResults"
	ssp_results.add_theme_constant_override("separation", 2)

	# 3. 硫安
	as_center = View.column(col)
	as_center.name = "AmmoniumSulfateCenter"
	as_center.add_theme_constant_override("separation", 4)
	View.button(as_center, tr("fertilizer_panel.ammonium_sulfate.combine"), add_combine_ammonia).name = "CombineAmmonia"
	as_center.add_child(HSeparator.new())
	var evap_pair := _formatted_spin(as_center, "fertilizer_panel.ammonium_sulfate.evaporate", 0, 100, 1, 90, "AsEvaporate")
	as_evaporate = evap_pair[0]
	as_evaporate_label = evap_pair[1]
	var cryst_pair := _formatted_spin(as_center, "fertilizer_panel.ammonium_sulfate.temperature", -10, 120, 1, 20, "AsTemperature")
	as_temperature = cryst_pair[0]
	as_temperature_label = cryst_pair[1]
	View.button(as_center, tr("fertilizer_panel.ammonium_sulfate.crystallize"), add_crystallize_ammonium_sulfate).name = "CrystallizeAmmoniumSulfate"
	View.button(as_center, tr("fertilizer_panel.analysis.ammonia_button"), add_assay_ammonia_from_as).name = "AsAmmoniaAssay"
	as_center.add_child(View.label(tr("fertilizer_panel.analysis.ammonia_note"), "MutedLabel", true))
	as_center.add_child(HSeparator.new())
	as_results = View.column(as_center)
	as_results.name = "AmmoniumSulfateResults"
	as_results.add_theme_constant_override("separation", 2)

	# 4. リンの分析
	analysis_center = View.column(col)
	analysis_center.name = "AnalysisCenter"
	analysis_center.add_theme_constant_override("separation", 4)
	analysis_mode = View.option(analysis_center, tr("fertilizer_panel.analysis.extract"))
	analysis_mode.name = "AnalysisMode"
	View.add_option(analysis_mode, tr("fertilizer_panel.analysis.mode.water"), "water")
	View.add_option(analysis_mode, tr("fertilizer_panel.analysis.mode.citrate"), "citrate")
	View.add_option(analysis_mode, tr("fertilizer_panel.analysis.mode.acid"), "acid")
	analysis_mode.select(1)
	View.button(analysis_center, tr("fertilizer_panel.analysis.extract"), add_extract_phosphorus).name = "ExtractPhosphorus"
	View.button(analysis_center, tr("fertilizer_panel.analysis.precipitate"), add_precipitate_phosphorus).name = "PrecipitatePhosphorus"
	var ign_pair := _formatted_spin(analysis_center, "fertilizer_panel.analysis.ignite_temperature", 200, 1200, 10, 700, "AnalysisIgniteTemperature")
	analysis_ignite_temperature = ign_pair[0]
	analysis_ignite_label = ign_pair[1]
	View.button(analysis_center, tr("fertilizer_panel.analysis.ignite"), add_ignite_pyrophosphate).name = "IgnitePyrophosphate"
	View.button(analysis_center, tr("fertilizer_panel.analysis.calculate"), add_calculate_phosphorus).name = "CalculatePhosphorus"
	phosphorus_blank = StudyColumn.blank_check(analysis_center, "PhosphorusBlank")
	View.button(analysis_center, tr("fertilizer_panel.analysis.ammonia_button"), add_assay_ammonia_from_analysis).name = "AnalysisAmmoniaAssay"
	analysis_center.add_child(View.label(tr("fertilizer_panel.analysis.ammonia_note"), "MutedLabel", true))
	analysis_center.add_child(HSeparator.new())
	analysis_results = View.column(analysis_center)
	analysis_results.name = "AnalysisResults"
	analysis_results.add_theme_constant_override("separation", 2)

	# Draft queue
	draft_box = View.column(col)
	draft_box.name = "FertilizerDraft"
	draft_box.add_theme_constant_override("separation", 4)
	draft_box.add_child(HSeparator.new())
	draft_box.add_child(View.label(tr("research_work.draft.title"), "SectionTitle"))
	draft_rows = View.column(draft_box)
	draft_rows.name = "FertilizerDraftRows"
	draft_estimate = View.label("", "MutedLabel", true)
	draft_estimate.name = "DraftEstimate"
	draft_box.add_child(draft_estimate)
	var draft_actions := View.row(draft_box)
	View.button(draft_actions, tr("research_work.draft.request"), request_draft).name = "RequestDraft"
	View.button(draft_actions, tr("research_work.draft.clear"), clear_draft).name = "ClearDraft"


func _build_notebook(parent: Control) -> void:
	var frame := View.panel(parent, tr("recovery_panel.ready.label_10"), 320)
	var scroll := View.scrollbox(frame)
	scroll.name = "FertilizerNotebookScroll"
	var col := View.column(scroll)
	col.add_theme_constant_override("separation", 4)
	study_column = StudyColumn.new(_study_spec())
	study_column.build(col)
	_alias_study_column()
	col.add_child(HSeparator.new())
	records = View.column(col)
	records.name = "FertilizerRecords"
	records.add_theme_constant_override("separation", 1)


## What the shared research column needs of this screen (NOTE2d).
func _study_spec() -> Dictionary:
	return {
		"names": {"claim": "ClaimStatement", "add": "CreateClaim", "predicted": "PredictedValue", "tolerance": "PredictionTolerance", "predict": "RegisterPrediction", "role": "EvidenceRole", "link": "LinkEvidence", "stage": "FertilizerStudy", "limits": "FertilizerLimits"},
		"claim_id": _claim_id,
		"set_claim": func(id: int): session.set_claim(id),
		"result": _notebook_result,
		"own": func(record: Dictionary): return _fertilizer_method(str(record.metadata.get("method", ""))),
		"source": evidence_source,
		"number": {"spin": {"min": 0.0, "max": 100.0, "step": 0.1, "suffix": "%", "value": 17.0},
			"tolerance": {"min": 0.01, "max": 50.0, "step": 0.1, "suffix": "%", "value": 1.5},
			"label": func(v: float): return tr("fertilizer_panel.predict") % ("%.1f" % v),
			"statement": func(v: float): return SavedText.fertilizer_prediction_p2o5(v),
			"unit": func(): return "Fraction", "scale": func(): return 0.01},
	}


func _alias_study_column() -> void:
	claim = study_column.claim
	role = study_column.role
	study_line = study_column.study_line
	study_limits = study_column.study_limits
	predicted_label = study_column.predicted_label
	predicted = study_column.predicted
	tolerance = study_column.tolerance


func _spin(parent: Control, title_text: String, low: float, high: float, step_val: float, initial: float, node_name: String, suffix_text: String = "") -> SpinBox:
	var control := View.number(parent, title_text, low, high, step_val, initial)
	control.name = node_name
	control.suffix = suffix_text
	return control


func _formatted_spin(parent: Control, key: String, low: float, high: float, step_val: float, initial: float, node_name: String) -> Array:
	var line := View.row(parent)
	var label := View.label(tr(key) % int(round(initial)), "MutedLabel", true)
	label.name = node_name + "Label"
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(label)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = low
	spin.max_value = high
	spin.step = step_val
	spin.value = initial
	spin.custom_minimum_size = Vector2(110, 28)
	line.add_child(spin)
	spin.value_changed.connect(func(v: float):
		label.text = tr(key) % int(round(v))
		_refresh_estimates())
	return [spin, label]


func _formatted_float_spin(parent: Control, key: String, low: float, high: float, step_val: float, initial: float, node_name: String) -> Array:
	var line := View.row(parent)
	var label := View.label(tr(key) % ("%.1f" % initial), "MutedLabel", true)
	label.name = node_name + "Label"
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(label)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = low
	spin.max_value = high
	spin.step = step_val
	spin.value = initial
	spin.custom_minimum_size = Vector2(110, 28)
	line.add_child(spin)
	spin.value_changed.connect(func(v: float):
		label.text = tr(key) % ("%.1f" % v)
		_refresh_estimates())
	return [spin, label]


# --- sources (standard stocks, warehouse lots, survey samples) ----------------

func _all_source_rows() -> Array[Dictionary]:
	return [
		hcl_salt_row, hcl_acid_row, hcl_water_row,
		ssp_phosphate_row, ssp_acid_row,
		as_liquor_row, as_acid_row,
		analysis_sample_row,
	]


func _active_source_rows() -> Array[Dictionary]:
	match active_tab:
		"hcl": return [hcl_salt_row, hcl_acid_row, hcl_water_row]
		"superphosphate": return [ssp_phosphate_row, ssp_acid_row]
		"ammonium_sulfate": return [as_liquor_row, as_acid_row]
		"analysis": return [analysis_sample_row]
	return []


func _role_allows_lot(role_key: String, tag: String) -> bool:
	match role_key:
		"salt": return tag in ["salt", "received"]
		"strong_acid": return tag in ["strong_acid", "chamber_acid", "received"]
		"chamber_acid": return tag in ["chamber_acid", "strong_acid", "received"]
		"water": return tag in ["water", "hydrochloric_acid"]
		"phosphate": return tag in ["fl_phosphate_rock", "sc_phosphate_rock", "bone_ash", "field", "received"]
		"ammonia_liquor": return tag in ["ammonia_liquor", "mother_liquor", "ammonium_sulfate", "received"]
		"analysis_sample": return tag in ["superphosphate", "fl_phosphate_rock", "sc_phosphate_rock", "bone_ash", "ammonia_liquor", "ammonium_sulfate", "field", "received"]
	return false


func _role_allows_warehouse(role_key: String, material: String) -> bool:
	match role_key:
		"salt": return material in ["species.legacy_020", "material.common_salt"]
		"strong_acid", "chamber_acid": return material == "material.sulfuric_acid"
		"phosphate": return material in ["material.phosphate_rock", "material.bone_ash", "material.superphosphate"]
		"ammonia_liquor": return material in ["material.retort_liquor", "material.ammonia_liquor", "material.ammonium_sulfate_crystal"]
		"analysis_sample": return material in ["material.phosphate_rock", "material.bone_ash", "material.superphosphate", "material.retort_liquor", "material.ammonia_liquor", "material.ammonium_sulfate_crystal"]
	return false


func _role_allows_survey(role_key: String) -> bool:
	return role_key in ["phosphate", "analysis_sample"]


func _lot_display_name(lot: Dictionary) -> String:
	var tag := str(lot.get("tag", ""))
	if LOT_NAMES.has(tag):
		return tr(LOT_NAMES[tag])
	return Metallurgy.lot_name("", lot.get("material"))


func _render_sources(bench_state: Dictionary) -> void:
	var lots: Array = bench_state.get("lots", [])
	var region := RegionWorkspace.region if RegionWorkspace != null else 1
	var world: Variant = RegionWorkspace.session
	var warehouse: Array = []
	if SandboxWorkspace.active and SandboxWorkspace.session != null and world != null:
		warehouse = SandboxWorkspace.session.warehouse_lots_in(world, region).get("lots", [])
	var surveys: Array = []
	if SandboxWorkspace.active and world != null and world.has_method("metallurgy_samples"):
		surveys = world.metallurgy_samples().get("samples", [])

	var new_product := _new_product(lots)
	for row: Dictionary in _all_source_rows():
		var role_key := str(row.role)
		var control: OptionButton = row.sources
		var previous: Dictionary = row.items[control.selected] if control.selected >= 0 and control.selected < row.items.size() else {}
		control.clear()
		var items: Array[Dictionary] = []

		# Order bench lots so that the role's primary default comes first.
		var ordered_lots := lots.duplicate()
		ordered_lots.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
			return _lot_priority(role_key, str(a.get("tag", "")), str(a.get("id", ""))) < _lot_priority(role_key, str(b.get("tag", "")), str(b.get("id", ""))))

		for lot: Dictionary in ordered_lots:
			var tag := str(lot.get("tag", ""))
			if not _role_allows_lot(role_key, tag): continue
			var id := str(lot.id)
			var grams := Bar.grouped(str(int(round(float(lot.get("kg", 0.0)) * 1000.0))))
			var item_key := "metallurgy_panel.item_standard" if STOCK_IDS.has(id) else ("metallurgy_panel.item_received" if tag in ["field", "received"] else "metallurgy_panel.item_lot")
			var label := tr(item_key) % [_lot_display_name(lot), grams]
			items.append({"kind": "bench", "id": id, "tag": tag, "label": label})
			control.add_item(label)

		for entry: Dictionary in warehouse:
			var mat := str(entry.get("material", ""))
			if not _role_allows_warehouse(role_key, mat) or float(entry.get("kg", 0.0)) <= 0.0: continue
			var item_text := Metallurgy.warehouse_lot_name(entry)
			var label := tr("metallurgy_panel.sample_warehouse") % [item_text, Metallurgy._kg_text(float(entry.kg))]
			items.append({"kind": "warehouse", "region": region, "key": str(entry.get("key", mat)), "label": label})
			control.add_item(label)

		if _role_allows_survey(role_key):
			for survey: Dictionary in surveys:
				var label := tr("metallurgy_panel.sample_survey") % [tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(region), int(survey.get("day", 1))]
				items.append({"kind": "survey", "survey_id": int(survey.id), "label": label})
				control.add_item(label)

		if _role_allows_survey(role_key):
			for entry: Dictionary in Remote.items(tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name):
				items.append(entry)
				control.add_item(str(entry.label))

		row["items"] = items
		var index := 0
		if not (role_key == "analysis_sample" and not items.is_empty() and str(items[0].get("tag", "")) == "superphosphate" and str(previous.get("tag", "")) != "superphosphate"):
			for i in items.size():
				if items[i].get("kind") == previous.get("kind") and items[i].get("id", items[i].get("key", items[i].get("survey_id"))) == previous.get("id", previous.get("key", previous.get("survey_id"))):
					index = i
					break
		if role_key == "analysis_sample" and not new_product.is_empty():
			for i in items.size():
				if str(items[i].get("id", "")) == new_product: index = i
		if not items.is_empty():
			control.select(index)
	_source_chosen()


## The newest batch among the products not listed before ("" without one).
func _new_product(lots: Array) -> String:
	var newest := ""
	var number := -1
	for lot: Dictionary in lots:
		var id := str(lot.get("id", ""))
		if not PRODUCT_TAGS.has(str(lot.get("tag", ""))) or _seen_products.has(id): continue
		_seen_products[id] = true
		var serial := id.get_slice("-", id.get_slice_count("-") - 1)
		if serial.is_valid_int() and int(serial) > number:
			newest = id
			number = int(serial)
	return newest


func _lot_priority(role_key: String, tag: String, id: String) -> int:
	match role_key:
		"salt":
			if tag == "salt": return 0
		"strong_acid":
			if tag == "strong_acid": return 0
			if tag == "chamber_acid": return 1
		"chamber_acid":
			if tag == "chamber_acid": return 0
			if tag == "strong_acid": return 1
		"water":
			if tag == "water": return 0
			if tag == "hydrochloric_acid": return 1
		"phosphate":
			if tag == "fl_phosphate_rock": return 0
			if tag == "sc_phosphate_rock": return 1
			if tag == "bone_ash": return 2
			if tag == "field": return 3
		"ammonia_liquor":
			if tag == "ammonia_liquor": return 0
			if tag == "mother_liquor": return 1
		"analysis_sample":
			if tag == "superphosphate": return 0
			if tag == "fl_phosphate_rock": return 1
			if tag == "sc_phosphate_rock": return 2
			if tag == "bone_ash": return 3
			if tag == "field": return 4
	return 10 if id.begins_with("fert-") else 20


func _selected_survey_row() -> Dictionary:
	for row: Dictionary in _active_source_rows():
		var control: OptionButton = row.sources
		var items: Array = row.items
		if control.selected >= 0 and control.selected < items.size() and str(items[control.selected].get("kind", "")) in ["survey", "remote"]:
			return row
	return {}


func _source_chosen() -> void:
	if receive_button != null:
		receive_button.visible = not _selected_survey_row().is_empty()
	if ship_button != null:
		var chosen := _selected_survey_row()
		var item: Dictionary = chosen.items[chosen.sources.selected] if not chosen.is_empty() else {}
		ship_button.visible = Remote.at_station(item)
		ship_button.text = Remote.ship_text(item)
	_refresh_estimates()


func receive() -> Dictionary:
	var row := _selected_survey_row()
	if row.is_empty() or RegionWorkspace.session == null: return {"ok": false}
	var control: OptionButton = row.sources
	var item: Dictionary = row.items[control.selected]
	var response: Dictionary
	if Remote.is_remote(item):
		response = session.receive_remote_sample(SandboxWorkspace.session, int(item.region), int(item.survey_id))
	else:
		response = session.receive_survey_sample(RegionWorkspace.session, int(item.survey_id))
	if response.get("ok", false):
		var lot_id := str(response.get("lot", ""))
		refresh()
		for idx in row.items.size():
			if str(row.items[idx].get("id", "")) == lot_id:
				row.sources.select(idx)
				break
		_source_chosen()
	else:
		status.text = refusal_text(response)
	return response


## RES2b 「送る」: the sample of the row chosen goes to the central laboratory.
func ship() -> Dictionary:
	var row := _selected_survey_row()
	if row.is_empty(): return {"ok": false}
	var response := Remote.ship(row.items[row.sources.selected])
	if response.get("ok", false):
		refresh()
	else:
		status.text = refusal_text(response)
	return response


func _resolve_row_lot(row: Dictionary, grams_override: float = -1.0) -> Dictionary:
	var control: OptionButton = row.sources
	var items: Array = row.items
	if control.selected < 0 or control.selected >= items.size():
		return {"ok": false, "error": {"kind": "fertilizer", "code": "short"}}
	var item: Dictionary = items[control.selected]
	var kind := str(item.get("kind", ""))
	if kind == "bench":
		return {"ok": true, "id": str(item.id)}
	if kind == "survey" or kind == "remote":
		var received := receive()
		if not received.get("ok", false): return received
		return {"ok": true, "id": str(received.get("lot", ""))}
	if kind == "warehouse":
		var grams := grams_override if grams_override > 0.0 else float((row.grams as SpinBox).value)
		var issued: Dictionary = session.receive_warehouse_lot(SandboxWorkspace.session, RegionWorkspace.session, int(item.region), str(item.key), grams)
		if not issued.get("ok", false): return issued
		return {"ok": true, "id": str(issued.get("lot", ""))}
	return {"ok": false, "error": {"kind": "fertilizer", "code": "input"}}


# --- draft steps & operations -------------------------------------------------

func add_generate_hcl() -> Dictionary:
	var salt := _resolve_row_lot(hcl_salt_row)
	if not salt.get("ok", false): return _fail(salt)
	var acid := _resolve_row_lot(hcl_acid_row)
	if not acid.get("ok", false): return _fail(acid)
	return _push_draft({
		"action": "generate_hcl",
		"label": tr("fertilizer_panel.hcl.generate"),
		"step": {
			"kind": "generate_hcl",
			"salt": str(salt.id),
			"salt_grams": float((hcl_salt_row.grams as SpinBox).value),
			"acid": str(acid.id),
			"acid_grams": float((hcl_acid_row.grams as SpinBox).value),
			"temperature_c": float(hcl_temperature.value),
		},
	})


func add_absorb_hcl() -> Dictionary:
	var water := _resolve_row_lot(hcl_water_row)
	if not water.get("ok", false): return _fail(water)
	return _push_draft({
		"action": "absorb_hcl",
		"label": tr("fertilizer_panel.hcl.absorb"),
		"step": {
			"kind": "absorb_hcl",
			"absorbent": str(water.id),
			"water_grams": float((hcl_water_row.grams as SpinBox).value),
			"inlet_temperature_c": float(hcl_inlet_temperature.value),
			"contact_ntu": float(hcl_contact_ntu.value),
		},
	})


func add_mix_superphosphate() -> Dictionary:
	var phosphate := _resolve_row_lot(ssp_phosphate_row)
	if not phosphate.get("ok", false): return _fail(phosphate)
	var acid := _resolve_row_lot(ssp_acid_row)
	if not acid.get("ok", false): return _fail(acid)
	return _push_draft({
		"action": "mix_superphosphate",
		"label": tr("fertilizer_panel.superphosphate.mix"),
		"step": {
			"kind": "mix_superphosphate",
			"phosphate": str(phosphate.id),
			"phosphate_grams": float((ssp_phosphate_row.grams as SpinBox).value),
			"acid": str(acid.id),
			"acid_grams": float((ssp_acid_row.grams as SpinBox).value),
		},
	})


func add_cure_superphosphate() -> Dictionary:
	return _push_draft({
		"action": "cure_superphosphate",
		"label": tr("fertilizer_panel.superphosphate.cure"),
		"step": {
			"kind": "cure_superphosphate",
			"days": float(ssp_cure_days.value),
		},
	})


func add_combine_ammonia() -> Dictionary:
	var liquor := _resolve_row_lot(as_liquor_row)
	if not liquor.get("ok", false): return _fail(liquor)
	return _push_draft({
		"action": "combine_ammonia",
		"label": tr("fertilizer_panel.ammonium_sulfate.combine"),
		"step": {
			"kind": "combine_ammonia",
			"into": str(liquor.id),
			"grams": float(as_recycle_grams.value),
		},
	})


func add_crystallize_ammonium_sulfate() -> Dictionary:
	var liquor := _resolve_row_lot(as_liquor_row)
	if not liquor.get("ok", false): return _fail(liquor)
	var acid := _resolve_row_lot(as_acid_row)
	if not acid.get("ok", false): return _fail(acid)
	return _push_draft({
		"action": "crystallize_ammonium_sulfate",
		"label": tr("fertilizer_panel.ammonium_sulfate.crystallize"),
		"step": {
			"kind": "crystallize_ammonium_sulfate",
			"liquor": str(liquor.id),
			"liquor_grams": float((as_liquor_row.grams as SpinBox).value),
			"acid": str(acid.id),
			"acid_grams": float((as_acid_row.grams as SpinBox).value),
			"evaporate_percent": float(as_evaporate.value),
			"temperature_c": float(as_temperature.value),
		},
	})


func add_extract_phosphorus() -> Dictionary:
	var sample_id := "auto:superphosphate"
	var control: OptionButton = analysis_sample_row.sources
	if control.selected >= 0 and control.selected < analysis_sample_row.items.size():
		var solved := _resolve_row_lot(analysis_sample_row)
		if not solved.get("ok", false): return _fail(solved)
		sample_id = str(solved.id)
	return _push_draft({
		"action": "extract_phosphorus",
		"label": tr("fertilizer_panel.analysis.extract"),
		"step": {
			"kind": "extract_phosphorus",
			"sample": sample_id,
			"sample_grams": float((analysis_sample_row.grams as SpinBox).value),
			"mode": str(View.value(analysis_mode)),
		},
	})


func add_precipitate_phosphorus() -> Dictionary:
	return _push_draft({
		"action": "precipitate_phosphorus",
		"label": tr("fertilizer_panel.analysis.precipitate"),
		"step": {"kind": "precipitate_phosphorus"},
	})


func add_ignite_pyrophosphate() -> Dictionary:
	return _push_draft({
		"action": "ignite_pyrophosphate",
		"label": tr("fertilizer_panel.analysis.ignite"),
		"step": {
			"kind": "ignite_pyrophosphate",
			"temperature_c": float(analysis_ignite_temperature.value),
		},
	})


func add_calculate_phosphorus() -> Dictionary:
	return _with_blank(phosphorus_blank, _push_draft({
		"action": "calculate_phosphorus",
		"label": tr("fertilizer_panel.analysis.calculate"),
		"step": {"kind": "calculate_phosphorus"},
	}))


func add_assay_ammonia_from_as() -> Dictionary:
	var raw := float((as_liquor_row.grams as SpinBox).value)
	var sample_grams := 20.0 if raw > 50.0 else raw
	return _add_assay_ammonia_row(as_liquor_row, sample_grams)


func add_assay_ammonia_from_analysis() -> Dictionary:
	return _add_assay_ammonia_row(analysis_sample_row, float((analysis_sample_row.grams as SpinBox).value))


func _add_assay_ammonia_row(row: Dictionary, grams: float) -> Dictionary:
	var sample := _resolve_row_lot(row, grams)
	if not sample.get("ok", false): return _fail(sample)
	return _push_draft({
		"action": "assay_ammonia",
		"label": tr("fertilizer_panel.analysis.ammonia_button"),
		"step": {
			"kind": "assay_ammonia",
			"lot": str(sample.id),
			"grams": grams,
		},
	})


func add_titrate() -> Dictionary:
	return _with_blank(titration_blank, _push_draft({
		"action": "titrate_acid",
		"label": tr("fertilizer_panel.titrate"),
		"step": {
			"kind": "titrate_acid",
			"lot": "auto:" + active_tab,
			"grams": float(titrate_grams.value),
		},
	}))


## NOTE2d: with 「空試験も行う」, the analysis' blank follows it in the draft.
func _with_blank(check: CheckBox, response: Dictionary) -> Dictionary:
	if not check.button_pressed or not response.get("ok", false): return response
	var analysis: Dictionary = draft.back()
	return _push_draft({
		"action": str(analysis.action),
		"label": View.blank_text(str(analysis.label)),
		"step": StudyColumn.blank_step(analysis.step),
	})


func add_observe() -> Dictionary:
	return _push_draft({
		"action": "observe_fertilizer",
		"label": tr("fertilizer_panel.observe"),
		"step": {
			"kind": "observe",
			"lot": "auto:" + active_tab,
		},
	})


func add_weigh() -> Dictionary:
	return _push_draft({
		"action": "weigh_fertilizer",
		"label": tr("fertilizer_panel.weigh"),
		"step": {
			"kind": "weigh",
			"lot": "auto:" + active_tab,
		},
	})


func _fail(response: Dictionary) -> Dictionary:
	status.text = refusal_text(response)
	return response


func _push_draft(entry: Dictionary) -> Dictionary:
	status.text = ""
	draft.append(entry)
	_render_draft()
	_refresh_estimates()
	return {"ok": true, "draft": true}


func clear_draft() -> void:
	draft.clear()
	_render_draft()
	_refresh_estimates()


func _draft_steps() -> Array:
	var out: Array = []
	for item: Dictionary in draft:
		out.append(item.step)
	return out


func draft_action(steps: Array) -> String:
	for step: Dictionary in steps:
		var kind := StudyColumn.kind_of(step)
		if kind in [
			"generate_hcl", "absorb_hcl",
			"mix_superphosphate", "cure_superphosphate",
			"crystallize_ammonium_sulfate", "combine_ammonia",
			"extract_phosphorus", "precipitate_phosphorus", "ignite_pyrophosphate", "calculate_phosphorus",
			"titrate_acid",
		]:
			return kind
	return str(draft[0].action) if not draft.is_empty() else "observe_fertilizer"


func _render_draft() -> void:
	if draft_rows == null: return
	View.clear(draft_rows)
	for index in draft.size():
		var line := View.row(draft_rows)
		line.name = "DraftStep_%d" % (index + 1)
		var text := View.label(tr("research_work.draft.number") % (index + 1) + " " + str(draft[index].label), "MonoLabel", true)
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(text)
	draft_box.visible = not draft.is_empty()


func request_draft() -> Dictionary:
	var steps := _draft_steps()
	if steps.is_empty(): return {"ok": false}
	var action := draft_action(steps)
	var encoded := JSON.stringify(steps)
	if not Work.active():
		var worked: Dictionary = session.work_now(encoded)
		if not worked.get("ok", false):
			_worked(worked)
			return worked
		var stages: Array = worked.get("stages", [])
		var restored: Dictionary = session.restore_json(str(stages[stages.size() - 1]), NotebookWorkspace.notebook)
		clear_draft()
		_worked(restored)
		return restored
	if SandboxWorkspace.background_compute:
		_working = true
		var anchor: Control = find_child("RequestDraft", true, false)
		if anchor != null:
			_preparing = Work.ResearchJobs.preparing_label(anchor.get_parent())
		refresh()
		var begun := Work.start_request(session, KEY, "steps", [encoded], action, 1, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if response.get("ok", false): clear_draft()
			_worked(response))
		if not begun.get("ok", false):
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			_worked(begun)
		return begun
	var worked: Dictionary = session.work_now(encoded)
	if not worked.get("ok", false):
		_worked(worked)
		return worked
	var requested := SandboxWorkspace.research_request_panel(KEY, str(worked.before), worked.stages, action)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = Work.ResearchJobs.refusal_text(requested)
	else:
		clear_draft()
	_worked(requested)
	return requested


func _worked(response: Dictionary) -> void:
	_estimated.clear()
	refresh()
	status.text = "" if response.get("ok", false) else refusal_text(response)


func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	var remote := Remote.refusal_text(response)
	if not remote.is_empty(): return remote
	if REFUSALS.has(code):
		return tr(REFUSALS[code])
	return str(error.get("message", tr("fertilizer_panel.refusal.input")))


# --- estimates (main thread & UI3 background thread) --------------------------

func _estimate(steps: Array) -> String:
	if steps.is_empty():
		_discard_estimate()
		return ""
	var key := JSON.stringify(steps) + str(session.export_json().length()) + "@" + str(_day)
	if _estimated.has("draft") and _estimated["draft"][0] == key:
		return _estimated["draft"][1]
	if SandboxWorkspace.background_compute and SandboxWorkspace.session != null:
		if str(_estimating.get("key", "")) == key: return ""
		_discard_estimate()
		var begun: Dictionary = session.start_estimate(JSON.stringify(steps))
		if begun.get("ok", false):
			_estimating = {"key": key, "stage": "steps", "ticket": int(begun.ticket)}
			set_process(true)
		return ""
	var text := ""
	var worked: Dictionary = session.work_now(JSON.stringify(steps))
	if worked.get("ok", false):
		text = Work.estimate_text(SandboxWorkspace.research_estimate_panel(KEY, str(worked.before), worked.stages))
	_estimated["draft"] = [key, text]
	return text


func _process(_delta: float) -> void:
	if _estimating.is_empty():
		set_process(false)
		return
	if str(_estimating.stage) == "steps":
		var worked: Dictionary = session.poll_estimate(int(_estimating.ticket))
		if worked.get("pending", false): return
		var begun: Dictionary = SandboxWorkspace.session.start_research_estimate_panel(KEY, 1, str(worked.get("before", "")), JSON.stringify(worked.get("stages", []))) if worked.get("ok", false) else {}
		if not begun.get("ok", false):
			_finish_estimate(str(_estimating.key), "")
			return
		_estimating["stage"] = "research"
		_estimating["ticket"] = int(begun.ticket)
	else:
		var estimate: Dictionary = SandboxWorkspace.session.poll_research_estimate_panel(int(_estimating.ticket))
		if estimate.get("pending", false): return
		_finish_estimate(str(_estimating.key), Work.estimate_text(estimate))


func _finish_estimate(key: String, text: String) -> void:
	_estimating.clear()
	_estimated["draft"] = [key, text]
	if draft_estimate != null and Work.pending(KEY).is_empty() and not _working:
		draft_estimate.text = text
		draft_estimate.visible = not text.is_empty()


func _discard_estimate() -> void:
	if _estimating.is_empty(): return
	var stage := str(_estimating.stage)
	var ticket := int(_estimating.ticket)
	_estimating.clear()
	if stage == "steps":
		session.discard_estimate(ticket)
	elif SandboxWorkspace.session != null:
		SandboxWorkspace.session.discard_research_estimate_panel(ticket)


func _exit_tree() -> void:
	_discard_estimate()


func _refresh_estimates() -> void:
	if draft_estimate == null: return
	var shown := Work.active() and Work.pending(KEY).is_empty() and not _working and not draft.is_empty()
	draft_estimate.text = _estimate(_draft_steps()) if shown else ""
	draft_estimate.visible = shown and not draft_estimate.text.is_empty()


# --- the notebook column ------------------------------------------------------

func create_claim() -> Dictionary:
	return study_column.create_claim()


func predict() -> Dictionary:
	return study_column.predict()


func link_evidence() -> Dictionary:
	return study_column.link_evidence()


func _claim_id() -> int:
	var id: Variant = session.get_state().get("claim")
	return int(id) if id != null else 0


func _claim() -> Dictionary:
	return study_column.claim_item()


func _notebook_result(response: Dictionary) -> Dictionary:
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response


func evidence_source() -> Dictionary:
	if NotebookWorkspace.notebook == null: return {}
	var listed: Array = NotebookWorkspace.notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		var method := str(record.metadata.get("method", ""))
		if not _fertilizer_method(method): continue
		var titration: Dictionary = {}
		for step_index in record.steps.size():
			var step: Dictionary = record.steps[step_index]
			var measured: Array = step.report.get("measurements", [])
			for datum in measured.size():
				var instrument := str(measured[datum].get("instrument", ""))
				if instrument == "fert-phosphorus-analysis":
					return {
						"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}},
						"rationale": SavedText.FERTILIZER_RATIONALE_PHOSPHORUS,
					}
				if instrument == "fert-burette":
					titration = {
						"source": {"record": record.metadata.id, "step": step_index, "datum": {"Measurement": datum}},
						"rationale": SavedText.FERTILIZER_TITRATION,
					}
		if not titration.is_empty():
			return titration
	return {}


static func _fertilizer_method(method: String) -> bool:
	for exact in [
		SavedText.FERTILIZER_HCL_ABSORB,
		SavedText.FERTILIZER_SSP_MIX,
		SavedText.FERTILIZER_AMMONIUM_SULFATE,
		SavedText.FERTILIZER_TITRATION,
	]:
		if method == exact: return true
	for template in [
		SavedText.FERTILIZER_HCL_GENERATE,
		SavedText.FERTILIZER_SSP_CURE,
		SavedText.FERTILIZER_PHOSPHORUS_ASSAY,
	]:
		if method.begins_with(template.split("{")[0]): return true
	return method.begins_with(SavedText.WORK_PANEL_NAME.format({"panel": KEY, "action": ""}))


func _render_records() -> void:
	if records == null: return
	View.clear(records)
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null: return
	var dates: Dictionary = SandboxWorkspace.session.research_record_dates() if SandboxWorkspace.active and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_record_dates") else {}
	var shown := 0
	var listed: Array = notebook.get_state().get("records", [])
	for index in range(listed.size() - 1, -1, -1):
		var record: Dictionary = listed[index]
		var method := str(record.metadata.get("method", ""))
		if not _fertilizer_method(method): continue
		var id := int(record.metadata.id)
		var line := View.label(SavedText.display(method), "", true)
		line.name = "FertilizerRecord_%d" % id
		records.add_child(line)
		var span: Variant = dates.get("records", {}).get(str(id))
		if span is Dictionary:
			var when := View.label(tr("research_work.notebook.dates") % [int(span.started_day), int(span.completed_day)], "MutedLabel")
			when.name = "FertilizerRecordDates_%d" % id
			records.add_child(when)
		shown += 1
		if shown >= 6: break
	study_column.render()


# --- results & refresh --------------------------------------------------------

func refresh() -> void:
	if session == null: return
	if SandboxWorkspace.active:
		_day = int(SandboxWorkspace.state().get("day", 0))
	var state: Dictionary = session.get_state()
	var bench_state: Dictionary = state.get("bench", {}) if state.get("bench") is Dictionary else {}
	if nitric != null and nitric.visible: nitric.refresh()
	var job := Work.pending(KEY)
	# The nitric tab's work is its own (it locks itself).
	Work.lock(_columns, not job.is_empty() or _working, [])
	pending_line.text = Work.pending_text(job) if not job.is_empty() else ""
	pending_line.visible = not pending_line.text.is_empty() and active_tab != "nitric"
	if not job.is_empty():
		status.text = pending_line.text
	elif status.text == _pending_text:
		status.text = ""
	_pending_text = pending_line.text
	_render_sources(bench_state)
	_render_hcl_results(bench_state)
	_render_ssp_results(bench_state)
	_render_as_results(bench_state)
	_render_analysis_results(bench_state)
	_render_draft()
	_render_records()
	_refresh_estimates()


static func _grams(reading: Dictionary) -> String:
	return "%.2f" % (float(reading.value) * 1000.0)


static func _ml(reading: Dictionary) -> String:
	return "%.2f" % (float(reading.value) * 1e6)


func _add_weighed_lines(box: VBoxContainer, bench_state: Dictionary, tags: Array) -> void:
	for entry: Dictionary in bench_state.get("weighed", []):
		var tag := str(entry.get("tag", ""))
		if not tags.has(tag) or not LOT_NAMES.has(tag): continue
		var line := View.label("%s　%s" % [tr(LOT_NAMES[tag]), tr("fertilizer_panel.reading.balance") % _grams(entry.reading)], "MonoLabel", true)
		line.name = "Weighed_" + tag
		box.add_child(line)


func _add_lot_lines(box: VBoxContainer, bench_state: Dictionary, tags: Array) -> void:
	for lot: Dictionary in bench_state.get("lots", []):
		var tag := str(lot.get("tag", ""))
		if not tags.has(tag) or not LOT_NAMES.has(tag): continue
		var already := false
		for entry: Dictionary in bench_state.get("weighed", []):
			if str(entry.get("tag", "")) == tag: already = true
		if already: continue
		var grams := "%.2f" % (float(lot.get("kg", 0.0)) * 1000.0)
		var line := View.label("%s　%s" % [tr(LOT_NAMES[tag]), tr("fertilizer_panel.reading.balance") % grams], "MonoLabel", true)
		line.name = "Lot_" + tag
		box.add_child(line)


func _add_seen_lines(box: VBoxContainer, bench_state: Dictionary, tags: Array) -> void:
	for entry: Dictionary in bench_state.get("seen", []):
		var tag := str(entry.get("tag", ""))
		if not tags.has(tag) or not LOT_NAMES.has(tag): continue
		var text := View.fertilizer_observation_text(tr(LOT_NAMES[tag]), entry.get("view"))
		if text.is_empty(): continue
		var line := View.label(text, "", true)
		line.name = "Seen_" + tag
		box.add_child(line)


func _add_titration_lines(box: VBoxContainer, bench_state: Dictionary, tags: Array) -> void:
	var titr: Variant = bench_state.get("titration")
	if not titr is Dictionary or not tags.has(str(titr.get("tag", ""))): return
	var tag := str(titr.tag)
	var name_text := tr(LOT_NAMES.get(tag, "fertilizer_panel.titrate"))
	var sample_line := View.label("%s　%s" % [name_text, tr("fertilizer_panel.reading.balance") % _grams(titr.sample)], "MonoLabel", true)
	sample_line.name = "TitrationSample"
	box.add_child(sample_line)
	var burette_line := View.label(tr("fertilizer_panel.reading.burette") % _ml(titr.burette), "MonoLabel", true)
	burette_line.name = "TitrationBurette"
	box.add_child(burette_line)
	if bool(titr.get("at_once", false)):
		var once := View.label(tr("fertilizer_panel.observation.titrated_at_once"), "", true)
		once.name = "TitratedAtOnce"
		box.add_child(once)
	elif titr.get("hcl_percent") != null:
		var hcl := View.label(tr("fertilizer_panel.reading.hcl") % ("%.1f" % float(titr.hcl_percent)), "MonoLabel", true)
		hcl.name = "HclStrength"
		box.add_child(hcl)
	if bench_state.get("titration_blank") is Array:
		for reading: Dictionary in bench_state.titration_blank:
			var blank := View.label(View.blank_text(tr("fertilizer_panel.reading.burette") % _ml(reading)), "MonoLabel", true)
			blank.name = "TitrationBlankTest"
			box.add_child(blank)


func _render_hcl_results(bench_state: Dictionary) -> void:
	if hcl_results == null: return
	View.clear(hcl_results)
	var tags := ["hydrochloric_acid", "tail_gas", "salt_cake", "hcl_gas"]
	_add_weighed_lines(hcl_results, bench_state, tags)
	_add_lot_lines(hcl_results, bench_state, ["tail_gas", "hcl_gas"])
	_add_seen_lines(hcl_results, bench_state, tags)
	_add_titration_lines(hcl_results, bench_state, ["hydrochloric_acid", "strong_acid", "chamber_acid"])
	hcl_results.add_child(View.label(tr("fertilizer_panel.note.hcl"), "MutedLabel", true))


func _render_ssp_results(bench_state: Dictionary) -> void:
	if ssp_results == null: return
	View.clear(ssp_results)
	var tags := ["superphosphate", "fl_phosphate_rock", "sc_phosphate_rock", "bone_ash", "field"]
	_add_weighed_lines(ssp_results, bench_state, tags)
	_add_seen_lines(ssp_results, bench_state, tags)
	_add_titration_lines(ssp_results, bench_state, ["superphosphate"])
	ssp_results.add_child(View.label(tr("fertilizer_panel.note.superphosphate"), "MutedLabel", true))


func _render_as_results(bench_state: Dictionary) -> void:
	if as_results == null: return
	View.clear(as_results)
	var tags := ["ammonium_sulfate", "mother_liquor", "ammonia_liquor"]
	_add_weighed_lines(as_results, bench_state, tags)
	_add_lot_lines(as_results, bench_state, ["mother_liquor"])
	var run: Variant = bench_state.get("ammonium_sulfate")
	if run is Dictionary and bool(run.get("undersaturated", false)):
		var line := View.label(tr("fertilizer_panel.observation.undersaturated"), "", true)
		line.name = "UndersaturatedLine"
		as_results.add_child(line)
	_add_seen_lines(as_results, bench_state, tags)
	_add_titration_lines(as_results, bench_state, ["mother_liquor"])
	_add_ammonia_assay_lines(as_results, bench_state)
	as_results.add_child(View.label(tr("fertilizer_panel.note.ammonium_sulfate"), "MutedLabel", true))


func _add_ammonia_assay_lines(box: VBoxContainer, bench_state: Dictionary) -> void:
	var am: Variant = bench_state.get("ammonia_assay")
	if not am is Dictionary: return
	if am.get("nh3_percent") != null:
		var nh3_line := View.label(tr("fertilizer_panel.analysis.nh3_line") % ("%.2f" % float(am.nh3_percent)), "MonoLabel", true)
		nh3_line.name = box.name + "_AssayNh3"
		box.add_child(nh3_line)
	if am.get("n_percent") != null:
		var n_line := View.label(tr("fertilizer_panel.analysis.n_line") % ("%.2f" % float(am.n_percent)), "MonoLabel", true)
		n_line.name = box.name + "_AssayN"
		box.add_child(n_line)


func _render_analysis_results(bench_state: Dictionary) -> void:
	if analysis_results == null: return
	View.clear(analysis_results)
	var phos: Variant = bench_state.get("phosphorus")
	if phos is Dictionary:
		if phos.get("sample") is Dictionary:
			var s_line := View.label(tr("fertilizer_panel.reading.balance") % _grams(phos.sample), "MonoLabel", true)
			s_line.name = "AssaySampleBalance"
			analysis_results.add_child(s_line)
		if bool(phos.get("precipitated", false)):
			var p_line := View.label(tr("fertilizer_panel.name.precipitate"), "", true)
			p_line.name = "AssayPrecipitate"
			analysis_results.add_child(p_line)
		if phos.get("ignited") is Dictionary:
			var i_line := View.label("%s　%s" % [tr("fertilizer_panel.name.ignited"), tr("fertilizer_panel.reading.balance") % _grams(phos.ignited)], "MonoLabel", true)
			i_line.name = "AssayIgnitedBalance"
			analysis_results.add_child(i_line)
		if phos.get("p2o5_percent") != null and phos.get("p_percent") != null:
			var from_key: String = FROM_MODES.get(str(phos.get("mode", "citrate")), "fertilizer_panel.reading.from.citrate")
			var p2o5_line := View.label(tr("fertilizer_panel.reading.p2o5") % ["%.1f" % float(phos.p2o5_percent), tr(from_key)], "MonoLabel", true)
			p2o5_line.name = "AssayP2o5"
			analysis_results.add_child(p2o5_line)
			var p_line := View.label(tr("fertilizer_panel.reading.p") % ("%.1f" % float(phos.p_percent)), "MonoLabel", true)
			p_line.name = "AssayP"
			analysis_results.add_child(p_line)
	if bench_state.get("phosphorus_blank") is Array and phos is Dictionary:
		var from_blank: String = FROM_MODES.get(str(phos.get("mode", "citrate")), "fertilizer_panel.reading.from.citrate")
		for reading: Dictionary in bench_state.phosphorus_blank:
			var blank := View.label(View.blank_text(tr("fertilizer_panel.reading.p2o5") % ["%.2f" % (float(reading.value) * 100.0), tr(from_blank)]), "MonoLabel", true)
			blank.name = "AssayBlankTest"
			analysis_results.add_child(blank)
	_add_seen_lines(analysis_results, bench_state, ["ignited", "precipitate", "extract"])
	_add_ammonia_assay_lines(analysis_results, bench_state)
	analysis_results.add_child(View.label(tr("fertilizer_panel.note.analysis"), "MutedLabel", true))
