extends PanelContainer
## R1 controls only. Native sessions own chemistry, measurement and evidence.
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
var mode := "lab"
var session: RefCounted
var lime: SpinBox
var milk_fraction: SpinBox
var lime_tanks: SpinBox
var lime_residence: SpinBox
var lime_guidance: Label
var lime_unvalidated: Label
var _lime_stage: Dictionary = {}
var temperature: SpinBox
var stages: SpinBox
var absorber_temperature: SpinBox
var absorber_stages: SpinBox
var absorber_water: SpinBox
var acid_volume: SpinBox
var steam: SpinBox
var minutes: SpinBox
var steam_enabled: CheckBox
var blank: CheckBox
var dose: SpinBox
var endpoint: SpinBox
var claim: LineEdit
var expected: SpinBox
var tolerance: SpinBox
var tolerance_limit: Label
var liquor_limit: Label
var role: OptionButton
var status: Label
var lab_result: Label
var pilot_result: Label
var study_result: Label
var center_scroll: ScrollContainer
var right_scroll: ScrollContainer
var result: Dictionary = {}
var stripper_design: VBoxContainer
var absorber_design: VBoxContainer
var prediction_text: Label
## R3c.1: the mother-liquor pilot's recovery estimate, below the limestone.
var recovery_prediction_text: Label
var tower_result: Label
## R3b 「母液（炭酸化塔から）」: the pre-heater study (PreheaterSession) runs
## beside R1's standard sample; the sample picker chooses between them.
var preheater: RefCounted
var sample_picker: OptionButton
var standard_only: Array[Control] = []
var liquor_box: VBoxContainer
var liquor_reagents: Label
var liquor_result: Label
var gas_wash: CheckBox
var lime_amount: SpinBox
var bottle_picker: OptionButton
var preheater_box: VBoxContainer
var preheater_stages: SpinBox
var liquor_expected: SpinBox
var liquor_tolerance: SpinBox
var standard_reagents: Label
var standard_claim := ""
var calculate_liquor: Button
var left_scroll: ScrollContainer
## True while a whole set of conditions is loaded: no prediction in between.
var _loading := false
var distill_button: Button
## RT1b-2: the estimate above the experiment buttons, the pilot's run days.
const Work = preload("res://scripts/research_panel_work.gd")
## UI3: an experiment is being carried out off the main thread, and
## 「依頼の準備をしています…」 below its button meanwhile.
var _working := false
var _preparing: Label
## The button of each experiment (the label goes below it).
const EXPERIMENT_BUTTONS := {"run_test_tower": "RunTestTower", "distill": "DistillAmmonia", "run_pilot": "RunRecoveryPilot",
	"distill_without_lime": "DistillWithoutLime", "distill_with_lime": "DistillWithLime", "weigh_precipitate": "WeighPrecipitate"}
var work_estimate: Label
var work_days: SpinBox
var _estimated := ""

