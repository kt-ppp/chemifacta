extends CanvasLayer
## RT1b-2 (docs/design/rt1c-screens.md 「研究所の作業」): laboratories, their
## benches and researchers, and the research work queue. Opened from the top
## bar's research status; every command goes through SandboxWorkspace and the
## native research queue (no simulation here). Also the shared wording of
## research work for the bench, the tool panels and the notebook.

signal closed(still_open: bool)

const View = preload("res://scripts/research_notebook.gd")
const SavedText = preload("res://scripts/saved_text.gd")
const InstrumentTheme = preload("res://themes/instrument.tres")
const Bar = preload("res://scripts/sandbox_bar.gd")
const DIM_COLOR := Color(0.0667, 0.0824, 0.1059, 0.6)
const PANEL_WIDTH := 720.0
const MARGIN := 12.0
## Finished work kept on screen (rt1c-screens.md).
const FINISHED_ROWS := 10
## Refusal codes with a sentence in the design (others show the native message).
const REFUSALS := {
	"researcher_working": "research_work.refusal.researcher_working",
	"researcher_limit": "research_work.refusal.researcher_limit",
	"bench_limit": "research_work.refusal.bench_limit",
	"bench_running": "research_work.refusal.bench_running",
	"queue_limit": "research_work.refusal.queue_limit",
	"queue_order": "research_work.refusal.queue_order",
	"already_stopping": "research_work.refusal.already_stopping",
	"job_settled": "research_work.refusal.job_settled",
	"specimen_limit": "research_work.refusal.specimen_limit",
	"transport": "research_work.refusal.transport",
	"batch": "research_work.refusal.batch",
	"procedure": "research_work.refusal.procedure",
	"description": "research_work.refusal.description",
	"funds": "research_work.refusal.funds",
	"panel_busy": "research_work.refusal.panel_busy",
	"specimen_busy": "research_work.refusal.specimen_busy",
	# RT2: work done on the spot that is refused instead of waiting.
	"material_funds": "research_work.notice.no_funds",
	"conditions": "research_work.wait.conditions",
}
const STATUSES := {
	"queued": "research_work.status.queued",
	"running": "research_work.status.running",
	"completed": "research_work.status.completed",
	"cancelled": "research_work.status.cancelled",
}
const WAITS := {
	"bench": "research_work.wait.bench",
	"sample_in_transit": "research_work.wait.sample_in_transit",
	"funds": "research_work.wait.funds",
	"researchers": "research_work.wait.researchers",
	"sample_elsewhere": "research_work.wait.sample_elsewhere",
	"conditions": "research_work.wait.conditions",
}

var dim: ColorRect
var panel: PanelContainer
var rows: VBoxContainer
var status: Label


static func open(parent: Node) -> CanvasLayer:
	if parent == null:
		return null
	var existing := parent.get_node_or_null("ResearchJobsLayer")
	if existing != null:
		existing.refresh()
		return existing
	var layer: CanvasLayer = load("res://scripts/research_jobs.gd").new()
	parent.add_child(layer)
	return layer


## 「%d 分」「%.1f 時間」「%d 日 %d 時間」.
static func time_text(seconds: float) -> String:
	if seconds < 3600.0:
		return str(TranslationServer.translate("research_work.time.minutes")) % int(ceil(seconds / 60.0))
	if seconds < 86400.0:
		return str(TranslationServer.translate("research_work.time.hours")) % (seconds / 3600.0)
	var hours := int(ceil(seconds / 3600.0))
	return str(TranslationServer.translate("research_work.time.days")) % [hours / 24, hours % 24]


static func institution_name() -> String:
	var state: Dictionary = SandboxWorkspace.state() if SandboxWorkspace.active else {}
	var name := str(state.get("institution_name", ""))
	return name if not name.is_empty() else str(TranslationServer.translate("institution.name.default"))


