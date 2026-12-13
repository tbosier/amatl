"""Make the data behind paper.md and print every number the paper quotes.

Two kinds of numbers come out of this script. Bounds and binomial tail
probabilities are computed from formulas, with no randomness. The failure
rates for the uniform and Beta(2, 5) distributions are simulated with a fixed
seed. Nothing here is a real experiment.

Run from this folder:
    uv run --with numpy --with scipy python make_data.py
"""

import csv
import math
from fractions import Fraction
from statistics import NormalDist

import numpy as np
from scipy.stats import binom

SEED = 20261212
rng = np.random.default_rng(SEED)


# Sample sizes from the three rules, for a mean of variables in [0, 1].
def n_chebyshev(eps, delta):
    return math.ceil(1 / (4 * eps**2 * delta))


def n_hoeffding(eps, delta):
    return math.ceil(math.log(2 / delta) / (2 * eps**2))


def n_normal(eps, delta):
    z = NormalDist().inv_cdf(1 - delta / 2)
    return math.ceil(z**2 / (4 * eps**2))


def bernoulli_failure(ns, eps):
    """P(|mean - 1/2| >= eps) for n fair coin flips, from the binomial cdf.

    |S - n/2| >= n eps  is  S <= n(1 - 2 eps)/2  or  n - S <= n(1 - 2 eps)/2,
    two disjoint events of equal probability. The cut is an exact floor.
    """
    e = Fraction(eps).limit_denominator(10**6)
    ns = np.asarray(ns)
    ks = np.array([math.floor(Fraction(int(n)) * (1 - 2 * e) / 2) for n in ns])
    return np.minimum(1.0, 2 * binom.cdf(ks, ns, 0.5))


def n_bernoulli(eps, delta):
    """Smallest n with failure <= delta at every m from n up to the Hoeffding n.

    Past the Hoeffding n the Hoeffding bound already keeps failure below delta,
    so this n works for every larger sample too.
    """
    top = n_hoeffding(eps, delta)
    ms = np.arange(1, top + 1)
    bad = np.nonzero(bernoulli_failure(ms, eps) > delta)[0]
    return 1 if len(bad) == 0 else int(ms[bad[-1]]) + 1


def simulate_failure(draw, mu, n, eps, reps, chunk=2000):
    fails = 0
    done = 0
    while done < reps:
        r = min(chunk, reps - done)
        means = draw((r, n)).mean(axis=1)
        fails += int(np.count_nonzero(np.abs(means - mu) >= eps))
        done += r
    return fails


uniform = lambda size: rng.random(size)
beta25 = lambda size: rng.beta(2.0, 5.0, size)
MU_UNIFORM = 0.5
MU_BETA = 2 / 7

