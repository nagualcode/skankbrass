#!/usr/bin/env python3
"""From brass to numbers: two horns as built, and the holes of two saxophones, computed into the tables the
plug-in runs on (src/dsp/horns.rs).

A bore is a list of (x, r) in metres. It is cut into slices two or three
millimetres long, each a short lossy tube (viscothermal losses after
Kirchhoff, wavefronts that bulge in the flare), multiplied together, and
closed with the radiation of an open pipe (Silva et al. 2009; Levine and
Schwinger 1948 beyond). From that come

  - the reflection a wave meets where the bell begins, and what gets out,
    each fitted by a handful of resonances (vector fitting, Gustavsen and
    Semlyen 1999);
  - cup and throat as two lumps, trimmed until the horn seen from the lips
    has the peaks of the whole bore;
  - how much a crest of the wave gains on a trough on the way out.

    bore.py            write src/dsp/horns.rs
    bore.py bare       the same without the colours, to find them
    bore.py peaks      print the resonances against the harmonic series
    bore.py shape      let a "maker" move the taper until they line up (slow)

Needs numpy and scipy."""
import sys, os
import numpy as np
from scipy.optimize import minimize, differential_evolution

T = 28.0                                   # °C, an evening in Kingston
C0 = 331.45 * np.sqrt(1 + T / 273.15)
RHO = 1.2929 * 273.15 / (273.15 + T)
ETA, PRANDTL, GAMMA = 1.86e-5, 0.71, 1.402
LV = ETA / (RHO * C0)
LOSS = (1 + (GAMMA - 1) / np.sqrt(PRANDTL)) / np.sqrt(2)

# ---------------------------------------------------------------------------
# The horns. Bores, cups and bells from makers' data; the tapers by `shape`.
# cup: rim radius, depth, throat radius. bell: length, r in, r out, flare.
# ---------------------------------------------------------------------------
def horns():
    return {
        # .459" bore, 4.84" bell, a 3C cup
        'trumpet': dict(cup=(.0081, .0118, .00183), throat=.006, back=(.062, .0044), main=.00583,
                        lead=.2988, cyl=.2639, cone=None, bell=(.7103, .00583, .0615, .6005)),
        # .508" bore, 8" bell: a small tenor
        'trombone': dict(cup=(.0125, .0235, .0033), throat=.010, back=(.052, .0058), main=.00645,
                         lead=.2391, cyl=1.3802, cone=(.34, .00645, .0094), bell=(.7312, .0094, .1016, .9448)),
    }

PITCH = dict(trumpet=116.54, trombone=58.27)
# Order of the fits (poles in, poles out) and where the bell stops answering.
ORDER = dict(trumpet=(16, 14, 1900.), trombone=(14, 14, 1300.))
# What a microphone in front of the bell hears against the average over all
# directions, and what the model has wrong, dB: one curve per horn for all
# notes and strengths, found with the mouths (docs/ACOUSTICS.md, §2). The last
# two nodes lie where the recordings end in noise and are held back by hand.
NODES = np.array([50, 110, 220, 440, 880, 1700, 3300, 6000, 10000, 16000.])
# The saxophones on a finer grid.
REEDY = np.array([60, 120, 200, 300, 420, 560, 740, 980, 1270, 1650, 2150, 2800, 3600, 4700, 6200, 8500, 12000, 16000.])
COLOUR = dict(
    trumpet=np.array([0.0, -0.8, -12.0, -7.6, -1.0, 5.7, 2.6, -0.3, -0.5, -4.0]),
    trombone=np.array([-0.6, -3.6, -6.3, -6.0, -3.1, -1.2, 2.5, 6.4, 5.0, -2.0]),
    tenor=(REEDY, np.array([2.4, -4.2, -2.3, -7.7, -7.6, -3.5, 1.9, -1.2, -6.2, -0.6, 4.9, 12.2, 18.9, 22.7, 21.0, 16.2, 7.4, 2.4])),
    alto=(REEDY, np.array([2.3, -3.5, 6.3, 2.6, -0.2, -0.4, -0.0, -2.9, -4.9, -2.1, 2.5, 8.0, 12.4, 15.3, 15.4, 14.0, 8.8, 2.8])))

