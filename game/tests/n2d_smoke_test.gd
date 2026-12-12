extends "res://tests/sandbox_smoke_test.gd"
## NOTE2d (docs/research/NOTE2d.md): through the screens only, each chemical
## analysis screen reaches 「検証済み」 with a blank test run in the same
## work, and the dyeing screen with a negative control; the high-pressure
## screen also reaches 「再現性確認済み」. The ceramics, electricity and
## organic screens reach it in the sandbox suite. With a directory as the
## first argument it saves docs/godot/n2d-*.png.


func pass_marker() -> String:
	return "N2D PASS"


func part(_name: String) -> bool:
	return false


func extra_parts() -> void:
	PanelWork = load("res://scripts/research_panel_work.gd")
	sandbox.research_time = true
	sandbox.background_compute = false
	var wanted: PackedStringArray = only_parts
	for flow: Array in [["hp", n2d_high_pressure], ["rubber", n2d_rubber], ["dye", n2d_dyeing], ["salt", n2d_salt],
			["metallurgy", n2d_metallurgy], ["soap", n2d_soap], ["fertilizer", n2d_fertilizer]]:
		if wanted.is_empty() or wanted.has(str(flow[0])):
			var before := failures
			var checked := checks
			await (flow[1] as Callable).call()
			print("N2D flow %s %s (%d checks)" % [flow[0], "ok" if failures == before else "FAILED", checks - checked])


func n2d_capture(name: String) -> void:
	if capture_dir.is_empty(): return
	for index in range(6): await process_frame
	await RenderingServer.frame_post_draw
	check(root.get_texture().get_image().save_png(capture_dir.path_join("n2d-" + name + ".png")) == OK, "capture " + name)


func n2d_scroll(view: Control, scroll_name: String, target: Control) -> void:
	for index in range(3): await process_frame
	var scroll: ScrollContainer = view.find_child(scroll_name, true, false)
	if scroll == null or target == null: return
	var content: Control = scroll.get_child(0)
	scroll.scroll_vertical = maxi(0, int(target.global_position.y - content.global_position.y) - 40)


## The bench's screen, opened on a fresh bench.
func n2d_open(bench_var: String, menu: String, node: String) -> Control:
	workspace.set(bench_var, null)
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, menu), "N2D " + node + " opens from the menu")
	await frames()
	var found: Control = current_scene.find_child(node, true, false)
	check(found != null, "N2D " + node + " is there")
	return found


## Requests the drafted work and passes the days to its result.
func n2d_work(view: Control, key: String, what: String) -> void:
	var response: Dictionary = view.request_draft()
	check(response.get("ok", false), "N2D " + what + " is requested " + view.status.text)
	if not response.get("ok", false): return
	var job: Dictionary = PanelWork.pending(key)
	if job.is_empty():
		# RT2: work that fits in the day is done on the spot.
		check(RT2.today(sandbox), "N2D " + what + " is done today")
	else:
		check(job.get("expected_day") != null, "N2D " + what + " is pending")
		check(sandbox.advance_days(maxi(1, int(job.expected_day) - int(sandbox.state().day))).get("ok", false), "N2D days pass")
	view.refresh()
	await frames()
	check(PanelWork.pending(key).is_empty(), "N2D " + what + " has arrived")


func n2d_press(view: Node, button: String) -> void:
	var found := view.find_child(button, true, false) as Button
	check(found != null and not found.disabled, "N2D " + button + " can be pressed")
	if found != null: found.pressed.emit()


func n2d_claim(view: Control, text: String) -> void:
	view.claim.text = text
	check(view.create_claim().get("ok", false), "N2D claim " + text + " " + view.status.text)
	view.role.select(0)
	check(view.link_evidence().get("ok", false), "N2D baseline linked " + view.status.text)
	var claim: Dictionary = view._claim()
	check(str(claim.get("hypothesis", "")) == text, "N2D the claim is its own hypothesis")


