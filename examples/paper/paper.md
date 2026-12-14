---
title: How many draws does a Monte Carlo estimate need?
subtitle: Chebyshev and Hoeffding sample sizes for a bounded mean, checked against exact and simulated error
author: Amatl example
date: December 2026
theme: journal
bibliography: refs.bib
keywords: Monte Carlo, sample size, concentration inequalities, Hoeffding bound
---

::: abstract
To estimate the mean of a random variable that lies in a known interval, one must choose the number of draws $n$ before seeing the data. Two classical inequalities give a guaranteed choice: Chebyshev's inequality with the largest possible variance, and Hoeffding's inequality. We derive both rules, show that their ratio depends only on the allowed failure probability $\delta$, and find that Hoeffding's rule asks for fewer draws whenever $\delta$ is below about 0.23. We then compare the rules with the exact error of a fair coin, which has the largest variance in the class, and with simulated error for two smoother distributions. At a tolerance of 0.05 and $\delta = 0.05$, the rules ask for 2,000 and 738 draws, while the coin needs 401. The usual normal approximation asks for 385, which is too few for the coin. All simulated data come from a script with a fixed seed.
:::

# Introduction {#sec:intro}

A Monte Carlo estimate replaces an expectation with an average of independent draws [@metropolis1949; @robert2004]. The practical question comes before any draw is made: how many are enough? A common answer uses the central limit theorem, which gives an interval of half-width $z\,\sigma/\sqrt{n}$ and so a sample size of order $z^2\sigma^2/\varepsilon^2$. That answer is asymptotic. It says nothing exact about a particular finite $n$, and it needs a value for $\sigma$.

When the quantity being averaged is known to lie in an interval $[a, b]$, which is the case for any indicator, any probability and any clipped loss, two inequalities give answers that hold at every $n$ with no approximation. Chebyshev's inequality [@feller1968] needs only a bound on the variance, and the interval supplies one. Hoeffding's inequality [@hoeffding1963] uses the interval directly. This note derives the sample size each one implies ([@sec:bounds]), compares them in closed form, and measures how conservative they are against exact and simulated error ([@sec:compare]).

# The problem {#sec:setup}

Let $X_1, \dots, X_n$ be independent copies of a random variable $X$ with $a \le X \le b$ and unknown mean $\mu = \mathbb{E} X$. The estimate is the sample mean $\bar X_n = n^{-1} \sum_{i=1}^n X_i$. We fix a tolerance $\varepsilon > 0$ and a failure probability $\delta \in (0, 1)$ and ask for

