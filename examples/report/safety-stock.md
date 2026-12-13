---
title: How much soup to keep on hand
subtitle: Safety stock under a naive and a seasonal forecast, on simulated data
author: Amatl example
date: December 2026
kind: report
theme: executive
page: letter
bibliography: refs.bib
---

# Summary {#sec:summary -}

::: insight {title="Recommendation"}
Pilot a seasonal forecast for canned soup at the distribution center through one winter, at the current 98% service target. In our simulation it cut safety stock by about a third at the same fill rate. Decide on other product families after the pilot, not before.
:::

The chain in this report is fictional. Its demand is simulated, and its costs and service target are assumptions we chose (see [@app:methods]). The question is real and common: how much extra stock to hold so that the warehouse does not run out when demand comes in above forecast.

Safety stock exists to absorb forecast error, so a better forecast should need less of it. We compared the current method, which assumes next week will look like last week, with a seasonal method that starts from the same weeks last year. We ran both on 1,000 simulated four-year histories and scored each on its final year, which neither method saw in advance:

- In those held-out years, the seasonal forecast cut the error in the three-week demand that each order has to cover by a median of 34%. In 90% of histories the cut was between 12% and 50%.
- At the 98% target, safety stock fell by a median of 232 cases (90% interval 112 to 339), about \$5,600 of stock at cost. The median buffer went from 679 cases to 446.
- Yearly holding cost plus lost margin fell by a median of about \$1,600. In 90% of years the result ranged from a loss of about \$600 to a saving of about \$4,600, and the seasonal method was cheaper in 894 of the 1,000 years.
- The share of demand filled from stock was about the same: a median of 99.8% under the naive forecast and 99.9% under the seasonal one. Within the same year the change ran from 0.54 points worse to 0.78 points better in 90% of histories.

The saving for one product family is modest, and in about one year in ten the seasonal method costs more. The case for a pilot rests on how consistently it wins in the simulation and on the stock it frees. [@sec:risks] lists what could make the real result smaller.

# The decision {#sec:decision}

The chain runs one distribution center that supplies its stores. Each Monday a planner orders canned soup from the supplier, and the order arrives two weeks later. Because the next order lands a week after that, each order has to cover three weeks of demand. If demand in those weeks runs above the forecast by more than the buffer, the center runs out and we assume the sale is lost. If demand runs below, cases sit in the warehouse and cost money to hold.

Safety stock is the buffer added on top of the forecast. Its size depends on two things: how wrong the forecast tends to be, and how often the business is willing to run short. Leadership sets the second, as a service target: today, enough stock to cover demand in 98% of order cycles. This report is mostly about the first.

Today the planner forecasts each of the next three weeks as equal to last week's store orders. That is quick and easy to explain, and it lags the season by design: it keeps forecasting winter volumes into spring and summer volumes into fall.

Both methods in this report forecast from store orders, including orders the center could not fill. If the center records only what it shipped, weeks with a shortage would understate demand, and both forecasts would need a correction we have not modeled.

# The data {#sec:data}

We simulated four years of weekly store orders at the distribution center, starting the week of January 2, 2023. Demand peaks in mid January at about 30% above its trend level and bottoms out in July. The trend adds 3% of the starting level each year, and each week carries random noise of about 8% around the seasonal level. [@fig:history] shows one simulated history. Its first 52 weeks total 52,808 cases and its last 52 weeks total 57,819, and single weeks range from 598 to 1,731 cases.

