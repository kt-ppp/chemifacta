extends VBoxContainer
## MET1d-1 「施設を建てる」 (docs/design/met1d-iron-industry.md 「画面（MET1d-1）」
## and the coordinator's decision Q3): the right-hand section of the 資源の調査
## map mode under the mines' section. The player chooses 「伐採所」「炭焼き窯」
## 「コークス炉」, its daily amount (and a kiln's final temperature) and builds it
## at the selected point; the estimate uses the mines' sentences. A built works
## is shown in the 「工場」 list of the regional inventory (`add_works_rows`).
## The native session keeps the rules and returns numbers and codes; this
## panel builds the sentences from the catalog.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const MinePanel = preload("res://scripts/mine_panel.gd")
## Daily amount bounds of the inputs (t/day; the native session holds the rule).
const RATE_MIN := 0.1
const RATE_MAX := 500.0
const RATE_DEFAULT := 1.0
const KINDS := ["logging_camp", "charcoal_kiln", "coke_ovens"]
const NAME_KEYS := {"logging_camp": "works.name.logging_camp", "charcoal_kiln": "works.name.charcoal_kiln", "coke_ovens": "works.name.coke_ovens"}
## The daily amount of each works: 「伐る量 %s t/日（乾いた木の量）」, 「1 日に焼く木の量
## %s t」, 「1 日に乾留する原炭の量 %s t」 (the input's label and unit around %s).
const RATE_KEYS := {"logging_camp": "works.camp.rate", "charcoal_kiln": "works.kiln.rate", "coke_ovens": "works.ovens.rate"}
## The works' warehouse items (`works_in` store) -> catalog names.
const ITEM_KEYS := {"wood": "works.item.wood", "charcoal": "works.item.charcoal", "coke": "works.item.coke", "tar": "works.item.tar", "ammonia_liquor": "works.item.liquor"}
## Seam lots of region 3's coal in the warehouse (decision Q1 A).
const SEAM_KEYS := {"main": "works.seam.main", "pyritic_bench": "works.seam.pyritic_bench"}
const KILN_DEFAULT_C := 400

signal changed

var heading: Label
var description: Label
var kind_choice: OptionButton
var no_forest: Label
var form: VBoxContainer
var rate_spin: SpinBox
var temperature_choice: OptionButton
var quote_lines: Array[Label] = []
var quote_error: Label
var build_button: Button
## MET1d-1.1: 「%sを建てました（%s）。」 after 「建設する」 (cleared at another point).
var result: Label
var _shown_at := Vector2.INF
## MET1d-1.1: the last command's sentence in a works' details (「次の日から新しい量で
## 動かします。」, 「副産物を処分しました（%s 銀）。」): {"id": works id, "text": …}.
static var notice := {}
## The forest and land at the selected point (`works_site_in`) and the estimate.
var site: Dictionary = {}
var quote: Dictionary = {}
var _rate_rows: Dictionary = {}


func _init() -> void:
	name = "WorksPanel"
	add_theme_constant_override("separation", 8)
	heading = View.label(tr("works.panel.heading"), "SectionTitle")
	heading.name = "WorksHeading"
	add_child(heading)
	description = View.label(tr("works.panel.description"), "MutedLabel", true)
	description.name = "WorksDescription"
	add_child(description)
	kind_choice = OptionButton.new()
	kind_choice.name = "WorksKind"
	kind_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	kind_choice.custom_minimum_size = Vector2(100, 28)
	for kind in KINDS: View.add_option(kind_choice, tr(NAME_KEYS[kind]), kind)
	kind_choice.item_selected.connect(func(_index: int):
		_render()
		requote())
	add_child(kind_choice)
	no_forest = View.label(tr("works.error.no_forest"), "WarningLabel", true)
	no_forest.name = "WorksNoForest"
	add_child(no_forest)
	form = VBoxContainer.new()
	form.name = "WorksForm"
	form.add_theme_constant_override("separation", 6)
	add_child(form)
	# One amount input per kind (each with its own label and unit), shown for the chosen kind.
	for kind in KINDS:
		var spin := rate_row(form, str(RATE_KEYS[kind]), "WorksFormRate_" + kind)
		spin.value_changed.connect(func(_value: float): requote())
		_rate_rows[kind] = spin
	temperature_choice = OptionButton.new()
	temperature_choice.name = "WorksFormTemperature"
	temperature_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	temperature_choice.custom_minimum_size = Vector2(100, 28)
	temperature_choice.item_selected.connect(func(_index: int): requote())
	form.add_child(temperature_choice)
	for index in range(3):
		var line := View.label("", "", true)
		line.name = "WorksQuoteLine%d" % index
		form.add_child(line)
		quote_lines.append(line)
	quote_error = View.label("", "DangerLabel", true)
	quote_error.name = "WorksQuoteError"
	form.add_child(quote_error)
	build_button = View.button(form, tr("mine.panel.build"), build)
	build_button.name = "WorksBuild"
	build_button.theme_type_variation = "AccentButton"
	result = View.label("", "MutedLabel", true)
	result.name = "WorksResult"
	add_child(result)


