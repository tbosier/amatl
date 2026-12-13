"""Make the data behind notes.md and print every number the notes quote.

Most numbers here are exact arithmetic (fractions, binomial sums). The only
random part is the die-rolling simulation in section 5, which uses a fixed
seed. Run: python3 make_data.py
"""

import csv
import math
import random
from fractions import Fraction as F


def phi(z):
    """Standard normal cumulative distribution function."""
    return 0.5 * (1 + math.erf(z / math.sqrt(2)))


def binom_pmf(k, n, p):
    return math.comb(n, k) * p**k * (1 - p) ** (n - k)


def show(label, value):
    print(f"{label}: {value}")


# ---------------------------------------------------------------- section 1
print("== 1. Events")
show("P(sum of two dice is 7)", F(6, 36))
show("P(at least one six in two rolls), inclusion-exclusion", F(1, 6) + F(1, 6) - F(1, 36))
show("P(at least one six in two rolls), complement", 1 - F(5, 6) ** 2)
show("P(at least one six in four rolls)", 1 - F(5, 6) ** 4, )
print(f"   = {float(1 - F(5, 6) ** 4):.4f}")

# ---------------------------------------------------------------- section 2
print("== 2. Conditional probability")
pA, pB = F(6, 10), F(4, 10)
dA, dB = F(2, 100), F(5, 100)
p_def = pA * dA + pB * dB
show("P(defect) = 0.6*0.02 + 0.4*0.05", f"{p_def} = {float(p_def)}")
show("P(both suppliers fail), 0.1 each, independent", F(1, 10) ** 2)
show("P(at least one supplier delivers)", 1 - F(1, 10) ** 2)
# Exercise: two cards without replacement, both aces.
show("P(two aces from a deck, no replacement)", F(4, 52) * F(3, 51))

# ---------------------------------------------------------------- section 3
print("== 3. Bayes' rule")
prev, sens, spec = F(1, 100), F(90, 100), F(95, 100)
p_pos = prev * sens + (1 - prev) * (1 - spec)
post = prev * sens / p_pos
show("P(+)", f"{p_pos} = {float(p_pos)}")
show("P(D | +)", f"{post} = {float(post):.4f}")
lr = sens / (1 - spec)
show("likelihood ratio of a positive", lr)
odds1 = prev / (1 - prev) * lr
show("posterior odds after one positive", odds1)
odds2 = odds1 * lr
show("posterior odds after two positives", odds2)
show("P(D | two positives)", f"{odds2 / (1 + odds2)} = {float(odds2 / (1 + odds2)):.4f}")
p_neg_post = prev * (1 - sens) / (prev * (1 - sens) + (1 - prev) * spec)
show("P(D | -)", f"{p_neg_post} = {float(p_neg_post):.5f}")
show("P(machine B | defect)", f"{pB * dB / p_def} = {float(pB * dB / p_def)}")
# Casscells et al. problem: prevalence 1/1000, false positive rate 5%, perfect sensitivity.
cas = F(1, 1000) / (F(1, 1000) + F(999, 1000) * F(5, 100))
show("Casscells problem, P(D | +)", f"{cas} = {float(cas):.4f}")
# Specificity 99% at 1% prevalence.
p99 = prev * sens / (prev * sens + (1 - prev) * F(1, 100))
show("P(D | +), specificity 99%, prevalence 1%", f"{p99} = {float(p99):.4f}")
# Exercise 3: prevalence 10%, same test.
p10 = F(1, 10) * sens / (F(1, 10) * sens + F(9, 10) * (1 - spec))
show("P(D | +), prevalence 10%", f"{p10} = {float(p10):.4f}")