## The screen's prediction of its newest reading with its default
## tolerance, which is within the limit shown under it.
func n2d_predict(view: Control, value: float) -> void:
	view.predicted.value = snappedf(value, view.predicted.step)
	await frames()
	var column: RefCounted = view.study_column
	var limit: Dictionary = workspace.notebook.prediction_limit(column.stored_value(view.predicted.value), str(column.spec.number.unit.call()), column._baseline_source())
	check(limit.get("ok", false) and view.tolerance.value * float(column.spec.number.scale.call()) <= float(limit.limit) * (1.0 + 1e-6), "N2D the default tolerance %f is within the limit %s" % [view.tolerance.value, str(limit)])
	var line: Label = column.limit_line
	check(line.visible and line.text.contains(tr("study_column.tolerance_limit").split("%s")[0]), "N2D the limit is shown under the tolerance: " + line.text)
	check(view.predict().get("ok", false), "N2D prediction registered " + view.status.text)


## Links the newest reading as a validation; `no_control` picks 「対照なし」.
func n2d_validate(view: Control, no_control: bool = false) -> void:
	view.role.select(1)
	view.role.item_selected.emit(1)
	check(view.study_column.control.get_item_text(0) == tr("study_column.no_control"), "N2D a new claim's no-control choice: " + view.study_column.control.get_item_text(0))
	if no_control:
		view.study_column.control.select(0)
		view.study_column.control.item_selected.emit(0)
	check(view.link_evidence().get("ok", false), "N2D validation linked " + view.status.text)


func n2d_stage(view: Control, stage: String, limits: Array, what: String) -> void:
	var claim: Dictionary = view._claim()
	var assessed: Dictionary = workspace.notebook.assess_claim(int(claim.get("id", 0))).get("assessment", {})
	var newest: Dictionary = {}
	for explained: Dictionary in assessed.get("explanations", []):
		if newest.is_empty() or int(explained.evidence) > int(newest.evidence): newest = explained
	check(str(assessed.get("stage", "")) == stage and Array(newest.get("limitations", [])) == limits, "N2D " + what + " is " + stage + ": " + JSON.stringify(assessed))
	view.refresh()
	await frames()
	check(view.study_line.text.begins_with(str(view.View.STAGES.get(stage, "?"))), "N2D " + what + " the column shows the stage: " + view.study_line.text)
	var shown: Label = view.study_limits
	check(shown.visible == not limits.is_empty(), "N2D " + what + " reasons shown: " + shown.text)


## The newest reading of `instrument` in the view's newest work (blanks not).
func n2d_reading(view: Control, entries_key: String, instrument: String) -> float:
	var found := 0.0
	for entry: Dictionary in view._bench().get("batches", [])[0].get(entries_key, []):
		if bool(entry.get("blank", false)): continue
		for reading: Dictionary in entry.get("readings", []):
			if str(reading.instrument) == instrument: found = float(reading.value)
	return found


