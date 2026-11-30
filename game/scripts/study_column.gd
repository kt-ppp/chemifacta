extends RefCounted
## NOTE2b (docs/research/NOTE2b.md): what every experiment screen's notebook
## column does with its claim — which evidence a reproduction compares with,
## and why the newest evidence does not count yet.

const View = preload("res://scripts/research_notebook.gd")


## A screen's claim, with its sentence as the hypothesis: the screens have no
## hypothesis field of their own (NOTE2c, moved from N2b).
static func add_claim(notebook: RefCounted, id: int, statement: String) -> Dictionary:
	var response: Dictionary = notebook.add_claim(id, statement)
	if not response.get("ok", false): return response
	return notebook.set_hypothesis(id, statement)


## The evidence a reproduction compares with: the newest validation that
## counted; else the newest validation; else the claim's first evidence (the
## reasons then say a validated baseline is missing). `null` with no evidence.
static func reproduction_baseline(notebook: RefCounted, claim: Dictionary) -> Variant:
	var counted := {}
	var assessment: Dictionary = notebook.assess_claim(int(claim.id)).get("assessment", {})
	for explanation: Dictionary in assessment.get("explanations", []):
		if explanation.contributions.has("IndependentPredictedValidation"):
			counted[int(explanation.evidence)] = true
	var validations: Array[int] = []
	var first: Variant = null
	for linked: Dictionary in claim.get("evidence", {}).values():
		var id := int(linked.id)
		if first == null or id < int(first): first = id
		if linked.role is Dictionary and linked.role.has("Validation"): validations.append(id)
	validations.sort()
	for index in range(validations.size() - 1, -1, -1):
		if counted.has(validations[index]): return validations[index]
	return validations.back() if not validations.is_empty() else first


## The line under a claim's stage for its newest evidence's reasons.
static func limits_label(parent: Control, node_name: String) -> Label:
	var line := View.label("", "MutedLabel", true)
	line.name = node_name
	line.visible = false
	parent.add_child(line)
	return line


## 「△ <why>」 for each limitation of the claim's newest evidence.
static func limits_text(notebook: RefCounted, claim: Dictionary) -> String:
	if notebook == null or claim.is_empty(): return ""
	var assessment: Dictionary = notebook.assess_claim(int(claim.id)).get("assessment", {})
	var newest: Dictionary = {}
	for explanation: Dictionary in assessment.get("explanations", []):
		if newest.is_empty() or int(explanation.evidence) > int(newest.evidence): newest = explanation
	var lines: PackedStringArray = []
	for limitation: String in newest.get("limitations", []):
		var line := "△ " + str(View.REASONS.get(limitation, str(TranslationServer.translate("research_notebook.render_claim_detail.text_3"))))
		if not lines.has(line): lines.append(line)
	return "\n".join(lines)


static func render_limits(label: Label, notebook: RefCounted, claim: Dictionary) -> void:
	label.text = limits_text(notebook, claim)
	label.visible = not label.text.is_empty()
