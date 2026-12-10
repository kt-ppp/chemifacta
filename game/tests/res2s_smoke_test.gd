extends "res://tests/fix9s_smoke_test.gd"
## RES2 (docs/process/RES2.md): a land sample taken in another region reaches the
## central laboratory's bench. Region 3 has no research station: its sample travels with the
## analysis and is on the bench's list once it has arrived. Region 6 has one: the sample waits
## there, is sent by hand (days and freight), and can be taken in only after it has arrived.


func run() -> void:
	root.size = Vector2i(1280, 720)
	sandbox = root.get_node("SandboxWorkspace")
	workspace = root.get_node("NotebookWorkspace")
	regions = root.get_node("RegionWorkspace")
	PanelWork = load("res://scripts/research_panel_work.gd")
	check(sandbox.start_new().get("ok", false), "RES2 new sandbox")
	for loan in ["long", "medium", "small", "large"]:
		check(sandbox.borrow_loan(loan).get("ok", false), "RES2 loan " + loan)
	sandbox.background_compute = false
	sandbox.research_time = false
	if not ok(W3.survey_parties(sandbox, [PLATEAU]), "RES2 survey parties"): finish(); return
	check(W3.finish_expeditions(sandbox, [HILLS, PLATEAU]), "RES2 expeditions arrived")
	check(sandbox.establish_base(HILLS, "factory_site").get("ok", false), "RES2 base in region 3")
	check(sandbox.establish_base(PLATEAU, "research_station").get("ok", false), "RES2 research station in region 6")
	var facility: Node = root.get_node("FacilityWorkspace")
	if facility.ensure_data().layout.units.is_empty():
		facility.data = load("res://scripts/facility_data.gd").new()
		facility.data.set_scale("LAB")
	await travelling_sample("dry-cell", HILLS, PYROLUSITE, "OpenElectro", "ElecPanel", "TabDryCell")
	await station_sample("nickel", PLATEAU, MILLERITE, "OpenChemistry", "ChemPanel", "TabNickel")
	# RES2b: the metallurgy, ceramics and fertilizer benches (sample 2, 3, 4 of region 6).
	await panel_cycle("OpenMetallurgy", "MetallurgyPanel", 2)
	await panel_cycle("OpenCeramics", "CeramicsPanel", 3)
	await panel_cycle("OpenFertilizer", "FertilizerPanel", 4)
	await notebook_record()
	finish()


