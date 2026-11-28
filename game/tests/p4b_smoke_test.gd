extends SceneTree
## P4b: while a tool panel (「アンモニアの回収」「硫酸の製造」) is open, the
## buttons of the screen's heading row are disabled and come back when it
## closes; the top bar stays usable and changing screens closes the panel.
## The before/after summary of the location study states the recovery of the
## screen's conditions (研究前 = default, 研究後 = selected) only from the
## player's records (R2): without records 「この条件の回収率は、まだ測って
## いません。」 and no number. With a directory argument it also saves the
## p4b-*.png screenshots (1280×720).
## LOC1: the costs of the ammonia process follow the same recorded estimate:
## without a record of the conditions it has no cost (「？」 on the map, the
## breakdown's sentence, no break-even price); the actual screen states the
## same recovery sentence. With a directory it also saves loc1-*.png.
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
const Fixture = preload("res://tests/m14_fixture.gd")
const BenchMenu = preload("res://tests/bench_menu.gd")
var checks := 0
var failures := 0
var output := ""
var shots: Array[String] = []
var loc2_shots: Array[String] = []
var sandbox: Node
var region: Node
var notes: Node


func _initialize() -> void:
	call_deferred("run")


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		printerr("FAIL: P4B " + message)
	return value


func settle(frames: int = 6) -> void:
	for index in range(frames): await process_frame


func screen(scene: String) -> void:
	check(change_scene_to_file("res://scenes/" + scene + ".tscn") == OK, "open " + scene)
	await settle()


func shot(name: String, prefix: String = "p4b") -> void:
	if output.is_empty(): return
	await settle()
	await RenderingServer.frame_post_draw
	var file := "%s-%s.png" % [prefix, name]
	check(root.get_texture().get_image().save_png(output.path_join(file)) == OK, "save " + file)
	if prefix == "loc2":
		loc2_shots.append(file)
	else:
		shots.append(file)
	print("P4B capture: ", file)


func finish() -> void:
	if not output.is_empty():
		check(shots.size() == 7, "three P4b and four LOC1 screenshots (%d)" % shots.size())
		check(loc2_shots.size() == 2, "two LOC2 comparison screenshots (%d)" % loc2_shots.size())
	print("P4B PASS / %d checks" % checks if failures == 0 else "FAIL: P4B %d / %d" % [failures, checks])
	quit(0 if failures == 0 else 1)


func run() -> void:
	var arguments := OS.get_cmdline_user_args()
	output = arguments[0] if not arguments.is_empty() else ""
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	region = root.get_node("RegionWorkspace")
	notes = root.get_node("NotebookWorkspace")
	if not check(sandbox.start_new().get("ok", false), "new sandbox"): finish(); return
	# 1. Heading-row buttons while a panel is open.
	await heading_while_open("lab_bench", "OpenAmmoniaRecovery", "lab-recovery-panel")
	await heading_while_open("lab_bench", "OpenSulfuricAcid", "")
	await heading_while_open("research_notebook", "OpenSulfuricAcid", "")
	await heading_while_open("facility", "OpenAmmoniaRecovery", "")
	await replaced_panel()
	await screen_change()
	# 2. The before/after summary of the location study.
	await location_summary()
	finish()


## The row holding 「CHEMIFACTA／…」 and the buttons on its right.
func heading_row(view: Node) -> Control:
	var heading := view.find_child("ScreenHeading", true, false) as Control
	if heading == null: return null
	return heading.get_parent() if heading.get_parent() is HBoxContainer else heading


func buttons(node: Node) -> Array[BaseButton]:
	var found: Array[BaseButton] = []
	if node == null: return found
	for child in node.find_children("*", "BaseButton", true, false): found.append(child as BaseButton)
	return found


func states(list: Array[BaseButton]) -> Array[bool]:
	var result: Array[bool] = []
	for button in list: result.append(button.disabled)
	return result


func close_button(panel: Node) -> Button:
	for node in panel.find_children("*", "Button", true, false):
		if (node as Button).text == tr("recovery_panel.ready.button"): return node
	return null


