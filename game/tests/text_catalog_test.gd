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
	_check_upstream_saved_text()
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
	probe.add_message("saved_text.challenge.quality_line", "Avis : {finding}.")
	probe.add_message("saved_text.challenge.finding_bitter", "amer")
	probe.add_message("saved_text.order.salt_title", "Sel pour {client}")
	TranslationServer.add_translation(probe)
	TranslationServer.set_locale("fr")
	check(SavedText.display(SavedText.EXACT.find_key("saved_text.recovery.method_titration")) == "Titrage", "Rewritten catalog text reaches stored originals")
	check(SavedText.display(SavedText.challenge_inspection_purpose(7)) == "Inspection #7", "Numbered originals keep their number")
	check(SavedText.display(SavedText.process_purpose("PILOT")) == "Procédé pilote", "Process purpose keeps its scale")
	check(SavedText.display("商人の品質所見: 苦みがある。") == "Avis : amer.", "Rewritten catalog text reaches upstream originals")
	check(SavedText.order("交易都市の塩商組合の塩") == "Sel pour " + _city_client(SavedText.CHALLENGE_CLIENT), "Rewritten catalog text reaches generated order titles")
	TranslationServer.remove_translation(probe)
	TranslationServer.set_locale(previous_locale)


func _t(key: String) -> String:
	return str(TranslationServer.translate(key))


## W3.1: a founding-region client shown with region 1's city name.
func _city_client(original: String) -> String:
	return _t(SavedText.ORDER_CLIENTS[original]).format({"city": _t("planet.city.salt_basin")})


