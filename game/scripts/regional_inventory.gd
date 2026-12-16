extends VBoxContainer
## Read-only regional DTOs; all material transfers remain native transactions.
const View = preload("res://scripts/research_notebook.gd")
## PET1d, POLY1e: the wares sold from works' warehouses (warehouse item and
## ware code) and their market's words.
const PETROLEUM_WARES := {
	# GEO1d-5: the porcelain market (the warehouse's item of the same name).
	"porcelain": {"node": "Porcelain", "title": "regional_inventory.porcelain_market.incumbents_title", "market": "works.item.porcelain"},
	"lamp_oil": {"node": "LampOil", "title": "regional_inventory.lamp_oil_market.incumbents_title", "market": "works.market_item.lamp_oil"},
	"paraffin_wax": {"node": "ParaffinWax", "title": "regional_inventory.paraffin_wax_market.incumbents_title", "market": "works.market_item.paraffin_wax"},
	"naphtha": {"node": "Naphtha", "title": "regional_inventory.naphtha_market.incumbents_title", "market": "works.market_item.naphtha"},
	"rubber_goods": {"node": "RubberGoods", "title": "regional_inventory.rubber_goods_market.incumbents_title", "market": "works.item.rubber_goods"},
	"ebonite": {"node": "Ebonite", "title": "regional_inventory.ebonite_market.incumbents_title", "market": "works.item.ebonite"},
	# POLY1c-3.
	"phenolic_resin": {"node": "PhenolicResin", "title": "regional_inventory.phenolic_resin_market.incumbents_title", "market": "works.item.phenolic_resin"},
	"casein_plastic": {"node": "CaseinPlastic", "title": "regional_inventory.casein_plastic_market.incumbents_title", "market": "works.item.casein_plastic"},
	# FERM1-3.
	"ethanol": {"node": "Ethanol", "title": "regional_inventory.ethanol_market.incumbents_title", "market": "works.item.ethanol"},
	"acetic_acid": {"node": "AceticAcid", "title": "regional_inventory.acetic_acid_market.incumbents_title", "market": "works.item.acetic_acid"},
	"pressed_yeast": {"node": "PressedYeast", "title": "regional_inventory.pressed_yeast_market.incumbents_title", "market": "works.item.pressed_yeast"},
	# POLY1d-3: the markets 「再生セルロースの繊維」 and 「セロハン」.
	"rayon_fiber": {"node": "RayonFiber", "title": "regional_inventory.rayon_fiber_market.incumbents_title", "market": "works.market_item.rayon_fiber"},
	"cellophane": {"node": "Cellophane", "title": "regional_inventory.cellophane_market.incumbents_title", "market": "works.market_item.cellophane"},
	# MET3S: the lead market (the warehouse's item is the bullion, 「粗鉛」).
	"lead": {"node": "Lead", "title": "regional_inventory.lead_market.incumbents_title", "market": "works.market_item.lead", "item": "lead_bullion"},
	# MET4S: the zinc market.
	"zinc": {"node": "Zinc", "title": "works.item.zinc", "market": "works.item.zinc"},
	# MET5S: the tin, bronze, tinplate, mercury and vermilion markets.
	"tin": {"node": "Tin", "title": "works.item.tin", "market": "works.item.tin"},
	"bronze": {"node": "Bronze", "title": "works.item.bronze", "market": "works.item.bronze"},
	"tinplate": {"node": "Tinplate", "title": "works.item.tinplate", "market": "works.item.tinplate"},
	"mercury": {"node": "Mercury", "title": "works.item.mercury", "market": "works.item.mercury"},
	"vermilion": {"node": "Vermilion", "title": "works.item.vermilion", "market": "works.item.vermilion"},
	# MET2S-2: the refined copper and bluestone markets (the warehouse's items of the same names).
	"refined_copper": {"node": "RefinedCopper", "title": "regional_inventory.refined_copper_market.incumbents_title", "market": "works.market_item.refined_copper"},
	"bluestone": {"node": "Bluestone", "title": "regional_inventory.bluestone_market.incumbents_title", "market": "works.market_item.bluestone"},
	# MET3S-2: the litharge market (the warehouse's item of the same name).
	"litharge": {"node": "Litharge", "title": "regional_inventory.litharge_market.incumbents_title", "market": "works.market_item.litharge"},
	# FERM2-4: the pharmaceutical, solvent and sugar markets.
	"salicylic_acid": {"node": "SalicylicAcid", "title": "regional_inventory.salicylic_acid_market.incumbents_title", "market": "works.item.salicylic_acid"},
	"aspirin": {"node": "Aspirin", "title": "regional_inventory.aspirin_market.incumbents_title", "market": "works.item.aspirin"},
	"acetanilide": {"node": "Acetanilide", "title": "regional_inventory.acetanilide_market.incumbents_title", "market": "works.item.acetanilide"},
	"ether": {"node": "Ether", "title": "regional_inventory.ether_market.incumbents_title", "market": "works.item.ether"},
	"chloroform": {"node": "Chloroform", "title": "regional_inventory.chloroform_market.incumbents_title", "market": "works.item.chloroform"},
	"granulated_sugar": {"node": "GranulatedSugar", "title": "regional_inventory.granulated_sugar_market.incumbents_title", "market": "works.item.granulated_sugar"},
	# FERM3S: the glue, gelatin, starch (the warehouse's dried starch) and preserved food markets.
	"animal_glue": {"node": "AnimalGlue", "title": "works.item.animal_glue", "market": "works.item.animal_glue"},
	"edible_gelatin": {"node": "EdibleGelatin", "title": "works.item.edible_gelatin", "market": "works.item.edible_gelatin"},
	"starch": {"node": "Starch", "title": "works.market_item.starch", "market": "works.market_item.starch", "item": "dried_starch"},
	"preserved_food": {"node": "PreservedFood", "title": "works.item.preserved_food", "market": "works.item.preserved_food"},
	# ADV1S: the field-j works' markets.
	"accumulator": {"node": "Accumulator", "title": "regional_inventory.accumulator_market.incumbents_title", "market": "works.item.accumulator"},
	"photo_paper": {"node": "PhotoPaper", "title": "regional_inventory.photo_paper_market.incumbents_title", "market": "works.item.photo_paper"},
	"silicon_metal": {"node": "SiliconMetal", "title": "regional_inventory.silicon_metal_market.incumbents_title", "market": "works.item.silicon_metal"},
	"silicon_carbide": {"node": "SiliconCarbide", "title": "regional_inventory.silicon_carbide_market.incumbents_title", "market": "works.item.silicon_carbide"},
	"chlorosilane": {"node": "Chlorosilane", "title": "regional_inventory.chlorosilane_market.incumbents_title", "market": "works.item.chlorosilane"},
	# NUC1S / ELEC4S.
	"uranium_yellow": {"node": "UraniumYellow", "title": "works.item.uranium_yellow", "market": "works.item.uranium_yellow"},
	"thorium_nitrate": {"node": "ThoriumNitrate", "title": "works.item.thorium_nitrate", "market": "works.item.thorium_nitrate"},
	"rare_earth_oxalate": {"node": "RareEarthOxalate", "title": "works.item.rare_earth_oxalate", "market": "works.item.rare_earth_oxalate"},
	"radium_chloride": {"node": "RadiumChloride", "title": "works.item.radium_chloride", "market": "works.item.radium_chloride"},
	"aluminium": {"node": "Aluminium", "title": "works.item.aluminium", "market": "works.item.aluminium"},
}
## The market notes of a ware besides the generic two.
const WARE_NOTE_KEYS := {
	"lamp_oil": ["regional_inventory.lamp_oil_market.note_standard", "regional_inventory.lamp_oil_market.note_unmeasured"],
	"rubber_goods": ["regional_inventory.rubber_goods_market.note_incumbents"],
	"ebonite": ["regional_inventory.ebonite_market.note_incumbents"],
	"phenolic_resin": ["regional_inventory.phenolic_resin_market.note_incumbents"],
	"casein_plastic": ["regional_inventory.casein_plastic_market.note_incumbents"],
	"ethanol": ["regional_inventory.ethanol_market.note_incumbents"],
	"acetic_acid": ["regional_inventory.acetic_acid_market.note_incumbents"],
	"pressed_yeast": ["regional_inventory.pressed_yeast_market.note_incumbents"],
	"rayon_fiber": ["regional_inventory.rayon_fiber_market.note_incumbents"],
	"cellophane": ["regional_inventory.cellophane_market.note_incumbents"],
	"lead": ["regional_inventory.lead_market.note_sale"],
	"litharge": ["regional_inventory.litharge_market.note_buyers"],
	"salicylic_acid": ["regional_inventory.pharma_market.note_spec", "regional_inventory.salicylic_acid_market.note_buyers"],
	"aspirin": ["regional_inventory.pharma_market.note_spec", "regional_inventory.aspirin_market.note_buyers"],
	"acetanilide": ["regional_inventory.pharma_market.note_spec", "regional_inventory.acetanilide_market.note_buyers"],
	"ether": ["regional_inventory.pharma_market.note_spec", "regional_inventory.ether_market.note_buyers"],
	"chloroform": ["regional_inventory.pharma_market.note_spec", "regional_inventory.chloroform_market.note_buyers"],
	"granulated_sugar": ["regional_inventory.granulated_sugar_market.note_buyers"],
	"animal_glue": ["regional_inventory.animal_glue_market.note_grade"],
	"preserved_food": ["regional_inventory.preserved_food_market.note_meat"],
	"uranium_yellow": ["works.nuc.buyer.uranium_yellow"],
	"thorium_nitrate": ["works.nuc.buyer.thorium_nitrate"],
	"rare_earth_oxalate": ["works.nuc.buyer.rare_earth_oxalate"],
	"radium_chloride": ["works.nuc.buyer.radium_chloride"],
	"aluminium": ["works.al.market_note"],
}
const Bar = preload("res://scripts/sandbox_bar.gd")
const Formula = preload("res://scripts/formula_display.gd")
const ContactorPicker = preload("res://scripts/contactor_picker.gd")
const MinePanel = preload("res://scripts/mine_panel.gd")
const MetallurgyPanel = preload("res://scripts/metallurgy_panel.gd")
const WorksPanel = preload("res://scripts/works_panel.gd")
## ECON5: the works' wood items the city's merchant buys as raw goods (the
## mines' cargos and ore lots carry `raw_sale` in their views).
const RAW_ITEMS := ["wood", "wood_broadleaf", "wood_conifer"]
## Factory status codes from the regional view -> catalog keys (OPS1:
## "stopped" is a stop for lack of silver; paused/reassembling are the
## player's 「休止」 and the crew reassembled after 「再開」).
const STATUS_KEYS := {"running": "regional_inventory.refresh.running", "waiting": "regional_inventory.refresh.waiting", "stopped": "factory_operation.status.stopped_funds", "paused": "factory_operation.status.paused", "reassembling": "factory_operation.status.reassembling"}
## OPS1 reason codes (saved by the native session) -> catalog sentences.
const REASON_KEYS := {"water": "factory_operation.reason.water", "unavailable": "factory_operation.reason.unavailable", "deposit": "factory_operation.reason.deposit", "freight_capacity": "factory_operation.reason.freight_capacity", "purchase_funds": "factory_operation.reason.purchase_funds", "in_transit": "factory_operation.reason.in_transit", "operating_funds": "factory_operation.reason.operating_funds", "missing": "regional_inventory.refresh.label_10", "arrived_today": "factory_operation.reason.arrived_today", "road_flooded": "factory_operation.reason.road_flooded", "intake_salted": "factory_operation.reason.intake_salted", "outside_cap": "factory_operation.reason.outside_cap"}
## Reasons that inform rather than warn (the lot is on its way or came today).
const NOTE_REASONS := ["in_transit", "arrived_today"]
## UI2: daily streams below 0.005 kg (those rounding to 0.00 kg) collapse into one trace line.
const TRACE_THRESHOLD_KG := 0.005
## UI2: single table mapping chemical species (conventional formula|charge) to ja.csv keys.
const SPECIES_KEYS := {
	"H2O|0": "regional_inventory.species.h2o",
	"CO2|0": "regional_inventory.species.co2",
	"NH3|0": "regional_inventory.species.nh3",
	"HCl|0": "regional_inventory.species.hcl",
	"NaCl|0": "regional_inventory.species.nacl",
	"CaCl2|0": "regional_inventory.species.cacl2",
	"MgCl2|0": "regional_inventory.species.mgcl2",
	"NH4Cl|0": "regional_inventory.species.nh4cl",
	"KCl|0": "regional_inventory.species.kcl",
	"Na2CO3|0": "regional_inventory.species.na2co3",
	"NaHCO3|0": "regional_inventory.species.nahco3",
	"CaCO3|0": "regional_inventory.species.caco3",
	"MgCO3|0": "regional_inventory.species.mgco3",
	"Ca(OH)2|0": "regional_inventory.species.ca_oh_2",
	"Mg(OH)2|0": "regional_inventory.species.mg_oh_2",
	"CaO|0": "regional_inventory.species.cao",
	"CaSO4|0": "regional_inventory.species.caso4",
	"Na2SO4|0": "regional_inventory.species.na2so4",
	"MgSO4|0": "regional_inventory.species.mgso4",
	"CaS|0": "regional_inventory.species.cas",
	"Na|1": "regional_inventory.species.na_ion",
	"K|1": "regional_inventory.species.k_ion",
	"Ca|2": "regional_inventory.species.ca_ion",
	"Mg|2": "regional_inventory.species.mg_ion",
	"NH4|1": "regional_inventory.species.nh4_ion",
	"H|1": "regional_inventory.species.h_ion",
	"Cl|-1": "regional_inventory.species.cl_ion",
	"SO4|-2": "regional_inventory.species.so4_ion",
	"CO3|-2": "regional_inventory.species.co3_ion",
	"HCO3|-1": "regional_inventory.species.hco3_ion",
	"OH|-1": "regional_inventory.species.oh_ion",
	"C|0": "regional_inventory.species.c",
	"HSO4|-1": "regional_inventory.species.hso4_ion",
	"N2|0": "regional_inventory.species.n2",
	"O2|0": "regional_inventory.species.o2",
	"NaHSO4|0": "regional_inventory.species.nahso4",
	"NO2|0": "regional_inventory.species.no2",
	"NO|0": "regional_inventory.species.no",
	"N2O|0": "regional_inventory.species.n2o",
	"SO2|0": "regional_inventory.species.so2",
	"NOHSO4|0": "regional_inventory.species.nohso4",
	"FeS2|0": "RUST_REGIONAL_MATERIAL_PYRITE",
	"Fe2O3|0": "regional_inventory.cinder",
	"C3H8O3|0": "regional_inventory.species.glycerol",
}
## UI2.1: phase suffixes shown only when the same substance appears in 2+ phases in one list.
const PHASE_KEYS := {
	"gas": "regional_inventory.phase.gas",
	"liquid": "regional_inventory.phase.liquid",
	"aqueous": "regional_inventory.phase.aqueous",
	"solid": "regional_inventory.phase.solid",
}
var selected_factory := -1
## Planet region of this panel: 0 follows 「表示中の地域」 (the region screens);
## the facility screen fixes region 1, the central laboratory's pilot (W3).
var fixed_region := 0
var status: Label
var factory_rows: VBoxContainer
var factory_details: VBoxContainer
var warehouse_rows: VBoxContainer
var _market_receipt := ""
var _export_receipt := ""
## PERF4: a screen that refreshes this panel itself (the region screens) sets
## this before adding it: the panel then neither refreshes on its own at
## `_ready` nor listens to `SandboxWorkspace.changed` (the screen's own refresh
## already ends in `refresh`), so one change builds the rows once.
var driven := false
## How many times the rows were built (a test counts them: PERF4 builds them once per change).
var refreshes := 0

