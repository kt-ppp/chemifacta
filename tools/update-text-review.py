#!/usr/bin/env python3
"""Regenerate docs/text/catalog-review.md from the authoritative CSV.

For every key: current wording, where it is shown (file:line), a one-line
situation and the inserted variables. Sections follow the key prefix (one
script/screen or one Rust adapter area). Run after editing game/text/ja.csv:

    python3 tools/update-text-review.py
"""

import json
import sys
import re
from collections import Counter

sys.dont_write_bytecode = True  # keep tools/ free of __pycache__
from ui_text import ROOT, catalog, group, references

# Section titles: key prefix -> (screen or component, note).
TITLES = {
    "contactor_picker": ("接触塔の選択（アンモニア回収パネル・立地の比較の部品）", ""),
    "facility": ("施設（工程の配置・運転条件・計算結果）", ""),
    "facility_data": ("施設：工程データの表示名・既定値", ""),
    "facility_presentation": ("施設：3D 表示の注記", ""),
    "facility_world": ("施設：3D 現場の設備名", ""),
    "formula_lab": ("化学式ラボ", ""),
    "lab_bench": ("実験台", ""),
    "ledger": ("帳簿", ""),
    "legacy_challenge": ("研究課題（塩湖の依頼）", ""),
    "location_cost_chart": ("立地の比較：費用の内訳グラフ", ""),
    "location_map": ("立地の比較：候補地の地図", ""),
    "location_price_chart": ("立地の比較：価格グラフ", ""),
    "location_study": ("立地の比較", ""),
    "notebook_bench": ("実験台から研究ノートへの記録フォーム", ""),
    "notebook_graph": ("研究ノート：比較グラフ", ""),
    "notebook_workspace": ("研究ノートの保存・読込（エラー表示）", ""),
    "orders": ("発注", ""),
    "planet": ("惑星（地図・地域パネル・別の地域へ送る・輸送中の荷）", "地域名・都市名のキー（`planet.region.*` `planet.city.*`）は `data/planet/planet.toml` の `name_key` / `city_name_key` が指します。キー名を変えないでください。"),
    "process_conditions": ("施設：運転条件の入力", ""),
    "process_runner": ("施設：工程計算の実行状態", ""),
    "recovery_panel": ("アンモニア回収パネル（研究ノート・立地の比較から開く）", "`{倍率}` `{温度}` `{段数}` `{量}` `{分}` `{mL}` `{値}` `{不確かさ}` は数値に置き換わる差し込み名です。名前を変えないでください。"),
    "region": ("地域（3D 画面・調査・保存）", ""),
    "region_map": ("地図（地形・地質・水系・資源・都市・環境）", ""),
    "region_workspace": ("地域の保存・読込（エラー表示）", ""),
    "region_world": ("地域：3D 現場のラベル", ""),
    "regional_inventory": ("地域の在庫・販売", ""),
    "research_notebook": ("研究ノート", ""),
    "sandbox_bar": ("上部バー（資金・日付・画面の切り替え）", ""),
    "sandbox_workspace": ("サンドボックスの保存・読込", ""),
    "saved_text": ("保存データに書き込まれる自動生成の文（研究ノートの記録・手順名・帳簿の摘要）",
                   "保存データには原文の固定値（`game/scripts/saved_text.gd`、Rust は `translation.rs` の `mod saved`）が入り、画面はこの文言で表示します。書き換えても保存データ・研究の判定（同じ手法かどうか）は変わらず、旧セーブも新しい文言で表示されます。"),
    "title": ("タイトル", ""),
    "workspace_archive": ("保存データの読込（エラー表示）", ""),
}
RUST_SCREENS = {
    "challenge_session": "研究課題（塩湖の依頼）",
    "economy_session": "サンドボックス全般（発注・納品・販売・施設建設・帳簿）",
    "industry_session": "立地の比較",
    "planet_view": "惑星（地図・地域パネル・別の地域へ送る）",
    "lab_session": "実験台",
    "notebook_session": "研究ノート",
    "process_session": "施設（工程計算）",
    "recovery_session": "アンモニア回収パネル・研究ノート・立地の比較",
    "regional_view": "地域の在庫・地図（環境）",
    "scenario": "実験台（試料・試薬・器具の名前）",
    "world_session": "地域・地図（調査）",
}
RUST_AREAS = {
    "CHALLENGE": "研究課題", "COMMON": "共通", "ECONOMY": "サンドボックスの経済", "ENVIRONMENT": "環境",
    "INDUSTRY": "立地の比較", "LAB": "実験台", "NOTEBOOK": "研究ノート", "PLANET": "惑星", "PROCESS": "工程計算",
    "RECOVERY": "アンモニア回収", "REGIONAL": "地域の在庫・物流", "WORLD": "地域・調査",
}
RUST_KINDS = [
    ("_ERROR_", "操作・読込が受け付けられないときのエラー表示"),
    ("_PLANET_ROUTE_", "地域間の輸送手段の名前"), ("_PLANET_REASON_", "地域間で運べない理由"),
    ("_PLANET_CARGO_", "品目の名前"),
    ("_WARNING_", "計算結果に付く警告"),
    ("_NOTE_", "画面の注記（モデルの前提・制約）"),
    ("_STAGE_", "知識の確からしさの段階名"),
    ("_SURVEY_", "調査報告の要約"),
    ("_PREDICTION_", "回収率の推定・未測定の表示"),
    ("_TOWER_", "試験塔の測定結果"),
    ("_LAB_ENDPOINT", "実験の測定結果"), ("_LAB_MEASURED", "実験の測定結果"),
    ("_PILOT_", "パイロット運転の結果"),
    ("_CONDITIONS_", "条件の選択肢"),
    ("_COMPARISON_", "比較結果の説明文"), ("_FLOW_", "比較結果の説明文（物質ごとの行）"), ("_FREIGHT_", "比較結果の説明文（輸送費）"),
    ("_SAMPLE_", "試料の名前"), ("_REAGENT_", "試薬の名前"), ("_INDICATOR_", "指示薬の名前"), ("_APPEARANCE_", "容器の外観"),
    ("_MATERIAL_", "物質の名前"), ("_ROUTE_", "製法の名前"), ("_ACID_", "硫酸の供給方法の名前"),
    ("_GEOLOGY_", "地質の名前・出典"), ("_MINERAL_", "鉱物の名前"),
    ("_STATE_", "設備の状態"), ("_SOURCE_", "出典・調達元の表示"), ("_TOPOLOGY_", "地図の出典"),
    ("_RECOVERY_HISTORY", "工場の回収率の実績"), ("_LIST_SEPARATOR", "列挙の区切り"),
    ("_PH_", "pH を出せない理由"),
]
HINTS = [
    (r"\.tooltip_text\s*=", "ツールチップ"),
    (r"\.placeholder_text\s*=", "入力欄の例示"),
    (r"\.dialog_text\s*=", "確認ダイアログの本文"),
    (r"\.ok_button_text\s*=", "確認ダイアログのボタン"),
    (r"\.cancel_button_text\s*=", "確認ダイアログの取消ボタン"),
    (r"\.title\s*=", "ダイアログの題"),
    (r"\bfailure\(|\"message\"\s*:|\berror\b", "エラー表示"),
    (r"_result\(|status(_label)?\.text\s*=", "操作結果の表示"),
    (r"\bbutton\(|Button", "ボタン"),
    (r"add_option\(|add_item\(", "選択肢"),
    (r"\bedit\(", "入力欄の見出し"),
    (r"(View\.)?_?label\(|_wrapped\(|\.text\s*=", "ラベル・本文"),
]