## An amount input from a catalog text with one %s: the text before %s is the
## label, the text after it the unit of the field (「伐る量」 [ 2.0 t/日（乾いた木の量）]).
## The label stands on its own line, the field (and a built works' 「変更する」)
## under it, so the long units fit the 300 px column.
static func rate_row(parent: Control, key: String, node_name: String) -> SpinBox:
	var text := str(TranslationServer.translate(key))
	var parts := text.split("%s", true, 1)
	var box := VBoxContainer.new()
	box.name = node_name + "Box"
	box.add_theme_constant_override("separation", 2)
	parent.add_child(box)
	box.add_child(View.label(parts[0].strip_edges(), "", true))
	var row := View.row(box)
	row.name = node_name + "Row"
	row.add_theme_constant_override("separation", 8)
	var spin := SpinBox.new()
	spin.name = node_name
	spin.min_value = RATE_MIN
	spin.max_value = RATE_MAX
	spin.step = 0.1
	spin.value = RATE_DEFAULT
	spin.suffix = parts[1].strip_edges() if parts.size() > 1 else ""
	spin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	spin.custom_minimum_size = Vector2(120, 28)
	row.add_child(spin)
	return spin


## A kiln's 「最終の温度 %d ℃」 choice from the region's wood temperatures.
static func fill_temperatures(choice: OptionButton, temperatures: Array, chosen: int) -> void:
	choice.clear()
	for t: Variant in temperatures:
		View.add_option(choice, str(TranslationServer.translate("works.kiln.temperature")) % int(t), int(t))
	View.choose(choice, chosen)


## Tonnes in a works row: whole tonnes from 100 t, then 3 significant figures
## down to 0.001 t (a day's tar of a small battery is tens of kilograms).
static func tonnes(t: float) -> String:
	# Rounded first, so 0.9999 t reads 1.00 (not 1.000).
	t = snappedf(t, 0.001)
	if t >= 100.0: return Bar.grouped("%d" % roundi(t))
	if t >= 10.0: return "%.1f" % t
	if t >= 1.0: return "%.2f" % t
	return "%.3f" % t


static func kind_name(kind: String) -> String:
	return str(TranslationServer.translate(NAME_KEYS[kind])) if NAME_KEYS.has(kind) else kind


static func item_name(item: String) -> String:
	return str(TranslationServer.translate(ITEM_KEYS[item])) if ITEM_KEYS.has(item) else item


## The warehouse name of a coal seam lot, or "" for another lot.
static func seam_name(seam: String) -> String:
	return str(TranslationServer.translate(SEAM_KEYS[seam])) if SEAM_KEYS.has(seam) else ""


## The catalog sentence of a refusal `{"error": {"kind": "works", "code": …}}`
## (`temperatures`: the region's kiln temperatures, for the range of the
## temperature refusal).
static func error_text(refused: Dictionary, temperatures: Array = []) -> String:
	var error: Dictionary = refused.get("error", {})
	match str(error.get("code", "")) if str(error.get("kind", "")) == "works" else "":
		"no_forest": return str(TranslationServer.translate("works.error.no_forest"))
		"not_land": return str(TranslationServer.translate("works.error.not_land"))
		"invalid_temperature":
			var low := int(temperatures.min()) if not temperatures.is_empty() else 0
			var high := int(temperatures.max()) if not temperatures.is_empty() else 0
			return str(TranslationServer.translate("works.error.temperature")) % [low, high]
		"funds": return str(TranslationServer.translate("mine.error.funds")) % Bar.grouped(str(int(error.get("required", 0))))
		"factory_site": return str(TranslationServer.translate("mine.error.factory_site"))
		"invalid_rate", "unknown_works", "no_byproducts": return str(TranslationServer.translate("RUST_COMMON_ERROR_DATA"))
	return str(error.get("message", TranslationServer.translate("region.result.text")))


