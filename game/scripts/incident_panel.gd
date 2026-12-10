extends PanelContainer
## ACID2e 「事故の記録」: safety incident ledger opened from the research
## notebook. Reads recorded incidents across all established regions and
## presents the 9 columns with only applicable, uninstalled mitigation advice.
const View = preload("res://scripts/research_notebook.gd")
const Bar = preload("res://scripts/sandbox_bar.gd")
const RADIOACTIVE_TYPE_KEYS := {
	"radioactive_spill": "incident_log.type.radioactive_spill",
	"radioactive_dust": "incident_log.type.radioactive_dust",
}
# ENV2: leaks of the chlorosilane works and the fluoride works.
const LEAK_TYPE_KEYS := {
	"chlorosilane_leak": "incident_log.type.chlorosilane_leak",
	"fluoride_leak": "incident_log.type.fluoride_leak",
}
const LEAK_NAME_KEYS := {
	"chlorosilane_leak": "works.name.chlorosilane_works",
	"fluoride_leak": "works.name.fluoride_works",
}
const CAUSE_KEYS := {
	"equipment_failure": "incident.cause.equipment_failure",
	"external_fire": "incident.cause.external_fire",
	"transport_accident": "incident.cause.transport_accident",
}
const DAMAGE_KEYS := {
	"minor": "works.damage.minor",
	"major": "works.damage.major",
}
const ADVICE_KEYS := {
	"lightning_conductor": "incident_log.advice.lightning_conductor",
	"earth_mound": "incident_log.advice.earth_mound",
	"reduce_stock": "incident_log.advice.reduce_stock",
	"separate_storage": "incident_log.advice.separate_storage",
	"masonry": "incident_log.advice.masonry",
	"bund": "incident_log.advice.bund",
	# POLY1d-3: the carbon disulfide works'.
	"water_seal_tank": "incident_log.advice.water_seal_tank",
	"ventilation_isolation": "incident_log.advice.ventilation_isolation",
	# NUC1f: a nuclear works'.
	"drip_tray": "incident_log.advice.drip_tray",
	"dust_enclosure": "incident_log.advice.dust_enclosure",
	# ENV2: the leaking works'.
	"seal_joints": "incident_log.advice.seal_joints",
}


static func open(parent: Node) -> Control:
	var panel := new()
	panel.theme = preload("res://themes/instrument.tres")
	panel.name = "IncidentLogPanel"
	preload("res://scripts/overlay_panel.gd").mount(parent, panel)
	return panel