func n2d_high_pressure() -> void:
	var view: Control = await n2d_open("high_pressure", "OpenHighPressure", "HighPressurePanel")
	if view == null: return
	n2d_press(view, "HpBurn")
	n2d_press(view, "HpDry")
	await n2d_work(view, view.KEY, "synthesis gas")
	view.select_tab("synthesis")
	hp1c_choose(view, "compress", tr("hp_panel.name.dried"), "the synthesis gas")
	n2d_press(view, "HpCompress")
	view.dry_agent.select(0)
	view.dry_agent_g.value = 50.0
	view.select_tab("source")
	hp1c_choose(view, "dry", tr("hp_panel.name.pressed"), "the pressed gas to be made")
	n2d_press(view, "HpDry")
	view.select_tab("synthesis")
	view.run_minutes.value = 60.0
	n2d_press(view, "HpSynthesis")
	view.select_tab("analysis")
	n2d_press(view, "HpTitrate")
	await n2d_work(view, view.KEY, "the first run and its titration")
	n2d_claim(view, "n2d off-gas ammonia")
	await n2d_predict(view, n2d_reading(view, "entries", "hp-ammonia-fraction") * 100.0)
	await n2d_scroll(view, "HpNotebookScroll", view.study_column.predicted_label)
	await n2d_capture("limit")
	# A run of its own, titrated with 「空試験も行う」.
	view.select_tab("synthesis")
	hp1c_choose(view, "synthesis", tr("hp_panel.name.numbered") % [tr("hp_panel.name.dried"), 2], "the cylinder")
	n2d_press(view, "HpSynthesis")
	view.select_tab("analysis")
	view.titrate_blank.button_pressed = true
	n2d_press(view, "HpTitrate")
	check(view.draft.size() == 3 and met1c_text(view.draft_rows).contains(view.View.blank_text(tr("hp_panel.op.titrate"))), "N2D the draft holds the run, the titration and its blank: " + met1c_text(view.draft_rows))
	check(view.draft_action(view._draft_steps()) == "hp_synthesis", "N2D the work keeps its name")
	await n2d_scroll(view, "HpOperationsScroll", view.find_child("HpTitrateGas", true, false))
	await n2d_capture("blank-check")
	await n2d_work(view, view.KEY, "the second run, its titration and blank")
	view.titrate_blank.button_pressed = false
	var batch := met1c_text(view.results.find_child("HpBatch_0", true, false))
	check(batch.contains(view.View.blank_text(tr("hp_panel.op.titrate"))) and batch.contains(view.View.blank_text(view.place_name("hp-alkali-burette"))), "N2D the blank's readings are marked: " + batch)
	await view._scroll_to_results()
	await n2d_capture("blank-reading")
	check(not str(view.evidence_source().get("source", {})).contains("Blank"), "N2D the blank is not the screen's reading")
	# Without its blank the reason says what is missing.
	n2d_validate(view, true)
	await n2d_stage(view, "Candidate", ["MissingBlank"], "without a blank")
	check(view.study_limits.text.contains(tr("research_notebook.reasons.missing_blank")), "N2D the reason's sentence: " + view.study_limits.text)
	await n2d_scroll(view, "HpNotebookScroll", view.study_line)
	await n2d_capture("reason")
	n2d_validate(view)
	check(str(view.View.value(view.study_column.role)) == "validation", "N2D the role stays")
	await n2d_stage(view, "Verified", [], "with the same run's blank")
	await n2d_scroll(view, "HpNotebookScroll", view.study_line)
	await n2d_capture("verified")
	# A third run of its own on a later day reproduces it.
	check(sandbox.advance_days(1).get("ok", false), "N2D the next day")
	view.select_tab("synthesis")
	hp1c_choose(view, "synthesis", tr("hp_panel.name.numbered") % [tr("hp_panel.name.dried"), 2], "the cylinder")
	n2d_press(view, "HpSynthesis")
	view.select_tab("analysis")
	n2d_press(view, "HpTitrate")
	await n2d_work(view, view.KEY, "the third run")
	view.role.select(2)
	view.role.item_selected.emit(2)
	check(view.link_evidence().get("ok", false), "N2D reproduction linked " + view.status.text)
	await n2d_stage(view, "Reproducible", [], "the third run")
	await n2d_scroll(view, "HpNotebookScroll", view.study_line)
	await n2d_capture("reproducible")
	# The empty receiver is a blank on its own.
	view.select_tab("analysis")
	var receiver: OptionButton = view.gas_choices["titrate"]
	view.View.choose(receiver, view.EMPTY_RECEIVER)
	check(receiver.get_item_text(receiver.selected) == tr("hp_panel.name.empty_receiver"), "N2D the empty receiver can be titrated")
	n2d_press(view, "HpTitrate")
	check(view.draft.size() == 1 and str(view.draft[0].kind) == "blank" and view.draft_action(view._draft_steps()) == "hp_titrate", "N2D the empty receiver's titration is a blank: " + str(view.draft))
	await n2d_work(view, view.KEY, "the empty receiver")
	# Leaving for the notebook frees the screen.
	await n2d_central(int(view._claim().get("id", 0)))


