#!/usr/bin/env python3
"""Generate BlackBox OS artwork: wallpapers, boot splash and icons.

Everything here is original, so it can be redistributed freely (CC BY-SA 4.0).
usage: generate.py <output root>      needs numpy, opencv, cairocffi, rsvg-convert
"""
import math, subprocess, sys
from pathlib import Path
import cairocffi as cairo, cv2, numpy as np
HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "out")
W, H = 3840, 2160
rng = np.random.default_rng(7)
BLUE, CYAN, GREEN = (10, 108, 255), (0, 214, 230), (13, 240, 165)

def hexc(h): return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32)
def vgrad(stops, h):
    y = np.linspace(0, 1, h, dtype=np.float32); p = [s[0] for s in stops]; c = np.stack([hexc(s[1]) for s in stops])
    return np.stack([np.interp(y, p, c[:, k]) for k in range(3)], 1)[:, None, :]
def smooth(n, octaves, seed):
    """A smooth 1-D curve in roughly [-1, 1]."""
    r = np.random.default_rng(seed); x = np.linspace(0, 1, n); y = np.zeros(n); a = 1.0
    for f in octaves: y += a * np.sin(2 * np.pi * (f * x + r.random())); a *= .55
    return y / 1.8
def save(img, name, q=93):
    # Fine noise hides banding in large gradients.
    f = np.clip(img + rng.normal(0, 1.1, img.shape[:2])[..., None], 0, 255).astype(np.uint8)
    d = OUT / "usr/share/backgrounds/blackbox"; d.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(d / name), f[..., ::-1], [cv2.IMWRITE_JPEG_QUALITY, q])

def ridges(img, layers):
    for base, amp, octs, seed, col, blend in layers:
        y = (base + amp * smooth(W, octs, seed)) * H
        m = np.clip(np.arange(H)[:, None] - y[None, :] + .5, 0, 1).astype(np.float32)[..., None]
        depth = np.clip((np.arange(H)[:, None] - y[None, :]) / (H * .35), 0, 1).astype(np.float32)[..., None]
        c = hexc(col) * (1 - depth) + hexc(blend) * depth
        img = img * (1 - m) + c * m
    return img

def aurora(dark):
    sky = vgrad([(0, "#070b1a"), (.45, "#0b1838"), (.75, "#123055"), (1, "#0d1f3a")], H) if dark else vgrad([(0, "#bcd9f7"), (.4, "#d9ebfb"), (.72, "#f3f1ee"), (1, "#fbe9df")], H)
    img = np.repeat(sky, W, 1).astype(np.float32)
    if dark:  # stars, thinning towards the horizon
        n = 1500; ys = (rng.random(n) ** 1.6 * H * .62).astype(int); xs = rng.integers(2, W - 2, n)
        s = np.zeros((H, W), np.float32); s[ys, xs] = rng.random(n) ** 3 * 520 + 60
        img += cv2.GaussianBlur(s, (0, 0), 1.25)[..., None] * 3
    # Curtains: light hangs from a wandering line and fades downwards. Quarter size, then enlarged.
    h, w = H // 4, W // 4; glow = np.zeros((h, w, 3), np.float32); yy = np.arange(h, dtype=np.float32)[:, None]
    for k, (base, amp, col, gain, seed) in enumerate([(.44, .13, BLUE, .95, 3), (.50, .11, CYAN, .85, 11), (.56, .09, GREEN, .62, 23)]):
        line = (base + amp * smooth(w, (.7, 1.6, 3.1), seed)) * h
        rays = .62 + .38 * smooth(w, (9, 21, 47, 80), seed + 1); rays *= .75 + .25 * smooth(w, (2.2, 4.7), seed + 2)
        d = line[None, :] - yy  # positive above the lower edge
        fall = np.where(d > 0, np.exp(-d / (h * (.17 + .04 * k))), np.exp(d / (h * .018)))
        glow += (fall * np.clip(rays, .05, 1.2)[None, :] * gain).astype(np.float32)[..., None] * np.array(col, np.float32)
    glow = cv2.resize(cv2.GaussianBlur(glow, (0, 0), 2.2), (W, H), interpolation=cv2.INTER_CUBIC)
    if dark: img = 255 - (255 - np.clip(img, 0, 255)) * (255 - np.clip(glow * .8, 0, 255)) / 255
    else:
        a = np.clip(glow.max(2, keepdims=True) / 255 * .62, 0, .62); img = img * (1 - a) + (glow / np.maximum(glow.max(2, keepdims=True), 1) * 200 + 55) * a
    L = [(.70, .040, (1.3, 2.9, 6.1, 13), 5, "#173a63", "#0f2847"), (.79, .045, (.9, 2.3, 5.2, 11), 9, "#0e2747", "#0a1a33"), (.89, .040, (.8, 1.9, 4.4, 9), 15, "#081426", "#050c19")] if dark else \
        [(.70, .040, (1.3, 2.9, 6.1, 13), 5, "#a9c3de", "#c3d3e3"), (.79, .045, (.9, 2.3, 5.2, 11), 9, "#7f9fc4", "#97b1cd"), (.89, .040, (.8, 1.9, 4.4, 9), 15, "#4e6f99", "#41618b")]
    save(ridges(img, L), f"aurora-{'dark' if dark else 'light'}.jpg")

