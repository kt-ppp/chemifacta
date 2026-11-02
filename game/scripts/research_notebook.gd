extends Control
## Player-authored records, evidence and predictions; no simulation truth reads.

const Graph = preload("res://scripts/notebook_graph.gd")
const SandboxBar = preload("res://scripts/sandbox_bar.gd")
const STAGES := {
	"Unobserved": "· 未観測", "Observed": "◉ 観測済み", "Candidate": "○ 候補",
	"Verified": "◎ 検証済み", "Reproducible": "★ 再現性確認済み", "IndustrialEstablished": "▣ 工業的に確立済み",
}
const REASONS := {
	"PredictedPilotAgreement": "工業的に確立済み", "PilotRecordRequired": "この運転を研究ノートに記録", "ReproducibilityRequired": "再現性確認済み",
	"NoHypothesis": "仮説が未登録", "NotSupporting": "支持として登録されていません",
	"PredictionNotPrior": "予測は結果の記録前に登録が必要", "BaselineNotPrior": "基準の記録が予測より後です",
	"PredictionMismatch": "事前予測と一致しません", "NotIndependent": "別日または別分取が必要",
	"SameMethodWithoutValidControl": "別手法または有効な対照が必要", "InvalidControl": "対照の条件が不適切",
	"UncalibratedMeasurement": "計器の校正が必要", "BaselineNotSupporting": "基準が支持証拠ではありません",
	"BaselineNotValidated": "基準が検証済みではありません", "ConditionsDiffer": "操作・条件・手法が異なります",
	"ObservableMismatch": "比較する観測・測定が異なります", "QuantitativeComparisonRequired": "定量測定が必要",
	"UnitMismatch": "単位が異なります", "OutsideUncertainty": "誤差上限の区間が重なりません",
	"IndustrialAdapterRequired": "工業運転の検証は未対応",
	"RelevantObservable": "観測・測定を関連付け", "SupportsHypothesis": "仮説を支持",
	"ContradictsClaim": "主張との矛盾あり", "IndependentPredictedValidation": "事前予測付き独立検証が成立",
	"IndependentAgreementWithinUncertainty": "同条件の独立再実験が誤差範囲で一致",
}
const UNITS := Graph.UNITS
var notebook: RefCounted
var state: Dictionary = {}
var selected_records: Array = []
var selected_record := 0
var selected_claim := 0
var graph: Control
var status_label: Label
var _record_rows: VBoxContainer
var _detail_rows: VBoxContainer
var _claim_rows: VBoxContainer
var _assessment: Label
var _hypothesis: LineEdit
var _sample_filter: OptionButton
var _template_filter: OptionButton
var _x_axis: OptionButton
var _y_axis: OptionButton
var _legend: VBoxContainer
var _datum: OptionButton
var _role: OptionButton
var _baseline: OptionButton
var _prediction: OptionButton
var _control: OptionButton
var _stance: OptionButton
var _rationale: LineEdit
var _expanded_steps: Dictionary = {}
var _prediction_rows: VBoxContainer
var _sample_rows: VBoxContainer


func _ready() -> void:
	NotebookWorkspace.ensure_sessions()
	notebook = NotebookWorkspace.notebook
	_build_ui()
	refresh()


