extends SceneTree
## TXT4 / TXT5 (docs/design/txt2-small-fixes.md, 「TXT4・TXT5 をまとめて直す」):
## temperatures in ℃, 「検出されず」 for a reading below twice its uncertainty
## (display only) and a comparison that names its points by place. (The map
## labels and the works column are left to the last design polish.)
## The fuel grouping is checked by the Rust tests (`lead_works`, `copper_works`).
var Notebook: GDScript
var Elec: GDScript
const Uncertainty = preload("res://scripts/uncertainty_text.gd")
var checks := 0
var failures := 0


func _initialize() -> void:
	run.call_deferred()


func check(value: bool, message: String) -> bool:
	checks += 1
	if not value:
		failures += 1
		push_error("FAIL: TXT45 " + message)
		print("FAIL: TXT45 " + message)
	return value


func reading(unit: String, value: float, uncertainty: float, resolution: float = 0.001) -> Dictionary:
	return {"instrument": "x", "unit": unit, "value": value, "standard_uncertainty": uncertainty, "resolution": resolution, "maximum_error": uncertainty * 2.0}


func rule_flow() -> void:
	check(Uncertainty.is_below(0.0, 645.5) and Uncertainty.is_below(-0.002, 0.0017), "a value under 2u is below")
	check(not Uncertainty.is_below(0.004, 0.0017) and not Uncertainty.is_below(5.0, 0.0), "2u or more, or no uncertainty, is shown")
	check(Uncertainty.not_detected(645.5, "J") == tr("uncertainty_text.not_detected") % "1291 J", "heat: " + Uncertainty.not_detected(645.5, "J"))
	check(Uncertainty.not_detected(0.0017, "%") == tr("uncertainty_text.not_detected") % "0.0034 %", "percent: " + Uncertainty.not_detected(0.0017, "%"))
	# The generic reading (heat): not detected; and a real heat is a number.
	check(Notebook.quantity_text(reading("Joule", 0.0, 645.5, 1.0)) == tr("uncertainty_text.not_detected") % "1291 J", "a zero heat reading is not detected")
	check(Notebook.quantity_text(reading("Joule", 5000.0, 645.5, 1.0)).begins_with("5000"), "a real heat reading is a number")
	# Temperatures: ℃, with the offset, never K.
	var temperature: String = Notebook.quantity_text(reading("Kelvin", 315.1, 0.06, 0.1))
	check(temperature.ends_with("℃") and temperature.begins_with("42.0"), "a temperature in ℃: " + temperature)
	check(not temperature.contains(" K"), "no kelvin")
	# An analysis line: the nickel of MET2S-2.1 (a fraction of -0.002 % ± 0.0017 %).
	var nickel: String = tr("elec_panel.copper.fire.nickel").get_slice(" %s", 0)
	var fraction := reading("Fraction", -0.00002, 0.000017)
	var line: String = Elec._assay_text(tr("elec_panel.copper.fire.nickel"), fraction, 100.0, 3, "%")
	check(line == nickel + " " + tr("uncertainty_text.not_detected") % "0.0034 %", "nickel: " + line)
	var real: String = Elec._assay_text(tr("elec_panel.copper.fire.nickel"), reading("Fraction", 0.0123, 0.00002), 100.0, 3, "%")
	check(real.begins_with(nickel + " 1.230 ±"), "a nickel above the limit: " + real)
	check(not line.contains("-"), "no negative amount")
	# The record keeps the value (display only).
	var kept := fraction.duplicate()
	Notebook.quantity_text(kept)
	check(is_equal_approx(float(kept.value), -0.00002), "the notebook's value is untouched")


func place_flow() -> void:
	var study: GDScript = load("res://scripts/location_study.gd")
	var view: Control = study.new()
	var text: String = view._place_text({"x_m": 13000.0, "z_m": 27500.0})
	check(text == tr("location_study.construction_text.coordinates") % [13.0, 27.5], "a comparison names the place: " + text)
	for key in ["location_study.render_comparison.comparison_text_2", "location_study.dyestuff.comparison"]:
		check(not tr(key).contains("#"), key + " has no candidate number")
	view.free()


## The fixed lines as the screens show them (a plain panel; the screens' own
## readings are covered by the ferm13, met2s2 and met3s captures).
func shot_flow(output: String) -> void:
	var panel := PanelContainer.new()
	panel.theme = load("res://themes/instrument.tres")
	panel.size = Vector2(760, 300)
	root.add_child(panel)
	var column := VBoxContainer.new()
	panel.add_child(column)
	var lines: Array[String] = []
	lines.append(Notebook.quantity_text(reading("Kelvin", 315.1, 0.06, 0.1)))
	lines.append(Notebook.quantity_text(reading("Joule", 0.0, 645.5, 1.0)))
	var nickel: String = tr("elec_panel.copper.fire.nickel")
	lines.append(Elec._assay_text(nickel, reading("Fraction", -0.00002, 0.000017), 100.0, 3, "%"))
	lines.append(Elec._assay_text(nickel, reading("Fraction", 0.0123, 0.00002), 100.0, 3, "%"))
	var place: String = tr("location_study.construction_text.coordinates")
	lines.append(tr("location_study.render_comparison.comparison_text_2") % [place % [20.0, 30.0], place % [22.5, 30.0], "A", "B", "6,414", "6,300", "-114"])
	for line in lines:
		var label := Label.new()
		label.text = line
		column.add_child(label)
	await process_frame
	await process_frame
	if DisplayServer.get_name() == "headless": return
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(output.path_join("txt45-readings.png"))


func run() -> void:
	TranslationServer.set_locale("ja")
	Notebook = load("res://scripts/research_notebook.gd")
	Elec = load("res://scripts/elec_panel.gd")
	root.size = Vector2i(1280, 720)
	rule_flow()
	place_flow()
	var args := OS.get_cmdline_user_args()
	if not args.is_empty():
		DirAccess.make_dir_recursive_absolute(args[0])
		await shot_flow(args[0])
	print("CHECKER TXT45 checks=%d failures=%d" % [checks, failures])
	if failures == 0:
		print("TXT45 PASS / %d checks" % checks)
	quit(0 if failures == 0 else 1)