::: chart {#fig:history type=line data=demand.csv x=week y=Cases y-label="Cases per week" height=short}
Simulated weekly demand for canned soup over four years. The winter peak and summer trough repeat each year.
:::

The first year serves only as history for the seasonal forecast. Forecasts made from late February 2024 to mid October 2025 set the safety stock. The last 52 weeks, starting December 29, 2025, are the test year.

# Two forecasts {#sec:forecasts}

The **naive** forecast sets every one of the next three weeks equal to the most recent week [@hyndman2021, ch. 5].

The **seasonal** forecast takes the average of the same three weeks one year earlier, centered on the target week, and scales it by how the last eight weeks compare with the same eight weeks a year before. The scaling picks up growth and any shift in level since last year. The exact formula is in [@app:methods]. A standard exponential smoothing model with a seasonal term would be a reasonable alternative [@hyndman2021, ch. 8]; we used the simpler rule because a planner can check it by hand.

[@fig:forecasts] plots each method's forecast for a week, made two weeks ahead when the order went in, against what happened in the test year. The naive line trails demand by three weeks, which matters most on the steep slopes in spring and fall.

::: chart {#fig:forecasts type=line data=forecasts.csv x=week y=Naive,Seasonal,Actual y-label="Cases per week" y-min=500 height=short}
Actual demand in the test year and the forecast for each week made when its order was placed. The naive forecast trails the season.
:::

What matters for safety stock is the error in the three-week total, since that is what one order covers. [@tbl:accuracy] reports the root mean squared error (RMSE), the mean absolute error (MAE) and the mean error of that total [@hyndman2006]. The calibration RMSE is the figure that sets safety stock below.

::: table {#tbl:accuracy src=accuracy.csv}
Error in the three-week demand total, in cases, for the illustrative simulated history. Calibration covers 86 forecasts made from February 2024 to October 2025; the test covers 50 forecasts made in the test year. A positive mean error means the forecast ran low.
:::

In this history the seasonal forecast cut the calibration RMSE from 351 to 242 cases, or 31%, and the test-year RMSE from 376 to 254. That is one draw. Across all 1,000 histories, the median calibration RMSE fell from 331 to 217 cases.

# From forecast error to stock {#sec:policy}

We used a standard weekly order-up-to policy [@silver2017]. Each Monday the planner raises the stock on hand plus stock on order to a target level $S_t$, made up of the forecast for the next three weeks plus safety stock:

$$
S_t = \sum_{k=0}^{2} \hat{d}_{t+k} + z\,\sigma_3
$$ {#eq:target}

Here $\hat{d}_{t+k}$ is the forecast for week $t+k$, $\sigma_3$ is the RMSE of the three-week total from the calibration period, and $z$ is the normal quantile for the service target (2.05 for 98%). Because safety stock is $z\,\sigma_3$, a forecast with 31% less calibration error gets 31% less safety stock at the same target.

To compare methods in money, we scored each test year by its holding cost plus the margin lost on demand that could not be filled:

$$
C = h \sum_t I_t + p \sum_t L_t
$$ {#eq:cost}

$I_t$ is stock left at the end of week $t$ and $L_t$ is demand that went unmet. We assumed a holding cost $h$ of \$0.12 per case per week (a \$24 case at 26% a year) and a lost margin $p$ of \$7 per case. Both are assumptions, not estimates. Charging holding cost on end-of-week stock understates the absolute cost, but it does so for both methods alike.

[@fig:process] shows where each input enters the weekly decision.

::: diagram {#fig:process direction=right caption="The weekly ordering decision. Past forecast errors set the safety stock and the service target scales it. The costs inform the target, which leadership sets. Each order brings stock on hand plus stock on order up to the order-up-to level."}
"Order history" -> "Weekly forecasts"
"Order history" -> "Forecast error": "calibration"
"Holding and lost-sale costs" -> "Service target"
"Weekly forecasts" -> "Three-week total"
"Forecast error" -> "Safety stock": "RMSE"
"Service target" -> "Safety stock": "z"
"Three-week total" -> "Order-up-to level"
"Safety stock" -> "Order-up-to level"
"Order-up-to level" -> "Monday order"
:::

# Results {#sec:results}

## One test year

[@tbl:outcomes] runs both methods through the test year of the illustrative history at four service targets. At every target the seasonal method holds less safety stock and pays less to hold it.

::: table {#tbl:outcomes src=outcomes.csv}
Outcomes in the test year of the illustrative history. Safety stock and average end-of-week stock are in cases. Fill rate is the share of demand served from stock. Costs are for the year, each rounded on its own.
:::

At the 98% target, though, the seasonal method cost \$160 more in this year. It saved \$1,116 in holding cost, but its lost margin was \$1,277 higher, mostly from 212 cases short in March against 30 for the naive plan. Across the simulation the seasonal method cost more in about one year in ten, and this history happened to draw one of those years.

[@fig:stock] shows where the stock sits. The naive plan carries more stock from February through August, partly because its safety stock is larger and partly because it keeps forecasting winter demand into spring (894 cases on average at the end of a February week, against 300 for the seasonal plan). In October and November, when demand climbs, it runs leaner than the seasonal plan despite its larger buffer (539 against 814 in October, 426 against 597 in November).

::: chart {#fig:stock type=bar data=stock_by_month.csv x=Month y=Naive,Seasonal y-label="Average end-of-week stock (cases)"}
Average stock at the end of each week, by month, at the 98% target in the test year of the illustrative history.
:::

## A thousand test years

To see past the luck of one year, we repeated the whole exercise on all 1,000 histories, each with its own calibration and test year. [@fig:saving] shows the yearly saving from the seasonal method at each target. Each comparison is paired: both methods face the same demand in the same simulated year.

::: chart {#fig:saving type=dot data=saving_by_target.csv x=Target y=Saving low=Low high=High hline="0: no saving" x-label="Yearly saving, thousands of dollars" y-label="Service target" height=short}
Yearly holding cost plus lost margin, naive minus seasonal. Dots are medians over 1,000 simulated years; lines span the middle 90% of years.
:::

At the 98% target the median saving was about \$1,600 a year, and the seasonal method was cheaper in 894 of 1,000 years. The interval crosses zero: a loss in some years is a normal outcome of the policy, not a fluke. Average stock fell by a median of 229 cases (90% interval 96 to 336).

Shortages fall in different months under the two plans. The naive plan ran short most often as demand climbed: in 8% of December weeks and 8% of November weeks. The seasonal plan ran short most often at the peak, in 6% of January and February weeks. Week-to-week noise grows with volume while the buffer stays fixed, so a buffer that scales with the season is a natural next refinement.

Neither plan quite met its nominal target. At 98%, the naive plan had no shortage in 97.3% of test weeks and the seasonal plan in 97.2%. The buffer rests on an error estimated from fewer than two years of forecasts, and the normal curve is only an approximation. A real rollout should check the achieved rate and adjust $z$.

::: note {title="Stock freed is not a second saving"}
The lower average stock (229 cases, about \$5,500 at cost) is cash that would no longer sit in the warehouse. We did not simulate the changeover itself. The yearly cost of holding that stock is already part of the yearly saving, so the two figures should not be added.
:::

# Choosing the service target {#sec:target}

With our cost assumptions, a lost case costs about 58 times as much as holding a case for a week. The single-period rule for this trade-off (the newsvendor critical ratio) says to stock until the chance of running short equals $h/(p+h)$, which here implies a target of about 98.3% [@silver2017]. For a policy that repeats every week it is a rough guide, so we also checked the targets directly.

[@fig:cost] shows the simulated yearly cost at each target. For both methods the median cost falls as the target rises to 98%, and 98% and 99% cost about the same. Under the seasonal method, moving from 98% to 99% changed the average yearly cost by \$9, with a simulation uncertainty of \$12 lower to \$31 higher, and 99% was cheaper in 554 of the 1,000 years. The ordering between 98% and 99% is not a finding. We see no reason in these numbers to change the current 98% target during the pilot.

::: chart {#fig:cost type=dot data=cost_by_target.csv x=Target y=Median series=Method low=Low high=High x-label="Yearly cost, thousands of dollars" y-label="Service target"}
Yearly holding cost plus lost margin by service target. Dots are medians over 1,000 simulated years; lines span the middle 90%. The two methods were run on the same simulated years, so the paired comparison in [@fig:saving] is the fairer test of the difference.
:::

The comparison between forecasts depends on the lost-margin assumption. Keeping the same orders and repricing each lost case, the seasonal method was cheaper in 979 of 1,000 years at \$3.50 a case and in 774 at \$14. At the \$7 assumption it was cheaper in at least 874 of 1,000 years at every target we tried.

# Risks {#sec:risks}

::: warning {title="The simulation knows the answer"}
The simulated demand follows a smooth, repeating season by construction, which is exactly the pattern the seasonal method assumes. Real demand also has promotions, holidays that move, cold snaps and supply problems. Expect the real gain to be smaller than the simulated one, and measure it before relying on it.
:::

Other things that could make the result smaller or wrong:

- **Shipments in place of orders.** If the center records only what it shipped, shortages hide demand and both forecasts will run low after a stockout.
- **New or changed items.** The seasonal method needs 60 weeks of history to make a forecast, and close to three years to calibrate safety stock the way we did here. Items without that history should stay on the naive forecast.
- **A shift in the season.** If last winter was unusually cold, the seasonal method will carry that into this winter's forecast. The eight-week scaling corrects the level, not the shape.
- **Errors that are not normal.** A long tail of large misses would push the achieved service rate further below the target.

# Next steps {#sec:next}

1. Order canned soup from the seasonal plan for one winter, and keep computing the naive forecast alongside it so the two can be compared on the same weeks.
2. Track three numbers weekly: the error of the three-week total for both forecasts, the share of weeks without a shortage, and end-of-week stock.
3. Before the pilot starts, agree on the error reduction and the service rate that would justify extending the method. One winter is only about 20 weeks, and successive three-week windows share two weeks of demand, so the threshold should allow for noise. The simulated range of 12% to 50% is a guide to what to expect.

:::: appendix
# Methods {#app:methods}

## Simulated demand

Each simulated year is 52 weeks, so the test year runs from December 29, 2025 to December 27, 2026. Weekly demand in week $t$, counting from the week of January 2, 2023, is

$$
d_t = \operatorname{round}\!\left( 1000 \left(1 + 0.03\,\frac{t-1}{52}\right) \left(1 + 0.30 \cos\frac{2\pi (t-3)}{52}\right) e^{\varepsilon_t} \right), \quad \varepsilon_t \sim \mathcal{N}(0,\, 0.08^2).
$$ {#eq:demand}

The seasonal forecast made at the start of week $t$ for week $u = t + k$ is

$$
\hat{d}_{u} = \frac{d_{u-53} + d_{u-52} + d_{u-51}}{3} \times \frac{\sum_{j=1}^{8} d_{t-j}}{\sum_{j=53}^{60} d_{t-j}}.
$$ {#eq:seasonal}

## Inventory policy

Each week the planner orders the amount, if positive, that brings stock on hand plus stock on order up to $S_t$ from [@eq:target]. The order arrives at the start of week $t + 2$. Demand that stock cannot meet is lost, not back-ordered. The policy starts eight weeks before the test year so that the year opens with a normal flow of orders; only the 52 test weeks are scored. The calibration windows end before the first of those warm-up orders, so no order uses demand from its own future.

## Replication

The script `make_data.py` draws 1,000 seeds from a fixed master seed. The first seed produces the illustrative history used in [@fig:history], [@fig:forecasts], [@fig:stock], [@tbl:accuracy] and [@tbl:outcomes]. All 1,000 seeds feed [@fig:saving] and [@fig:cost]. We report medians and the 5th and 95th percentiles across seeds, interpolating between neighboring values. These intervals describe how much one year's outcome can vary under the model; they say nothing about whether the model matches the real chain.

::: table {#tbl:params}
| Setting | Value |
|---|---:|
| Weeks simulated | 208 |
| Starting level | 1,000 cases a week |
| Trend | 3% of starting level a year |
| Seasonal swing | 30% of level |
| Weekly noise | 8% (log scale) |
| Lead time | 2 weeks |
| Case cost | \$24 |
| Holding rate | 26% a year |
| Lost margin | \$7 a case |
| Simulated histories | 1,000 |

Settings used by `make_data.py`. All are assumptions chosen for illustration.
:::

To rebuild the data and print the numbers quoted in this report, run `python3 make_data.py` in this folder. It uses only the Python standard library. Figures quoted as "about" are rounded from its output.
::::