## Opens the panel with the heading button `opener`: every heading-row button
## is disabled, the top bar is not; 「閉じる」 gives the buttons back as they
## were.
func heading_while_open(scene: String, opener: String, capture: String) -> void:
	await screen(scene)
	var view: Control = current_scene
	var row := heading_row(view)
	if not check(row != null, scene + ": heading row"): return
	var heading_buttons := buttons(row)
	var before := states(heading_buttons)
	var bar_buttons := buttons(view.find_child("SandboxBar", true, false))
	var bar_before := states(bar_buttons)
	check(heading_buttons.size() >= 2 and bar_buttons.size() >= 5, scene + ": heading (%d) and top bar (%d) buttons" % [heading_buttons.size(), bar_buttons.size()])
	# UI4: the bench's screens are items of its 「実験の画面 ▾」 menu; the
	# notebook and facility keep their buttons.
	var open := row.find_child(opener, true, false) as Button
	if open != null:
		if not check(not open.disabled, scene + ": " + opener + " can be pressed"): return
		open.pressed.emit()
	elif not check(BenchMenu.choose(view, opener), scene + ": " + opener + " can be chosen from the menu"): return
	await settle()
	var layer := view.get_node_or_null("ToolPanelLayer")
	if not check(layer != null, scene + ": the panel opens"): return
	var all_disabled := true
	for button in heading_buttons: all_disabled = all_disabled and button.disabled
	check(all_disabled, scene + ": every heading-row button is disabled while the panel is open")
	check(states(bar_buttons) == bar_before, scene + ": the top bar keeps its buttons")
	var enabled_bar := 0
	for button in bar_buttons: enabled_bar += 0 if button.disabled else 1
	check(enabled_bar >= 5, scene + ": top bar buttons can be pressed (%d)" % enabled_bar)
	if not capture.is_empty(): await shot(capture)
	var close := close_button(layer.panel)
	if not check(close != null, scene + ": close button"): return
	close.pressed.emit()
	await settle()
	check(view.get_node_or_null("ToolPanelLayer") == null and view.get_node_or_null("ToolPanelLayerClosed") == null, scene + ": the panel closes")
	check(states(heading_buttons) == before, scene + ": the heading buttons come back after closing")


## 「小型の試験塔」 inside the recovery panel replaces the panel: the heading
## stays disabled until the replacement closes.
func replaced_panel() -> void:
	await screen("lab_bench")
	var view: Control = current_scene
	var heading_buttons := buttons(heading_row(view))
	var before := states(heading_buttons)
	var panel: Control = load("res://scripts/recovery_panel.gd").open(view, "lab")
	await settle()
	var tower := panel.find_child("OpenTestTower", true, false) as Button
	if not check(tower != null, "test tower button"): return
	tower.pressed.emit()
	await settle()
	var layer := view.get_node_or_null("ToolPanelLayer")
	check(layer != null and (layer.panel as Control).mode == "tower", "the test tower replaces the panel")
	var all_disabled := true
	for button in heading_buttons: all_disabled = all_disabled and button.disabled
	check(all_disabled, "the heading stays disabled after the replacement")
	close_button(layer.panel).pressed.emit()
	await settle()
	check(states(heading_buttons) == before, "the heading comes back after the replacement closes")


## The top bar changes screens while a panel is open: the panel closes with
## its screen and the new screen's heading buttons can be pressed.
func screen_change() -> void:
	await screen("lab_bench")
	var view: Control = current_scene
	load("res://scripts/sulfuric_panel.gd").open(view, "lab")
	await settle()
	var go := view.find_child("SandboxNav_research_notebook", true, false) as Button
	if not check(go != null and not go.disabled, "the top bar's research notebook can be pressed"): return
	go.pressed.emit()
	await settle(10)
	var next: Node = current_scene
	check(next != view and next.scene_file_path.ends_with("research_notebook.tscn"), "the screen changes")
	check(next.find_child("ToolPanelLayer", true, false) == null, "no panel on the new screen")
	var enabled := true
	for button in buttons(heading_row(next)): enabled = enabled and not button.disabled
	check(enabled, "the new screen's heading buttons can be pressed")


## The recovery sentence of the summary: its first sentence (LOC1: the
## ammonia process's unestimated sentence may follow it).
func recovery_part(text: String) -> String:
	var end := text.find("。")
	return text.substr(0, end + 1) if end >= 0 else ""


## 「アンモニアの回収率（あなたの記録からの推定）：研究前 … ／ 研究後 …。」
func recovery_sentence(before: String, after: String) -> String:
	return tr("RUST_INDUSTRY_COMPARISON_RECOVERY").replace("{}", "%s") % [before, after]


