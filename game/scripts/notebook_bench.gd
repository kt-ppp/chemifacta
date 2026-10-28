extends Node
## Bench forms connecting the current live experiment to the research notebook.
const View = preload("res://scripts/research_notebook.gd")
var bench: Control


func record_dialog(as_template: bool = false) -> void:
	NotebookWorkspace.ensure_sessions()
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null:
		bench._show_error("研究ノートに接続できません。")
		return
	var state: Dictionary = notebook.get_state()
	var next := NotebookWorkspace.next_id(state.records)
	var dialog := _dialog("手順をテンプレート保存" if as_template else "現在の実験をノートに記録")
	var content: VBoxContainer = dialog.get_meta("content")
	var purpose := View.edit(content, "実験の目的（短い自由記述）")
	var samples := View.option(content, "対象試料")
	View.add_option(samples, "＋ 新しい試料ラベル", 0)
	for sample: Dictionary in state.samples:
		View.add_option(samples, str(sample.label), sample.id)
	View.choose(samples, NotebookWorkspace.active_sample)
	var sample_name := View.edit(content, "新しい試料のラベル（例：試料 A）")
	sample_name.text = "試料 A" if state.samples.is_empty() else ""
	var method := View.edit(content, "手法名（検証・再現の比較に使います）")
	method.text = "pH測定"
	var aliquot := View.edit(content, "独立した分取のID（申告値）")
	aliquot.text = "分取-%03d" % next
	var game_day := View.number(content, "ゲーム暦 / 日", 1, 1000000, 1, NotebookWorkspace.day)
	var volume_enabled := CheckBox.new()
	volume_enabled.text = "添加体積を条件として申告する"
	content.add_child(volume_enabled)
	var volume := View.number(content, "添加体積 / mL", 0, 1000000, 0.01, 10)
	content.add_child(View.label("△ 申告条件は実際の準備と一致させてください。体積は内部組成から逆算しません。", "WarningLabel", true))
	var title: LineEdit
	if as_template:
		title = View.edit(content, "テンプレートの名前（必須）")
	var notes := View.edit(content, "メモ（任意）")
	dialog.confirmed.connect(func():
		if purpose.text.strip_edges().is_empty() or method.text.strip_edges().is_empty() or aliquot.text.strip_edges().is_empty() or (int(View.value(samples)) == 0 and sample_name.text.strip_edges().is_empty()) or (as_template and title.text.strip_edges().is_empty()):
			_dialog_error(dialog, "目的・対象試料・手法・分取ID・テンプレート名を確認してください。")
			return
		var sample_id := int(View.value(samples))
		if sample_id == 0:
			sample_id = NotebookWorkspace.next_id(state.samples)
			var sample_result: Dictionary = notebook.set_sample({"id": sample_id, "label": sample_name.text, "identification_candidates": []})
			if not sample_result.get("ok", false):
				_dialog_error(dialog, str(sample_result.error.message))
				return
		var conditions: Dictionary = {}
		for template: Dictionary in state.templates:
			if int(template.id) == NotebookWorkspace.active_template:
				for key: String in template.procedure.conditions:
					var condition: Dictionary = template.procedure.conditions[key]
					if condition.operation_parameter == null:
						conditions[key] = condition.quantity
		if volume_enabled.button_pressed:
			conditions["added_volume"] = View.quantity(volume.value / 1000000.0, "CubicMetre")
		var elapsed := float(bench.player_state.get("elapsed_s", 0))
		var metadata := {"id": next, "date": {"day": int(game_day.value), "second_of_day": int(elapsed) % 86400},
			"purpose": purpose.text, "method": method.text, "aliquot": aliquot.text,
			"conditions": conditions, "notes": notes.text}
		var result := NotebookWorkspace.record_current(metadata, sample_id)
		if not result.get("ok", false):
			_dialog_error(dialog, str(result.error.message))
			return
		if as_template:
			var template_id := NotebookWorkspace.next_id(state.templates)
			var saved: Dictionary = notebook.save_template(template_id, next, title.text)
			if not saved.get("ok", false):
				_dialog_error(dialog, str(saved.error.message))
				return
			NotebookWorkspace.active_template = template_id
		bench._set_status("✓ 記録 #%03d を%s保存しました" % [next, "テンプレートと共に" if as_template else "ノートに"])
		dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 580 if as_template else 540))