# ---------------------------------------------------------------------------
# Bores
# ---------------------------------------------------------------------------
def flare(L, r0, r1, g, n=200):
    """A Bessel horn, r = b (distance to a pole)^-g."""
    k = (r0 / r1) ** (1 / g); d0 = L / (1 - k); b = r0 * d0 ** g
    x = L * (1 - np.linspace(1, 0, n) ** 1.6)
    return [(a, b * (d0 - a) ** -g) for a in x]

def bowl(rc, depth, rt):
    x = np.linspace(0, 1, 14)
    return [(depth * a, rt + (rc - rt) * np.sqrt(max(1 - a ** 2.2, 0))) for a in x]

def join(*parts):
    out, x = [], 0.
    for p in parts:
        for a, r in p:
            y = x + a - p[0][0]
            if not out or y > out[-1][0] + 1e-9: out.append((y, r))
        x = out[-1][0]
    return out

def whole(h):
    rc, d, rt = h['cup']; r = h['main']
    p = [bowl(rc, d, rt), [(0, rt), (h['throat'], rt)], [(0, rt), h['back']], [(0, h['back'][1]), (h['lead'], r)], [(0, r), (h['cyl'], r)]]
    if h['cone']: p.append([(0, h['cone'][1]), (h['cone'][0], h['cone'][2])])
    return join(*p, flare(*h['bell']))

def fill(pts, dx):
    x, r = np.array(pts).T; X = [x[0]]
    for a, b in zip(x[:-1], x[1:]): X += list(np.linspace(a, b, max(1, int(np.ceil((b - a) / dx))) + 1)[1:])
    return np.array(X), np.interp(X, x, r)

def slices(pts, dx=.003):
    X, R = fill(pts, dx); L = np.diff(X); r = .5 * (R[1:] + R[:-1]); s = np.diff(R) / np.maximum(L, 1e-9); cos = 1 / np.sqrt(1 + s * s)
    return L * np.minimum(1 / cos, 1.25), r, np.pi * r * r * 2 / (1 + cos)

def chain(w, L, r, S):
    M = np.zeros((len(w), 2, 2), complex); M[:, 0, 0] = M[:, 1, 1] = 1; k = w / C0
    for l, a, s in zip(L, r, S):
        rv = a * np.sqrt(k / LV); G = k * (1j + (1 + 1j) * LOSS / rv); Z = RHO * C0 / s * (1 + (1 - 1j) / np.sqrt(2) / rv * (1 - (GAMMA - 1) / np.sqrt(PRANDTL)))
        ch, sh = np.cosh(G * l), np.sinh(G * l); A = np.empty_like(M); A[:, 0, 0] = A[:, 1, 1] = ch; A[:, 0, 1] = Z * sh; A[:, 1, 0] = sh / Z; M = M @ A
    return M

def mouth(w, r, S):
    """Radiation impedance of the open end; S: area of the last wavefront."""
    ka = w / C0 * r
    lo = (1 + .2 * ka - .084 * ka ** 2) / (1 + .2 * ka + .416 * ka ** 2); hi = np.sqrt(np.pi * ka) * np.exp(-ka) * (1 + 3 / 32 / np.maximum(ka, .3) ** 2)
    t = np.clip((ka - 1.3) / .9, 0, 1); t = t * t * (3 - 2 * t)
    d = .6133 * (1 + .044 * ka ** 2) / (1 + .19 * ka ** 2); G = -(lo * (1 - t) + hi * t) * np.exp(-2j * ka * d)
    return RHO * C0 / S * (1 + G) / (1 - G)

def look(M, Z): return (M[:, 0, 0] * Z + M[:, 0, 1]) / (M[:, 1, 0] * Z + M[:, 1, 1])
def through(M, p, u): return (-M[:, 1, 0] * p + M[:, 0, 0] * u) / (M[:, 0, 0] * M[:, 1, 1] - M[:, 0, 1] * M[:, 1, 0])
def peaks(f, Z):
    a = np.log(np.abs(Z)); i = np.flatnonzero((a[1:-1] > a[:-2]) & (a[1:-1] > a[2:])) + 1; o = []
    for k in i: y = a[k - 1:k + 2]; o.append((f[k] + (y[0] - y[2]) / (2 * (y[0] - 2 * y[1] + y[2])) * (f[1] - f[0]), np.exp(a[k])))
    return o