func _ready() -> void:
	name = "RegionalInventory"
	add_child(View.label(tr("regional_inventory.ready.label"), "SectionTitle"))
	factory_rows = View.column(self)
	factory_rows.name = "RegionalFactories"
	factory_details = View.column(self)
	factory_details.name = "RegionalFactoryDetails"
	add_child(HSeparator.new())
	add_child(View.label(tr("regional_inventory.ready.label_2"), "SectionTitle"))
	warehouse_rows = View.column(self)
	warehouse_rows.name = "WarehouseRows"
	status = View.label("", "NoteLabel", true)
	status.name = "WarehouseStatus"
	add_child(status)
	if driven: return
	SandboxWorkspace.changed.connect(refresh)
	refresh()

func refresh() -> void:
	if not is_inside_tree() or warehouse_rows == null: return
	# PERF4b: the three row boxes are rebuilt while hidden.
	View.build_hidden([factory_rows, factory_details, warehouse_rows], _refresh_rows)

func _refresh_rows() -> void:
	refreshes += 1
	# W3: the shown region's factories, warehouse and city.
	var state: Dictionary = SandboxWorkspace.regional_state(shown_region()) if SandboxWorkspace.active else {}
	View.clear(factory_rows)
	View.clear(factory_details)
	View.clear(warehouse_rows)
	var factories: Array = state.get("factories", [])
	if selected_factory < 0 and not factories.is_empty(): selected_factory = int(factories[0].id)
	for factory: Dictionary in factories:
		var id := int(factory.id)
		var method := method_name(str(factory.get("method_code", "")))
		var condition := tr(STATUS_KEYS.get(str(factory.get("status", "")), "factory_operation.status.stopped_funds"))
		# OPS1: each factory's row holds its 「休止」 or 「再開」 button.
		var row := HBoxContainer.new()
		row.name = "FactoryRow_%d" % id
		factory_rows.add_child(row)
		var button := View.button(row, "%s · %s" % [method, condition], select_factory.bind(id))
		button.name = "RegionalFactory_%d" % id
		button.toggle_mode = true
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.set_pressed_no_signal(id == selected_factory)
		var paused := str(factory.get("status", "")) == "paused"
		var action := View.button(row, tr("factory_operation.button.resume") if paused else tr("factory_operation.button.pause"), confirm_factory_command.bind(id, paused))
		action.name = ("FactoryResume_%d" if paused else "FactoryPause_%d") % id
		# OPS1: why the factory is not running, one line per cause, under its status.
		var lines := reason_lines(factory)
		if not lines.is_empty():
			var reasons := VBoxContainer.new()
			reasons.name = "FactoryReasons_%d" % id
			reasons.add_theme_constant_override("separation", 2)
			var indent := MarginContainer.new()
			indent.add_theme_constant_override("margin_left", 12)
			indent.add_child(reasons)
			factory_rows.add_child(indent)
			for line: Array in lines:
				reasons.add_child(View.label(str(line[0]), str(line[1]), true))
		if id != selected_factory: continue
		factory_details.add_child(View.label(tr("regional_inventory.refresh.label") % [float(factory.get("x_m", 0))/1000.0, float(factory.get("z_m", 0))/1000.0], "MonoLabel"))
		var f_method := str(factory.get("method_code", ""))
		if f_method == "saltworks":
			if bool(factory.get("has_actual_operation", false)) and factory.get("salt_kg_per_day") != null:
				for entry: Array in [
					["FactorySaltOutput_%d", "regional_inventory.saltworks.salt_per_day", float(factory.get("salt_kg_per_day", 0.0))],
					["FactorySaltBittern_%d", "regional_inventory.saltworks.bittern_per_day", float(factory.get("bittern_kg_per_day", 0.0))],
					["FactorySaltGypsum_%d", "regional_inventory.saltworks.gypsum_per_day", float(factory.get("gypsum_kg_per_day", 0.0))],
				]:
					var sw_line := View.label(tr(str(entry[1])) % quantity(float(entry[2])), "MonoLabel", true)
					sw_line.name = str(entry[0]) % id
					factory_details.add_child(sw_line)
			if factory.get("pond_area_m2") != null:
				var pond_line := View.label(tr("regional_inventory.saltworks.pond_area") % Bar.area_text(float(factory.pond_area_m2)), "MonoLabel", true)
				pond_line.name = "FactorySaltPondArea_%d" % id
				factory_details.add_child(pond_line)
		else:
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_2") % [Formula.format_formula(str(factory.get("component", "Na2CO3")), 0), quantity(float(factory.get("product_kg_per_day", 0)))], "MonoLabel", true))
		# CH1c-2: where a sulfate works takes its next acid.
		var acid_line := acid_supply_text(factory.get("acid_supply"), RegionWorkspace.city_name(shown_region()))
		if not acid_line.is_empty():
			var acid_label := View.label(acid_line, "NoteLabel", true)
			acid_label.name = "FactoryAcidSupply_%d" % id
			factory_details.add_child(acid_label)
		# MINE1b: where each of the works' feeds takes its next lot from.
		if SandboxWorkspace.active and SandboxWorkspace.session != null:
			var supplied: Dictionary = SandboxWorkspace.session.call("factory_supplies_in", RegionWorkspace.session, shown_region(), id)
			var supply_texts := supply_lines(supplied.get("supplies", []) if supplied.get("ok", false) else [], RegionWorkspace.city_name(shown_region()))
			for index in supply_texts.size():
				var supply_label := View.label(supply_texts[index], "NoteLabel", true)
				supply_label.name = "FactorySupply_%d_%d" % [id, index]
				factory_details.add_child(supply_label)
		# HP1d: where a soda works' makeup ammonia last came from.
		var makeup_text := ammonia_makeup_text(factory.get("ammonia_makeup"))
		if not makeup_text.is_empty():
			var makeup_label := View.label(makeup_text, "MonoLabel", true)
			makeup_label.name = "FactoryAmmoniaMakeup_%d" % id
			factory_details.add_child(makeup_label)
		# ECON2b-2: what the works last paid for merchant acid or ammonia.
		for entry: Array in merchant_average_lines(factory):
			var average_label := View.label(str(entry[1]), "MonoLabel", true)
			average_label.name = "FactoryMerchantAverage_%d_%s" % [id, str(entry[0])]
			factory_details.add_child(average_label)
		# P4c: a lead-chamber works' operating conditions and its recorded days.
		if str(factory.get("method_code", "")) == "lead_chamber":
			var acid_state: Dictionary = SandboxWorkspace.session.call("acid_state_in", RegionWorkspace.session, shown_region())
			var chamber_lines := lead_chamber_lines(acid_state, id)
			for index in chamber_lines.size():
				var chamber_label := View.label(chamber_lines[index], "NoteLabel" if index == 0 else "MonoLabel", true)
				chamber_label.name = ["FactoryLeadConditions_%d", "FactoryLeadActual_%d"][index] % id
				factory_details.add_child(chamber_label)
			# PET1c-2: the refiner washes with the works' own chamber acid.
			if SandboxWorkspace.active and float(factory.get("acid_stock_kg", 0.0)) > 0.0:
				var send := View.button(factory_details, tr("petroleum_lab.send"), _send_acid.bind(id, float(factory.acid_stock_kg)))
				send.name = "FactoryAcidSend_%d" % id
			# MET1c: a pyrite-fired works can keep its cinder for ironmaking.
			if bool(factory.get("pyrite_fired", false)):
				add_keep_cinder(factory, id)
			# HP1e-2: the chamber's nitre pot or ammonia.
			add_nox_choice(factory, id)
		if factory.get("hcl_absorber") is Dictionary:
			add_hcl_absorber(factory, id)
		for history: Dictionary in state.get("recovery_history", []):
			if int(history.factory_id) == id:
				var actual := View.label(str(history.display), "MonoLabel", true)
				actual.name = "FactoryRecoveryActual_%d" % id
				factory_details.add_child(actual)
		# R3c: 「実績の石灰石 {:.1} kg/t（第 {} 日〜第 {} 日）」 of the same days.
		for history: Dictionary in state.get("limestone_history", []):
			if int(history.factory_id) == id:
				var limestone := View.label(str(history.display), "MonoLabel", true)
				limestone.name = "FactoryLimestoneActual_%d" % id
				factory_details.add_child(limestone)
		var input_streams := stream_rows(factory.get("inputs", []))
		var emission_streams := stream_rows(factory.get("emissions", []))
		var multi_phases := multi_phase_keys(emission_streams.visible)
		for stream: Dictionary in input_streams.visible:
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_3") % [stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		for stream: Dictionary in emission_streams.visible:
			var species_key := "%s|%d" % [str(stream.get("component", "")), int(stream.get("charge", 0))]
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_4") % [stream_name(stream, multi_phases.has(species_key)), quantity(float(stream.get("kg_per_day", 0)))], "NoteLabel", true))
		var trace_count := int(input_streams.trace_count) + int(emission_streams.trace_count)
		if trace_count > 0:
			var trace_label := View.label(tr("regional_inventory.refresh.trace_streams") % trace_count, "NoteLabel", true)
			trace_label.name = "FactoryTraceStreams_%d" % id
			factory_details.add_child(trace_label)
		for entry: Dictionary in purification_lines(factory):
			var label := View.label(str(entry.text), str(entry.style), true)
			label.name = "FactoryPurification%s_%d" % [str(entry.suffix), int(factory.get("id", 0))]
			factory_details.add_child(label)
		if factory.get("ammonia_recovery_conditions") is Dictionary:
			var conditions: Dictionary = factory.ammonia_recovery_conditions
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_5"), "SectionTitle"))
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_6") % [float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))], "NoteLabel", true))
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_8") + ContactorPicker.design_text(conditions.absorber.get("contactor")), "NoteLabel", true))
		if factory.get("operating_cost_per_day") != null:
			factory_details.add_child(View.label(tr("regional_inventory.refresh.label_9") % Bar.money(int(factory.get("operating_cost_per_day", 0))), "MonoLabel", true))
		if factory.get("damaged") != null and factory.get("repair_silver") != null:
			var r_silver := int(factory.repair_silver)
			var r_btn := View.button(factory_details, tr("works.repair.button") % Bar.grouped(str(r_silver)), confirm_repair_factory.bind(id, r_silver))
			r_btn.name = "FactoryRepair_%d" % id
	# MET1d-1: the logging camps, charcoal kilns and coke ovens of the region.
	var works_read: Dictionary = SandboxWorkspace.session.call("works_in", RegionWorkspace.session, shown_region()) if SandboxWorkspace.active and SandboxWorkspace.session != null else {}
	if not works_read.get("ok", false): works_read = {}
	WorksPanel.take_crude_names(works_read.get("crude_sources", {}))
	if selected_factory < 0 and factories.is_empty() and not works_read.get("works", []).is_empty():
		selected_factory = int(works_read.works[0].works_id)
	WorksPanel.add_works_rows(factory_rows, factory_details, works_read, selected_factory, select_factory, shown_region())
	var lots: Array = state.get("warehouse", [])
	# MINE1b: the main components a mine brought and goods from other regions
	# wait in the same warehouse (items by their catalog names).
	var stock: Array = ore_stock(SandboxWorkspace.session.call("mines_in", RegionWorkspace.session, shown_region()) if SandboxWorkspace.active and SandboxWorkspace.session != null else {})
	var works_store: Array = works_read.get("store", [])
	if lots.is_empty() and stock.is_empty() and works_store.is_empty():
		warehouse_rows.add_child(View.label(tr("regional_inventory.refresh.label_11"), "MutedLabel"))
	else:
		warehouse_rows.add_child(View.label(tr("regional_inventory.refresh.label_12"), "MutedLabel"))
	for lot: Dictionary in lots:
		var component := str(lot.get("component", "Na2CO3"))
		var purity: Variant = lot.get("purity")
		var quality := "%.2f%%" % (float(purity) * 100.0) if purity != null else tr("regional_inventory.refresh.text")
		# CH1c-2: 「硫酸（{値}%）」 — the acid's strength is its name's part.
		if lot.get("h2so4_mass_fraction") != null:
			var acid_row := View.label("%s  %s" % [acid_text(float(lot.h2so4_mass_fraction)), quantity(float(lot.get("mass_kg", 0)))], "MonoLabel", true)
			acid_row.name = "WarehouseAcid"
			warehouse_rows.add_child(acid_row)
		else:
			var wh_row := View.label("%s  %s  %s" % [component_name(component, str(lot.get("label", ""))), quantity(float(lot.get("mass_kg", 0))), quality], "MonoLabel", true)
			if component == "NaCl": wh_row.name = "WarehouseSalt"
			warehouse_rows.add_child(wh_row)
		var button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_market.bind(component))
		button.name = "WarehouseSell_" + component
		if component == "Na2CO3":
			var export_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button_2"), sell_export.bind(component))
			export_button.name = "WarehouseExport_" + component
			# BAL6: a merchant whose freight to the remote market eats the price does not buy.
			if _merchant_refuses(state, component):
				export_button.disabled = true
				export_button.tooltip_text = not_bought_text(component)
			soda_market_rows(state)
		if component == "H2SO4":
			merchant_market_rows(state, "sulfuric_acid")
	# ECON1 screens 2–3: the soda-ash market also without soda ash in the warehouse.
	soda_market_rows(state)
	# ECON2b-2: the merchant's sulfuric acid and ammonia of the city.
	# HP1d: with liquid ammonia in the warehouse, the ammonia's block follows
	# its row (below), as the other wares' markets.
	var holds_ammonia := works_store.any(func(entry: Dictionary): return str(entry.get("item", "")) == "liquid_ammonia")
	for chemical: String in ["sulfuric_acid", "ammonia"]:
		if chemical == "ammonia" and holds_ammonia: continue
		merchant_market_rows(state, chemical)
	for item: Dictionary in stock:
		var ore_row := View.label("%s  %s" % [MinePanel.item_name(str(item.cargo)), quantity(float(item.kg))], "MonoLabel", true)
		ore_row.name = "WarehouseOre_" + str(item.cargo)
		warehouse_rows.add_child(ore_row)
		if bool(item.get("raw_sale", false)):
			add_raw_sale_button("WarehouseSell_ore_" + str(item.cargo), "depot:" + str(item.cargo), MinePanel.item_name(str(item.cargo)))
	# MET1c: whole-ore lots moved from a mine's yard (the cinder is above).
	var ore_lot_rows := ore_lots(SandboxWorkspace.session.call("mines_in", RegionWorkspace.session, shown_region()) if SandboxWorkspace.active and SandboxWorkspace.session != null else {})
	var lot_names := lot_names_with_places(ore_lot_rows)
	for index in ore_lot_rows.size():
		var lot: Dictionary = ore_lot_rows[index]
		var lot_row := View.label("%s  %s" % [lot_names[index], quantity(float(lot.kg))], "MonoLabel", true)
		lot_row.name = "WarehouseLot_" + str(lot.key).replace(":", "_")
		warehouse_rows.add_child(lot_row)
		if bool(lot.get("raw_sale", false)):
			add_raw_sale_button("WarehouseSellLot_" + str(lot.key).replace(":", "_"), "lot:" + str(lot.key), str(lot_names[index]))
	# MET1d-1: wood, charcoal, coke, tar and ammonia liquor of the works.
	for item: Dictionary in works_store:
		var item_row := View.label("%s  %s" % [WorksPanel.item_name(str(item.item)), quantity(float(item.kg))], "MonoLabel", true)
		item_row.name = "WarehouseWorks_" + str(item.item)
		warehouse_rows.add_child(item_row)
		# ECON5: the wood sells to the city's merchant as a raw good.
		if str(item.item) in RAW_ITEMS:
			add_raw_sale_button("WarehouseSell_" + str(item.item), "item:" + str(item.item), WorksPanel.item_name(str(item.item)))
		# HP1e-2: nitric acid sells on the city's nitric acid market (by its
		# HNO3), its incumbent producers under the row.
		if str(item.item) == "nitric_acid":
			var sell_hno3 := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_nitric_acid)
			sell_hno3.name = "WarehouseSell_nitric_acid"
			nitric_market_rows(state)
		# HP1d: liquid ammonia sells on the city's ammonia market (by its NH3),
		# its incumbent producers under the row.
		if str(item.item) == "liquid_ammonia":
			var sell_nh3 := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_ammonia)
			sell_nh3.name = "WarehouseSell_liquid_ammonia"
			merchant_market_rows(state, "ammonia")
		# MET1d-2: pig iron sells at the city market (by weight), the
		# incumbent producers under its row as soda ash's.
		if str(item.item) == "pig_iron":
			var sell_iron := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_pig_iron)
			sell_iron.name = "WarehouseSell_pig_iron"
			pig_iron_market_rows(works_read)
		# CER1d: glass and quicklime sell at the city market (by weight; glass
		# with its grade), their incumbent producers under the row.
		if str(item.item) in ["glass", "quicklime"]:
			var ware := "glass" if str(item.item) == "glass" else "lime"
			var sell_ware_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_ware.bind(ware))
			sell_ware_button.name = "WarehouseSell_" + str(item.item)
			ware_market_rows(works_read, ware)
		# ELEC2d: bleaching powder (by its available chlorine) and caustic soda
		# or the cell liquor (by pure NaOH) sell at the city market.
		if str(item.item) == "bleaching_powder":
			var sell_bleach := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_elec_item.bind("bleaching_powder"))
			sell_bleach.name = "WarehouseSell_bleaching_powder"
			elec_market_rows(works_read, "bleaching_powder")
		if str(item.item) in ["caustic_soda", "caustic_liquor"]:
			var sell_caustic := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_elec_item.bind(str(item.item)))
			sell_caustic.name = "WarehouseSell_" + str(item.item)
			elec_market_rows(works_read, "caustic")
		if str(item.item) in ["superphosphate", "ammonium_sulfate", "precipitated_phosphate"]:
			var fert_item := str(item.item)
			var sell_fert_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_fertilizer_item.bind(fert_item))
			sell_fert_button.name = "WarehouseSell_" + fert_item
			fertilizer_market_rows(works_read)
		# MET1d-2b 「スラグを処分する（%s 銀）」 under the slag row.
		if str(item.item) == "slag":
			var dispose_slag := View.button(warehouse_rows, tr("works.slag.dispose") % Bar.grouped(str(int(works_read.get("slag_disposal_silver", 0)))), dispose_works_slag)
			dispose_slag.name = "WarehouseDispose_slag"
		# FAT1d: soap sells at the city market; mud-and-scum can be disposed of.
		if str(item.item) == "soap":
			var sell_soap_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_soap)
			sell_soap_button.name = "WarehouseSell_soap"
			soap_market_rows(works_read)
		# FAT1e: crude glycerin sells at the city market (its price by the
		# buyer's measure of the glycerol in it).
		if str(item.item) == "crude_glycerin":
			var sell_glycerin_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_glycerin)
			sell_glycerin_button.name = "WarehouseSell_crude_glycerin"
			glycerin_market_rows(works_read)
		# PET1d: lamp oil, paraffin wax and naphtha sell at the city market.
		if PETROLEUM_WARES.has(str(item.item)):
			var sell_petroleum_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_petroleum.bind(str(item.item)))
			sell_petroleum_button.name = "WarehouseSell_" + str(item.item)
			petroleum_market_rows(works_read, str(item.item))
		# FERM3S: the dried starch sells on the starch market.
		if str(item.item) == "dried_starch":
			var sell_starch_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_petroleum.bind("starch"))
			sell_starch_button.name = "WarehouseSell_dried_starch"
			petroleum_market_rows(works_read, "starch")
		# MET3S: the lead bullion sells on the lead market (by its weight; the
		# silver in it is not paid for).
		if str(item.item) == "lead_bullion":
			var sell_lead_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_petroleum.bind("lead"))
			sell_lead_button.name = "WarehouseSell_lead_bullion"
			petroleum_market_rows(works_read, "lead")
		# MET3S-2: the silver bullion goes to the mint (up to its day's cap); the poor lead sells
		# as lead.
		if str(item.item) == "silver_bullion":
			var mint_heading := View.label(tr("regional_inventory.mint_sale.heading"), "SectionTitle", true)
			mint_heading.name = "MintSaleHeading"
			warehouse_rows.add_child(mint_heading)
			var sell_mint_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_silver_bullion.bind(float(item.kg)))
			sell_mint_button.name = "WarehouseSell_silver_bullion"
			_market_note("MintSaleNote", "regional_inventory.mint_sale.note")
			var room := View.label(tr("regional_inventory.mint_sale.room") % Bar.mass_number(float(works_read.get("silver_mint_room_kg", 0.0))), "MonoLabel", true)
			room.name = "MintSaleRoom"
			warehouse_rows.add_child(room)
		if str(item.item) == "poor_lead":
			var sell_poor_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_poor_lead)
			sell_poor_button.name = "WarehouseSell_poor_lead"
		# MET2S-2: the cement copper and the blister go to the outside refiners, the anode
		# slime to the merchant (as much as the day's cap takes).
		if str(item.item) in COPPER_TRADE:
			var trade: Dictionary = COPPER_TRADE[str(item.item)]
			var heading := View.label(tr(str(trade.heading)), "SectionTitle", true)
			heading.name = "CopperSaleHeading_" + str(item.item)
			warehouse_rows.add_child(heading)
			var sell_copper_button := View.button(warehouse_rows, tr("regional_inventory.copper_sale.button"), sell_copper_item.bind(str(item.item), float(item.kg)))
			sell_copper_button.name = "WarehouseSell_" + str(item.item)
			_market_note("CopperSaleNote_" + str(item.item), str(trade.note))
		# ORG1f-2: the alizarin paste sells on the dye market (by its alizarin)
		# and goes to the dyeing bench.
		if str(item.item) == "alizarin_paste":
			var sell_dye_button := View.button(warehouse_rows, tr("regional_inventory.refresh.button"), sell_dye)
			sell_dye_button.name = "WarehouseSell_alizarin_paste"
			var send_paste_button := View.button(warehouse_rows, tr("petroleum_lab.send"), _send_paste.bind(float(item.kg)))
			send_paste_button.name = "WarehouseSend_alizarin_paste"
			dye_market_rows(works_read)
		if str(item.item) == "mud_scum":
			var dispose_mud := View.button(warehouse_rows, tr("works.soap.dispose") % Bar.grouped(str(int(works_read.get("mud_scum_disposal_silver", 0)))), dispose_works_mud_scum)
			dispose_mud.name = "WarehouseDispose_mud_scum"
	pig_iron_market_rows(works_read)
	for ware in ["glass", "lime"]: ware_market_rows(works_read, ware)
	for ware in ["bleaching_powder", "caustic"]: elec_market_rows(works_read, ware)
	glycerin_market_rows(works_read)
	fertilizer_market_rows(works_read)
	soap_market_rows(works_read)
	rubber_import_rows(works_read)
	milk_order_rows(works_read)
	crop_order_rows(works_read)
	animal_order_rows(works_read)
	for ware: String in PETROLEUM_WARES: petroleum_market_rows(works_read, ware)
	dye_market_rows(works_read)
	# HP1e-2: the nitric acid market once it runs, and the nitre order.
	nitric_market_rows(state)
	nitre_purchase_rows(works_read)
	explosive_purchase_rows(works_read)
	# ECON4e: each market's price origin and the new methods (a new game only), the merchants' yearly limits.
	var new_methods: Variant = state.get("new_methods")
	if new_methods is Dictionary: econ4e_origin_rows(new_methods)
	econ4e_merchant_rows(state.get("merchant_limits", []))
	# ECON3: the era of the prices, under any market shown.
	if not warehouse_rows.find_children("*Incumbents*", "", false, false).is_empty():
		_market_note("MarketPriceEraNote", "regional_inventory.market.price_era")
		if new_methods is Dictionary: _market_note("MarketNewMethodNote", "regional_inventory.market.new_method_note")
	var receipt: Variant = _latest_sale(false)
	if receipt is Dictionary and JSON.stringify(receipt) != _market_receipt:
		_market_receipt = JSON.stringify(receipt)
		status.text = sale_notice(str(receipt.component), tr("regional_inventory.refresh.status_text") % [component_name(str(receipt.component)), quantity(float(receipt.mass_kg)), Bar.money(int(receipt.amount))])
	var export_receipt: Variant = _latest_sale(true)
	if export_receipt is Dictionary and JSON.stringify(export_receipt) != _export_receipt:
		_export_receipt = JSON.stringify(export_receipt)
		status.text = sale_notice(str(export_receipt.component), tr("regional_inventory.refresh.status_text_2") % [component_name(str(export_receipt.component)), quantity(float(export_receipt.mass_kg)), Bar.grouped(str(int(export_receipt.amount)))])

