extends RefCounted
## Deterministic real-LAB fixture shared by integration tests and screenshots.
## No player reports, hidden inventories or simulation results are fabricated.


static func quantity(value: float, unit: String, error: float = 0.0) -> Dictionary:
	return {"value": value, "unit": unit, "standard_uncertainty": error / 2.0, "maximum_error": error}


static func graph_ids(values: Array) -> Array[int]:
	var ids: Array[int] = []
	ids.assign(values)
	return ids


static func new_lab(seed: int = 12345) -> Dictionary:
	var lab: RefCounted = ClassDB.instantiate("LabSession")
	var result: Dictionary = lab.load_scenario("free-bench-v1", seed)
	return {"ok": true, "lab": lab} if result.ok else result


static func titration(base_ml: float, seed: int = 12345) -> Dictionary:
	var result := new_lab(seed)
	if not result.ok:
		return result
	var lab: RefCounted = result.lab
	# The scenario supplies known 500 mL stock bottles. The prescribed volumes
	# are preparation inputs, never inferred from the resulting hidden mixture.
	var operations := [
		{"SetBath": {"vessel": "beaker-1", "temperature_k": 298.15}},
		{"Transfer": {"from": "acid", "to": "beaker-1", "fraction": 10.0 / 500.0, "selection": "Liquid"}},
		{"Transfer": {"from": "base", "to": "beaker-1", "fraction": base_ml / 500.0, "selection": "Liquid"}},
		{"Mix": {"vessel": "beaker-1"}},
		{"Indicate": {"vessel": "beaker-1", "indicator": "BromothymolBlue"}},
		{"Measure": {"vessel": "beaker-1", "instrument": "ph-meter", "tare_kg": 0.0}},
	]
	for operation: Dictionary in operations:
		result = lab.execute_json(JSON.stringify(operation))
		if not result.ok:
			return result
	return {"ok": true, "lab": lab}


static func metadata_for(id: int, day: int, aliquot: String, method: String, base_ml: float) -> Dictionary:
	return {
		"id": id, "date": {"day": day, "second_of_day": 100},
		"purpose": "塩基の添加量と中性付近の変化を比較する", "method": method,
		"aliquot": aliquot, "conditions": {"base_volume": quantity(base_ml * 1e-6, "CubicMetre", 1e-7)},
		"notes": "25 ℃恒温槽。体積は調製時の設定値。測定と指示薬の結果から考察する。",
	}


static func measurement_ref(record_id: int, record: Dictionary) -> Dictionary:
	for step in range(record.steps.size()):
		var measurements: Array = record.steps[step].report.measurements
		for datum in range(measurements.size()):
			if measurements[datum].vessel == "beaker-1" and measurements[datum].instrument == "ph-meter":
				return {"record": record_id, "step": step, "datum": {"Measurement": datum}}
	return {}


static func evidence(id: int, source: Dictionary, stance: String, role: Variant) -> Dictionary:
	return {
		"id": id, "source": source, "stance": stance, "role": role,
		"rationale": "記録された指示薬の色と不確かさ付きpH測定に基づく解釈。科学的真偽の保証ではない。",
	}


static func _apply(notebook: RefCounted, actions: Array) -> Dictionary:
	for action: Array in actions:
		var result: Dictionary = notebook.callv(action[0], action[1])
		if not result.ok:
			return result
	return {"ok": true}


static func _insert(notebook: RefCounted, data: Dictionary, id: int, day: int, base_ml: float, method: String, seed: int = 12345) -> Dictionary:
	var experiment := titration(base_ml, seed)
	if not experiment.ok:
		return experiment
	var metadata := metadata_for(id, day, "分取-%d" % id, method, base_ml)
	var result: Dictionary = notebook.insert_record(experiment.lab, metadata)
	if not result.ok:
		return result
	data.labs[id] = experiment.lab
	data.records[id] = result.record
	data.metadata[id] = metadata
	data.references[id] = measurement_ref(id, result.record)
	return {"ok": true}


static func _snapshot(notebook: RefCounted, data: Dictionary, name: String) -> Dictionary:
	var result: Dictionary = notebook.assess_claim(1)
	if result.ok:
		data.assessments[name] = result.assessment
		data.stages.append(result.assessment.stage)
	return result


