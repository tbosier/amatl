"""Make the simulated data behind safety-stock.md and print the numbers it quotes.

The grocery chain, its demand and its costs are all made up. Demand for one
product family (canned soup, in cases per week at one distribution center) is
simulated with a fixed seed. Nothing here is real data.

The forecasts read demand, meaning store orders to the distribution center
including orders it could not fill. The report states this assumption.

Run: python3 make_data.py
"""

import csv
import math
import random
import statistics
from datetime import date, timedelta

SEED = 20261212

# Demand model (all simulated).
WEEKS = 208  # four years of weekly history, 2023 to 2026
START = date(2023, 1, 2)  # a Monday
BASE = 1000.0  # cases per week at the start, before seasonality
GROWTH = 0.03  # per year
AMPLITUDE = 0.30  # seasonal swing, as a share of the level
PEAK_WEEK = 3  # winter peak, mid January
NOISE_SD = 0.08  # log-normal week-to-week noise

# Evaluation design.
EVAL = range(157, 209)  # weeks 157 to 208 are the test year (52 weeks)
WARMUP = 8  # the policy starts this many weeks before the test year, in week 149
# Forecasts made in weeks 61 to 146 calibrate safety stock: 86 three-week
# windows, the last ending in week 148, before the first warm-up order.
CAL = range(61, 147)

# Costs (all assumed).
UNIT_COST = 24.0  # dollars per case
HOLD_RATE = 0.26  # per year
HOLD = UNIT_COST * HOLD_RATE / 52  # dollars per case per week held
MARGIN = 7.0  # dollars of lost margin per case short

LEAD = 2  # weeks from order to arrival
COVER = LEAD + 1  # each order protects this many weeks of demand

SERVICE = [0.90, 0.95, 0.98, 0.99]
CHOSEN = 0.98
REPLICATES = 1000
MARGIN_CHECK = [3.5, 14.0]  # reprice lost cases at half and double the margin


def simulate(rng):
    """Weekly demand indexed 1..WEEKS (index 0 unused)."""
    d = [0]
    for t in range(1, WEEKS + 1):
        level = BASE * (1 + GROWTH * (t - 1) / 52)
        season = 1 + AMPLITUDE * math.cos(2 * math.pi * (t - PEAK_WEEK) / 52)
        d.append(round(level * season * math.exp(rng.gauss(0, NOISE_SD))))
    return d


# A forecast made at the start of week t (demand known through week t - 1)
# for week t + k, k = 0, 1, 2.


def naive(d, t, k=0):
    """Every future week equals last week."""
    return d[t - 1]


def seasonal(d, t, k=0):
    """The same three weeks last year, scaled by how the last eight weeks compare to a year earlier."""
    u = t + k
    last_year = (d[u - 53] + d[u - 52] + d[u - 51]) / 3
    ratio = sum(d[t - 8 : t]) / sum(d[t - 60 : t - 52])
    return last_year * ratio


def cover_forecast(d, f, t):
    return sum(f(d, t, k) for k in range(COVER))


def cover_actual(d, t):
    return sum(d[t + k] for k in range(COVER))


METHODS = {"Naive": naive, "Seasonal": seasonal}


def errors(d, f, weeks):
    """One-week-ahead errors, actual minus forecast."""
    return [d[t] - f(d, t) for t in weeks]


def cover_errors(d, f, weeks):
    """Errors of the three-week total that one order has to cover."""
    return [cover_actual(d, t) - cover_forecast(d, f, t) for t in weeks if t + COVER - 1 <= WEEKS]


def rmse(e):
    return math.sqrt(sum(x * x for x in e) / len(e))


def mae(e):
    return sum(abs(x) for x in e) / len(e)


