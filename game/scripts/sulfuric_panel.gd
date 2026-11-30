extends PanelContainer
## CH1c-1 「硫酸の製造」: bench, pilot and absorber test, with the shared
## research notebook column. The native SulfuricSession owns chemistry,
## measurement and evidence; this panel only renders catalog wording around
## the readings it returns (docs/design/phase4-sulfuric-acid.md).
const View = preload("res://scripts/research_notebook.gd")
const StudyColumn = preload("res://scripts/study_column.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const TAB_BENCH := 0
const TAB_PILOT := 1
const TAB_ABSORBER := 2
var mode := "lab"
var session: RefCounted
var tabs: TabContainer
var status: Label
# 実験台
var shelf_rows: VBoxContainer
var sulfur: SpinBox
var nitre: SpinBox
var water: SpinBox
var minutes: SpinBox
var temperature: SpinBox
var control_check: CheckBox
var observation_result: Label
var precipitate_result: Label
var dose: SpinBox
var endpoint: SpinBox
var titration_result: Label
var fraction_result: Label
var bench_scroll: ScrollContainer
# パイロット
var source: OptionButton
var air: SpinBox
var pilot_nitre: SpinBox
var chamber: SpinBox
var chamber_temperature: SpinBox
var steam: SpinBox
var glover: CheckBox
var absorber_design: VBoxContainer
var absorber_stages: SpinBox
var prediction_text: Label
var pilot_result: Label
var water_warning: Label
var pilot_scroll: ScrollContainer
# 回収塔の試験
var test_design: VBoxContainer
var test_stages: SpinBox
var test_temperature: SpinBox
var test_blank: CheckBox
var absorber_result: Label
# 研究ノート
var claim: LineEdit
var expected: SpinBox
var tolerance: SpinBox
var tolerance_limit: Label
var role: OptionButton
var study_result: Label
var right_scroll: ScrollContainer
var result: Dictionary = {}
## RT1b-2: the estimate above the experiment buttons, the pilot's run days.
const Work = preload("res://scripts/research_panel_work.gd")
## UI3: an experiment is being carried out off the main thread, and
## 「依頼の準備をしています…」 below its button meanwhile.
var _working := false
var _preparing: Label
## The button of each experiment (the label goes below it).
const EXPERIMENT_BUTTONS := {"burn": "BurnInBellJar", "test_precipitate": "TestSulfatePrecipitate",
	"run_pilot": "RunLeadChamberPilot", "run_absorber_test": "RunAbsorberTest"}
var work_estimate: Label
var work_pilot_estimate: Label
var work_days: SpinBox
var _estimated := ""

## P4a: placed under the screen heading over a dimmed screen (overlay_panel.gd).
static func open(parent: Node, context: String = "lab") -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.mode = context
	panel.name = "SulfuricAcidPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel

func _ready() -> void:
	session = NotebookWorkspace.ensure_sulfuric()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("sulfuric_panel.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, tr("recovery_panel.ready.button"), func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free()).name = "CloseSulfuricPanel"
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 20)
	tabs = TabContainer.new()
	tabs.name = "SulfuricTabs"
	tabs.custom_minimum_size.x = 650
	tabs.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_child(tabs)
	_build_bench(_tab("BenchTab", tr("sulfuric_panel.tab_bench")))
	_build_pilot(_tab("PilotTab", tr("sulfuric_panel.tab_pilot")))
	_build_absorber(_tab("AbsorberTab", tr("sulfuric_panel.tab_absorber")))
	_build_notebook(body)
	status = View.label("", "NoteLabel", true)
	shell.add_child(status)
	tabs.current_tab = TAB_PILOT if mode == "pilot" else (TAB_ABSORBER if mode == "absorber" else TAB_BENCH)
	_load_state(session.get_state())
	refresh()

func _tab(node_name: String, title: String) -> HBoxContainer:
	var page := HBoxContainer.new()
	page.name = node_name
	page.add_theme_constant_override("separation", 20)
	tabs.add_child(page)
	tabs.set_tab_title(tabs.get_tab_count() - 1, title)
	return page

func _column(parent: Node, width: int) -> VBoxContainer:
	var scroll := View.scrollbox(parent)
	var content := View.column(scroll)
	content.custom_minimum_size.x = width
	return content

func _build_bench(page: HBoxContainer) -> void:
	var left := _column(page, 280)
	left.add_child(View.label(tr("lab_bench.build_library.content"), "SectionTitle"))
	shelf_rows = View.column(left)
	shelf_rows.name = "SulfuricShelf"
	left.add_child(HSeparator.new())
	sulfur = _number(left, tr("sulfuric_panel.sulfur"), 0, 5, 0.01, 0.5)
	nitre = _number(left, tr("sulfuric_panel.nitre"), 0, 5, 0.01, 0.0)
	water = _number(left, tr("sulfuric_panel.water"), 0, 200, 1, 20)
	minutes = _number(left, tr("sulfuric_panel.minutes"), 0, 1440, 1, 30)
	temperature = _number(left, tr("sulfuric_panel.temperature"), 0, 100, 1, 25)
	control_check = CheckBox.new()
	control_check.text = tr("recovery_panel.ready.blank_text")
	left.add_child(control_check)
	bench_scroll = View.scrollbox(page)
	var center := View.column(bench_scroll)
	center.custom_minimum_size.x = 330
	work_estimate = View.label("", "MutedLabel", true)
	work_estimate.name = "ResearchEstimate"
	center.add_child(work_estimate)
	View.button(center, tr("sulfuric_panel.burn"), burn).name = "BurnInBellJar"
	observation_result = View.label("", "MonoLabel", true)
	observation_result.name = "BellJarObservations"
	center.add_child(observation_result)
	center.add_child(HSeparator.new())
	center.add_child(View.label(tr("sulfuric_panel.precipitate_title"), "SectionTitle"))
	View.button(center, tr("sulfuric_panel.add_acid"), test_precipitate).name = "TestSulfatePrecipitate"
	precipitate_result = View.label("", "MonoLabel", true)
	precipitate_result.name = "PrecipitateResult"
	center.add_child(precipitate_result)
	center.add_child(HSeparator.new())
	center.add_child(View.label(tr("sulfuric_panel.reagent_titrant"), "NoteLabel", true))
	dose = _number(center, tr("recovery_panel.ready.dose"), 0.01, 100, 0.01, 1)
	View.button(center, tr("recovery_panel.ready.button_4"), titrate).name = "TitrateSulfuric"
	titration_result = View.label("", "MonoLabel", true)
	titration_result.name = "TitrationReading"
	center.add_child(titration_result)
	endpoint = _number(center, tr("recovery_panel.ready.endpoint"), 0, 500, 0.01, 0)
	View.button(center, tr("sulfuric_panel.calculate"), calculate).name = "CalculateSulfateFraction"
	fraction_result = View.label("", "MonoLabel", true)
	fraction_result.name = "SulfateFraction"
	center.add_child(fraction_result)
	center.add_child(View.label(tr("sulfuric_panel.titration_note"), "WarningLabel", true))
	View.button(center, tr("recovery_panel.ready.button_6"), record_lab).name = "RecordSulfuricExperiment"

func _build_pilot(page: HBoxContainer) -> void:
	var left := _column(page, 280)
	source = View.option(left, tr("sulfuric_panel.source"))
	View.add_option(source, tr("sulfuric_panel.source_sulfur"), "Sulfur")
	View.add_option(source, tr("sulfuric_panel.source_pyrite"), "Pyrite")
	air = _number(left, tr("sulfuric_panel.air"), 1, 4, 0.1, 2)
	pilot_nitre = _number(left, tr("sulfuric_panel.pilot_nitre"), 0, 30, 0.1, 8)
	chamber = _number(left, tr("sulfuric_panel.chamber"), 1, 100, 0.5, 12)
	chamber_temperature = _number(left, tr("sulfuric_panel.chamber_temperature"), 0, 100, 1, 50)
	steam = _number(left, tr("sulfuric_panel.steam"), 0, 10, 0.1, 4)
	left.add_child(HSeparator.new())
	left.add_child(View.label(tr("sulfuric_panel.glover"), "SectionTitle"))
	left.add_child(View.label(tr("sulfuric_panel.glover_description"), "NoteLabel", true))
	glover = CheckBox.new()
	glover.text = tr("sulfuric_panel.glover")
	glover.name = "UseGlover"
	left.add_child(glover)
	left.add_child(View.label(tr("sulfuric_panel.absorber"), "SectionTitle"))
	left.add_child(View.label(tr("sulfuric_panel.absorber_description"), "NoteLabel", true))
	absorber_design = ContactorPicker.new()
	absorber_design.none_label = tr("sulfuric_panel.tower_unused")
	absorber_design.name = "PilotAbsorberDesign"
	left.add_child(absorber_design)
	absorber_stages = _number(left, tr("recovery_panel.ready.stages"), 1, 128, 1, 8)
	absorber_design.changed.connect(_design_changed)
	pilot_scroll = View.scrollbox(page)
	var center := View.column(pilot_scroll)
	center.custom_minimum_size.x = 330
	prediction_text = View.label(tr("sulfuric_panel.prediction_unmeasured"), "NoteLabel", true)
	prediction_text.name = "LeadChamberKnowledgePrediction"
	center.add_child(prediction_text)
	work_pilot_estimate = View.label("", "MutedLabel", true)
	work_pilot_estimate.name = "ResearchPilotEstimate"
	center.add_child(work_pilot_estimate)
	work_days = Work.run_days(center)
	work_days.value_changed.connect(func(_days: float): _estimated = ""; refresh())
	View.button(center, tr("recovery_panel.ready.run_pilot"), run_pilot).name = "RunLeadChamberPilot"
	pilot_result = View.label("", "MonoLabel", true)
	pilot_result.name = "PilotResult"
	center.add_child(pilot_result)
	water_warning = View.label(tr("sulfuric_panel.water_short"), "WarningLabel", true)
	water_warning.name = "WaterShortWarning"
	center.add_child(water_warning)
	View.button(center, tr("recovery_panel.ready.button_6"), record_pilot).name = "RecordLeadChamberPilot"
	for control: Control in [air, pilot_nitre, chamber, chamber_temperature, steam]:
		(control as SpinBox).value_changed.connect(func(_value): _refresh_prediction())
	source.item_selected.connect(func(_index): _refresh_prediction())
	glover.toggled.connect(func(_pressed): _refresh_prediction())

func _build_absorber(page: HBoxContainer) -> void:
	var left := _column(page, 280)
	left.add_child(View.label(tr("sulfuric_panel.absorber"), "SectionTitle"))
	test_design = ContactorPicker.new()
	test_design.name = "TestAbsorberDesign"
	left.add_child(test_design)
	test_stages = _number(left, tr("recovery_panel.ready.stages"), 1, 128, 1, 8)
	test_temperature = _number(left, tr("recovery_panel.ready.temperature"), 0, 100, 1, 25)
	test_blank = CheckBox.new()
	test_blank.text = tr("recovery_panel.ready.blank_text")
	left.add_child(test_blank)
	test_design.changed.connect(_design_changed)
	var center := _column(page, 330)
	View.button(center, tr("sulfuric_panel.tab_absorber"), run_absorber_test).name = "RunAbsorberTest"
	absorber_result = View.label("", "MonoLabel", true)
	absorber_result.name = "AbsorberTestResult"
	center.add_child(absorber_result)
	View.button(center, tr("recovery_panel.ready.button_6"), record_absorber_test).name = "RecordAbsorberTest"

func _build_notebook(body: HBoxContainer) -> void:
	right_scroll = View.scrollbox(body)
	right_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var right := View.column(right_scroll)
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.custom_minimum_size.x = 370
	right.add_child(View.label(tr("recovery_panel.ready.label_10"), "SectionTitle"))
	claim = LineEdit.new()
	claim.placeholder_text = tr("sulfuric_panel.claim_example")
	claim.tooltip_text = claim.placeholder_text
	claim.custom_minimum_size.x = 350
	right.add_child(claim)
	View.button(right, tr("recovery_panel.ready.button_7"), create_claim).name = "SulfuricClaim"
	expected = _number(right, tr("recovery_panel.ready.expected"), 0, 100, 0.1, 90)
	expected.suffix = "%"
	tolerance = _number(right, tr("recovery_panel.ready.tolerance"), 0.1, 50, 0.1, 5)
	tolerance.suffix = "%"
	tolerance_limit = View.label("", "MutedLabel", true)
	tolerance_limit.name = "SulfuricToleranceLimit"
	right.add_child(tolerance_limit)
	expected.value_changed.connect(func(_v: float): _render_limit(session.study_state(NotebookWorkspace.notebook)))
	View.button(right, tr("recovery_panel.ready.button_8"), predict).name = "SulfuricPrediction"
	role = View.option(right, tr("recovery_panel.ready.option"))
	for entry in [[tr("recovery_panel.ready.text_3"), "observation"], [tr("recovery_panel.ready.text_4"), "validation"], [tr("recovery_panel.ready.text_5"), "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, tr("recovery_panel.ready.button_9"), link_evidence).name = "SulfuricEvidence"
	study_result = View.label("", "", true)
	study_result.name = "SulfuricStage"
	right.add_child(study_result)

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
		for key in ["倍率", "温度", "段数", "量", "分", "mL", "値"]:
			rendered = rendered.replace("{" + key + "}", str(int(round(value))) if increment >= 1 else str(snappedf(value, increment)))
		text.text = rendered.replace("{不確かさ}", "0.01 mL")
	control.value_changed.connect(render)
	render.call(initial)
	return control

func _label_of(control: SpinBox) -> Label:
	return control.get_parent().get_child(control.get_index() - 1) as Label

func _design_changed() -> void:
	for pair in [[absorber_design, absorber_stages], [test_design, test_stages]]:
		var picker: VBoxContainer = pair[0]
		var stages_control: SpinBox = pair[1]
		var trays: bool = picker.design() is String
		stages_control.visible = trays
		_label_of(stages_control).visible = trays
	_refresh_prediction()

func _load_state(state: Dictionary) -> void:
	var setup: Dictionary = state.get("setup", {})
	sulfur.value = float(setup.get("sulfur_g", 0.5))
	nitre.value = float(setup.get("nitre_g", 0.0))
	water.value = float(setup.get("water_ml", 20.0))
	minutes.value = float(setup.get("minutes", 30.0))
	temperature.value = float(setup.get("temperature_c", 25.0))
	control_check.button_pressed = bool(state.get("control", false))
	load_pilot(state.get("pilot_conditions", {}))
	var test: Dictionary = state.get("absorber_conditions", {})
	test_design.load_design(test.get("contactor", {"Packed": {"height_m": 2.0}}))
	test_stages.value = maxf(1, float(test.get("stages", 8)))
	test_temperature.value = float(test.get("temperature_k", 298.15)) - 273.15
	test_blank.button_pressed = bool(test.get("blank", false))
	_design_changed()

func load_pilot(conditions: Dictionary) -> void:
	View.choose(source, str(conditions.get("source", "Sulfur")))
	air.value = float(conditions.get("air_ratio", 2.0))
	pilot_nitre.value = float(conditions.get("nitre_per_100_sulfur", 8.0))
	chamber.value = float(conditions.get("chamber_volume_m3", 12.0))
	chamber_temperature.value = float(conditions.get("chamber_temperature_k", 323.15)) - 273.15
	steam.value = float(conditions.get("steam_ratio", 4.0))
	glover.button_pressed = bool(conditions.get("glover", false))
	var tower: Variant = conditions.get("absorber")
	absorber_design.load_design(tower.contactor if tower is Dictionary else null)
	if tower is Dictionary: absorber_stages.value = maxf(1, float(tower.get("stages", 8)))
	_design_changed()

func setup() -> Dictionary:
	return {"sulfur_g": sulfur.value, "nitre_g": nitre.value, "water_ml": water.value, "minutes": minutes.value, "temperature_c": temperature.value}

func pilot_conditions() -> Dictionary:
	var tower: Variant = absorber_design.design()
	return {"source": str(View.value(source)), "air_ratio": air.value, "nitre_per_100_sulfur": pilot_nitre.value,
		"chamber_volume_m3": chamber.value, "chamber_temperature_k": chamber_temperature.value + 273.15,
		"steam_ratio": steam.value, "glover": glover.button_pressed,
		"absorber": null if tower == null else {"contactor": tower, "stages": int(absorber_stages.value) if tower is String else 0}}

func absorber_conditions() -> Dictionary:
	var tower: Variant = test_design.design()
	return {"contactor": tower, "stages": int(test_stages.value) if tower is String else 0,
		"temperature_k": test_temperature.value + 273.15, "blank": test_blank.button_pressed}

func burn() -> Dictionary:
	if Work.active():
		return _work(_burn_action, "burn", 1, ["burn", [JSON.stringify(setup()), control_check.button_pressed]])
	return accept(_burn_action())

func _burn_action() -> Dictionary:
	return session.burn(JSON.stringify(setup()), control_check.button_pressed)

func test_precipitate() -> Dictionary:
	if Work.active():
		return _work(func(): return session.test_precipitate(), "test_precipitate", 1, ["test_precipitate", []])
	return accept(session.test_precipitate())

func titrate() -> Dictionary:
	return accept(session.titrate(dose.value))

func calculate() -> Dictionary:
	# The basis is the sulfur weighed for this jar (the recorded setting).
	return accept(session.calculate(endpoint.value, float(session.get_state().setup.sulfur_g)))

func record_lab() -> Dictionary:
	return accept(session.record_lab(NotebookWorkspace.notebook, int(NotebookWorkspace.day)))

func run_pilot() -> Dictionary:
	if Work.active():
		return _work(_pilot_action, "pilot", int(work_days.value), ["run_pilot", [JSON.stringify(pilot_conditions()), int(NotebookWorkspace.day)]])
	return accept(_pilot_action())

func _pilot_action() -> Dictionary:
	return session.run_pilot(JSON.stringify(pilot_conditions()), int(NotebookWorkspace.day))

func record_pilot() -> Dictionary:
	return accept(session.record_pilot(NotebookWorkspace.notebook))

func run_absorber_test() -> Dictionary:
	var action := func(): return session.run_absorber_test(JSON.stringify(absorber_conditions()), int(NotebookWorkspace.day))
	if Work.active():
		return _work(action, "absorber_test", 1, ["run_absorber_test", [JSON.stringify(absorber_conditions()), int(NotebookWorkspace.day)]])
	return accept(action.call())

## RT1b-2: the experiment is requested as research work; its result arrives
## when the work has finished (the panel stays as it was until then).
## UI3: in the background `experiment` ([method, arguments] of the session,
## the call `action` makes) is carried out off the main thread on a copy of
## the panel, which stays locked until the request is made.
func _work(action: Callable, method: String, days: int = 1, experiment: Array = []) -> Dictionary:
	if SandboxWorkspace.background_compute and not experiment.is_empty():
		var begun := Work.start_request(session, "sulfuric", str(experiment[0]), experiment[1], method, days, func(response: Dictionary) -> void:
			_working = false
			if is_instance_valid(_preparing): _preparing.queue_free()
			_preparing = null
			if not is_inside_tree(): return
			Work.lock(self, false, ["CloseSulfuricPanel"])
			_worked(response))
		if begun.get("ok", false):
			_working = true
			Work.lock(self, true, ["CloseSulfuricPanel"])
			var button: Control = find_child(EXPERIMENT_BUTTONS.get(str(experiment[0]), ""), true, false)
			if button != null: _preparing = Work.ResearchJobs.preparing_label(button)
		else:
			status.text = str(begun.get("error", {}).get("message", ""))
		return begun
	var response := Work.request(session, "sulfuric", action, method, days)
	_worked(response)
	return response

func _worked(response: Dictionary) -> void:
	result = {}
	refresh()
	if not response.get("ok", false):
		status.text = str(response.get("error", {}).get("message", ""))

## Lock the panel while its work is unfinished, and the estimate line.
func _refresh_work() -> void:
	if work_estimate == null:
		return
		work_estimate.visible = Work.active()
	work_pilot_estimate.visible = Work.active()
	if work_days != null:
		work_days.get_parent().visible = Work.active()
	if not Work.active():
		return
	var job := Work.pending("sulfuric")
	Work.lock(self, not job.is_empty() or _working, ["CloseSulfuricPanel"])
	if not job.is_empty():
		status.text = Work.pending_text(job)
		work_estimate.text = ""
		work_pilot_estimate.text = ""
		_estimated = ""
		return
	var key := JSON.stringify([setup(), control_check.button_pressed, pilot_conditions(), int(work_days.value)])
	if key == _estimated:
		return
	_estimated = key
	work_estimate.text = Work.estimate_text(Work.request(session, "sulfuric", _burn_action, "", 1, true))
	work_pilot_estimate.text = Work.estimate_text(Work.request(session, "sulfuric", _pilot_action, "", int(work_days.value), true), int(work_days.value))

func record_absorber_test() -> Dictionary:
	return accept(session.record_absorber_test(NotebookWorkspace.notebook))

func create_claim() -> Dictionary:
	return accept(session.create_claim(NotebookWorkspace.notebook, claim.text))

## NOTE2d: the widest the tolerance may be.
func _render_limit(note: Dictionary) -> void:
	if tolerance_limit != null: StudyColumn.study_limit(tolerance_limit, tolerance, expected.value, 0.01, note)


func predict() -> Dictionary:
	return accept(session.predict(NotebookWorkspace.notebook, expected.value / 100.0, tolerance.value / 100.0))

func link_evidence() -> Dictionary:
	return accept(session.link_evidence(NotebookWorkspace.notebook, str(View.value(role))))

func accept(response: Dictionary) -> Dictionary:
	result = response
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response

static func _percent(value: float) -> String:
	return "%.1f" % (value * 100.0)

## Uncertainties get one more digit than the reading (they are smaller).
func _reading_line(key: String, reading: Variant, scale: float, digits: int) -> String:
	if not reading is Dictionary: return ""
	var format := "%." + str(digits) + "f"
	return tr(key) % [format % (float(reading.value) * scale), Uncertainty.number(float(reading.standard_uncertainty) * scale, digits + 1)]

func refresh() -> void:
	_refresh_work()
	var state: Dictionary = session.get_state()
	_render_shelf(state.get("shelf", []))
	var codes: Array = state.get("observations", [])
	var lines: Array[String] = []
	for code in ["blue_flame", "pungent_gas_filled", "reddish_brown_gas", "liquid_drops_on_glass", "white_crystals_on_glass"]:
		if code in codes: lines.append(tr("sulfuric_panel.observation." + code))
	observation_result.text = "\n".join(lines)
	precipitate_result.text = ""
	if "precipitate_dissolved" in codes: precipitate_result.text = tr("sulfuric_panel.observation.precipitate_dissolved")
	elif "precipitate_remained" in codes: precipitate_result.text = tr("sulfuric_panel.observation.precipitate_remained")
	elif state.get("precipitate_tested", false): precipitate_result.text = tr("research_notebook.prediction_dialog.text_4")
	# P4a: no reading before the first titration; afterwards only the latest
	# reading. The end point used by 「硫酸になった割合を計算する」 is that
	# burette reading (the calculation refuses any other), so its input is not
	# shown as a second, stale 「終点までの滴下量」 line.
	var titrated: bool = state.get("ph") != null and state.get("used_ml") != null
	titration_result.text = tr("sulfuric_panel.endpoint_reading") % ["%.2f" % float(state.ph), "%.2f" % float(state.used_ml)] if titrated else ""
	titration_result.visible = titrated
	if titrated: endpoint.set_value_no_signal(float(state.used_ml))
	endpoint.visible = false
	_label_of(endpoint).visible = false
	var fraction: Variant = state.get("fraction")
	fraction_result.text = ""
	if fraction is Dictionary and state.get("sulfur_basis_mol") != null:
		var basis := float(state.sulfur_basis_mol)
		fraction_result.text = tr("sulfuric_panel.fraction_result") % ["%.5f" % (float(fraction.value) * basis), "%.5f" % basis, _percent(float(fraction.value))]
	var pilot: Variant = state.get("pilot")
	pilot_result.text = ""
	water_warning.visible = false
	if pilot is Dictionary:
		pilot_result.text = "\n".join([
			_reading_line("sulfuric_panel.result_conversion", pilot.conversion, 100.0, 1),
			_reading_line("sulfuric_panel.result_acid_strength", pilot.acid_strength, 100.0, 1),
			_reading_line("sulfuric_panel.result_nitre", pilot.nitre, 100.0, 2),
			_reading_line("sulfuric_panel.result_exit_so2", pilot.exit_so2, 1.0, 3),
			_reading_line("sulfuric_panel.result_exit_nox", pilot.exit_nox, 1.0, 3)])
		# CH1c-2: the absorber's recovery from its inlet and exit readings.
		if pilot.get("nox_recovery") is Dictionary:
			pilot_result.text += "\n" + _reading_line("sulfuric_panel.result_nox_recovery", pilot.nox_recovery, 100.0, 1)
		water_warning.visible = bool(pilot.get("water_short", false))
	var test: Variant = state.get("absorber")
	absorber_result.text = ""
	if test is Dictionary:
		var test_lines: Array[String] = []
		if test.inlet is Dictionary: test_lines.append(tr("sulfuric_panel.result_inlet") % ("%.3f%%" % (float(test.inlet.value) * 100.0)))
		if test.outlet is Dictionary: test_lines.append(tr("sulfuric_panel.result_outlet") % ("%.3f%%" % (float(test.outlet.value) * 100.0)))
		if test.recovery is Dictionary: test_lines.append(_reading_line("sulfuric_panel.result_recovery", test.recovery, 100.0, 1))
		absorber_result.text = "\n".join(test_lines)
	_refresh_prediction()
	var note: Dictionary = session.study_state(NotebookWorkspace.notebook)
	study_result.text = str(note.get("text", ""))
	_render_limit(note)

func _render_shelf(rows: Array) -> void:
	for child in shelf_rows.get_children(): child.queue_free()
	var names := {"sulfuric-sulfur": "sulfuric_panel.reagent_sulfur", "sulfuric-nitre": "sulfuric_panel.reagent_nitre",
		"sulfuric-titrant": "sulfuric_panel.reagent_titrant", "sulfuric-barium-chloride": "RUST_LAB_REAGENT_BARIUM_CHLORIDE",
		"sulfuric-dilute-hcl": "RUST_LAB_REAGENT_ACID", "sulfuric-water": "RUST_LAB_REAGENT_WATER",
		"sulfuric-bell-jar": "sulfuric_panel.apparatus_jar", "sulfuric-spoon": "sulfuric_panel.apparatus_spoon"}
	for entry: Dictionary in rows:
		var line := View.row(shelf_rows)
		var name_label := View.label(tr(str(names.get(str(entry.id), ""))), "", true)
		line.add_child(name_label)
		if entry.get("kind", "") == "reagent":
			line.add_child(View.label("%.2f %s" % [float(entry.amount), str(entry.unit)], "MonoLabel"))

func _refresh_prediction() -> void:
	if prediction_text == null or session == null: return
	var prediction: Dictionary = session.prediction_view(NotebookWorkspace.notebook, JSON.stringify(pilot_conditions()))
	match str(prediction.get("status", "")):
		"estimate":
			prediction_text.text = tr("sulfuric_panel.prediction_estimate") % [_percent(float(prediction.conversion)), Uncertainty.number(float(prediction.standard_uncertainty) * 100.0), "%.2f" % float(prediction.nitre_per_100_sulfur)]
		"unsupported":
			prediction_text.text = tr("RUST_RECOVERY_PREDICTION_UNSUPPORTED")
		_:
			prediction_text.text = tr("sulfuric_panel.prediction_unmeasured")