def from_lips(h, f, dx=.003):
    """Impedance at the lips, and what a unit of flow there is worth at 1 m, averaged over all directions."""
    w = 2 * np.pi * f; pts = whole(h); sl = slices(pts, dx); M = chain(w, *sl); ZL = mouth(w, pts[-1][1], sl[2][-1]); Z = look(M, ZL); u = through(M, Z, 1.)
    return Z, np.sqrt(np.real(ZL) * np.abs(u) ** 2 * RHO * C0 / (4 * np.pi))

# ---------------------------------------------------------------------------
# Vector fitting: H(s) = Σ c/(s−p) + d with poles that stay on the left
# ---------------------------------------------------------------------------
def basis(s, p):
    A = []
    for q in p:
        if q.imag == 0: A.append(1 / (s - q.real))
        else: a, b = 1 / (s - q), 1 / (s - np.conj(q)); A += [a + b, 1j * (a - b)]
    return np.array(A).T

def fit(s, H, p, wt, iters, direct):
    p = np.array(p, complex); one = np.ones((len(s), 1))
    solve = lambda A, b: (lambda n: np.linalg.lstsq(A / n, b, rcond=None)[0] / n)(np.linalg.norm(A, axis=0))
    for _ in range(iters):
        P = basis(s, p); n = P.shape[1]; L = np.hstack([P, one]) if direct else P; m = L.shape[1]
        A = np.hstack([L, -H[:, None] * P, -H[:, None]]) * wt[:, None]; g = np.linalg.norm(H * wt) / len(s)
        A = np.vstack([A.real, A.imag, np.concatenate([np.zeros(m), P.real.sum(0), [len(s)]]) * g]); b = np.zeros(len(A)); b[-1] = len(s) * g
        x = solve(A, b); F = np.zeros((n, n)); B = np.zeros(n); k = 0
        for q in p:
            if q.imag == 0: F[k, k] = q.real; B[k] = 1; k += 1
            else: F[k:k + 2, k:k + 2] = [[q.real, q.imag], [-q.imag, q.real]]; B[k] = 2; k += 2
        z = np.linalg.eigvals(F - np.outer(B, x[m:m + n]) / x[-1]); z = np.where(z.real > 0, -z.real, z.real) + 1j * z.imag
        z = np.where(np.abs(z.imag) < 1e-6 * np.abs(z), z.real + 0j, z); p = z[z.imag >= 0]
    P = basis(s, p); L = np.hstack([P, one]) if direct else P; A = L * wt[:, None]
    x = solve(np.vstack([A.real, A.imag]), np.concatenate([(H * wt).real, (H * wt).imag])); r, k = [], 0
    for q in p:
        if q.imag == 0: r.append(complex(x[k])); k += 1
        else: r.append(x[k] + 1j * x[k + 1]); k += 2
    return p, np.array(r), (x[-1] if direct else 0.)

def value(s, p, r, d=0.):
    y = np.full(len(s), d, complex)
    for q, c in zip(p, r): y += c / (s - q) + (np.conj(c) / (s - np.conj(q)) if q.imag else 0)
    return y