def run_inventory(d, f, sigma, service):
    """Weekly order-up-to policy with lost sales.

    At the start of week t the planner orders up to S = (forecast of weeks t to
    t + LEAD) + safety stock, counting stock on hand and on order. The order
    arrives at the start of week t + LEAD. Unmet demand is lost.

    The policy starts running WARMUP weeks before the test year so the test year
    opens with a normal pipeline; only test-year weeks are scored.
    """
    z = statistics.NormalDist().inv_cdf(service)
    ss = z * sigma
    start = EVAL[0] - WARMUP
    on_hand = cover_forecast(d, f, start) + ss
    pipeline = {}
    held = lost = 0.0
    stockout_weeks = 0
    rows = []
    for t in range(start, EVAL[-1] + 1):
        on_hand += pipeline.pop(t, 0.0)
        position = on_hand + sum(pipeline.values())
        target = cover_forecast(d, f, t) + ss
        order = max(0.0, target - position)
        if order > 0:
            pipeline[t + LEAD] = pipeline.get(t + LEAD, 0.0) + order
        sales = min(d[t], on_hand)
        short = d[t] - sales
        on_hand -= sales
        if t < EVAL[0]:
            continue
        held += on_hand
        lost += short
        stockout_weeks += short > 0
        rows.append((t, short, on_hand))
    assert CAL[-1] + COVER - 1 < start, "calibration must end before the first warm-up order"
    demand = sum(d[t] for t in EVAL)
    return {
        "ss": ss,
        "held": held,
        "lost": lost,
        "fill": 1 - lost / demand,
        "stockout_weeks": stockout_weeks,
        "avg_inv": held / len(EVAL),
        "hold_cost": HOLD * held,
        "lost_cost": MARGIN * lost,
        "cost": HOLD * held + MARGIN * lost,
        "rows": rows,
    }


def evaluate(d):
    out = {}
    for name, f in METHODS.items():
        sigma = rmse(cover_errors(d, f, CAL))
        out[name] = {"sigma": sigma, "runs": {s: run_inventory(d, f, sigma, s) for s in SERVICE}}
    return out


