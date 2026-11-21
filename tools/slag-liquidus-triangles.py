#!/usr/bin/env python3
"""Triangles of data/metallurgy/slag-liquidus.toml (MET1d-2b).

For each field of each plane: Delaunay triangulation (Bowyer-Watson) of the
field's points in the ternary plane (CaO at the origin, SiO2 at (100, 0),
Al2O3 at (50, 86.6)); a triangle is kept when its centroid lies inside the
field's boundary polygon. The kept triangles must cover the polygon (equal
areas) and use every point of the field. Prints the [[triangles]] tables;
`--check` compares them with the file instead, `--eval CaO,Al2O3,SiO2[,MgO]`
prints the interpolated liquidus (C) of compositions.
"""
from pathlib import Path
import math
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / 'data/metallurgy/slag-liquidus.toml'


def xy(c):
    cao, al, si = c
    total = cao + al + si
    al, si = 100 * al / total, 100 * si / total
    return (si + al / 2.0, al * math.sqrt(3) / 2.0)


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
        plane, code = field['plane'], field['code']
        ids = sorted(p['id'] for p in data['points']
                     if p['plane'] == plane and code in p['fields'])
        poly = [xy(points[i]['composition']) for i in field['boundary']]
        missing = set(field['boundary']) - set(ids)
        assert not missing, (code, plane, missing)
        for i in ids:
            if i not in field['boundary']:
                assert inside(xy(points[i]['composition']), poly), (code, plane, i, 'outside')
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
            sys.exit(f'field {code} plane {plane}: triangles cover {covered:.4f} of '
                     f'{whole:.4f}, unused {sorted(set(ids) - used)}')
        out += [(plane, code, t) for t in kept]
    return out


def evaluate(data, triangles, comp):
    points = {p['id']: p for p in data['points']}
    cao, al, si = comp[:3]
    mgo = comp[3] if len(comp) > 3 else 0.0
    p = xy((cao, al, si))
    found = {}
    for plane in (0, 10):
        for pl, code, t in triangles:
            if pl != plane:
                continue
            a, b, c = (xy(points[i]['composition']) for i in t)
            whole = area(a, b, c)
            w = (area(p, b, c) / whole, area(a, p, c) / whole, area(a, b, p) / whole)
            if min(w) >= -1e-9:
                value = sum(wi * points[i]['celsius'] for wi, i in zip(w, t))
                key = (plane, code)
                found[key] = max(found.get(key, -1e9), value)
    t0 = {code: v for (pl, code), v in found.items() if pl == 0}
    if not t0:
        return None, None, found
    code, value = max(t0.items(), key=lambda kv: kv[1])
    # MET1d-2b.2: MgO takes the ternary value unless the 10 % plane of the
    # same field lies higher there.
    if mgo > 0 and (10, code) in found and found[(10, code)] > value:
        value += mgo / data['mgo_plane_percent'] * (found[(10, code)] - value)
    return code, value, found


def main():
    data = tomllib.loads(PATH.read_text())
    triangles = build(data)
    if '--eval' in sys.argv:
        stored = [(t['plane'], t['field'], tuple(t['points'])) for t in data.get('triangles', [])]
        for arg in sys.argv[sys.argv.index('--eval') + 1:]:
            comp = [float(x) for x in arg.split(',')]
            code, value, found = evaluate(data, stored or triangles, comp)
            shown = 'outside' if value is None else f'{value:.0f} C ({value + 273.15:.0f} K) {code}'
            print(f'{arg}: {shown}  {sorted((k, round(v)) for k, v in found.items())}')
        return
    text = ''.join(
        f'[[triangles]]\nplane = {plane}\nfield = "{code}"\npoints = ["{t[0]}", "{t[1]}", "{t[2]}"]\n'
        for plane, code, t in triangles)
    if '--check' in sys.argv:
        stored = [(t['plane'], t['field'], tuple(t['points'])) for t in data.get('triangles', [])]
        if stored != triangles:
            sys.exit('slag-liquidus triangles differ from the generator')
        print(f'SLAG LIQUIDUS PASS: {len(triangles)} triangles')
        return
    print(text, end='')


if __name__ == '__main__':
    main()