func _build_ui() -> void:
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	add_sandbox_bar(self, "research_notebook", margin)
	var shell := column(margin)
	var header := row(shell)
	header.add_child(label("CHEMIFACTA", "PanelTitle"))
	header.add_child(label(" / 研究ノート", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	button(header, "アンモニアの回収", func(): load("res://scripts/recovery_panel.gd").open(self, "notebook")).name = "OpenAmmoniaRecovery"
	button(header, "化学式ラボ", func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	button(header, "全体を保存", func(): _result(NotebookWorkspace.save_workspace(), "✓ 実験とノートを保存しました"))
	button(header, "読み込み", _load_workspace)
	status_label = label("実験 → 記録 → 比較 → 仮説 → 事前予測 → 検証", "MutedLabel")
	status_label.custom_minimum_size.y = 28
	shell.add_child(status_label)
	var body := row(shell)
	body.add_theme_constant_override("separation", 16)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var left := panel(body, "実験記録", 312)
	var filters := row(left)
	_sample_filter = option(column(filters), "試料で絞り込み")
	_sample_filter.name = "SampleFilter"
	_template_filter = option(column(filters), "テンプレート")
	_template_filter.name = "TemplateFilter"
	_sample_filter.item_selected.connect(func(_i: int): _render_records())
	_template_filter.item_selected.connect(func(_i: int): _render_records())
	var scroll := scrollbox(left)
	scroll.custom_minimum_size.y = 228
	scroll.size_flags_stretch_ratio = 0.42
	_record_rows = column(scroll)
	left.add_child(label("記録の詳細 / 行を押すと展開", "SectionTitle"))
	var detail_scroll := scrollbox(left)
	detail_scroll.name = "RecordDetailScroll"
	_detail_rows = column(detail_scroll)
	var center := panel(body, "条件と測定の比較")
	center.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var axes := row(center)
	_x_axis = option(column(axes), "X 条件")
	_y_axis = option(column(axes), "Y 測定・対象")
	_x_axis.item_selected.connect(func(_i: int): update_graph())
	_y_axis.item_selected.connect(func(_i: int): update_graph())
	graph = Graph.new()
	graph.name = "ComparisonGraph"
	graph.custom_minimum_size = Vector2(200, 160)
	graph.size_flags_vertical = Control.SIZE_EXPAND_FILL
	center.add_child(graph)
	var legend_scroll := scrollbox(center)
	legend_scroll.custom_minimum_size.y = 72
	legend_scroll.size_flags_vertical = Control.SIZE_FILL
	_legend = column(legend_scroll)
	center.add_child(label("誤差棒：標準不確かさ u。点は実測のみ。\n体積の mL 表示は m³ からの単位換算です。", "NoteLabel", true))
	var samples_scroll := scrollbox(center)
	samples_scroll.custom_minimum_size.y = 48
	samples_scroll.size_flags_vertical = Control.SIZE_FILL
	_sample_rows = column(samples_scroll)
	button(center, "未知試料・同定候補を編集", _sample_dialog)
	var right := panel(body, "主張と証拠", 336)
	var controls := scrollbox(right)
	controls.name = "ClaimControlsScroll"
	var fields := column(controls)
	_claim_rows = column(fields)
	button(fields, "＋ 主張を追加", _claim_dialog)
	fields.add_child(label("仮説", "SectionTitle"))
	_hypothesis = edit(fields, "説明・検証したい仮説")
	button(fields, "仮説を更新", func():
		if _result(notebook.set_hypothesis(selected_claim, _hypothesis.text), "仮説を更新しました"):
			refresh())
	button(fields, "＋ 事前予測を登録", _prediction_dialog)
	_prediction_rows = column(fields)
	fields.add_child(label("選択した記録を証拠にする", "SectionTitle"))
	_datum = option(fields, "観察・測定")
	_stance = option(fields, "主張との関係")
	for entry in [["支持", "Supports"], ["矛盾", "Contradicts"], ["関連", "Related"]]:
		add_option(_stance, entry[0], entry[1])
	_role = option(fields, "証拠の役割")
	for entry in [["観測・候補", "Observation"], ["事前予測付き検証", "Validation"], ["同条件の再現実験", "Reproduction"]]:
		add_option(_role, entry[0], entry[1])
	_baseline = option(fields, "基準の支持証拠")
	_prediction = option(fields, "登録済みの予測")
	_control = option(fields, "対照の測定（任意・予測と同じ期待結果）")
	_rationale = edit(fields, "支持・矛盾と判断した理由（必須）")
	button(fields, "証拠を紐付ける", link_selected_evidence)
	_assessment = label("主張を選択してください。", "NoteLabel", true)
	_assessment.name = "ClaimAssessment"
	fields.add_child(_assessment)
	right.add_child(label("△ 段階は証拠の支持状態。化学的な正解の保証ではありません。", "WarningLabel", true))


func refresh() -> void:
	notebook = NotebookWorkspace.notebook
	if notebook == null:
		status_label.text = "! NotebookSession を読み込めません。"
		return
	state = notebook.get_state()
	if not state.get("ok", false):
		_result(state)
		return
	clear(_sample_rows)
	for sample: Dictionary in state.samples:
		_sample_rows.add_child(label(str(sample.label) + " / 同定候補", "AccentLabel"))
		_sample_rows.add_child(label("; ".join(sample.identification_candidates) if not sample.identification_candidates.is_empty() else "候補は未記入", "NoteLabel", true))
	var sample_value: Variant = value(_sample_filter)
	var template_value: Variant = value(_template_filter)
	_sample_filter.clear()
	_template_filter.clear()
	add_option(_sample_filter, "すべての試料", 0)
	add_option(_template_filter, "すべての手順", 0)
	for sample: Dictionary in state.samples:
		add_option(_sample_filter, str(sample.label), sample.id)
	for template: Dictionary in state.templates:
		add_option(_template_filter, "#%d %s" % [int(template.id), template.title], template.id)
	choose(_sample_filter, sample_value)
	choose(_template_filter, template_value)
	if selected_record == 0 and not state.records.is_empty():
		selected_record = int(state.records[0].metadata.id)
		selected_records = [selected_record]
	if selected_claim == 0 and not state.claims.is_empty():
		selected_claim = int(state.claims[0].id)
	_render_records()
	_render_axes()
	_render_controls()
	_render_claims()
	_render_detail()
	update_graph()


func _render_records() -> void:
	clear(_record_rows)
	var found := 0
	for record: Dictionary in state.get("records", []):
		var meta: Dictionary = record.metadata
		if int(value(_sample_filter)) > 0 and int(meta.get("sample_id", 0)) != int(value(_sample_filter)):
			continue
		if int(value(_template_filter)) > 0 and int(meta.get("template_id", 0)) != int(value(_template_filter)):
			continue
		found += 1
		var line := row(_record_rows)
		var include := CheckBox.new()
		include.tooltip_text = "比較グラフに含める"
		include.button_pressed = selected_records.has(int(meta.id))
		include.toggled.connect(func(enabled: bool):
			if enabled and not selected_records.has(int(meta.id)):
				selected_records.append(int(meta.id))
			elif not enabled:
				selected_records.erase(int(meta.id))
			update_graph())
		line.add_child(include)
		var date: Dictionary = meta.date
		var entry := button(line, "#%03d  第%d日 %02d:%02d\n%s\n%s / %d 操作" % [int(meta.id), int(date.day), int(date.second_of_day) / 3600, (int(date.second_of_day) % 3600) / 60, meta.purpose, sample_label(meta), record.steps.size()], select_record.bind(int(meta.id)))
		entry.name = "Record_%d" % int(meta.id)
		entry.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		entry.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		entry.tooltip_text = "%s\n手法：%s / 分取：%s" % [meta.purpose, meta.method, meta.aliquot]
		entry.toggle_mode = true
		entry.set_pressed_no_signal(selected_record == int(meta.id))
	if found == 0:
		_record_rows.add_child(label("記録はありません。実験台の\n「ノートに記録」から追加します。", "MutedLabel", true))


func select_record(id: int) -> void:
	selected_record = id
	_expanded_steps.clear()
	_render_records()
	_render_detail()


func _render_detail() -> void:
	clear(_detail_rows)
	_datum.clear()
	var record := record_by_id(selected_record)
	if record.is_empty():
		_detail_rows.add_child(label("記録を選択してください。", "MutedLabel"))
		return
	var meta: Dictionary = record.metadata
	_detail_rows.add_child(label("#%03d  %s" % [int(meta.id), meta.purpose], "AccentLabel", true))
	_detail_rows.add_child(label("%s / 手法：%s\n分取：%s" % [sample_label(meta), meta.method, meta.aliquot], "NoteLabel", true))
	if not str(meta.notes).is_empty():
		_detail_rows.add_child(label(str(meta.notes), "NoteLabel", true))
	for index in range(record.steps.size()):
		var step: Dictionary = record.steps[index]
		var report: Dictionary = step.report
		var text := "%02d  t=%.0f s  %s" % [index + 1, float(report.time_s), operation_text(step.operation)]
		var details: Array[String] = []
		for datum_index in range(report.measurements.size()):
			var reading: Dictionary = report.measurements[datum_index]
			var reading_text := quantity_text(reading)
			details.append(reading_text + " / " + ("校正済み" if reading.calibration == "Calibrated" else "未校正"))
			details.append("分解能 %.6f / 誤差上限 %.6f %s\n± は標準不確かさ u。" % [float(reading.resolution), float(reading.maximum_error), str(UNITS.get(reading.unit, reading.unit))])
			add_option(_datum, "%02d %s" % [index + 1, reading_text], {"record": meta.id, "step": index, "datum": {"Measurement": datum_index}})
		for datum_index in range(report.observations.size()):
			var observation: Dictionary = report.observations[datum_index]
			var observed := observation_text(observation.kind)
			details.append(observed)
			add_option(_datum, "%02d %s" % [index + 1, observed], {"record": meta.id, "step": index, "datum": {"Observation": datum_index}})
		if report.get("indicator") is Dictionary:
			details.append("指示薬：" + color_name(str(report.indicator.get("color", "未判定"))))
			add_option(_datum, "%02d 指示薬" % (index + 1), {"record": meta.id, "step": index, "datum": "Indicator"})
		var notices: Array = report.get("notices", [])
		if not details.is_empty():
			text += "\n" + details[0]
		if not notices.is_empty():
			text += "  △ %d" % notices.size()
		var step_button := button(_detail_rows, text, toggle_step.bind(index))
		step_button.name = "NotebookStep_%d" % index
		step_button.alignment = HORIZONTAL_ALIGNMENT_LEFT
		step_button.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		step_button.tooltip_text = "\n".join(details) + "\n" + notice_text(notices)
		if _expanded_steps.has(index):
			_detail_rows.add_child(label("\n".join(details), "MonoLabel", true))
			if not notices.is_empty():
				_detail_rows.add_child(label("△ " + notice_text(notices), "WarningLabel", true))


func toggle_step(index: int) -> void:
	if _expanded_steps.has(index):
		_expanded_steps.erase(index)
	else:
		_expanded_steps[index] = true
	_render_detail()


func _render_axes() -> void:
	var old_x: Variant = value(_x_axis)
	var old_y: Variant = value(_y_axis)
	_x_axis.clear()
	_y_axis.clear()
	var conditions: Dictionary = {}
	var measurements: Dictionary = {}
	for record: Dictionary in state.records:
		for key: String in record.procedure.conditions:
			conditions[key] = record.procedure.conditions[key]
		for step: Dictionary in record.steps:
			for reading: Dictionary in step.report.measurements:
				var key := str(reading.vessel) + "/" + str(reading.instrument)
				measurements[key] = {"vessel": reading.vessel, "instrument": reading.instrument}
	for key: String in conditions:
		add_option(_x_axis, condition_label(key) + " / " + str(UNITS.get(conditions[key].quantity.unit, "")), key)
	for key: String in measurements:
		add_option(_y_axis, vessel_name(str(measurements[key].vessel)) + " / " + instrument_name(str(measurements[key].instrument)), measurements[key])
	choose(_x_axis, old_x)
	choose(_y_axis, old_y)


func update_graph() -> void:
	clear(_legend)
	if notebook == null or value(_x_axis) == null or value(_y_axis) == null or selected_records.is_empty():
		graph.clear_plot("記録・条件・測定を選択してください。")
		return
	var ids: Array[int] = []
	for id: Variant in selected_records:
		ids.append(int(id))
	var response: Dictionary = notebook.graph_series(ids, {"condition": value(_x_axis), "measurement": value(_y_axis)})
	if not response.get("ok", false):
		graph.clear_plot(str(response.error.message))
		return
	graph.set_series(response.series, condition_label(str(value(_x_axis))))
	var drawn: Array = []
	for point: Dictionary in response.series.points:
		if drawn.has(point.record):
			continue
		drawn.append(point.record)
		var legend_label := label("● #%03d  %s" % [int(point.record), record_by_id(int(point.record)).metadata.purpose], "NoteLabel")
		legend_label.add_theme_color_override("font_color", Color(Graph.SERIES_COLORS[(drawn.size() - 1) % 6]))
		legend_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		_legend.add_child(legend_label)


func _render_claims() -> void:
	clear(_claim_rows)
	for claim: Dictionary in state.claims:
		var response: Dictionary = notebook.assess_claim(int(claim.id))
		var stage := str(response.get("assessment", {}).get("stage", "Unobserved"))
		var entry := button(_claim_rows, str(STAGES.get(stage, stage)) + "\n" + str(claim.statement), select_claim.bind(int(claim.id)))
		entry.name = "Claim_%d" % int(claim.id)
		entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
		entry.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		entry.tooltip_text = str(claim.statement)
		entry.toggle_mode = true
		entry.set_pressed_no_signal(selected_claim == int(claim.id))
		if stage in ["Verified", "Reproducible"]:
			entry.add_theme_color_override("font_color", Color("6CC96B"))
	_render_claim_detail()


func _render_controls() -> void:
	_control.clear()
	add_option(_control, "対照なし（別の手法で検証）", null)
	for record: Dictionary in state.records:
		for step in range(record.steps.size()):
			for index in range(record.steps[step].report.measurements.size()):
				var reading: Dictionary = record.steps[step].report.measurements[index]
				add_option(_control, "#%d 操作%d %s" % [int(record.metadata.id), step + 1, quantity_text(reading)], {"record": record.metadata.id, "step": step, "datum": {"Measurement": index}})


func select_claim(id: int) -> void:
	selected_claim = id
	_render_claims()


func _render_claim_detail() -> void:
	_baseline.clear()
	_prediction.clear()
	clear(_prediction_rows)
	var claim := claim_by_id(selected_claim)
	_hypothesis.text = str(claim.get("hypothesis", "")) if claim.get("hypothesis") != null else ""
	if claim.is_empty():
		_assessment.text = "主張を追加し、観察・測定を紐付けます。"
		return
	for evidence: Dictionary in claim.evidence.values():
		if evidence.stance == "Supports":
			add_option(_baseline, "証拠 #%d / 記録 #%d" % [int(evidence.id), int(evidence.source.record)], evidence.id)
	for registered: Dictionary in claim.predictions.values():
		var prediction: Dictionary = registered.prediction
		add_option(_prediction, "#%d %s" % [int(prediction.id), prediction.statement], prediction.id)
		_prediction_rows.add_child(label("予測 #%d：%s" % [int(prediction.id), prediction.statement], "NoteLabel", true))
	var result: Dictionary = notebook.assess_claim(selected_claim)
	var assessment: Dictionary = result.get("assessment", {})
	var lines: Array[String] = [str(STAGES.get(str(assessment.get("stage", "")), ""))]
	for explanation: Dictionary in assessment.get("explanations", []):
		lines.append("証拠 #%d → 記録 #%d / 操作 %d" % [int(explanation.evidence), int(explanation.source.record), int(explanation.source.step) + 1])
		for contribution: String in explanation.contributions:
			lines.append("✓ " + str(REASONS.get(contribution, "根拠を関連付け")))
		for limitation: String in explanation.limitations:
			lines.append("△ " + str(REASONS.get(limitation, "追加の検証が必要")))
	_assessment.text = "\n".join(lines)


func link_selected_evidence() -> void:
	var claim := claim_by_id(selected_claim)
	if claim.is_empty() or value(_datum) == null:
		_result(NotebookWorkspace.failure("主張と証拠に使う観測・測定を選んでください。"))
		return
	var role: Variant = "Observation"
	if value(_role) == "Validation":
		if value(_baseline) == null or value(_prediction) == null:
			_result(NotebookWorkspace.failure("検証には基準の支持証拠と登録済み予測が必要です。"))
			return
		var control: Variant = null
		if value(_control) != null:
			for registered: Dictionary in claim.predictions.values():
				if registered.prediction.id == value(_prediction):
					control = {"source": value(_control), "expected": registered.prediction.expected}
		role = {"Validation": {"prediction": value(_prediction), "baseline": value(_baseline), "control": control}}
	elif value(_role) == "Reproduction":
		if value(_baseline) == null:
			_result(NotebookWorkspace.failure("再現実験の基準となる検証証拠を選んでください。"))
			return
		role = {"Reproduction": {"baseline": value(_baseline)}}
	var id := NotebookWorkspace.next_id(claim.evidence.values())
	if _result(notebook.link_evidence(selected_claim, {"id": id, "source": value(_datum), "stance": value(_stance), "rationale": _rationale.text, "role": role}), "✓ 証拠を関連付け、段階を再判定しました"):
		refresh()


func _claim_dialog() -> void:
	var dialog := form_dialog("主張を追加")
	var content: VBoxContainer = dialog.get_meta("content")
	var statement := edit(content, "例：試料Aは塩化物を含む可能性がある")
	dialog.confirmed.connect(func():
		var id := NotebookWorkspace.next_id(state.claims)
		if _result(notebook.add_claim(id, statement.text), "主張を追加しました"):
			selected_claim = id
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 160))


func _prediction_dialog() -> void:
	var claim := claim_by_id(selected_claim)
	if claim.is_empty():
		_result(NotebookWorkspace.failure("予測を登録する主張を選んでください。"))
		return
	var dialog := form_dialog("実験の前に予測を登録")
	var content: VBoxContainer = dialog.get_meta("content")
	content.add_child(label("△ 結果の記録より前に登録。検証には別日・別分取と、別手法または対照が必要です。", "WarningLabel", true))
	var statement := edit(content, "予測の説明（必須）")
	var kind := option(content, "予測する結果")
	for entry in [["測定値と誤差上限", "Measurement"], ["白い沈殿が現れる", "PrecipitateAppeared"], ["白い固体が見える", "SolidPresent"], ["目立った変化なし", "NoVisibleChange"]]:
		add_option(kind, entry[0], entry[1])
	var unit := option(content, "量・単位")
	for entry in [["pH", "Ph"], ["温度 / K", "Kelvin"], ["質量 / kg", "Kilogram"], ["体積 / m³", "CubicMetre"]]:
		add_option(unit, entry[0], entry[1])
	var predicted := number(content, "予測値", -100000, 100000, 0.001, 7)
	var bound := number(content, "予測の誤差上限", 0, 100000, 0.001, 0.1)
	dialog.confirmed.connect(func():
		var expected: Dictionary
		if value(kind) == "Measurement":
			expected = {"Measurement": quantity(predicted.value, str(value(unit)), 0, bound.value)}
		elif value(kind) == "NoVisibleChange":
			expected = {"Observation": "NoVisibleChange"}
		else:
			expected = {"Observation": {str(value(kind)): {"color": "White"}}}
		var predictions: Array = []
		for registered: Dictionary in claim.predictions.values():
			predictions.append(registered.prediction)
		if _result(notebook.register_prediction(selected_claim, {"id": NotebookWorkspace.next_id(predictions), "statement": statement.text, "expected": expected}), "✓ 事前予測を登録しました。これから検証実験を行ってください。"):
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 440))


func _sample_dialog() -> void:
	var dialog := form_dialog("未知試料 / プレイヤーの同定候補")
	var content: VBoxContainer = dialog.get_meta("content")
	var choice := option(content, "試料")
	add_option(choice, "＋ 新しい試料", 0)
	for sample: Dictionary in state.samples:
		add_option(choice, sample.label, sample.id)
	var sample_name := edit(content, "試料のラベル（例：試料 A）")
	var candidates := edit(content, "同定候補（自由記述、複数は ; で区切る）")
	content.add_child(label("候補はプレイヤーの仮説です。組成・純度・正体を自動同定しません。", "NoteLabel", true))
	choice.item_selected.connect(func(_index: int):
		for sample: Dictionary in state.samples:
			if sample.id == value(choice):
				sample_name.text = sample.label
				candidates.text = "; ".join(sample.identification_candidates))
	dialog.confirmed.connect(func():
		var guesses: Array[String] = []
		for guess: String in candidates.text.split(";"):
			if not guess.strip_edges().is_empty():
				guesses.append(guess.strip_edges())
		var id := int(value(choice))
		if id == 0:
			id = NotebookWorkspace.next_id(state.samples)
		if _result(notebook.set_sample({"id": id, "label": sample_name.text, "identification_candidates": guesses}), "試料ラベルと同定候補を保存しました"):
			refresh()
			dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 280))


