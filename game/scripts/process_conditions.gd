extends RefCounted
## Public operating settings. Display units are kg/h, m² and fractions [0,1].
const SCALES := ["LAB", "PILOT", "INDUSTRY"]
const LENGTH := {"LAB": 0.1, "PILOT": 1.0, "INDUSTRY": 10.0}
## Screen names of the condition fields (the same labels as the facility panel).
const FIELD_KEYS := {
	"area_m2": "facility.render_operating.text_6", "fuel_id": "facility_data.port_name.fuel",
	"fuel_kg_h": "facility.render_operating.text_10", "water_removal_fraction": "facility.render_operating.text_11",
	"retained_liquid_fraction": "facility.render_operating.text_12", "wash_water_kg_h": "facility.render_operating.text_4",
	"purge_fraction": "facility.render_operating.text_2",
}
## Screen names of the stored scale codes (the codes stay in save data).
const SCALE_KEYS := {"LAB": "process_conditions.scale_name.lab", "PILOT": "process_conditions.scale_name.pilot", "INDUSTRY": "process_conditions.scale_name.industry"}
const FIELDS := {
	"intake": [], "clarifier": [],
	"evaporator": ["area_m2", "fuel_id", "fuel_kg_h", "water_removal_fraction"],
	"crystallizer": [], "centrifuge": ["retained_liquid_fraction"],
	"washer": ["wash_water_kg_h"], "dryer": ["area_m2", "fuel_id", "fuel_kg_h"],
	"purge": ["purge_fraction"],
}

static func scale_name(scale: Variant) -> String:
	var code := str(scale)
	return str(TranslationServer.translate(SCALE_KEYS[code])) if SCALE_KEYS.has(code) else code

static func defaults() -> Dictionary:
	return {"scale": "PILOT", "fresh_water_kg_h": 3.6, "units": {}}

static func unit_defaults(type: String, scale: String) -> Dictionary:
	var length: float = LENGTH.get(scale, 1.0)
	var area := PI * length * length / 4.0
	var volume := length * length * length
	match type:
		"evaporator": return {"area_m2": area, "fuel_id": "wood", "fuel_kg_h": 1.08 * volume, "water_removal_fraction": 0.25}
		"dryer": return {"area_m2": area, "fuel_id": "wood", "fuel_kg_h": 0.072 * volume}
		"washer": return {"wash_water_kg_h": 0.0}
		"purge": return {"purge_fraction": 0.5}
		"centrifuge": return {"retained_liquid_fraction": 0.1}
	return {}

static func validate(value: Variant, layout: Dictionary) -> Dictionary:
	if not value is Dictionary or value.size() != 3 or not value.has_all(["scale", "fresh_water_kg_h", "units"]):
		return error(str(TranslationServer.translate("process_conditions.validate.error")))
	if value.scale not in SCALES or not number(value.fresh_water_kg_h) or value.fresh_water_kg_h <= 0 or not value.units is Dictionary:
		return error(str(TranslationServer.translate("process_conditions.validate.error_2")))
	var types := {}
	for unit: Dictionary in layout.units:
		types[unit.id] = unit.type
	for id: Variant in value.units:
		if not types.has(id) or not value.units[id] is Dictionary:
			return error(str(TranslationServer.translate("process_conditions.validate.error_3")))
		for key: Variant in value.units[id]:
			if key not in FIELDS[types[id]]:
				if not FIELD_KEYS.has(str(key)):
					return error(str(TranslationServer.translate("process_conditions.validate.error")))
				return error(str(TranslationServer.translate("process_conditions.validate.error_4")) + str(TranslationServer.translate(FIELD_KEYS[str(key)])))
			var setting: Variant = value.units[id][key]
			if key == "fuel_id":
				if setting not in ["wood", "charcoal", "coal"]:
					return error(str(TranslationServer.translate("process_conditions.validate.error_5")))
			elif not number(setting) or setting < 0:
				return error(str(TranslationServer.translate("process_conditions.validate.error_6")))
			elif key.ends_with("fraction") and setting > 1:
				return error(str(TranslationServer.translate("process_conditions.validate.error_7")))
			elif key == "area_m2" and setting <= 0:
				return error(str(TranslationServer.translate("process_conditions.validate.error_8")))
	return {"ok": true}

static func number(value: Variant) -> bool:
	return (value is int or value is float) and is_finite(float(value))

static func error(message: String) -> Dictionary:
	return {"ok": false, "error": message}