## 「14.60%（±0.02%）」 from a prediction with an estimate, else 「まだ測っていません」.
func recovery_value(prediction: Dictionary) -> String:
	if prediction.get("fraction") == null: return tr("RUST_INDUSTRY_RECOVERY_UNMEASURED")
	var parts: PackedStringArray = tr("RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE").split("{:.2}")
	return parts[0] + "%.2f" % (float(prediction.fraction) * 100.0) + parts[1] + Uncertainty.number(float(prediction.standard_uncertainty) * 100.0) + parts[2]


## The break-even rows of both processes for the screen's conditions; the
## screen's result is restored afterwards. Returns the rows' text.
func branch_rows(view: Control) -> String:
	var options: Dictionary = view.options()
	options.route = "both"
	var compared: Dictionary = view.session.evaluate_recorded(options, notes.notebook)
	if not check(compared.get("ok", false) and not compared.break_even.is_empty(), "break-even rows with both processes"): return ""
	var shown: Dictionary = view.result
	view.result = compared
	view._render_branches()
	var text: String = view.branches.text
	for row: Dictionary in compared.break_even:
		# A recorded estimate may equal the model (the factory measured it).
		if row.get("recovery_estimate_text") != null: continue
		# LOC1: no recovery and no ammonia-process number at all.
		check(row.get("recovery") == null and row.get("ammonia_kg_per_t") == null and row.get("ammonia_price_per_kg") == null and row.get("solvay_cost_without_ammonia") == null, "a row without a record has no ammonia-process number")
	check(not text.contains("80.0%") and not text.contains("99.5%"), "break-even rows do not show the M12c pair")
	view.result = shown
	view._render_branches()
	return text


## Shows the screen the comparison with costs (the player's surveyed
## sources) for the screen's own conditions, its recovery from `notebook`.
func render_recorded(view: Control) -> Dictionary:
	var compared: Dictionary = view.session.evaluate_recorded(view.options(), notes.notebook)
	if not check(compared.get("ok", false), "comparison with costs " + str(compared.get("error", ""))): return {}
	view.result = compared
	view.map.set_data(compared.map)
	view.set_stage("after")
	view._render_comparison()
	view._render_branches()
	return compared


## Scrolls the right column down to the summary for the screenshot.
func show_summary(view: Control) -> void:
	var scroll: Node = view.explanation.get_parent()
	while scroll != null and not scroll is ScrollContainer: scroll = scroll.get_parent()
	await settle()
	if check(scroll != null, "the summary is in a scroll box"):
		(scroll as ScrollContainer).ensure_control_visible(view.explanation)
	await settle()


func _find_matching(text: String, open_pos: int, open_ch: String, close_ch: String) -> int:
	var depth := 0
	var in_str := false
	var escaped := false
	for i in range(open_pos, text.length()):
		var ch := text[i]
		if escaped: escaped = false; continue
		if in_str:
			if ch == "\\": escaped = true
			elif ch == "\"": in_str = false
		else:
			if ch == "\"": in_str = true
			elif ch == open_ch: depth += 1
			elif ch == close_ch:
				depth -= 1
				if depth == 0: return i
	return -1