func finish() -> void:
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	if failures == 0: print("RES2S PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)


## The remote sample list of the bench: [{text, place}] (place from the item's value).
func remote_items(view: Control) -> Array:
	var control: OptionButton = view.find_child("AdvRemoteSurvey", true, false)
	var out := []
	if control != null:
		for index in control.item_count: out.append([control.get_item_text(index), str(control.get_item_metadata(index).place)])
	return out


func bench_lots(view: Control, material_tag: String) -> Array:
	var lots: Array = view._bench().get("lots", [])
	return lots.filter(func(lot: Dictionary): return str(lot.tag) == material_tag)


func travelling_sample(key: String, number: int, at: Vector2, entry: String, panel_name: String, tab: String) -> void:
	var tag := "RES2 " + key
	check(regions.set_region(number).get("ok", false), tag + " show region %d" % number)
	var survey: Dictionary = regions.survey(at)
	if not ok(survey.get("ok", false), tag + " survey " + JSON.stringify(survey)): return
	var due := int(survey.due_day)
	var taken := int(sandbox.state().day)
	check(due - taken > 2, tag + " the sample travels with its analysis: %d days" % (due - taken))
	var view := await open_bench(entry, panel_name, tab)
	if view == null: return
	check(remote_items(view).is_empty(), tag + " nothing on the list before the report")
	check(W2.advance_until(sandbox, due + 1), tag + " the report arrives")
	view = await open_bench(entry, panel_name, tab)
	if view == null: return
	var items := remote_items(view)
	if not ok(items.size() == 1 and items[0][1] == "center", tag + " the sample is listed as arrived: " + str(items)): return
	var take: Button = view.find_child("AdvReceiveRemote", true, false)
	var ship: Button = view.find_child("AdvShipRemote", true, false)
	check(take != null and not take.disabled and ship != null and ship.disabled, tag + " it can be taken in, not sent")
	var before: String = view.session.export_json()
	var response: Dictionary = view.receive_remote()
	check(response.get("ok", false), tag + " the bench takes the sample in " + JSON.stringify(response.get("error", {})))
	var held := bench_lots(view, "field")
	check(held.size() == 1 and absf(float(held[0].kg) - 1.0) < 0.001, tag + " the bench holds the 1 kg: " + JSON.stringify(held))
	check(view.session.export_json() != before, tag + " the bench's record changed")
	view = await open_bench(entry, panel_name, tab)
	check(remote_items(view).is_empty(), tag + " the sample is gone from the list (once only)")
	var again: Dictionary = view.session.receive_remote_sample(sandbox.session, number, 1)
	check(not again.get("ok", false) and str(again.error.code) == "already_received", tag + " taking it twice is refused: " + JSON.stringify(again))
	var audit: Dictionary = sandbox.planet_audit()
	check(audit.get("ok", false), tag + " the planet's books balance")


func station_sample(key: String, number: int, at: Vector2, entry: String, panel_name: String, tab: String) -> void:
	var tag := "RES2 " + key
	check(regions.set_region(number).get("ok", false), tag + " show region %d" % number)
	check(int(regions.region_info(number).analysis_days) == 2, tag + " the station makes it 2 days: " + JSON.stringify(regions.region_info(number)))
	var survey: Dictionary = regions.survey(at)
	if not ok(survey.get("ok", false), tag + " survey " + JSON.stringify(survey)): return
	check(int(survey.due_day) - (int(sandbox.state().day) - 1) == 2, tag + " the station reports in 2 days: due %s, today %s (the state counts days from 1)" % [str(survey.due_day), str(sandbox.state().day)])
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), tag + " the report arrives")
	var view := await open_bench(entry, panel_name, tab)
	if view == null: return
	var items := remote_items(view)
	if not ok(items.size() == 1 and items[0][1] == "station", tag + " the sample waits at the station: " + str(items)): return
	var take: Button = view.find_child("AdvReceiveRemote", true, false)
	var ship: Button = view.find_child("AdvShipRemote", true, false)
	check(take.disabled and not ship.disabled, tag + " it can be sent, not taken in")
	check(ship.text != tr("adv_panel.remote.ship") and ship.text.contains(str(int(sandbox.session.quote_sample_shipment(number).days))), tag + " the button shows days and freight: " + ship.text)
	var early: Dictionary = view.session.receive_remote_sample(sandbox.session, number, 1)
	check(not early.get("ok", false) and str(early.error.code) == "at_station", tag + " taking it in at the station is refused: " + JSON.stringify(early))
	var silver_before := int(sandbox.state().silver) if sandbox.state().has("silver") else -1
	var sent: Dictionary = view.ship_remote()
	if not ok(sent.get("ok", false), tag + " the sample is sent " + JSON.stringify(sent)): return
	check(int(sent.days) > 2 and int(sent.silver) >= 1, tag + " it takes days and costs freight: %d days, %d silver" % [int(sent.days), int(sent.silver)])
	check(int(sandbox.state().day) - 1 + int(sent.days) == int(sent.arrive_day), tag + " it arrives after the route's days: %s" % JSON.stringify(sent))
	if silver_before >= 0: check(int(sandbox.state().silver) == silver_before - int(sent.silver), tag + " the freight was paid")
	var resend: Dictionary = sandbox.session.ship_remote_sample(number, 1)
	check(not resend.get("ok", false) and str(resend.error.code) == "not_at_station", tag + " it cannot be sent twice")
	view = await open_bench(entry, panel_name, tab)
	items = remote_items(view)
	check(items.size() == 1 and items[0][1] == "transit", tag + " it is on the road: " + str(items))
	var road: Dictionary = view.session.receive_remote_sample(sandbox.session, number, 1)
	check(not road.get("ok", false) and str(road.error.code) == "in_transit", tag + " taking it in on the road is refused")
	check(W2.advance_until(sandbox, int(sent.arrive_day) + 1), tag + " the sample arrives")
	view = await open_bench(entry, panel_name, tab)
	items = remote_items(view)
	if not ok(items.size() == 1 and items[0][1] == "center", tag + " it is at the laboratory: " + str(items)): return
	var response: Dictionary = view.receive_remote()
	check(response.get("ok", false), tag + " the bench takes it in " + JSON.stringify(response.get("error", {})))
	var held := bench_lots(view, "field")
	check(held.size() == 1 and absf(float(held[0].kg) - 1.0) < 0.001, tag + " the bench holds the 1 kg: " + JSON.stringify(held))
	var audit: Dictionary = sandbox.planet_audit()
	check(audit.get("ok", false), tag + " the planet's books balance")


## The row of the panel's source list that shows the remote sample: {item, select (Callable)}.
func remote_row(panel: Control) -> Dictionary:
	var rows: Array = []
	match panel.name:
		"MetallurgyPanel": rows = [{"sources": panel.sources, "items": panel._sources}]
		"CeramicsPanel": rows = panel._rows_of(panel.side)
		"FertilizerPanel": rows = panel._active_source_rows()
	for row: Dictionary in rows:
		for index in row.items.size():
			if str(row.items[index].get("kind", "")) == "remote":
				row.sources.select(index)
				if panel.name == "MetallurgyPanel": panel._render_source()
				else: panel._source_chosen()
				return row.items[index]
	return {}


func open_panel(entry: String, panel_name: String) -> Control:
	await navigate("lab_bench")
	check(BenchMenu.choose(current_scene, entry), "RES2b %s opens from the menu" % entry)
	await frames()
	var panel: Control = current_scene.find_child(panel_name, true, false)
	ok(panel != null, "RES2b %s is there" % panel_name)
	if panel != null and panel_name == "FertilizerPanel":
		panel.select_tab("superphosphate")
		await frames()
	return panel


func shown(panel: Control, node_name: String) -> Button:
	var button := panel.find_child(node_name, true, false) as Button
	return button if button != null and button.is_visible_in_tree() else null