func derive_dialog() -> void:
	NotebookWorkspace.ensure_sessions()
	var notebook: RefCounted = NotebookWorkspace.notebook
	var state: Dictionary = notebook.get_state()
	if state.templates.is_empty():
		bench._show_error("先に手順をテンプレート保存してください。")
		return
	var dialog := _dialog("条件を1つ変えて再実験")
	var content: VBoxContainer = dialog.get_meta("content")
	var template_choice := View.option(content, "元の手順")
	for template: Dictionary in state.templates:
		View.add_option(template_choice, "#%d %s" % [int(template.id), template.title], template)
	var condition_choice := View.option(content, "変更する条件（1つ）")
	var condition_note := View.label("", "WarningLabel", true)
	content.add_child(condition_note)
	var new_value := View.number(content, "変更後の値", 0, 1000000000, 0.0001, 0)
	var title := View.edit(content, "派生テンプレートの名前")
	content.add_child(View.label("新しい実験台に元の操作列を再実行します。現在の実験はノートに記録・保存してから実行してください。", "NoteLabel", true))
	var sync_value := func():
		var condition: Dictionary = View.value(condition_choice) if View.value(condition_choice) is Dictionary else {}
		if condition.is_empty():
			return
		new_value.max_value = 1.0 if condition.quantity.unit == "Fraction" else 1000000000.0
		new_value.value = float(condition.quantity.value)
		condition_note.text = ("操作に結び付く条件 / " if condition.operation_parameter != null else "外部準備の申告値。操作列は変わりません / ") + str(View.UNITS.get(condition.quantity.unit, condition.quantity.unit))
	var sync_template := func():
		condition_choice.clear()
		var template: Dictionary = View.value(template_choice)
		for key: String in template.procedure.conditions:
			var data: Dictionary = template.procedure.conditions[key].duplicate(true)
			data["name"] = key
			View.add_option(condition_choice, View.condition_label(key), data)
		title.text = str(template.title) + " / 派生"
		sync_value.call()
	template_choice.item_selected.connect(func(_i: int): sync_template.call())
	condition_choice.item_selected.connect(func(_i: int): sync_value.call())
	sync_template.call()
	dialog.ok_button_text = "派生して再実験"
	dialog.confirmed.connect(func():
		var condition: Variant = View.value(condition_choice)
		if not condition is Dictionary:
			_dialog_error(dialog, "変更できる数値条件がありません。")
			return
		var parent: Dictionary = View.value(template_choice)
		var template_id := NotebookWorkspace.next_id(notebook.get_state().templates)
		var q: Dictionary = condition.quantity.duplicate(true)
		q.value = new_value.value
		var derived: Dictionary = notebook.derive_template(template_id, int(parent.id), title.text, str(condition.name), q)
		if not derived.get("ok", false):
			_dialog_error(dialog, str(derived.error.message))
			return
		var rerun: Dictionary = SandboxWorkspace.session.run_template(notebook, template_id, bench.session) if SandboxWorkspace.active else notebook.run_template(template_id, bench.session)
		if SandboxWorkspace.active: SandboxWorkspace.changed.emit()
		if not rerun.get("ok", false):
			_dialog_error(dialog, str(rerun.error.message))
			return
		NotebookWorkspace.active_template = template_id
		bench._expanded_log.clear()
		bench.refresh_state()
		bench._set_status("✓ 派生手順 #%d を再実行しました。結果をノートに記録してください。" % template_id)
		dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 440))


func _dialog(title: String) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.title = title
	dialog.ok_button_text = "登録"
	dialog.cancel_button_text = "閉じる"
	dialog.dialog_hide_on_ok = false
	dialog.theme = bench.theme
	View.style_dialog(dialog, bench.theme)
	dialog.max_size = Vector2i(1000, 680)
	bench.add_child(dialog)
	var scroll := View.scrollbox(dialog)
	scroll.custom_minimum_size = Vector2(520, 80)
	var content := View.column(scroll)
	content.custom_minimum_size.x = 520
	dialog.set_meta("content", content)
	dialog.set_meta("scroll", scroll)
	var error := View.label("", "DangerLabel", true)
	error.name = "FormError"
	error.visible = false
	content.add_child(error)
	dialog.set_meta("error", error)
	dialog.canceled.connect(func(): dialog.queue_free())
	return dialog


func _dialog_error(dialog: AcceptDialog, message: String) -> void:
	bench._show_error(message)
	var error: Label = dialog.get_meta("error")
	error.text = message
	error.visible = true
	var scroll: ScrollContainer = dialog.get_meta("scroll")
	scroll.scroll_vertical = 0