def cell(text):
    return (str(text).replace("&", "&amp;").replace("|", "&#124;").replace("<", "&lt;")
            .replace(">", "&gt;").replace("\r", "\\r").replace("\n", "<br>"))


def lines_of(path, cache={}):
    if path not in cache:
        cache[path] = (ROOT / path).read_text(encoding="utf-8").splitlines()
    return cache[path]


def function_at(path, line):
    name = ""
    for text in lines_of(path)[:line]:
        found = re.match(r"\s*(?:static )?func (\w+)|\s*(?:pub(?:\([^)]*\))? )?fn (\w+)|(?:static )?var (\w+)\s*:", text)
        if found:
            name = next(part for part in found.groups() if part)
    return name


def gd_arguments(path, line):
    """The `% [...]` / `% x` operand of a GDScript format at the call site."""
    use = " ".join(lines_of(path)[line - 1 : line + 2])
    found = re.search(r'tr(?:anslate)?\("[^"]+"\)\)?\s*%\s*(\[[^\]]*\]|[\w.()\"]+)', use)
    return found[1] if found else ""


def rust_arguments(path, line):
    """Value expressions of format_source(&[("{…}", value), …]) at the call."""
    source = "\n".join(lines_of(path)[line - 1 : line + 40])
    index = source.find("&[")
    if index < 0:
        return []
    index += 2
    tuples, depth, current = [], 0, ""
    while index < len(source):
        char = source[index]
        if char == '"':  # copy string literals whole: they hold { } and commas
            end = index + 1
            while source[end] != '"':
                end += 2 if source[end] == "\\" else 1
            current += source[index : end + 1]
            index = end + 1
            continue
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
            if depth < 0:
                break
        current += char
        if depth == 0 and char == ")":
            tuples.append(current.strip().lstrip(",").strip())
            current = ""
        index += 1
    values = []
    for item in tuples:
        inner = item[1:-1]
        comma = inner.index('",') + 2
        values.append(re.sub(r"\s+", " ", inner[comma:]).strip().rstrip(","))
    return values


