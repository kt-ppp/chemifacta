extends RefCounted
## RES2b: the samples taken in the other regions, as the metallurgy, ceramics
## and fertilizer benches list them (the same sentences as the battery and
## nickel bench, `adv_bench_view.gd`): where a sample is, what sending it
## costs, and the sentences of the refusals.

const View = preload("res://scripts/research_notebook.gd")
## Refusals of taking a sample in or sending it, by code.
const REFUSALS := {
	"at_station": "adv_panel.refusal.at_station",
	"in_transit": "adv_panel.refusal.in_transit",
	"not_at_station": "adv_panel.refusal.not_at_station",
}


## The sentence of a refusal about a remote sample ("" for any other).
static func refusal_text(response: Dictionary) -> String:
	var code := str(response.get("error", {}).get("code", ""))
	if REFUSALS.has(code): return str(TranslationServer.translate(REFUSALS[code]))
	return ""


static func place_text(sample: Dictionary) -> String:
	match str(sample.place):
		"center": return str(TranslationServer.translate("adv_panel.remote.place.center"))
		"transit": return str(TranslationServer.translate("adv_panel.remote.place.transit")) % int(sample.arrive_day)
	return str(TranslationServer.translate("adv_panel.remote.place.station"))


## The reported land samples of the regions 2.. not yet on a bench, as bench
## list items: `kind` "remote", an `id` of its own (region and survey), `region`,
## `survey_id`, `place`, `text`.
static func items(name: String, region_name: Callable) -> Array:
	var listed: Array = []
	if not SandboxWorkspace.active or SandboxWorkspace.session == null: return listed
	var elsewhere: Dictionary = SandboxWorkspace.session.remote_bench_samples()
	for sample: Dictionary in elsewhere.get("samples", []):
		if not bool(sample.get("reported", false)): continue
		var line: String = str(TranslationServer.translate("adv_panel.remote.sample")) % [name, str(region_name.call(int(sample.region))), int(sample.day), place_text(sample)]
		listed.append({"kind": "remote", "id": "remote-%d-%d" % [int(sample.region), int(sample.id)],
			"region": int(sample.region), "survey_id": int(sample.id), "place": str(sample.place),
			"name": name, "label": line, "text": line})
	return listed


## The text of the send button: with the days and the freight when the sample
## is at a station.
static func ship_text(item: Dictionary) -> String:
	if str(item.get("kind", "")) == "remote" and str(item.place) == "station" and SandboxWorkspace.session != null:
		var quote: Dictionary = SandboxWorkspace.session.quote_sample_shipment(int(item.region))
		if quote.get("ok", false):
			return str(TranslationServer.translate("adv_panel.remote.ship_quote")) % [int(quote.days), int(quote.silver)]
	return str(TranslationServer.translate("adv_panel.remote.ship"))


static func is_remote(item: Dictionary) -> bool:
	return str(item.get("kind", "")) == "remote"


static func at_center(item: Dictionary) -> bool:
	return is_remote(item) and str(item.place) == "center"


static func at_station(item: Dictionary) -> bool:
	return is_remote(item) and str(item.place) == "station"


## 「送る」: the sample of `item` goes to the central laboratory.
static func ship(item: Dictionary) -> Dictionary:
	if not is_remote(item) or SandboxWorkspace.session == null: return {"ok": false}
	return SandboxWorkspace.session.ship_remote_sample(int(item.region), int(item.survey_id))