## TXT1: a sale's notice; glycerin's mass and price count its pure glycerol,
## and (ORG1f-2) the dye's its alizarin.
func sale_notice(component: String, text: String) -> String:
	if component == "glycerin":
		return text + "\n" + tr("works.glycerin.sell_pure_note")
	if component == "dye":
		return text + "\n" + tr("regional_inventory.dye_market.note_unit")
	return text

func shown_region() -> int:
	return fixed_region if fixed_region > 0 else RegionWorkspace.region

## The shown region's newest arrived sale at its city (market or merchant).
func _latest_sale(exported: bool) -> Variant:
	if not SandboxWorkspace.active: return null
	for sale: Dictionary in SandboxWorkspace.state().get("latest_sales", []):
		if int(sale.get("region", 1)) == shown_region() and bool(sale.get("exported", false)) == exported:
			return sale
	return null

## BAL6: the shown region's merchant does not buy `component`.
func _merchant_refuses(state: Dictionary, component: String) -> bool:
	for item: Dictionary in state.get("exports", []):
		if str(item.get("component", "")) == component:
			return float(item.get("export_price_per_kg", 0.0)) <= 0.0
	return false

## ECON1 screens 2–3 (docs/design/econ1-screens.md): the soda-ash market's
## incumbent producers and the remote market under the soda-ash row of the
## warehouse. Nothing for a save still priced by P7 (no incumbent data).
func soda_market_rows(state: Dictionary) -> void:
	if warehouse_rows.find_child("SodaIncumbentsTitle", false, false) != null: return
	var market := {}
	for item: Dictionary in state.get("market", []):
		if str(item.get("component", "")) == "Na2CO3": market = item
	var merchant := {}
	for item: Dictionary in state.get("exports", []):
		if str(item.get("component", "")) == "Na2CO3": merchant = item
	var incumbents: Variant = market.get("incumbent_supply_previous_day_kg")
	var remote: Variant = merchant.get("remote_supplied_today_kg")
	if incumbents == null and remote == null: return
	var title := View.label(tr("regional_inventory.soda_market.incumbents_title"), "SectionTitle")
	title.name = "SodaIncumbentsTitle"
	warehouse_rows.add_child(title)
	if incumbents != null:
		var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
		var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(incumbents)), share], "MonoLabel", true)
		row.name = "SodaIncumbents"
		warehouse_rows.add_child(row)
		for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
			var note := View.label(tr(key), "MutedLabel", true)
			note.name = "SodaMarketNote_" + key.get_slice(".", 2)
			warehouse_rows.add_child(note)
	if remote != null:
		var row := View.label(tr("regional_inventory.soda_market.remote") % Bar.mass_number(float(remote)), "MonoLabel", true)
		row.name = "SodaRemoteMarket"
		warehouse_rows.add_child(row)
		var note := View.label(tr("regional_inventory.soda_market.note_remote"), "MutedLabel", true)
		note.name = "SodaMarketNote_note_remote"
		warehouse_rows.add_child(note)

## ECON2b-2 (docs/design/econ2-merchant-prices.md): the incumbent producers
## and the outside supply of the city's merchant sulfuric acid (green vitriol)
## and ammonia (imported sal ammoniac). The sale notes and the note on buying
## past the incumbents are the acid's (the ammonia's outside supply is at the
## reference price); HP1d.1: the ammonia's own note on its few buyers. Nothing
## before the markets start.
func merchant_market_rows(state: Dictionary, chemical: String) -> void:
	var acid := chemical == "sulfuric_acid"
	var prefix := "Acid" if acid else "Ammonia"
	if warehouse_rows.find_child(prefix + "IncumbentsTitle", false, false) != null: return
	var view: Variant = state.get("chemical_market")
	if not view is Dictionary: return
	var market := {}
	for item: Dictionary in view.get("chemicals", []):
		if str(item.get("chemical", "")) == chemical: market = item
	if market.is_empty(): return
	var title := View.label(tr("regional_inventory.sulfuric_acid_market.incumbents_title") if acid else tr("regional_inventory.ammonia_market.incumbents_title"), "SectionTitle")
	title.name = prefix + "IncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = prefix + "Incumbents"
	warehouse_rows.add_child(row)
	var outside_key := "regional_inventory.sulfuric_acid_market.outside" if acid else "regional_inventory.ammonia_market.outside"
	var outside_text := tr(outside_key) % export_price_text(float(market.get("outside_price_per_kg", 0.0)))
	var cap_val: Variant = market.get("outside_annual_cap_kg")
	if cap_val != null:
		var rem_t := float(market.get("outside_remaining_kg", 0.0)) / 1000.0
		var cap_t := float(cap_val) / 1000.0
		outside_text += " " + tr("regional_inventory.chemical_market.outside_cap") % [WorksPanel.tonnes(rem_t), WorksPanel.tonnes(cap_t)]
	var outside := View.label(outside_text, "MonoLabel", true)
	outside.name = prefix + "OutsideSupply"
	warehouse_rows.add_child(outside)
	var notes: Array = ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents", "regional_inventory.sulfuric_acid_market.note_outside"] if acid else ["regional_inventory.ammonia_market.note_buyers"]
	for key: String in notes:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = prefix + "MarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## HP1e-2: 「在来の生産者（硝酸）」 under the warehouse's nitric acid (or after
## the other merchant markets): the previous day's incumbent output and the
## acid market's notes. Nothing before the nitric acid market starts.
func nitric_market_rows(state: Dictionary) -> void:
	if warehouse_rows.find_child("NitricIncumbentsTitle", false, false) != null: return
	var view: Variant = state.get("chemical_market")
	if not view is Dictionary: return
	var market: Variant = (view as Dictionary).get("nitric_acid")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.nitric_market.incumbents_title"), "SectionTitle")
	title.name = "NitricIncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = "NitricIncumbents"
	warehouse_rows.add_child(row)
	# HP1e-2.1: the sale's mass and price count the pure HNO3.
	var pure := View.label(tr("works.nitric.pure_note"), "MutedLabel", true)
	pure.name = "NitricMarketPureNote"
	warehouse_rows.add_child(pure)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents", "regional_inventory.sulfuric_acid_market.note_outside"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = "NitricMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## HP1e-2 「硝石（都市の商人から買う）」: the standing nitre order (the same
## window as the phosphate rock's), for a region with a retort works, nitre or
## an order.
func nitre_purchase_rows(works_read: Dictionary) -> void:
	var order: Variant = works_read.get("nitre_order")
	if not order is Dictionary: return
	var retort := (works_read.get("works", []) as Array).any(func(w: Dictionary): return str((w.get("nitric_works", {}) as Dictionary).get("method", "")) == "retort")
	var held := (works_read.get("store", []) as Array).any(func(entry: Dictionary): return str(entry.get("item", "")) == "nitre")
	if not retort and not held and float(order.get("kg_per_day", 0.0)) <= 0.0: return
	var row := View.label(tr("works.feed.nitre_row"), "MonoLabel", true)
	row.name = "NitreFeedRow"
	warehouse_rows.add_child(row)
	var button := View.button(warehouse_rows, tr("works.feed.configure_button"), configure_nitre_order.bind(order))
	button.name = "NitreFeedConfigure"