with open("bayes.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["prevalence", "Specificity 95%", "Specificity 99%"])
    for i in range(0, 61):
        pr = F(5 * i, 1000) if i else F(1, 1000)  # 0.1%, then 0.5% to 30% in steps of 0.5
        row = [f"{float(pr) * 100:.1f}"]
        for sp in (F(95, 100), F(99, 100)):
            pp = pr * sens / (pr * sens + (1 - pr) * (1 - sp))
            row.append(f"{float(pp) * 100:.2f}")
        w.writerow(row)

# ---------------------------------------------------------------- section 4
print("== 4. Expectation")
die = [F(k) for k in range(1, 7)]
e_die = sum(die) / 6
e_die2 = sum(x * x for x in die) / 6
show("E[die]", e_die)
show("E[die^2]", e_die2)
show("Var[die]", f"{e_die2 - e_die**2} = {float(e_die2 - e_die**2):.4f}")
show("SD[die]", f"{math.sqrt(e_die2 - e_die**2):.4f}")

p_high = F(3, 10)
win, loss = 400, -100
ev_launch = p_high * win + (1 - p_high) * loss
show("EV(launch), thousands", ev_launch)
ex2 = p_high * win**2 + (1 - p_high) * loss**2
var_launch = ex2 - ev_launch**2
show("E[X^2] launch", ex2)
show("Var(launch)", var_launch)
sd_launch = math.sqrt(var_launch)
show("SD(launch)", f"{sd_launch:.2f}")
show("break-even p for launch (500p - 100 = 0)", F(1, 5))
# Binomial example: 10 launches, number of successes.
show("Bin(10, 0.3): mean", 10 * p_high)
show("Bin(10, 0.3): variance", 10 * p_high * (1 - p_high))
show("P(Bin(10,0.3) = 0)", f"{float((1 - p_high) ** 10):.4f}")
show("P(Bin(10,0.3) >= 1)", f"{1 - float((1 - p_high) ** 10):.4f}")
show("P(Bin(10,0.3) = 3)", f"{binom_pmf(3, 10, 0.3):.4f}")

# ---------------------------------------------------------------- section 5
print("== 5. Variance and the law of large numbers")
var_die = float(e_die2 - e_die**2)
n, eps = 1000, 0.2
cheb = var_die / (n * eps**2)
show("Chebyshev bound, n=1000, eps=0.2", f"{cheb:.4f}")
sd_mean = math.sqrt(var_die / n)
show("SD of mean of 1000 rolls", f"{sd_mean:.5f}")
z = eps / sd_mean
show("z for eps=0.2", f"{z:.3f}")
show("normal approx P(|mean-3.5| >= 0.2)", f"{2 * (1 - phi(z)):.6f}")
n_needed = var_die / (0.05 * 0.1**2)
show("rolls so that Chebyshev bound for eps=0.1 is 5%", f"{n_needed:.1f}")

# 25 launches
show("25 launches: mean total", 25 * ev_launch)
show("25 launches: SD total", f"{5 * sd_launch:.1f}")
show("25 launches: SD of average", f"{sd_launch / 5:.2f}")

random.seed(20261212)
RUNS, N = 3, 1000
paths = []
for r in range(RUNS):
    total = 0
    path = []
    for i in range(1, N + 1):
        total += random.randint(1, 6)
        path.append(total / i)
    paths.append(path)
with open("running_mean.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["rolls", "Run 1", "Run 2", "Run 3"])
    for i in range(N):
        w.writerow([i + 1] + [f"{p[i]:.4f}" for p in paths])
for r, p in enumerate(paths, 1):
    show(f"run {r} running mean at 10, 100, 1000", f"{p[9]:.3f}, {p[99]:.3f}, {p[999]:.3f}")

# ---------------------------------------------------------------- section 6
print("== 6. Normal approximation")
seats, show_p = 200, 0.9
sold = 215
mu = sold * show_p
sd = math.sqrt(sold * show_p * (1 - show_p))
show("mean shows (215 sold)", f"{mu:.1f}")
show("variance shows", f"{sold * show_p * (1 - show_p):.2f}")
show("SD shows", f"{sd:.4f}")
zc = (seats + 0.5 - mu) / sd
show("z with continuity correction", f"{zc:.4f}")
show("normal approx P(S >= 201)", f"{1 - phi(zc):.4f}")
zn = (seats - mu) / sd
show("z without correction (P(S > 200) as P(Y > 200))", f"{zn:.4f}")
show("normal approx without correction", f"{1 - phi(zn):.4f}")
exact = sum(binom_pmf(k, sold, show_p) for k in range(seats + 1, sold + 1))
show("exact P(S >= 201)", f"{exact:.4f}")

with open("shows.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["shows", "Binomial", "Normal"])
    for k in range(178, 209):
        dens = math.exp(-((k - mu) ** 2) / (2 * sd**2)) / (sd * math.sqrt(2 * math.pi))
        w.writerow([k, f"{binom_pmf(k, sold, show_p):.5f}", f"{dens:.5f}"])

FARE, BUMP = 300, 800
rows = []
for m in (210, 215, 220, 221, 225, 230):
    p_over = sum(binom_pmf(k, m, show_p) for k in range(seats + 1, m + 1))
    mu_m = m * show_p
    sd_m = math.sqrt(m * show_p * (1 - show_p))
    approx = 1 - phi((seats + 0.5 - mu_m) / sd_m)
    bumped = sum((k - seats) * binom_pmf(k, m, show_p) for k in range(seats + 1, m + 1))
    net = FARE * m - BUMP * bumped
    rows.append((m, mu_m, p_over, approx, bumped, net))
with open("overbooking.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["Tickets sold", "Expected shows", "P(overbooked), exact", "P(overbooked), normal", "Expected bumped", "Expected net (dollars)"])
    for m, mu_m, p_over, approx, bumped, net in rows:
        w.writerow([m, f"{mu_m:.1f}", f"{p_over:.4f}", f"{approx:.4f}", f"{bumped:.3f}", f"{net:,.0f}"])
for r in rows:
    print("   ", r)
best = max(rows, key=lambda r: r[5])
show("best of the listed ticket counts", best[0])
# Finer search over every n to see where the optimum really is.
fine = []
for m in range(200, 241):
    bumped = sum((k - seats) * binom_pmf(k, m, show_p) for k in range(seats + 1, m + 1))
    fine.append((FARE * m - BUMP * bumped, m))
show("best n over 200..240", max(fine)[1])
# Marginal rule: sell ticket m+1 while FARE > BUMP * 0.9 * P(S_m >= 200)
for m in range(215, 235):
    p_ge = sum(binom_pmf(k, m, show_p) for k in range(seats, m + 1))
    print(f"    m={m}: 0.9*P(S_m >= 200) = {show_p * p_ge:.4f}, marginal bump cost = {BUMP * show_p * p_ge:.1f}")

# 25 launches: probability the total is negative.
k_mean = 25 * 0.3
k_sd = math.sqrt(25 * 0.3 * 0.7)
exact_neg = sum(binom_pmf(k, 25, 0.3) for k in range(0, 5))
show("25 launches: exact P(total < 0) = P(K <= 4)", f"{exact_neg:.4f}")
show("25 launches: normal, no correction", f"{phi((5 - k_mean) / k_sd):.4f}  (z = {(5 - k_mean) / k_sd:.4f})")
show("25 launches: normal, with correction", f"{phi((4.5 - k_mean) / k_sd):.4f}  (z = {(4.5 - k_mean) / k_sd:.4f})")
show("check: z on the total scale", f"{(0 - 25 * float(ev_launch)) / (5 * sd_launch):.4f}")
show("Phi(1.96) two-sided", f"{2 * (1 - phi(1.96)):.4f}")

# ---------------------------------------------------------------- section 7
print("== 7. Value of information")
ev_now = max(0, ev_launch)
ev_perfect = p_high * win + (1 - p_high) * 0
show("EV deciding now", ev_now)
show("EV with perfect information", ev_perfect)
show("EVPI", ev_perfect - ev_now)
fav_h, fav_l = F(8, 10), F(2, 10)
p_fav = p_high * fav_h + (1 - p_high) * fav_l
show("P(favorable)", p_fav)
show("P(high | favorable)", f"{p_high * fav_h / p_fav} = {float(p_high * fav_h / p_fav):.4f}")
show("P(high | unfavorable)", f"{p_high * (1 - fav_h) / (1 - p_fav)} = {float(p_high * (1 - fav_h) / (1 - p_fav)):.4f}")
ev_fav = (p_high * fav_h * win + (1 - p_high) * fav_l * loss) / p_fav
ev_unf = (p_high * (1 - fav_h) * win + (1 - p_high) * (1 - fav_l) * loss) / (1 - p_fav)
show("EV(launch | favorable)", f"{ev_fav} = {float(ev_fav):.2f}")
show("EV(launch | unfavorable)", f"{ev_unf} = {float(ev_unf):.2f}")
ev_study = p_fav * max(0, ev_fav) + (1 - p_fav) * max(0, ev_unf)
show("EV with study", ev_study)
show("EVSI", ev_study - ev_now)
# Study that is right 90% of the time in both states.
g = F(9, 10)
evs90 = max(0, p_high * g * win + (1 - p_high) * (1 - g) * loss) + max(0, p_high * (1 - g) * win + (1 - p_high) * g * loss)
show("EV with a 90% study", evs90)
show("EVSI of a 90% study", evs90 - ev_now)


def evpi(p):
    return 400 * p - max(0, 500 * p - 100)


def evsi(p, h=0.8, l=0.2):
    fav = max(0, 400 * h * p - 100 * l * (1 - p))
    unf = max(0, 400 * (1 - h) * p - 100 * (1 - l) * (1 - p))
    return fav + unf - max(0, 500 * p - 100)


with open("value_of_information.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["p", "Perfect information", "The market study"])
    for i in range(0, 101):
        p = i / 100
        w.writerow([f"{p:.2f}", f"{evpi(p):.1f}", f"{evsi(p):.1f}"])
show("max EVPI over p (at p=0.2)", evpi(0.2))
peak = max(range(101), key=lambda i: evsi(i / 100))
show("max EVSI over p", f"{evsi(peak / 100):.1f} at p = {peak / 100}")
# Where the study stops being worth anything: favorable must flip to launch, unfavorable to not.
# fav launches iff 320p > 20(1-p) iff p > 1/17; unfav launches iff 80p > 80(1-p) iff p > 1/2.
show("study has value for p in", f"({F(1, 17)} = {1 / 17:.4f}, {F(1, 2)})")
show("EVSI at p = 0.2", f"{evsi(0.2):.1f}")

# ---------------------------------------------------------------- exercises
print("== Exercise answers not printed above")
show("three suppliers, P(at least one delivers)", 1 - F(1, 10) ** 3)
mu220, sd220 = 220 * 0.9, math.sqrt(220 * 0.9 * 0.1)
show("220 sold: mean, SD, z", f"{mu220:.1f}, {sd220:.4f}, {(seats + 0.5 - mu220) / sd220:.4f}")
show("220 sold: normal P(overbooked)", f"{1 - phi((seats + 0.5 - mu220) / sd220):.4f}")
show("400 coin tosses: normal P(at least 220 heads)", f"{1 - phi((219.5 - 200) / 10):.4f}")
show("400 coin tosses: exact P(at least 220 heads)", f"{sum(math.comb(400, k) for k in range(220, 401)) / 2**400:.4f}")
show("Chebyshev n for eps=0.1, 5%: smallest integer", math.ceil(F(35, 12) / (F(5, 100) * F(1, 100))))
