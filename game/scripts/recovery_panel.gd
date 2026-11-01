extends PanelContainer
## R1 controls only. Native sessions own chemistry, measurement and evidence.
const View = preload("res://scripts/research_notebook.gd")
var mode := "lab"
var session: RefCounted
var lime: SpinBox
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
var role: OptionButton
var status: Label
var lab_result: Label
var pilot_result: Label
var study_result: Label
var center_scroll: ScrollContainer
var right_scroll: ScrollContainer
var result: Dictionary = {}

static func open(parent: Node, context: String = "lab") -> Control:
	var layer := CanvasLayer.new()
	layer.layer = 20
	parent.add_child(layer)
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.mode = context
	panel.name = "AmmoniaRecoveryPanel"
	layer.add_child(panel)
	panel.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	panel.offset_left = 32
	panel.offset_top = 68
	panel.offset_right = -32
	panel.offset_bottom = -24
	return panel

func _ready() -> void:
	session = NotebookWorkspace.ensure_recovery()
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label("アンモニアの回収", "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, "閉じる", func():
		var owner_screen := get_parent().get_parent()
		if owner_screen.has_method("refresh"): owner_screen.refresh()
		get_parent().queue_free())
	shell.add_child(View.label("回収率は運転条件から化学モデルで求めた推定です。", "WarningLabel", true))
	var body := View.row(shell)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	body.add_theme_constant_override("separation", 20)
	var left := View.column(View.scrollbox(body))
	left.custom_minimum_size.x = 280
	left.add_child(View.label("アンモニア回収の運転条件", "SectionTitle"))
	lime = _number(left, "消石灰 化学量論の {倍率} 倍", 0, 2, 0.05, 1)
	temperature = _number(left, "温度 {温度} ℃", 25, 100, 1, 80)
	stages = _number(left, "段数 {段数}", 1, 128, 1, 1)
	stages.editable = mode == "pilot"
	left.add_child(View.label("段効率 0.65（装置の設計による推定）", "NoteLabel", true))
	steam = _number(left, "水蒸気 {量} kg/h", 0, 100, 0.000001, 0.2)
	minutes = _number(left, "時間 {分} 分", 1, 240, 1, 60)
	steam_enabled = CheckBox.new()
	steam_enabled.text = "水蒸気を通す（する／しない）"
	steam_enabled.button_pressed = true
	left.add_child(steam_enabled)
	left.add_child(View.label("アンモニアの吸収" if mode == "pilot" else "吸収瓶", "SectionTitle"))
	absorber_temperature = _number(left, "温度 {温度} ℃" if mode == "pilot" else "吸収瓶の温度 {温度} ℃", 0, 100, 1, 25)
	absorber_stages = _number(left, "段数 {段数}", 1, 128, 1, 2 if mode == "pilot" else 1)
	absorber_stages.editable = mode == "pilot"
	absorber_water = _number(left, "吸収水 供給液の水量の {倍率} 倍", 0.1, 10, 0.1, 1)
	acid_volume = _number(left, "吸収液の量 {mL} mL", 20, 500, 1, 100)
	absorber_water.visible = mode == "pilot"
	absorber_water.get_parent().get_child(absorber_water.get_index()-1).visible = mode == "pilot"
	acid_volume.visible = mode != "pilot"
	acid_volume.get_parent().get_child(acid_volume.get_index()-1).visible = mode != "pilot"
	left.add_child(View.label("段効率 0.90（装置の設計による推定）", "NoteLabel", true))
	View.button(left, "運転条件を適用", apply_conditions).name = "ApplyRecoveryConditions"
	center_scroll = View.scrollbox(body)
	var center := View.column(center_scroll)
	center.custom_minimum_size.x = 330
	center.add_child(View.label("蒸留装置 → 吸収瓶", "SectionTitle"))
	center.add_child(View.label("塩化アンモニウム水溶液\n消石灰（水酸化カルシウム）\n希塩酸（吸収用）", "", true))
	blank = CheckBox.new()
	blank.text = "対照"
	center.add_child(blank)
	View.button(center, "蒸留して気体を吸収瓶へ", distill).name = "DistillAmmonia"
	center.add_child(View.label("滴定に使う試薬 NaOH", "NoteLabel"))
	dose = _number(center, "滴下量 {mL} mL", 0.01, 100, 0.01, 1)
	View.button(center, "滴定する", titrate).name = "TitrateAmmonia"
	endpoint = _number(center, "終点までの滴下量 {値} mL（±{不確かさ}）", 0, 1000, 0.01, 0)
	View.button(center, "回収率を計算する", calculate_recovery).name = "CalculateAmmoniaRecovery"
	lab_result = View.label("", "MonoLabel", true)
	center.add_child(lab_result)
	center.add_child(View.label("酸で全量を捕集して測った、追い出し側の回収率です。", "WarningLabel", true))
	View.button(center, "この運転を研究ノートに記録", record_lab).name = "RecordRecoveryExperiment"
	right_scroll = View.scrollbox(body)
	var right := View.column(right_scroll)
	right.custom_minimum_size.x = 370
	right.add_child(View.label("研究ノート", "SectionTitle"))
	claim = LineEdit.new()
	claim.placeholder_text = "消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる"
	claim.custom_minimum_size.x = 350
	right.add_child(claim)
	View.button(right, "＋主張を追加", create_claim).name = "RecoveryClaim"
	expected = _number(right, "回収率 {値}%", 0, 100, 0.1, 95)
	tolerance = _number(right, "± %", 0.1, 20, 0.1, 2)
	View.button(right, "＋事前予測を登録", predict).name = "RecoveryPrediction"
	role = View.option(right, "証拠")
	for entry in [["観察・測定", "observation"], ["検証", "validation"], ["再現実験", "reproduction"]]:
		View.add_option(role, entry[0], entry[1])
	View.button(right, "証拠を紐付ける", link_evidence).name = "RecoveryEvidence"
	study_result = View.label("", "", true)
	right.add_child(study_result)
	right.add_child(HSeparator.new())
	var pilot_button := View.button(right, "運転条件を適用", run_pilot)
	pilot_button.name = "RunRecoveryPilot"
	pilot_button.visible = mode == "pilot"
	pilot_result = View.label("", "MonoLabel", true)
	right.add_child(pilot_result)
	View.button(right, "この運転を研究ノートに記録", record_pilot).name = "RecordRecoveryPilot"
	status = View.label("", "NoteLabel", true)
	shell.add_child(status)
	load_conditions(session.get_state().conditions)
	refresh()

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

