#!/usr/bin/env python3
"""Generate AetherOS artwork: wallpapers, boot splash and icons.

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
    d = OUT / "usr/share/backgrounds/aetheros"; d.mkdir(parents=True, exist_ok=True)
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

def plymouth():
    d = OUT / "usr/share/plymouth/themes/aetheros"; d.mkdir(parents=True, exist_ok=True)
    rsvg(HERE / "aetheros-logo.svg", d / "watermark.png", 144)
    N = 36; S = 48
    def surf(w, h): s = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h); return s, cairo.Context(s)
    for i in range(N):
        s, c = surf(S, S); c.set_line_width(3.2); c.set_line_cap(cairo.LINE_CAP_ROUND)
        c.set_source_rgba(1, 1, 1, .12); c.arc(S / 2, S / 2, 19, 0, 2 * math.pi); c.stroke()
        a = 2 * math.pi * i / N; span = 1.1 + .7 * math.sin(a)
        c.set_source_rgba(0, .84, .90, 1); c.arc(S / 2, S / 2, 19, a - span / 2, a + span / 2); c.stroke(); s.write_to_png(str(d / f"throbber-{i + 1:04d}.png"))
    s, c = surf(280, 40); c.arc(20, 20, 19, math.pi / 2, 3 * math.pi / 2); c.arc(260, 20, 19, -math.pi / 2, math.pi / 2); c.close_path(); c.set_source_rgba(1, 1, 1, .10); c.fill_preserve(); c.set_source_rgba(1, 1, 1, .30); c.set_line_width(1.5); c.stroke(); s.write_to_png(str(d / "entry.png"))
    s, c = surf(10, 10); c.arc(5, 5, 4, 0, 2 * math.pi); c.set_source_rgb(1, 1, 1); c.fill(); s.write_to_png(str(d / "bullet.png"))
    s, c = surf(24, 28); c.set_source_rgba(1, 1, 1, .9); c.rectangle(3, 12, 18, 14); c.fill(); c.set_line_width(2.6); c.arc(12, 11, 6, math.pi, 0); c.stroke(); s.write_to_png(str(d / "lock.png"))
    for n in ("capslock", "keyboard"): s, c = surf(24, 24); c.set_source_rgba(1, 1, 1, .9); c.set_line_width(2); c.rectangle(3, 6, 18, 12); c.stroke(); s.write_to_png(str(d / f"{n}.png"))
    (d / "aetheros.plymouth").write_text("""[Plymouth Theme]
Name=AetherOS
Description=The AetherOS logo and a quiet spinner
ModuleName=two-step

[two-step]
Font=Adwaita Sans 12
TitleFont=Adwaita Sans Light 24
ImageDir=/usr/share/plymouth/themes/aetheros
DialogHorizontalAlignment=.5
DialogVerticalAlignment=.72
TitleHorizontalAlignment=.5
TitleVerticalAlignment=.60
HorizontalAlignment=.5
VerticalAlignment=.72
WatermarkHorizontalAlignment=.5
WatermarkVerticalAlignment=.44
Transition=none
TransitionDuration=0.0
BackgroundStartColor=0x0b1020
BackgroundEndColor=0x0b1020
ProgressBarBackgroundColor=0x26304d
ProgressBarForegroundColor=0x00d6e6
MessageBelowAnimation=true

[boot-up]
UseEndAnimation=false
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

def icons():
    a = OUT / "usr/share/icons/hicolor/scalable/apps"; a.mkdir(parents=True, exist_ok=True)
    (a / "aetheros.svg").write_text((HERE / "aetheros-logo.svg").read_text())
    rsvg(HERE / "aetheros-logo.svg", OUT / "usr/share/pixmaps/aetheros-logo.png", 128)
    for f in (HERE / "icons").glob("*.svg"):
        (a / f.name).write_text(f.read_text()); rsvg(f, OUT / "usr/share/icons/hicolor/48x48/apps" / f"{f.stem}.png", 48)
        rsvg(f, OUT / "usr/share/icons/hicolor/256x256/apps" / f"{f.stem}.png", 256)

if __name__ == "__main__":
    for d in (True, False): aurora(d); tide(d); drift(d)
    plymouth(); icons()