static func lab_name(laboratory: Dictionary) -> String:
	if str(laboratory.get("kind", "")) == "central":
		return institution_name()
	return str(TranslationServer.translate("research_work.lab.station")) % RegionWorkspace.region_name(int(laboratory.get("region", 1)))


static func laboratory(research: Dictionary, id: int) -> Dictionary:
	for item: Dictionary in research.get("laboratories", []):
		if int(item.id) == id:
			return item
	return {}


static func bench_name(research: Dictionary, lab_id: int, bench: int) -> String:
	return str(TranslationServer.translate("research_work.bench_name")) % [lab_name(laboratory(research, lab_id)), bench]


static func status_text(status_code: String) -> String:
	return str(TranslationServer.translate(STATUSES.get(status_code, "")))


static func wait_text(reason: Variant) -> String:
	if reason == null:
		return ""
	return str(TranslationServer.translate(WAITS.get(str(reason), "")))


## The sentence of a refused research command.
## UI3 (design, 追加): 「依頼の準備をしています…」 (MutedLabel) just below
## `anchor` (the button, or the row of buttons) while a request's start is
## prepared off the main thread. Free the label when it is done.
static func preparing_label(anchor: Control) -> Label:
	var label := Label.new()
	label.name = "ResearchPreparing"
	label.text = str(TranslationServer.translate("research_work.request.preparing"))
	label.theme_type_variation = "MutedLabel"
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var parent := anchor.get_parent()
	parent.add_child(label)
	parent.move_child(label, anchor.get_index() + 1)
	return label


static func refusal_text(response: Dictionary) -> String:
	var error: Dictionary = response.get("error", {})
	var code := str(error.get("code", ""))
	# PH1c: the phase's limit on the whole institute, with its number.
	if code == "great_work.refusal.researcher_limit":
		return str(TranslationServer.translate("great_work.refusal.researcher_limit")) % int(error.get("limit", 0))
	if REFUSALS.has(code):
		return str(TranslationServer.translate(REFUSALS[code]))
	return str(error.get("message", ""))


## A job's name from its keys and numbers (rt1c-screens.md 追加 2):
## 「%s の実験（%d 操作）」「%s ほか %d 試料の実験（%d 操作）」「%s：%s」.
static func job_name(job: Dictionary) -> String:
	var name: Dictionary = job.get("name", {})
	if str(name.get("kind", "")) == "panel":
		return str(TranslationServer.translate("research_work.job.panel_name")) % [SavedText.panel_name(str(name.panel)), SavedText.action_name(str(name.action))]
	var sample := sample_name(name)
	if int(name.get("samples", 1)) > 1:
		return str(TranslationServer.translate("research_work.job.bench_name_many")) % [sample, int(name.samples) - 1, int(name.get("operations", 0))]
	return str(TranslationServer.translate("research_work.job.bench_name")) % [sample, int(name.get("operations", 0))]


## The sample a bench job names: its vessel as the bench shows it, else the
## specimen (「試料 %d」).
static func sample_name(name: Dictionary) -> String:
	var vessel := str(name.get("sample", "")) if name.get("sample") != null else ""
	if not vessel.is_empty():
		# RT1b-3.1: the name the bench showing that specimen gives the vessel.
		var shown: RefCounted = NotebookWorkspace.lab
		for view: RefCounted in NotebookWorkspace.bench_views.values():
			if int(view.research_specimen()) == int(name.get("specimen", 0)):
				shown = view
		if shown != null:
			var state: Dictionary = shown.get_player_state()
			for item: Dictionary in state.get("vessels", []):
				if str(item.id) == vessel:
					return str(item.label)
	return str(TranslationServer.translate("saved_text.research.specimen")) % int(name.get("specimen", 0))