func _load_workspace() -> void:
	if _result(NotebookWorkspace.load_workspace(), "✓ 実験と研究ノートを復元しました"):
		selected_record = 0
		selected_claim = 0
		selected_records.clear()
		refresh()


func _result(response: Dictionary, success: String = "") -> bool:
	var ok := bool(response.get("ok", false))
	status_label.text = success if ok else str(response.get("error", {}).get("message", "操作に失敗しました。"))
	status_label.theme_type_variation = "SuccessLabel" if ok else "DangerLabel"
	status_label.tooltip_text = status_label.text
	return ok


func record_by_id(id: int) -> Dictionary:
	for record: Dictionary in state.get("records", []):
		if int(record.metadata.id) == id:
			return record
	return {}


func claim_by_id(id: int) -> Dictionary:
	for claim: Dictionary in state.get("claims", []):
		if int(claim.id) == id:
			return claim
	return {}


func sample_label(metadata: Dictionary) -> String:
	for sample: Dictionary in state.get("samples", []):
		if sample.id == metadata.get("sample_id"):
			return str(sample.label)
	return "試料未指定"


static func condition_label(key: String) -> String:
	if key in ["base_volume", "added_volume"]:
		return "添加体積（申告値）"
	return key.replace("fraction", "分取割合").replace("temperature_k", "設定温度").replace("tare_kg", "風袋").replace("step.", "操作.")


