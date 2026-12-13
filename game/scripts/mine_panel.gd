extends VBoxContainer
## MINE1b 「採掘所」 (docs/design/mines.md 「画面」): the right-hand section of
## the 資源の調査 map mode for the found deposit at the selected point. Before a
## mine: the description, 「採掘所を建てる」, the daily rate, the estimate, 「建設する」
## and 「やめる」. After: the state and why it stopped, the rate (changeable),
## the ore dug so far, 「休止」・「再開」 and 「撤去」. Every command acts on the shown
## region (`RegionWorkspace.region`); the native planet keeps the rules and
## returns numbers and codes, this panel builds the sentences from the catalog.
const View = preload("res://scripts/research_notebook.gd")
const Map = preload("res://scripts/region_map.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## Daily rate bounds of the input (t/day; the native session holds the rule).
const RATE_MIN := 0.1
const RATE_MAX := 500.0
const RATE_DEFAULT := 1.0
## Cargo code of the bridge -> the catalog's item name (the warehouse items).
const ITEM_KEYS := {"limestone": "RUST_REGIONAL_MATERIAL_LIMESTONE", "coal": "RUST_REGIONAL_MATERIAL_CARBON",
	"sulfur": "RUST_REGIONAL_MATERIAL_SULFUR", "pyrite": "sulfuric_panel.source_pyrite",
	"sodium_nitrate": "regional_inventory.nitre", "sulfuric_acid": "RUST_REGIONAL_MATERIAL_ACID",
	"salt": "RUST_REGIONAL_MATERIAL_SALT", "soda_ash": "RUST_REGIONAL_MATERIAL_SODA", "ammonia_pressure": "RUST_REGIONAL_MATERIAL_AMMONIA",
	"carbon_dioxide": "RUST_REGIONAL_MATERIAL_CO2", "water": "RUST_REGIONAL_MATERIAL_WATER",
	"brine": "RUST_REGIONAL_MATERIAL_BRINE",
	# MET1c: the pyrites cinder a lead-chamber works keeps (「焼鉱」).
	"pyrites-cinder": "metallurgy_panel.name.cinder"}
## The status codes of a mine -> catalog keys (OPS1's sentences; `mine.status.stopped`
## 「停止中」 is the state of a stop for exhaustion, a full or closed road).
const STATUS_KEYS := {"running": "regional_inventory.refresh.running", "paused": "factory_operation.status.paused",
	"reassembling": "factory_operation.status.reassembling", "stopped_funds": "factory_operation.status.stopped_funds",
	"stopped": "mine.status.stopped"}

signal changed

var heading: Label
var note: Label
var description: Label
var start_button: Button
var form: VBoxContainer
var form_rate: SpinBox
var quote_lines: Array[Label] = []
var quote_note: Label
var quote_error: Label
var build_button: Button
var cancel_button: Button
var mine_box: VBoxContainer
var status_line: Label
var reasons: VBoxContainer
var rate_spin: SpinBox
var apply_button: Button
var mined_line: Label
## MET1c: 「採掘したものの扱い」, the ore at the yard and 「置き場から払い出す」.
var output_box: VBoxContainer
var output_choice: OptionButton
var yard_line: Label
var yard_button: Button
## ACID2e: blasting explosive choice, rate/multiplier lines, repair button.
var explosive_choice: OptionButton
var explosive_usage_line: Label
var explosive_efficiency_line: Label
var missing_explosive_line: Label
var repair_button: Button
## CER1d: a sand pit's washing note (the coordinator's answer to question 2).
var wash_note: Label
var auto_issue_note: Label
var pause_button: Button
var remove_button: Button
var result: Label
## The deposit and mine at the selected point (from `mine_site_in`, `mines_in`).
var site: Dictionary = {}
var mine: Dictionary = {}
var reassembly_days := 0
var building := false
var quote: Dictionary = {}
var _shown_deposit := -1


func _init() -> void:
	name = "MinePanel"
	add_theme_constant_override("separation", 8)
	heading = View.label(tr("mine.panel.heading"), "SectionTitle")
	heading.name = "MineHeading"
	add_child(heading)
	note = View.label("", "MutedLabel", true)
	note.name = "MineNote"
	add_child(note)
	description = View.label(tr("mine.panel.description"), "NoteLabel", true)
	description.name = "MineDescription"
	add_child(description)
	start_button = View.button(self, tr("mine.panel.start"), start_building)
	start_button.name = "MineStart"
	# 「採掘所を建てる」 form: the rate, the estimate, the two buttons.
	form = VBoxContainer.new()
	form.name = "MineForm"
	form.add_theme_constant_override("separation", 6)
	add_child(form)
	form_rate = _rate_row(form, "MineFormRate")
	form_rate.value_changed.connect(func(_value: float): requote())
	for index in range(4):
		var line := View.label("", "", true)
		line.name = "MineQuoteLine%d" % index
		form.add_child(line)
		quote_lines.append(line)
	quote_note = View.label(tr("mine.quote.note"), "MutedLabel", true)
	quote_note.name = "MineQuoteNote"
	form.add_child(quote_note)
	quote_error = View.label("", "DangerLabel", true)
	quote_error.name = "MineQuoteError"
	form.add_child(quote_error)
	var actions := View.row(form)
	build_button = View.button(actions, tr("mine.panel.build"), build)
	build_button.name = "MineBuild"
	build_button.theme_type_variation = "AccentButton"
	cancel_button = View.button(actions, tr("mine.panel.cancel"), cancel)
	cancel_button.name = "MineCancel"
	# A built mine.
	mine_box = VBoxContainer.new()
	mine_box.name = "MineBuilt"
	mine_box.add_theme_constant_override("separation", 6)
	add_child(mine_box)
	status_line = View.label("", "MonoLabel", true)
	status_line.name = "MineStatus"
	mine_box.add_child(status_line)
	reasons = VBoxContainer.new()
	reasons.name = "MineReasons"
	reasons.add_theme_constant_override("separation", 2)
	mine_box.add_child(reasons)
	rate_spin = _rate_row(mine_box, "MineRate")
	apply_button = rate_spin.get_parent().get_child(rate_spin.get_index() + 1) as Button
	mined_line = View.label("", "MonoLabel", true)
	mined_line.name = "MineMined"
	mine_box.add_child(mined_line)
	output_box = VBoxContainer.new()
	output_box.name = "MineOutputBox"
	output_box.add_theme_constant_override("separation", 6)
	mine_box.add_child(output_box)
	output_choice = View.option(output_box, tr("mine.output.title"))
	output_choice.name = "MineOutput"
	View.add_option(output_choice, tr("mine.output.separated"), "separated")
	View.add_option(output_choice, tr("mine.output.lots"), "lots")
	output_choice.item_selected.connect(func(_index: int): set_output(str(View.value(output_choice))))
	yard_line = View.label("", "MonoLabel", true)
	yard_line.name = "MineYard"
	output_box.add_child(yard_line)
	yard_button = View.button(output_box, tr("mine.output.issue"), move_yard)
	yard_button.name = "MineYardIssue"
	auto_issue_note = View.label(tr("mine.output.auto_issue"), "MutedLabel", true)
	auto_issue_note.name = "MineAutoIssue"
	output_box.add_child(auto_issue_note)
	wash_note = View.label(tr("mine.note.sand_washing"), "MutedLabel", true)
	wash_note.name = "MineWashNote"
	output_box.add_child(wash_note)
	explosive_choice = View.option(mine_box, tr("mine.explosive.title"))
	explosive_choice.name = "MineExplosive"
	View.add_option(explosive_choice, tr("mine.explosive.none"), "none")
	View.add_option(explosive_choice, tr("works.item.black_powder"), "black_powder")
	View.add_option(explosive_choice, tr("works.item.dynamite"), "dynamite")
	explosive_choice.item_selected.connect(func(_index: int): set_explosive(str(View.value(explosive_choice))))
	explosive_usage_line = View.label("", "MonoLabel", true)
	explosive_usage_line.name = "MineExplosiveUsage"
	mine_box.add_child(explosive_usage_line)
	explosive_efficiency_line = View.label("", "MonoLabel", true)
	explosive_efficiency_line.name = "MineExplosiveEfficiency"
	mine_box.add_child(explosive_efficiency_line)
	missing_explosive_line = View.label(tr("mine.explosive.missing"), "WarningLabel", true)
	missing_explosive_line.name = "MineExplosiveMissing"
	mine_box.add_child(missing_explosive_line)
	repair_button = View.button(mine_box, "", confirm_repair)
	repair_button.name = "MineRepair"
	var buttons := View.row(mine_box)
	pause_button = View.button(buttons, "", toggle_pause)
	pause_button.name = "MinePause"
	remove_button = View.button(buttons, tr("mine.button.remove"), confirm_remove)
	remove_button.name = "MineRemove"
	result = View.label("", "MutedLabel", true)
	result.name = "MineResult"
	add_child(result)


## 「1 日に掘る量 [   ] t」 (and, for a built mine, the apply button).
func _rate_row(parent: Control, node_name: String) -> SpinBox:
	var row := View.row(parent)
	row.add_theme_constant_override("separation", 8)
	var label := View.label(tr("mine.panel.rate"), "")
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(label)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = RATE_MIN
	spin.max_value = RATE_MAX
	spin.step = 0.1
	spin.value = RATE_DEFAULT
	spin.suffix = " " + tr("mine.panel.unit")
	spin.custom_minimum_size = Vector2(110, 28)
	row.add_child(spin)
	if node_name == "MineRate":
		var apply := View.button(row, tr("mine.rate.apply"), apply_rate)
		apply.name = "MineRateApply"
	return spin


func session() -> RefCounted:
	return SandboxWorkspace.session


## The warehouse item's name of a cargo code (the catalog's item names).
static func item_name(cargo: String) -> String:
	return str(TranslationServer.translate(ITEM_KEYS[cargo])) if ITEM_KEYS.has(cargo) else cargo


## The catalog sentence of a refusal `{"error": {"kind": "mine", "code": …}}`;
## any other refusal carries the catalog text the native session chose.
static func error_text(refused: Dictionary) -> String:
	var error: Dictionary = refused.get("error", {})
	match str(error.get("code", "")) if str(error.get("kind", "")) == "mine" else "":
		"not_surveyed": return str(TranslationServer.translate("mine.panel.no_deposit"))
		"unsupported_mineral": return str(TranslationServer.translate("mine.error.unsupported_mineral"))
		"already_mined": return str(TranslationServer.translate("mine.error.already_mined"))
		"no_route": return str(TranslationServer.translate("mine.error.no_route"))
		"funds": return str(TranslationServer.translate("mine.error.funds")) % Bar.grouped(str(int(error.get("required", 0))))
		"factory_site": return str(TranslationServer.translate("mine.error.factory_site"))
		"invalid_rate", "no_warehouse", "unknown_mine": return str(TranslationServer.translate("RUST_COMMON_ERROR_DATA"))
	return str(error.get("message", TranslationServer.translate("region.result.text")))


## Reload the deposit at the selected point and its mine; redraw the section.
func refresh() -> void:
	if session() == null or not SandboxWorkspace.active: return
	var world: WorldSession = RegionWorkspace.session
	var n := RegionWorkspace.region
	var at: Vector2 = RegionWorkspace.selected
	site = session().call("mine_site_in", world, n, roundi(at.x), roundi(at.y))
	mine = {}
	var deposit := int(site.get("deposit_id", -1)) if site.get("ok", false) else -1
	if deposit != _shown_deposit:
		# Another point: forget the form and the last result.
		_shown_deposit = deposit
		building = false
		quote = {}
		result.text = ""
	var read: Dictionary = session().call("mines_in", world, n)
	if read.get("ok", false):
		reassembly_days = int(read.get("reassembly_days", 0))
		for item: Dictionary in read.get("mines", []):
			if site.get("ok", false) and site.get("mine_id") != null and int(item.mine_id) == int(site.mine_id):
				mine = item
	_render()


func _render() -> void:
	var found: bool = site.get("ok", false)
	var minable: bool = found and bool(site.get("minable", false))
	var built := not mine.is_empty()
	note.visible = not (found and minable)
	note.text = "" if (found and minable) else (error_text(site) if not found else error_text({"error": {"kind": "mine", "code": "unsupported_mineral"}}))
	description.visible = minable and not built and not building
	start_button.visible = minable and not built and not building
	form.visible = minable and not built and building
	mine_box.visible = built
	result.visible = not result.text.is_empty()
	if form.visible: _render_quote()
	if built: _render_mine()


func start_building() -> void:
	building = true
	result.text = ""
	form_rate.set_value_no_signal(RATE_DEFAULT)
	requote()
	_render()


## 「やめる」: close the form.
func cancel() -> void:
	building = false
	quote = {}
	_render()


func requote() -> void:
	quote = {}
	quote_error.text = ""
	if session() == null or not site.get("ok", false) or not building:
		_render_quote()
		return
	var read: Dictionary = session().call("quote_mine_in", RegionWorkspace.session, RegionWorkspace.region, int(site.deposit_id), form_rate.value)
	if read.get("ok", false):
		quote = read
	else:
		quote_error.text = error_text(read)
	_render_quote()


func _render_quote() -> void:
	var shown := not quote.is_empty()
	for line in quote_lines: line.visible = shown
	build_button.disabled = not shown
	quote_error.visible = not quote_error.text.is_empty()
	if not shown: return
	quote_lines[0].text = tr("mine.quote.construction") % Bar.grouped(str(int(quote.construction_silver)))
	quote_lines[1].text = tr("mine.quote.crew") % int(quote.crew)
	quote_lines[2].text = tr("mine.quote.daily") % Bar.grouped(str(int(quote.daily_silver)))
	quote_lines[3].text = tr("mine.quote.item") % [item_name(str(quote.cargo)), "%.1f" % float(quote.surveyed_grade_percent)]


## 「建設する」: build the estimated mine (paid from the funds now).
func build() -> Dictionary:
	if quote.is_empty(): return {"ok": false}
	var built: Dictionary = session().call("build_mine_in", RegionWorkspace.session, RegionWorkspace.region, int(site.deposit_id), form_rate.value)
	if not built.get("ok", false):
		quote_error.text = error_text(built)
		_render_quote()
		return built
	building = false
	quote = {}
	_after_change()
	result.text = tr("mine.result.built") % [item_name(str(built.mine.cargo)), Map._tonnes(float(built.mine.ore_t_per_day))]
	result.theme_type_variation = "MutedLabel"
	_render()
	return built


func _render_mine() -> void:
	var code := str(mine.get("status", ""))
	status_line.text = tr(STATUS_KEYS.get(code, "mine.status.stopped"))
	for child in reasons.get_children():
		reasons.remove_child(child)
		child.queue_free()
	for line: Array in reason_lines(mine, reassembly_days):
		reasons.add_child(View.label(str(line[0]), str(line[1]), true))
	# The input shows the rate being dug (or the one a change will start).
	var change: Variant = mine.get("rate_change")
	rate_spin.set_value_no_signal(float((change as Dictionary).ore_t_per_day) if change is Dictionary else float(mine.ore_t_per_day))
	mined_line.text = tr("mine.mined") % Map._tonnes(float(mine.get("mined_t", 0)))
	output_box.visible = bool(mine.get("lot_supported", false))
	# MET1d-2: a hematite mine keeps whole-ore lots only (decision Q3 A).
	output_choice.get_parent().visible = not bool(mine.get("lots_only", false))
	View.choose(output_choice, str(mine.get("output", "separated")))
	var yard := float(mine.get("yard_t", 0.0))
	yard_line.text = tr("mine.output.yard") % Map._tonnes(yard)
	yard_line.visible = yard > 0.0 or str(mine.get("output", "")) == "lots"
	yard_button.visible = yard > 0.0
	auto_issue_note.visible = bool(mine.get("auto_issue", false))
	wash_note.visible = str(mine.get("mineral", "")) == "river_sand"
	var ex_code := str(mine.get("explosive", "none"))
	View.choose(explosive_choice, ex_code)
	var ex_kg := float(mine.get("explosive_kg_per_day", 0.0))
	explosive_usage_line.visible = ex_code != "none"
	explosive_usage_line.text = tr("mine.explosive.usage") % Bar.mass_number(ex_kg)
	explosive_efficiency_line.visible = ex_code != "none"
	# TXT3: on a day with no powder the rate is the plain one: 「火薬を使えば …倍」.
	explosive_efficiency_line.text = tr("mine.explosive.efficiency_missing" if bool(mine.get("missing_explosive", false)) else "mine.explosive.efficiency") % ["%.2f" % float(mine.get("t_per_person_day", 0.0)), "%.2f" % float(mine.get("explosive_multiplier", 1.0))]
	missing_explosive_line.visible = bool(mine.get("missing_explosive", false))
	var repair_cost: Variant = mine.get("repair_silver")
	repair_button.visible = mine.get("damaged") != null and repair_cost != null
	if repair_button.visible:
		repair_button.text = tr("works.repair.button") % Bar.grouped(str(int(repair_cost)))
	var paused := code == "paused"
	pause_button.text = tr("factory_operation.button.resume") if paused else tr("factory_operation.button.pause")
	pause_button.name = "MineResume" if paused else "MinePause"


## OPS1's lines under a mine's state, [text, theme variation] each: the player's
## pause or the crew's reassembly, else the saved reason of the last day.
static func reason_lines(item: Dictionary, days: int) -> Array:
	var code := str(item.get("status", ""))
	if code == "paused":
		return [[str(TranslationServer.translate("factory_operation.reason.paused")) % days, "NoteLabel"]]
	if code == "reassembling":
		return [[str(TranslationServer.translate("factory_operation.reason.reassembling")) % int(item.get("reassembly_until", 0)), "NoteLabel"]]
	var lines := []
	match str(item.get("reason", "")):
		"exhausted": lines.append([str(TranslationServer.translate("mine.reason.exhausted")), "WarningLabel"])
		"freight_capacity": lines.append([str(TranslationServer.translate("factory_operation.reason.freight_capacity")) % item_name(str(item.get("cargo", ""))), "WarningLabel"])
		"no_route": lines.append([str(TranslationServer.translate("mine.reason.no_route")), "WarningLabel"])
		"operating_funds": lines.append([str(TranslationServer.translate("factory_operation.reason.operating_funds")), "WarningLabel"])
		"damaged": lines.append([str(TranslationServer.translate("works.reason.damaged")), "WarningLabel"])
	return lines


## 「変更する」: dig another rate (the crew is re-formed first, OPS1).
func apply_rate() -> Dictionary:
	if mine.is_empty(): return {"ok": false}
	var changed_rate: Dictionary = session().call("set_mine_rate_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id), rate_spin.value)
	if not changed_rate.get("ok", false):
		_show_error(changed_rate)
		return changed_rate
	_after_change()
	result.text = tr("mine.result.rate_changed") % int(changed_rate.get("days", 0))
	result.theme_type_variation = "MutedLabel"
	_render()
	return changed_rate


## MET1c 「採掘したものの扱い」: separate into the warehouse (MINE1) or keep
## the whole ore at the yard (from the next day's digging).
func set_output(output: String) -> Dictionary:
	if mine.is_empty() or output == str(mine.get("output", "")): return {"ok": true}
	var done: Dictionary = session().call("set_mine_output_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id), output)
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = ""
	_after_change()
	return done


func set_explosive(choice: String) -> Dictionary:
	if mine.is_empty() or choice == str(mine.get("explosive", "none")): return {"ok": true}
	var done: Dictionary = session().call("set_mine_explosive_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id), choice)
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = ""
	_after_change()
	return done


func confirm_repair() -> ConfirmationDialog:
	if mine.is_empty() or mine.get("repair_silver") == null: return null
	var silver := int(mine.repair_silver)
	var dialog := ConfirmationDialog.new()
	dialog.name = "MineRepairConfirmation"
	dialog.title = tr("mine.panel.heading")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("works.repair.confirm") % Bar.grouped(str(silver))
	dialog.get_ok_button().text = tr("works.repair.button") % Bar.grouped(str(silver))
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var mine_id := int(mine.mine_id)
	dialog.confirmed.connect(func():
		var done: Dictionary = session().call("repair_mine_in", RegionWorkspace.session, RegionWorkspace.region, mine_id)
		if done.get("ok", false):
			result.text = tr("works.repair.result") % Bar.grouped(str(int(done.get("silver", silver))))
			result.theme_type_variation = "MutedLabel"
			_after_change()
		else:
			if str(done.get("error", {}).get("code", "")) == "funds":
				result.text = tr("works.repair.funds")
				result.theme_type_variation = "DangerLabel"
				result.visible = true
			else:
				_show_error(done)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## MET1c 「置き場から払い出す」: the whole yard goes to the warehouse as a lot.
func move_yard() -> Dictionary:
	if mine.is_empty(): return {"ok": false}
	var done: Dictionary = session().call("move_mine_yard_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id))
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = ""
	_after_change()
	return done


## 「休止」 or 「再開」 (OPS1's rules: a paused mine pays its upkeep only).
func toggle_pause() -> Dictionary:
	if mine.is_empty(): return {"ok": false}
	var paused := str(mine.get("status", "")) == "paused"
	var done: Dictionary = session().call("resume_mine_in" if paused else "pause_mine_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id))
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = ""
	_after_change()
	return done


## 「撤去」: 「採掘所を撤去します。建設費は戻りません。」
func confirm_remove() -> ConfirmationDialog:
	if mine.is_empty(): return null
	var dialog := ConfirmationDialog.new()
	dialog.name = "MineRemoveConfirmation"
	dialog.title = tr("mine.button.remove")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("mine.confirm.remove")
	dialog.get_ok_button().text = tr("mine.button.remove")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		remove()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


func remove() -> Dictionary:
	if mine.is_empty(): return {"ok": false}
	var done: Dictionary = session().call("remove_mine_in", RegionWorkspace.session, RegionWorkspace.region, int(mine.mine_id))
	if not done.get("ok", false):
		_show_error(done)
		return done
	result.text = ""
	_after_change()
	return done


func _show_error(refused: Dictionary) -> void:
	result.text = error_text(refused)
	result.theme_type_variation = "DangerLabel"
	result.visible = true


func _after_change() -> void:
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	changed.emit()
	refresh()