## Originals written by the upstream crates (their src/saved.rs) and data, as
## stored by saves before and after T3, shown in catalog wording.
func _check_upstream_saved_text() -> void:
	# A failed inspection line exactly as chemifacta-challenge writes it.
	var failed := "依頼主検査 #3: 提出質量 0.0005 kg（分解能 0.00001 kg、標準不確かさ 0.000006454972243679029 kg、最大誤差 ±0.000015000000000000002 kg）。NaCl測定質量分率 0.9134（乾燥物基準）（分解能 0.001、標準不確かさ 0.0012, 最大誤差 ±0.002）。判定: 不合格。不合格理由: 提出量不足、NaCl純度不足。"
	check(SavedText.display(failed) == failed, "A near-miss of the inspection template (a comma) stays as stored")
	failed = failed.replace("0.0012, ", "0.0012、")
	var reasons := _t("saved_text.challenge.inspection_reasons").format({"reasons": _t("saved_text.challenge.reason_mass") + _t("saved_text.challenge.reason_separator") + _t("saved_text.challenge.reason_purity").format({"component": "NaCl"})})
	var expected := _t("saved_text.challenge.inspection_summary").format({"attempt": "3", "mass": "0.0005", "mass_resolution": "0.00001", "mass_uncertainty": "0.00000645497", "mass_error": "0.000015", "component": "NaCl", "fraction": "91.3", "fraction_resolution": "0.1", "fraction_uncertainty": "0.1", "fraction_error": "0.2", "result": _t("saved_text.challenge.result_fail"), "reasons": reasons})
	check(SavedText.display(failed) == expected, "Stored inspection line shows the catalog wording with percentages")
	check(not SavedText.display(failed).contains("{"), "Every inspection placeholder is filled")
	var passed := "依頼主検査 #1: 提出質量 0.002 kg（分解能 0.00001 kg、標準不確かさ 0.0000058 kg、最大誤差 ±0.00001 kg）。NaCl測定質量分率 0.985（乾燥物基準）（分解能 0.001、標準不確かさ 0.0012、最大誤差 ±0.002）。判定: 合格。不合格理由: 。"
	var shown := SavedText.display(passed)
	check(shown.ends_with(_t("saved_text.challenge.result_pass") + "。") and shown.contains("98.5%"), "A passed inspection shows no empty reason")
	var notes := SavedText.CHALLENGE_INSPECTION_NOTES + "\n" + passed + "\n商人の品質所見: 苦みがある。\n商人の品質所見: 水に溶かすと濁る。"
	check(SavedText.display_lines(notes) == "\n".join([_t("saved_text.challenge.inspection_notes"), shown, _t("saved_text.challenge.quality_line").format({"finding": _t("saved_text.challenge.finding_bitter")}), _t("saved_text.challenge.quality_line").format({"finding": _t("saved_text.challenge.finding_cloudy")})]), "Inspection notes show every line in catalog wording")
	check(SavedText.display("商人の品質所見: 甘い。") == "商人の品質所見: 甘い。", "An unknown finding stays as stored")
	# Research predictions and evidence rationales.
	check(SavedText.display("等価段の高さ 0.4500 m（±0.0500）") == _t("saved_text.recovery.prediction_hetp").format({"center": "0.4500", "half": "0.0500"}), "Tower prediction shows its catalog wording")
	check(SavedText.display("段効率 0.6000（±0.1000）") == _t("saved_text.recovery.prediction_efficiency").format({"center": "0.6000", "half": "0.1000"}), "Stage-efficiency prediction shows its catalog wording")
	check(SavedText.display(SavedText.FERTILIZER_HCL_GENERATE.format({"temperature": "550"})) == _t("saved_text.fertilizer.hcl_generate").format({"temperature": "550"}), "ACID2c HCl generation method shows its catalog wording")
	check(SavedText.display(SavedText.FERTILIZER_SSP_CURE.format({"days": "14"})) == _t("saved_text.fertilizer.ssp_cure").format({"days": "14"}), "ACID2c superphosphate curing method shows its catalog wording")
	check(SavedText.display(SavedText.FERTILIZER_PHOSPHORUS_ASSAY.format({"mode": "citrate"})) == _t("saved_text.fertilizer.phosphorus_assay").format({"mode": _t("fertilizer_panel.reading.from.citrate")}), "ACID2c phosphorus assay method translates its mode key")
	check(SavedText.display(SavedText.fertilizer_prediction_p2o5(17.0)) == _t("saved_text.fertilizer.prediction_p2o5").format({"value": "17.0"}), "ACID2c P2O5 prediction shows its catalog wording")
	# Ledger descriptions: only on the ledger; a notebook line stays as typed.
	for original: String in SavedText.LEDGER_EXACT:
		check(SavedText.ledger(original) == _t(SavedText.LEDGER_EXACT[original]), "Ledger original maps to its catalog text: " + original)
	check(SavedText.ledger("炭酸ガス") == _t("saved_text.ledger.material_carbon_dioxide") and SavedText.display("炭酸ガス") == "炭酸ガス", "Ledger material names are scoped to the ledger")
	check(SavedText.ledger("輸送") == _t("saved_text.ledger.transport") and SavedText.ledger("NaCl") == "NaCl", "Ledger falls back to shared originals and keeps formulas")
	# Generated orders; orders from data/economy/orders.toml stay as written.
	# W3.1: founding-region clients are shown with the city name (セラン).
	for client: String in SavedText.ORDER_CLIENTS:
		check(SavedText.order(client) == _city_client(client), "Generated client maps to its catalog text: " + client)
		check(SavedText.order(client).begins_with(_t("planet.city.salt_basin")) and SavedText.order(client) == _t("planet.city.salt_basin") + _t(SavedText.ORDER_CLIENTS[client]).format({"city": ""}), "Founding client is shown with the city name: " + client)
		check(SavedText.order(client + "の塩") == _t("saved_text.order.salt_title").format({"client": _city_client(client)}), "Generated salt title shows its catalog wording: " + client)
		check(SavedText.ledger(client + "向けのソーダ灰") == _t("saved_text.order.soda_title").format({"client": _city_client(client)}), "Order reward entry shows the order title wording: " + client)
	var request := "交易都市の塩商組合で使う塩が足りない。120 kgを21日以内に納めてほしい。質は98%以上で頼む。"
	check(SavedText.order(request) == _t("saved_text.order.salt_request").format({"client": _city_client(SavedText.CHALLENGE_CLIENT), "quantity": "120 kg", "deadline": "21", "quality": "98%"}), "Generated request shows its catalog wording")
	# W3.1: the request's quantity is grouped with its unit, the quality a whole percentage.
	var soda := "地域2のガラス工房組合でソーダ灰が不足している。1727 kgを30日以内に用意してほしい。純度は97%以上が必要だ。"
	var port_glass := _t("saved_text.order.client_glass_guild_city").format({"city": _t("planet.city.coastal_port")})
	check(SavedText.order(soda) == _t("saved_text.order.soda_request").format({"client": port_glass, "quantity": "1,727 kg", "deadline": "30", "quality": "97%"}), "Generated soda request: city client, 1,727 kg, 97%")
	check(SavedText.order(request.replace("120 kg", "12 t")) == request.replace("120 kg", "12 t"), "A request whose quantity is not whole kg stays as stored")
	# The salt-lake challenge inspection's notebook method names the same client.
	check(SavedText.display(SavedText.CHALLENGE_INSPECTION_METHOD) == _t("saved_text.challenge.inspection_method").format({"client": _city_client(SavedText.CHALLENGE_CLIENT)}), "Inspection method shows the city client")
	for typed in ["苦みのない塩", "見知らぬ組合の塩", "ガラス用のソーダ灰"]:
		check(SavedText.order(typed) == typed and SavedText.ledger(typed) == typed, "Data order text is shown as written: " + typed)
	# Fingerprinted data note of the salt-lake challenge.
	check(SavedText.display(SavedText.EXACT.find_key("saved_text.challenge.provisional_note")) == _t("saved_text.challenge.provisional_note"), "Salt-lake note shows its catalog wording")
	# FAT1c soap saved-text methods, prediction and rationales.
	check(SavedText.display(SavedText.SOAP_CAUSTICIZE.format({"temperature": 25, "minutes": 60})) == _t("saved_text.soap.causticize").format({"temperature": "25", "minutes": "60"}), "Soap causticize method uses catalog wording")
	check(SavedText.display(SavedText.SOAP_TITRATE.format({"method": "saponification"})) == _t("saved_text.soap.titrate").format({"method": _t("soap_panel.method.saponification")}), "Soap titration method translates method key")
	check(SavedText.display(SavedText.soap_prediction_sv(195.0)) == _t("saved_text.soap.prediction_sv").format({"value": "195.0"}), "Soap SV prediction uses catalog wording")
	check(SavedText.display(SavedText.SOAP_HARDNESS) == _t("saved_text.soap.hardness") and SavedText.display(SavedText.SOAP_RATIONALE_SV) == _t("saved_text.soap.rationale_sv") and SavedText.display(SavedText.SOAP_RATIONALE_HARDNESS) == _t("saved_text.soap.rationale_hardness"), "Soap exact methods and rationales translate")
	# ELEC1c electricity saved-text methods, prediction and rationales.
	check(SavedText.display(SavedText.ELEC_EMF) == _t("saved_text.elec.emf") and SavedText.display(SavedText.ELEC_DISCHARGE) == _t("saved_text.elec.discharge") and SavedText.display(SavedText.ELEC_WEIGH) == _t("saved_text.elec.weigh") and SavedText.display(SavedText.ELEC_GAS_VOLUME) == _t("saved_text.elec.gas_volume"), "Elec exact methods and rationales translate")
	check(SavedText.display(SavedText.ELEC_ELECTROLYSIS.format({"source": "battery"})) == _t("saved_text.elec.electrolysis").format({"source": _t("elec_panel.tab.battery")}) and SavedText.display(SavedText.ELEC_ELECTROLYSIS.format({"source": "supply"})) == _t("saved_text.elec.electrolysis").format({"source": _t("elec_panel.source.supply")}), "Elec electrolysis method translates source key")
	check(SavedText.display(SavedText.elec_prediction_emf(1.10)) == _t("saved_text.elec.prediction_emf").format({"value": "1.10"}), "Elec EMF prediction uses catalog wording")
	check(SavedText.panel_name("elec") == _t("elec_panel.title") and SavedText.action_name("calibrate") == _t("elec_panel.calibrate"), "Elec work panel and calibration action translate")
	# ORG1e organic saved-text methods and the stage prediction.
	check(SavedText.display(SavedText.ORGANIC_TAR.format({"still": "column"})) == _t("saved_text.organic.tar").format({"still": _t("organic_panel.still.column")}) and SavedText.display(SavedText.ORGANIC_SPIRIT) == _t("saved_text.organic.spirit"), "Organic fractionation methods translate")
	check(SavedText.display(SavedText.ORGANIC_STAGES) == _t("saved_text.organic.stages") and SavedText.display(SavedText.ORGANIC_GRAVITY) == _t("saved_text.organic.gravity"), "Organic calibration and gravity originals translate")
	check(SavedText.display(SavedText.organic_prediction_stages(3.0)) == _t("saved_text.organic.prediction_stages").format({"value": "3.0"}), "Organic stage prediction uses catalog wording")
	# ELEC2c salt electrolysis saved-text methods and the efficiency prediction.
	check(SavedText.display(SavedText.SALT_ELECTROLYSIS.format({"anode": "magnetite"})) == _t("saved_text.salt.electrolysis").format({"anode": _t("salt_panel.anode.magnetite")}) and SavedText.display(SavedText.SALT_GAS) == _t("saved_text.salt.gas"), "Salt run and gas methods translate")
	check(not SavedText.SALT_ELECTROLYSIS.contains(" ") and not _t("saved_text.salt.electrolysis").contains(" "), "The salt run method has no space before the anode word")
	check(SavedText.display(SavedText.SALT_CATHOLYTE) == _t("saved_text.salt.catholyte") and SavedText.display(SavedText.SALT_BLEACH) == _t("saved_text.salt.bleach") and SavedText.display(SavedText.SALT_CHLORINE) == _t("saved_text.salt.chlorine"), "Salt analysis originals translate")
	check(SavedText.display(SavedText.salt_prediction_efficiency(74.0)) == _t("saved_text.salt.prediction_efficiency").format({"value": "74.0"}), "Salt efficiency prediction uses catalog wording")
	check(SavedText.panel_name("chlor-alkali") == _t("elec_panel.title") and SavedText.action_name("salt_titrate") == _t("salt_panel.titrate") and SavedText.action_name("salt_run") == _t("salt_panel.run"), "The salt tab's work is named for the electricity screen")
	check(SavedText.panel_name("organic") == _t("organic_panel.title") and SavedText.action_name("organic_distill") == _t("organic_panel.distill") and SavedText.action_name("organic_stages") == _t("organic_panel.calculate_stages"), "Organic work panel and actions translate")
	# ORG1d-2 dyeing methods and rationales; the keys the research stores.
	check(SavedText.display(SavedText.DYEING_DYE.format({"fibre": "cotton", "mordant": "none", "dyestuff": "alizarin_paste"})) == _t("saved_text.dyeing.dye").format({"fibre": _t("dyeing_panel.fibre.cotton"), "mordant": _t("dyeing_panel.mordant.none"), "dyestuff": _t("dyeing_panel.name.alizarin_paste")}), "Dyeing method translates its fibre, mordant and dyestuff")
	var tests: PackedStringArray = ["washing", "rubbing"]
	var shown_tests: PackedStringArray = [_t("dyeing_panel.test.washing"), _t("dyeing_panel.test.rubbing")]
	check(SavedText.display(SavedText.DYEING_TEST.format({"tests": SavedText.DYEING_TEST_SEPARATOR.join(tests)})) == _t("saved_text.dyeing.test").format({"tests": SavedText.DYEING_TEST_SEPARATOR.join(shown_tests)}), "Fastness method translates each test")
	check(SavedText.display(SavedText.DYEING_TEST.format({"tests": "boiling"})) == SavedText.DYEING_TEST.format({"tests": "boiling"}), "An unknown test stays as stored")
	check(SavedText.display(SavedText.DYEING_RATIONALE_DYE) == _t("saved_text.dyeing.rationale_dye") and SavedText.display(SavedText.DYEING_RATIONALE_TEST) == _t("saved_text.dyeing.rationale_test"), "Dyeing rationales translate")
	check(SavedText.panel_name("dyeing") == _t("organic_panel.title") and SavedText.action_name("dyeing_dye") == _t("dyeing_panel.op.dye") and SavedText.action_name("dyeing_mordant") == _t("dyeing_panel.work.mordant") and SavedText.action_name("dyeing_soap") == _t("dyeing_panel.work.soap") and SavedText.action_name("dyeing_test") == _t("dyeing_panel.section.test"), "The dyeing tab's work is named for the organic screen")
	check(SavedText.display(SavedText.WORK_PANEL_NAME.format({"panel": "dyeing", "action": "dyeing_observe"})) == _t("research_work.job.panel_name") % [_t("organic_panel.title"), _t("dyeing_panel.work.observe")], "A dyeing work's generic record name translates")
	# tools/check-ui-text.py checks that the mapped note equals the data file.


func check(condition: bool, message: String) -> void:
	if not condition:
		failed = true
		printerr("FAIL: " + message)
