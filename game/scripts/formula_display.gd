class_name FormulaDisplay
extends RefCounted
## Presentation only. Invoke after core has accepted the formula.
## The core's signed charge is authoritative; no chemical parsing occurs here.

const SUB := "₀₁₂₃₄₅₆₇₈₉"
const SUP := "⁰¹²³⁴⁵⁶⁷⁸⁹"


static func format_formula(ascii: String, charge: int) -> String:
	var body := ascii.strip_edges()
	if "^" in body:
		body = body.get_slice("^", 0)
	elif body.ends_with("+") or body.ends_with("-"):
		body = body.left(-1)
		# In core grammar only digits directly after ] may encode charge.
		var last_bracket := body.rfind("]")
		if last_bracket >= 0 and body.substr(last_bracket + 1).is_valid_int():
			body = body.left(last_bracket + 1)
	var rendered := ""
	var hydrate_coefficient := false
	for character in body:
		if character == "." or character == "·":
			rendered += "·"
			hydrate_coefficient = true
		elif character >= "0" and character <= "9":
			rendered += character if hydrate_coefficient else SUB[int(character)]
		else:
			rendered += character
			hydrate_coefficient = false
	if charge != 0:
		if absi(charge) > 1:
			for digit in str(absi(charge)):
				rendered += SUP[int(digit)]
		rendered += "⁺" if charge > 0 else "−"
	return rendered