static func quantity(value_number: float, unit: String, uncertainty: float = 0, bound: float = 0) -> Dictionary:
	return {"value": value_number, "unit": unit, "standard_uncertainty": uncertainty, "maximum_error": bound}


static func quantity_text(reading: Dictionary) -> String:
	var unit := str(reading.get("unit", ""))
	var resolution := float(reading.get("resolution", 0.001))
	var digits := clampi(int(ceil(-log(maxf(resolution, 0.000001)) / log(10.0))), 0, 6)
	var measured := "%.*f ± %.*f" % [digits, float(reading.get("value", 0)), mini(digits + 1, 6), float(reading.get("standard_uncertainty", 0))]
	return "pH " + measured if unit == "Ph" else measured + " " + str(UNITS.get(unit, unit))


static func operation_text(operation: Variant) -> String:
	if not operation is Dictionary or operation.is_empty():
		return "モデル設定（非公開）"
	var kind := str(operation.keys()[0])
	var data: Dictionary = operation[kind] if operation[kind] is Dictionary else {}
	match kind:
		"RunAmmoniaTestTower": return "小型の試験塔"
		"RecordAmmoniaFactory": return "実績の回収率"
		"DistillAmmonia": return "蒸留して気体を吸収瓶へ"
		"RecoverAmmoniaPilot": return "アンモニアの回収"
		"CalculateAmmoniaRecovery": return "回収率を計算する"
		"Transfer": return "%s → %s / 分取 %.4f" % [data.get("from", "容器"), data.get("to", "容器"), float(data.get("fraction", 0))]
		"SetBath": return "恒温槽 / %s K" % str(data.get("temperature_k", "解除"))
		"Calibrate": return "%s / 校正" % data.get("instrument", "計器")
		"Measure": return "%s / 測定 %s" % [vessel_name(str(data.get("vessel", ""))), instrument_name(str(data.get("instrument", "")))]
		"Observe": return "%s / 観察" % data.get("vessel", "容器")
		"Mix": return "%s / 混合" % data.get("vessel", "容器")
		"Advance": return "%.0f s 経過" % float(data.get("seconds", 0))
		"SetHeater": return "加熱 %.2f W" % float(data.get("power_w", 0))
		"WeighAdd": return "秤量分取 %.4f kg" % float(data.get("mass_kg", 0))
		"FlameTest": return vessel_name(str(data.get("vessel", ""))) + " / 炎色反応"
		"FilterWet": return "湿式ろ過（付着母液あり）"
		"WashCrystals": return "結晶の洗浄 / 水基準 %.1f mL" % (float(data.get("wash_water_kg", 0)) * 1000)
		"EvaporateFor": return "蒸発 %.0f s / %.0f W" % [float(data.get("seconds", 0)), float(data.get("power_w", 0))]
		"Filter": return "ろ過"
		"Indicate": return "指示薬で観測"
		"Evaporate": return "蒸発 %.4f kg" % float(data.get("water_kg", 0))
		"Dry": return "乾燥"
	return "公開操作（表示は未対応）"