## ACID2e: city-merchant explosive orders (black powder & dynamite).
func explosive_purchase_rows(works_read: Dictionary) -> void:
	var orders: Variant = works_read.get("explosive_orders")
	if not orders is Dictionary: return
	var has_mag := (works_read.get("works", []) as Array).any(func(w: Dictionary): return str(w.get("kind", "")) == "powder_magazine")
	for kind: String in ["black_powder", "dynamite"]:
		var order: Variant = (orders as Dictionary).get(kind)
		if not order is Dictionary: continue
		var o: Dictionary = order
		if not has_mag and float(o.get("kg_per_day", 0.0)) <= 0.0: continue
		var row_name := "ExplosiveOrderRow_%s" % kind
		if warehouse_rows.find_child(row_name, false, false) != null: continue
		var label_key := "works.feed.black_powder_row" if kind == "black_powder" else "works.feed.dynamite_row"
		var row := View.label(tr(label_key), "MonoLabel", true)
		row.name = row_name
		warehouse_rows.add_child(row)
		if bool(o.get("stopped_full", false)):
			var stopped := View.label(tr("works.feed.stopped_full"), "WarningLabel", true)
			stopped.name = "ExplosiveOrderFull_%s" % kind
			warehouse_rows.add_child(stopped)
		var btn := View.button(warehouse_rows, tr("works.feed.configure_button"), configure_explosive_order.bind(kind, o))
		btn.name = "ExplosiveOrderConfigure_%s" % kind


func configure_explosive_order(kind: String, order: Dictionary) -> ConfirmationDialog:
	var item_label := WorksPanel.item_name(kind)
	var city := RegionWorkspace.city_name(shown_region())
	var dialog := ConfirmationDialog.new()
	dialog.name = "ExplosiveOrderDialog_%s" % kind
	dialog.title = tr("works.feed.dialog_title") % [item_label, city]
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "ExplosiveOrderContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var rate := WorksPanel.value_row(content, "works.feed.rate_label", "ExplosiveOrderRate", "%s", 0.0, float(order.get("max_kg", 10000.0)) / 1000.0, 0.01)
	rate.value = float(order.get("kg_per_day", 0.0)) / 1000.0
	var stop_note := View.label(tr("works.feed.stop_note"), "MutedLabel", true)
	content.add_child(stop_note)
	var price := View.label(tr("works.feed.price_line") % export_price_text(float(order.get("price_per_kg", 0.0))), "MonoLabel", true)
	content.add_child(price)
	var free := View.label(tr("works.powder_magazine.free") % Bar.mass_number(float(order.get("free_kg", 0.0))), "MonoLabel", true)
	content.add_child(free)
	dialog.get_ok_button().text = tr("works.feed.confirm_button")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var reg := shown_region()
	dialog.confirmed.connect(func():
		var kg := rate.value * 1000.0
		var done: Dictionary = SandboxWorkspace.session.call("set_explosive_order_in", RegionWorkspace.session, reg, kind, kg)
		if done.get("ok", false):
			status.text = (tr("works.feed.notice_stopped") % item_label) if kg <= 0.0 else (tr("works.feed.notice_set") % [item_label, WorksPanel.tonnes(rate.value)])
		else:
			status.text = tr("works.repair.funds") if str(done.get("error", {}).get("code", "")) == "funds" else WorksPanel.error_text(done)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 280))
	return dialog