def start(n, lo, hi):
    w = 2 * np.pi * np.geomspace(lo, hi, n // 2); return [-.3 * a + 1j * a for a in w] + ([-2 * np.pi * lo] if n % 2 else [])

# ---------------------------------------------------------------------------
# From a horn to its table
# ---------------------------------------------------------------------------
def colour(name, w):
    """The curve of COLOUR with the phase of a filter that has it."""
    n = 1 << 15; f = np.fft.rfftfreq(n, 1 / 96000.); at, db = COLOUR[name] if isinstance(COLOUR[name], tuple) else (NODES, COLOUR[name]); lf = np.log(np.clip(f, at[0], at[-1])); g = np.interp(lf, np.log(at), db)
    g = np.convolve(np.pad(g, 6, 'edge'), np.hanning(13) / np.hanning(13).sum(), 'valid') * np.log(10) / 20; c = np.fft.irfft(g); c[1:n // 2] *= 2; c[n // 2 + 1:] = 0
    H = np.fft.rfft(c); fw = w / (2 * np.pi); return np.exp(np.interp(fw, f, H.real) + 1j * np.interp(fw, f, H.imag))

def table(name):
    h = horns()[name]; nr, nt, top = ORDER[name]; r0 = h['main']; S0 = np.pi * r0 * r0; Zc = RHO * C0 / S0
    f = np.concatenate([np.linspace(2, 300, 200), np.geomspace(302, 20000, 500)]); w = 2 * np.pi * f; s = 1j * w
    # The bell, with the trombone's tuning slide.
    tail = flare(*h['bell']) if not h['cone'] else join([(0, h['cone'][1]), (h['cone'][0], h['cone'][2])], flare(*h['bell']))
    sl = slices(tail); M = chain(w, *sl); ZL = mouth(w, tail[-1][1], sl[2][-1]); Zb = RHO * C0 / (np.pi * tail[0][1] ** 2); Y = Zb / look(M, ZL); loss = h['lead'] + h['cyl']; L = tail[-1][0]
    x, r = fill(tail, .002); path = h['lead'] + h['cyl'] + np.trapezoid(r0 / r, x)
    R = (1 - Y) / (1 + Y)
    p0 = 1 + R; uL = through(M, p0, p0 * Y / Zb); T0 = np.sqrt(np.real(ZL) * np.abs(uL) ** 2 * RHO * C0 / (4 * np.pi)) * np.exp(1j * np.angle(1j * uL)) * colour(name, w)
    k = np.sqrt(w / C0 / LV) * r0; a = w / C0 * (1 + 1j) * LOSS / k; R = R * np.exp(-2 * a * loss); T0 = T0 * np.exp(-a * loss)
    fade = np.clip(np.log(f / top) / np.log(1.9), 0, 1); R = R * (1 - fade * fade * (3 - 2 * fade)); gd = -np.diff(np.unwrap(np.angle(R))) / np.diff(w); ahead = 0. if name != 'trumpet' else .3 * gd[(f[1:] > 5) & (f[1:] < 60)].min()
    R = R * np.exp(s * ahead); wt = np.where(f < top * 1.3, 1, .4) * np.where(f < 60, 2, 1); pr, cr, _ = fit(s, R, start(nr, 40, top), wt, 40, False); V = value(s, pr, cr); err = np.sqrt(np.mean(np.abs(V - R)[f < top] ** 2))
    best = (9,)
    for tau in np.linspace(.80, 1.0, 14) * L / C0:
        H = T0 * np.exp(s * tau); wt = 1 / np.maximum(np.abs(H), 3e-3 * np.abs(H).max()) * np.where(f > 14000, .3, 1); q = fit(s, H, start(nt, 60, 9000), wt, 14, True); e = np.sqrt(np.mean((np.abs(value(s, *q) - H) * wt)[(f > 40) & (f < 14000)] ** 2)); best = min(best, (e, tau, q), key=lambda z: z[0])
    pt, ct, dt = best[2]; H = T0 * np.exp(s * best[1]); terr = 20 * np.log10(np.abs(value(s, pt, ct, dt) / H))[(f > 60) & (f < 12000)]
    # Cup and throat, first from their shapes, then trimmed on the whole bore.
    c = np.array(bowl(*h['cup'])); V0 = np.trapezoid(np.pi * c[:, 1] ** 2, c[:, 0]); xb = np.linspace(0, h['back'][0], 50); rb = np.interp(xb, [0, h['back'][0]], [h['cup'][2], h['back'][1]]); xl = np.linspace(0, h['lead'], 60); rl = np.interp(xl, [0, h['lead']], [h['back'][1], r0])
    ine = lambda x, r: RHO * np.trapezoid(1 / (np.pi * r * r) - 1 / S0, x); g0 = dict(cup=V0 / (RHO * C0 ** 2) * Zc, throat=(RHO * h['throat'] / (np.pi * h['cup'][2] ** 2) + ine(xb, rb) + .35 * ine(xl, rl)) / Zc, friction=.08, tube=h['lead'] + h['cyl'] + h['throat'] + h['back'][0])
    lim = dict(trumpet=(22, 1500), trombone=(22, 900))[name]; fz = np.linspace(*lim, 2600); Z, _ = from_lips(h, fz); tgt = 20 * np.log10(np.abs(Z))
    def loop(S, tube):
        R = value(S, pr, cr) * np.exp(-S * ahead)
        return R * np.exp(-S * 2 * tube / C0)
    def lumps(S, g): R = loop(S, g['tube']); z = (1 + R) / (1 - R); zt = z + S * g['throat'] + g['friction']; zl = zt / (1 + S * g['cup'] * zt); return zl * Zc, zl / zt / (1 - R)
    mk = lambda q: dict(cup=np.exp(q[0]) * g0['cup'], throat=np.exp(q[1]) * g0['throat'], friction=np.exp(q[2]) * .08, tube=g0['tube'] + q[3]); S = 2j * np.pi * fz
    def cost(q): z = lumps(S, mk(q))[0]; return np.mean(np.abs(20 * np.log10(np.abs(z)) - tgt)) + 2.5 * np.mean(np.abs(np.angle(z / Z))) + .03 * abs(q[2])
    q = min((minimize(cost, x0, method='Nelder-Mead', options=dict(maxiter=1500, xatol=1e-4, fatol=1e-4)) for x0 in ([0, 0, 0, 0], [-.3, -.2, .5, -.02], [-.5, 0, 1, .01])), key=lambda r: r.fun); g = mk(q.x)
    # Above some pitch short waves pass the throat as waves: a double zero.
    fh = np.geomspace(300, 5200, 300); Sh = 2j * np.pi * fh; _, Tf = from_lips(h, fh); col = np.abs(colour(name, 2 * np.pi * fh)); Tr = np.abs(lumps(Sh, g)[1]) * Zc * np.abs(value(Sh, pt, ct, dt)) / col
    sm = lambda y: np.convolve(np.pad(20 * np.log10(y), 20, 'edge'), np.ones(41) / 41, 'valid'); D = sm(Tf) - sm(Tr); short = min(np.geomspace(300, 6000, 120), key=lambda c: np.mean(np.abs(D - 20 * np.log10(1 + (fh / c) ** 2))))
    fo = np.linspace(12, dict(trumpet=2300, trombone=1400)[name], 24000); opened = [a for a, _ in peaks(fo, lumps(2j * np.pi * fo, g)[0])][:16]
    print('%-10s Zc %.2f MΩ, bell %.3f m, reflection err %.3f (max %.3f), radiation err %.2f dB, |Z| err %.2f dB, throat zero %.0f Hz' % (name, Zc / 1e6, L, err, np.abs(V).max(), np.sqrt(np.mean(terr ** 2)), cost(q.x), short)); print('  resonances', ' '.join('%.1f' % a for a in opened))
    return dict(name=name, zc=Zc, **g, radius=r0, ahead=ahead, steepen=1.2 * path / (RHO * C0 ** 3) * 1e3, short=short, echo=(pr, cr), outward=(pt, ct * 1e3, dt * 1e3), open=opened)

# Radius at the narrow end, m, and the corner of the holes, Hz, and its Q: as
# in sax.rs.
SAXES = dict(alto=(.00610, 1493, .70), tenor=(.00625, 1193, .74))

def holes(name):
    """A saxophone radiates from its holes, which sax.rs has as a filter; what
    is left is their size and the colour."""
    f = np.concatenate([np.linspace(20, 300, 60), np.geomspace(305, 20000, 400)]); w = 2 * np.pi * f; s = 1j * w; r, corner, q = SAXES[name]
    # A wave of 1 kPa at the narrow end, through the corner of the holes.
    size = np.pi * r ** 2 / (2 * np.pi * C0) * q * 2 * np.pi * corner * 1000
    H = colour(name, w) * size; p, c, d = fit(s, H, start(16, 90, 12000), 1 / np.abs(H), 30, True)
    e = 20 * np.log10(np.abs(value(s, p, c, d) / H)); print('%-10s size %.3f, colour err %.2f dB' % (name, size, np.sqrt(np.mean(e ** 2)))); return p, c, d

num = lambda v: '%.6e' % v
poles = lambda q: ',\n'.join('        [%s]' % ', '.join(num(v) for v in (a.real, a.imag, b.real, b.imag)) for a, b in sorted(zip(*q), key=lambda z: abs(z[0])))

def rust(t):
    return '''pub static %s: HornSpec = HornSpec {
    name: "%s",
    zc: %s,
    cup: %s,
    throat: %s,
    friction: %.4f,
    tube: %.5f,
    radius: %.5f,
    ahead: %s,
    steepen: %s,
    short: %.1f,
    echo: &[
%s,
    ],
    outward: &[
%s,
    ],
    direct: %s,
    open: &[%s],
};
''' % (t['name'].upper(), t['name'], num(t['zc']), num(t['cup']), num(t['throat']), t['friction'], t['tube'], t['radius'], num(t['ahead']), num(t['steepen']), t['short'], poles(t['echo']), poles(t['outward'][:2]), num(t['outward'][2]), ', '.join('%.2f' % a for a in t['open']))

def show():
    for name, h in horns().items():
        f1 = PITCH[name]; f = np.linspace(f1 * .5, f1 * 11, 6000); P = peaks(f, from_lips(h, f)[0]); print(name, 'length %.2f m' % whole(h)[-1][0]); print('  Hz   ', ' '.join('%6.1f' % a for a, _ in P[:10])); print('  cents', ' '.join('%+6.0f' % (1200 * np.log2(a / (n + 1) / f1)) for n, (a, _) in enumerate(P[:10]))); print('  MΩ   ', ' '.join('%6.0f' % (z / 1e6) for _, z in P[:10]))

def shape():
    """Do what a maker does: move the taper until the resonances line up."""
    B = dict(trumpet=[(.18, .30), (.25, .75), (.50, .85), (.60, .80)], trombone=[(.12, .25), (1.2, 1.95), (.40, .75), (.45, 1.0), (.0070, .0110)])
    for name, h in horns().items():
        f1 = PITCH[name]; f = np.linspace(f1 * .5, f1 * 10.5, 1300); wt = np.array([1.2, 1.2, 1.2, 1, 1, .7, .7, .4])
        def made(p):
            L, a, b, _ = h['bell']; r = p[4] if len(p) > 4 else a; n = p[5] if len(p) > 5 else (h['cone'] or [0])[0]; return dict(h, lead=p[0], cyl=p[1], bell=(p[2], r, b, p[3]), cone=h['cone'] and (n, h['cone'][1], r))
        def off(p):
            q = [a for a, _ in peaks(f, from_lips(made(p), f, .012)[0])]; return np.array([1200 * np.log2(q[n - 1] / n / f1) for n in range(2, 10)]) if len(q) > 8 else np.full(8, 999.)
        r = differential_evolution(lambda p: float(np.sqrt(np.average(off(p) ** 2, weights=wt))), B[name], maxiter=28, popsize=8, seed=3, polish=False); print(name, 'rms %.1f cents' % r.fun, np.round(r.x, 4), np.round(off(r.x)))

if __name__ == '__main__':
    what = sys.argv[1] if len(sys.argv) > 1 else 'write'
    if what == 'peaks': show()
    elif what == 'shape': shape()
    else:
        if what == 'bare': COLOUR = {k: 0 * NODES for k in COLOUR}
        out = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src', 'dsp', 'horns.rs')
        s = '//! Written by tools/bore.py: two horns, from their bores, and the holes of\n//! the saxophones. Do not edit.\n\nuse super::horn::HornSpec;\nuse super::sax::HoleSpec;\n\n' + '\n'.join(rust(table(n)) for n in horns())
        for n in SAXES: p, c, d = holes(n); s += '\npub static %s: HoleSpec = HoleSpec {\n    outward: &[\n%s,\n    ],\n    direct: %s,\n};\n' % (n.upper(), poles((p, c)), num(d))
        open(out, 'w').write(s); print('wrote', os.path.normpath(out))