static func observation_text(kind: Variant) -> String:
	var name := str(kind)
	var color := ""
	if kind is Dictionary and not kind.is_empty():
		name = str(kind.keys()[0])
		if kind[name] is Dictionary and kind[name].has("color"):
			color = "（" + color_name(str(kind[name].color)) + "）"
	return str({"PungentGasEvolving": "刺激臭のある気体が出ている", "GasEvolutionStopped": "気体が出なくなった", "PrecipitateAppeared": "沈殿が現れた", "SolidPresent": "固体を観測", "Turbid": "濁りを観測", "SolidDisappeared": "固体が消えた", "NoVisibleChange": "目立った変化なし", "SolventLevelFell": "液面が下がった", "FlameColor": "炎色を観測", "FlameMasked": "強い黄色のため他の弱い色の有無は判定できません"}.get(name, "観察（表示未対応）")) + color


static func color_name(color: String) -> String:
	return str({"White": "白色", "Colorless": "無色", "Red": "赤色", "Orange": "橙色", "YellowOrange": "黄橙色", "Yellow": "黄色", "Green": "緑色", "Blue": "青色", "RedViolet": "赤紫色", "Violet": "紫色", "OrangeRed": "橙赤色"}.get(color, "色は未判定"))


static func vessel_name(id: String) -> String:
	if (SandboxWorkspace.active or NotebookWorkspace.is_challenge()) and id.begins_with("unknown-"):
		return "塩湖の鹹水 " + id.trim_prefix("unknown-").to_upper()
	return str({"recovery-flask": "蒸留装置", "recovery-absorber": "吸収瓶", "recovery-lime": "消石灰（水酸化カルシウム）", "recovery-titrant": "滴定に使う試薬 NaOH", "paper": "ろ紙 / 捕集物", "gypsum-paper": "予備ろ紙 / 捕集物", "unknown-a": "未知試料 A", "unknown-b": "未知試料 B", "beaker": "ビーカー", "filtrate": "ろ液容器", "waste": "排液容器", "test-a": "試験容器 A", "test-b": "試験容器 B", "test-c": "試験容器 C"}.get(id, id.replace("beaker-", "容器 ")))


