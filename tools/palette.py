# Maintainer tool. Converts the OKLCH pigment targets to sRGB hex and prints the
# WCAG contrast of every pair that meets on a page. The shipped values live in
# crates/amatl-core/src/theme.rs, where a unit test checks the same pairs.
import math


def oklch(L, C, h):
    a, b = C * math.cos(math.radians(h)), C * math.sin(math.radians(h))
    l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3
    rgb = [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ]
    ok = all(-0.002 <= x <= 1.002 for x in rgb)

    def enc(x):
        x = min(1, max(0, x))
        return 12.92 * x if x <= 0.0031308 else 1.055 * x ** (1 / 2.4) - 0.055

    return "#%02X%02X%02X" % tuple(round(255 * enc(x)) for x in rgb), ok


def lum(h):
    v = [int(h[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    v = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in v]
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]


def contrast(a, b):
    x, y = sorted((lum(a), lum(b)), reverse=True)
    return (x + 0.05) / (y + 0.05)


T = {
    "paper": (0.988, 0.003, 150), "ink": (0.20, 0.012, 220), "muted": (0.46, 0.015, 220),
    "line": (0.86, 0.008, 200), "wash": (0.955, 0.012, 205),
    "texotli.fill": (0.80, 0.115, 215), "texotli.text": (0.44, 0.085, 228),
    "nocheztli.fill": (0.70, 0.17, 2), "nocheztli.text": (0.45, 0.17, 5),
    "xiuquilitl.fill": (0.74, 0.10, 255), "xiuquilitl.text": (0.40, 0.12, 258),
    "m.paper": (0.22, 0.022, 235), "m.ink": (0.95, 0.008, 200), "m.muted": (0.74, 0.02, 220),
    "m.line": (0.38, 0.025, 230), "m.wash": (0.27, 0.028, 235), "m.texotli": (0.82, 0.115, 212),
    "m.nocheztli": (0.76, 0.14, 2), "m.xiuquilitl": (0.78, 0.10, 255),
    "warn.text": (0.45, 0.10, 70), "error.text": (0.47, 0.17, 29), "m.warn": (0.83, 0.12, 85), "m.error": (0.75, 0.14, 25),
    # categorical series, light then dark surface
    "s1": (0.55, 0.11, 228), "s2": (0.58, 0.20, 5), "s3": (0.64, 0.13, 75), "s4": (0.55, 0.12, 150), "s5": (0.47, 0.13, 275), "s6": (0.60, 0.13, 45),
    "d1": (0.70, 0.12, 218), "d2": (0.66, 0.19, 5), "d3": (0.72, 0.13, 80), "d4": (0.64, 0.13, 152), "d5": (0.62, 0.14, 275), "d6": (0.66, 0.14, 42),
}
H = {}
for k, v in T.items():
    H[k], ok = oklch(*v)
    print(f"{k:16}{H[k]} {'' if ok else 'CLIPPED'}")
print()
PAIRS = [("ink", "paper"), ("ink", "wash"), ("muted", "paper"), ("muted", "wash"), ("warn.text", "paper"), ("error.text", "paper"), ("warn.text", "wash")]
for k in ("texotli", "nocheztli", "xiuquilitl"):
    PAIRS += [(k + ".text", "paper"), (k + ".text", "wash"), ("ink", k + ".fill"), (k + ".fill", "paper"), ("m." + k, "m.paper"), ("m." + k, "m.wash")]
PAIRS += [("m.ink", "m.paper"), ("m.muted", "m.paper"), ("m.muted", "m.wash"), ("m.warn", "m.paper"), ("m.error", "m.paper"), ("ink", "m.texotli")]
for i in range(1, 7):
    PAIRS += [(f"s{i}", "paper"), (f"d{i}", "m.paper")]
for a, b in PAIRS:
    print(f"{a:18}{b:18}{contrast(H[a], H[b]):.2f}")
print(",".join(H[f"s{i}"] for i in range(1, 7)))
print(",".join(H[f"d{i}"] for i in range(1, 7)))
