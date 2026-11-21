#!/usr/bin/env python3
"""Triangles of data/glass/glass-liquidus.toml (CER1b-1).

For each field: Delaunay triangulation (Bowyer-Watson) of the field's points
in the ternary plane (Na2O at the origin, SiO2 at (100, 0), CaO at
(50, 86.6)); a triangle is kept when its centroid lies inside the field's
boundary polygon. The kept triangles must cover the polygon (equal areas)
and use every point of the field. Prints the [[triangles]] tables;
`--check` compares them with the file instead, `--eval Na2O,CaO,SiO2`
prints the interpolated liquidus (C) of compositions.
Same method as tools/slag-liquidus-triangles.py (MET1d-2b).
"""
from pathlib import Path
import math
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / 'data/glass/glass-liquidus.toml'
MARK = '# Triangles: tools/glass-liquidus-triangles.py\n'


def xy(c):
    na, ca, si = c
    total = na + ca + si
    ca, si = 100 * ca / total, 100 * si / total
    return (si + ca / 2.0, ca * math.sqrt(3) / 2.0)


def area(a, b, c):
    return 0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]))


def circumcircle(a, b, c):
    d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
    ux = ((a[0] ** 2 + a[1] ** 2) * (b[1] - c[1]) + (b[0] ** 2 + b[1] ** 2) * (c[1] - a[1])
          + (c[0] ** 2 + c[1] ** 2) * (a[1] - b[1])) / d
    uy = ((a[0] ** 2 + a[1] ** 2) * (c[0] - b[0]) + (b[0] ** 2 + b[1] ** 2) * (a[0] - c[0])
          + (c[0] ** 2 + c[1] ** 2) * (b[0] - a[0])) / d
    return (ux, uy), (a[0] - ux) ** 2 + (a[1] - uy) ** 2


def delaunay(pts):
    """Bowyer-Watson; pts: list of (x, y). Returns index triples (ccw)."""
    big = 1e4
    work = list(pts) + [(-big, -big), (big, -big), (0.0, big)]
    n = len(pts)
    tris = [(n, n + 1, n + 2)]
    for i, p in enumerate(pts):
        bad = []
        for t in tris:
            centre, r2 = circumcircle(*(work[k] for k in t))
            if (p[0] - centre[0]) ** 2 + (p[1] - centre[1]) ** 2 < r2 * (1 + 1e-12):
                bad.append(t)
        edges = {}
        for t in bad:
            for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                key = tuple(sorted(e))
                edges[key] = edges.get(key, 0) + 1
        tris = [t for t in tris if t not in bad]
        for (u, v), count in sorted(edges.items()):
            if count == 1:
                t = (u, v, i)
                if area(work[t[0]], work[t[1]], work[t[2]]) < 0:
                    t = (v, u, i)
                tris.append(t)
    return sorted(tuple(t) for t in tris if max(t) < n)


def inside(p, poly):
    hit = False
    for i in range(len(poly)):
        a, b = poly[i], poly[(i + 1) % len(poly)]
        if (a[1] > p[1]) != (b[1] > p[1]):
            x = a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
            if p[0] < x:
                hit = not hit
    return hit


def polygon_area(poly):
    return abs(sum(area((0, 0), poly[i], poly[(i + 1) % len(poly)]) for i in range(len(poly))))


def build(data):
    points = {p['id']: p for p in data['points']}
    out = []
    for field in data['fields']:
        code = field['code']
        ids = sorted(p['id'] for p in data['points'] if code in p['fields'])
        poly = [xy(points[i]['composition']) for i in field['boundary']]
        missing = set(field['boundary']) - set(ids)
        assert not missing, (code, missing)
        for i in ids:
            if i not in field['boundary']:
                assert inside(xy(points[i]['composition']), poly), (code, i, 'outside')
        coords = [xy(points[i]['composition']) for i in ids]
        kept = []
        for t in delaunay(coords):
            a, b, c = (coords[k] for k in t)
            centroid = ((a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3)
            if abs(area(a, b, c)) > 1e-9 and inside(centroid, poly):
                kept.append(tuple(ids[k] for k in t))
        covered = sum(abs(area(*(xy(points[i]['composition']) for i in t))) for t in kept)
        whole = polygon_area(poly)
        used = {i for t in kept for i in t}
        if abs(covered - whole) > 1e-6 * whole or used != set(ids):
            sys.exit(f'field {code}: triangles cover {covered:.4f} of '
                     f'{whole:.4f}, unused {sorted(set(ids) - used)}')
        out += [(code, t) for t in kept]
    return out


def evaluate(data, triangles, comp):
    points = {p['id']: p for p in data['points']}
    p = xy(comp[:3])
    found = {}
    for code, t in triangles:
        a, b, c = (xy(points[i]['composition']) for i in t)
        whole = area(a, b, c)
        w = (area(p, b, c) / whole, area(a, p, c) / whole, area(a, b, p) / whole)
        if min(w) >= -1e-9:
            value = sum(wi * points[i]['celsius'] for wi, i in zip(w, t))
            found[code] = max(found.get(code, -1e9), value)
    if not found:
        return None, None, found
    code, value = max(found.items(), key=lambda kv: kv[1])
    return code, value, found


def main():
    text_in = PATH.read_text()
    data = tomllib.loads(text_in)
    triangles = build(data)
    stored = [(t['field'], tuple(t['points'])) for t in data.get('triangles', [])]
    if '--eval' in sys.argv:
        for arg in sys.argv[sys.argv.index('--eval') + 1:]:
            comp = [float(x) for x in arg.split(',')]
            code, value, found = evaluate(data, stored or triangles, comp)
            shown = 'outside' if value is None else f'{value:.0f} C ({value + 273.15:.0f} K) {code}'
            print(f'{arg}: {shown}  {sorted((k, round(v)) for k, v in found.items())}')
        return
    text = ''.join(
        f'[[triangles]]\nfield = "{code}"\npoints = ["{t[0]}", "{t[1]}", "{t[2]}"]\n'
        for code, t in triangles)
    if '--check' in sys.argv:
        if stored != triangles:
            sys.exit('glass-liquidus triangles differ from the generator')
        print(f'GLASS LIQUIDUS PASS: {len(triangles)} triangles')
        return
    if '--write' in sys.argv:
        head = text_in.split(MARK)[0]
        PATH.write_text(head + MARK + text)
        print(f'wrote {len(triangles)} triangles')
        return
    print(text, end='')


if __name__ == '__main__':
    main()
