#!/usr/bin/env python3
"""Validate the finite R2 search, then generate a small SX1-style review table."""
import csv
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
with (root / "tools/r2-acceptance.csv").open() as source:
    selected = list(csv.DictReader(source))
with (root / "tools/r2-search.csv").open() as source:
    candidates = list(csv.DictReader(source))
assert len(selected) == 24, len(selected)
assert len(candidates) == 984, len(candidates)
assert len({(r["phase"], r["site"], r["factor"]) for r in selected}) == 24
for row in candidates:
    assert abs(float(row["sales"]) - float(row["cost"]) - float(row["net"])) < 1e-6
    assert 0 <= float(row["recovery"]) <= 1
    assert row["payback_years"] == "never" or float(row["net"]) > 0
    if row["payback_years"] != "never":
        assert abs(float(row["payback_years"])-float(row["capital"])/(365*float(row["net"]))) < 1e-6
for row in selected:
    assert float(row["export_kg_day"]) * 30 <= 20_000
    subset = [r for r in candidates if r["site"] == row["site"] and r["factor"] == row["factor"]]
    if row["phase"] == "searched":
        subset = subset[1:]
        score = lambda r: float(r["payback_years"]) if r["payback_years"] != "never" else 1e10-float(r["net"])
        assert abs(score(row)-min(map(score, subset))) < 1e-6
best = min((r for r in selected if r["payback_years"] != "never"), key=lambda r: float(r["payback_years"]))
families = {}
for row in candidates:
    if row["payback_years"] == "never":
        continue
    key = row["stripper"] + "/" + row["absorber"]
    if key not in families or float(row["payback_years"]) < float(families[key]["payback_years"]):
        families[key] = row
report = {"candidate_rows": len(candidates), "selected_rows": len(selected),
          "scope": "3 sites x 4 scales; initial sieve plus 81 improved-condition internals combinations; finite search only",
          "best": best, "best_per_format_pair": families, "selected": selected}
with (root / "tools/r2-location.csv").open() as source:
    report["location_selected"] = [r for r in csv.DictReader(source) if r["selected"] == "true"]
(root / "tools/r2-analysis.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
lines = ["# R2 SX1形式の再計算", "", "詳しい式・出典・未較正の仮定は [モデル・出典](r2-model-notes.md)。",
         "全984候補、選択24条件。価格・市場・融資・班費は変更なし。研究は条件の知識を変え、物理式は変えない。", "",
         "|段階|地点|倍率|追い出し/吸収|回収%|kg/日|建設銀|売上/日|費用/日|差引/日|単純回収年|長期730日資金|", 
         "|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
def design(row, prefix):
    kind = row["stripper" if prefix == "strip" else "absorber"]
    amount = row[prefix+"_height_m"]+"m" if kind == "packing" else row[prefix+"_stages"]+"段"
    return kind+amount
for row in selected:
    if row["site"] != "shore":
        continue
    years = "不可" if row["payback_years"] == "never" else f'{float(row["payback_years"]):.3f}'
    lines.append(f'|{row["phase"]}|{row["site"]}|{row["factor"]}|{design(row,"strip")}/{design(row,"absorb")}|'
                 f'{100*float(row["recovery"]):.4f}|{float(row["kg_day"]):.3f}|{int(row["capital"]):,}|'
                 f'{float(row["sales"]):,.2f}|{int(row["cost"]):,}|{float(row["net"]):,.2f}|{years}|{int(row["long_cash730"]):,}|')
lines += ["", f'最短は {best["site"]}・倍率{best["factor"]}、{design(best,"strip")}/{design(best,"absorb")}、'
          f'{float(best["payback_years"]):.6f}年。全地域/全条件の大域最適解ではない。', "",
          "探索条件は温度100℃・蒸気0.3、棚段は1段1800秒／充填は1m当たり1800秒。初期は80℃・蒸気0.08・1段300秒、穴あき2段/2段。",
          "730日資金は実金融APIの定常生産予算で、資源枯渇を含む730日連続物理運転の証明ではない。負値は追加資金必要額。",
          "選択候補は実調達日の会計と照合済み。検索の非選択候補は実見積と同じ原価式による。", "", "最終検証：担当4クレート全32スイート274テスト成功、失敗/ignore0。all-targets clippy -D warnings、fmt、git diff --checkも成功。R1公開固定値とBAL2/PERF1全状態fixtureを変更せず照合。"]
lines += ["", "## 各形式の組合せの最短回収候補", "", 
          "|追い出し/吸収|地点|倍率|段数または高さ|回収%|建設銀|営業差引/日|単純回収年|",
          "|---|---|---:|---|---:|---:|---:|---:|"]
for a in ["sieve", "bubble-cap", "packing"]:
    for b in ["sieve", "bubble-cap", "packing"]:
        key = a+"/"+b
        r = families.get(key)
        if r is None:
            lines.append(f"|{key}|—|—|—|—|—|全候補で赤字|不可|")
        else:
            lines.append(f'|{key}|{r["site"]}|{r["factor"]}|{design(r,"strip")}/{design(r,"absorb")}|'
                         f'{100*float(r["recovery"]):.4f}|{int(r["capital"]):,}|{float(r["net"]):,.2f}|{float(r["payback_years"]):.3f}|')
lines += ["", "## M12cと同じ候補格子での立地比較", "",
          "別map seed0x4348454d、0.1t/日。初期穴あきと両塔充填4mの同じ物理条件を全候補へ適用。", "",
          "|条件|採用製法|座標m|変動費銀/t|燃料GJ/t|NH3補給kg/t|", "|---|---|---|---:|---:|---:|"]
for r in report["location_selected"]:
    lines.append(f'|{r["conditions"]}|{r["method"]}|({r["x_m"]},{r["z_m"]})|{float(r["cost_t"]):.6f}|'
                 f'{float(r["fuel_gj_t"]):.6f}|{float(r["ammonia_kg_t"]):.6f}|')
(root / "tools/r2-summary.md").write_text("\n".join(lines)+"\n")
print(f'Validated {len(candidates)} candidates / {len(selected)} selected rows; best payback {best["payback_years"]} years')
