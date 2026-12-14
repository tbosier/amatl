---
title: Did the new checkout help?
subtitle: Reading a two-week A/B test with a Beta–Binomial model
author: Amatl example
date: December 2026
kind: deck
bibliography: refs.bib
---

# The question {layout=statement}

Is checkout B worth shipping, and how sure are we?

::: notes
The data in this talk is simulated. make_data.py writes it with a fixed seed and prints every number on these slides.
:::

---

# Two weeks of traffic

| Arm | Visits | Orders | Rate |
|-----|-------:|-------:|-----:|
| A, current | 9,756 | 420 | 4.31% |
| B, new | 9,729 | 477 | 4.90% |

Each arm got about 700 visits a day.[^sim]

[^sim]: Simulated: each day, each arm gets 660 to 740 visits, and each visit orders with probability 4.2% (A) or 4.8% (B). See make_data.py.

::: notes
Point out that the raw rates differ by about half a point. The question is whether that is noise.
:::

---

# The model

Each arm has an unknown rate $\theta$. With a flat prior, orders $k$ out of $n$ visits give a Beta posterior [@gelman2013, ch. 2]:

$$
\theta \mid k, n \sim \operatorname{Beta}(1 + k,\; 1 + n - k)
$$ {#eq:post}

We report $\Pr(\theta_B > \theta_A)$ and the relative lift $(\theta_B - \theta_A)/\theta_A$.

---

# What the data says {layout=figure}

::: chart {#fig:post type=line data=posterior_day14.csv x=rate y=A,B x-label="Conversion rate (%)" y-label="Density per percentage point"}
After 14 days the two posteriors barely overlap.
:::

---

# How belief moved

:::::: animation {transition=morph title="Posterior by day" caption="The posteriors separate as data arrive."}
::::: frame {title="Day 3: P(B > A) = 0.51"}
::: chart {type=line data=posterior_day3.csv x=rate y=A,B x-label="Conversion rate (%)"}
:::
:::::
::::: frame {title="Day 7: P(B > A) = 0.77"}
::: chart {type=line data=posterior_day7.csv x=rate y=A,B x-label="Conversion rate (%)"}
:::
:::::
::::: frame {title="Day 14: P(B > A) = 0.98"}
::: chart {type=line data=posterior_day14.csv x=rate y=A,B x-label="Conversion rate (%)"}
:::
:::::
::::::

::: notes
Click through the days. Early on the curves sit on top of each other.
:::

---

# The daily rates are noisy

::: chart {type=line data=rates.csv x=day y=A,B x-label="Day" y-label="Running conversion rate (%)" y-min=3}
:::

A leads on day 1 and B from day 2, but on day 3 the two rates are 0.02 points apart. Stopping then would have been a coin flip.

---

# From clicks to a decision

::: diagram {direction=right}
"Sessions" -> "Random split"
"Random split" -> "Checkout A"
"Random split" -> "Checkout B"
"Checkout A" -> "Posterior"
"Checkout B" -> "Posterior"
"Posterior" -> "Ship or wait": "P(B > A), lift"
:::

---

# What could fool us

::: warning
Peeking every day and stopping at the first good result inflates false wins [@kohavi2020].
:::

- Novelty: people click on anything new

::: reveal
- Sample ratio mismatch: check the split is really 50/50
:::

::: reveal
- One metric: orders can rise while returns rise too
:::

---

# Two ways to say it

:::: columns
::: column
**Frequentist**

The difference is significant at the 5% level.

It says how surprising the data would be if A and B were equal.
:::
::: column
**Bayesian**

$\Pr(\theta_B > \theta_A) \approx 0.98$, lift between 2% and 27% (90% interval).

It says what we believe about B, given the data.
:::
::::

---

# How it was computed

```python
from random import betavariate as beta

wins = sum(
    beta(1 + 477, 1 + 9729 - 477) > beta(1 + 420, 1 + 9756 - 420)
    for _ in range(200_000)
)
print(wins / 200_000)  # about 0.976
```

---

# Ship B {layout=section}

---

# The lift is likely real, and its size is uncertain {layout=statement}

Ship B, and keep measuring returns for a month.