func confirm_repair_factory(id: int, silver: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryRepairConfirmation"
	dialog.title = tr("works.repair.button") % Bar.grouped(str(silver))
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("works.repair.confirm") % Bar.grouped(str(silver))
	dialog.get_ok_button().text = tr("works.repair.button") % Bar.grouped(str(silver))
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var reg := shown_region()
	dialog.confirmed.connect(func():
		var done: Dictionary = SandboxWorkspace.session.call("repair_factory_in", RegionWorkspace.session, reg, id)
		if done.get("ok", false):
			status.text = tr("works.repair.result") % Bar.grouped(str(int(done.get("silver", silver))))
		else:
			status.text = tr("works.repair.funds") if str(done.get("error", {}).get("code", "")) == "funds" else WorksPanel.error_text(done)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


## HP1e-2: the nitre order's window (daily tonnes; 0 stops).
func configure_nitre_order(order: Dictionary) -> ConfirmationDialog:
	var market := {
		"nitre_order_t_per_day": float(order.get("kg_per_day", 0.0)) / 1000.0,
		"nitre_price_per_kg": float(order.get("price_per_kg", 0.0)) if order.get("price_per_kg") != null else 0.0,
	}
	return _configure_feedstock("nitre", market, "NitreFeed", "set_nitre_order_in", 1000.0)


## HP1e-2: the sale's confirmation of the warehouse's nitric acid (all of it,
## by its pure HNO3; the sentences of the fertilizers' and ammonia's sales).
func sell_nitric_acid() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_nitric_sale_in", RegionWorkspace.session, shown_region())
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	nitric_sale_dialog(quote)
	return quote


func nitric_sale_dialog(quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "NitricSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "NitricSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [WorksPanel.item_name("nitric_acid"), quantity(float(quote.hno3_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "NitricSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var pure := View.label(tr("works.nitric.pure_note"), "MutedLabel", true)
	pure.name = "NitricSalePureNote"
	pure.custom_minimum_size.x = 600
	content.add_child(pure)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var region := shown_region()
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_nitric_acid_in", RegionWorkspace.session, region)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name("nitric_acid"), quantity(float(sale.hno3_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 220))
	return dialog


## HP1e-2: a lead chamber's 「窒素の酸化物」 (「硝石の鍋」「アンモニアの酸化ガス」)
## and, on ammonia, 「アンモニア %s kg/日（硝石の代わり）」.
func add_nox_choice(factory: Dictionary, id: int) -> OptionButton:
	var choice := View.option(factory_details, tr("factory_operation.nox.title"))
	choice.name = "FactoryNoxSource_%d" % id
	View.add_option(choice, tr("factory_operation.nox.pot"), "pot")
	View.add_option(choice, tr("factory_operation.nox.ammonia"), "ammonia")
	View.choose(choice, "ammonia" if bool(factory.get("ammonia_nox", false)) else "pot")
	choice.item_selected.connect(func(_index: int): set_nox_source(str(View.value(choice)) == "ammonia", id))
	if factory.get("chamber_ammonia_kg_per_day") != null:
		var line := View.label(tr("factory_operation.nox.ammonia_line") % Bar.mass_number(float(factory.chamber_ammonia_kg_per_day)), "MonoLabel", true)
		line.name = "FactoryNoxAmmonia_%d" % id
		factory_details.add_child(line)
	return choice


func set_nox_source(ammonia: bool, id: int) -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.call("set_lead_chamber_ammonia_in", RegionWorkspace.session, shown_region(), id, ammonia)
	if not done.get("ok", false):
		status.text = WorksPanel.error_text(done)
		return done
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	return done


## ECON2b-2: 「買った硫酸の平均 %s 銀/kg（外からの分 %s %%）」 and the same of
## ammonia, for each merchant chemical a works has bought, as [chemical, text].
static func merchant_average_lines(factory: Dictionary) -> Array:
	var lines: Array = []
	for purchase: Dictionary in factory.get("merchant_purchases", []):
		var chemical := str(purchase.get("chemical", ""))
		var key := ""
		match chemical:
			"sulfuric_acid": key = "regional_inventory.merchant_average.sulfuric_acid"
			"ammonia": key = "regional_inventory.merchant_average.ammonia"
		if key.is_empty(): continue
		var text := str(TranslationServer.translate(key)) % [export_price_text(float(purchase.get("silver_per_kg", 0.0))), str(roundi(float(purchase.get("outside_share", 0.0)) * 100.0))]
		lines.append([chemical, text])
	return lines


## MET1d-2 (design 「画面（MET1d-2）」, ECON1 screens 2–3): the pig iron
## market's incumbent producers (the city's charcoal furnaces and imports)
## once the market has started (the region's first blast furnace).
func pig_iron_market_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("PigIronIncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get("pig_iron_market")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.pig_iron_market.incumbents_title"), "SectionTitle")
	title.name = "PigIronIncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = "PigIronIncumbents"
	warehouse_rows.add_child(row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = "PigIronMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## CER1d (design 「CER1d の設計」画面): the glass or lime market's incumbent
## producers once the market has started (its first glassworks or lime kiln):
## 「在来の生産者（ガラス）」「在来の生産者（石灰）」.
func ware_market_rows(works_read: Dictionary, ware: String) -> void:
	var prefix := "Glass" if ware == "glass" else "Lime"
	if warehouse_rows.find_child(prefix + "IncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get(ware + "_market")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.glass_market.incumbents_title") if ware == "glass" else tr("regional_inventory.lime_market.incumbents_title"), "SectionTitle")
	title.name = prefix + "IncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = prefix + "Incumbents"
	warehouse_rows.add_child(row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = prefix + "MarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## ELEC2d: 「在来の生産者（さらし粉）」「在来の生産者（苛性ソーダ）」 once the
## markets have started (the first salt electrolysis works); the caustic
## price's note.
func elec_market_rows(works_read: Dictionary, ware: String) -> void:
	var prefix := "Bleach" if ware == "bleaching_powder" else "Caustic"
	if warehouse_rows.find_child(prefix + "IncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get(ware + "_market")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.bleach_market.incumbents_title") if ware == "bleaching_powder" else tr("regional_inventory.caustic_market.incumbents_title"), "SectionTitle")
	title.name = prefix + "IncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = prefix + "Incumbents"
	warehouse_rows.add_child(row)
	var keys := ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]
	if ware == "caustic": keys.append("regional_inventory.caustic_market.note_price")
	for key: String in keys:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = prefix + "MarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## PET1d: 「在来の生産者（灯りの油）」「（パラフィン蝋）」「（ナフサ）」 once the
## markets have started (the first refinery); the lamp oil's standard notes.
func petroleum_market_rows(works_read: Dictionary, ware: String) -> void:
	var prefix := str(PETROLEUM_WARES[ware].node)
	if warehouse_rows.find_child(prefix + "IncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get(ware + "_market")
	if not market is Dictionary: return
	var title := View.label(tr(str(PETROLEUM_WARES[ware].title)), "SectionTitle", true)
	title.name = prefix + "IncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = prefix + "Incumbents"
	warehouse_rows.add_child(row)
	var keys: Array = ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]
	for key: String in keys:
		_market_note(prefix + "MarketNote_" + key.get_slice(".", 2), key)
	for key: String in WARE_NOTE_KEYS.get(ware, []):
		# A ware's own words about its incumbents stand beside the generic.
		var named := "own_incumbents" if key.ends_with(".note_incumbents") else key.get_slice(".", 2)
		_market_note(prefix + "MarketNote_" + named, key)


## ECON4e: the market rows that carry a price origin: the row's name, the ware's
## code (price-origin.toml) and, for the three basic chemicals, the market
## component whose new-method capacity M lowers the price.
const ORIGIN_ROWS := {
	"SodaIncumbents": ["soda_ash", "Na2CO3"], "AcidIncumbents": ["sulfuric_acid", "H2SO4"], "CausticIncumbents": ["caustic_soda", "caustic_soda"],
	"AmmoniaIncumbents": ["ammonia", ""], "NitricIncumbents": ["nitric_acid", ""], "GlassIncumbents": ["glass", ""], "PorcelainIncumbents": ["porcelain", ""], "LimeIncumbents": ["lime", ""],
	"BleachIncumbents": ["bleaching_powder", ""], "PigIronIncumbents": ["pig_iron", ""], "DyeIncumbents": ["dye", ""],
	"GlycerinIncumbents": ["glycerin", ""], "SoapIncumbents": ["soap", ""],
}
const ORIGIN_KEYS := {"source": "regional_inventory.market.origin_source", "estimate": "regional_inventory.market.origin_estimate", "provisional": "regional_inventory.market.origin_provisional"}

## ECON4e: under each market's producers row, where its price comes from, that it
## is worked out every day from the chemicals' prices, and (soda ash, sulfuric
## acid, caustic soda) why it has fallen. `view` is the city's `new_methods`.
func econ4e_origin_rows(view: Dictionary) -> void:
	var origin: Dictionary = view.get("origin", {})
	var daily: Array = view.get("daily", [])
	var capacity: Dictionary = view.get("capacity_kg", {})
	var rows := {}
	for node_name: String in ORIGIN_ROWS: rows[node_name] = ORIGIN_ROWS[node_name]
	for ware: String in PETROLEUM_WARES: rows[str(PETROLEUM_WARES[ware].node) + "Incumbents"] = [ware, ""]
	for node_name: String in rows:
		var anchor := warehouse_rows.find_child(node_name, false, false)
		if anchor == null: continue
		var ware := str(rows[node_name][0])
		var added: Array[Control] = []
		if origin.has(ware) and ORIGIN_KEYS.has(str(origin[ware])):
			added.append(_origin_label(node_name.trim_suffix("Incumbents") + "PriceOrigin", ORIGIN_KEYS[str(origin[ware])]))
		if daily.has(ware):
			added.append(_origin_label(node_name.trim_suffix("Incumbents") + "PriceDaily", "regional_inventory.market.origin_daily"))
		var component := str(rows[node_name][1])
		if component != "" and float(capacity.get(component, 0.0)) > 0.0:
			var drop := View.label(tr("regional_inventory.market.new_method_drop") % Bar.mass_number(float(capacity[component])), "MutedLabel", true)
			drop.name = node_name.trim_suffix("Incumbents") + "PriceDrop"
			warehouse_rows.add_child(drop)
			added.append(drop)
		var at := anchor.get_index()
		for label: Control in added:
			at += 1
			warehouse_rows.move_child(label, at)

func _origin_label(node_name: String, key: String) -> Label:
	var label := View.label(tr(key), "MutedLabel", true)
	label.name = node_name
	warehouse_rows.add_child(label)
	return label

## ECON4e: what the city's merchants can still bring this year, by ware (only a
## table that has yearly limits has any), under the markets.
func econ4e_merchant_rows(limits: Variant) -> void:
	if not limits is Array: return
	for limit: Dictionary in limits:
		var code := str(limit.get("code", ""))
		var name_label := View.label(WorksPanel.item_name(code), "MonoLabel", true)
		name_label.name = "MerchantLimitName_" + code
		warehouse_rows.add_child(name_label)
		var left := float(limit.get("left_kg", 0.0))
		var text := tr("regional_inventory.market.merchant_sold_out") if left < 0.005 else tr("regional_inventory.market.merchant_left") % [Bar.mass_number(left), Bar.mass_number(float(limit.get("cap_kg", 0.0)))]
		var row := View.label(text, "MutedLabel", true)
		row.name = "MerchantLimit_" + code
		warehouse_rows.add_child(row)

func _market_note(node_name: String, key: String) -> void:
	var note := View.label(tr(key), "MutedLabel", true)
	note.name = node_name
	warehouse_rows.add_child(note)


## POLY1e: the port's crude rubber order (the port region, from the first
## rubber works on).
func rubber_import_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("RubberFeedCrudeRow", false, false) != null: return
	var market: Variant = works_read.get("rubber_import")
	if not market is Dictionary or not bool((market as Dictionary).get("port", false)): return
	_add_feedstock_row("crude_rubber", market, "works.feed.crude_rubber_row", "RubberFeedCrudeRow", "RubberFeedConfigure_crude_rubber", "RubberFeed", "set_rubber_order_in", 1.0)


## POLY1c-3 「乳の注文」: the region's daily standing order of skim milk, its
## price, the day's cap, what can be bought today, the climate and the last buy.
const CLIMATE_KEYS := {"hyper_arid": "regional_inventory.milk.climate_hyper_arid", "arid": "regional_inventory.milk.climate_arid", "semi_arid": "regional_inventory.milk.climate_semi_arid", "dry_subhumid": "regional_inventory.milk.climate_dry_subhumid", "humid": "regional_inventory.milk.climate_humid"}
const MILK_RESULT_KEYS := {"bought": "regional_inventory.milk.result_bought", "short_supply": "regional_inventory.milk.result_short", "insufficient_funds": "regional_inventory.milk.result_funds"}
var milk_order_spin: SpinBox


func milk_order_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("MilkOrderTitle", false, false) != null: return
	var milk: Variant = works_read.get("milk_order")
	if not milk is Dictionary or not bool((milk as Dictionary).get("available", false)) or not bool((milk as Dictionary).get("started", false)): return
	var m: Dictionary = milk
	var title := View.label(tr("regional_inventory.milk.title"), "SectionTitle", true)
	title.name = "MilkOrderTitle"
	warehouse_rows.add_child(title)
	milk_order_spin = WorksPanel.value_row(warehouse_rows, "regional_inventory.milk.order", "MilkOrderKg", "%s", 0.0, 100000000.0, 1.0)
	milk_order_spin.set_value_no_signal(float(m.get("order_kg_per_day", 0.0)))
	View.button(warehouse_rows, tr("mine.rate.apply"), set_milk_order).name = "MilkOrderApply"
	for entry: Array in [["MilkPrice", "regional_inventory.milk.price", "%.2f" % float(m.get("price_per_kg", 0.0))], ["MilkCap", "regional_inventory.milk.cap", Bar.mass_number(float(m.get("daily_cap_kg", 0.0)))], ["MilkToday", "regional_inventory.milk.today", Bar.mass_number(float(m.get("available_today_kg", 0.0)))]]:
		var row := View.label(tr(str(entry[1])) % str(entry[2]), "MonoLabel", true)
		row.name = str(entry[0])
		warehouse_rows.add_child(row)
	var climate := View.label(tr("regional_inventory.milk.climate") % tr(str(CLIMATE_KEYS.get(str(m.get("climate_zone", "")), "regional_inventory.milk.climate_humid"))), "MutedLabel", true)
	climate.name = "MilkClimate"
	warehouse_rows.add_child(climate)
	var last: Variant = m.get("last_buy")
	if last is Dictionary and MILK_RESULT_KEYS.has(str(last.get("kind", ""))):
		var text := tr(str(MILK_RESULT_KEYS[str(last.kind)]))
		if "%s" in text: text = text % Bar.mass_number(float(last.get("bought_kg", 0.0)))
		var result := View.label(text, "MutedLabel", true)
		result.name = "MilkLastBuy"
		warehouse_rows.add_child(result)


func set_milk_order() -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.call("set_milk_order_in", RegionWorkspace.session, shown_region(), milk_order_spin.value)
	status.text = "" if done.get("ok", false) else WorksPanel.error_text(done)
	if done.get("ok", false): SandboxWorkspace.changed.emit()
	return done


## FERM1-3 「作物の注文」: standing daily orders of grain, sugar root and tuber.
const CROP_NAME_KEYS := {"grain": "ferm_panel.name.grain", "root": "ferm_panel.name.root", "tuber": "ferm_panel.name.tuber"}
var crop_order_spins: Dictionary = {}


func crop_order_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("CropOrderTitle", false, false) != null: return
	var supply: Variant = works_read.get("crop_order")
	if not supply is Dictionary or not bool((supply as Dictionary).get("available", false)): return
	var s: Dictionary = supply
	var title := View.label(tr("regional_inventory.crop.title"), "SectionTitle", true)
	title.name = "CropOrderTitle"
	warehouse_rows.add_child(title)
	var climate := View.label(tr("regional_inventory.milk.climate") % tr(str(CLIMATE_KEYS.get(str(s.get("climate_zone", "")), "regional_inventory.milk.climate_humid"))), "MutedLabel", true)
	climate.name = "CropClimate"
	warehouse_rows.add_child(climate)
	crop_order_spins.clear()
	for entry: Dictionary in s.get("crops", []):
		var crop := str(entry.get("crop", ""))
		if not CROP_NAME_KEYS.has(crop): continue
		var sub := View.label(tr(CROP_NAME_KEYS[crop]), "SectionTitle", true)
		sub.name = "CropOrderHeading_" + crop
		warehouse_rows.add_child(sub)
		var spin := WorksPanel.value_row(warehouse_rows, "regional_inventory.milk.order", "CropOrderKg_" + crop, "%s", 0.0, 100000000.0, 1.0)
		spin.set_value_no_signal(float(entry.get("order_kg_per_day", 0.0)))
		crop_order_spins[crop] = spin
		View.button(warehouse_rows, tr("mine.rate.apply"), set_crop_order.bind(crop, spin)).name = "CropOrderApply_" + crop
		for info: Array in [["CropPrice_" + crop, "regional_inventory.milk.price", "%.2f" % float(entry.get("price_per_kg", 0.0))], ["CropCap_" + crop, "regional_inventory.milk.cap", Bar.mass_number(float(entry.get("daily_cap_kg", 0.0)))], ["CropToday_" + crop, "regional_inventory.milk.today", Bar.mass_number(float(entry.get("available_today_kg", 0.0)))]]:
			var row := View.label(tr(str(info[1])) % str(info[2]), "MonoLabel", true)
			row.name = str(info[0])
			warehouse_rows.add_child(row)
		var last: Variant = entry.get("last_buy")
		if last is Dictionary and MILK_RESULT_KEYS.has(str(last.get("kind", ""))):
			var text := tr(str(MILK_RESULT_KEYS[str(last.kind)]))
			if "%s" in text: text = text % Bar.mass_number(float(last.get("bought_kg", 0.0)))
			var res := View.label(text, "MutedLabel", true)
			res.name = "CropLastBuy_" + crop
			warehouse_rows.add_child(res)


func set_crop_order(crop: String, spin: SpinBox = null) -> Dictionary:
	var amount := spin.value if spin != null else (float(crop_order_spins[crop].value) if crop_order_spins.has(crop) else 0.0)
	var done: Dictionary = SandboxWorkspace.session.call("set_crop_order_in", RegionWorkspace.session, shown_region(), crop, amount)
	status.text = "" if done.get("ok", false) else WorksPanel.error_text(done)
	if done.get("ok", false): SandboxWorkspace.changed.emit()
	return done


## FERM3S 「獣の皮・骨・肉の注文」: standing daily orders of hide pieces, bones and meat.
const ANIMAL_ORDER_KEYS := {"hide": "regional_inventory.animal.order_hide", "bone": "regional_inventory.animal.order_bone", "meat": "regional_inventory.animal.order_meat"}
var animal_order_spins: Dictionary = {}


func animal_order_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("AnimalOrderTitle", false, false) != null: return
	var supply: Variant = works_read.get("animal_order")
	if not supply is Dictionary or not bool((supply as Dictionary).get("available", false)): return
	var title := View.label(tr("regional_inventory.animal.title"), "SectionTitle", true)
	title.name = "AnimalOrderTitle"
	warehouse_rows.add_child(title)
	animal_order_spins.clear()
	for entry: Dictionary in (supply as Dictionary).get("supplies", []):
		var code := str(entry.get("supply", ""))
		if not ANIMAL_ORDER_KEYS.has(code): continue
		var spin := WorksPanel.value_row(warehouse_rows, ANIMAL_ORDER_KEYS[code], "AnimalOrderKg_" + code, "%s", 0.0, 100000000.0, 1.0)
		spin.set_value_no_signal(float(entry.get("order_kg_per_day", 0.0)))
		animal_order_spins[code] = spin
		View.button(warehouse_rows, tr("mine.rate.apply"), set_animal_order.bind(code, spin)).name = "AnimalOrderApply_" + code
		for info: Array in [["AnimalPrice_" + code, "regional_inventory.milk.price", "%.2f" % float(entry.get("price_per_kg", 0.0))], ["AnimalCap_" + code, "regional_inventory.milk.cap", Bar.mass_number(float(entry.get("daily_cap_kg", 0.0)))], ["AnimalToday_" + code, "regional_inventory.milk.today", Bar.mass_number(float(entry.get("available_today_kg", 0.0)))]]:
			var row := View.label(tr(str(info[1])) % str(info[2]), "MonoLabel", true)
			row.name = str(info[0])
			warehouse_rows.add_child(row)
		var last: Variant = entry.get("last_buy")
		if last is Dictionary and MILK_RESULT_KEYS.has(str(last.get("kind", ""))):
			var text := tr(str(MILK_RESULT_KEYS[str(last.kind)]))
			if "%s" in text: text = text % Bar.mass_number(float(last.get("bought_kg", 0.0)))
			var res := View.label(text, "MutedLabel", true)
			res.name = "AnimalLastBuy_" + code
			warehouse_rows.add_child(res)


func set_animal_order(code: String, spin: SpinBox = null) -> Dictionary:
	var amount := spin.value if spin != null else (float(animal_order_spins[code].value) if animal_order_spins.has(code) else 0.0)
	var done: Dictionary = SandboxWorkspace.session.call("set_animal_order_in", RegionWorkspace.session, shown_region(), code, amount)
	status.text = "" if done.get("ok", false) else WorksPanel.error_text(done)
	if done.get("ok", false): SandboxWorkspace.changed.emit()
	return done


## MET2S-2: the warehouse items sold to the outside buyers, with their heading and note.
const COPPER_TRADE := {
	"cement_copper": {"heading": "regional_inventory.copper_sale.heading_refiner", "note": "regional_inventory.copper_sale.note_refiner"},
	"blister_copper": {"heading": "regional_inventory.copper_sale.heading_refiner", "note": "regional_inventory.copper_sale.note_refiner"},
	"anode_slime": {"heading": "regional_inventory.copper_sale.heading_slime", "note": "regional_inventory.copper_sale.note_slime"},
}


## MET2S-2 「外の精錬所に売る」「陽極の泥を商人に売る」: all the warehouse holds, as much as
## the day's cap takes.
func sell_copper_item(item: String, held: float) -> Dictionary:
	var sale: Dictionary = SandboxWorkspace.session.call("sell_copper_item_in", RegionWorkspace.session, shown_region(), item, held)
	if sale.get("ok", false):
		status.text = tr("regional_inventory.refresh.status_text_2") % [WorksPanel.item_name(item), quantity(float(sale.mass_kg)), Bar.grouped(str(int(sale.amount)))]
	else:
		status.text = WorksPanel.error_text(sale)
	SandboxWorkspace.changed.emit()
	return sale


## MET3S-2 「造幣局に売る」: up to `held` kg of the silver bullion, as much as the day's cap takes.
func sell_silver_bullion(held: float) -> Dictionary:
	var sale: Dictionary = SandboxWorkspace.session.call("sell_silver_bullion_in", RegionWorkspace.session, shown_region(), held)
	if sale.get("ok", false):
		var room := float(SandboxWorkspace.session.call("works_in", RegionWorkspace.session, shown_region()).get("silver_mint_room_kg", 0.0))
		status.text = tr("regional_inventory.mint_sale.status") % [Bar.mass_number(float(sale.mass_kg)), Bar.grouped(str(int(sale.amount))), Bar.mass_number(room)]
	else:
		status.text = WorksPanel.error_text(sale)
	SandboxWorkspace.changed.emit()
	return sale


## MET3S-2: all the poor lead of the warehouse, sold as lead (by its weight).
func sell_poor_lead() -> Dictionary:
	var sale: Dictionary = SandboxWorkspace.session.call("sell_poor_lead_in", RegionWorkspace.session, shown_region())
	if sale.get("ok", false):
		status.text = tr("regional_inventory.refresh.status_text_2") % [WorksPanel.item_name("poor_lead"), quantity(float(sale.mass_kg)), Bar.grouped(str(int(sale.amount)))]
	else:
		status.text = WorksPanel.error_text(sale)
	SandboxWorkspace.changed.emit()
	return sale


## PET1d 「市場で売る」 of the region's lamp oil, wax or naphtha (all of it);
## a lamp oil below the standard is not bought.
func sell_petroleum(ware: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ware_in", RegionWorkspace.session, shown_region(), ware)
	if not quote.get("ok", false):
		status.text = ware_error_text(quote, ware)
		return quote
	petroleum_sale_dialog(ware, quote)
	return quote


## A refused sale's sentence, which some refusals word by the ware.
func ware_error_text(reply: Dictionary, ware: String) -> String:
	var error: Dictionary = reply.get("error", {})
	error["ware"] = ware
	return WorksPanel.error_text(reply)


func petroleum_sale_dialog(ware: String, quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "PetroleumSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "PetroleumSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [component_name(ware), quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "PetroleumSaleText"
	if ware == "porcelain":
		var porcelain_grade := View.label(tr("works.porcelain.grade") % ("%.2f" % float(quote.get("quality_coefficient", 1.0))), "MutedLabel", true)
		porcelain_grade.name = "PorcelainSaleGrade"
		porcelain_grade.custom_minimum_size.x = 600
		content.add_child(porcelain_grade)
	if ware == "lead":
		var lead_note := View.label(tr("regional_inventory.lead_market.note_sale"), "MutedLabel", true)
		lead_note.name = "LeadSaleNote"
		lead_note.custom_minimum_size.x = 600
		content.add_child(lead_note)
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "PetroleumSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var region := shown_region()
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ware_in", RegionWorkspace.session, region, ware)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [component_name(ware), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
			# FERM2-4: sugar off the standard sells at the raw sugar's price.
			if ware == "granulated_sugar" and float(sale.get("quality_coefficient", 1.0)) < 1.0:
				status.text = tr("regional_inventory.granulated_sugar_market.off_spec") % ("%.2f" % float(sale.quality_coefficient))
		else:
			status.text = ware_error_text(sale, ware)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 220))
	return dialog


## ORG1f-2: 「在来の生産者（茜）」 once the dye market has started (the first
## alizarin works); its amounts and prices count alizarin.
func dye_market_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("DyeIncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get("dye_market")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.dye_market.incumbents_title"), "SectionTitle", true)
	title.name = "DyeIncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = "DyeIncumbents"
	warehouse_rows.add_child(row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.dye_market.note_madder", "regional_inventory.dye_market.note_unit"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = "DyeMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## ORG1f-2 「市場で売る」 of the region's alizarin paste (all of it), counted
## and paid by its alizarin.
func sell_dye() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ware_in", RegionWorkspace.session, shown_region(), "dye")
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	dye_sale_dialog(quote)
	return quote


func dye_sale_dialog(quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "DyeSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "DyeSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [component_name("dye"), quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "DyeSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	for entry: Array in [["DyeSaleFreight", tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0))))], ["DyeSaleUnit", tr("regional_inventory.dye_market.note_unit")]]:
		var line := View.label(str(entry[1]), "MutedLabel", true)
		line.name = str(entry[0])
		line.custom_minimum_size.x = 600
		content.add_child(line)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var region := shown_region()
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ware_in", RegionWorkspace.session, region, "dye")
		if sale.get("ok", false):
			status.text = sale_notice("dye", tr("regional_inventory.refresh.status_text") % [component_name("dye"), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))])
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 220))
	return dialog


## FAT1e: the glycerin market's incumbents (the soapmakers' recovery) once
## the market has started (the region's first recovery).
func glycerin_market_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("GlycerinIncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get("glycerin_market")
	if not market is Dictionary: return
	var title := View.label(tr("regional_inventory.glycerin_market.incumbents_title"), "SectionTitle")
	title.name = "GlycerinIncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(market.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(market.get("incumbent_supply_previous_day_kg", 0.0))), share], "MonoLabel", true)
	row.name = "GlycerinIncumbents"
	warehouse_rows.add_child(row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = "GlycerinMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)
	# TXT1: what the market's masses and prices count.
	var pure := View.label(tr("works.glycerin.sell_pure_note"), "MutedLabel", true)
	pure.name = "GlycerinMarketNote_pure"
	warehouse_rows.add_child(pure)


## FAT1e: 「市場で売る」 of the region's crude glycerin (all of it).
func sell_glycerin() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ware_in", RegionWorkspace.session, shown_region(), "glycerin")
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	glycerin_sale_dialog(quote)
	return quote


## FAT1e: the crude by its own mass; its composition is not shown without an
## analysis of it (the laboratory's analysis comes later).
func glycerin_sale_dialog(quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "GlycerinSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "GlycerinSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [WorksPanel.item_name("crude_glycerin"), quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "GlycerinSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var composition := View.label(tr("works.glycerin.sell_composition"), "MutedLabel", true)
	composition.name = "GlycerinSaleComposition"
	composition.custom_minimum_size.x = 600
	content.add_child(composition)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "GlycerinSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ware_in", RegionWorkspace.session, shown_region(), "glycerin")
		if sale.get("ok", false):
			status.text = sale_notice("glycerin", tr("regional_inventory.refresh.status_text") % [component_name("glycerin"), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))])
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 260))
	return dialog


## ELEC2d: the sale's confirmation of bleaching powder, caustic soda or the
## cell liquor (caustic soda by its pure NaOH, the price per kg of NaOH).
func sell_elec_item(item: String) -> Dictionary:
	var bleach := item == "bleaching_powder"
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ware_in", RegionWorkspace.session, shown_region(), item) if bleach else SandboxWorkspace.session.call("quote_caustic_in", RegionWorkspace.session, shown_region(), item)
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	elec_sale_dialog(item, quote)
	return quote


func elec_sale_dialog(item: String, quote: Dictionary) -> ConfirmationDialog:
	var bleach := item == "bleaching_powder"
	var mass := float(quote.mass_kg) if bleach else float(quote.naoh_kg)
	var dialog := ConfirmationDialog.new()
	dialog.name = "ElecSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "ElecSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [WorksPanel.item_name(item), quantity(mass), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "ElecSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	# ELEC2d.1: the powder's strength and quality, or that caustic soda is
	# counted by its NaOH.
	var grade_text := tr("works.elec.sell_pure_note")
	if bleach:
		grade_text = tr("works.elec.sell_bleach_grade") % ["%.1f" % float(quote.get("available_chlorine_percent", 0.0)), "%.2f" % float(quote.get("quality_coefficient", 1.0))]
	var grade := View.label(grade_text, "MutedLabel", true)
	grade.name = "ElecSaleGrade"
	grade.custom_minimum_size.x = 600
	content.add_child(grade)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "ElecSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ware_in", RegionWorkspace.session, shown_region(), item) if bleach else SandboxWorkspace.session.call("sell_caustic_in", RegionWorkspace.session, shown_region(), item)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name(item), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 260))
	return dialog


