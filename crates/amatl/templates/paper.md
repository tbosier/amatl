---
title: A short paper
author: Your Name
date: 2026
bibliography: refs.bib
---

::: abstract
One paragraph on what you did, what you found, and why it matters.
:::

# Introduction {#sec:intro}

Write in plain text. Math goes between dollar signs, like $e^{i\pi} + 1 = 0$,
and cite sources by their key [@bayes1763].

$$
p(\theta \mid y) = \frac{p(y \mid \theta)\, p(\theta)}{p(y)}
$$ {#eq:bayes}

Equation [@eq:bayes] is Bayes' rule. Section [@sec:results] shows the data.

# Results {#sec:results}

::: chart {#fig:trend type=line data=data.csv x=year y=sales,costs y-label="Millions of dollars"}
Sales grew faster than costs after 2021.
:::

[@fig:trend] is drawn from `data.csv`. Edit the numbers and build again.

::: note
Every label, like `{#fig:trend}`, can be referenced with `[@fig:trend]`.
:::