func strip_lake_analysis(world_json: String) -> String:
	var k_pos := world_json.find("\"knowledge\":{\"reports\":[")
	if k_pos < 0: return world_json
	var arr_start := world_json.find("[", k_pos)
	var arr_stop := _find_matching(world_json, arr_start, "[", "]")
	if arr_stop < 0: return world_json
	var body := world_json.substr(arr_start + 1, arr_stop - arr_start - 1)
	var out_reports := PackedStringArray()
	var i := 0
	while i < body.length():
		var obj_start := body.find("{", i)
		if obj_start < 0: break
		var obj_stop := _find_matching(body, obj_start, "{", "}")
		if obj_stop < 0: break
		var report := body.substr(obj_start, obj_stop - obj_start + 1)
		if report.contains("\"target\":{\"Lake\":"):
			var m_key := report.find("\"measurements\":[")
			if m_key >= 0:
				var m_start := m_key + "\"measurements\":".length()
				var m_stop := _find_matching(report, m_start, "[", "]")
				if m_stop >= 0:
					var items: Array = JSON.parse_string(report.substr(m_start, m_stop - m_start + 1))
					var kept := PackedStringArray()
					for item: Dictionary in items:
						var prop: Variant = item.get("property")
						var prop_json := ""
						if prop is String and prop == "BulkSaltMgPerWaterLiter":
							prop_json = "\"BulkSaltMgPerWaterLiter\""
						elif prop is Dictionary and prop.has("MassFractionPpm"):
							prop_json = "{\"MassFractionPpm\":\"%s\"}" % str(prop["MassFractionPpm"])
						if not prop_json.is_empty():
							var est: Dictionary = item["estimate"]
							kept.append("{\"property\":%s,\"estimate\":{\"value\":%d,\"absolute_uncertainty\":%d}}" % [prop_json, int(est["value"]), int(est["absolute_uncertainty"])])
					report = report.substr(0, m_start) + "[" + ",".join(kept) + "]" + report.substr(m_stop + 1)
			report = report.replace("\"surface\":\"Water\"", "\"surface\":null")
		out_reports.append(report)
		i = obj_stop + 1
	var res := world_json.substr(0, arr_start + 1) + ",".join(out_reports) + world_json.substr(arr_stop)
	var s_key := res.find("\"samples\":[")
	if s_key < 0: return res
	var s_start := res.find("[", s_key)
	var s_stop := _find_matching(res, s_start, "[", "]")
	if s_stop < 0: return res
	var s_body := res.substr(s_start + 1, s_stop - s_start - 1)
	var out_samples := PackedStringArray()
	var j := 0
	while j < s_body.length():
		var obj_start := s_body.find("{", j)
		if obj_start < 0: break
		var obj_stop := _find_matching(s_body, obj_start, "{", "}")
		if obj_stop < 0: break
		var entry := s_body.substr(obj_start, obj_stop - obj_start + 1)
		if entry.contains("\"target\":{\"Lake\":"):
			entry = entry.replace("\"surface\":\"Water\"", "\"surface\":null")
		out_samples.append(entry)
		j = obj_stop + 1
	return res.substr(0, s_start + 1) + ",".join(out_samples) + res.substr(s_stop)


