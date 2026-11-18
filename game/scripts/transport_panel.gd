extends VBoxContainer
## T1b 「交通を建設する」 (docs/design/transport-infrastructure.md 3): the kind
## and cargo, the two ends chosen on the map, the estimate, 「建設する」 and
## 「やめる」, and the built lines with 「撤去」. Every command acts on the
## shown region (`RegionWorkspace.region`); the native planet keeps the rules.
const View = preload("res://scripts/research_notebook.gd")
const Map = preload("res://scripts/region_map.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
## Pipelines carry one liquid, chosen at construction. The design names
## these (水・鹹水・硫酸); other process liquids are not offered.
const CARGO_KEYS := {"water": "transport.cargo.water", "brine": "transport.cargo.brine", "sulfuric_acid": "transport.cargo.sulfuric_acid"}

signal changed

var map: Control
var kind_label: Label
var kind: OptionButton
var cargo_label: Label
var cargo: OptionButton
var diameter_label: Label
var diameter: OptionButton
var description: Label
var start_button: Button
var end_button: Button
var guide: Label
var quote_box: VBoxContainer
var quote_lines: Array[Label] = []
var build_button: Button
var cancel_button: Button
var status: Label
var list_heading: Label
var list: VBoxContainer
## "" (not choosing), "start" or "end".
var picking := ""
var start_node := -1
var end_node := -1
var start_position := Vector2.INF
var end_position := Vector2.INF
var manual_diameter := false
var quote: Dictionary = {}
var lines: Array = []
var flows: Array = []
var ends: Array = []


func _init() -> void:
	name = "TransportPanel"
	add_theme_constant_override("separation", 8)
	add_child(View.label(tr("transport.panel.heading"), "SectionTitle"))
	kind = View.option(self, tr("transport.panel.kind"))
	kind.name = "TransportKind"
	kind_label = get_child(get_child_count() - 2) as Label
	kind_label.name = "TransportKindLabel"
	View.add_option(kind, tr("transport.kind.pipeline"), "pipeline")
	View.add_option(kind, tr("transport.kind.wagonway"), "wagonway")
	kind.item_selected.connect(func(_index: int): _kind_changed())
	cargo = View.option(self, tr("transport.panel.cargo"))
	cargo.name = "TransportCargo"
	cargo_label = get_child(get_child_count() - 2) as Label
	cargo.item_selected.connect(func(_index: int):
		manual_diameter = false
		requote())
	diameter = View.option(self, tr("transport.panel.diameter"))
	diameter.name = "TransportDiameter"
	diameter_label = get_child(get_child_count() - 2) as Label
	diameter_label.name = "TransportDiameterLabel"
	diameter.item_selected.connect(func(_index: int):
		manual_diameter = true
		requote())
	description = View.label("", "NoteLabel", true)
	description.name = "TransportDescription"
	add_child(description)
	var picks := View.row(self)
	start_button = View.button(picks, tr("transport.panel.pick_start"), choose.bind("start"))
	start_button.name = "TransportPickStart"
	end_button = View.button(picks, tr("transport.panel.pick_end"), choose.bind("end"))
	end_button.name = "TransportPickEnd"
	guide = View.label("", "NoteLabel", true)
	guide.name = "TransportGuide"
	add_child(guide)
	quote_box = VBoxContainer.new()
	quote_box.name = "TransportQuote"
	quote_box.add_theme_constant_override("separation", 2)
	add_child(quote_box)
	for index in range(5):
		var line := View.label("", "", true)
		line.name = "TransportQuoteLine%d" % index
		quote_box.add_child(line)
		quote_lines.append(line)
	var actions := View.row(self)
	build_button = View.button(actions, tr("transport.panel.build"), build)
	build_button.name = "TransportBuild"
	build_button.theme_type_variation = "AccentButton"
	cancel_button = View.button(actions, tr("transport.panel.cancel"), cancel)
	cancel_button.name = "TransportCancel"
	status = View.label("", "MutedLabel", true)
	status.name = "TransportStatus"
	add_child(status)
	add_child(HSeparator.new())
	list_heading = View.label(tr("transport.list.heading"), "SectionTitle")
	list_heading.name = "TransportLinesHeading"
	add_child(list_heading)
	list = VBoxContainer.new()
	list.name = "TransportLines"
	list.add_theme_constant_override("separation", 4)
	add_child(list)
	_kind_changed()


func session() -> RefCounted:
	return SandboxWorkspace.session


func kind_code() -> String:
	return str(View.value(kind))


func cargo_code() -> String:
	return str(View.value(cargo)) if kind_code() == "pipeline" and cargo.selected >= 0 else ""


static func cargo_name(code: String) -> String:
	return str(TranslationServer.translate(CARGO_KEYS[code])) if CARGO_KEYS.has(code) else code


## Reload the shown region's lines, the day's freight (regional and market
## lots) and the points a line may end at; redraw the map.
func refresh() -> void:
	if session() == null or not SandboxWorkspace.active: return
	var world: WorldSession = RegionWorkspace.session
	var n := RegionWorkspace.region
	var built: Dictionary = session().call("lines_in", world, n)
	lines = built.get("lines", []) if built.get("ok", false) else []
	_fill_cargo(built.get("pipeline_cargo", []))
	_fill_diameters(built.get("pipe_diameters", []))
	var by_link: Dictionary = {}
	for method in ["day_flows_in", "market_flows_in"]:
		var read: Dictionary = session().call(method, world, n)
		for flow: Dictionary in read.get("links", []):
			var id := int(flow.link)
			if by_link.has(id):
				by_link[id].today_t = float(by_link[id].today_t) + float(flow.today_t)
				by_link[id].today_load_t = float(by_link[id].today_load_t) + float(flow.today_load_t)
			else:
				by_link[id] = flow.duplicate(true)
	flows = by_link.values()
	var read_ends: Dictionary = session().call("line_ends_in", world, n)
	ends = read_ends.get("nodes", []) if read_ends.get("ok", false) else []
	_render_list()
	_render_quote()
	_push_map()


func _fill_cargo(liquids: Array) -> void:
	var chosen: Variant = View.value(cargo)
	cargo.clear()
	for liquid: Dictionary in liquids:
		var code := str(liquid.get("cargo", ""))
		if CARGO_KEYS.has(code) and bool(liquid.get("pipe", false)):
			View.add_option(cargo, cargo_name(code), code)
	if cargo.item_count == 0: return
	cargo.select(0)
	for index in range(cargo.item_count):
		if cargo.get_item_metadata(index) == (chosen if chosen != null else "brine"): cargo.select(index)


func _fill_diameters(specs: Array) -> void:
	var chosen: Variant = View.value(diameter)
	diameter.clear()
	for spec: Dictionary in specs:
		var mm := int(spec.get("diameter_mm", 0))
		if mm <= 0: continue
		var cap := Map._tonnes(float(spec.get("capacity_t_per_day", 0.0)))
		View.add_option(diameter, tr("transport.diameter.option") % [mm, cap], mm)
	if diameter.item_count == 0: return
	diameter.select(0)
	if chosen != null: _select_diameter(int(chosen))


func _select_diameter(mm: int) -> void:
	for index in range(diameter.item_count):
		if int(diameter.get_item_metadata(index)) == mm:
			diameter.select(index)
			return


func diameter_mm() -> int:
	var value: Variant = View.value(diameter)
	return int(value) if value != null else 0


func _kind_changed() -> void:
	var pipeline := kind_code() == "pipeline"
	cargo.visible = pipeline
	cargo_label.visible = pipeline
	diameter.visible = pipeline
	diameter_label.visible = pipeline
	manual_diameter = false
	description.text = tr("transport.description.pipeline") if pipeline else tr("transport.description.wagonway")
	requote()


## 「始点を選ぶ」 / 「終点を選ぶ」: the next map click chooses that end.
func choose(end: String) -> void:
	picking = end
	status.text = ""
	_render_quote()


## A map click while choosing: the nearest point a line may end at. After
## the start, the end is chosen next.
func pick(position_m: Vector2) -> bool:
	if picking.is_empty(): return false
	var node: Dictionary = map.nearest_line_end(position_m) if map != null else {}
	if node.is_empty(): return true
	var at := Vector2(float(node.x_m), float(node.z_m))
	if picking == "start":
		start_node = int(node.node)
		start_position = at
		picking = "end" if end_node < 0 else ""
	else:
		end_node = int(node.node)
		end_position = at
		picking = ""
	manual_diameter = false
	requote()
	return true


func requote() -> void:
	quote = {}
	if session() == null or start_node < 0 or end_node < 0 or not picking.is_empty():
		_render_quote()
		_push_map()
		return
	var result: Dictionary
	if kind_code() == "pipeline":
		var arg := diameter_mm() if manual_diameter else 0
		result = session().call("quote_pipeline_in", RegionWorkspace.session, RegionWorkspace.region, cargo_code(), start_node, end_node, arg)
	else:
		result = session().call("quote_line_in", RegionWorkspace.session, RegionWorkspace.region, kind_code(), cargo_code(), start_node, end_node)
	if result.get("ok", false):
		quote = result
		if kind_code() == "pipeline" and result.get("diameter_mm") != null:
			_select_diameter(int(result.diameter_mm))
		status.text = ""
	else:
		show_error(result)
	_render_quote()
	_push_map()


func _render_quote() -> void:
	start_button.disabled = picking == "start"
	end_button.disabled = picking == "end" or start_node < 0
	guide.text = tr("transport.panel.guide_start") if picking == "start" else (tr("transport.panel.guide_end") if picking == "end" else "")
	guide.visible = not guide.text.is_empty()
	var shown := not quote.is_empty()
	quote_box.visible = shown
	build_button.disabled = not shown
	cancel_button.disabled = not shown and start_node < 0 and end_node < 0 and picking.is_empty()
	if not shown: return
	quote_lines[0].text = tr("transport.quote.length") % Map._km(float(quote.length_km))
	quote_lines[1].text = tr("transport.quote.construction") % Bar.grouped(str(int(quote.construction_silver)))
	var capacity := float(quote.get("cargo_capacity_t_per_day", quote.capacity_t_per_day))
	quote_lines[2].text = tr("transport.quote.capacity") % Map._tonnes(capacity)
	quote_lines[3].text = tr("transport.quote.rate") % [rate(float(quote.rate_silver_per_t_km)), rate(float(quote.road_rate_silver_per_t_km))]
	quote_lines[4].text = tr("transport.quote.upkeep") % Bar.grouped(str(int(quote.upkeep_silver_per_day)))


static func rate(value: float) -> String:
	return ("%.2f" % value).trim_suffix("0").trim_suffix(".")


func _push_map() -> void:
	if map == null: return
	map.set_transport(lines, flows, ends, quote, start_position if start_node >= 0 else Vector2.INF, end_position if end_node >= 0 else Vector2.INF)


## 「建設する」: build the estimated line (paid from the funds now).
func build() -> Dictionary:
	if quote.is_empty(): return {"ok": false}
	var result: Dictionary
	if kind_code() == "pipeline":
		var mm := int(quote.diameter_mm) if quote.get("diameter_mm") != null else diameter_mm()
		result = session().call("build_pipeline_in", RegionWorkspace.session, RegionWorkspace.region, cargo_code(), start_node, end_node, mm)
	else:
		result = session().call("build_line_in", RegionWorkspace.session, RegionWorkspace.region, kind_code(), cargo_code(), start_node, end_node)
	if not result.get("ok", false):
		show_error(result)
		return result
	var message: String = tr("transport.result.built") % [Map.kind_name(str(result.kind)), Map._km(float(result.length_km)), Bar.grouped(str(int(result.construction_silver)))]
	_clear()
	_after_change()
	status.text = message
	status.theme_type_variation = "MutedLabel"
	return result


## 「やめる」: forget the ends and the estimate.
func cancel() -> void:
	_clear()
	status.text = ""
	_render_quote()
	_push_map()


func _clear() -> void:
	picking = ""
	start_node = -1
	end_node = -1
	start_position = Vector2.INF
	end_position = Vector2.INF
	manual_diameter = false
	quote = {}


func _after_change() -> void:
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	changed.emit()
	refresh()


## 「{種類}（{運ぶもの}） {長さ} km ／ 今日 {量} t」 of a built line.
static func line_text(line: Dictionary) -> String:
	var kind_text := Map.kind_name(str(line.get("kind", "")))
	var length := Map._km(float(line.get("length_km", 0)))
	var today := Map._tonnes(float(line.get("today_t", 0)))
	if line.get("cargo") != null:
		return str(TranslationServer.translate("transport.list.row_cargo")) % [kind_text, cargo_name(str(line.cargo)), length, today]
	return str(TranslationServer.translate("transport.list.row")) % [kind_text, length, today]


func _render_list() -> void:
	for child in list.get_children():
		list.remove_child(child)
		child.queue_free()
	list_heading.visible = not lines.is_empty()
	for line: Dictionary in lines:
		var row := HBoxContainer.new()
		row.name = "TransportLine_%d" % int(line.id)
		list.add_child(row)
		var text := View.label(line_text(line), "", true)
		text.name = "TransportLineText"
		row.add_child(text)
		var remove := View.button(row, tr("transport.list.remove"), confirm_remove.bind(int(line.id)))
		remove.name = "TransportRemove"


## 「{種類}（{長さ} km）を撤去します。建設費は戻りません。」
func confirm_remove(id: int) -> ConfirmationDialog:
	var line: Dictionary = {}
	for item: Dictionary in lines:
		if int(item.id) == id: line = item
	if line.is_empty(): return null
	var dialog := ConfirmationDialog.new()
	dialog.name = "TransportRemoveConfirmation"
	dialog.title = tr("transport.list.remove")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("transport.confirm.remove") % [Map.kind_name(str(line.kind)), Map._km(float(line.length_km))]
	dialog.get_ok_button().text = tr("transport.list.remove")
	dialog.get_cancel_button().text = tr("transport.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		remove_line(id)
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


func remove_line(id: int) -> Dictionary:
	var line: Dictionary = {}
	for item: Dictionary in lines:
		if int(item.id) == id: line = item
	var result: Dictionary = session().call("remove_line_in", RegionWorkspace.session, RegionWorkspace.region, id)
	if not result.get("ok", false):
		show_error(result)
		return result
	_after_change()
	# 「{種類}（{長さ} km）を撤去しました。」
	status.text = tr("transport.result.removed") % [Map.kind_name(str(line.get("kind", ""))), Map._km(float(line.get("length_km", 0)))] if not line.is_empty() else ""
	status.theme_type_variation = "MutedLabel"
	return result


## The catalog sentence of a refusal (design 3); other refusals carry the
## catalog text the native session chose.
static func error_text(result: Dictionary, line_kind: String) -> String:
	var error: Dictionary = result.get("error", {})
	if str(error.get("kind", "")) == "transport":
		match str(error.get("code", "")):
			"no_line_route": return str(TranslationServer.translate("transport.error.no_route")) % Map.kind_name(line_kind)
			"no_pipe": return str(TranslationServer.translate("transport.error.no_pipe")) % cargo_name(str(error.get("cargo", "")))
			"line_in_use": return str(TranslationServer.translate("transport.error.in_use"))
	return str(error.get("message", TranslationServer.translate("region.result.text")))


func show_error(result: Dictionary) -> void:
	status.text = error_text(result, kind_code())
	status.theme_type_variation = "DangerLabel"