def situation(key, path, line):
    function = function_at(path, line) if path else ""
    where = f"（`{function}`）" if function else ""
    if key.startswith("RUST_"):
        kind = next((text for marker, text in RUST_KINDS if marker in key), "Rust から返る表示文")
        return kind + where
    if key.startswith("saved_text."):
        return "保存された自動生成の文を表示するとき" + where
    use = lines_of(path)[line - 1] if path else ""
    hint = next((text for pattern, text in HINTS if re.search(pattern, use)), "表示文")
    return hint + where


def main():
    entries = catalog()
    refs = references(entries)
    counts = Counter(group(key) for key in entries)
    groups = sorted(counts, key=lambda name: (name.startswith("RUST_"), name))
    numbered = [key for key in entries if re.search(r"(?:^|[._])(?:text|label|labels|button|message|error|item|option|entry|line|lines)(?:_\d+)?$|_\d+$", key)]
    output = [
        "# 文言カタログ・レビュー一覧", "",
        "編集元は `game/text/ja.csv`（Godot 翻訳 CSV、`keys,ja`）です。この一覧は `python3 tools/update-text-review.py` で再生成します（手で編集しない）。", "",
        "T1 は現在の文言を移しただけで、文章の書き直し・レイアウト変更は行っていません。", "",
        "書き直すときの注意：",
        "- GDScript の差し込み `%s` `%d` `%.2f` は **順番どおり** に埋まります。順番・個数・精度指定・`%%` を変えないでください。",
        "- Rust（`RUST_*`）の差し込み `{}` `{:.2}` は順番どおり、`{name}` は名前で埋まります。順番・個数を変えないでください。数値の桁数（`:.2` 等）はコード側で決まっていて、カタログで変えても効きません。`python3 tools/check-ui-text.py` が差し込みの不一致を検出します。",
        "- 改行・先頭末尾の空白も表示に使われます（文をつないで1行にする箇所があります）。",
        "- `RUST_*` の文言は Rust のビルド時に埋め込まれます。書き換えたら `tools/build-godot.sh`（`tools/test-godot.sh`）で再ビルドしてください。",
        "- `saved_text.*` は保存データの原文に対応する表示です（節の説明を参照）。", "",
        "実装と検証の詳細は [実装・検証メモ](validation.md) を参照してください。プレイヤーが入力した自由文・保存データは翻訳対象にしません。", "",
        f"全 **{len(entries)} キー**（GDScript {sum(1 for k in entries if not k.startswith('RUST_'))}、Rust {sum(1 for k in entries if k.startswith('RUST_'))}）。番号・汎用名だけで用途が分からないキー名：{len(numbered)} 件（改名は今後の課題。validation.md 参照）。", "",
        "| 節（キー接頭辞） | 画面・部品 | 件数 |", "|---|---|---:|",
    ]
    for name in groups:
        title = RUST_AREAS.get(name[5:], name) + "（Rust）" if name.startswith("RUST_") else TITLES.get(name, (name, ""))[0]
        output.append(f"| [`{name}`](#{name.lower()}) | {title} | {counts[name]} |")
    for name in groups:
        output += ["", f"## {name}", ""]
        if name.startswith("RUST_"):
            output += [f"Rust アダプタ（`crates/chemifacta-godot`）の「{RUST_AREAS.get(name[5:], name)}」の文言。表示される画面は各行の「画面と場所」を参照。", ""]
        else:
            title, note = TITLES.get(name, (name, ""))
            output += [f"画面・部品：{title}", ""] + ([note, ""] if note else [])
        output += ["| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |", "|---|---|---|---|---|"]
        for key, text in entries.items():
            if group(key) != name:
                continue
            locations = refs[key]
            shown = [item for item in locations if not ("/tests/" in item[0] or item[0].endswith("_test.gd"))] or locations
            path, line = shown[0] if shown else ("", 0)
            links = "<br>".join(f"`{file}:{at}`" for file, at in shown)
            if key.startswith("RUST_"):
                screens = sorted({RUST_SCREENS.get(file.rsplit("/", 1)[-1][:-3], "") for file, _ in shown} - {""})
                links = "<br>".join(screens) + ("<br>" if screens else "") + links
            placeholders = re.findall(r"%(?:[-+0 #]*\d*(?:\.\d+)?[sdfgxXc]|%)|\{[^{}]*\}", text)
            variables = ", ".join(f"`{token}`" for token in placeholders) if placeholders else "なし"
            if placeholders and path:
                if key.startswith("RUST_"):
                    values = rust_arguments(path, line) if "format_source" in "\n".join(lines_of(path)[line - 2 : line]) else []
                    if values:
                        variables += " ← " + ", ".join(f"`{value}`" for value in values)
                else:
                    operand = gd_arguments(path, line)
                    if operand:
                        variables += f" ← `{operand}`"
            output.append(f"| `{key}` | {cell(text)} | {links} | {cell(situation(key, path, line))} | {cell(variables)} |")
    output += ["", "## 直書き検査の例外", "",
               "画面の固定文言の例外はありません。以下は保存データの原文、表示しない識別子・照合用の値、開発ログ、テスト用の入力・検出用トークンです。完全一致の許可リスト `docs/text/inline-exceptions.json` に理由付きで記録し、`python3 tools/check-ui-text.py` が追加の直書きと古くなった例外を検出します。", "",
               "| ファイル | 文字列 | 理由 |", "|---|---|---|"]
    for item in json.loads((ROOT / "docs/text/inline-exceptions.json").read_text(encoding="utf-8")):
        output.append(f"| `{item['file']}` | {cell(item['text'])} | {cell(item['reason'])} |")
    (ROOT / "docs/text/catalog-review.md").write_text("\n".join(output) + "\n", encoding="utf-8")
    print(f"Updated catalog-review.md: {len(entries)} keys in {len(groups)} sections")


if __name__ == "__main__":
    main()