## The research notebook screen: the validation's blank is picked for the
## player among the controls it could take.
func n2d_central(claim_id: int) -> void:
	await navigate("research_notebook")
	var notebook_view: Control = current_scene
	notebook_view.select_claim(claim_id)
	var claim: Dictionary = notebook_view.claim_by_id(claim_id)
	var source := {}
	for linked: Dictionary in claim.evidence.values():
		if linked.role is Dictionary and linked.role.has("Validation"): source = linked.source
	notebook_view.select_record(int(source.record))
	await frames()
	var chosen := false
	for index in notebook_view._datum.item_count:
		if JSON.stringify(notebook_view._datum.get_item_metadata(index)) == JSON.stringify(source):
			notebook_view._datum.select(index)
			notebook_view._datum.item_selected.emit(index)
			chosen = true
	check(chosen, "N2D the notebook offers the validation's reading")
	notebook_view._role.select(1)
	notebook_view._role.item_selected.emit(1)
	var picked: Variant = notebook_view.value(notebook_view._control)
	check(picked is Dictionary and str(picked.get("kind", "")) == "Blank", "N2D the notebook picks the same run's blank: " + str(picked))
	check(notebook_view._control.get_item_text(notebook_view._control.selected).contains(tr("study_column.blank_check").substr(0, 3)), "N2D the picked control reads as a blank")
	var roles: Array = []
	for index in notebook_view._role.item_count: roles.append(notebook_view._role.get_item_text(index))
	check(roles.has(tr("study_column.role_negative")) and roles.has(tr("study_column.role_positive")), "N2D the notebook offers the control roles: " + str(roles))
	check(notebook_view._control.get_item_text(0) == tr("study_column.no_control"), "N2D the notebook's no-control choice: " + notebook_view._control.get_item_text(0))
	var controls: ScrollContainer = notebook_view.find_child("ClaimControlsScroll", true, false)
	for index in range(3): await process_frame
	controls.ensure_control_visible(notebook_view._control)
	await n2d_capture("central-control")


func n2d_rubber() -> void:
	var panel: Control = await n2d_open("rubber", "OpenPolymer", "PolymerPanel")
	if panel == null: return
	var view: Control = panel.views["rubber"]
	poly1b2_press(view, "RubberCoagulate")
	await n2d_work(view, view.KEY, "coagulation")
	var raw := poly1b2_numbered("rubber_panel.material.raw_rubber", 1)
	view.mill_grams.value = 40.0
	view.sulphur_grams.value = 4.0
	for batch in 2:
		poly1b2_pick(view.choices["mill"], raw, "the raw rubber")
		poly1b2_press(view, "RubberMill")
	await n2d_work(view, view.KEY, "two mixes")
	var determine := func(number: int, blank: bool):
		poly1b2_pick(view.choices["cure"], poly1b2_listed("rubber_panel.kind.mix", number, "rubber_panel.material.rubber_sulfur_mix"), "the mix to cure")
		poly1b2_conditions(view, 135, 90)
		poly1b2_press(view, "RubberCure")
		poly1b2_pick(view.choices["assay"], poly1b2_listed("rubber_panel.kind.mix", number, "rubber_panel.material.rubber_sulfur_mix"), "the mix to determine")
		view.assay_blank.button_pressed = blank
		poly1b2_press(view, "RubberAssay")
		view.assay_blank.button_pressed = false
	determine.call(1, false)
	await n2d_work(view, view.KEY, "the first cure")
	n2d_claim(view, "n2d combined sulphur")
	await n2d_predict(view, n2d_reading(view, "steps", "rubber-sulphur-assay") * 100.0)
	determine.call(2, true)
	check(met1c_text(view.draft_rows).contains(view.View.blank_text(tr("rubber_panel.op.assay"))), "N2D rubber drafts the blank: " + met1c_text(view.draft_rows))
	await n2d_work(view, view.KEY, "the second cure and the blank")
	check(met1c_text(view.results).contains(view.View.blank_text(tr("rubber_panel.reading.sulphur").split(" ")[0])), "N2D rubber shows the blank reading: " + met1c_text(view.results))
	n2d_validate(view)
	await n2d_stage(view, "Verified", [], "rubber")
	panel.get_parent().queue_free()
	await frames()