static func instrument_name(id: String) -> String:
	return str({"test-tower-inlet-concentration": "入口の濃度", "test-tower-outlet-concentration": "出口の濃度", "test-tower-inferred-stage-efficiency": "段効率", "test-tower-inferred-hetp": "等価段の高さ", "test-tower-measured-stripping-recovery": "回収率", "pilot-measured-total-recovery": "回収率", "factory-total-ammonia-recovery": "実績の回収率", "pilot-recovered-concentration": "出口の濃度", "recovery-volume": "終点までの滴下量", "recovery-ph": "pH計", "recovery-back-titration": "回収率", "client-inspection-mass": "依頼主の天秤", "balance": "天秤", "ph-meter": "pH計", "thermometer": "温度計", "cylinder": "メスシリンダー"}.get(id, id))


static func notice_text(notices: Array) -> String:
	var texts: Array[String] = []
	for notice: Variant in notices:
		var key := str(notice.keys()[0]) if notice is Dictionary and not notice.is_empty() else str(notice)
		texts.append(str({"QuantitativeAcidTrapStrippingRecovery": "酸で全量を捕集して測った、追い出し側の回収率です。", "ApproximateModel": "近似モデルを使用", "NoKinetics": "平衡は即時計算。反応速度は未再現", "ReactionHeatUnevaluated": "溶解・結晶化・反応熱は未評価", "UncalibratedInstrument": "未校正の計器", "PhUnavailable": "この条件では pH 測定不可", "EquilibriumUnavailable": "平衡計算の適用範囲外", "IdealFilter": "理想ろ過の近似", "ColorModelUnavailable": "指示薬の色を判定不可", "IndicatorProbeApproximation": "指示薬は系を変化させない色のプローブ", "GasReactionsNotModeled": "気体の反応はモデルの対象外", "DryResidueUnidentified": "乾燥残留物の化学種は未同定", "EvaporationApproximation": "蒸発は指定した熱配分による近似", "RetainedMotherLiquorApproximation": "付着する母液量は近似", "WashDisplacementApproximation": "洗浄による液の置換は近似", "FlameProbeApproximation": "炎色は定性的なプローブ", "ConcentratedSolutionExtrapolation": "濃厚溶液への外挿。定量値は信頼性の範囲外"}.get(key, "モデルの注意事項あり（詳細表示は未対応）")))
	return "\n".join(texts)