def pct(xs, q):
    """Quantile with linear interpolation between order statistics."""
    xs = sorted(xs)
    pos = q * (len(xs) - 1)
    lo = math.floor(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (pos - lo) * (xs[hi] - xs[lo])


def week_date(t):
    return START + timedelta(weeks=t - 1)


def money(x):
    return f"${x:,.0f}"


def main():
    master = random.Random(SEED)
    seeds = [master.randrange(2**32) for _ in range(REPLICATES)]

    # The illustrative path is replicate 0.
    d = simulate(random.Random(seeds[0]))
    res = evaluate(d)

    print(f"Holding cost per case-week: ${HOLD:.4f}  (= {UNIT_COST} x {HOLD_RATE} / 52)")
    print(f"Critical ratio p/(p+h): {MARGIN / (MARGIN + HOLD):.4f}")
    print()

    # History chart.
    with open("demand.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["week", "Cases"])
        for t in range(1, WEEKS + 1):
            w.writerow([week_date(t).isoformat(), d[t]])
    yearly = [sum(d[1 + 52 * k : 53 + 52 * k]) for k in range(4)]
    print("Illustrative path, total cases by year:", yearly)
    print(f"  weekly min {min(d[1:])}, max {max(d[1:])}")
    test = [d[t] for t in EVAL]
    print(f"  test year: total {sum(test):,}, weekly mean {statistics.mean(test):.0f}, min {min(test)}, max {max(test)}")
    print()

    # Forecasts in the test year.
    with open("forecasts.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["week", "Actual", "Naive", "Seasonal"])
        for t in EVAL:
            # The forecast for week t made at order time, LEAD weeks earlier.
            w.writerow([week_date(t).isoformat(), d[t], round(naive(d, t - LEAD, LEAD)), round(seasonal(d, t - LEAD, LEAD))])
    print(f"Test year runs {week_date(EVAL[0])} to {week_date(EVAL[-1])}; calibration runs {week_date(CAL[0])} to {week_date(CAL[-1])}")

    # Accuracy table.
    with open("accuracy.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["Method", "Calibration RMSE", "Test RMSE", "Test MAE", "Test mean error"])
        for name, f in METHODS.items():
            c = cover_errors(d, f, CAL)
            e = cover_errors(d, f, EVAL)
            row = [name, f"{rmse(c):.0f}", f"{rmse(e):.0f}", f"{mae(e):.0f}", f"{statistics.mean(e):+.0f}"]
            w.writerow(row)
            print("Accuracy (three-week totals, cases)", row, f"windows: cal {len(c)}, test {len(e)}")
    sn, ss_ = res["Naive"]["sigma"], res["Seasonal"]["sigma"]
    print(f"Calibration RMSE ratio seasonal/naive: {ss_ / sn:.3f} (reduction {100 * (1 - ss_ / sn):.1f}%)")
    print()

    # Inventory outcomes at each service target, illustrative path.
    with open("outcomes.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["Target", "Method", "Safety stock", "Average stock", "Fill rate", "Weeks short", "Holding cost", "Lost margin", "Total cost"])
        for s in SERVICE:
            for name in METHODS:
                r = res[name]["runs"][s]
                row = [f"{100 * s:.0f}%", name, f"{r['ss']:.0f}", f"{r['avg_inv']:.0f}", f"{100 * r['fill']:.1f}%", r["stockout_weeks"], money(r["hold_cost"]), money(r["lost_cost"]), money(r["cost"])]
                w.writerow(row)
                print("Outcome", row, f"lost cases {r['lost']:.0f}")
    a, b = res["Naive"]["runs"][CHOSEN], res["Seasonal"]["runs"][CHOSEN]
    print(f"At {CHOSEN:.0%}, seasonal minus naive: holding {money(b['hold_cost'] - a['hold_cost'])}, lost margin {money(b['lost_cost'] - a['lost_cost'])}, total {money(b['cost'] - a['cost'])}; safety stock {b['ss'] - a['ss']:.0f} cases ({100 * (b['ss'] / a['ss'] - 1):.1f}%)")
    print()

    # Stock and shortfall by month at the chosen target, illustrative path.
    months = {}
    for name in METHODS:
        for t, short, stock in res[name]["runs"][CHOSEN]["rows"]:
            m = (week_date(t) + timedelta(days=3)).strftime("%b")  # month of the week's Thursday
            months.setdefault(m, {n: [] for n in METHODS} | {n + " short": 0.0 for n in METHODS})
            months[m][name].append(stock)
            months[m][name + " short"] += short
    with open("stock_by_month.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["Month", "Naive", "Seasonal"])
        for m, v in months.items():
            w.writerow([m, round(statistics.mean(v["Naive"])), round(statistics.mean(v["Seasonal"]))])
            print(f"At {CHOSEN:.0%}, {m} ({len(v['Naive'])} weeks): mean end-of-week stock naive {statistics.mean(v['Naive']):.0f}, seasonal {statistics.mean(v['Seasonal']):.0f}; short naive {v['Naive short']:.0f}, seasonal {v['Seasonal short']:.0f}")
    print()

    # Replicates: the same demand model, 1,000 different random draws.
    cost = {(n, s): [] for n in METHODS for s in SERVICE}
    fill = {(n, s): [] for n in METHODS for s in SERVICE}
    sigma = {n: [] for n in METHODS}
    saving = {s: [] for s in SERVICE}
    ss_cases = {n: [] for n in METHODS}
    avg_stock = {n: [] for n in METHODS}
    ss_cut = []
    stock_cut = []
    seasonal_wins = {s: 0 for s in SERVICE}
    test_ratio = []
    covered = {n: [0, 0] for n in METHODS}  # weeks with no shortage, weeks
    fill_change = []
    reprice_wins = {m: 0 for m in MARGIN_CHECK}
    s99_minus_98 = []
    month_short = {n: {} for n in METHODS}
    best = {n: {s: 0 for s in SERVICE} for n in METHODS}
    for sd in seeds:
        dd = simulate(random.Random(sd))
        r = evaluate(dd)
        test_ratio.append(rmse(cover_errors(dd, seasonal, EVAL)) / rmse(cover_errors(dd, naive, EVAL)))
        for n in METHODS:
            run = r[n]["runs"][CHOSEN]
            covered[n][0] += len(EVAL) - run["stockout_weeks"]
            covered[n][1] += len(EVAL)
            for t, short, _ in run["rows"]:
                m = (week_date(t) + timedelta(days=3)).strftime("%b")
                c = month_short[n].setdefault(m, [0, 0])
                c[0] += short > 0
                c[1] += 1
        a, b = r["Naive"]["runs"][CHOSEN], r["Seasonal"]["runs"][CHOSEN]
        fill_change.append(100 * (b["fill"] - a["fill"]))
        for m in MARGIN_CHECK:
            reprice_wins[m] += (HOLD * a["held"] + m * a["lost"]) > (HOLD * b["held"] + m * b["lost"])
        s99_minus_98.append(r["Seasonal"]["runs"][0.99]["cost"] - r["Seasonal"]["runs"][0.98]["cost"])
        for n in METHODS:
            sigma[n].append(r[n]["sigma"])
            costs = {s: r[n]["runs"][s]["cost"] for s in SERVICE}
            best[n][min(costs, key=costs.get)] += 1
            for s in SERVICE:
                cost[(n, s)].append(costs[s])
                fill[(n, s)].append(r[n]["runs"][s]["fill"])
        for n in METHODS:
            ss_cases[n].append(r[n]["runs"][CHOSEN]["ss"])
            avg_stock[n].append(r[n]["runs"][CHOSEN]["avg_inv"])
        ss_cut.append(r["Naive"]["runs"][CHOSEN]["ss"] - r["Seasonal"]["runs"][CHOSEN]["ss"])
        stock_cut.append(r["Naive"]["runs"][CHOSEN]["avg_inv"] - r["Seasonal"]["runs"][CHOSEN]["avg_inv"])
        for s in SERVICE:
            diff = r["Naive"]["runs"][s]["cost"] - r["Seasonal"]["runs"][s]["cost"]
            saving[s].append(diff)
            seasonal_wins[s] += diff > 0

    print(f"Replicates: {REPLICATES}")
    for n in METHODS:
        print(f"  {n} calibration RMSE: median {pct(sigma[n], 0.5):.0f}, 90% range {pct(sigma[n], 0.05):.0f} to {pct(sigma[n], 0.95):.0f}")
    ratio = [b / a for a, b in zip(sigma["Naive"], sigma["Seasonal"])]
    print(f"  RMSE reduction: median {100 * (1 - pct(ratio, 0.5)):.0f}%, 90% range {100 * (1 - pct(ratio, 0.95)):.0f}% to {100 * (1 - pct(ratio, 0.05)):.0f}%")
    with open("cost_by_target.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["Target", "Method", "Median", "Low", "High"])
        for s in SERVICE:
            for n in METHODS:
                xs = [x / 1000 for x in cost[(n, s)]]
                w.writerow([f"{100 * s:.0f}%", n, f"{pct(xs, 0.5):.2f}", f"{pct(xs, 0.05):.2f}", f"{pct(xs, 0.95):.2f}"])
    for s in SERVICE:
        for n in METHODS:
            xs = cost[(n, s)]
            fs = fill[(n, s)]
            print(f"  {s:.0%} {n}: annual cost median {money(pct(xs, 0.5))}, 90% range {money(pct(xs, 0.05))} to {money(pct(xs, 0.95))}; fill median {100 * pct(fs, 0.5):.1f}% (90% range {100 * pct(fs, 0.05):.1f}% to {100 * pct(fs, 0.95):.1f}%)")
        print(f"  {s:.0%} saving naive minus seasonal: median {money(pct(saving[s], 0.5))} (exact {pct(saving[s], 0.5):.2f}, mean {statistics.mean(saving[s]):.2f}), 90% range {money(pct(saving[s], 0.05))} to {money(pct(saving[s], 0.95))}; seasonal cheaper in {seasonal_wins[s]} of {REPLICATES}")
    for n in METHODS:
        print(f"  {n}: cheapest target count {best[n]}")
    with open("saving_by_target.csv", "w", newline="") as fh:
        w = csv.writer(fh)
        w.writerow(["Target", "Saving", "Low", "High"])
        for s in SERVICE:
            xs = [x / 1000 for x in saving[s]]
            w.writerow([f"{100 * s:.0f}%", f"{pct(xs, 0.5):.2f}", f"{pct(xs, 0.05):.2f}", f"{pct(xs, 0.95):.2f}"])
    print(f"  At {CHOSEN:.0%}:")
    for n in METHODS:
        print(f"    {n} safety stock median {pct(ss_cases[n], 0.5):.0f} cases (90% range {pct(ss_cases[n], 0.05):.0f} to {pct(ss_cases[n], 0.95):.0f}); average stock median {pct(avg_stock[n], 0.5):.0f} (90% range {pct(avg_stock[n], 0.05):.0f} to {pct(avg_stock[n], 0.95):.0f})")
    print(f"    safety stock cut median {pct(ss_cut, 0.5):.0f} cases (90% range {pct(ss_cut, 0.05):.0f} to {pct(ss_cut, 0.95):.0f}), worth {money(UNIT_COST * pct(ss_cut, 0.5))} at cost (90% range {money(UNIT_COST * pct(ss_cut, 0.05))} to {money(UNIT_COST * pct(ss_cut, 0.95))})")
    print(f"    held-out (test year) three-week RMSE reduction: median {100 * (1 - pct(test_ratio, 0.5)):.0f}%, 90% range {100 * (1 - pct(test_ratio, 0.95)):.0f}% to {100 * (1 - pct(test_ratio, 0.05)):.0f}%")
    for n in METHODS:
        print(f"    {n}: weeks with no shortage {covered[n][0]} of {covered[n][1]} = {100 * covered[n][0] / covered[n][1]:.1f}%")
    print(f"    paired fill change, seasonal minus naive, points: median {pct(fill_change, 0.5):+.2f}, 90% range {pct(fill_change, 0.05):+.2f} to {pct(fill_change, 0.95):+.2f}; higher in {sum(x > 0 for x in fill_change)}, lower in {sum(x < 0 for x in fill_change)}, equal in {sum(x == 0 for x in fill_change)}")
    for m in MARGIN_CHECK:
        print(f"    repriced at ${m:.2f} a lost case (same orders): seasonal cheaper in {reprice_wins[m]} of {REPLICATES}")
    sd99 = statistics.stdev(s99_minus_98) / math.sqrt(REPLICATES)
    print(f"    seasonal 99% minus 98% yearly cost: mean {statistics.mean(s99_minus_98):+.0f} (Monte Carlo 95% interval {statistics.mean(s99_minus_98) - 1.96 * sd99:+.0f} to {statistics.mean(s99_minus_98) + 1.96 * sd99:+.0f}); 99% cheaper in {sum(x < 0 for x in s99_minus_98)} of {REPLICATES}")
    for m in month_short["Naive"]:
        nv, se = month_short["Naive"][m], month_short["Seasonal"][m]
        print(f"    share of weeks short in {m}: naive {100 * nv[0] / nv[1]:.1f}%, seasonal {100 * se[0] / se[1]:.1f}%")
    print(f"    average stock cut median {pct(stock_cut, 0.5):.0f} cases (90% range {pct(stock_cut, 0.05):.0f} to {pct(stock_cut, 0.95):.0f}), worth {money(UNIT_COST * pct(stock_cut, 0.5))} at cost")


if __name__ == "__main__":
    main()