func _ready() -> void:
	var shell := View.column(self)
	shell.add_theme_constant_override("separation", 10)
	var header := View.row(shell)
	header.add_child(View.label(tr("incident_log.title"), "PanelTitle"))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var close := View.button(header, tr("recovery_panel.ready.button"), func():
		get_parent().queue_free())
	close.name = "CloseIncidentPanel"
	var scroll := View.scrollbox(shell)
	scroll.custom_minimum_size = Vector2(960, 420)
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	var content := View.column(scroll)
	content.name = "IncidentTable"
	content.add_theme_constant_override("separation", 8)
	var cols := [
		tr("incident_log.col_day"),
		tr("incident_log.col_facility"),
		tr("incident_log.col_cause"),
		tr("incident_log.col_lost"),
		tr("incident_log.col_damage"),
		tr("incident_log.col_nearby"),
		tr("incident_log.col_compensation"),
		tr("incident_log.col_release"),
		tr("incident_log.col_advice"),
	]
	var grid := GridContainer.new()
	grid.name = "IncidentGrid"
	grid.columns = cols.size()
	grid.add_theme_constant_override("h_separation", 14)
	grid.add_theme_constant_override("v_separation", 8)
	content.add_child(grid)
	for title in cols:
		grid.add_child(View.label(title, "SectionTitle"))
	var read: Dictionary = {}
	if SandboxWorkspace.active and SandboxWorkspace.session != null:
		read = SandboxWorkspace.session.call("incidents_in", RegionWorkspace.session)
	var rows: Array = read.get("incidents", []) if read.get("ok", false) else []
	if rows.is_empty():
		var empty := View.label(tr("incident_log.empty"), "MutedLabel", true)
		empty.name = "IncidentEmpty"
		content.add_child(empty)
		return
	for inc: Dictionary in rows:
		grid.add_child(View.label(tr("region.refresh.day_label_text") % int(inc.get("day", 0)), "MonoLabel"))
		grid.add_child(View.label(_facility_label(inc), "", true))
		grid.add_child(View.label(tr(str(CAUSE_KEYS.get(str(inc.get("cause", "equipment_failure")), "incident.cause.equipment_failure"))), ""))
		var lost := float(inc.get("lost_kg", 0.0))
		grid.add_child(View.label((Bar.mass_number(lost) + " kg") if lost > 0.0 else "—", "MonoLabel"))
		grid.add_child(View.label(tr(str(DAMAGE_KEYS.get(str(inc.get("damage", "minor")), "works.damage.minor"))), ""))
		var nearby := int(inc.get("nearby_damaged", 0))
		grid.add_child(View.label(str(nearby) if nearby > 0 else "0", "MonoLabel"))
		var comp := int(inc.get("city_compensation_silver", 0))
		grid.add_child(View.label(Bar.money(comp) if comp > 0 else "—", "MonoLabel"))
		var release_text: String = tr("incident_log.release") % [
			Bar.mass_number(float(inc.get("air_emitted_kg", 0.0))),
			Bar.mass_number(float(inc.get("land_emitted_kg", 0.0))),
			Bar.mass_number(float(inc.get("river_emitted_kg", 0.0))),
		]
		# ENV2S: a leak's downwind city (only a leak record has the field; null: no city downwind).
		if inc.has("ground_ug_m3"):
			var ground: Variant = inc.get("ground_ug_m3")
			release_text += "\n" + (tr("incident_log.ground") % _ug_number(float(ground)) if ground != null else tr("incident_log.ground_none"))
		grid.add_child(View.label(release_text, "MonoLabel", true))
		var advice_codes: Array = inc.get("advice", [])
		var advice_lines: Array[String] = []
		for code in advice_codes:
			var akey := str(ADVICE_KEYS.get(str(code), ""))
			if not akey.is_empty():
				advice_lines.append(tr(akey))
		grid.add_child(View.label("\n".join(advice_lines) if not advice_lines.is_empty() else "—", "NoteLabel", true))


static func _ug_number(value: float) -> String:
	return Bar.grouped(str(roundi(value))) if absf(value) >= 10.0 else "%.2f" % value


static func _facility_label(inc: Dictionary) -> String:
	var reg := RegionWorkspace.region_name(int(inc.get("region", 1)))
	var fkind := str(inc.get("kind", ""))
	var name_key := "mine.panel.heading"
	if fkind == "magazine":
		name_key = "works.name.powder_magazine"
	elif fkind == "refinery":
		name_key = "works.name.refinery"
	elif fkind == "distillery":
		name_key = "works.name.alcohol_distillery"
	elif fkind == "solvent_works":
		name_key = "works.name.solvent_works"
	elif fkind == "cs2_works":
		name_key = "works.name.carbon_disulfide_works"
	elif RADIOACTIVE_TYPE_KEYS.has(fkind):
		name_key = "works.name.nuclear_works"
	elif LEAK_NAME_KEYS.has(fkind):
		name_key = LEAK_NAME_KEYS[fkind]
	var said := str(TranslationServer.translate("incident_log.facility")) % [reg, str(TranslationServer.translate(name_key))]
	# NUC1S: which of the two accidents it was.
	if RADIOACTIVE_TYPE_KEYS.has(fkind):
		said += "\n" + str(TranslationServer.translate(RADIOACTIVE_TYPE_KEYS[fkind]))
	if LEAK_TYPE_KEYS.has(fkind):
		said += "\n" + str(TranslationServer.translate(LEAK_TYPE_KEYS[fkind]))
	return said