func n2d_dyeing() -> void:
	workspace.set("dyeing", null)
	var panel: Control = await n2d_open("organic", "OpenOrganic", "OrganicPanel")
	if panel == null: return
	(panel.find_child("TabDyeing", true, false) as Button).pressed.emit()
	await frames()
	var view: Control = panel.find_child("DyeingView", true, false)
	if view == null: return
	org1d2_recipe(view, "wool", "alum", "madder")
	await n2d_work(view, view.KEY, "the first dyeing")
	n2d_claim(view, "n2d alum madder colour")
	var prediction_label: Label = view.study_column.predicted_label
	check(prediction_label.visible and not prediction_label.text.is_empty() and view.study_column.predict_button.visible, "N2D dyeing predicts the colour seen: " + prediction_label.text)
	check(view.predict().get("ok", false), "N2D the colour is predicted " + view.status.text)
	org1d2_recipe(view, "wool", "alum", "madder")
	await n2d_work(view, view.KEY, "the same dyeing again")
	n2d_validate(view)
	await n2d_stage(view, "Candidate", ["MissingControl"], "dyeing without a control")
	check(view.study_limits.text.contains(tr("research_notebook.reasons.missing_control")), "N2D dyeing's reason: " + view.study_limits.text)
	org1d2_recipe(view, "wool", "none", "madder")
	await n2d_work(view, view.KEY, "madder without a mordant")
	view.role.select(3)
	view.role.item_selected.emit(3)
	check(view.role.get_item_text(3) == tr("study_column.role_negative"), "N2D the negative control's role")
	await n2d_scroll(view, "DyeNotebookScroll", view.role)
	await n2d_capture("negative-control")
	check(view.link_evidence().get("ok", false), "N2D the negative control is linked " + view.status.text)
	await n2d_stage(view, "Verified", [], "dyeing with a negative control")
	var column: ScrollContainer = view.find_child("DyeNotebookScroll", true, false)
	check(column.get_global_rect().end.x <= root.get_visible_rect().size.x + 1.0, "N2D dyeing's research column stays on the screen: %s" % str(column.get_global_rect()))
	await n2d_scroll(view, "DyeNotebookScroll", view.study_line)
	await n2d_capture("dye-verified")
	panel.get_parent().queue_free()
	await frames()


