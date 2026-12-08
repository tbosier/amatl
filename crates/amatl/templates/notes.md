---
title: Lecture notes
author: Your Name
kind: notes
theme: lecture
numbering: section
---

# Limits

::: definition {#def:limit title="Limit"}
We write $\lim_{x \to a} f(x) = L$ when $f(x)$ gets arbitrarily close to $L$
as $x$ approaches $a$.
:::

::: theorem {#thm:sum}
If $\lim f = L$ and $\lim g = M$ then $\lim (f + g) = L + M$.
:::

::: proof
Take $\varepsilon > 0$ and split it between the two limits.
:::

:::: animation {#fig:steps transition=morph title="Shrinking the interval"}
::: frame {title="Start wide"}
$$
\key{gap}{\lvert x - a \rvert < 1}
$$
:::
::: frame {title="Then narrow"}
$$
\key{gap}{\lvert x - a \rvert < \delta}
$$
:::
Each step narrows the interval around $a$.
::::

Theorem [@thm:sum] uses [@def:limit]; [@fig:steps] shows the idea.
