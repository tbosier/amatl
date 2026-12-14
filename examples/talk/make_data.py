"""Make the simulated data behind talk.md and print every number the talk quotes.

The visits and conversions are simulated with a fixed seed. Nothing here is a
real experiment. Run: python3 make_data.py
"""

import csv
import math
import random

random.seed(20261208)

DAYS = 14
VISITS_PER_DAY = 700
TRUE_RATE = {"A": 0.042, "B": 0.048}

daily = []
for day in range(1, DAYS + 1):
    row = {"day": day}
    for arm, p in TRUE_RATE.items():
        n = VISITS_PER_DAY + random.randint(-40, 40)
        k = sum(random.random() < p for _ in range(n))
        row[f"visits_{arm}"] = n
        row[f"conv_{arm}"] = k
    daily.append(row)


def totals(upto):
    out = {}
    for arm in "AB":
        out[arm] = (
            sum(r[f"conv_{arm}"] for r in daily[:upto]),
            sum(r[f"visits_{arm}"] for r in daily[:upto]),
        )
    return out


def beta_pdf(x, a, b):
    return math.exp((a - 1) * math.log(x) + (b - 1) * math.log1p(-x) + math.lgamma(a + b) - math.lgamma(a) - math.lgamma(b))


def posterior_csv(path, upto):
    t = totals(upto)
    xs = [0.030 + i * 0.0005 for i in range(61)]
    with open(path, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["rate", "A", "B"])
        for x in xs:
            dens = []
            for arm in "AB":
                k, n = t[arm]
                # The axis is in percent, so the density is per percentage
                # point: divide by 100. The full curve has area 1; the
                # plotted window and rounding leave a little less.
                dens.append(beta_pdf(x, 1 + k, 1 + n - k) / 100)
            w.writerow([f"{x * 100:.2f}", f"{dens[0]:.3f}", f"{dens[1]:.3f}"])
    return t


def prob_b_beats_a(upto, draws=200_000):
    t = totals(upto)
    (ka, na), (kb, nb) = t["A"], t["B"]
    rng = random.Random(7)
    wins = 0
    lifts = []
    for _ in range(draws):
        a = rng.betavariate(1 + ka, 1 + na - ka)
        b = rng.betavariate(1 + kb, 1 + nb - kb)
        wins += b > a
        lifts.append((b - a) / a)
    lifts.sort()
    return wins / draws, lifts[int(0.05 * draws)], lifts[int(0.5 * draws)], lifts[int(0.95 * draws)]


with open("daily.csv", "w", newline="") as f:
    w = csv.DictWriter(f, fieldnames=list(daily[0].keys()))
    w.writeheader()
    w.writerows(daily)

with open("rates.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["day", "A", "B"])
    for d in range(1, DAYS + 1):
        t = totals(d)
        w.writerow([d, f"{100 * t['A'][0] / t['A'][1]:.2f}", f"{100 * t['B'][0] / t['B'][1]:.2f}"])

for day in (3, 7, 14):
    t = posterior_csv(f"posterior_day{day}.csv", day)
    p, lo, mid, hi = prob_b_beats_a(day)
    print(f"day {day}: A {t['A'][0]}/{t['A'][1]} = {100 * t['A'][0] / t['A'][1]:.2f}%  B {t['B'][0]}/{t['B'][1]} = {100 * t['B'][0] / t['B'][1]:.2f}%  P(B>A) = {p:.3f}  lift 90% interval {100 * lo:.1f}% to {100 * hi:.1f}%, median {100 * mid:.1f}%")

# The frequentist line on the last slide: a two-proportion z-test on the
# 14-day totals, with the pooled rate under the null of no difference.
t = totals(DAYS)
(ka, na), (kb, nb) = t["A"], t["B"]
pool = (ka + kb) / (na + nb)
z = (kb / nb - ka / na) / math.sqrt(pool * (1 - pool) * (1 / na + 1 / nb))
p_two = math.erfc(abs(z) / math.sqrt(2))
print(f"two-proportion z-test, day {DAYS}: z = {z:.3f}, two-sided p = {p_two:.4f}")