## P4a: placed under the screen heading over a dimmed screen (overlay_panel.gd).
static func open(parent: Node, context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.mode = context
	panel.name = "AmmoniaRecoveryPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel

func _ready() -> void:
	session = NotebookWorkspace.ensure_recovery()
	preheater = NotebookWorkspace.ensure_preheater()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("recovery_panel.ready.label") if mode == "tower" else tr("recovery_panel.ready.label_2"), "PanelTitle"))
	if mode != "tower":
		View.button(header, tr("recovery_panel.ready.label"), func():
			open(get_parent().get_parent(), "tower")
			get_parent().queue_free()).name = "OpenTestTower"
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseRecoveryPanel"

	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 20)
	left_scroll = View.scrollbox(body)
	var left := View.column(left_scroll)
	left.custom_minimum_size.x = 280
	sample_picker = View.option(left, tr("recovery_panel.preheater.sample"))
	sample_picker.name = "RecoverySample"
	View.add_option(sample_picker, tr("recovery_panel.preheater.sample_standard"), "standard")
	View.add_option(sample_picker, tr("recovery_panel.preheater.sample_liquor"), "liquor")
	sample_picker.get_parent().get_child(sample_picker.get_index() - 1).visible = mode != "tower"
	sample_picker.visible = mode != "tower"
	preheater_box = View.column(left)
	preheater_box.name = "PreheaterControls"
	preheater_box.add_child(View.label(tr("recovery_panel.preheater.heading"), "SectionTitle"))
	preheater_box.add_child(View.label(tr("recovery_panel.preheater.description"), "NoteLabel", true))
	preheater_stages = _number(preheater_box, tr("recovery_panel.preheater.stages_label"), 0, 16, 1, 0)
	preheater_stages.name = "PreheaterStages"
	preheater_stages.value_changed.connect(func(_value): _render_preheater_stages())
	_render_preheater_stages()
	preheater_box.visible = false
	left.add_child(View.label(tr("recovery_panel.ready.label_3"), "SectionTitle"))
	lime = _number(left, tr("recovery_panel.ready.lime"), 0, 2, 0.05, 1)
	lime_guidance = View.label(tr("recovery_panel.lime_stage.guidance"), "MutedLabel", true)
	lime_guidance.name = "LimeComparisonGuidance"
	left.add_child(lime_guidance)
	left.add_child(View.label(tr("recovery_panel.lime_stage.heading"), "SectionTitle"))
	milk_fraction = _number(left, tr("recovery_panel.lime_stage.milk"), 10, 40, 1, 25)
	milk_fraction.name = "LimeMilkFraction"
	lime_tanks = _number(left, tr("recovery_panel.lime_stage.tanks"), 1, 6, 1, 3)
	lime_tanks.name = "LimeTankCount"
	lime_residence = _number(left, tr("recovery_panel.lime_stage.time"), 5, 120, 1, 30)
	lime_residence.name = "LimeResidenceMinutes"
	var particles := View.label(tr("recovery_panel.lime_stage.particles"), "MutedLabel", true)
	particles.name = "LimeParticleEstimate"
	left.add_child(particles)
	for control: SpinBox in [milk_fraction, lime_tanks, lime_residence]:
		control.value_changed.connect(func(_value): _refresh_prediction())
	temperature = _number(left, tr("recovery_panel.ready.temperature"), 25, 100, 1, 80)
	stages = _number(left, tr("recovery_panel.ready.stages"), 1, 128, 1, 1)
	stages.editable = mode in ["pilot", "tower"]
	stripper_design = ContactorPicker.new()
	left.add_child(stripper_design)
	stripper_design.visible = mode in ["pilot", "tower"]
	stripper_design.changed.connect(_design_changed)
	steam = _number(left, tr("recovery_panel.ready.steam"), 0, 100, 0.000001, 0.2)
	minutes = _number(left, tr("recovery_panel.ready.minutes"), 1, 240, 1, 60)
	steam_enabled = CheckBox.new()
	steam_enabled.text = tr("recovery_panel.ready.steam_enabled_text")
	steam_enabled.button_pressed = true
	left.add_child(steam_enabled)
	left.add_child(View.label(tr("recovery_panel.ready.label_4") if mode == "pilot" else tr("recovery_panel.ready.label_5"), "SectionTitle"))
	absorber_temperature = _number(left, tr("recovery_panel.ready.temperature") if mode == "pilot" else tr("recovery_panel.ready.text"), 0, 100, 1, 25)
	absorber_stages = _number(left, tr("recovery_panel.ready.stages"), 1, 128, 1, 2 if mode == "pilot" else 1)
	absorber_stages.editable = mode == "pilot"
	absorber_design = ContactorPicker.new()
	left.add_child(absorber_design)
	absorber_design.visible = mode == "pilot"
	absorber_design.changed.connect(_design_changed)
	absorber_water = _number(left, tr("recovery_panel.ready.absorber_water"), 0.1, 10, 0.1, 1)
	acid_volume = _number(left, tr("recovery_panel.ready.acid_volume"), 20, 500, 1, 100)
	absorber_water.visible = mode == "pilot"
	absorber_water.get_parent().get_child(absorber_water.get_index()-1).visible = mode == "pilot"
	acid_volume.visible = mode != "pilot"
	acid_volume.get_parent().get_child(acid_volume.get_index()-1).visible = mode != "pilot"
	prediction_text = View.label(tr("recovery_panel.ready.prediction_text"), "NoteLabel", true)
	prediction_text.name = "RecoveryKnowledgePrediction"
	left.add_child(prediction_text)
	left.move_child(prediction_text, 2)
	recovery_prediction_text = View.label("", "NoteLabel", true)
	recovery_prediction_text.name = "RecoveryLiquorRecoveryPrediction"
	recovery_prediction_text.visible = false
	left.add_child(recovery_prediction_text)
	left.move_child(recovery_prediction_text, 3)
	var apply_button := View.button(left, tr("recovery_panel.ready.button_2"), apply_conditions)
	apply_button.name = "ApplyRecoveryConditions"
	center_scroll = View.scrollbox(body)
	var center := View.column(center_scroll)
	center.custom_minimum_size.x = 330
	center.add_child(View.label(tr("recovery_panel.ready.label") if mode == "tower" else (tr("recovery_panel.ready.label_2") if mode == "pilot" else tr("recovery_panel.ready.label_6")), "SectionTitle"))
	standard_reagents = View.label(tr("recovery_panel.ready.label_7") + ("" if mode == "pilot" else tr("recovery_panel.ready.label_8")), "", true)
	center.add_child(standard_reagents)
	liquor_reagents = View.label(tr("recovery_panel.preheater.reagents_liquor"), "", true)
	liquor_reagents.name = "LiquorReagents"
	liquor_reagents.visible = false
	center.add_child(liquor_reagents)
	blank = CheckBox.new()
	blank.text = tr("recovery_panel.ready.blank_text")
	center.add_child(blank)
	blank.visible = mode != "pilot"
	work_estimate = View.label("", "MutedLabel", true)
	work_estimate.name = "ResearchEstimate"
	center.add_child(work_estimate)
	if mode == "tower":
		View.button(center, tr("recovery_panel.ready.label"), run_test_tower).name = "RunTestTower"
	tower_result = View.label("", "MonoLabel", true)
	tower_result.name = "TestTowerMeasurements"
	tower_result.tooltip_text = tr("recovery_panel.ready.tower_result_tooltip_text")
	center.add_child(tower_result)
	tower_result.visible = mode != "pilot"
	distill_button = View.button(center, tr("recovery_panel.ready.button_3"), distill)
	distill_button.name = "DistillAmmonia"
	distill_button.visible = mode not in ["tower", "pilot"]
	_build_liquor_bench(center)
	var analytical_controls_start := center.get_child_count()
	center.add_child(View.label(tr("recovery_panel.ready.label_9"), "NoteLabel"))
	bottle_picker = View.option(center, tr("recovery_panel.preheater.bottle_title"))
	bottle_picker.name = "LiquorBottle"
	View.add_option(bottle_picker, tr("recovery_panel.preheater.bottle_free"), "free")
	View.add_option(bottle_picker, tr("recovery_panel.preheater.bottle_fixed"), "fixed")
	bottle_picker.item_selected.connect(func(_index): _prefill_endpoint(preheater.get_state()))
	bottle_picker.get_parent().get_child(bottle_picker.get_index() - 1).visible = false
	bottle_picker.visible = false
	dose = _number(center, tr("recovery_panel.ready.dose"), 0.01, 100, 0.01, 1)
	View.button(center, tr("recovery_panel.ready.button_4"), titrate).name = "TitrateAmmonia"
	endpoint = _number(center, tr("recovery_panel.ready.endpoint"), 0, 1000, 0.01, 0)
	var calculate_standard := View.button(center, tr("recovery_panel.ready.button_5"), calculate_recovery)
	calculate_standard.name = "CalculateAmmoniaRecovery"
	calculate_liquor = View.button(center, tr("recovery_panel.preheater.calculate"), calculate_recovery)
	calculate_liquor.name = "CalculateLiquorAmmonia"
	calculate_liquor.visible = false
	lab_result = View.label("", "MonoLabel", true)
	center.add_child(lab_result)
	if mode in ["tower", "pilot"]:
		for child: Control in center.get_children().slice(analytical_controls_start): child.visible = false
	var analytical_note := View.label(tr("recovery_panel.ready.analytical_note"), "WarningLabel", true)
	center.add_child(analytical_note)
	analytical_note.visible = mode != "pilot"
	var record_button := View.button(center, tr("recovery_panel.ready.button_6"), record_test_tower if mode == "tower" else record_lab)
	record_button.name = "RecordRecoveryExperiment"
	record_button.visible = mode != "pilot"
	right_scroll = View.scrollbox(body)
	# Take the remaining width: the claim example needs more than 350 px.
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var right := View.column(right_scroll)
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.custom_minimum_size.x = 370
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	claim = LineEdit.new()
	claim.placeholder_text = tr("recovery_panel.ready.claim_placeholder_text") if mode == "tower" else tr("recovery_panel.ready.text_2")
	claim.custom_minimum_size.x = 350
	# The example may be wider than the field: the tooltip shows all of it.
	claim.tooltip_text = claim.placeholder_text
	standard_claim = claim.placeholder_text
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "RecoveryClaim"
	var efficiency_claim: bool = mode == "tower" or session.get_state().get("efficiency_study", false)
	expected = _number(right, tr("recovery_panel.ready.expected") if efficiency_claim else tr("recovery_panel.ready.expected_2"), 0, (20 if session.get_state().get("hetp_study", false) else 1) if efficiency_claim else 100, 0.001 if efficiency_claim else 0.1, 0.5 if efficiency_claim else 95)
	# NOTE2d: the efficiency's default within 10 % of its default prediction.
	tolerance = _number(right, tr("recovery_panel.ready.tolerance"), 0.001 if efficiency_claim else 0.1, 0.5 if efficiency_claim else 20, 0.001 if efficiency_claim else 0.1, 0.04 if efficiency_claim else 2)
	tolerance_limit = View.label("", "MutedLabel", true)
	tolerance_limit.name = "RecoveryToleranceLimit"
	right.add_child(tolerance_limit)
	# R3b: the pre-heater study predicts in g/L (bench) or kg/t of limestone (pilot).
	var liquor_unit := "kg/t" if mode == "pilot" else "g/L"
	liquor_expected = _number(right, tr("recovery_panel.ready.expected"), 0, 3000 if mode == "pilot" else 300, 0.1 if mode == "pilot" else 0.01, 1000 if mode == "pilot" else 10)
	liquor_expected.suffix = liquor_unit
	liquor_expected.name = "LiquorExpected"
	liquor_tolerance = _number(right, tr("recovery_panel.ready.tolerance"), 0.1 if mode == "pilot" else 0.01, 500 if mode == "pilot" else 50, 0.1 if mode == "pilot" else 0.01, 20 if mode == "pilot" else 0.5)
	liquor_tolerance.suffix = liquor_unit
	liquor_tolerance.name = "LiquorTolerance"
	liquor_limit = View.label("", "MutedLabel", true)
	liquor_limit.name = "LiquorToleranceLimit"
	liquor_limit.visible = false
	right.add_child(liquor_limit)
	for control: SpinBox in [expected, liquor_expected]:
		control.value_changed.connect(func(_v: float): _render_limits())
	for control: SpinBox in [liquor_expected, liquor_tolerance]:
		control.visible = false
		_label_of(control).visible = false
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "RecoveryPrediction"
	role = View.option(right, tr("recovery_panel.ready.option"))
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "RecoveryEvidence"
	study_result = View.label("", "", true)
	right.add_child(study_result)
	right.add_child(HSeparator.new())
	work_days = Work.run_days(center)
	work_days.get_parent().visible = Work.active() and mode == "pilot"
	work_days.value_changed.connect(func(_days: float): _refresh_estimate(true))
	var pilot_button := View.button(center, tr("recovery_panel.ready.run_pilot"), run_pilot)
	pilot_button.name = "RunRecoveryPilot"
	pilot_button.visible = mode == "pilot"
	pilot_result = View.label("", "MonoLabel", true)
	center.add_child(pilot_result)
	pilot_result.visible = mode == "pilot"
	lime_unvalidated = View.label(tr("recovery_panel.lime_stage.unvalidated"), "MutedLabel", true)
	lime_unvalidated.name = "LimeUnvalidatedEstimate"
	center.add_child(lime_unvalidated)
	lime_unvalidated.visible = false
	var record_pilot_button := View.button(center, tr("recovery_panel.ready.button_6"), record_pilot)
	record_pilot_button.name = "RecordRecoveryPilot"
	record_pilot_button.visible = mode == "pilot"
	status = View.label("", "NoteLabel", true)
	shell.add_child(status)
	load_conditions(session.get_state().conditions)
	for control: Control in [lime, _label_of(lime), acid_volume, _label_of(acid_volume), distill_button, analytical_note, standard_reagents, tower_result, apply_button, calculate_standard, expected, _label_of(expected), tolerance, _label_of(tolerance)]:
		control.set_meta("base", control.visible)
		standard_only.append(control)
	if mode != "tower":
		sample_picker.item_selected.connect(func(_index): _sample_changed())
		blank.toggled.connect(func(_pressed):
			if liquor() and mode != "pilot": new_bench())
		_sync_sample(false)
	if mode == "tower" and session.get_state().conditions.get("contactor") == null:
		stripper_design.picker.select(1)
		stripper_design._render()
	for control: SpinBox in [lime, temperature, stages, absorber_temperature, absorber_stages, absorber_water, acid_volume, steam, minutes, preheater_stages]:
		control.value_changed.connect(func(_value): _refresh_prediction())
	steam_enabled.toggled.connect(func(_pressed): _refresh_prediction())
	refresh()