func n2d_salt() -> void:
	workspace.set("chlor_alkali", null)
	var panel: Control = await n2d_open("elec", "OpenElectro", "ElecPanel")
	if panel == null: return
	panel.tab_salt.pressed.emit()
	await frames()
	var view: Control = panel.salt
	if view == null: return
	var cell := func(anode: String, cathode: String, box_salt: float, blank: bool):
		elec2c_assemble(view, anode, cathode, box_salt)
		view.current_a.value = 1.5
		view.run_hours.value = 20.0
		view.run_temperature.value = 85
		elec2c_press(view, "SaltRun")
		elec2c_press(view, "SaltDisassemble")
		elec2c_choose(view.titrate_choice, tr("salt_panel.name.catholyte"), "the catholyte")
		view.titrate_grams.value = 10.0
		view.catholyte_blank.button_pressed = blank
		elec2c_press(view, "SaltTitrate")
		view.catholyte_blank.button_pressed = false
	elec2c_brines(view)
	await n2d_work(view, view.KEY, "two brines")
	cell.call(tr("salt_panel.name.carbon_anode"), tr("salt_panel.name.iron_cathode"), 400.0, false)
	await n2d_work(view, view.KEY, "the first cell")
	n2d_claim(view, "n2d current efficiency")
	var efficiency: Dictionary = view._bench().get("catholyte", {}).get("current_efficiency", {})
	await n2d_predict(view, float(efficiency.get("value", 0.0)) * 100.0)
	elec2c_brines(view)
	await n2d_work(view, view.KEY, "two more brines")
	cell.call(tr("salt_panel.name.anode") + "（", tr("salt_panel.name.cathode") + "（", 300.0, true)
	await n2d_work(view, view.KEY, "the second cell with a blank")
	check(met1c_text(view.results).contains(view.View.blank_text(tr("salt_panel.reading.sodium_hydroxide").split("%s")[0])), "N2D salt shows the blank: " + met1c_text(view.results))
	n2d_validate(view)
	await n2d_stage(view, "Verified", [], "salt cell")
	panel.get_parent().queue_free()
	await frames()


func n2d_metallurgy() -> void:
	var panel: Control = await n2d_open("metallurgy", "OpenMetallurgy", "MetallurgyPanel")
	if panel == null: return
	var sources: OptionButton = panel.sources
	var assay := func(blank: bool):
		for index in sources.item_count:
			if sources.get_item_text(index).begins_with(tr("metallurgy_panel.name.ore")): sources.select(index)
		panel._render_source()
		panel.grams.value = 0.5
		panel.weigh()
		for step in ["digest", "filter", "wash", "ammonia", "filter", "wash", "ignite", "weigh"]:
			panel.add_step(step)
		panel.iron_blank.button_pressed = blank
		panel.calculate()
		panel.iron_blank.button_pressed = false
	assay.call(false)
	await n2d_work(panel, panel.KEY, "the first assay")
	n2d_claim(panel, "n2d iron in the ore")
	var iron := float(panel.session.get_state().assay.iron.value)
	await n2d_predict(panel, iron * 100.0)
	assay.call(true)
	check(met1c_text(panel.draft_rows).contains(panel.View.blank_text(tr("metallurgy_panel.assay.calculate"))), "N2D metallurgy drafts the blank: " + met1c_text(panel.draft_rows))
	await n2d_work(panel, panel.KEY, "the second assay with a blank")
	check(panel.iron_line.text.contains(panel.View.blank_text("").strip_edges()), "N2D the iron line shows the blank: " + panel.iron_line.text)
	n2d_validate(panel)
	await n2d_stage(panel, "Verified", [], "iron")
	panel.get_parent().queue_free()
	await frames()


func n2d_soap() -> void:
	var panel: Control = await n2d_open("soap", "OpenSoap", "SoapPanel")
	if panel == null: return
	var weigh := func(into: int, name_key: String, grams: float):
		panel.into_container.select(into)
		check(fat1c_choose(panel, tr(name_key)), "N2D soap choose " + name_key)
		panel.weigh_grams.value = grams
		panel.weigh_into()
	weigh.call(0, "ceramics_panel.name.soda_ash", 40.0)
	weigh.call(0, "ceramics_panel.name.slaked_lime", 32.0)
	weigh.call(0, "ceramics_panel.name.water", 400.0)
	panel.causticize_temperature.value = 25
	panel.causticize_stir.value = 60
	n2d_press(panel, "Causticize")
	await n2d_work(panel, panel.KEY, "the lye")
	var soap := func(blank: bool):
		weigh.call(1, "soap_panel.name.tallow", 50.0)
		weigh.call(1, "soap_panel.name.lye", 50.0)
		panel.saponify_temperature.value = 90
		panel.saponify_hold.value = 60
		n2d_press(panel, "Saponify")
		panel.salt_grams.value = 30
		panel.salt_rest.value = 1440
		n2d_press(panel, "SaltOut")
		n2d_press(panel, "TakeOut")
		panel.titrate_method.select(0)
		panel.titrate_grams.value = 2.0
		panel.titration_blank.button_pressed = blank
		n2d_press(panel, "Titrate")
		panel.titration_blank.button_pressed = false
	soap.call(false)
	await n2d_work(panel, panel.KEY, "the first soap")
	n2d_claim(panel, "n2d saponification value")
	var sv := float(panel._bench().get("titration", {}).get("sv", {}).get("value", 0.0))
	await n2d_predict(panel, sv)
	soap.call(true)
	await n2d_work(panel, panel.KEY, "a second soap with a blank")
	check(met1c_text(panel.results).contains(panel.View.blank_text(tr("soap_panel.reading.sv").split("%s")[0])), "N2D soap shows the blank: " + met1c_text(panel.results))
	# The saponification value's own blank is part of the method.
	n2d_validate(panel, true)
	await n2d_stage(panel, "Verified", [], "soap")
	panel.get_parent().queue_free()
	await frames()