# Table 1: sample sizes for six (eps, delta) pairs.
print("Table 1: sample sizes, variables in [0, 1]")
with open("sample_sizes.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["ε", "δ", "Chebyshev", "Hoeffding", "Normal approximation", "Fair coin (exact)"])
    for eps in (0.05, 0.01):
        for delta in (0.10, 0.05, 0.01):
            row = [n_chebyshev(eps, delta), n_hoeffding(eps, delta), n_normal(eps, delta), n_bernoulli(eps, delta)]
            w.writerow([eps, delta] + [f"{v:,}" for v in row])
            print(f"  eps={eps} delta={delta}: chebyshev {row[0]}  hoeffding {row[1]}  normal {row[2]}  exact coin {row[3]}"
                  f"  cheb/hoeff {row[0] / row[1]:.2f}  hoeff/exact {row[1] / row[3]:.2f}")

# Ratio of the two rules, ignoring the ceilings: 1 / (2 delta log(2/delta)).
ratio = lambda d: 1 / (2 * d * math.log(2 / d))
for d in (0.10, 0.05, 0.01, 0.001):
    print(f"  ratio chebyshev/hoeffding before rounding, delta={d}: {ratio(d):.2f}")
lo, hi = 0.05, 0.5
for _ in range(200):
    mid = (lo + hi) / 2
    lo, hi = (mid, hi) if ratio(mid) > 1 else (lo, mid)
print(f"  crossover delta where the two rules agree: {lo:.4f}")
print(f"  normal quantile z for delta=0.05: {NormalDist().inv_cdf(0.975):.4f}")

# Figure 1: failure probability against n at eps = 0.05.
EPS = 0.05
REPS = 10_000
ns = list(range(40, 2001, 40))
coin = bernoulli_failure(ns, EPS)
with open("failure.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["n", "Fair coin (exact)", "Uniform (simulated)", "Hoeffding bound", "Chebyshev bound"])
    for n, pc in zip(ns, coin):
        pu = simulate_failure(uniform, MU_UNIFORM, n, EPS, REPS) / REPS
        hoeff = min(1.0, 2 * math.exp(-2 * n * EPS**2))
        cheb = min(1.0, 1 / (4 * n * EPS**2))
        w.writerow([n, f"{pc:.4f}", f"{pu:.4f}", f"{hoeff:.4f}", f"{cheb:.4f}"])
print(f"\nFigure 1: eps={EPS}, n from {ns[0]} to {ns[-1]} by 40, {REPS:,} simulated samples per n for the uniform")
for n in (40, 200, 400, 720, 2000):
    print(f"  n={n}: coin exact {bernoulli_failure([n], EPS)[0]:.4f}"
          f"  hoeffding {min(1, 2 * math.exp(-2 * n * EPS**2)):.4f}  chebyshev {min(1, 1 / (4 * n * EPS**2)):.4f}")

# Figure 2: sample size needed against delta at eps = 0.05.
deltas = [round(0.02 + 0.01 * i, 2) for i in range(29)]
with open("needed.csv", "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["delta", "Chebyshev", "Hoeffding", "Normal approximation", "Fair coin (exact)"])
    for d in deltas:
        w.writerow([d, n_chebyshev(EPS, d), n_hoeffding(EPS, d), n_normal(EPS, d), n_bernoulli(EPS, d)])
first_cheb_wins = next(d for d in deltas if n_chebyshev(EPS, d) < n_hoeffding(EPS, d))
print(f"\nFigure 2: delta from {deltas[0]} to {deltas[-1]} by 0.01")
print(f"  smallest delta on the grid where chebyshev n < hoeffding n: {first_cheb_wins}"
      f" ({n_chebyshev(EPS, first_cheb_wins)} vs {n_hoeffding(EPS, first_cheb_wins)})")
for d in (0.02, 0.30):
    print(f"  delta={d}: chebyshev {n_chebyshev(EPS, d)}  hoeffding {n_hoeffding(EPS, d)}"
          f"  normal {n_normal(EPS, d)}  exact coin {n_bernoulli(EPS, d)}")

# Table 2: failure rates at the three sample sizes for eps = delta = 0.05.
BIG = 100_000
d = 0.05
sizes = [("Normal approximation", n_normal(EPS, d)), ("Hoeffding", n_hoeffding(EPS, d)), ("Chebyshev", n_chebyshev(EPS, d))]
print(f"\nTable 2: eps={EPS}, delta={d}, {BIG:,} simulated samples per cell")
print(f"  variances: coin {0.25}, uniform {1 / 12:.4f}, beta(2,5) {2 * 5 / (7**2 * 8):.4f}")
for name, n in sizes:
    pc = bernoulli_failure([n], EPS)[0]
    fu = simulate_failure(uniform, MU_UNIFORM, n, EPS, BIG)
    fb = simulate_failure(beta25, MU_BETA, n, EPS, BIG)
    print(f"  {name} n={n}: coin exact {pc:.4f}  uniform {fu} of {BIG:,}  beta(2,5) {fb} of {BIG:,}")
# Check the simulator against the exact coin at one n.
n = n_normal(EPS, d)
fcoin = simulate_failure(lambda s: (rng.random(s) < 0.5).astype(float), 0.5, n, EPS, BIG)
print(f"  check: simulated coin at n={n}: {fcoin / BIG:.4f} vs exact {bernoulli_failure([n], EPS)[0]:.4f}")

# Check the binomial cdf route against exact rational sums at two sizes.
from math import comb


def coin_failure_exact(n, eps=Fraction(1, 20)):
    hits = sum(comb(n, s) for s in range(n + 1) if abs(Fraction(s) - Fraction(n, 2)) >= n * eps)
    return Fraction(hits, 2**n)


for n in (385, 401):
    print(f"  check: exact rational sum at n={n}: {float(coin_failure_exact(n)):.6f}"
          f" vs binomial cdf {bernoulli_failure([n], EPS)[0]:.6f}")

# Why the normal rule falls short for the coin at n = 385.
n = n_normal(EPS, d)
k = math.floor(Fraction(n) * Fraction(9, 10) / 2)
half = n / 2 - (k + 0.5)
z_eff = half / math.sqrt(n / 4)
print(f"  n={n}: failure event is S <= {k} or S >= {n - k}; continuity-corrected half width {half}"
      f" is {z_eff:.4f} standard deviations; normal tail 2*Phi(-{z_eff:.4f}) = {2 * NormalDist().cdf(-z_eff):.4f}")