func _refresh_prediction() -> void:
	if _loading or prediction_text == null or not session.has_method("prediction_view"): return
	recovery_prediction_text.visible = liquor() and mode == "pilot"
	if liquor():
		# R3b: the limestone per tonne of product, from the pilot records only.
		prediction_text.visible = mode == "pilot"
		if mode == "pilot":
			var shown := JSON.stringify(conditions())
			prediction_text.text = limestone_prediction_text(preheater.prediction_view(NotebookWorkspace.notebook, shown))
			# R3c.1: below it, the recovery (R1's sentences) from the
			# mother-liquor pilots only.
			var recovery: Dictionary = preheater.recovery_prediction_view(NotebookWorkspace.notebook, shown)
			recovery_prediction_text.text = str(recovery.get("text", tr("RUST_RECOVERY_PREDICTION_UNMEASURED")))
		return
	prediction_text.visible = true
	var prediction: Dictionary = session.prediction_view(NotebookWorkspace.notebook, JSON.stringify(conditions()), mode == "pilot")
	prediction_text.text = str(prediction.get("text", tr("recovery_panel.ready.prediction_text")))

## 「あなたの記録からの推定：製品 1 t あたりの石灰石 …」, or why there is none
## (the unit is kg per tonne of product: independent of the works' scale).
static func limestone_prediction_text(view: Dictionary) -> String:
	match str(view.get("status", "")):
		"estimate":
			return str(TranslationServer.translate("recovery_panel.preheater.prediction_estimate")) % ["%.1f" % float(view.limestone_kg_per_t), Uncertainty.number(float(view.standard_uncertainty))]
		"unsupported":
			return str(TranslationServer.translate("RUST_RECOVERY_PREDICTION_UNSUPPORTED"))
	return str(TranslationServer.translate("recovery_panel.preheater.prediction_unmeasured"))