## 「東 %s km・南 %s km」 of a point (m).
static func place_text(x_m: float, z_m: float) -> String:
	return str(TranslationServer.translate("works.result.place")) % ["%.2f" % (x_m / 1000.0), "%.2f" % (z_m / 1000.0)]


func session() -> RefCounted:
	return SandboxWorkspace.session


func current_kind() -> String:
	return str(View.value(kind_choice))


## Reload the forest at the selected point; redraw the section and the estimate.
func refresh() -> void:
	if session() == null or not SandboxWorkspace.active: return
	var at: Vector2 = RegionWorkspace.selected
	if at != _shown_at:
		_shown_at = at
		result.text = ""
	site = session().call("works_site_in", RegionWorkspace.session, RegionWorkspace.region, roundi(at.x), roundi(at.y))
	if not site.get("ok", false): site = {}
	var chosen := int(View.value(temperature_choice)) if temperature_choice.item_count > 0 else KILN_DEFAULT_C
	fill_temperatures(temperature_choice, site.get("temperatures", []), chosen)
	_render()
	requote()


func _render() -> void:
	var kind := current_kind()
	var camp_without_forest := kind == "logging_camp" and not bool(site.get("forest", false))
	no_forest.visible = camp_without_forest
	form.visible = not camp_without_forest
	for item in _rate_rows:
		(_rate_rows[item] as SpinBox).get_parent().get_parent().visible = item == kind
	temperature_choice.visible = kind == "charcoal_kiln"
	result.visible = not result.text.is_empty()