func n2d_fertilizer() -> void:
	var panel: Control = await n2d_open("fertilizer", "OpenFertilizer", "FertilizerPanel")
	if panel == null: return
	var superphosphate := func():
		panel.tab_superphosphate.pressed.emit()
		n2d_press(panel, "MixSuperphosphate")
		panel.ssp_cure_days.value = 14
		n2d_press(panel, "CureSuperphosphate")
	var assay := func(blank: bool):
		panel.tab_analysis.pressed.emit()
		panel.analysis_mode.select(0)
		n2d_press(panel, "ExtractPhosphorus")
		n2d_press(panel, "PrecipitatePhosphorus")
		n2d_press(panel, "IgnitePyrophosphate")
		panel.phosphorus_blank.button_pressed = blank
		n2d_press(panel, "CalculatePhosphorus")
		panel.phosphorus_blank.button_pressed = false
	superphosphate.call()
	await n2d_work(panel, panel.KEY, "the first superphosphate")
	assay.call(false)
	await n2d_work(panel, panel.KEY, "the first assay")
	n2d_claim(panel, "n2d water soluble P2O5")
	var p2o5 := float(panel.session.get_state().get("bench", {}).get("phosphorus", {}).get("p2o5_percent", 0.0))
	await n2d_predict(panel, p2o5)
	superphosphate.call()
	await n2d_work(panel, panel.KEY, "a second superphosphate")
	# N2d.1: the analysis sample has moved to the new superphosphate, and
	# the player's own choice stays after that.
	var row: Dictionary = panel.analysis_sample_row
	var newest := ""
	var number := -1
	var older := -1
	for index in row.items.size():
		var id := str(row.items[index].get("id", ""))
		if id.begins_with("fert-superphosphate-"):
			if int(id.get_slice("-", 2)) > number:
				newest = id
				number = int(id.get_slice("-", 2))
	for index in row.items.size():
		var id := str(row.items[index].get("id", ""))
		if id.begins_with("fert-superphosphate-") and id != newest: older = index
	var chosen: int = row.sources.selected
	check(str(row.items[chosen].get("id", "")) == newest, "N2D the analysis sample moves to the new superphosphate: " + str(row.items[chosen]))
	check(older >= 0, "N2D the first superphosphate is still listed")
	row.sources.select(older)
	row.sources.item_selected.emit(older)
	panel.refresh()
	await frames()
	check(row.sources.selected == older, "N2D the player's choice of sample stays")
	row.sources.select(chosen)
	row.sources.item_selected.emit(chosen)
	assay.call(true)
	await n2d_work(panel, panel.KEY, "the second assay with a blank")
	check(panel.find_child("AssayBlankTest", true, false) != null, "N2D fertilizer shows the blank")
	n2d_validate(panel)
	await n2d_stage(panel, "Verified", [], "phosphorus")
	panel.get_parent().queue_free()
	await frames()