def tide(dark):
    """Layered translucent waves in the logo's colours."""
    img = np.repeat(vgrad([(0, "#0a1024"), (1, "#0c1b3a")] if dark else [(0, "#eef4fb"), (1, "#dfeaf6")], H), W, 1).astype(np.float32); yy = np.arange(H, dtype=np.float32)[:, None]
    cols = [np.array(BLUE), (np.array(BLUE) + CYAN) / 2, np.array(CYAN), (np.array(CYAN) + GREEN) / 2, np.array(GREEN)]
    for k, c in enumerate(cols):
        y = (.34 + .125 * k + (.085 - .008 * k) * smooth(W, (.55 + .1 * k, 1.35 + .12 * k), 40 + k)) * H; d = yy - y[None, :]
        shadow = np.exp(-np.clip(-d, 0, None) / 46) * (d < 0) * (.42 if dark else .16)
        img *= (1 - shadow[..., None]).astype(np.float32)
        m = np.clip(d + .5, 0, 1); a = (m * (.92 if dark else .86)).astype(np.float32)[..., None]
        t = np.clip(d / (H * .42), 0, 1).astype(np.float32)[..., None]
        top = c * (.62 if dark else 1) + (0 if dark else 28); low = top * (.32 if dark else .82)
        img = img * (1 - a) + np.clip(top * (1 - t) + low * t, 0, 255) * a
    save(np.clip(img, 0, 255), f"tide-{'dark' if dark else 'light'}.jpg")

def drift(dark):
    """Soft fields of colour: quiet behind windows."""
    h, w = H // 8, W // 8; yy, xx = np.mgrid[0:h, 0:w].astype(np.float32); xx /= w; yy /= h
    img = np.zeros((h, w, 3), np.float32) + hexc("#0b1020" if dark else "#eef3fa")
    for cx, cy, r, c, g in [(.12, .95, .55, BLUE, .75), (.62, 1.05, .50, CYAN, .50), (1.02, .55, .45, GREEN, .34), (.45, -.15, .50, (92, 72, 220), .42)]:
        a = np.exp(-(((xx - cx) * 1.5) ** 2 + (yy - cy) ** 2) / (2 * (r * .55) ** 2))[..., None] * g * (.85 if dark else .55); img = img * (1 - a) + np.array(c, np.float32) * (1 if dark else .75) * a + (0 if dark else 62) * a
    save(np.clip(cv2.resize(img, (W, H), interpolation=cv2.INTER_CUBIC), 0, 255), f"drift-{'dark' if dark else 'light'}.jpg")

def rsvg(src, dst, n): dst.parent.mkdir(parents=True, exist_ok=True); subprocess.run(["rsvg-convert", "-w", str(n), "-h", str(n), "-o", dst, src], check=True)

def logo(n):
    """The logo from its original picture, as a transparent n-pixel square."""
    im = cv2.imread(str(HERE / "blackbox-logo-source.png"), cv2.IMREAD_COLOR).astype(np.float32); L = im.max(2)
    a = np.clip((L - 14) / 120, 0, 1); ys, xs = np.where(a > .5); cy, cx = (ys.min() + ys.max()) / 2, (xs.min() + xs.max()) / 2; r = max(np.ptp(ys), np.ptp(xs)) / 2 * 1.04
    grey = np.clip(L / np.maximum(a, .05), 0, 255); rgba = np.dstack([grey * a, a * 255]); M = np.float32([[n / (2 * r), 0, n / 2 - cx * n / (2 * r)], [0, n / (2 * r), n / 2 - cy * n / (2 * r)]])
    if n < 2 * r: rgba = cv2.GaussianBlur(rgba, (0, 0), max(.01, r / n * .75))
    o = cv2.warpAffine(rgba, M, (n, n), flags=cv2.INTER_LINEAR); return o[..., 0], o[..., 1]  # premultiplied grey, alpha

