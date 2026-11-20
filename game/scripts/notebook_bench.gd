extends Node
## Bench forms connecting the current live experiment to the research notebook.
const View = preload("res://scripts/research_notebook.gd")
const SavedText = preload("res://scripts/saved_text.gd")
var bench: Control


func record_dialog(as_template: bool = false) -> void:
	NotebookWorkspace.ensure_sessions()
	var notebook: RefCounted = NotebookWorkspace.notebook
	if notebook == null:
		bench._show_error(tr("notebook_bench.record_dialog.error"))
		return
	var state: Dictionary = notebook.get_state()
	var next := NotebookWorkspace.next_id(state.records)
	var dialog := _dialog(tr("notebook_bench.record_dialog.dialog") if as_template else tr("notebook_bench.record_dialog.dialog_2"))
	var content: VBoxContainer = dialog.get_meta("content")
	var purpose := View.edit(content, tr("notebook_bench.record_dialog.purpose"))
	var samples := View.option(content, tr("notebook_bench.record_dialog.option"))
	View.add_option(samples, tr("notebook_bench.record_dialog.option_2"), 0)
	for sample: Dictionary in state.samples:
		View.add_option(samples, str(sample.label), sample.id)
	View.choose(samples, NotebookWorkspace.active_sample)
	var sample_name := View.edit(content, tr("notebook_bench.record_dialog.sample_name"))
	sample_name.text = tr("notebook_bench.record_dialog.sample_name_text") if state.samples.is_empty() else ""
	var method := View.edit(content, tr("notebook_bench.record_dialog.method"))
	method.text = tr("notebook_bench.record_dialog.method_text")
	var aliquot := View.edit(content, tr("notebook_bench.record_dialog.aliquot"))
	aliquot.text = tr("notebook_bench.record_dialog.aliquot_text") % next
	var game_day := View.number(content, tr("notebook_bench.record_dialog.game_day"), 1, 1000000, 1, NotebookWorkspace.day)
	var volume_enabled := CheckBox.new()
	volume_enabled.text = tr("notebook_bench.record_dialog.volume_enabled_text")
	content.add_child(volume_enabled)
	var volume := View.number(content, tr("notebook_bench.record_dialog.volume"), 0, 1000000, 0.01, 10)
	content.add_child(View.label(tr("notebook_bench.record_dialog.label"), "WarningLabel", true))
	var title: LineEdit
	if as_template:
		title = View.edit(content, tr("notebook_bench.record_dialog.title"))
	var notes := View.edit(content, tr("notebook_bench.record_dialog.notes"))
	dialog.confirmed.connect(func():
		if purpose.text.strip_edges().is_empty() or method.text.strip_edges().is_empty() or aliquot.text.strip_edges().is_empty() or (int(View.value(samples)) == 0 and sample_name.text.strip_edges().is_empty()) or (as_template and title.text.strip_edges().is_empty()):
			_dialog_error(dialog, tr("notebook_bench.record_dialog.error_2"))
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
		bench._set_status(tr("notebook_bench.record_dialog.text") % [next, tr("notebook_bench.record_dialog.text_2") if as_template else tr("notebook_bench.record_dialog.text_3")])
		dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 580 if as_template else 540))


func derive_dialog() -> void:
	NotebookWorkspace.ensure_sessions()
	var notebook: RefCounted = NotebookWorkspace.notebook
	var state: Dictionary = notebook.get_state()
	if state.templates.is_empty():
		bench._show_error(tr("notebook_bench.derive_dialog.error"))
		return
	var dialog := _dialog(tr("notebook_bench.derive_dialog.dialog"))
	var content: VBoxContainer = dialog.get_meta("content")
	var template_choice := View.option(content, tr("notebook_bench.derive_dialog.option"))
	for template: Dictionary in state.templates:
		View.add_option(template_choice, "#%d %s" % [int(template.id), SavedText.display(template.title)], template)
	var condition_choice := View.option(content, tr("notebook_bench.derive_dialog.option_2"))
	var condition_note := View.label("", "WarningLabel", true)
	content.add_child(condition_note)
	var new_value := View.number(content, tr("notebook_bench.derive_dialog.new_value"), 0, 1000000000, 0.0001, 0)
	var title := View.edit(content, tr("notebook_bench.derive_dialog.title"))
	content.add_child(View.label(tr("notebook_bench.derive_dialog.label"), "NoteLabel", true))
	var sync_value := func():
		var condition: Dictionary = View.value(condition_choice) if View.value(condition_choice) is Dictionary else {}
		if condition.is_empty():
			return
		new_value.max_value = 1.0 if condition.quantity.unit == "Fraction" else 1000000000.0
		new_value.value = float(condition.quantity.value)
		condition_note.text = (tr("notebook_bench.derive_dialog.text") if condition.operation_parameter != null else tr("notebook_bench.derive_dialog.text_2")) + str(View.UNITS.get(condition.quantity.unit, condition.quantity.unit))
	var sync_template := func():
		condition_choice.clear()
		var template: Dictionary = View.value(template_choice)
		for key: String in template.procedure.conditions:
			var data: Dictionary = template.procedure.conditions[key].duplicate(true)
			data["name"] = key
			View.add_option(condition_choice, View.condition_label(key), data)
		title.text = SavedText.display(template.title) + tr("notebook_bench.derive_dialog.text_3")
		sync_value.call()
	template_choice.item_selected.connect(func(_i: int): sync_template.call())
	condition_choice.item_selected.connect(func(_i: int): sync_value.call())
	sync_template.call()
	dialog.ok_button_text = tr("notebook_bench.derive_dialog.ok_button_text")
	dialog.confirmed.connect(func():
		var condition: Variant = View.value(condition_choice)
		if not condition is Dictionary:
			_dialog_error(dialog, tr("notebook_bench.derive_dialog.error_2"))
			return
		var parent: Dictionary = View.value(template_choice)
		var template_id := NotebookWorkspace.next_id(notebook.get_state().templates)
		var q: Dictionary = condition.quantity.duplicate(true)
		q.value = new_value.value
		var derived: Dictionary = notebook.derive_template(template_id, int(parent.id), title.text, str(condition.name), q)
		if not derived.get("ok", false):
			_dialog_error(dialog, str(derived.error.message))
			return
				# RT1b-2: in the sandbox the procedure becomes the bench's draft
		# (requested as research work), never carried out at once.
		if SandboxWorkspace.active and bench.research_mode():
			var procedure: Dictionary = notebook.template_operations(template_id)
			if not procedure.get("ok", false):
				_dialog_error(dialog, str(procedure.error.message))
				return
			NotebookWorkspace.active_template = template_id
			bench.set_draft(procedure.operations)
			dialog.queue_free()
			return
		var rerun: Dictionary = SandboxWorkspace.session.run_template(notebook, template_id, bench.session) if SandboxWorkspace.active else notebook.run_template(template_id, bench.session)
		if SandboxWorkspace.active: SandboxWorkspace.changed.emit()
		if not rerun.get("ok", false):
			_dialog_error(dialog, str(rerun.error.message))
			return
		NotebookWorkspace.active_template = template_id
		bench._expanded_log.clear()
		bench.refresh_state()
		bench._set_status(tr("notebook_bench.derive_dialog.text_4") % template_id)
		dialog.queue_free())
	dialog.popup_centered(Vector2i(560, 440))


func _dialog(title: String) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.title = title
	dialog.ok_button_text = tr("notebook_bench.dialog.ok_button_text")
	dialog.cancel_button_text = tr("notebook_bench.dialog.cancel_button_text")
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