func _label_of(control: SpinBox) -> Label:
	return control.get_parent().get_child(control.get_index() - 1) as Label


func _number(parent: Node, template: String, minimum: float, maximum: float, increment: float, initial: float) -> SpinBox:
	var text := View.label("", "NoteLabel", true)
	parent.add_child(text)
	var control := SpinBox.new()
	control.min_value = minimum
	control.max_value = maximum
	control.step = increment
	control.value = initial
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	var render := func(value: float):
		var rendered := template
		for key in ["倍率", "温度", "段数", "量", "分", "mL", "値", "数"]:
			rendered = rendered.replace("{" + key + "}", str(int(round(value))) if increment >= 1 else str(snappedf(value, increment)))
		text.text = rendered.replace("{不確かさ}", "0.01 mL")
	control.value_changed.connect(render)
	render.call(initial)
	return control

func load_conditions(conditions: Dictionary) -> void:
	_loading = true
	_lime_stage = conditions.get("lime_stage", {}).duplicate(true)
	milk_fraction.value = float(_lime_stage.get("solids_mass_fraction", 0.25)) * 100.0
	lime_tanks.value = int(_lime_stage.get("tanks", 3))
	lime_residence.value = float(_lime_stage.get("residence_time_s", 1800.0)) / 60.0
	lime.value = float(conditions.lime_stoichiometric_ratio)
	temperature.value = float(conditions.temperature_k) - 273.15
	stages.value = int(conditions.stages) if mode in ["pilot", "tower"] else 1
	stripper_design.load_design(conditions.get("contactor"))
	absorber_design.load_design(conditions.absorber.get("contactor"))
	absorber_temperature.value = float(conditions.absorber.temperature_k) - 273.15
	absorber_stages.value = int(conditions.absorber.stages) if mode == "pilot" else 1
	absorber_water.value = float(conditions.absorber.water_ratio_kg_per_kg_feed_water)
	steam.value = float(conditions.steam_ratio_kg_per_kg_water) * water_flow(float(conditions.contact_time_s), float(conditions.contactor.Packed.height_m) if conditions.get("contactor") is Dictionary else float(stages.value))
	minutes.max_value = 4800 if stripper_design.is_packed() else 240
	minutes.value = float(conditions.contact_time_s) / 60.0 * (stripper_design.height.value if stripper_design.is_packed() else 1.0)
	steam_enabled.button_pressed = steam.value > 0
	_loading = false
	_design_changed()