def put(path, g, a, tint=(255, 255, 255)):
    """Write premultiplied grey and alpha as a PNG."""
    path.parent.mkdir(parents=True, exist_ok=True); c = np.where(a > 0, g / np.maximum(a, 1) * 255, 0)
    cv2.imwrite(str(path), np.dstack([np.clip(c, 0, 255)] * 3 + [np.clip(a, 0, 255)]).astype(np.uint8))

def surf(w, h): s = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h); return s, cairo.Context(s)
def plymouth():
    d = OUT / "usr/share/plymouth/themes/blackbox"; d.mkdir(parents=True, exist_ok=True)
    g, a = logo(150); put(d / "watermark.png", g, a)
    # The boot shows a loading bar. The ring is only for the moments that have no progress to show.
    # 60 frames at 30 a second: a ring that stretches and contracts while it turns, with a fading tail.
    N, S = 60, 52; ease = lambda t: t * t * t * (t * (t * 6 - 15) + 10)
    for i in range(N):
        t = i / N; s, c = surf(S, S); c.set_line_width(3); c.set_line_cap(cairo.LINE_CAP_ROUND)
        head = ease(min(1, t * 2)) * 1.5 * math.pi; tail = ease(max(0, t * 2 - 1)) * 1.5 * math.pi; turn = -math.pi / 2 + t * 2.5 * math.pi
        a0, a1 = turn + tail, turn + head + .35; K = 24
        c.set_source_rgba(1, 1, 1, .09); c.arc(S / 2, S / 2, 21, 0, 2 * math.pi); c.stroke(); c.push_group(); c.set_operator(cairo.OPERATOR_SOURCE)
        for k in range(K): u = k / K; c.set_line_cap(cairo.LINE_CAP_ROUND if k in (0, K - 1) else cairo.LINE_CAP_BUTT); c.set_source_rgba(1, 1, 1, .25 + .75 * (k + 1) / K); c.arc(S / 2, S / 2, 21, a0 + (a1 - a0) * u, a0 + (a1 - a0) * (u + 1 / K) + .012); c.stroke()
        c.pop_group_to_source(); c.paint(); s.write_to_png(str(d / f"throbber-{i + 1:04d}.png"))
    s, c = surf(320, 44); c.arc(22, 22, 20.5, math.pi / 2, 3 * math.pi / 2); c.arc(298, 22, 20.5, -math.pi / 2, math.pi / 2); c.close_path(); c.set_source_rgba(1, 1, 1, .07); c.fill_preserve(); c.set_source_rgba(1, 1, 1, .45); c.set_line_width(1.5); c.stroke(); s.write_to_png(str(d / "entry.png"))
    s, c = surf(10, 10); c.arc(5, 5, 4, 0, 2 * math.pi); c.set_source_rgb(1, 1, 1); c.fill(); s.write_to_png(str(d / "bullet.png"))
    s, c = surf(24, 28); c.set_source_rgba(1, 1, 1, .9); c.rectangle(3, 12, 18, 14); c.fill(); c.set_line_width(2.6); c.arc(12, 11, 6, math.pi, 0); c.stroke(); s.write_to_png(str(d / "lock.png"))
    for n in ("capslock", "keyboard"): s, c = surf(24, 24); c.set_source_rgba(1, 1, 1, .9); c.set_line_width(2); c.rectangle(3, 6, 18, 12); c.stroke(); s.write_to_png(str(d / f"{n}.png"))
    (d / "blackbox.plymouth").write_text("""[Plymouth Theme]
Name=BlackBox OS
Description=The BlackBox OS logo on black with a loading bar
ModuleName=two-step

[two-step]
Font=Adwaita Sans 12
TitleFont=Adwaita Sans Light 24
ImageDir=/usr/share/plymouth/themes/blackbox
DialogHorizontalAlignment=.5
DialogVerticalAlignment=.80
TitleHorizontalAlignment=.5
TitleVerticalAlignment=.70
HorizontalAlignment=.5
VerticalAlignment=.68
ProgressBarHorizontalAlignment=.5
ProgressBarVerticalAlignment=.66
ProgressBarWidth=200
ProgressBarHeight=4
WatermarkHorizontalAlignment=.5
WatermarkVerticalAlignment=.46
Transition=none
TransitionDuration=0.0
BackgroundStartColor=0x000000
BackgroundEndColor=0x000000
ProgressBarBackgroundColor=0x242426
ProgressBarForegroundColor=0xffffff
MessageBelowAnimation=true

[boot-up]
UseEndAnimation=false
UseAnimation=false
UseProgressBar=true
[shutdown]
UseEndAnimation=false
[reboot]
UseEndAnimation=false
[updates]
SuppressMessages=true
ProgressBarShowPercentComplete=true
UseProgressBar=true
Title=Installing Updates...
SubTitle=Do not turn off your computer
""")

