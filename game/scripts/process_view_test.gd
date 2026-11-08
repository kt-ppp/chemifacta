extends SceneTree
var failures := 0
var checks := 0
var view: Control

func _initialize() -> void:
	call_deferred("run")

func check(ok: bool, text: String) -> void:
	checks += 1
	if not ok:
		failures += 1
		printerr("FAIL: M9 VIEW " + text)

func settle() -> void:
	for index in range(10):
		await process_frame

func wait_for_calculation() -> void:
	var deadline := Time.get_ticks_msec() + 45000
	await process_frame
	while view.runner != null and Time.get_ticks_msec() < deadline:
		await create_timer(0.01).timeout
	check(view.runner == null,"calculation returns within test deadline")
	await settle()

func run() -> void:
	root.size = Vector2i(1280,720)
	root.get_node("FacilityWorkspace").data = null
	view = load("res://scenes/facility.tscn").instantiate()
	root.add_child(view)
	await wait_for_calculation()
	check(view.data.layout.units.size() == 11,"default uses real standard facility")
	check(view.data.results.get("source") == "simulation","default is real calculation")
	if view.data.process_report.is_empty():
		check(false,"calculation error " + view.status.text)
		quit(1)
		return
	check(view.metrics.text.contains(str(TranslationServer.translate("facility.render_metrics.metrics_text")).substr(14, 8)) and view.metrics.text.contains(str(TranslationServer.translate("facility.render_metrics.text_7")).substr(0, 5)),"visible quality and balances")
	check(view.metrics.get_global_rect().end.y <= 720.1 and view.metrics.size.x > 600,"metrics fit desktop")
	check(not view.record_button.disabled,"solved result recordable")
	view.select_unit("u11")
	await settle()
	var spin: SpinBox = view.find_child("Process_purge_fraction",true,false)
	check(spin != null,"purge operating control")
	var before: Dictionary = view.data.process_report.snapshot.metrics.duplicate(true)
	spin.value = 0.8
	check(view.data.results.is_empty() and view.record_button.disabled,"control invalidates stale render and notebook")
	view.find_child("CalculateProcess",true,false).pressed.emit()
	check(view.runner != null and view.calculate_button.disabled,"calculation button starts background worker")
	view.set_overlay("flow")
	await wait_for_calculation()
	var after: Dictionary = view.data.process_report.snapshot.metrics
	check(after.purity > before.purity and after.recovery < before.recovery,"UI operation changes actual quality/yield")
	for mode: String in ["flow","temperature","energy"]:
		view.set_overlay(mode)
		check(view.data.overlay == mode and view.data.results.streams.size() == 11,"solved overlay " + mode)
	view.select_unit("u9")
	check(view.find_child("Process_wash_water_kg_h",true,false) != null,"wash-water control")
	view.select_unit("u6")
	for name: String in ["Process_area_m2","Process_fuel_kg_h","ProcessFuel","ProcessScale"]:
		check(view.find_child(name,true,false) != null,"evaporator control " + name)
	view.show_balances()
	check(not view.find_children("*","AcceptDialog",true,false).is_empty(),"balance report dialog")
	var ws := root.get_node("NotebookWorkspace")
	ws.start_free()
	view.record_process()
	check(ws.notebook.get_state().records.size() == 1,"record button uses live calculation")
	# Stale asynchronous output must never overwrite newer settings.
	view.calculate_process()
	view.data.set_condition("u11","purge_fraction",0.6)
	await wait_for_calculation()
	check(view.data.results.is_empty() and view.status.text.contains(str(TranslationServer.translate("facility.process.status_text")).substr(4, 6)),"late result discarded when inputs changed")
	print("M9 VIEW PASS %d checks" % checks if failures == 0 else "FAIL: M9 VIEW %d" % failures)
	quit(0 if failures == 0 else 1)