static func job_detail(job: Dictionary) -> String:
	var bench := int(job.get("bench", 0))
	match str(job.status):
		"queued":
			var reason := wait_text(job.get("waiting"))
			if bench > 0:
				return str(TranslationServer.translate("research_work.job.detail_waiting")) % [bench, reason]
			return reason
		"running":
			return str(TranslationServer.translate("research_work.job.detail")) % [bench, int(job.started_day), int(job.expected_day)]
	if job.get("started_day") == null:
		return ""
	return str(TranslationServer.translate("research_work.notebook.dates")) % [int(job.started_day), int(job.completed_day)]


## The sentences of the native notices (finished work, no funds).
static func notice_lines(notices: Array, research: Dictionary) -> Array[String]:
	var lines: Array[String] = []
	for notice: Dictionary in notices:
		match str(notice.get("kind", "")):
			"finished":
				lines.append(str(TranslationServer.translate("research_work.notice.finished")) % bench_name(research, int(notice.laboratory), int(notice.bench)))
			"no_funds":
				lines.append(str(TranslationServer.translate("research_work.notice.no_funds")))
	return lines


func _ready() -> void:
	name = "ResearchJobsLayer"
	layer = 30
	dim = ColorRect.new()
	dim.name = "ResearchJobsDim"
	dim.color = DIM_COLOR
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(dim)
	panel = PanelContainer.new()
	panel.name = "ResearchJobsPanel"
	panel.theme = InstrumentTheme
	add_child(panel)
	var outer := View.column(panel)
	outer.add_theme_constant_override("separation", 8)
	var header := View.row(outer)
	var title := View.label(tr("research_work.window.title"), "PanelTitle")
	title.name = "ResearchJobsTitle"
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	View.button(header, tr("research_work.window.close"), close).name = "CloseResearchJobs"
	outer.add_child(HSeparator.new())
	status = View.label("", "NoteLabel", true)
	status.name = "ResearchJobsStatus"
	status.visible = false
	outer.add_child(status)
	var scroll := View.scrollbox(outer)
	scroll.name = "ResearchJobsScroll"
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows = View.column(scroll)
	rows.name = "ResearchJobsRows"
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 6)
	get_viewport().size_changed.connect(place)
	if SandboxWorkspace.has_signal("changed"):
		SandboxWorkspace.changed.connect(refresh)
	place()
	refresh()


func place() -> void:
	var size := get_viewport().get_visible_rect().size
	dim.position = Vector2.ZERO
	dim.size = size
	var width := minf(PANEL_WIDTH, size.x - 2.0 * MARGIN)
	panel.position = Vector2((size.x - width) / 2.0, 48.0)
	panel.size = Vector2(width, size.y - 48.0 - MARGIN)


func close() -> void:
	closed.emit(false)
	queue_free()


func show_status(text: String) -> void:
	status.text = text
	status.visible = not text.is_empty()


func refresh() -> void:
	if rows == null:
		return
	View.clear(rows)
	var research := SandboxWorkspace.research_state()
	if not research.get("ok", false):
		return
	var jobs: Array = research.get("jobs", [])
	_render_institute(research)
	for lab: Dictionary in research.get("laboratories", []):
		_render_laboratory(research, lab, jobs)
	var finished: Array = []
	for job: Dictionary in jobs:
		if str(job.status) in ["completed", "cancelled"]:
			finished.append(job)
	finished.sort_custom(func(a, b): return int(a.id) > int(b.id))
	if not finished.is_empty():
		rows.add_child(HSeparator.new())
	for job: Dictionary in finished.slice(0, FINISHED_ROWS):
		_render_finished(job)


## The researchers of every laboratory together, with the phase's limit in a
## game that has one.
func _render_institute(research: Dictionary) -> void:
	var people := 0
	for lab: Dictionary in research.get("laboratories", []):
		people += int(lab.researchers)
	var text := tr("research_work.window.institute") % people
	if research.has("institute_researcher_limit"):
		text = tr("research_work.window.institute_limited") % [people, int(research.institute_researcher_limit)]
	var line := View.label(text, "MutedLabel", true)
	line.name = "ResearchInstitute"
	rows.add_child(line)