func panel_cycle(entry: String, panel_name: String, id: int) -> void:
	var tag := "RES2b " + entry
	check(regions.set_region(PLATEAU).get("ok", false), tag + " show region 6")
	var survey: Dictionary = regions.survey(MILLERITE)
	if not ok(survey.get("ok", false), tag + " survey " + JSON.stringify(survey)): return
	check(W2.advance_until(sandbox, int(survey.due_day) + 1), tag + " the report arrives")
	var panel := await open_panel(entry, panel_name)
	if panel == null: return
	var item := remote_row(panel)
	if not ok(not item.is_empty() and item.place == "station" and int(item.survey_id) == id, tag + " the sample waits at the station: " + JSON.stringify(item)): return
	check(str(item.label).contains(tr("adv_panel.remote.place.station")) and not str(item.label).contains("%"), tag + " the list names the place: " + str(item.label))
	var send := shown(panel, "ShipRemoteSample")
	check(send != null and send.text.contains(str(int(sandbox.session.quote_sample_shipment(PLATEAU).days))) and send.text.contains(tr("adv_panel.remote.ship").left(4)), tag + " the send button shows days and freight: " + (send.text if send != null else "none"))
	check(shown(panel, "ReceiveSurveySample") != null or shown(panel, "ReceiveSurvey") != null, tag + " the take-in button is there")
	var early: Dictionary = panel.receive()
	check(not early.get("ok", false) and panel.status.text == tr("adv_panel.refusal.at_station"), tag + " taking it in at the station is refused in words: " + panel.status.text)
	var silver := int(sandbox.state().silver) if sandbox.state().has("silver") else -1
	var sent: Dictionary = panel.ship()
	if not ok(sent.get("ok", false), tag + " the sample is sent " + JSON.stringify(sent)): return
	if silver >= 0: check(int(sandbox.state().silver) == silver - int(sent.silver), tag + " the freight was paid")
	if panel_name == "FertilizerPanel": panel.refresh()
	item = remote_row(panel)
	check(item.get("place", "") == "transit" and shown(panel, "ShipRemoteSample") == null, tag + " on the road: no more sending: " + JSON.stringify(item))
	var road: Dictionary = panel.receive()
	check(not road.get("ok", false) and panel.status.text == tr("adv_panel.refusal.in_transit"), tag + " taking it in on the road is refused in words: " + panel.status.text)
	check(W2.advance_until(sandbox, int(sent.arrive_day) + 1), tag + " the sample arrives")
	panel = await open_panel(entry, panel_name)
	item = remote_row(panel)
	if not ok(item.get("place", "") == "center", tag + " at the laboratory: " + JSON.stringify(item)): return
	var taken: Dictionary = panel.receive()
	check(taken.get("ok", false) and not str(taken.get("lot", "")).is_empty(), tag + " the bench takes it in " + JSON.stringify(taken.get("error", {})))
	var left := (sandbox.session.remote_bench_samples().samples as Array).filter(func(sample: Dictionary): return int(sample.id) == id)
	check(left.is_empty(), tag + " the sample is gone from the list")
	check(sandbox.planet_audit().get("ok", false), tag + " the planet's books balance")


## The notebook's 現地の記録 of region 6 shows the days and the freight of the samples that went.
func notebook_record() -> void:
	var trips: Array = sandbox.remote_sample_trips().filter(func(trip: Dictionary): return int(trip.region) == PLATEAU)
	check(trips.size() == 4, "RES2b four journeys in region 6: " + JSON.stringify(trips))
	var records: Array = sandbox.field_records()
	var number := 0
	for record: Dictionary in records:
		if int(record.region) == PLATEAU: number = int(record.number)
	await navigate("research_notebook")
	await frames()
	var view: Control = current_scene
	var entry := view.find_child("FieldRecord_%d" % number, true, false) as Button
	if not ok(entry != null, "RES2b the field record of region 6"): return
	entry.pressed.emit()
	for index in range(2): await process_frame
	var text := visible_text(view)
	for trip: Dictionary in trips:
		var node := view.find_child("SampleTrip_%d_%d" % [PLATEAU, int(trip.id)], true, false) as Label
		check(node != null, "RES2b the journey of sample %d is in the record" % int(trip.id))
		if int(trip.id) >= 2:
			for line in [tr("research_notebook.field_record.sent") % int(trip.sent_day), tr("research_notebook.field_record.arrived") % int(trip.arrive_day), tr("research_notebook.field_record.received") % int(trip.received_day), tr("research_notebook.field_record.freight") % str(int(trip.silver))]:
				check(text.contains(line), "RES2b the record says: " + line)
	check(not text.contains("research_notebook.field_record") and not text.contains("%d"), "RES2b no key or placeholder on the screen")


func visible_text(node: Node) -> String:
	var text := ""
	if node is CanvasItem and not (node as CanvasItem).visible: return ""
	if node is Label: text += (node as Label).text + "\n"
	elif node is Button: text += (node as Button).text + "\n"
	for child in node.get_children(): text += visible_text(child)
	return text
