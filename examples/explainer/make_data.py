"""Make the data behind explainer.md and print every number the article quotes.

Nothing here is random. The loss is L(w) = (w - 3)^2, its slope is
L'(w) = 2(w - 3), and every run starts at w = 0. Run: python3 make_data.py
"""

import csv

START = 0.0
BOTTOM = 3.0


def loss(w):
    return (w - BOTTOM) ** 2


def slope(w):
    return 2 * (w - BOTTOM)


def descend(eta, steps, w=START):
    path = [w]
    for _ in range(steps):
        w = w - eta * slope(w)
        path.append(w)
    return path


def steps_to_within(eta, tol=0.01, cap=10_000):
    w = START
    for t in range(cap + 1):
        if abs(w - BOTTOM) < tol:
            return t
        w = w - eta * slope(w)
    return None


def num(x, places=4):
    s = f"{x:.{places}f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


# Figure: one guess rolling down the valley, learning rate 0.15. Every frame
# goes in one file, and the `step` column says which frame a row belongs to.
VALLEY_ETA = 0.15
VALLEY_STEPS = 5
LOSS_NAME = "Loss L(w) = (w − 3)²"
GUESS_NAME = "Guesses so far"
grid = [-1 + i * 0.1 for i in range(0, 81)]
valley = descend(VALLEY_ETA, VALLEY_STEPS)
with open("valley.csv", "w", newline="", encoding="utf-8") as f:
    out = csv.writer(f, lineterminator="\n")
    out.writerow(["step", "title", "line", "point", "w", "loss"])
    for t, guess in enumerate(valley):
        title = f"{f'Step {t}' if t else 'Start'}: w = {num(guess)}, loss {num(loss(guess), 2)}"
        # The newest guess keeps the name "now" in every frame, so the morph
        # moves it. The guesses it leaves behind keep their own names.
        for i, w in enumerate(valley[: t + 1]):
            out.writerow([t, title, GUESS_NAME, "now" if i == t else f"guess {i}", num(w), num(loss(w))])
        for i, x in enumerate(grid):
            out.writerow([t, title, LOSS_NAME, f"curve {i}", num(x, 2), num(loss(x))])

# Figure: the position of the guess over eight steps for several rates.
RATE_STEPS = 8
RATES = {
    0.05: "still creeping",
    0.3: "there in a few steps",
    0.9: "overshoots and zigzags in",
    1.0: "bounces forever",
    1.05: "flies off",
}
with open("rates.csv", "w", newline="", encoding="utf-8") as f:
    out = csv.writer(f, lineterminator="\n")
    out.writerow(["rate", "title", "step", "w"])
    for eta, verdict in RATES.items():
        factor = num(1 - 2 * eta).replace("-", "−")
        for t, w in enumerate(descend(eta, RATE_STEPS)):
            out.writerow([num(eta, 2), f"η = {num(eta, 2)}: factor {factor}, {verdict}", t, num(w)])

print(f"valley, eta = {VALLEY_ETA}")
for t, w in enumerate(valley):
    move = "" if t == 0 else f"  step length {num(abs(w - valley[t - 1]))}"
    print(f"  step {t}: w = {num(w)}  L(w) = {num(loss(w))}  slope = {num(slope(w))}{move}")
print(f"  shrink factor 1 - 2*eta = {num(1 - 2 * VALLEY_ETA)}")

print(f"\nafter {RATE_STEPS} steps from w = 0")
for eta in [*RATES, 0.5]:
    path = descend(eta, RATE_STEPS)
    lo, hi = min(path), max(path)
    print(
        f"  eta = {eta}: factor {num(1 - 2 * eta)}, w_1 = {num(path[1])}, w_{RATE_STEPS} = {num(path[-1])}, "
        f"distance {num(abs(path[-1] - BOTTOM))}, range {num(lo)} to {num(hi)}, "
        f"steps to within 0.01: {steps_to_within(eta)}"
    )