func form_dialog(title_text: String) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.title = title_text
	dialog.ok_button_text = "登録"
	dialog.cancel_button_text = "閉じる"
	dialog.dialog_hide_on_ok = false
	dialog.theme = theme
	style_dialog(dialog, theme)
	dialog.max_size = Vector2i(1000, 680)
	add_child(dialog)
	var scroll := scrollbox(dialog)
	scroll.custom_minimum_size = Vector2(520, 80)
	var content := column(scroll)
	content.custom_minimum_size.x = 520
	dialog.set_meta("content", content)
	dialog.canceled.connect(func(): dialog.queue_free())
	return dialog


static func style_dialog(dialog: AcceptDialog, ui_theme: Theme) -> void:
	dialog.add_theme_stylebox_override("panel", ui_theme.get_stylebox("panel", "PanelContainer"))
	var frame: StyleBoxFlat = ui_theme.get_stylebox("panel", "PanelContainer").duplicate()
	frame.bg_color = Color("222A35")
	frame.expand_margin_top = 32
	dialog.add_theme_stylebox_override("embedded_border", frame)
	dialog.add_theme_color_override("title_color", Color("E4EAF1"))


static func label(text: String, variation: String = "", wrap: bool = false) -> Label:
	var control := Label.new()
	control.text = text
	control.theme_type_variation = variation
	if wrap:
		control.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return control