func requote() -> void:
	quote = {}
	quote_error.text = ""
	if session() == null or site.is_empty() or not form.visible:
		_render_quote()
		return
	var kind := current_kind()
	var at: Vector2 = RegionWorkspace.selected
	var read: Dictionary = session().call("quote_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value, _temperature(kind))
	if read.get("ok", false):
		quote = read
	else:
		quote_error.text = error_text(read, site.get("temperatures", []))
	_render_quote()


func _temperature(kind: String) -> int:
	return int(View.value(temperature_choice)) if kind == "charcoal_kiln" and temperature_choice.item_count > 0 else -1


func _render_quote() -> void:
	var shown := not quote.is_empty()
	for line in quote_lines: line.visible = shown
	build_button.disabled = not shown
	quote_error.visible = not quote_error.text.is_empty()
	if not shown: return
	quote_lines[0].text = tr("mine.quote.construction") % Bar.grouped(str(int(quote.construction_silver)))
	quote_lines[1].text = tr("mine.quote.crew") % int(quote.crew)
	quote_lines[2].text = tr("mine.quote.daily") % Bar.grouped(str(int(quote.daily_silver)))


## 「建設する」: build the estimated works (paid from the funds now).
func build() -> Dictionary:
	if quote.is_empty(): return {"ok": false}
	var kind := current_kind()
	var at: Vector2 = RegionWorkspace.selected
	var built: Dictionary = session().call("build_works_in", RegionWorkspace.session, RegionWorkspace.region, kind, roundi(at.x), roundi(at.y), (_rate_rows[kind] as SpinBox).value, _temperature(kind))
	if not built.get("ok", false):
		quote_error.text = error_text(built, site.get("temperatures", []))
		_render_quote()
		return built
	# 「%sを建てました（%s）。」 (the name and 「東 %s km・南 %s km」).
	result.text = tr("works.result.built") % [kind_name(kind), place_text(float(built.works.x_m), float(built.works.z_m))]
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	changed.emit()
	refresh()
	return built


# ------------------------------------------------- the 「工場」 list (inventory)

## MET1d-1: the works of the shown region in the regional inventory's 「工場」
## list, each a row 「{名前} · {状態}」 with 「休止」/「再開」 and its reason lines;
## the selected one's details (`add_details`) under the list.
static func add_works_rows(rows: VBoxContainer, details: VBoxContainer, read: Dictionary, selected: int, select: Callable, region: int) -> void:
	for works: Dictionary in read.get("works", []):
		var id := int(works.works_id)
		var status := str(works.get("status", ""))
		var row := HBoxContainer.new()
		row.name = "WorksRow_%d" % id
		rows.add_child(row)
		var button := View.button(row, "%s · %s" % [kind_name(str(works.kind)), str(TranslationServer.translate(MinePanel.STATUS_KEYS.get(status, "mine.status.stopped")))], select.bind(id))
		button.name = "RegionalWorks_%d" % id
		button.toggle_mode = true
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.set_pressed_no_signal(id == selected)
		var paused := status == "paused"
		var command := "resume_works_in" if paused else "pause_works_in"
		var action := View.button(row, str(TranslationServer.translate("factory_operation.button.resume" if paused else "factory_operation.button.pause")), func(): _command(command, [id], region))
		action.name = ("WorksResume_%d" if paused else "WorksPause_%d") % id
		var lines := reason_lines(works, int(read.get("reassembly_days", 0)))
		if not lines.is_empty():
			var reasons := VBoxContainer.new()
			reasons.name = "WorksReasons_%d" % id
			reasons.add_theme_constant_override("separation", 2)
			var indent := MarginContainer.new()
			indent.add_theme_constant_override("margin_left", 12)
			indent.add_child(reasons)
			rows.add_child(indent)
			for line: Array in lines:
				reasons.add_child(View.label(str(line[0]), str(line[1]), true))
		if id == selected:
			add_details(details, works, read, region)


## OPS1's lines under a works' state, [text, theme variation] each; a kiln or
## ovens without material in the warehouse (MutedLabel, design 「追加 2」3).
static func reason_lines(item: Dictionary, days: int) -> Array:
	var code := str(item.get("status", ""))
	if code == "paused":
		return [[str(TranslationServer.translate("factory_operation.reason.paused")) % days, "NoteLabel"]]
	if code == "reassembling":
		return [[str(TranslationServer.translate("factory_operation.reason.reassembling")) % int(item.get("reassembly_until", 0)), "NoteLabel"]]
	match str(item.get("reason", "")):
		"exhausted": return [[str(TranslationServer.translate("works.reason.exhausted")), "WarningLabel"]]
		"coal_out_of_range": return [[str(TranslationServer.translate("works.reason.coal_out_of_range")), "WarningLabel"]]
		"operating_funds": return [[str(TranslationServer.translate("factory_operation.reason.operating_funds")), "WarningLabel"]]
		"no_material":
			var key := "works.reason.no_coal" if str(item.get("kind", "")) == "coke_ovens" else "works.reason.no_wood"
			return [[str(TranslationServer.translate(key)), "MutedLabel"]]
	return []


## The details of a works (design 「画面（MET1d-1）」): its place, its daily
## amount (changeable, as the mines'), a kiln's temperature, the rows of its
## last working day, the ovens' note and 「副産物を処分する（%s 銀）」.
static func add_details(details: VBoxContainer, works: Dictionary, read: Dictionary, region: int) -> void:
	var id := int(works.works_id)
	var kind := str(works.kind)
	details.add_child(View.label(str(TranslationServer.translate("regional_inventory.refresh.label")) % [float(works.get("x_m", 0)) / 1000.0, float(works.get("z_m", 0)) / 1000.0], "MonoLabel"))
	var spin := rate_row(details, str(RATE_KEYS.get(kind, "")), "WorksRate_%d" % id)
	var change: Variant = works.get("rate_change")
	spin.set_value_no_signal(float((change as Dictionary).t_per_day) if change is Dictionary else float(works.get("t_per_day", RATE_DEFAULT)))
	var apply := View.button(spin.get_parent(), str(TranslationServer.translate("mine.rate.apply")), func(): _command("set_works_rate_in", [id, spin.value], region, func(_done: Dictionary): return str(TranslationServer.translate("works.result.rate_changed"))))
	apply.name = "WorksRateApply_%d" % id
	var last: Variant = works.get("last")
	var outputs: Dictionary = (last as Dictionary).get("outputs_t", {}) if last is Dictionary else {}
	var input_t := float((last as Dictionary).get("input_t", 0.0)) if last is Dictionary else 0.0
	var lines: Array = []
	match kind:
		"logging_camp":
			lines = [["WorksForestStock_%d", "works.camp.stock", [tonnes(float(works.get("forest_stock_t", 0.0)))]],
				["WorksForestGrowth_%d", "works.camp.growth", [tonnes(float(works.get("forest_growth_t_per_year", 0.0)))]]]
		"charcoal_kiln":
			var temperature := OptionButton.new()
			temperature.name = "WorksTemperature_%d" % id
			temperature.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			temperature.custom_minimum_size = Vector2(100, 28)
			fill_temperatures(temperature, works.get("temperatures", []), int(works.get("temperature_c", KILN_DEFAULT_C)))
			temperature.item_selected.connect(func(_index: int): _command("set_kiln_temperature_in", [id, int(View.value(temperature))], region))
			details.add_child(temperature)
			if last is Dictionary:
				lines = [["WorksCharcoal_%d", "works.kiln.charcoal", [tonnes(float(outputs.get("charcoal", 0.0)))]],
					["WorksWood_%d", "works.kiln.wood", [tonnes(input_t)]],
					["WorksYield_%d", "works.kiln.yield", [float((last as Dictionary).get("yield_percent", 0.0))]]]
		"coke_ovens":
			if last is Dictionary:
				lines = [["WorksCoke_%d", "works.ovens.coke", [tonnes(float(outputs.get("coke", 0.0)))]],
					["WorksCoal_%d", "works.ovens.coal", [tonnes(input_t)]],
					["WorksTar_%d", "works.ovens.tar", [tonnes(float(outputs.get("tar", 0.0)))]],
					["WorksLiquor_%d", "works.ovens.liquor", [tonnes(float(outputs.get("ammonia_liquor", 0.0)))]],
					["WorksGas_%d", "works.ovens.gas", [Bar.grouped("%d" % roundi(float((last as Dictionary).get("gas_m3", 0.0)))), Bar.grouped("%d" % roundi(float((last as Dictionary).get("heating_gas_m3", 0.0))))]]]
	for entry: Array in lines:
		var text := str(TranslationServer.translate(str(entry[1])))
		var line := View.label(text % entry[2], "MonoLabel", true)
		line.name = str(entry[0]) % id
		details.add_child(line)
	if kind == "coke_ovens":
		var note := View.label(str(TranslationServer.translate("works.ovens.note")), "MutedLabel", true)
		note.name = "WorksByproductNote_%d" % id
		details.add_child(note)
		var dispose := View.button(details, str(TranslationServer.translate("works.ovens.dispose")) % Bar.grouped(str(int(read.get("disposal_silver", 0)))), func(): _command("dispose_byproducts_in", [], region, func(done: Dictionary): return str(TranslationServer.translate("works.result.disposed")) % Bar.grouped(str(int(done.get("silver", 0)))), id))
		dispose.name = "WorksDispose_%d" % id
		dispose.disabled = float(read.get("byproducts_kg", 0.0)) <= 0.0
	# 「撤去する」 with its confirmation (move = remove and build elsewhere).
	var remove := View.button(details, str(TranslationServer.translate("works.button.remove")), func(): confirm_remove(details, id, kind, region))
	remove.name = "WorksRemove_%d" % id
	# The simplifications of the works (design 「追加 2」7).
	var simplified := View.label(str(TranslationServer.translate("works.note.simplified")), "MutedLabel", true)
	simplified.name = "WorksNote_%d" % id
	details.add_child(simplified)
	if int(notice.get("id", -1)) == id and not str(notice.get("text", "")).is_empty():
		var said := View.label(str(notice.text), "MutedLabel", true)
		said.name = "WorksNotice_%d" % id
		details.add_child(said)


## 「撤去する」: 「%sを撤去します。建設費は戻りません。よろしいですか？」.
static func confirm_remove(parent: Node, id: int, kind: String, region: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "WorksRemoveConfirmation"
	dialog.title = str(TranslationServer.translate("works.button.remove"))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = str(TranslationServer.translate("works.confirm.remove")) % kind_name(kind)
	dialog.get_ok_button().text = str(TranslationServer.translate("works.button.remove"))
	dialog.get_cancel_button().text = str(TranslationServer.translate("mine.panel.cancel"))
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		dialog.queue_free()
		_command("remove_works_in", [id], region))
	dialog.canceled.connect(dialog.queue_free)
	parent.add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## A works command of the shown region; the screens are redrawn after it. A
## `message` callable makes the sentence shown in the works' details.
static func _command(method: String, args: Array, region: int, message: Callable = Callable(), owner: int = -1) -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.callv(method, [RegionWorkspace.session, region] + args)
	if done.get("ok", false):
		var id := owner if owner >= 0 else (int(args[0]) if not args.is_empty() else -1)
		notice = {"id": id, "text": str(message.call(done)) if message.is_valid() else ""}
		RegionWorkspace.refresh_view()
		SandboxWorkspace.changed.emit()
	return done
