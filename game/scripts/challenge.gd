extends Control
## Client request and measured assay history, using only ChallengeView.
const View = preload("res://scripts/research_notebook.gd")
const QUALITY_FINDINGS := {
	"bitter": "苦みがある。",
	"hygroscopic": "湿気を吸って固まりやすい。",
	"cloudy_when_dissolved": "水に溶かすと濁る。",
}
var state: Dictionary = {}
var status_label: Label
var _request: VBoxContainer
var _history: VBoxContainer
var _submission: VBoxContainer
var _vessel: OptionButton
var _claim: OptionButton
var _hint: Control


func _ready() -> void:
	NotebookWorkspace.ensure_sessions()
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 12)
	add_child(margin)
	var shell := View.column(margin)
	var header := View.row(shell)
	header.add_child(View.label("CHEMIFACTA", "PanelTitle"))
	header.add_child(View.label(" / 研究課題", "ScreenTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	View.button(header, "地域", func(): get_tree().change_scene_to_file("res://scenes/region.tscn"))
	View.button(header, "地図", func(): get_tree().change_scene_to_file("res://scenes/region_map.tscn"))
	View.button(header, "立地", func(): get_tree().change_scene_to_file("res://scenes/location_study.tscn"))
	View.button(header, "課題", func(): pass).disabled = true
	View.button(header, "実験台", func(): get_tree().change_scene_to_file("res://scenes/lab_bench.tscn"))
	View.button(header, "研究ノート", func(): get_tree().change_scene_to_file("res://scenes/research_notebook.tscn"))
	View.button(header, "施設", func(): get_tree().change_scene_to_file("res://scenes/facility.tscn"))
	View.button(header, "化学式ラボ", func(): get_tree().change_scene_to_file("res://scenes/formula_lab.tscn"))
	View.button(header, "全体を保存", save_game)
	View.button(header, "タイトル", func(): get_tree().change_scene_to_file("res://scenes/title.tscn"))
	status_label = View.label("依頼の条件を確かめ、実験台で調べてください。", "MutedLabel")
	status_label.custom_minimum_size.y = 28
	shell.add_child(status_label)
	var body := View.row(shell)
	body.add_theme_constant_override("separation", 16)
	body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_request = View.column(View.scrollbox(View.panel(body, "依頼と条件", 320)))
	_submission = View.column(View.scrollbox(View.panel(body, "提出する", 280)))
	var results := View.panel(body, "依頼主の品質検査")
	results.get_parent().size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_history = View.column(View.scrollbox(results))
	refresh()


func refresh() -> void:
	var previous_vessel := str(View.value(_vessel)) if is_instance_valid(_vessel) else ""
	var previous_claim: int = int(View.value(_claim)) if is_instance_valid(_claim) else 0
	for rows in [_request, _submission, _history]:
		for child in rows.get_children():
			rows.remove_child(child)
			child.queue_free()
	if NotebookWorkspace.challenge == null:
		_request.add_child(View.label("現在、研究課題はありません。タイトルの「はじめから」で依頼を受け取れます。", "MutedLabel", true))
		View.button(_request, "タイトルへ", func(): get_tree().change_scene_to_file("res://scenes/title.tscn"))
		return
	state = NotebookWorkspace.challenge.get_player_state()
	if not state.get("ok", false):
		_result(state)
		return
	state = state.get("state", state)
	_request.add_child(View.label(str(state.title), "PanelTitle"))
	_request.add_child(View.label("依頼主  /  " + str(state.client), "MutedLabel", true))
	_request.add_child(View.label(str(state.request), "", true))
	_request.add_child(HSeparator.new())
	_request.add_child(View.label("合格条件  /  乾燥物基準", "SectionTitle"))
	_request.add_child(View.label("NaCl 純度  ≥ %.1f 質量%%\n提出量  ≥ %.2f g" % [float(state.conditions.minimum_nacl_mass_fraction) * 100, float(state.conditions.minimum_mass_kg) * 1000], "MonoLabel", true))
	_request.add_child(View.label("検査は依頼主の方法で行います。測定中心値で合否を判定し、誤差と不確かさを併記します。製法は指定しません。", "MutedLabel", true))
	_request.add_child(View.label("△ 暫定のゲーム設定\n" + str(state.provisional_note), "WarningLabel", true))
	_vessel = View.option(_submission, "提出する固体の容器")
	_vessel.name = "SubmissionVessel"
	var lab_state: Dictionary = NotebookWorkspace.lab.get_player_state()
	for vessel: Dictionary in lab_state.get("state", lab_state).get("vessels", []):
		if str(vessel.role) != "reagent" or str(vessel.id) == "unknown-a":
			View.add_option(_vessel, str(vessel.label), str(vessel.id))
	View.choose(_vessel, previous_vessel)
	_claim = View.option(_submission, "評価に添える主張（任意）")
	View.add_option(_claim, "主張を添えずに提出", 0)
	for claim: Dictionary in NotebookWorkspace.notebook.get_state().get("claims", []):
		View.add_option(_claim, str(claim.statement), int(claim.id))
	View.choose(_claim, previous_claim)
	var submit := View.button(_submission, "依頼主へ提出・検査", submit_selected)
	submit.name = "SubmitChallenge"
	submit.theme_type_variation = "AccentButton"
	_submission.add_child(View.label("乾燥した固体・残渣を選んでください。検査は非消費で、容器の中身は保持されます。", "NoteLabel", true))
	_submission.add_child(View.label("検査結果は研究ノートにも残ります。不合格なら、測定と工程を比べて次の実験へ。", "MutedLabel", true))
	_submission.add_child(HSeparator.new())
	_submission.add_child(View.label("✓ 合格済み" if state.completed else "· 研究中 / 未合格", "SuccessLabel" if state.completed else "MutedLabel"))
	_submission.add_child(View.label("累計受給  %d 資金" % int(state.total_funds), "MonoLabel"))
	_submission.add_child(View.label("同じ評価の再提出では報酬は重複しません。主張の評価は記録された証拠に基づきます。", "NoteLabel", true))
	if state.inspections.is_empty():
		_history.add_child(View.label("まだ提出されていません", "SectionTitle"))
		_history.add_child(View.label("ここに依頼主が測った純度・提出量と、不合格の理由が届きます。", "MutedLabel", true))
	var reports: Array = state.inspections.duplicate()
	reports.reverse()
	for report: Dictionary in reports:
		_render_report(report)
	if not NotebookWorkspace.hints_closed:
		_hint = View.panel(_request, "操作のヒント")
		_hint.add_child(View.label("少量を別容器へ → 必要なら水で薄める → 試薬を加えて観察。条件を変えるときは、比較用の分取を残しましょう。", "MutedLabel", true))
		View.button(_hint, "ヒントを閉じる", func():
			NotebookWorkspace.hints_closed = true
			_hint.get_parent().hide())


func _render_report(report: Dictionary) -> void:
	var box := View.panel(_history, "#%03d  %s" % [int(report.attempt), "✓ 合格" if report.passed else "× 不合格"])
	box.name = "InspectionReport%d" % int(report.attempt)
	box.get_child(0).theme_type_variation = "SuccessLabel" if report.passed else "DangerLabel"
	var purity := View.label("依頼主の推定 NaCl 純度（乾燥物基準）\n" + _reading(report.nacl_mass_fraction, 100, "質量%", 2), "MonoLabel", true)
	purity.tooltip_text = _reading_details(report.nacl_mass_fraction, 100, "質量%")
	box.add_child(purity)
	var mass := View.label("提出量  " + _reading(report.mass_kg, 1000, "g", 3), "MonoLabel", true)
	mass.tooltip_text = _reading_details(report.mass_kg, 1000, "g")
	box.add_child(mass)
	box.add_child(View.label("商人の所見", "SectionTitle"))
	var findings: Array = report.get("quality_findings", [])
	if findings.is_empty():
		box.add_child(View.label("特に気になる点はありません。", "MutedLabel", true))
	for finding: String in findings:
		box.add_child(View.label("・" + str(QUALITY_FINDINGS.get(finding, "品質について追加の所見があります。")), "MutedLabel", true))
	if not report.passed:
		for reason: String in report.reasons:
			var text := "提出量不足：%.3f g（必要 %.2f g 以上）。" % [float(report.mass_kg.value) * 1000, float(state.conditions.minimum_mass_kg) * 1000] if reason == "MeasuredMassBelowMinimum" else "NaCl純度不足：%.2f 質量%%（必要 %.1f 質量%% 以上）。" % [float(report.nacl_mass_fraction.value) * 100, float(state.conditions.minimum_nacl_mass_fraction) * 100]
			box.add_child(View.label("× " + text, "DangerLabel", true))
	else:
		box.add_child(View.label("製法記録を研究ノートに保存しました。次は別分取で再現性の検証へ。", "MutedLabel", true))
	box.add_child(View.label("± は標準不確かさ u。最大誤差・分解能は値をホバー。", "NoteLabel", true))


func _reading(value: Dictionary, factor: float, unit: String, decimals: int) -> String:
	var pattern := "%." + str(decimals) + "f ± %." + str(decimals) + "f %s"
	return pattern % [float(value.value) * factor, float(value.standard_uncertainty) * factor, unit]


func _reading_details(value: Dictionary, factor: float, unit: String) -> String:
	return "分解能 %.5f %s / 標準不確かさ u %.5f %s / 最大誤差 ±%.5f %s" % [float(value.resolution) * factor, unit, float(value.standard_uncertainty) * factor, unit, float(value.maximum_error) * factor, unit]


func submit_selected() -> Dictionary:
	if NotebookWorkspace.challenge == null or _vessel.item_count == 0:
		return NotebookWorkspace.failure("提出する容器がありません。")
	return submit_vessel(str(View.value(_vessel)), int(View.value(_claim)))


func submit_vessel(vessel: String, claim_id: int = 0) -> Dictionary:
	var workspace := NotebookWorkspace
	var response: Dictionary
	if claim_id > 0:
		response = workspace.challenge.submit_with_notebook(workspace.lab, vessel, workspace.notebook, {"claim_id": claim_id})
	else:
		response = workspace.challenge.submit(workspace.lab, vessel)
	if not response.get("ok", false):
		_result(response)
		return response
	var report: Dictionary = response.report
	var id: int = workspace.next_id(workspace.notebook.get_state().records)
	var metadata := {"id": id, "date": {"day": workspace.day, "second_of_day": 0}, "purpose": "依頼主の品質検査 #%d" % int(report.attempt), "method": "塩商組合の品質検査", "aliquot": vessel, "conditions": {}, "notes": "依頼主から受け取った測定値と品質所見。", "sample_id": null, "template_id": null}
	var recorded: Dictionary = workspace.notebook.insert_challenge_record(workspace.challenge, int(report.attempt), metadata)
	if not recorded.get("ok", false):
		_result(recorded)
		return recorded
	workspace.record_links[str(id)] = {"sample_id": 0, "template_id": 0}
	if report.passed:
		var next: int = workspace.next_id(workspace.notebook.get_state().records)
		metadata.id = next
		metadata.purpose = "塩の精製 / 提出工程 #%d" % int(report.attempt)
		metadata.method = "提出工程の再現記録"
		metadata.notes = "依頼主の検査に合格した工程。任意の方法の正解を保証するものではありません。"
		var saved: Dictionary = workspace.record_current(metadata)
		if saved.get("ok", false):
			var template: int = workspace.next_id(workspace.notebook.get_state().templates)
			saved = workspace.notebook.save_template(template, next, "塩の精製 / 工程 v%d" % int(report.attempt))
		if not saved.get("ok", false):
			_result(saved)
			return saved
	refresh()
	View.choose(_vessel, vessel)
	View.choose(_claim, claim_id)
	status_label.text = "✓ 検査結果をノートに記録しました。" + ("合格です。" if report.passed else "測定値を手がかりに再検討できます。")
	status_label.theme_type_variation = "SuccessLabel" if report.passed else "WarningLabel"
	return response


func save_game() -> void:
	_result(NotebookWorkspace.save_workspace(), "✓ 課題・実験台・研究ノートを保存しました")


func _result(response: Dictionary, success: String = "") -> void:
	status_label.text = success if response.get("ok", false) else str(response.get("error", {}).get("message", "操作できませんでした。"))
	status_label.theme_type_variation = "MutedLabel" if response.get("ok", false) else "DangerLabel"