func _render_laboratory(research: Dictionary, lab: Dictionary, jobs: Array) -> void:
	var id := int(lab.id)
	var line := View.label(tr("research_work.window.lab_line") % [lab_name(lab), lab.benches.size(), int(lab.researchers), Bar.grouped(str(int(research.daily_wage)))], "SectionTitle", true)
	line.name = "ResearchLab_%d" % id
	rows.add_child(line)
	var actions := View.row(rows)
	var cost := Bar.grouped(str(int(research.bench_cost)))
	View.button(actions, tr("research_work.window.expand") % cost, _confirm.bind(tr("research_work.confirm.expand") % cost, "expand", id, 0)).name = "ResearchExpand_%d" % id
	View.button(actions, tr("research_work.window.hire"), _confirm.bind(tr("research_work.confirm.hire") % Bar.grouped(str(int(research.daily_wage))), "hire", id, 0)).name = "ResearchHire_%d" % id
	View.button(actions, tr("research_work.window.dismiss"), _confirm.bind(tr("research_work.confirm.dismiss"), "dismiss", id, 0)).name = "ResearchDismiss_%d" % id
	for job: Dictionary in jobs:
		if int(job.laboratory) != id or str(job.status) not in ["queued", "running"]:
			continue
		_render_job(job)


func _render_job(job: Dictionary) -> void:
	var id := int(job.id)
	var box := View.column(rows)
	box.name = "ResearchJob_%d" % id
	var top := View.row(box)
	var title := View.label(tr("research_work.job.line") % [job_name(job), status_text(str(job.status))], "", true)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(title)
	if str(job.status) == "queued":
		View.button(top, tr("research_work.job.earlier"), _command.bind("earlier", 0, id)).name = "ResearchEarlier_%d" % id
		View.button(top, tr("research_work.job.later"), _command.bind("later", 0, id)).name = "ResearchLater_%d" % id
		View.button(top, tr("research_work.job.cancel"), _confirm.bind(tr("research_work.confirm.cancel_waiting"), "cancel", 0, id)).name = "ResearchCancel_%d" % id
	else:
		View.button(top, tr("research_work.job.cancel"), _confirm.bind(tr("research_work.confirm.cancel_running"), "cancel", 0, id)).name = "ResearchCancel_%d" % id
	var detail := View.label(job_detail(job), "MutedLabel", true)
	detail.name = "ResearchJobDetail_%d" % id
	box.add_child(detail)


func _render_finished(job: Dictionary) -> void:
	var id := int(job.id)
	var text := tr("research_work.job.line") % [job_name(job), status_text(str(job.status))]
	var detail := job_detail(job)
	if not detail.is_empty():
		text += "\n" + detail
	var entry := View.button(rows, text, _open_record.bind(job))
	entry.name = "ResearchFinished_%d" % id
	entry.alignment = HORIZONTAL_ALIGNMENT_LEFT
	entry.disabled = job.get("records", []).is_empty()


func _open_record(job: Dictionary) -> void:
	var records: Array = job.get("records", [])
	if records.is_empty():
		return
	NotebookWorkspace.focus_record = int(records[0])
	get_tree().change_scene_to_file("res://scenes/research_notebook.tscn")


func _confirm(text: String, command: String, lab: int, target: int) -> void:
	var dialog := ConfirmationDialog.new()
	dialog.name = "ResearchConfirmation"
	dialog.title = tr("research_work.window.title")
	dialog.dialog_text = text
	dialog.dialog_autowrap = true
	dialog.confirmed.connect(_command.bind(command, lab, target))
	dialog.confirmed.connect(dialog.queue_free)
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(420, 0))


func _command(command: String, lab: int, target: int) -> void:
	var response := SandboxWorkspace.research_command(command, lab, target)
	if not response.get("ok", false):
		response.get("error", {})["limit"] = int(SandboxWorkspace.research_state().get("institute_researcher_limit", 0))
	show_status("" if response.get("ok", false) else refusal_text(response))
	refresh()