static func populate(notebook: RefCounted) -> Dictionary:
	var data := {
		"ok": true, "labs": {}, "records": {}, "metadata": {}, "references": {},
		"record_ids": [1, 2, 3, 4], "graph_record_ids": graph_ids([1, 2, 4]),
		"graph_query": {"condition": "base_volume", "measurement": {"vessel": "beaker-1", "instrument": "ph-meter"}},
		"assessments": {}, "stages": [], "claim_id": 1, "contradiction_claim_id": 2,
		"template_id": 1, "derived_template_id": 2, "derived_condition": "step.2.fraction",
	}
	var result := _apply(notebook, [
		["set_sample", [{"id": 1, "label": "未知試料 A", "identification_candidates": ["塩化物を含む可能性（未検証）"]}]],
		["add_claim", [1, "規定量の塩基添加で酸性から中性付近に変化する"]],
	])
	if not result.ok:
		return result
	result = _snapshot(notebook, data, "unobserved")
	if not result.ok:
		return result
	result = _insert(notebook, data, 1, 1, 5.0, "BTB比色・参考pH測定")
	if not result.ok:
		return result
	result = notebook.link_evidence(1, evidence(1, data.references[1], "Supports", "Observation"))
	if not result.ok:
		return result
	result = _snapshot(notebook, data, "observed")
	if not result.ok:
		return result
	result = notebook.set_hypothesis(1, "同じ調製条件で塩基10 mLを加えるとpHは7付近になる")
	if not result.ok:
		return result
	result = _snapshot(notebook, data, "candidate")
	if not result.ok:
		return result
	# Register before the validation record exists: event ordering is significant.
	result = notebook.register_prediction(1, {
		"id": 1, "statement": "別分取で10 mL添加時のpHは7.00 ± 0.05となる",
		"expected": {"Measurement": quantity(7.0, "Ph", 0.05)},
	})
	if not result.ok:
		return result
	# NOTE2c: a bench session of its own (its seed numbers the experiment), so
	# the validation reads another sample.
	result = _insert(notebook, data, 2, 1, 10.0, "pH定量測定", 12347)
	if not result.ok:
		return result
	result = notebook.link_evidence(1, evidence(2, data.references[2], "Supports", {"Validation": {"prediction": 1, "baseline": 1, "control": null}}))
	if not result.ok:
		return result
	result = _snapshot(notebook, data, "verified")
	if not result.ok:
		return result
	result = _insert(notebook, data, 3, 2, 10.0, "pH定量測定", 12346)
	if not result.ok:
		return result
	result = notebook.link_evidence(1, evidence(3, data.references[3], "Supports", {"Reproduction": {"baseline": 2}}))
	if not result.ok:
		return result
	result = _snapshot(notebook, data, "reproducible")
	if not result.ok:
		return result
	result = _insert(notebook, data, 4, 3, 15.0, "pH定量測定")
	if not result.ok:
		return result
	# A separate player claim preserves a reproducible example alongside an
	# unresolved contradiction. Neither claim changes what the LAB can do.
	result = _apply(notebook, [
		["add_claim", [2, "添加量に関係なく酸性のままである"]],
		["set_hypothesis", [2, "塩基を増やしてもpHは変わらないという仮説"]],
		["link_evidence", [2, evidence(1, data.references[1], "Supports", "Observation")]],
		["link_evidence", [2, evidence(2, data.references[4], "Contradicts", "Observation")]],
		["save_template", [1, 2, "中性付近の測定 v1"]],
		["derive_template", [2, 1, "塩基の移送割合を増やす v2", "step.2.fraction", quantity(0.03, "Fraction")]],
	])
	if not result.ok:
		return result
	# base_volume is an external preparation declaration: deriving an operation
	# does not rewrite that declaration. A new run must receive fresh metadata.
	result = notebook.assess_claim(2)
	if not result.ok:
		return result
	data.assessments.contradiction = result.assessment
	result = notebook.graph_series(data.graph_record_ids, data.graph_query)
	if not result.ok:
		return result
	data.series = result.series
	return data