static func add_sandbox_bar(screen: Control, active: String, margin: MarginContainer = null) -> Control:
	return SandboxBar.install(screen, active, margin)


static func column(parent: Node) -> VBoxContainer:
	var control := VBoxContainer.new()
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	return control


static func row(parent: Node) -> HBoxContainer:
	var control := HBoxContainer.new()
	parent.add_child(control)
	return control


static func panel(parent: Node, title: String, width: int = 0) -> VBoxContainer:
	var control := PanelContainer.new()
	control.custom_minimum_size.x = width
	parent.add_child(control)
	var content := column(control)
	content.add_child(label(title, "PanelTitle"))
	return content


static func scrollbox(parent: Node) -> ScrollContainer:
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	parent.add_child(scroll)
	return scroll


static func button(parent: Node, text: String, action: Callable) -> Button:
	var control := Button.new()
	control.text = text
	control.custom_minimum_size.y = 28
	control.pressed.connect(action)
	parent.add_child(control)
	return control


static func edit(parent: Node, placeholder: String) -> LineEdit:
	var control := LineEdit.new()
	control.placeholder_text = placeholder
	control.max_length = 512
	control.custom_minimum_size.y = 32
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(control)
	return control


static func option(parent: Node, title: String) -> OptionButton:
	parent.add_child(label(title, "NoteLabel"))
	var control := OptionButton.new()
	control.fit_to_longest_item = false
	control.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	control.custom_minimum_size = Vector2(100, 28)
	parent.add_child(control)
	return control


static func add_option(control: OptionButton, text: String, data: Variant) -> void:
	control.add_item(text)
	control.set_item_metadata(control.item_count - 1, data)


static func value(control: OptionButton) -> Variant:
	return control.get_item_metadata(control.selected) if control.selected >= 0 else null


static func choose(control: OptionButton, data: Variant) -> void:
	for index in range(control.item_count):
		if control.get_item_metadata(index) == data:
			control.select(index)
			return


static func number(parent: Node, title: String, minimum: float, maximum: float, step: float, initial: float) -> SpinBox:
	var line := row(parent)
	var text := label(title, "MutedLabel")
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(text)
	var control := SpinBox.new()
	control.min_value = minimum
	control.max_value = maximum
	control.step = step
	control.value = initial
	control.custom_minimum_size = Vector2(160, 32)
	line.add_child(control)
	return control


static func clear(parent: Node) -> void:
	for child: Node in parent.get_children():
		parent.remove_child(child)
		child.queue_free()