func water_flow(seconds: float, stage_count: float) -> float:
	# The pilot is an explicit 10 kg batch; the bench uses 0.1 kg solvent.
	return (10.0 if mode == "pilot" else (0.01 if liquor() else 0.1)) * 3600.0 / maxf(seconds * stage_count, 1.0)

func conditions() -> Dictionary:
	var value: Dictionary = session.get_state().conditions.duplicate(true)
	value.lime_stage = _lime_stage.duplicate(true)
	value.lime_stage.solids_mass_fraction = milk_fraction.value / 100.0
	value.lime_stage.tanks = int(lime_tanks.value)
	value.lime_stage.residence_time_s = lime_residence.value * 60.0
	value.lime_stoichiometric_ratio = lime.value
	value.temperature_k = temperature.value + 273.15
	value.stages = int(stages.value)
	value.steam_ratio_kg_per_kg_water = snappedf(steam.value / water_flow(minutes.value * 60.0, (1.0 if stripper_design.is_packed() else stages.value)), 0.000000001) if steam_enabled.button_pressed else 0.0
	value.contact_time_s = minutes.value * 60.0 / (stripper_design.height.value if stripper_design.is_packed() else 1.0)
	value.stage_efficiency = 0.65
	if mode in ["pilot", "tower"] and stripper_design.design() != null:
		value.contactor = stripper_design.design()
	else: value.erase("contactor")
	value.absorber.temperature_k = absorber_temperature.value + 273.15
	value.absorber.stages = int(absorber_stages.value)
	value.absorber.stage_efficiency = 0.90
	if mode == "pilot" and absorber_design.design() != null:
		value.absorber.contactor = absorber_design.design()
	else: value.absorber.erase("contactor")
	if liquor() and mode == "pilot" and int(preheater_stages.value) > 0: value.preheater_stages = int(preheater_stages.value)
	else: value.erase("preheater_stages")
	value.absorber.water_ratio_kg_per_kg_feed_water = absorber_water.value if mode == "pilot" else acid_volume.value / 100.0
	return value

func _design_changed() -> void:
	if minutes != null: minutes.max_value = 4800 if stripper_design.is_packed() else 240
	if mode == "tower" and expected != null: expected.max_value = 20 if stripper_design.is_packed() else 1
	for pair in [[stripper_design, stages], [absorber_design, absorber_stages]]:
		var control: SpinBox = pair[1]
		control.visible = not pair[0].is_packed()
		control.get_parent().get_child(control.get_index()-1).visible = control.visible
	_refresh_prediction()

func run_test_tower() -> Dictionary:
	if Work.active():
		return _work("recovery", session, _test_tower_action, "test_tower", 1, ["run_test_tower", [JSON.stringify(conditions()), blank.button_pressed]])
	return accept(_test_tower_action())

func _test_tower_action() -> Dictionary:
	return session.run_test_tower(JSON.stringify(conditions()), blank.button_pressed)

func record_test_tower() -> Dictionary:
	return accept(session.record_lab(NotebookWorkspace.notebook, int(NotebookWorkspace.day)))

func apply_conditions() -> Dictionary:
	return accept(session.set_conditions(JSON.stringify(conditions())))

func distill() -> Dictionary:
	if Work.active():
		return _work("recovery", session, _distill_action, "distill", 1, ["distill", [JSON.stringify(conditions()), blank.button_pressed, acid_volume.value]])
	return accept(_distill_action())

func _distill_action() -> Dictionary:
	return session.distill(JSON.stringify(conditions()), blank.button_pressed, acid_volume.value)

func titrate() -> Dictionary:
	if liquor(): return accept(preheater.titrate(selected_bottle(), dose.value))
	return accept(session.titrate(dose.value))

func calculate_recovery() -> Dictionary:
	if liquor(): return accept(preheater.calculate(selected_bottle(), endpoint.value))
	return accept(session.calculate_recovery(endpoint.value))

func record_lab() -> Dictionary:
	return accept(active().record_lab(NotebookWorkspace.notebook, int(NotebookWorkspace.day)))

func create_claim() -> Dictionary:
	return accept(active().create_claim(NotebookWorkspace.notebook, claim.text))