## HP1d: the sale's confirmation of the warehouse's liquid ammonia (all of
## it; the mass and the price are of its NH3).
func sell_ammonia() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ammonia_sale_in", RegionWorkspace.session, shown_region())
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	ammonia_sale_dialog(quote)
	return quote


func ammonia_sale_dialog(quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "AmmoniaSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "AmmoniaSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [WorksPanel.item_name("liquid_ammonia"), quantity(float(quote.nh3_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "AmmoniaSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "AmmoniaSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ammonia_in", RegionWorkspace.session, shown_region())
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name("liquid_ammonia"), quantity(float(sale.nh3_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 220))
	return dialog


## HP1d: 「アンモニアの補給（倉庫から %s kg・商人から %s kg）」, or "" for a works
## without a record.
static func ammonia_makeup_text(makeup: Variant) -> String:
	if not makeup is Dictionary: return ""
	return str(TranslationServer.translate("regional_inventory.ammonia_makeup")) % [Bar.mass_number(float(makeup.get("warehouse_kg", 0.0))), Bar.mass_number(float(makeup.get("merchant_kg", 0.0)))]


## ACID2d-1: the fertilizer market (N, P2O5, K2O marginal prices, soil
## deficiency weights > 1, market note, and incumbent supply).
func fertilizer_market_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("FertilizerMarketTitle", false, false) != null: return
	var market: Variant = works_read.get("fertilizer_market")
	if not market is Dictionary or not bool((market as Dictionary).get("started", false)): return
	var m: Dictionary = market
	var title := View.label(tr("regional_inventory.fertilizer_market.title"), "SectionTitle")
	title.name = "FertilizerMarketTitle"
	warehouse_rows.add_child(title)
	var price_keys := {
		"n": ["FertilizerPrice_n", "regional_inventory.fertilizer_market.n_price"],
		"p2o5": ["FertilizerPrice_p2o5", "regional_inventory.fertilizer_market.p2o5_price"],
		"k2o": ["FertilizerPrice_k2o", "regional_inventory.fertilizer_market.k2o_price"],
	}
	var total_incumbent_supply := 0.0
	var total_incumbent_cap := 0.0
	for nv: Dictionary in m.get("nutrients", []):
		var code := str(nv.get("nutrient", ""))
		total_incumbent_supply += float(nv.get("incumbent_supply_previous_day_kg", 0.0))
		total_incumbent_cap += float(nv.get("incumbent_capacity_kg", 0.0))
		if price_keys.has(code):
			var spec: Array = price_keys[code]
			var row := View.label(tr(str(spec[1])) % export_price_text(float(nv.get("marginal_price_per_kg", 0.0))), "MonoLabel", true)
			row.name = str(spec[0])
			warehouse_rows.add_child(row)
	var nut_names := {
		"n": tr("regional_inventory.fertilizer_market.nutrient_n"),
		"p2o5": tr("regional_inventory.fertilizer_market.nutrient_p2o5"),
		"k2o": tr("regional_inventory.fertilizer_market.nutrient_k2o"),
	}
	var def_names: PackedStringArray = []
	for code: Variant in m.get("deficient", []):
		if nut_names.has(str(code)):
			def_names.append(str(nut_names[str(code)]))
	var def_text := tr("regional_inventory.fertilizer_market.deficiency_none") if def_names.is_empty() else str(tr("planet.list_separator")).join(def_names)
	var def_row := View.label(tr("regional_inventory.fertilizer_market.deficiency") % def_text, "MonoLabel", true)
	def_row.name = "FertilizerDeficiency"
	warehouse_rows.add_child(def_row)
	var note := View.label(tr("regional_inventory.fertilizer_market.note"), "MutedLabel", true)
	note.name = "FertilizerMarketNote"
	warehouse_rows.add_child(note)
	if bool(m.get("phosphate_rock_port", false)):
		_add_feedstock_row("phosphate_rock", m, "works.feed.phosphate_rock_row", "FertilizerFeedRockRow", "FertilizerFeedConfigure_phosphate_rock", "FertilizerFeed", "set_fertilizer_feed_order_in", 1000.0)
	_add_feedstock_row("bone_ash", m, "works.feed.bone_ash_row", "FertilizerFeedBoneAshRow", "FertilizerFeedConfigure_bone_ash", "FertilizerFeed", "set_fertilizer_feed_order_in", 1000.0)
	var inc_title := View.label(tr("regional_inventory.fertilizer_market.incumbents_title"), "NoteLabel", true)
	inc_title.name = "FertilizerIncumbentsTitle"
	warehouse_rows.add_child(inc_title)
	var share := roundi((total_incumbent_supply / total_incumbent_cap) * 100.0) if total_incumbent_cap > 0.0 else 0
	var inc_row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(total_incumbent_supply), share], "MonoLabel", true)
	inc_row.name = "FertilizerIncumbents"
	warehouse_rows.add_child(inc_row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
		var inc_note := View.label(tr(key), "MutedLabel", true)
		inc_note.name = "FertilizerMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(inc_note)


static func _assay_percent_text(value: float) -> String:
	return "0" if absf(value) < 0.05 else "%.1f" % value


static func fertilizer_composition_text(quote: Dictionary) -> String:
	if not bool(quote.get("analyzed", false)):
		return str(TranslationServer.translate("works.fertilizer.sell_unassayed"))
	var parts: PackedStringArray = []
	if quote.get("n_percent") != null:
		parts.append(str(TranslationServer.translate("works.fertilizer.comp_n")) % _assay_percent_text(float(quote.n_percent)))
	if quote.get("p2o5_percent") != null:
		var mode := str(quote.get("p2o5_mode", "water"))
		var from_key := "fertilizer_panel.reading.from." + mode
		parts.append(str(TranslationServer.translate("works.fertilizer.comp_p2o5")) % [_assay_percent_text(float(quote.p2o5_percent)), str(TranslationServer.translate(from_key))])
	if quote.get("k2o_percent") != null:
		parts.append(str(TranslationServer.translate("works.fertilizer.comp_k2o")) % _assay_percent_text(float(quote.k2o_percent)))
	if parts.is_empty():
		return str(TranslationServer.translate("works.fertilizer.sell_unassayed"))
	return str(TranslationServer.translate("works.fertilizer.sell_composition")) % str(TranslationServer.translate("planet.list_separator")).join(parts)


## ACID2d-1 / ACID2d-2 「市場で売る」 of the region's superphosphate or ammonium sulfate.
func sell_fertilizer() -> Dictionary:
	return sell_fertilizer_item("superphosphate")


func sell_fertilizer_item(item_code: String) -> Dictionary:
	var fert: Variant = NotebookWorkspace.fertilizer if is_instance_valid(NotebookWorkspace) else null
	var quote: Dictionary = SandboxWorkspace.session.call("quote_fertilizer_item_in", RegionWorkspace.session, shown_region(), fert, item_code)
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "FertilizerSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "FertilizerSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.fertilizer.sell_dialog") % [WorksPanel.item_name(item_code), quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "FertilizerSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var comp := View.label(fertilizer_composition_text(quote), "MutedLabel", true)
	comp.name = "FertilizerSaleComposition"
	comp.custom_minimum_size.x = 600
	content.add_child(comp)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "FertilizerSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_fertilizer_item_in", RegionWorkspace.session, shown_region(), item_code)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name(item_code), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 240))
	return quote


## CER1d 「市場で売る」 of the region's glass or quicklime (all of it, by
## weight): 「ガラス %s を %s の市場で売ります。…」 with 「品位の係数 %s（色・粒・泡
## から）」 for glass, and 「都市までの運賃 %s 銀（代金から引きます）」.
func sell_ware(ware: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_ware_in", RegionWorkspace.session, shown_region(), ware)
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	ware_sale_dialog(ware, quote)
	return quote


## CER1d: the sale's confirmation for a quote of 「ガラス」 or 「生石灰」 (its
## 「品位の係数」 line for glass), opened over the inventory.
func ware_sale_dialog(ware: String, quote: Dictionary) -> ConfirmationDialog:
	var item := "glass" if ware == "glass" else "quicklime"
	var dialog := ConfirmationDialog.new()
	dialog.name = "WareSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "WareSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var key := "works.glass.sell_dialog" if ware == "glass" else "works.lime.sell_dialog"
	var text := View.label(tr(key) % [quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "WareSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	if ware == "glass":
		var grade := View.label(tr("works.glass.grade") % ("%.2f" % float(quote.get("quality_coefficient", 1.0))), "MutedLabel", true)
		grade.name = "WareSaleGrade"
		grade.custom_minimum_size.x = 600
		content.add_child(grade)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "WareSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_ware_in", RegionWorkspace.session, shown_region(), ware)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name(item), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 220))
	return dialog


## MET1d-2 「市場で売る」 of the region's pig iron (all of it, by weight):
## 「銑鉄 %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。」.
func sell_pig_iron() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_pig_iron_in", RegionWorkspace.session, shown_region())
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "PigIronSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	# MET1d-3.1 (design 「MET1d-3 の文言とデザイン」3): the sentence and the
	# freight to the city (muted) as one column.
	var content := VBoxContainer.new()
	content.name = "PigIronSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.pig_iron.sell_dialog") % [quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))], "", true)
	text.name = "PigIronSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "PigIronSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_pig_iron_in", RegionWorkspace.session, shown_region())
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name("pig_iron"), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote


## ECON5 「売る」 under a raw good's row (`source` as `quote_raw_in` takes it).
func add_raw_sale_button(node_name: String, source: String, good_name: String) -> void:
	var button := View.button(warehouse_rows, tr("regional_inventory.raw_sale.button"), sell_raw.bind(source, good_name))
	button.name = node_name


## ECON5: the merchant's offer for a raw good (all of it, or what they still
## take this year), in a confirmation.
func sell_raw(source: String, good_name: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_raw_in", RegionWorkspace.session, shown_region(), source)
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	raw_sale_dialog(source, good_name, quote)
	return quote


func raw_sale_dialog(source: String, good_name: String, quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "RawSaleConfirmation"
	dialog.title = tr("regional_inventory.raw_sale.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "RawSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var lot_kg := float(quote.lot_kg)
	var lines: Array = [["RawSaleText", "", tr("regional_inventory.raw_sale.dialog") % [good_name, quantity(lot_kg), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.amount) / maxf(lot_kg, 1e-9))]]]
	if int(quote.freight) > 0:
		lines.append(["RawSaleFreight", "MutedLabel", tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.freight)))])
	var element: Variant = quote.get("element")
	if element != null:
		lines.append(["RawSaleElement", "MutedLabel", tr("regional_inventory.raw_sale.element") % [str(element), quantity(float(quote.counted_kg))]])
	var down := roundi((1.0 - float(quote.coefficient)) * 100.0)
	if down > 0:
		lines.append(["RawSalePriceDown", "MutedLabel", tr("regional_inventory.raw_sale.price_down") % down])
	lines.append(["RawSaleRoom", "MutedLabel", tr("regional_inventory.raw_sale.room") % [quantity(float(quote.room_kg)), quantity(float(quote.cap_kg))]])
	if float(quote.left_kg) >= 0.005:
		lines.append(["RawSaleLeft", "MutedLabel", tr("regional_inventory.raw_sale.left") % quantity(float(quote.left_kg))])
	for line: Array in lines:
		var label := View.label(str(line[2]), str(line[1]), true)
		label.name = str(line[0])
		label.custom_minimum_size.x = 600
		content.add_child(label)
	dialog.get_ok_button().text = tr("regional_inventory.raw_sale.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_raw_in", RegionWorkspace.session, shown_region(), source)
		if sale.get("ok", false):
			status.text = tr("regional_inventory.raw_sale.status") % [good_name, quantity(float(sale.lot_kg)), Bar.grouped(str(int(sale.amount)))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return dialog


## MET1d-2b 「スラグを処分する」: the warehouse's slag is dumped (paid at the
## solid-waste price), 「スラグを処分しました（%s 銀）。」.
func dispose_works_slag() -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.call("dispose_slag_in", RegionWorkspace.session, shown_region())
	if done.get("ok", false):
		status.text = tr("works.result.slag_disposed") % Bar.grouped(str(int(done.get("silver", 0))))
	else:
		status.text = WorksPanel.error_text(done)
	SandboxWorkspace.changed.emit()
	return done


## FAT1d 「泥とかすを処分する」: 「泥とかすを処分しました（%s 銀）。」.
func dispose_works_mud_scum() -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.call("dispose_mud_scum_in", RegionWorkspace.session, shown_region())
	if done.get("ok", false):
		status.text = tr("works.result.mud_disposed") % Bar.grouped(str(int(done.get("silver", 0))))
	else:
		status.text = WorksPanel.error_text(done)
	SandboxWorkspace.changed.emit()
	return done


## FAT1d / ACID2d-1: helper for city/port feedstock purchase row + "買い付けを設定する" button.
func _add_feedstock_row(
	feedstock: String,
	market: Dictionary,
	row_key: String,
	row_name: String,
	btn_name: String,
	dialog_prefix: String,
	command: String,
	rate_scale: float,
) -> void:
	var row := View.label(tr(row_key) % WorksPanel.tonnes(float(market.get(feedstock + "_annual_cap_t", 0.0))), "MonoLabel", true)
	row.name = row_name
	warehouse_rows.add_child(row)
	var btn := View.button(warehouse_rows, tr("works.feed.configure_button"), func(): _configure_feedstock(feedstock, market, dialog_prefix, command, rate_scale))
	btn.name = btn_name


## FAT1d: tallow / R2 coconut-oil feedstock purchase pools + soap incumbent row.
func soap_market_rows(works_read: Dictionary) -> void:
	if warehouse_rows.find_child("SoapIncumbentsTitle", false, false) != null: return
	var market: Variant = works_read.get("soap_market")
	if not market is Dictionary or not bool((market as Dictionary).get("started", false)): return
	var m: Dictionary = market
	_add_feedstock_row("tallow", m, "works.feed.tallow_row", "SoapFeedTallowRow", "SoapFeedConfigure_tallow", "SoapFeed", "set_soap_feed_order_in", 1.0)
	if bool(m.get("coconut_oil_port", false)):
		_add_feedstock_row("coconut_oil", m, "works.feed.coconut_row", "SoapFeedCoconutRow", "SoapFeedConfigure_coconut_oil", "SoapFeed", "set_soap_feed_order_in", 1.0)
	var title := View.label(tr("regional_inventory.soap_market.incumbents_title"), "SectionTitle")
	title.name = "SoapIncumbentsTitle"
	warehouse_rows.add_child(title)
	var share := roundi(float(m.get("incumbent_utilization_previous_day", 0.0)) * 100.0)
	var row := View.label(tr("regional_inventory.soda_market.incumbents") % [Bar.mass_number(float(m.get("incumbent_wet_kg_per_day", 0.0))), share], "MonoLabel", true)
	row.name = "SoapIncumbents"
	warehouse_rows.add_child(row)
	for key: String in ["regional_inventory.soda_market.note_day", "regional_inventory.soda_market.note_incumbents"]:
		var note := View.label(tr(key), "MutedLabel", true)
		note.name = "SoapMarketNote_" + key.get_slice(".", 2)
		warehouse_rows.add_child(note)


## FAT1d: dialog to configure daily tallow or coconut-oil buying (0 stops).
func configure_feedstock(feedstock: String, market: Dictionary) -> ConfirmationDialog:
	return _configure_feedstock(feedstock, market, "SoapFeed", "set_soap_feed_order_in", 1.0)


## Shared FAT1d / ACID2d-1 feedstock buying dialog (daily tonnes/day, 0 stops).
func _configure_feedstock(
	feedstock: String,
	market: Dictionary,
	prefix: String,
	command: String,
	rate_scale: float,
) -> ConfirmationDialog:
	var item_label := WorksPanel.item_name(feedstock)
	var city := RegionWorkspace.city_name(shown_region())
	var dialog := ConfirmationDialog.new()
	dialog.name = prefix + "Dialog"
	dialog.title = tr("works.feed.dialog_title") % [item_label, city]
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = prefix + "Content"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var rate := WorksPanel.value_row(content, "works.feed.rate_label", prefix + "Rate", "%s", 0.0, 500.0, 0.01)
	rate.value = float(market.get(feedstock + "_order_t_per_day", 0.0))
	var stop_note := View.label(tr("works.feed.stop_note"), "MutedLabel", true)
	stop_note.name = prefix + "StopNote"
	content.add_child(stop_note)
	var price := View.label(tr("works.feed.price_line") % export_price_text(float(market.get(feedstock + "_price_per_kg", 0.0))), "MonoLabel", true)
	price.name = prefix + "Price"
	content.add_child(price)
	# HP1e-2: the nitre merchants have no yearly limit [provisional].
	if feedstock != "nitre":
		var avail := View.label(tr("works.feed.available_line") % WorksPanel.tonnes(float(market.get(feedstock + "_available_t", 0.0))), "MonoLabel", true)
		avail.name = prefix + "Available"
		content.add_child(avail)
	var dest := View.label(tr("works.feed.destination_line") % city, "MutedLabel", true)
	dest.name = prefix + "Destination"
	content.add_child(dest)
	dialog.get_ok_button().text = tr("works.feed.confirm_button")
	dialog.get_cancel_button().text = tr("mine.panel.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var args := [RegionWorkspace.session, shown_region(), rate.value * rate_scale]
		if feedstock != "nitre": args.insert(2, feedstock)
		var done: Dictionary = SandboxWorkspace.session.callv(command, args)
		if done.get("ok", false):
			status.text = (tr("works.feed.notice_stopped") % item_label) if rate.value <= 0.0 else (tr("works.feed.notice_set") % [item_label, WorksPanel.tonnes(rate.value)])
		else:
			status.text = tr("works.repair.funds") if str(done.get("error", {}).get("code", "")) == "funds" else WorksPanel.error_text(done)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 280))
	return dialog