func location_summary() -> void:
	check(sandbox.borrow_loan("long").get("ok", false), "construction finance")
	var study := Fixture.comparison(region)
	var candidate := Fixture.shore_candidate(study)
	check(Fixture.survey_sources(sandbox, region, study).get("ok", false), "regional surveys")
	await screen("location_study")
	var view: Control = current_scene
	view.notebook_source.select(0)
	view.route.select(2)
	view.refresh()
	await settle()
	check(view.recovery_value.text == tr("RUST_RECOVERY_PREDICTION_UNMEASURED"), "screen: no records")
	var unmeasured := tr("RUST_INDUSTRY_RECOVERY_UNMEASURED")
	# Without records: no number, neither the M12c pair nor the model's value.
	# The actual screen (evaluate_known): the same recovery sentence, and
	# (CH1c-2, LOC1 6 章 1) the same costs: none for the ammonia process.
	check(view.explanation.text == recovery_sentence(unmeasured, unmeasured) + tr("RUST_INDUSTRY_SOLVAY_UNESTIMATED"), "actual screen summary without records: " + view.explanation.text)
	check(view.result.get("economics_available", false) and view.result.after.best == null, "actual screen: the comparison with costs, no ammonia-process optimum")
	var compared := render_recorded(view)
	if compared.is_empty(): return
	# LOC1: no ammonia-process cost without a record of the conditions.
	check(compared.after.best == null and compared.before.best == null, "no ammonia-process optimum without records")
	var sites := 0
	for stage in ["before", "after"]:
		for item: Dictionary in compared[stage].candidates:
			sites += 1
			check(item.get("unestimated", false) and not item.has("total_cost_per_t") and not item.has("cost_ledger"), stage + ": site #%d has no ammonia-process cost" % int(item.id))
	check(sites > 0, "the sites stay on the map (%d)" % sites)
	var text: String = view.explanation.text
	var part := recovery_part(text)
	check(part == recovery_sentence(unmeasured, unmeasured), "summary without records: " + part)
	check(text == part + tr("RUST_INDUSTRY_SOLVAY_UNESTIMATED"), "the summary says why there is no cost: " + text)
	check(not RegEx.create_from_string("[0-9]").search(part), "no recovery number without records")
	check(not text.contains("80.0%") and not text.contains("99.5%"), "no M12c fixed pair")
	for stage in ["before", "after"]:
		check(compared[stage].recovery == null, stage + ": no model recovery in the data")
	check(view.map_title.text.is_empty(), "no recovery over the map without records")
	view.select_candidate(candidate)
	check(view.selected().get("unestimated", false), "the shore site is unestimated")
	check(view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "the total is 「？」: " + view.selected_total.text)
	check(view.recovery_note.visible and view.recovery_note.text == tr("location_study.render_stage.unestimated"), "the breakdown says why: " + view.recovery_note.text)
	check(view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "the legend explains 「？」")
	await shot("unrecorded", "loc1")
	var rows := branch_rows(view)
	check(rows.count(tr("location_study.render_branches.unmeasured")) == 2 and not RegEx.create_from_string("[0-9]").search(rows.get_slice("\n", 0) + rows.get_slice("\n", 1)), "break-even rows without records: " + rows)
	await show_summary(view)
	await shot("location-unmeasured")
	# Both processes: the known (sulfate) process only, 「？」 beside it.
	view.route.select(0)
	compared = render_recorded(view)
	if compared.is_empty(): return
	view.select_candidate(int(compared.after.best_id))
	var item: Dictionary = view.selected()
	check(str(item.get("route", "")) == "leblanc" and item.has("total_cost_per_t") and item.get("unestimated_routes", []) == ["solvay"], "both: the cheaper known process, the ammonia process marked")
	for stage in ["before", "after"]:
		for alternative: Dictionary in compared[stage].alternatives:
			check(alternative.route == "leblanc", stage + ": no ammonia-process alternative without records")
	check(view.recovery_note.text == tr("location_study.render_stage.unestimated") and view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "both: the breakdown and the legend say why")
	check(view.explanation.text.contains(tr("RUST_INDUSTRY_SOLVAY_UNESTIMATED")) and view.explanation.text.contains(tr("RUST_INDUSTRY_COMPARISON_SUMMARY").get_slice("{", 0)), "both: the summary compares the known process and says why")
	await shot("unrecorded-both", "loc1")
	view.route.select(2)
	render_recorded(view)
	# Records: a factory built on the default conditions, run four days.
	view.select_candidate(candidate)
	view.capacity_factor = 0.1
	var quote: Dictionary = view.request_construction()
	if not check(quote.get("ok", false), "construction " + str(quote.get("reason", ""))): return
	var dialog := view.find_child("FactoryConstructionConfirmation", true, false) as ConfirmationDialog
	if not check(dialog != null, "construction confirmation"): return
	dialog.confirmed.emit()
	await settle()
	check(sandbox.advance_days(4).get("ok", false), "factory runs four days")
	check(sandbox.session.record_factory_recovery(notes.notebook).get("ok", false), "factory recovery recorded")
	await screen("location_study")
	view = current_scene
	view.notebook_source.select(0)
	view.route.select(2)
	view.refresh()
	await settle()
	compared = render_recorded(view)
	if compared.is_empty(): return
	var before: Dictionary = compared.before.prediction
	var after: Dictionary = compared.after.prediction
	check(before.status == "estimate" and after.status == "estimate", "both stages on the recorded default conditions are estimated")
	text = view.explanation.text
	part = recovery_part(text)
	var shown_before := recovery_value(before)
	var shown_after := recovery_value(after)
	check(part == recovery_sentence(shown_before, shown_after), "summary with records: " + part)
	rows = branch_rows(view)
	var row_head: String = tr("location_study.render_branches.text").get_slice("%s", 0) + shown_after
	check(rows.count(row_head) == 2 and not rows.contains(tr("location_study.render_branches.unmeasured")), "break-even rows with records: " + rows)
	check(view.map_title.text == tr("location_study.render_stage.map_title_text") % (float(after.fraction) * 100.0), "the map shows the recorded estimate")
	# LOC1: the costs are those at the recorded estimate.
	check(compared.after.recovery == after.fraction and compared.before.recovery == before.fraction, "the costs use the recorded estimates")
	check(compared.after.best != null and not compared.after.unestimated, "costs with records")
	view.select_candidate(candidate)
	check(view.selected().has("total_cost_per_t") and view.recovery_note.text == tr("location_study.render_stage.recovery_estimate") % shown_after, "the breakdown's recovery row: " + view.recovery_note.text)
	check(not view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "no 「？」 item with records")
	await shot("recorded", "loc1")
	await show_summary(view)
	await shot("location-recorded")
	# The actual screen with the records: the same sentence and (CH1c-2)
	# the same costs as the comparison with costs.
	view.refresh()
	await settle()
	check(view.explanation.text == text, "actual screen summary with records: " + view.explanation.text)
	check(recovery_part(view.explanation.text) == recovery_sentence(shown_before, shown_after), "actual screen recovery sentence with records")
	check(view.result.after.best != null and is_equal_approx(float(view.result.after.best.total_cost_per_t), float(compared.after.best.total_cost_per_t)), "actual screen: the same costs as the comparison with costs")
	await show_summary(view)
	await shot("actual-summary", "loc1")
	# LOC2: with analysed brine, Solvay breakdown shows the analysis day note;
	# with BulkSalt + NaCl ppm only (unanalysed water components), Solvay shows
	# 「？」, legend, unestimated_brine wording, and break-even 「？」 even when recovery is recorded.
	check(view.result.after.get("brine_analysis_day") != null and view.brine_note.visible and view.brine_note.text == tr("location_study.render_stage.brine_analysis_note") % int(view.result.after.brine_analysis_day), "LOC2: analysed brine note shows day (%s)" % view.brine_note.text)
	var brine_scroll: Node = view.brine_note.get_parent()
	while brine_scroll != null and not brine_scroll is ScrollContainer: brine_scroll = brine_scroll.get_parent()
	if brine_scroll != null:
		(brine_scroll as ScrollContainer).ensure_control_visible(view.brine_note)
		await settle()
	await shot("comparison-analysed", "loc2")
	var saved_world: String = region.session.save_json()
	var saved_eco: String = str(sandbox.session.export_workspace_json(region.session).json)
	var load_res: Dictionary = region.session.load_json(strip_lake_analysis(saved_world))
	check(load_res.get("ok", false), "LOC2: load BulkSalt-only lake world")
	check(sandbox.session.restore_json(saved_eco).get("ok", false) and sandbox.session.bind_regional_world(region.session).get("ok", false), "LOC2: bind unanalysed world to economy")
	region.refresh_view()
	view.refresh()
	await settle()
	var un_after: Dictionary = view.result.get("after", {})
	check(un_after.get("unestimated", false) and un_after.get("missing_estimates", []) == ["brine"] and un_after.get("brine_analysis_day") == null, "LOC2: unanalysed brine puts only 'brine' in missing_estimates")
	check(view.selected().get("unestimated", false) and view.selected_total.text == tr("location_study.render_stage.selected_total_text_2") % "？", "LOC2: unanalysed candidate total shows 「？」")
	check(not view.brine_note.visible, "LOC2: brine analysis note hidden when unanalysed")
	check(view.recovery_note.visible and view.recovery_note.text == tr("location_study.render_stage.unestimated_brine"), "LOC2: unestimated_brine wording in breakdown (%s)" % view.recovery_note.text)
	check(view.legend.text.contains(tr("location_study.render_stage.legend_unestimated")), "LOC2: legend includes brine composition reason")
	check(view.explanation.text.contains(tr("RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED")), "LOC2: explanation states unanalysed brine wording")
	var un_rows := branch_rows(view)
	check(un_rows.count(tr("location_study.render_branches.text") % [shown_after, "？"]) == 2, "LOC2: break-even rows show 「？」 without brine analysis (%s)" % un_rows)
	if brine_scroll != null:
		(brine_scroll as ScrollContainer).ensure_control_visible(view.recovery_note)
		await settle()
	await shot("comparison-unanalysed", "loc2")
	check(region.session.load_json(saved_world).get("ok", false) and sandbox.session.restore_json(saved_eco).get("ok", false) and sandbox.session.bind_regional_world(region.session).get("ok", false), "LOC2: restore analysed brine state")
	region.refresh_view()
	view.refresh()
	await settle()
	# Other conditions for 研究後 (the improved ones, unrecorded): 研究前
	# keeps its estimate, 研究後 has no number.
	var options: Dictionary = view.options()
	options.after_conditions = ClassDB.instantiate("RecoverySession").improved_conditions()
	compared = view.session.evaluate_recorded(options, notes.notebook)
	if not check(compared.get("ok", false), "comparison with unrecorded after conditions"): return
	part = recovery_part(str(compared.explanation))
	check(compared.after.prediction.fraction == null, "the improved conditions have no estimate")
	check(part == recovery_sentence(shown_before, unmeasured), "after stage without records has no number: " + part)
	check(compared.after.unestimated and compared.after.best == null and compared.before.best != null, "LOC1: the unrecorded after conditions have no ammonia-process cost, the recorded before ones do")