$$
\Pr\left( \lvert \bar X_n - \mu \rvert \ge \varepsilon \right) \le \delta .
$$ {#eq:goal}

Because $\mu$ is unknown, the guarantee has to hold for every distribution the variable might have.

::: definition {#def:guarantee title="Guaranteed sample size"}
Let $\mathcal{P}[a, b]$ be the set of all distributions on $[a, b]$. A sample size $n$ *guarantees* $(\varepsilon, \delta)$ if [@eq:goal] holds at every sample size $m \ge n$ and for every distribution in $\mathcal{P}[a, b]$. The smallest such $n$ is written $n^\ast(\varepsilon, \delta)$.
:::

The rules below give upper bounds on $n^\ast$. Any single distribution in the class gives a lower bound, since a guarantee must cover it. The one fact about bounded variables we need is that their variance cannot be large.

::: lemma {#lem:variance title="Variance of a bounded variable"}
If $a \le X \le b$ then $\operatorname{Var}(X) \le (b - a)^2 / 4$, with equality when $X$ takes the values $a$ and $b$ with probability $1/2$ each.
:::

::: proof
For any constant $c$, $\mathbb{E}(X - c)^2 = \operatorname{Var}(X) + (\mu - c)^2 \ge \operatorname{Var}(X)$. Take $c = (a + b)/2$. Then $\lvert X - c \rvert \le (b - a)/2$, so $\operatorname{Var}(X) \le (b - a)^2/4$. For the two-point variable, $\lvert X - c \rvert = (b - a)/2$ always and $\mu = c$, so both inequalities are equalities.
:::

# Two guaranteed rules {#sec:bounds}

## Chebyshev

::: proposition {#prop:chebyshev title="Chebyshev rule"}
Every $n \ge n_C$ guarantees $(\varepsilon, \delta)$, where
$$
n_C = \lceil \frac{(b - a)^2}{4 \varepsilon^2 \delta} \rceil .
$$ {#eq:nc}
:::

::: proof
By independence, $\operatorname{Var}(\bar X_n) = \operatorname{Var}(X)/n$, which is at most $(b - a)^2 / (4n)$ by [@lem:variance]. Chebyshev's inequality gives
$$
\Pr\left( \lvert \bar X_n - \mu \rvert \ge \varepsilon \right) \le \frac{\operatorname{Var}(\bar X_n)}{\varepsilon^2} \le \frac{(b - a)^2}{4 n \varepsilon^2},
$$
and the right side is at most $\delta$ once $n \ge (b - a)^2 / (4 \varepsilon^2 \delta)$.
:::

The weakness is visible in [@eq:nc]: the sample size grows like $1/\delta$. Halving the failure probability doubles the cost.

## Hoeffding

Hoeffding's rule rests on a bound for the moment generating function of a bounded, centered variable.

::: lemma {#lem:hoeffding title="Hoeffding's lemma"}
If $\mathbb{E} Y = 0$ and $Y$ lies in an interval of length $b - a$, then for every real $s$,
$$
\mathbb{E}\, e^{sY} \le \exp\left( \frac{s^2 (b - a)^2}{8} \right).
$$ {#eq:lemma}
:::

The proof uses the convexity of $y \mapsto e^{sy}$ and a second-order Taylor bound [@hoeffding1963; @boucheron2013, ch. 2]. We use the lemma to prove the rule.

::: theorem {#thm:hoeffding title="Hoeffding rule"}
For every $n$,
$$
\Pr\left( \lvert \bar X_n - \mu \rvert \ge \varepsilon \right) \le 2 \exp\left( - \frac{2 n \varepsilon^2}{(b - a)^2} \right),
$$ {#eq:tail}
so every $n \ge n_H$ guarantees $(\varepsilon, \delta)$, where
$$
n_H = \lceil \frac{(b - a)^2 \ln(2/\delta)}{2 \varepsilon^2} \rceil .
$$ {#eq:nh}
:::

::: proof
Let $Y_i = X_i - \mu$. Each $Y_i$ has mean zero and lies in $[a - \mu, b - \mu]$, an interval of length $b - a$. For any $s > 0$, Markov's inequality applied to $e^{s \sum Y_i}$, then independence, then [@lem:hoeffding] give
$$
\begin{aligned}
\Pr\left( \bar X_n - \mu \ge \varepsilon \right) &\le e^{-s n \varepsilon} \prod_{i=1}^n \mathbb{E}\, e^{s Y_i} \\
&\le \exp\left( - s n \varepsilon + \frac{n s^2 (b - a)^2}{8} \right).
\end{aligned}
$$
This is the method of [@chernoff1952]. The exponent is smallest at $s = 4 \varepsilon / (b - a)^2$, where it equals $-2 n \varepsilon^2 / (b - a)^2$. The same argument applied to $-Y_i$ bounds the lower tail, and adding the two tails gives [@eq:tail]. The right side of [@eq:tail] decreases in $n$ and is at most $\delta$ exactly when $n \ge (b - a)^2 \ln(2/\delta) / (2 \varepsilon^2)$.
:::

## Which rule asks for less

Ignoring the ceilings, the ratio of [@eq:nc] to [@eq:nh] is

$$
\frac{n_C}{n_H} \approx \frac{1}{2 \delta \ln(2/\delta)} .
$$ {#eq:ratio}

The tolerance $\varepsilon$ and the interval length cancel, so the comparison depends on $\delta$ alone. The ratio is 1.67 at $\delta = 0.1$, 2.71 at $\delta = 0.05$, 9.44 at $\delta = 0.01$ and 65.78 at $\delta = 0.001$. It equals 1 at $\delta \approx 0.2322$, the root of $2\delta \ln(2/\delta) = 1$. Below that value Hoeffding's rule is cheaper, and the gap widens quickly because $\ln(2/\delta)$ grows far more slowly than $1/\delta$. Since a failure probability above 0.23 is rarely acceptable, Chebyshev's rule is the cheaper one only in cases of little practical interest.

# Comparison with exact and simulated error {#sec:compare}

The rules are worst-case statements, so the natural benchmark is a hard case whose error we can compute exactly. By [@lem:variance] the fair coin, $X \in \{0, 1\}$ with probability $1/2$ each, has the largest variance of any variable in $[0, 1]$. For the coin the failure probability in [@eq:goal] can be computed from the binomial distribution, with no simulation.[^exact] We define $n_\text{coin}$ as the smallest $n$ such that the coin's failure probability is at most $\delta$ at every sample size from $n$ up to $n_H$. Beyond $n_H$, [@thm:hoeffding] already keeps it at or below $\delta$. A sample size below $n_\text{coin}$ therefore fails for the coin at some larger size and cannot guarantee $(\varepsilon, \delta)$, so

$$
n_\text{coin} \le n^\ast(\varepsilon, \delta) \le \min(n_C, n_H) .
$$ {#eq:bracket}

The coin is not the worst distribution in $\mathcal{P}[0, 1]$ at every $n$ (the last paragraph of the discussion gives two cases), so [@eq:bracket] is a bracket, not an identity. We also report the normal approximation with the largest variance plugged in,

$$
n_N = \lceil \frac{z_{1 - \delta/2}^2 \, (b - a)^2}{4 \varepsilon^2} \rceil ,
$$ {#eq:nn}

where $z_{1 - \delta/2}$ is the standard normal quantile, 1.9600 for $\delta = 0.05$. This is the rule most often used in practice. It is not a guarantee.

From here on $[a, b] = [0, 1]$. All data in this section are produced by `make_data.py`, which computes the bounds and the binomial probabilities from formulas and simulates the other distributions with a fixed seed. The simulated numbers are therefore reproducible but are not measurements of any real process.

::: table {#tbl:sizes src=sample_sizes.csv}
Sample sizes for variables in $[0, 1]$. The last column is $n_\text{coin}$, a lower bound on the guaranteed sample size $n^\ast$.
:::

[@tbl:sizes] lists the four sample sizes for two tolerances and three failure probabilities. Three patterns hold in every row. Hoeffding's rule is below Chebyshev's, by the factor in [@eq:ratio]. Hoeffding's rule is between 1.56 and 2.19 times $n_\text{coin}$, so it overshoots the bracket's lower end by at most a factor of about two. And the normal approximation is below $n_\text{coin}$ in every row: at $\varepsilon = \delta = 0.05$ it asks for 385 draws where the coin needs 401.

::: chart {#fig:failure type=line data=failure.csv x=n y="Fair coin (exact),Uniform (simulated),Hoeffding bound,Chebyshev bound" x-label="Sample size n" y-label="Probability of an error of at least 0.05" hline="0.05: target 0.05" height=tall}
Failure probability against sample size at tolerance 0.05. The two bounds are capped at 1, since a larger bound on a probability says nothing. The uniform curve uses 10,000 simulated samples at each $n$.
:::

[@fig:failure] shows where the conservatism comes from. At $n = 720$ the Hoeffding bound is 0.0546, while the coin's exact failure probability is 0.0081, almost seven times smaller. The Chebyshev bound decays only like $1/n$ and is still 0.1389 at that size. The simulated uniform distribution, whose variance is $1/12$ rather than $1/4$, falls below the target long before either rule says it is safe: on the grid of the figure it stays under 0.05 from $n = 160$ on.

::: chart {#fig:needed type=line data=needed.csv x=delta y="Chebyshev,Hoeffding,Normal approximation,Fair coin (exact)" x-label="Allowed failure probability" y-label="Sample size needed at tolerance 0.05"}
Sample size each rule asks for as the failure probability varies, at tolerance 0.05. Chebyshev's curve crosses Hoeffding's near 0.23.
:::

[@fig:needed] traces the same comparison across $\delta$. At $\delta = 0.02$ the Chebyshev rule asks for 5,000 draws, Hoeffding's for 922 and the coin needs 561. On the grid of the figure, the first $\delta$ at which Chebyshev's rule is the smaller is 0.24, where it asks for 417 against Hoeffding's 425, in line with the crossing point of [@eq:ratio].

The rules must cover the coin, but most Monte Carlo targets are smoother. [@tbl:spread] reports the failure rate at each rule's sample size for the coin and for two continuous distributions on $[0, 1]$, the uniform (variance $1/12 \approx 0.0833$) and the Beta(2, 5) (variance $5/196 \approx 0.0255$), with 100,000 simulated samples in each cell.

::: table {#tbl:spread}
| Rule | $n$ | Fair coin | Uniform | Beta(2, 5) |
|------|----:|----------:|--------:|-----------:|
| Normal approximation | 385 | 0.0526 | 61 | 0 |
| Hoeffding | 738 | 0.0072 | 0 | 0 |
| Chebyshev | 2,000 | below 0.0001 | 0 | 0 |

Failures at tolerance 0.05 and target $\delta = 0.05$. The coin column is the exact failure probability. The other two columns count failures among 100,000 simulated samples of size $n$. Zero failures in 100,000 samples puts the failure probability below about 0.00003 with 95% confidence.[^three]
:::

For the uniform, even the normal rule's 385 draws give a failure rate of 0.00061, far under the target. As a check on the simulator, the same code run on a simulated coin at $n = 385$ gave a failure rate of 0.0518 against the exact 0.0526.

# Discussion {#sec:discussion}

**Use Hoeffding's rule for any target you would accept.** For every failure probability below about 0.23 it asks for fewer draws than Chebyshev's, and at $\delta = 0.01$ for more than nine times fewer. Both are valid at every $n$, so there is no trade of rigor for cost.

**The normal rule is close but not safe.** For the coin at $n = 385$ the event $\lvert \bar X_n - 1/2 \rvert \ge 0.05$ is the event that the number of heads $S$ satisfies $S \le 173$ or $S \ge 212$. Because $S$ is an integer, the head counts treated as a success, 174 to 211, cover less than the nominal $\pm 1.96$ standard deviations: with a continuity correction their half-width is 19 heads, which is 1.9367 standard deviations, and the normal tail beyond that is 0.0528, close to the exact 0.0526. The shortfall is small, but it means [@eq:nn] can miss its own target for a variable that is legitimately in the class.

**The remaining gap is the price of not knowing the variance.** By [@eq:bracket], no rule that holds for every distribution on $[0, 1]$ can ask for fewer than $n_\text{coin}$ draws, and $n_H$ is at most 2.19 times $n_\text{coin}$ in [@tbl:sizes]. In those settings such a rule could save at most about 54 percent of the draws Hoeffding's rule asks for. For smoother targets the rules overshoot by much more, as [@tbl:spread] shows, because they cannot use the fact that the variance is small. Bounds that do use it, such as Bernstein's inequality and its empirical versions, are the natural next step [@boucheron2013].

A limit of this note is that the lower end of the bracket in [@eq:bracket] comes from one distribution, and the coin is not always the worst one. At $\varepsilon = 0.01$, a coin with $p = (n - 1)/2n$ fails more often than the fair coin does, because the integer head counts fall differently: at $n = 6{,}850$ its failure probability is 0.1003 against the fair coin's 0.0979, so for $\delta = 0.10$ the true $n^\ast$ is larger than the table's lower end, and the same holds at $n = 16{,}650$ for $\delta = 0.01$ (0.0101 against 0.0099). The bracket is still correct, but its lower end is not tight. Finding $n^\ast$ exactly needs the worst case over all of $\mathcal{P}[0, 1]$, which this note does not settle.

[^exact]: For $n$ flips, $\lvert \bar X_n - 1/2 \rvert \ge \varepsilon$ holds exactly when $S \le \lfloor n(1 - 2\varepsilon)/2 \rfloor$ or $n - S \le \lfloor n(1 - 2\varepsilon)/2 \rfloor$, two disjoint events of equal probability. The script evaluates this with the binomial distribution function and checks it against exact rational sums at $n = 385$ and $n = 401$.

[^three]: If the failure probability were $p$, all $R$ samples would succeed with probability $(1 - p)^R \approx e^{-pR}$, which falls below 0.05 once $p > \ln(20)/R \approx 3/R$. With 100,000 samples this gives 0.00003.