## NOTE2d: the widest each shown tolerance may be.
func _render_limits(note: Dictionary = {}) -> void:
	if tolerance_limit == null or liquor_limit == null or active() == null: return
	if note.is_empty(): note = active().study_state(NotebookWorkspace.notebook)
	var divisor := 1.0 if mode == "tower" or session.get_state().get("efficiency_study", false) else 100.0
	StudyColumn.study_limit(tolerance_limit, tolerance, expected.value, 1.0 / divisor, note)
	StudyColumn.study_limit(liquor_limit, liquor_tolerance, liquor_expected.value, 1.0, note)


func predict() -> Dictionary:
	if liquor(): return accept(preheater.predict(NotebookWorkspace.notebook, liquor_expected.value, liquor_tolerance.value, mode == "pilot"))
	var divisor := 1.0 if mode == "tower" or session.get_state().get("efficiency_study", false) else 100.0
	return accept(session.predict(NotebookWorkspace.notebook, expected.value / divisor, tolerance.value / divisor))

func link_evidence() -> Dictionary:
	var chosen := str(View.value(role))
	# 「観察・測定」 of the pre-heater study is the gas wash.
	if liquor() and chosen == "observation": chosen = "gas_wash"
	return accept(active().link_evidence(NotebookWorkspace.notebook, chosen))

func run_pilot() -> Dictionary:
	if Work.active():
		return _work(_work_key(), active(), _pilot_action, "pilot", int(work_days.value), ["run_pilot", [JSON.stringify(conditions()), int(NotebookWorkspace.day)]])
	return accept(_pilot_action())

func _pilot_action() -> Dictionary:
	return active().run_pilot(JSON.stringify(conditions()), int(NotebookWorkspace.day))

func record_pilot() -> Dictionary:
	return accept(active().record_pilot(NotebookWorkspace.notebook))

## R3b 「母液（炭酸化塔から）」 bench: a fresh sample, the two distillations
## (acid bottle 1 before the lime, bottle 2 after it), the precipitate.
func new_bench() -> Dictionary:
	return accept(preheater.new_bench(blank.button_pressed))

func distill_without_lime() -> Dictionary:
	var action := func(): return preheater.distill_without_lime(JSON.stringify(conditions()), "free", gas_wash.button_pressed)
	if Work.active():
		return _work("preheater", preheater, action, "distill_without_lime", 1, ["distill_without_lime", [JSON.stringify(conditions()), "free", gas_wash.button_pressed]])
	return accept(action.call())

func distill_with_lime() -> Dictionary:
	var action := func(): return preheater.distill_with_lime(JSON.stringify(conditions()), "fixed", gas_wash.button_pressed, lime_amount.value)
	var response: Dictionary = _work("preheater", preheater, action, "distill_with_lime", 1, ["distill_with_lime", [JSON.stringify(conditions()), "fixed", gas_wash.button_pressed, lime_amount.value]], func(): lime_amount.value = 0) if Work.active() else accept(action.call())
	# The lime stays in the flask: the next distillation continues with none
	# added (`_work` sets it once the request went through).
	if not Work.active() and response.get("ok", false): lime_amount.value = 0
	return response

func weigh_precipitate() -> Dictionary:
	if Work.active():
		return _work("preheater", preheater, func(): return preheater.weigh_precipitate(), "weigh_precipitate", 1, ["weigh_precipitate", []])
	return accept(preheater.weigh_precipitate())

## RT1b-2: the experiment is requested as research work; its result arrives
## when the work has finished (the panel stays as it was until then).
## UI3: in the background `experiment` ([method, arguments] of the session,
## the call `action` makes) is carried out off the main thread on a copy of
## the panel, which stays locked until the request is made; `accepted` runs
## after a request that went through.
func _work(key: String, target: RefCounted, action: Callable, method: String, days: int = 1, experiment: Array = [], accepted: Callable = Callable()) -> Dictionary:
	if SandboxWorkspace.background_compute and not experiment.is_empty():
		var begun := Work.start_request(target, key, str(experiment[0]), experiment[1], method, days, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, ["CloseRecoveryPanel"])
			_worked(response, accepted))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, ["CloseRecoveryPanel"])
			var button: Control = find_child(EXPERIMENT_BUTTONS.get(str(experiment[0]), ""), true, false)
			if button != null: _preparing = Work.ResearchJobs.preparing_label(button)
		else:
			status.text = error_text(begun.get("error", {}))
		return begun
	var response := Work.request(target, key, action, method, days)
	_worked(response, accepted)
	return response

func _worked(response: Dictionary, accepted: Callable) -> void:
	if response.get("ok", false) and accepted.is_valid(): accepted.call()
	result = {}
	refresh()
	if not response.get("ok", false):
		status.text = error_text(response.get("error", {}))

func _work_key() -> String:
	return "preheater" if liquor() else "recovery"

## Lock the panel while its work is unfinished, and the estimate line.
func _refresh_work() -> void:
	if work_estimate == null:
		return
	work_estimate.visible = Work.active()
	if not Work.active():
		return
	var job := Work.pending(_work_key())
	Work.lock(self, not job.is_empty() or _working, ["CloseRecoveryPanel"])
	if not job.is_empty():
		status.text = Work.pending_text(job)
		work_estimate.text = ""
		_estimated = ""
		return
	_refresh_estimate(false)