## FAT1d 「市場で売る」 for soap at the region's city.
func sell_soap() -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.session.call("quote_soap_sale_in", RegionWorkspace.session, shown_region())
	if not quote.get("ok", false):
		status.text = WorksPanel.error_text(quote)
		return quote
	soap_sale_dialog(quote)
	return quote


func soap_sale_dialog(quote: Dictionary) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "SoapSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.max_size = Vector2i(760, 480)
	var content := VBoxContainer.new()
	content.name = "SoapSaleContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("works.soap.sell_dialog") % [quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.silver))), export_price_text(float(quote.effective_price_per_kg))], "", true)
	text.name = "SoapSaleText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	var active := View.label(tr("works.soap.sell_active") % roundi(float(quote.get("active_fraction", 0.0)) * 100.0), "MutedLabel", true)
	active.name = "SoapSaleActive"
	active.custom_minimum_size.x = 600
	content.add_child(active)
	var analyzed := bool(quote.get("water_analyzed", false))
	var hardness_text: String = (tr("works.soap.sell_hardness") % ("%.1f" % float(quote.get("water_hardness_mg_l", 0.0)))) if analyzed else tr("works.soap.sell_hardness_unmeasured")
	var hardness := View.label(hardness_text, "MutedLabel", true)
	hardness.name = "SoapSaleHardness"
	hardness.custom_minimum_size.x = 600
	content.add_child(hardness)
	if analyzed:
		var washes := View.label(tr("works.soap.sell_washes") % Bar.grouped(str(roundi(float(quote.get("washes", 0.0))))), "MutedLabel", true)
		washes.name = "SoapSaleWashes"
		washes.custom_minimum_size.x = 600
		content.add_child(washes)
	var freight := View.label(tr("works.pig_iron.sell_freight") % Bar.grouped(str(int(quote.get("freight_silver", 0)))), "MutedLabel", true)
	freight.name = "SoapSaleFreight"
	freight.custom_minimum_size.x = 600
	content.add_child(freight)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.session.call("sell_soap_in", RegionWorkspace.session, shown_region())
		if sale.get("ok", false):
			status.text = tr("regional_inventory.refresh.status_text") % [WorksPanel.item_name("soap"), quantity(float(sale.mass_kg)), Bar.money(int(sale.amount))]
		else:
			status.text = WorksPanel.error_text(sale)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 260))
	return dialog


## ECON1b: the merchant's price of a lot is the mean remote price over the
## lot, so it is shown to 0.001 silver (the reference prices 59.714 and 68.54
## read as before).
static func export_price_text(price: float) -> String:
	return str(snappedf(price, 0.001)).trim_suffix(".0")

## ECON1 screens (addition): a market quote's mean price per kg of the
## measured component, the basis of the merchant's price above it.
static func market_price_per_kg(quote: Dictionary) -> float:
	return float(quote.get("base_price_per_kg", 0.0)) * float(quote.get("demand_price_coefficient", 0.0))

func not_bought_text(component: String) -> String:
	return tr("RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT") % [RegionWorkspace.city_name(shown_region()), Formula.format_formula(component, 0)]

## Why the merchant refused a lot: its freight eats the remote price at any
## quantity (BAL6), or (ECON1 screens 4) this lot is too large for the remote
## market and a smaller one would sell; any other error as reported.
func export_refusal_text(error: Dictionary, component: String) -> String:
	if str(error.get("code", "")) != "export_not_bought": return str(error.get("message", ""))
	var state: Dictionary = SandboxWorkspace.regional_state(shown_region()) if SandboxWorkspace.active else {}
	if state.is_empty() or _merchant_refuses(state, component): return not_bought_text(component)
	return tr("regional_inventory.sell_export.lot_too_large")

func sell_export(component: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.quote_sale(component, true, shown_region())
	if not quote.get("ok", false):
		status.text = export_refusal_text(quote.get("error", {}), component)
		return quote
	# ECON1 screens 1: the same lot at the region's own market, for comparison.
	var market: Dictionary = SandboxWorkspace.quote_sale(component, false, shown_region())
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseExportConfirmation"
	dialog.title = tr("regional_inventory.refresh.button_2")
	dialog.max_size = Vector2i(760, 480)
	# The sentence and its muted comparison line as one column (the dialog's
	# own text would overlap an added child).
	var content := VBoxContainer.new()
	content.name = "ExportContent"
	content.add_theme_constant_override("separation", 8)
	dialog.add_child(content)
	var text := View.label(tr("regional_inventory.sell_export.dialog_dialog_text") % [Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), export_price_text(float(quote.base_price_per_kg))], "", true)
	text.name = "ExportText"
	text.custom_minimum_size.x = 600
	content.add_child(text)
	if market.get("ok", false):
		var comparison := View.label(tr("regional_inventory.sell_export.market_comparison") % [Bar.grouped(str(int(market.amount))), export_price_text(market_price_per_kg(market))], "MutedLabel", true)
		comparison.name = "ExportMarketComparison"
		comparison.custom_minimum_size.x = 600
		content.add_child(comparison)
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button_2")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.sell(component, true, shown_region())
		status.text = "" if sale.get("ok", false) else export_refusal_text(sale.get("error", {}), component)
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote

## OPS1: the lines under a factory's status, [text, theme variation] each:
## the player's pause or the crew's reassembly, else the last day's saved
## reasons, else (an older save, no saved reason) the fallback sentence for
## every short feed.
static func reason_lines(factory: Dictionary) -> Array:
	var status := str(factory.get("status", ""))
	if status == "paused":
		return [[str(TranslationServer.translate("factory_operation.reason.paused")) % int(factory.get("reassembly_days", 0)), "NoteLabel"]]
	if status == "reassembling":
		return [[str(TranslationServer.translate("factory_operation.reason.reassembling")) % int(factory.get("crew_ready_day", 0)), "NoteLabel"]]
	if status == "running": return []
	var lines := []
	for reason: Dictionary in factory.get("reasons", []):
		lines.append([reason_text(reason, factory), "NoteLabel" if str(reason.get("kind", "")) in NOTE_REASONS else "WarningLabel"])
	if lines.is_empty() and int(factory.get("waiting_days", 0)) > 0:
		for missing: Variant in factory.get("missing_materials", []):
			lines.append([str(TranslationServer.translate("regional_inventory.refresh.label_10")) % [str(missing), int(factory.get("waiting_days", 0))], "WarningLabel"])
	return lines

## The catalog sentence of one saved reason code.
static func reason_text(reason: Dictionary, factory: Dictionary) -> String:
	var kind := str(reason.get("kind", ""))
	var material := str(reason.get("material", ""))
	if kind == "in_transit" and reason.get("arrival_day") != null:
		return str(TranslationServer.translate("factory_operation.reason.in_transit_day")) % [material, int(reason.arrival_day)]
	if kind == "operating_funds":
		return str(TranslationServer.translate("factory_operation.reason.operating_funds"))
	# HP1e-2: a lead chamber on ammonia without it in the warehouse.
	if kind == "no_warehouse_ammonia":
		return str(TranslationServer.translate("works.reason.no_liquid_ammonia"))
	if kind == "damaged":
		return str(TranslationServer.translate("works.reason.damaged"))
	if kind == "intake_salted":
		return str(TranslationServer.translate("factory_operation.reason.intake_salted"))
	if kind == "missing":
		return str(TranslationServer.translate("regional_inventory.refresh.label_10")) % [material, int(factory.get("waiting_days", 0))]
	return str(TranslationServer.translate(REASON_KEYS.get(kind, "regional_inventory.refresh.label_10"))) % material

## 「{製法}の工場（{地域名}）」 of a factory of the shown region.
func factory_name(factory: Dictionary) -> String:
	return tr("factory_operation.factory_name") % [method_name(str(factory.get("method_code", ""))), RegionWorkspace.region_name(shown_region())]

## OPS1: confirm 「休止」 (paused false) or 「再開」 of a factory.
func confirm_factory_command(id: int, paused: bool) -> Dictionary:
	var factory: Dictionary = {}
	for item: Dictionary in SandboxWorkspace.regional_state(shown_region()).get("factories", []):
		if int(item.id) == id: factory = item
	if factory.is_empty(): return {"ok": false}
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryResumeConfirmation" if paused else "FactoryPauseConfirmation"
	dialog.title = tr("factory_operation.button.resume") if paused else tr("factory_operation.button.pause")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = (tr("factory_operation.confirm.resume") % [factory_name(factory), int(factory.get("reassembly_days", 0))]) if paused else (tr("factory_operation.confirm.pause") % factory_name(factory))
	dialog.get_ok_button().text = dialog.title
	dialog.get_cancel_button().text = tr("factory_operation.button.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var region := shown_region()
	dialog.confirmed.connect(func():
		var result: Dictionary = SandboxWorkspace.resume_factory(region, id) if paused else SandboxWorkspace.pause_factory(region, id)
		status.text = "" if result.get("ok", false) else str(result.get("error", {}).get("message", tr("regional_inventory.sell_market.text")))
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return {"ok": true, "dialog": dialog}

## ORG1f-2: 「実験台へ送る」 of the warehouse's alizarin paste to the dyeing
## bench (the same dialog as the petroleum bench's).
func _send_paste(held_kg: float) -> void:
	var bench: GDScript = load("res://scripts/petroleum_lab_panel.gd")
	var dyeing: GDScript = load("res://scripts/dyeing_view.gd")
	var region := shown_region()
	bench.open_amount_dialog(self, held_kg, str(dyeing.send_refusal()),
		func(grams: int) -> Dictionary: return dyeing.send_paste(region, grams),
		func(reply: Dictionary):
			status.text = str(dyeing.paste_sent_text(reply) if reply.get("ok", false) else dyeing.paste_send_error_text(reply))
			refresh())


## PET1c-2: 「実験台へ送る」 from a lead-chamber works' acid warehouse.
func _send_acid(id: int, held_kg: float) -> void:
	var bench: GDScript = load("res://scripts/petroleum_lab_panel.gd")
	bench.open_send_dialog(self, shown_region(), "acid", id, held_kg, func(reply: Dictionary):
		status.text = str(bench.sent_text(reply) if reply.get("ok", false) else bench.send_error_text(reply))
		refresh())


func select_factory(id: int) -> void:
	selected_factory = id
	refresh()

func sell_market(component: String) -> Dictionary:
	var quote: Dictionary = SandboxWorkspace.quote_sale(component, false, shown_region())
	if not quote.get("ok", false):
		status.text = str(quote.get("error", {}).get("message", tr("regional_inventory.sell_market.text")))
		return quote
	var dialog := ConfirmationDialog.new()
	dialog.name = "WarehouseSaleConfirmation"
	dialog.title = tr("regional_inventory.refresh.button")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("regional_inventory.sell_market.dialog_dialog_text") % [component_name(str(quote.component)), quantity(float(quote.mass_kg.value)), RegionWorkspace.city_name(shown_region()), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value)*100), int(quote.transport_days)]
	dialog.get_ok_button().text = tr("regional_inventory.refresh.button")
	dialog.get_cancel_button().text = tr("regional_inventory.sell_export.button")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	dialog.confirmed.connect(func():
		var sale: Dictionary = SandboxWorkspace.sell(component, false, shown_region())
		status.text = "" if sale.get("ok", false) else str(sale.get("error", {}).get("message", tr("regional_inventory.sell_market.text")))
		SandboxWorkspace.changed.emit()
		dialog.queue_free())
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(640, 200))
	return quote

static func component_name(component: String, fallback: String = "") -> String:
	# ELEC2d: the sales of the electrolysis works' wares.
	if component in ["bleaching_powder", "caustic_soda"]:
		return WorksPanel.item_name(component)
	# FAT1e: the market's 「グリセリン」 (the warehouse's item is 「粗グリセリン」).
	if component == "glycerin":
		return str(TranslationServer.translate("works.market_item.glycerin"))
	if component == "NaCl":
		return fallback if not fallback.is_empty() else str(TranslationServer.translate("RUST_REGIONAL_MATERIAL_SALT"))
	# ECON2b-2: the merchant market's 「硫酸」「アンモニア」.
	if component == "H2SO4":
		return str(TranslationServer.translate("regional_inventory.market_item.sulfuric_acid"))
	if component == "NH3":
		return str(TranslationServer.translate("regional_inventory.market_item.ammonia"))
	# ORG1f-2: the dye market's 「染料」 (the warehouse's item is the paste).
	if component == "dye":
		return str(TranslationServer.translate("works.market_item.dye"))
	# PET1d: the lamp oil, wax and naphtha markets' names.
	if PETROLEUM_WARES.has(component):
		return str(TranslationServer.translate(str(PETROLEUM_WARES[component].market)))
	# HP1e-2: the nitric acid market's 「硝酸」.
	if component == "HNO3":
		return WorksPanel.item_name("nitric_acid")
	return Formula.format_formula(component, 0)