def obsidian(dark):
    """Folded black glass, cut at the logo's own angle. Drawn at 8K; the smaller sizes are made from it."""
    h, w = 4320, 7680; yy = (np.arange(h, dtype=np.float32) / h)[:, None]; xx = (np.arange(w, dtype=np.float32) / h)[None]; k = math.tan(math.radians(28.5)); px = h / 1080
    img = np.full((h, w), 5 if dark else 236, np.float32); edge = np.zeros((h, w), np.float32)
    for i, (off, slope, top, fade) in enumerate([(.10, 1, 20, .50), (.42, -1, 15, .42), (.78, 1, 26, .46), (1.02, -1, 18, .40), (1.30, 1, 30, .55)]):
        d = yy + slope * (xx - .89) * k - off; m = np.clip(d * h, 0, 1); t = 1 - np.clip(d / fade, 0, 1); t **= 1.7; shade = (top * t + 4) if dark else (226 + 26 * t)
        img += (shade - img) * m; edge += np.exp(-np.clip(d * h, 0, None) / (1.6 * px)) * m * (.35 + .65 * np.exp(-((xx - .5 - .3 * i) / .5) ** 2)); del d, m, t, shade
    img += edge * (58 if dark else 8); del edge; img += cv2.resize(rng.normal(0, 1, (h // 4, w // 4)).astype(np.float32), (w, h), interpolation=cv2.INTER_NEAREST) * .5 + rng.random((h, w), np.float32) - .5
    n = f"obsidian-{'dark' if dark else 'light'}"; b = OUT / "usr/share/backgrounds/blackbox"
    for name, (W2, H2), q in ((f"8k/{n}.jpg", (w, h), 88), (f"{n}.jpg", (3840, 2160), 92), (f"2k/{n}.jpg", (2560, 1440), 92)):
        (b / name).parent.mkdir(parents=True, exist_ok=True); o = img if W2 == w else cv2.resize(img, (W2, H2), interpolation=cv2.INTER_AREA)
        cv2.imwrite(str(b / name), np.dstack([np.clip(o * 1.03, 0, 255).astype(np.uint8), *[np.clip(o, 0, 255).astype(np.uint8)] * 2]), [cv2.IMWRITE_JPEG_QUALITY, q])
    sizes(n, True)

def sizes(n, big=False):
    """GNOME picks the file that fits the screen: a small screen does not load a 4K picture into memory."""
    b = OUT / "usr/share/backgrounds/blackbox"; at = "/usr/share/backgrounds/blackbox"
    if not big: (b / "2k").mkdir(exist_ok=True); cv2.imwrite(str(b / f"2k/{n}.jpg"), cv2.resize(cv2.imread(str(b / f"{n}.jpg")), (2560, 1440), interpolation=cv2.INTER_AREA), [cv2.IMWRITE_JPEG_QUALITY, 92])
    f = [(2560, 1440, f"2k/{n}.jpg"), (3840, 2160, f"{n}.jpg")] + ([(7680, 4320, f"8k/{n}.jpg")] if big else [])
    (b / f"{n}.xml").write_text("<background>\n  <starttime><year>2026</year><month>1</month><day>1</day><hour>0</hour><minute>0</minute><second>0</second></starttime>\n  <static>\n    <duration>86400000.0</duration>\n    <file>\n" + "".join(f'      <size width="{x}" height="{y}">{at}/{p}</size>\n' for x, y, p in f) + "    </file>\n  </static>\n</background>\n")

TILE = '<rect x="8" y="8" width="112" height="112" rx="26" fill="url(#t)"/><rect x="8.75" y="8.75" width="110.5" height="110.5" rx="25.25" fill="none" stroke="#fff" stroke-opacity=".16" stroke-width="1.5"/>'
DEFS = '<defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#26262a"/><stop offset="1" stop-color="#08080a"/></linearGradient><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="690" y1="420" x2="975" y2="560"><stop offset="0" stop-color="#fff"/><stop offset=".62" stop-color="#e2e2e4"/><stop offset="1" stop-color="#b4b4b8"/></linearGradient></defs>'
MARK = '<path fill="url(#g)" fill-rule="evenodd" d="M561 320L694 396L862 305Q882 294 900 305L955 337Q973 348 973 374V415Q973 458 932 492L958 510Q975 522 975 545V580Q975 614 938 632L686 746V452L561 380ZM701 488V575L906 464Q914 458 914 448V373ZM701 645V717L906 607Q914 602 914 592V530Z"/>'
GLYPH = {  # white marks on the same tile
    "Control": '<g fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round"><path d="M34 46h60M34 64h60M34 82h60" stroke-opacity=".32"/></g><g fill="#fff"><circle cx="78" cy="46" r="9"/><circle cx="48" cy="64" r="9"/><circle cx="68" cy="82" r="9"/></g>',
    "Installer": '<g fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M64 34v40M46 58l18 18 18-18"/><path d="M36 92h56" stroke-opacity=".5"/></g>',
    "Welcome": None, "Updates": '<g fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M90 64a26 26 0 1 1-8-19"/><path d="M84 30v17H67"/></g>',
    "Drivers": '<g fill="none" stroke="#fff" stroke-width="6.5" stroke-linejoin="round"><rect x="42" y="42" width="44" height="44" rx="8"/><path stroke-linecap="round" stroke-opacity=".6" d="M54 42V32M74 42V32M54 96V86M74 96V86M42 54H32M42 74H32M96 54H86M96 74H86"/></g><rect x="56" y="56" width="16" height="16" rx="3" fill="#fff"/>',
    "Security": '<path d="M64 32l28 10v20c0 17-11 29-28 36-17-7-28-19-28-36V42z" fill="none" stroke="#fff" stroke-width="7" stroke-linejoin="round"/><path d="M53 64l8 8 15-16" fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>',
    "Recovery": '<g fill="none" stroke="#fff" stroke-width="7.5" stroke-linecap="round" stroke-linejoin="round"><path d="M38 64a26 26 0 1 0 8-19"/><path d="M44 30v17h17"/><path d="M64 52v14l10 7"/></g>',
    "Backup": '<g fill="none" stroke="#fff" stroke-width="7" stroke-linejoin="round"><rect x="34" y="38" width="60" height="18" rx="5"/><path d="M39 56v30a6 6 0 0 0 6 6h38a6 6 0 0 0 6-6V56"/><path stroke-linecap="round" d="M56 70h16"/></g>',
    "Store": '<g fill="none" stroke="#fff" stroke-width="7.5" stroke-linecap="round" stroke-linejoin="round"><path d="M36 50h56l-5 40a6 6 0 0 1-6 5H47a6 6 0 0 1-6-5z"/><path d="M50 60V46a14 14 0 0 1 28 0v14" stroke-opacity=".6"/></g>',
    "Power": '<path d="M70 30L42 70h19l-5 28 30-42H66z" fill="#fff"/>',
    "Diagnostics": '<path d="M30 66h16l9-24 16 46 9-22h18" fill="none" stroke="#fff" stroke-width="7.5" stroke-linecap="round" stroke-linejoin="round"/>',
}
def icons():
    svg = lambda body: f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">{DEFS}{body}</svg>\n'
    a = OUT / "usr/share/icons/hicolor/scalable/apps"; a.mkdir(parents=True, exist_ok=True)
    mark = TILE + f'<g transform="translate(64 64) scale(.172) translate(-768 -526)">{MARK}</g>'; (a / "blackbox.svg").write_text(svg(mark)); (HERE / "blackbox-logo.svg").write_text(svg(mark))
    rsvg(a / "blackbox.svg", OUT / "usr/share/pixmaps/blackbox-logo.png", 128)
    for n, g in GLYPH.items():
        f = a / f"org.blackbox.{n}.svg"; f.write_text(svg(mark if g is None else TILE + g))
        for z in (48, 256): rsvg(f, OUT / f"usr/share/icons/hicolor/{z}x{z}/apps/{f.stem}.png", z)

if __name__ == "__main__":
    if "--marks-only" not in sys.argv:
        for d in (True, False): obsidian(d); aurora(d); tide(d); drift(d)
        for n in ('aurora', 'tide', 'drift'):
            for v in ('dark', 'light'): sizes(f'{n}-{v}')
    plymouth(); icons()
