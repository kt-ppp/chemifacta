extends SceneTree
## Check import fidelity, Japanese fallback and lazy shared labels.

const SavedText = preload("res://scripts/saved_text.gd")
var failed := false


var previous_locale := ""


func _initialize() -> void:
	var previous := TranslationServer.get_locale()
	previous_locale = previous
	var source := FileAccess.open("res://text/ja.csv", FileAccess.READ)
	if source == null:
		printerr("FAIL: UI text catalog cannot be read")
		quit(1)
		return
	check(source.get_csv_line() == PackedStringArray(["keys", "ja"]), "Godot translation CSV header")
	var rows: Array[PackedStringArray] = []
	while not source.eof_reached():
		var row := source.get_csv_line()
		if row == PackedStringArray([""]):
			continue
		check(row.size() == 2, "CSV row has exactly two fields")
		if row.size() == 2:
			rows.append(row)
	check(not rows.is_empty(), "Catalog contains messages")
	# A non-Japanese OS must still show the existing Japanese UI via fallback.
	for locale in ["ja", "en"]:
		TranslationServer.set_locale(locale)
		for row: PackedStringArray in rows:
			check(str(TranslationServer.translate(row[0])) == row[1], "Imported text retains all whitespace and placeholders: " + row[0] + " / " + locale)
	# Shared label tables must resolve after locale changes instead of caching
	# the initial language when the script first loads.
	var probe := Translation.new()
	probe.set_locale("fr")
	probe.add_message("contactor_picker.labels.labels", "Catalog locale probe")
	TranslationServer.add_translation(probe)
	TranslationServer.set_locale("fr")
	# Loaded at run time: the picker's dependencies use autoloads, which are not
	# registered yet when this SceneTree script itself is compiled.
	var picker: GDScript = load("res://scripts/contactor_picker.gd")
	check(picker.LABELS[0] == "Catalog locale probe", "Shared labels follow the selected locale")
	TranslationServer.remove_translation(probe)
	TranslationServer.set_locale(previous)
	_check_saved_text()
	if not failed:
		print("T1 TEXT PASS: " + str(rows.size()) + " messages, import fidelity, fallback and locale changes")
	quit(1 if failed else 0)


## Save data keeps generated originals; screens show the catalog wording.
func _check_saved_text() -> void:
	for original: String in SavedText.EXACT:
		var key: String = SavedText.EXACT[original]
		check(SavedText.display(original) == str(TranslationServer.translate(key)), "Saved original maps to its catalog text: " + key)
	for attempt in [1, 12]:
		for entry: Array in [[SavedText.challenge_inspection_purpose(attempt), "saved_text.challenge.inspection_purpose"], [SavedText.challenge_procedure_purpose(attempt), "saved_text.challenge.procedure_purpose"], [SavedText.challenge_procedure_title(attempt), "saved_text.challenge.procedure_title"]]:
			check(SavedText.display(entry[0]) == str(TranslationServer.translate(entry[1])) % attempt, "Numbered saved text shows its catalog text: " + str(entry[0]))
	# The stored scale code (LAB/PILOT/INDUSTRY) is shown by its screen name.
	for scale: String in SavedText.Conditions.SCALES:
		var shown := SavedText.display(SavedText.process_purpose(scale))
		check(shown == str(TranslationServer.translate("saved_text.process.purpose")) % str(TranslationServer.translate(SavedText.Conditions.SCALE_KEYS[scale])), "Process purpose shows its catalog text and scale name: " + scale)
		check(not shown.contains(scale), "Process purpose hides the scale code: " + scale)
	var notes := SavedText.PROCESS_NOTES + "\n" + SavedText.PROCESS_ESTIMATE_NOTE + "\n{\"layout\":1}"
	check(SavedText.display_lines(notes) == str(TranslationServer.translate("saved_text.process.notes")) + "\n" + str(TranslationServer.translate("saved_text.process.estimate_note")) + "\n{\"layout\":1}", "Generated note lines show catalog text, JSON untouched")
	# Player-typed text is never rewritten, including near-misses of the patterns.
	for typed in ["", "自由な目的", SavedText.CHALLENGE_INSPECTION_PURPOSE, SavedText.CHALLENGE_INSPECTION_PURPOSE + "x", SavedText.PROCESS_PURPOSE_PREFIX + SavedText.PROCESS_PURPOSE_SUFFIX]:
		check(SavedText.display(typed) == typed, "Player text is shown as typed: " + typed)
	var probe := Translation.new()
	probe.set_locale("fr")
	probe.add_message("saved_text.recovery.method_titration", "Titrage")
	probe.add_message("saved_text.challenge.inspection_purpose", "Inspection #%d")
	probe.add_message("saved_text.process.purpose", "Procédé %s")
	probe.add_message("process_conditions.scale_name.pilot", "pilote")
	TranslationServer.add_translation(probe)
	TranslationServer.set_locale("fr")
	check(SavedText.display(SavedText.EXACT.find_key("saved_text.recovery.method_titration")) == "Titrage", "Rewritten catalog text reaches stored originals")
	check(SavedText.display(SavedText.challenge_inspection_purpose(7)) == "Inspection #7", "Numbered originals keep their number")
	check(SavedText.display(SavedText.process_purpose("PILOT")) == "Procédé pilote", "Process purpose keeps its scale")
	TranslationServer.remove_translation(probe)
	TranslationServer.set_locale(previous_locale)


func check(condition: bool, message: String) -> void:
	if not condition:
		failed = true
		printerr("FAIL: " + message)