func load_conditions(conditions: Dictionary) -> void:
	lime.value = float(conditions.lime_stoichiometric_ratio)
	temperature.value = float(conditions.temperature_k) - 273.15
	stages.value = int(conditions.stages) if mode == "pilot" else 1
	absorber_temperature.value = float(conditions.absorber.temperature_k) - 273.15
	absorber_stages.value = int(conditions.absorber.stages) if mode == "pilot" else 1
	absorber_water.value = float(conditions.absorber.water_ratio_kg_per_kg_feed_water)
	steam.value = float(conditions.steam_ratio_kg_per_kg_water) * water_flow(float(conditions.contact_time_s), int(stages.value))
	minutes.value = float(conditions.contact_time_s) / 60.0
	steam_enabled.button_pressed = steam.value > 0

func water_flow(seconds: float, stage_count: int) -> float:
	# The pilot is an explicit 10 kg batch; the bench uses 0.1 kg solvent.
	return (10.0 if mode == "pilot" else 0.1) * 3600.0 / maxf(seconds * stage_count, 1.0)

func conditions() -> Dictionary:
	var value: Dictionary = session.get_state().conditions.duplicate(true)
	value.lime_stoichiometric_ratio = lime.value
	value.temperature_k = temperature.value + 273.15
	value.stages = int(stages.value)
	value.steam_ratio_kg_per_kg_water = snappedf(steam.value / water_flow(minutes.value * 60.0, int(stages.value)), 0.000000001) if steam_enabled.button_pressed else 0.0
	value.contact_time_s = minutes.value * 60.0
	value.stage_efficiency = 0.65
	value.absorber.temperature_k = absorber_temperature.value + 273.15
	value.absorber.stages = int(absorber_stages.value)
	value.absorber.stage_efficiency = 0.90
	value.absorber.water_ratio_kg_per_kg_feed_water = absorber_water.value if mode == "pilot" else acid_volume.value / 100.0
	return value

func apply_conditions() -> Dictionary:
	return accept(session.set_conditions(JSON.stringify(conditions())))

func distill() -> Dictionary:
	return accept(session.distill(JSON.stringify(conditions()), blank.button_pressed, acid_volume.value))

func titrate() -> Dictionary:
	return accept(session.titrate(dose.value))

func calculate_recovery() -> Dictionary:
	return accept(session.calculate_recovery(endpoint.value))

func record_lab() -> Dictionary:
	return accept(session.record_lab(NotebookWorkspace.notebook, int(NotebookWorkspace.day)))

func create_claim() -> Dictionary:
	return accept(session.create_claim(NotebookWorkspace.notebook, claim.text))

func predict() -> Dictionary:
	return accept(session.predict(NotebookWorkspace.notebook, expected.value / 100, tolerance.value / 100))

func link_evidence() -> Dictionary:
	return accept(session.link_evidence(NotebookWorkspace.notebook, str(View.value(role))))

func run_pilot() -> Dictionary:
	return accept(session.run_pilot(JSON.stringify(conditions()), int(NotebookWorkspace.day)))

func record_pilot() -> Dictionary:
	return accept(session.record_pilot(NotebookWorkspace.notebook))

func accept(response: Dictionary) -> Dictionary:
	result = response
	status.text = "" if response.get("ok", false) else str(response.get("error", {}).get("message", ""))
	refresh()
	return response

func refresh() -> void:
	var state: Dictionary = session.get_state()
	lab_result.text = str(state.get("lab_text", ""))
	pilot_result.text = str(state.get("pilot_text", ""))
	var note: Dictionary = session.study_state(NotebookWorkspace.notebook)
	study_result.text = str(note.get("text", ""))
