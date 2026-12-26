#!/usr/bin/env python3
"""Cuts the musicians, the leaf and the spark of assets/band.svg into what the
editor draws: polygons with their triangles, and lines with a width, each with
the paper it is cut from. Writes src/ui/cutouts.rs.

Needs svgelements."""
import math, os, re, sys, xml.etree.ElementTree as ET
from svgelements import Path, Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
SVG, XLINK = '{http://www.w3.org/2000/svg}', '{http://www.w3.org/1999/xlink}'
# Papers by what they are for: the colour in the drawing to a name in the editor.
PAPER = {'ink': ['#141626', '#101423', '#15162a', '#121525', '#111626', '#151525', '#101525', '#111425'], 'cream': ['#fff0ca', '#fff1ca'], 'brass': ['#ffcc38', '#ffd33d', '#ffca32', '#ffcd36', '#ffcb32'], 'coat': [], 'trim': ['#ff98bd', '#ff6241', '#fc6749']}
COAT = dict(trombone='#ffcc38', tenor='#fa694a', fiery='#12946f', alto='#ff99bd', trumpet='#80ddcd')
ORDER = ['ink', 'cream', 'brass', 'coat', 'trim']

def paper(col, who):
    col = col.lower()
    if col == COAT.get(who):
        return 'coat'
    return next((k for k, v in PAPER.items() if col in v), 'ink')

def points(d, m, step=2.0):
    """The outlines in a path, as lists of points."""
    out = []
    for sub in Path(d).as_subpaths():
        p = Path(sub) * m; pts = []
        for seg in p:
            n = type(seg).__name__
            if n == 'Move': pts.append((seg.end.x, seg.end.y))
            elif n in ('Line', 'Close'):
                if seg.end is not None: pts.append((seg.end.x, seg.end.y))
            else:
                k = max(3, min(12, int(seg.length(error=1e-2) / (step * 2.2)) + 1))
                pts += [(q.x, q.y) for q in (seg.point(i / k) for i in range(1, k + 1))]
        clean = [q for i, q in enumerate(pts) if i == 0 or math.dist(q, pts[i - 1]) > .15]
        if len(clean) > 2 and math.dist(clean[0], clean[-1]) < .15: clean.pop()
        out.append(clean)
    return out

def area(p): return .5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1]))

def ears(p):
    """Triangles of a simple polygon, by clipping ears."""
    idx = list(range(len(p))); tri = []
    if area(p) < 0: idx.reverse()
    cross = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    guard = 0
    while len(idx) > 3 and guard < 5000:
        guard += 1; best = None
        for i in range(len(idx)):
            a, b, c = p[idx[i - 1]], p[idx[i]], p[idx[(i + 1) % len(idx)]]; k = cross(a, b, c)
            if k <= 1e-9: continue
            if any(cross(a, b, p[j]) >= -1e-9 and cross(b, c, p[j]) >= -1e-9 and cross(c, a, p[j]) >= -1e-9 for j in idx if j not in (idx[i - 1], idx[i], idx[(i + 1) % len(idx)])): continue
            # The fattest ear first: long splinters show.
            q = k / max(math.dist(a, b), math.dist(b, c), math.dist(c, a)) ** 2
            if best is None or q > best[0]: best = (q, i)
        if best is None: idx.pop(min(range(len(idx)), key=lambda i: abs(cross(p[idx[i - 1]], p[idx[i]], p[idx[(i + 1) % len(idx)]])))); continue
        i = best[1]; tri.append((idx[i - 1], idx[i], idx[(i + 1) % len(idx)])); idx.pop(i)
    if len(idx) == 3: tri.append(tuple(idx))
    return tri

def walk(e, m, style, who, defs, out):
    t = e.get('transform'); m = (Matrix(t) if t else Matrix()) * m
    s = dict(style); s.update({k: e.get(k) for k in ('fill', 'stroke', 'stroke-width') if e.get(k)})
    tag = e.tag.replace(SVG, '')
    if tag == 'use': walk(defs[e.get(XLINK + 'href')[1:]], m, s, who, defs, out)
    elif tag == 'path':
        if s.get('stroke'):
            scale = math.sqrt(abs(m.a * m.d - m.b * m.c))
            for p in points(e.get('d'), m): out.append(('line', paper(s['stroke'], who), p, float(s.get('stroke-width', 1)) * scale))
        if s.get('fill', '#000') != 'none':
            for p in points(e.get('d'), m):
                if len(p) > 2: out.append(('fill', paper(s['fill'], who), p, 0))
    elif tag == 'circle':
        c, r = (float(e.get('cx', 0)), float(e.get('cy', 0))), float(e.get('r')); q = [m.point_in_matrix_space((c[0] + r * math.cos(a), c[1] + r * math.sin(a))) for a in [2 * math.pi * i / 36 for i in range(36)]]; out.append(('fill', paper(s.get('fill', '#000'), who), [(z.x, z.y) for z in q], 0))
    for c in e:
        if tag != 'use': walk(c, m, s, who, defs, out)

def rust(name, layers, note):
    n = lambda v: ('%.1f' % (v + 0.0)).replace('-0.0', '0.0'); o = '/// %s\npub static %s: &[Layer] = &[\n' % (note, name)
    for kind, col, p, w in layers:
        pts = ', '.join('[%s, %s]' % (n(x), n(y)) for x, y in p)
        if kind == 'line': o += '    Layer { paper: Of::%s, points: &[%s], triangles: &[], width: %s },\n' % (col.capitalize(), pts, n(w))
        else: o += '    Layer { paper: Of::%s, points: &[%s], triangles: &[%s], width: 0.0 },\n' % (col.capitalize(), pts, ', '.join('[%d, %d, %d]' % t for t in ears(p)))
    return o + '];\n'

def main():
    root = ET.parse(os.path.join(HERE, '..', 'assets', 'band.svg')).getroot(); defs = {e.get('id'): e for e in root.iter() if e.get('id')}
    s = '//! Written by tools/cutouts.py from assets/band.svg. Do not edit.\n\nuse super::cut::{Layer, Of};\n\n'
    for who, note in (('trombone', 'The trombone.'), ('tenor', 'The first tenor.'), ('fiery', 'The second tenor.'), ('alto', 'The alto.'), ('trumpet', 'The trumpet.')):
        e = defs[who]; keep = e.get('transform'); r = float(re.search(r'rotate\((-?[\d.]+)', keep)[1]); e.set('transform', 'rotate(%g)' % r); out = []; walk(e, Matrix(), {}, who, defs, out); s += rust(who.upper(), out, note + ' The face is where the zero is.') + '\n'; e.set('transform', keep)
        xs = [q[0] for l in out for q in l[2]]; ys = [q[1] for l in out for q in l[2]]; print('%-9s %3d pieces, %4d points, %4.0f to %4.0f by %4.0f to %4.0f' % (who, len(out), len(xs), min(xs), max(xs), min(ys), max(ys)))
    for n, note in (('leaf', 'A leaf that grows upwards from zero.'), ('spark', 'A spark around zero.')):
        out = []; walk(defs[n], Matrix(), {'fill': '#fff0ca'}, '', defs, out); s += rust(n.upper(), out, note) + '\n'
    open(os.path.join(HERE, '..', 'src', 'ui', 'cutouts.rs'), 'w').write(s.rstrip() + '\n')

if __name__ == '__main__':
    main()