## The estimate of the mode's experiment (recomputed when its inputs change).
func _refresh_estimate(force: bool) -> void:
	if work_estimate == null or not Work.active() or not Work.pending(_work_key()).is_empty():
		return
	var key := JSON.stringify([mode, _work_key(), conditions(), blank.button_pressed if blank != null else false, int(work_days.value) if work_days != null else 1])
	if key == _estimated and not force:
		return
	_estimated = key
	var estimate: Dictionary = {}
	if mode == "pilot":
		estimate = Work.request(active(), _work_key(), _pilot_action, "", int(work_days.value), true)
		work_estimate.text = Work.estimate_text(estimate, int(work_days.value))
	elif mode == "tower":
		work_estimate.text = Work.estimate_text(Work.request(session, "recovery", _test_tower_action, "", 1, true))
	elif not liquor():
		work_estimate.text = Work.estimate_text(Work.request(session, "recovery", _distill_action, "", 1, true))
	else:
		work_estimate.text = ""

func selected_bottle() -> String:
	return str(View.value(bottle_picker))

func liquor() -> bool:
	return sample_picker != null and mode != "tower" and sample_picker.selected >= 0 and View.value(sample_picker) == "liquor"

func active() -> RefCounted:
	return preheater if liquor() else session

func _build_liquor_bench(center: VBoxContainer) -> void:
	liquor_box = View.column(center)
	liquor_box.name = "LiquorBench"
	View.button(liquor_box, tr("recovery_panel.preheater.new_bench"), new_bench).name = "NewLiquorBench"
	gas_wash = CheckBox.new()
	gas_wash.text = tr("recovery_panel.preheater.gas_wash")
	gas_wash.name = "GasWash"
	liquor_box.add_child(gas_wash)
	View.button(liquor_box, tr("recovery_panel.preheater.distill_without_lime"), distill_without_lime).name = "DistillWithoutLime"
	lime_amount = _number(liquor_box, tr("recovery_panel.preheater.lime_amount"), 0, 7.4, 0.1, 4)
	lime_amount.name = "LimeAmount"
	View.button(liquor_box, tr("recovery_panel.preheater.distill_with_lime"), distill_with_lime).name = "DistillWithLime"
	liquor_result = View.label("", "MonoLabel", true)
	liquor_result.name = "LiquorObservations"
	liquor_box.add_child(liquor_result)
	View.button(liquor_box, tr("recovery_panel.preheater.weigh_precipitate"), weigh_precipitate).name = "WeighPrecipitate"
	liquor_box.visible = false

## 「予熱部の段数 {段数}」, or 「予熱部なし」 for none.
static func stages_line(count: int) -> String:
	if count == 0: return str(TranslationServer.translate("recovery_panel.preheater.none"))
	return str(TranslationServer.translate("recovery_panel.preheater.stages_label")).replace("{段数}", str(count))

func _render_preheater_stages() -> void:
	if preheater_stages == null: return
	_label_of(preheater_stages).text = stages_line(int(preheater_stages.value))

func _sample_changed() -> void:
	if liquor():
		if mode == "pilot":
			var improved: Variant = JSON.parse_string(session.improved_conditions())
			if improved is Dictionary: load_conditions(improved)
		else:
			# The bench's own defaults: boiling, steam as much as the sample's water, 30 min.
			temperature.value = 100
			steam_enabled.button_pressed = true
			minutes.value = 30
			steam.value = water_flow(1800.0, 1.0)
	else:
		load_conditions(session.get_state().conditions)
	_sync_sample(true)

## Show the controls of the chosen sample (R1's standard or the mother liquor).
func _sync_sample(start_bench: bool) -> void:
	var on := liquor()
	for control: Control in standard_only:
		control.visible = bool(control.get_meta("base", true)) and not on
	# The pilot's lime ratio is the lime the works meters (also for the liquor).
	if on and mode == "pilot":
		lime.visible = true
		_label_of(lime).visible = true
	var bench_on := on and mode != "pilot"
	liquor_box.visible = bench_on
	liquor_reagents.visible = bench_on
	bottle_picker.visible = bench_on
	_label_of_option(bottle_picker).visible = bench_on
	calculate_liquor.visible = bench_on
	preheater_box.visible = on and mode == "pilot"
	liquor_expected.visible = on
	_label_of(liquor_expected).visible = on
	liquor_tolerance.visible = on
	_label_of(liquor_tolerance).visible = on
	if on:
		claim.placeholder_text = tr("recovery_panel.preheater.claim_pilot") if mode == "pilot" else tr("recovery_panel.preheater.claim_lab")
	else:
		claim.placeholder_text = standard_claim
	claim.tooltip_text = claim.placeholder_text
	if bench_on and start_bench and not bool(preheater.get_state().get("bench", false)): new_bench()
	refresh()

func _label_of_option(control: OptionButton) -> Label:
	return control.get_parent().get_child(control.get_index() - 1) as Label

func _prefill_endpoint(state: Dictionary) -> void:
	if not liquor() or mode == "pilot": return
	var bottle: Dictionary = state.get("bottles", {}).get(selected_bottle(), {})
	if bottle.get("used_ml") != null: endpoint.value = float(bottle.used_ml)

## A fraction reading in percent (value and uncertainty), or null.
static func _percent(reading: Variant) -> Variant:
	if not reading is Dictionary: return null
	return {"value": float(reading.value) * 100.0, "standard_uncertainty": float(reading.standard_uncertainty) * 100.0}

