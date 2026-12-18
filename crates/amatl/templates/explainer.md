---
title: Why savings bend upward
author: Your Name
date: 2026
theme: lecture
---

Put 1,000 dollars in an account and leave it alone for 30 years.

:::::: animation {#fig:growth transition=morph duration=800ms hold=2s autoplay=true title="Thirty years at three rates"}
::::: frame {title="At 2% a year: 1,811 dollars"}
::: chart {type=line x=Year y=Balance y-label="Dollars" y-min=0 y-max=12000 height=short}
| Year | Balance |
|-----:|--------:|
| 0    | 1000    |
| 5    | 1104    |
| 10   | 1219    |
| 15   | 1346    |
| 20   | 1486    |
| 25   | 1641    |
| 30   | 1811    |
:::
:::::
::::: frame {title="At 5% a year: 4,322 dollars"}
::: chart {type=line x=Year y=Balance y-label="Dollars" y-min=0 y-max=12000 height=short}
| Year | Balance |
|-----:|--------:|
| 0    | 1000    |
| 5    | 1276    |
| 10   | 1629    |
| 15   | 2079    |
| 20   | 2653    |
| 25   | 3386    |
| 30   | 4322    |
:::
:::::
::::: frame {title="At 8% a year: 10,063 dollars"}
::: chart {type=line x=Year y=Balance y-label="Dollars" y-min=0 y-max=12000 height=short}
| Year | Balance |
|-----:|--------:|
| 0    | 1000    |
| 5    | 1469    |
| 10   | 2159    |
| 15   | 3172    |
| 20   | 4661    |
| 25   | 6848    |
| 30   | 10063   |
:::
:::::
The balance on one deposit of 1,000 dollars over 30 years. Edit a table and build again.
::::::

Each year the bank pays interest on everything in the account, including the
interest it paid before. That is what makes the line in [@fig:growth] bend,
and the higher the rate, the sharper the bend.

# The rule behind the curve

Write $P$ for the deposit and $r$ for the yearly rate. One year multiplies the
balance by $1 + r$, and so does the next. [@fig:rule] follows three years and
then any number of them.

::::: animation {#fig:rule transition=morph duration=600ms hold=2s autoplay=true title="From one year to many"}
:::: frame {title="After one year"}
$$
\key{balance}{B_1} = \key{deposit}{P} \key{first}{(1 + r)}
$$
::::
:::: frame {title="After two years"}
$$
\key{balance}{B_2} = \key{deposit}{P} \key{first}{(1 + r)} \key{second}{(1 + r)}
$$
::::
:::: frame {title="After three years"}
$$
\key{balance}{B_3} = \key{deposit}{P} \key{first}{(1 + r)} \key{second}{(1 + r)} \key{third}{(1 + r)}
$$
::::
:::: frame {title="After any number of years, t"}
$$
\key{balance}{B_t} = \key{deposit}{P} \key{first}{(1 + r)}^{\key{years}{t}}
$$
::::
Terms named with `\key` keep their identity, so they move between frames.
:::::

With $P = 1000$, $r = 0.05$ and $t = 30$ the rule gives 4,322 dollars, which
is where the second frame of [@fig:growth] ends.