static func method_name(method: String) -> String:
	if method in ["saltworks", "Saltworks"]: return str(TranslationServer.translate("RUST_INDUSTRY_ROUTE_SALTWORKS"))
	if method == "lead_chamber": return str(TranslationServer.translate("RUST_INDUSTRY_ROUTE_LEAD_CHAMBER"))
	return str(TranslationServer.translate("regional_inventory.method_name.text")) if method in ["solvay", "Solvay", "ammonia"] else str(TranslationServer.translate("regional_inventory.method_name.text_2"))

## The regional warehouse's items other than product lots (`mines_in`), those
## holding any mass.
## MET1c: the warehouse's whole-ore lots from mines (not the kept cinder,
## which is a warehouse item of its own).
static func ore_lots(read: Dictionary) -> Array:
	var items: Array = []
	if not read.get("ok", false): return items
	for lot: Dictionary in read.get("warehouse_lots", []):
		if str(lot.get("key", "")) != "cinder" and float(lot.get("kg", 0)) > 0.0: items.append(lot)
	return items


## MET1d-3.1 (design 「MET1d-3 の文言とデザイン」5): the warehouse lots'
## names; a name two lots share gets the place each lies at,
## 「%s（東 %s km・南 %s km）」.
static func lot_names_with_places(lots: Array) -> Array:
	var labels: Array = lots.map(func(lot): return MetallurgyPanel.warehouse_lot_name(lot))
	var counts := {}
	for label: String in labels: counts[label] = int(counts.get(label, 0)) + 1
	for index in labels.size():
		var lot: Dictionary = lots[index]
		if int(counts[labels[index]]) > 1 and lot.has("x_m"):
			labels[index] = place_name(str(labels[index]), lot)
	return labels

## 「%s（東 %s km・南 %s km）」 of a lot or source with its point.
static func place_name(label: String, at: Dictionary) -> String:
	return str(TranslationServer.translate("works.lot_place")) % [label, "%.2f" % (float(at.x_m) / 1000.0), "%.2f" % (float(at.z_m) / 1000.0)]

## MET1c: 「焼鉱を倉庫に残す」 and its note in the works' detail.
func add_keep_cinder(factory: Dictionary, id: int) -> CheckBox:
	var keep := CheckBox.new()
	keep.name = "FactoryKeepCinder_%d" % id
	keep.text = tr("factory_operation.keep_cinder")
	keep.button_pressed = bool(factory.get("keep_cinder", false))
	keep.toggled.connect(set_keep_cinder.bind(id))
	factory_details.add_child(keep)
	var keep_note := View.label(tr("factory_operation.keep_cinder_note"), "MutedLabel", true)
	keep_note.name = "FactoryKeepCinderNote_%d" % id
	factory_details.add_child(keep_note)
	return keep


## MET1c 「焼鉱を倉庫に残す」 of a pyrite-fired lead-chamber works.
func set_keep_cinder(keep: bool, id: int) -> Dictionary:
	var done: Dictionary = SandboxWorkspace.session.call("set_keep_cinder_in", RegionWorkspace.session, shown_region(), id, keep)
	if not done.get("ok", false):
		status.text = str(done.get("error", {}).get("message", ""))
		return done
	SandboxWorkspace.changed.emit()
	return done


## ACID2d-2: Leblanc factory HCl absorption tower rows, equip button, and water control.
func add_hcl_absorber(factory: Dictionary, id: int) -> void:
	var info: Dictionary = factory.get("hcl_absorber", {})
	var attached := bool(info.get("attached", false))
	var emitted_kg := float(info.get("emitted_hcl_kg_per_day", 0.0))
	if not attached:
		var emitted_row := View.label(tr("factory_operation.hcl_absorber.emitted_unequipped") % ("%.2f" % emitted_kg), "MonoLabel", true)
		emitted_row.name = "FactoryHclEmitted_%d" % id
		factory_details.add_child(emitted_row)
		var cost := int(info.get("cost_silver", 0))
		var btn := View.button(factory_details, tr("factory_operation.hcl_absorber.button") % Bar.grouped(str(cost)), confirm_hcl_absorber.bind(id, cost))
		btn.name = "FactoryAddHclAbsorber_%d" % id
		return
	var rec_row := View.label(tr("factory_operation.hcl_absorber.recovered") % [WorksPanel.tonnes(float(info.get("recovered_t_per_day", 0.0))), "%.1f" % float(info.get("hcl_percent", 0.0))], "MonoLabel", true)
	rec_row.name = "FactoryHclRecovered_%d" % id
	factory_details.add_child(rec_row)
	var emit_row := View.label(tr("factory_operation.hcl_absorber.emitted") % ["%.2f" % emitted_kg, "%.1f" % float(info.get("recovery_percent", 0.0))], "MonoLabel", true)
	emit_row.name = "FactoryHclEmitted_%d" % id
	factory_details.add_child(emit_row)
	var max_w := float(info.get("max_water_t_per_day", 5.0))
	var water_spin := WorksPanel.rate_row(factory_details, "factory_operation.hcl_absorber.water_rate", "FactoryHclWater_%d" % id)
	water_spin.min_value = 0.0
	water_spin.max_value = max_w * 2.0
	water_spin.step = 0.001
	water_spin.set_value_no_signal(float(info.get("water_t_per_day", info.get("default_water_t_per_day", 0.0))))
	var apply := View.button(factory_details, tr("mine.rate.apply"), func(): set_hcl_absorber_water(id, water_spin.value, max_w))
	apply.name = "FactoryHclWaterApply_%d" % id
	var note := View.label(tr("factory_operation.hcl_absorber.note"), "MutedLabel", true)
	note.name = "FactoryHclNote_%d" % id
	factory_details.add_child(note)


func confirm_hcl_absorber(id: int, cost: int) -> ConfirmationDialog:
	var dialog := ConfirmationDialog.new()
	dialog.name = "FactoryHclAbsorberConfirmation"
	dialog.title = tr("factory_operation.hcl_absorber.ok")
	dialog.dialog_autowrap = true
	dialog.max_size = Vector2i(760, 480)
	dialog.dialog_text = tr("factory_operation.hcl_absorber.confirm") % Bar.grouped(str(cost))
	dialog.get_ok_button().text = tr("factory_operation.hcl_absorber.ok")
	dialog.get_cancel_button().text = tr("factory_operation.button.cancel")
	View.style_dialog(dialog, preload("res://themes/instrument.tres"))
	var reg := shown_region()
	dialog.confirmed.connect(func():
		dialog.queue_free()
		var done: Dictionary = SandboxWorkspace.session.call("add_hcl_absorber_in", RegionWorkspace.session, reg, id)
		if done.get("ok", false):
			status.text = tr("factory_operation.hcl_absorber.attached") % Bar.grouped(str(int(done.get("silver", cost))))
			RegionWorkspace.refresh_view()
			SandboxWorkspace.changed.emit()
		else:
			status.text = str(done.get("error", {}).get("message", "")))
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered(Vector2i(520, 160))
	return dialog


func set_hcl_absorber_water(id: int, water_t_per_day: float, max_water_t: float) -> Dictionary:
	if water_t_per_day < 0.0 or water_t_per_day > max_water_t:
		status.text = tr("factory_operation.hcl_absorber.out_of_range") % WorksPanel.tonnes(max_water_t)
		return {"ok": false}
	var done: Dictionary = SandboxWorkspace.session.call("set_hcl_absorber_water_in", RegionWorkspace.session, shown_region(), id, water_t_per_day)
	if not done.get("ok", false):
		status.text = str(done.get("error", {}).get("message", ""))
		return done
	status.text = tr("works.result.rate_changed")
	RegionWorkspace.refresh_view()
	SandboxWorkspace.changed.emit()
	return done


static func ore_stock(read: Dictionary) -> Array:
	var items: Array = []
	if not read.get("ok", false): return items
	for item: Dictionary in read.get("warehouse", []):
		if float(item.get("kg", 0)) > 0.0: items.append(item)
	return items

static func quantity(kg: float) -> String:
	return Bar.mass_text(kg)

## PROC5c: actual daily brine purification reagents/sludge (from ledger only,
## never pre-production estimates) or explicit bypass text for ammonia works.
static func purification_lines(factory: Dictionary) -> Array[Dictionary]:
	if str(factory.get("method_code", "")) != "ammonia":
		return []
	if not bool(factory.get("purification_active", false)):
		return [{"suffix": "None", "text": str(TranslationServer.translate("regional_inventory.purification.none")), "style": "NoteLabel"}]
	var actual: Variant = factory.get("actual_purification")
	if not (actual is Dictionary):
		return []
	var usage: Dictionary = actual
	return [
		{"suffix": "Lime", "text": str(TranslationServer.translate("regional_inventory.purification.lime")).replace("{量}", quantity(float(usage.get("lime_kg_per_day", 0.0)))), "style": "NoteLabel"},
		{"suffix": "Soda", "text": str(TranslationServer.translate("regional_inventory.purification.soda")).replace("{量}", quantity(float(usage.get("soda_recycled_kg_per_day", 0.0)))), "style": "NoteLabel"},
		{"suffix": "Sludge", "text": str(TranslationServer.translate("regional_inventory.purification.sludge")).replace("{量}", quantity(float(usage.get("sludge_kg_per_day", 0.0)))), "style": "NoteLabel"},
	]

## MINE1b: the procurement lines of a works' feeds (`factory_supplies_in`):
## 「{品目}：倉庫の{品目}を使います」, 「{品目}：鉱床から直接運びます」 or
## 「{品目}：{都市名} の商人から買います（{単価} 銀/kg）」. Water and brine taken at
## their source have no line, and the acid has its own line (CH1c-2).
static func supply_lines(supplies: Array, city: String) -> Array[String]:
	var lines: Array[String] = []
	for item: Dictionary in supplies:
		var cargo := str(item.get("cargo", ""))
		if cargo == "sulfuric_acid": continue
		var name := MinePanel.item_name(cargo)
		var line := ""
		match str(item.get("supply", "")):
			"warehouse", "depot": line = str(TranslationServer.translate("mine.supply.warehouse")) % [name, name]
			"deposit": line = str(TranslationServer.translate("mine.supply.deposit")) % name
			"merchant":
				var price: Variant = item.get("silver_per_kg")
				line = str(TranslationServer.translate("mine.supply.merchant")) % [name, city, export_price_text(float(price)) if price != null else "？"]
		if not line.is_empty() and not lines.has(line): lines.append(line)
	return lines

static func stream_name(stream: Dictionary, show_phase: bool = false) -> String:
	# CH1c-2 (design 倉庫の品目): 「硝石」 and 「焼鉱（酸化鉄）」.
	var material := str(stream.get("material", ""))
	if not material.is_empty():
		if material == "nitre":
			return str(TranslationServer.translate("regional_inventory.nitre"))
		return str(stream.get("component", material))
	var component := str(stream.get("component", ""))
	var charge := int(stream.get("charge", 0))
	var phase := str(stream.get("phase", ""))
	# Ions (non-zero charge) match only aqueous species so neutral solids/gases never collide.
	var phase_ok := (charge == 0) or phase.is_empty() or phase == "aqueous"
	var species_key := "%s|%d" % [component, charge]
	var display := str(TranslationServer.translate(SPECIES_KEYS[species_key])) if phase_ok and SPECIES_KEYS.has(species_key) else Formula.format_formula(component, charge)
	if show_phase and PHASE_KEYS.has(phase):
		var phase_word := str(TranslationServer.translate(PHASE_KEYS[phase]))
		var sep := str(TranslationServer.translate("planet.list_separator"))
		if display.ends_with("）"):
			return display.left(-1) + sep + phase_word + "）"
		return display + "（" + phase_word + "）"
	return display

## Species keys (`component|charge`) present in 2+ distinct phases in `streams`.
static func multi_phase_keys(streams: Array) -> Dictionary:
	var phases_by_key: Dictionary = {}
	for stream: Dictionary in streams:
		if not str(stream.get("material", "")).is_empty():
			continue
		var phase := str(stream.get("phase", ""))
		if not PHASE_KEYS.has(phase):
			continue
		var key := "%s|%d" % [str(stream.get("component", "")), int(stream.get("charge", 0))]
		if not phases_by_key.has(key):
			phases_by_key[key] = {}
		phases_by_key[key][phase] = true
	var multi: Dictionary = {}
	for key: String in phases_by_key:
		if (phases_by_key[key] as Dictionary).size() >= 2:
			multi[key] = true
	return multi

## Sort streams descending by daily mass and fold < 0.005 kg/day rows into trace_count.
static func stream_rows(streams: Array) -> Dictionary:
	var sorted: Array = streams.duplicate()
	sorted.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		var ka := float(a.get("kg_per_day", 0.0))
		var kb := float(b.get("kg_per_day", 0.0))
		if not is_equal_approx(ka, kb):
			return ka > kb
		return stream_name(a, true) < stream_name(b, true))
	var visible: Array = []
	var trace_count := 0
	for stream: Dictionary in sorted:
		if float(stream.get("kg_per_day", 0.0)) < TRACE_THRESHOLD_KG:
			trace_count += 1
		else:
			visible.append(stream)
	return {"visible": visible, "trace_count": trace_count}

## 「硫酸（{値}%）」 (H2SO4 mass fraction).
static func acid_text(fraction: float) -> String:
	return str(TranslationServer.translate("regional_inventory.acid")) % ("%.1f" % (fraction * 100.0))

## P4c: the detail lines of lead-chamber works `factory_id` from the region's
## acid state (`acid_state_in`): 「鉛室の運転条件：…」 and 「実績の硫酸になった
## 割合 …（第 {日} 日〜第 {日} 日）」 (the mean of the works' recorded days) or 「…
## まだ運転の記録がありません」. Empty when the state has no such works.
static func lead_chamber_lines(acid_state: Dictionary, factory_id: int) -> Array[String]:
	var lines: Array[String] = []
	for work: Dictionary in acid_state.get("works", []):
		if int(work.factory_id) != factory_id: continue
		var conditions: Dictionary = work.get("conditions", {})
		lines.append(str(TranslationServer.translate("regional_inventory.lead_conditions")) % ["%.1f" % float(work.chamber_volume_m3), "%.1f" % (float(conditions.chamber_temperature_k) - 273.15), "%.2f" % float(conditions.nitre_per_100_sulfur)])
		var total := 0.0
		var count := 0
		var first_day := 0
		var last_day := 0
		for reading: Dictionary in acid_state.get("history", []):
			if int(reading.factory_id) != factory_id: continue
			total += float(reading.conversion)
			count += 1
			first_day = int(reading.day) if count == 1 else mini(first_day, int(reading.day))
			last_day = maxi(last_day, int(reading.day))
		if count == 0:
			lines.append(str(TranslationServer.translate("regional_inventory.lead_actual_none")))
		else:
			lines.append(str(TranslationServer.translate("regional_inventory.lead_actual")) % ["%.1f" % (total / count * 100.0), first_day, last_day])
	return lines

## CH1c-2: where an acid-taking works takes its next lot: 「硫酸：倉庫の硫酸を
## 使います」, 「硫酸：他の地域から届いた硫酸を使います」 or 「硫酸：{都市名}
## の商人から買います（{単価} 銀/kg）」; "" for a works without acid.
static func acid_supply_text(supply: Variant, city: String) -> String:
	if not supply is Dictionary: return ""
	match str(supply.get("kind", "")):
		"warehouse": return str(TranslationServer.translate("factory_operation.acid_supply.warehouse"))
		"depot": return str(TranslationServer.translate("factory_operation.acid_supply.depot"))
		"merchant":
			var price: Variant = supply.get("silver_per_kg")
			# A market's mean price is rounded as every price shown (ECON2b-2).
			var unit := export_price_text(float(price)) if price != null else "？"
			return str(TranslationServer.translate("factory_operation.acid_supply.merchant")) % [city, unit]
	return ""