static func _liquor_line(key: String, reading: Variant, value_digits: int, spread_digits: int) -> String:
	if not reading is Dictionary: return ""
	return str(TranslationServer.translate(key)) % [("%." + str(value_digits) + "f") % float(reading.value), Uncertainty.number(float(reading.standard_uncertainty), spread_digits)]

func _render_liquor(state: Dictionary) -> void:
	var lines: Array[String] = []
	var observations: Array = state.get("observations", [])
	var latest := 0
	for entry: Dictionary in observations: latest = maxi(latest, int(entry.step))
	var names := {"pungent_gas": tr("research_notebook.observation_text.pungent_gas_evolving"), "gas_stopped": tr("research_notebook.observation_text.gas_evolution_stopped"),
		"white_precipitate": tr("recovery_panel.preheater.observation.white_precipitate"), "no_precipitate": tr("recovery_panel.preheater.observation.no_precipitate")}
	for code: String in names:
		for entry: Dictionary in observations:
			if int(entry.step) == latest and str(entry.code) == code:
				lines.append(str(names[code]))
				break
	var without := int(state.get("distillations_without_lime", 0))
	var with_lime := int(state.get("distillations_with_lime", 0))
	if without + with_lime > 0: lines.append(tr("recovery_panel.preheater.distillation_count") % [without, with_lime])
	var precipitate: Variant = state.get("precipitate_kg")
	if precipitate is Dictionary: lines.append(tr("recovery_panel.preheater.precipitate_mass") % ("%.4f" % (float(precipitate.value) * 1000.0)))
	liquor_result.text = "\n".join(lines)
	var readings: Array[String] = []
	var bottles: Dictionary = state.get("bottles", {})
	var bottle_names := {"free": tr("recovery_panel.preheater.bottle_free"), "fixed": tr("recovery_panel.preheater.bottle_fixed")}
	var result_keys := {"free": "recovery_panel.preheater.free_result", "fixed": "recovery_panel.preheater.fixed_result"}
	for code in ["free", "fixed"]:
		var bottle: Dictionary = bottles.get(code, {})
		if bottle.get("ph") != null and bottle.get("used_ml") != null:
			readings.append(bottle_names[code] + "\n" + tr("sulfuric_panel.endpoint_reading") % ["%.2f" % float(bottle.ph), "%.2f" % float(bottle.used_ml)])
		var line := _liquor_line(result_keys[code], bottle.get("ammonia_g_per_l"), 2, 3)
		if not line.is_empty(): readings.append(line)
	lab_result.text = "\n".join(readings)
	_prefill_endpoint(state)
	pilot_result.text = ""
	var pilot: Variant = state.get("pilot")
	if pilot is Dictionary:
		var pilot_lines: Array[String] = [
			_liquor_line("recovery_panel.preheater.result_co2", pilot.get("preheater_co2_g_per_kg_liquor"), 1, 2),
			_liquor_line("recovery_panel.preheater.result_carbonate", pilot.get("lime_stage_carbonate_g_per_l"), 2, 3),
			_liquor_line("recovery_panel.preheater.result_limestone", pilot.get("limestone_kg_per_t"), 1, 2)]
		# R3c: 「回収率 %s%（±%s）」 from the ammonia readings (a pilot run
		# before R3c has none).
		var recovery := _liquor_line("recovery_panel.preheater.result_recovery", _percent(pilot.get("recovery")), 2, 3)
		if not recovery.is_empty(): pilot_lines.append(recovery)
		pilot_result.text = "\n".join(pilot_lines)

func accept(response: Dictionary) -> Dictionary:
	result = response
	status.text = "" if response.get("ok", false) else error_text(response.get("error", {}))
	refresh()
	return response

## R3b.1: a finite stock running out (the lab's own error type, not its
## message) is worded here; every other error keeps the common sentence.
static func error_text(error: Dictionary) -> String:
	if str(error.get("kind", "")) == "Stock":
		if str(error.get("stock", "")) == "lime":
			# Round down: the amount the player can still add.
			return str(TranslationServer.translate("recovery_panel.preheater.error_lime_short")) % ("%.1f" % (floorf(float(error.get("lime_left_g", 0.0)) * 10.0) / 10.0))
		if str(error.get("stock", "")) == "boiler_water":
			return str(TranslationServer.translate("recovery_panel.preheater.error_boiler_short"))
	return str(error.get("message", ""))

func refresh() -> void:
	_refresh_work()
	var state: Dictionary = session.get_state()
	lab_result.text = str(state.get("lab_text", ""))
	pilot_result.text = str(state.get("pilot_text", ""))
	tower_result.text = str(state.get("tower_text", ""))
	if liquor() and liquor_box != null:
		state = preheater.get_state()
		_render_liquor(state)
	lime_unvalidated.visible = bool(state.get("pilot_lime_unvalidated" if mode == "pilot" else "lab_lime_unvalidated", false))
	if lime_unvalidated.visible:
		var reading_label: Label = pilot_result if mode == "pilot" else lab_result
		lime_unvalidated.get_parent().move_child(lime_unvalidated, reading_label.get_index() + 1)
	_refresh_prediction()
	var note: Dictionary = active().study_state(NotebookWorkspace.notebook)
	study_result.text = str(note.get("text", ""))
	_render_limits(note)
