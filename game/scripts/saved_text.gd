extends RefCounted
## Generated wording that is written into save data: research-notebook record
## metadata (purpose, method, notes), procedure titles and ledger descriptions.
##
## The stored value is always the fixed original below, never catalog text.
## Old saves, replays and the research rules that compare record methods
## ("same method") must not change when game/text/ja.csv is rewritten.
## Screens show the catalog wording through display(); text a player typed is
## returned unchanged unless it is exactly one of these generated originals.
##
## The Rust adapter writes the same kind of originals; they are listed in
## crates/chemifacta-godot/src/translation.rs (mod saved) and mapped here too.

const Conditions = preload("res://scripts/process_conditions.gd")

const CHALLENGE_INSPECTION_PURPOSE := "依頼主の品質検査 #"
const CHALLENGE_INSPECTION_METHOD := "塩商組合の品質検査"
const CHALLENGE_INSPECTION_NOTES := "依頼主から受け取った測定値と品質所見。"
const CHALLENGE_PROCEDURE_PURPOSE := "塩の精製 / 提出工程 #"
const CHALLENGE_PROCEDURE_METHOD := "提出工程の再現記録"
const CHALLENGE_PROCEDURE_NOTES := "依頼主の検査に合格した工程。任意の方法の正解を保証するものではありません。"
const CHALLENGE_PROCEDURE_TITLE := "塩の精製 / 工程 v"
const PROCESS_PURPOSE_PREFIX := "塩精製 / "
const PROCESS_PURPOSE_SUFFIX := " 運転比較"
const PROCESS_METHOD := "工程定常計算（近似・未校正）"
const PROCESS_NOTES := "プレイヤーが表示した工程計算結果。実測ではない。"
## Written by the Rust adapter as its own line of process-record notes.
const PROCESS_ESTIMATE_NOTE := "M9 工程定常計算。実測・校正済み分析ではありません。純度はM6規約の計算推定値です。"

## Stored original -> catalog key.
const EXACT := {
	"アンモニアの回収": "saved_text.recovery.purpose",
	"滴定する": "saved_text.recovery.method_titration",
	"小型の試験塔": "saved_text.recovery.method_test_tower",
	"建設": "saved_text.ledger.construction",
	"輸送": "saved_text.ledger.transport",
	CHALLENGE_INSPECTION_METHOD: "saved_text.challenge.inspection_method",
	CHALLENGE_INSPECTION_NOTES: "saved_text.challenge.inspection_notes",
	CHALLENGE_PROCEDURE_METHOD: "saved_text.challenge.procedure_method",
	CHALLENGE_PROCEDURE_NOTES: "saved_text.challenge.procedure_notes",
	PROCESS_METHOD: "saved_text.process.method",
	PROCESS_NOTES: "saved_text.process.notes",
	PROCESS_ESTIMATE_NOTE: "saved_text.process.estimate_note",
}

## [stored prefix, stored suffix, catalog key, numbered]. The catalog text has
## one %d (numbered) or %s for the generated part between prefix and suffix.
const AFFIXED := [
	[CHALLENGE_INSPECTION_PURPOSE, "", "saved_text.challenge.inspection_purpose", true],
	[CHALLENGE_PROCEDURE_PURPOSE, "", "saved_text.challenge.procedure_purpose", true],
	[CHALLENGE_PROCEDURE_TITLE, "", "saved_text.challenge.procedure_title", true],
	[PROCESS_PURPOSE_PREFIX, PROCESS_PURPOSE_SUFFIX, "saved_text.process.purpose", false],
]


static func challenge_inspection_purpose(attempt: int) -> String:
	return CHALLENGE_INSPECTION_PURPOSE + str(attempt)


static func challenge_procedure_purpose(attempt: int) -> String:
	return CHALLENGE_PROCEDURE_PURPOSE + str(attempt)


static func challenge_procedure_title(attempt: int) -> String:
	return CHALLENGE_PROCEDURE_TITLE + str(attempt)


static func process_purpose(scale: String) -> String:
	return PROCESS_PURPOSE_PREFIX + scale + PROCESS_PURPOSE_SUFFIX


## Notes join generated lines with player or calculation lines; map each line.
static func display_lines(stored: Variant) -> String:
	var lines := str(stored).split("\n")
	for index in lines.size():
		lines[index] = display(lines[index])
	return "\n".join(lines)


## Catalog wording for a stored generated original; anything else unchanged.
static func display(stored: Variant) -> String:
	var text := str(stored)
	if EXACT.has(text):
		return str(TranslationServer.translate(EXACT[text]))
	for entry: Array in AFFIXED:
		var prefix: String = entry[0]
		var suffix: String = entry[1]
		if text.length() <= prefix.length() + suffix.length() or not text.begins_with(prefix) or not text.ends_with(suffix):
			continue
		var inner := text.substr(prefix.length(), text.length() - prefix.length() - suffix.length())
		if entry[3]:
			if not inner.is_valid_int():
				continue
			return str(TranslationServer.translate(entry[2])) % int(inner)
		# The generated part of a process purpose is a scale code (LAB/PILOT/INDUSTRY).
		return str(TranslationServer.translate(entry[2])) % Conditions.scale_name(inner)
	return text
