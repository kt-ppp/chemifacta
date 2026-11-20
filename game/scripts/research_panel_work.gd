extends RefCounted
## RT1b-2 (docs/design/rt1c-screens.md 「アンモニアの回収・予熱部・石灰比・硫酸の
## 画面」): in the sandbox a tool panel's experiment is requested as research
## work. The panel computes the action now (its apparatus is built fresh from
## the player's conditions, so nothing later changes the result), is put back
## to its state before, and the native queue hands the result back when the
## work has physically finished. Until then the panel is unchanged and locked.
## Titration doses and calculations from recorded readings stay immediate:
## they are the analysis of a delivered experiment (RT1a D2: no day per drop).

const ResearchJobs = preload("res://scripts/research_jobs.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")


static func active() -> bool:
	return SandboxWorkspace.active and SandboxWorkspace.research_time and SandboxWorkspace.session != null and SandboxWorkspace.session.has_method("research_request_panel")


## Carry out `run` (`days` times for a pilot), keep the panel's exports after
## each run, put the panel back and request (or, `estimate_only`, estimate)
## the work.
static func request(target: RefCounted, key: String, run: Callable, method: String, days: int = 1, estimate_only: bool = false) -> Dictionary:
	var before := str(target.export_json())
	var stages: Array = []
	var failed: Dictionary = {}
	for index in range(maxi(1, days)):
		var response: Variant = run.call()
		if not response is Dictionary or not response.get("ok", false):
			failed = response if response is Dictionary else {"ok": false}
			break
		stages.append(str(target.export_json()))
	var restored: Dictionary = target.restore_json(before, NotebookWorkspace.notebook)
	if not failed.is_empty():
		return failed
	if not restored.get("ok", false):
		return restored
	if estimate_only:
		return SandboxWorkspace.research_estimate_panel(key, before, stages)
	var requested := SandboxWorkspace.research_request_panel(key, before, stages, method)
	if not requested.get("ok", false):
		requested["error"] = requested.get("error", {})
		requested.error["message"] = ResearchJobs.refusal_text(requested)
	return requested


## UI3: `request` with the experiment carried out off the main thread on a
## copy of the panel (`target.start_work(action, args, days)`, the same
## experiment as `target.callv(action, args)`); the panel itself is not
## changed, so nothing is put back. `done` receives exactly what `request`
## returns. The caller keeps the panel locked until then.
static func start_request(target: RefCounted, key: String, action: String, args: Array, method: String, days: int, done: Callable) -> Dictionary:
	var refused: Dictionary = SandboxWorkspace.refuse_while_advancing()
	if not refused.is_empty(): return refused
	var begun: Dictionary = target.start_work(action, args, maxi(1, days))
	if not begun.get("ok", false): return begun
	SandboxWorkspace.watch_panel_work(target, func(worked: Dictionary) -> void:
		if not worked.get("ok", false):
			done.call(worked)
			return
		var requested := SandboxWorkspace.research_request_panel(key, str(worked.before), worked.stages, method)
		if not requested.get("ok", false):
			requested["error"] = requested.get("error", {})
			requested.error["message"] = ResearchJobs.refusal_text(requested)
		done.call(requested))
	return {"ok": true, "pending": true}


## The panel's unfinished work (job view), or {}.
static func pending(key: String) -> Dictionary:
	if not active():
		return {}
	var state := SandboxWorkspace.research_panel_state(key)
	var job: Variant = state.get("job")
	return job if job is Dictionary else {}


## 「結果は第 %d 日に届きます」 (or why the work waits).
static func pending_text(job: Dictionary) -> String:
	if job.get("expected_day") != null:
		return str(TranslationServer.translate("research_work.panel.arrives")) % int(job.expected_day)
	return ResearchJobs.wait_text(job.get("waiting"))


## 「見込み：%s（第 %d 日に結果）　材料 約 %s 銀」, or for a pilot of `days`
## run days 「見込み：始動 %s ＋ 運転 %d 日 ＋ 分析 %s（第 %d 日に結果）」.
static func estimate_text(estimate: Dictionary, pilot_days: int = 0) -> String:
	if not estimate.get("ok", false):
		return ""
	var t: Dictionary = estimate.timing
	# RT1b-3.1: the time on one line, the materials on the next.
	var materials := str(TranslationServer.translate("research_work.panel.materials")) % Bar.grouped(str(int(estimate.cost)))
	if pilot_days > 0:
		return str(TranslationServer.translate("research_work.panel.pilot_estimate")) % [ResearchJobs.time_text(float(t.startup_seconds)), pilot_days, ResearchJobs.time_text(float(t.analysis_seconds)), int(estimate.result_day)] + "\n" + materials
	var total := float(t.prepare_seconds) + float(t.startup_seconds) + float(t.physical_seconds) + float(t.handling_seconds) + float(t.analysis_seconds) + float(t.cleanup_seconds)
	if bool(estimate.get("minimum", false)):
		return str(TranslationServer.translate("research_work.panel.estimate_time_minimum")) % [ResearchJobs.time_text(total), int(estimate.result_day)] + "\n" + materials + "\n" + str(TranslationServer.translate("research_work.estimate.hidden_note"))
	return str(TranslationServer.translate("research_work.panel.estimate_time")) % [ResearchJobs.time_text(total), int(estimate.result_day)] + "\n" + materials


## Lock (or unlock) every control of the panel but `keep` (by node name).
## Unlocking gives each control back the state it had when it was locked.
static func lock(root: Node, locked: bool, keep: Array) -> void:
	for child in root.get_children():
		var control := child is BaseButton or child is Range or child is LineEdit or child is TextEdit
		if control and not str(child.name) in keep:
			if locked and not child.has_meta("work_unlocked"):
				child.set_meta("work_unlocked", child.disabled if child is BaseButton else child.editable)
				if child is BaseButton:
					child.disabled = true
				else:
					child.editable = false
			elif not locked and child.has_meta("work_unlocked"):
				var previous: bool = child.get_meta("work_unlocked")
				child.remove_meta("work_unlocked")
				if child is BaseButton:
					child.disabled = previous
				else:
					child.editable = previous
		lock(child, locked, keep)


## A 「運転の日数」 input (1-30 days, 1 by default).
static func run_days(parent: Control) -> SpinBox:
	var line := HBoxContainer.new()
	parent.add_child(line)
	var label := Label.new()
	label.text = str(TranslationServer.translate("research_work.panel.run_days"))
	line.add_child(label)
	var days := SpinBox.new()
	days.name = "RunDays"
	days.min_value = 1
	days.max_value = 30
	days.value = 1
	days.suffix = str(TranslationServer.translate("research_work.panel.run_days_suffix"))
	line.add_child(days)
	line.visible = active()
	return days
