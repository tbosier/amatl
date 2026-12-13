---
title: How gradient descent finds the bottom of a valley
subtitle: One rule, one number to tune, and what goes wrong when you tune it badly
author: Amatl example
date: December 2026
theme: lecture
bibliography: refs.bib
---

::: abstract
Training a model means choosing numbers that make a loss small. Gradient
descent does it by feeling the slope where it stands and stepping downhill.
This article follows the method on a valley simple enough to check by hand,
and shows why the size of each step, the learning rate, decides whether the
method creeps, arrives, or flies off. The figures are animations: press Next
or Play, or use the arrow keys after clicking a figure. In print each one
appears as a strip of frames.
:::

# Walking downhill in fog {#sec:fog}

A model has some weights, and a loss function $L$ that says how badly the model
does with those weights. Training means finding the weights where the loss is
smallest. With one weight you could plot the loss and look for the lowest
point. With millions of weights there is no plot to look at. All you can
measure is the loss where you stand and how steeply it slopes there.

That is enough to make progress. Picture a walker on a hillside in thick fog,
trying to reach the valley floor. They cannot see the floor, but they can feel
which way the ground tilts under their feet. So they take a step in the
downhill direction, feel the ground again, and repeat. Gradient descent is
that walker. [@fig:loop] steps through the loop.

:::::: animation {#fig:loop transition=fade title="The gradient descent loop"}
::::: frame {title="Start anywhere"}
::: diagram {direction=down highlight="guess"}
guess = "Pick a starting guess w"
slope = "Measure the slope at w"
step = "Step a little way downhill"
check = "Nearly flat? If not, measure again"
done = "Stop"
guess -> slope
slope -> step
step -> check
check -> done: "yes"
:::
:::::
::::: frame {title="Feel the ground, then step"}
::: diagram {direction=down highlight="Measure the slope at w,Step a little way downhill"}
guess = "Pick a starting guess w"
slope = "Measure the slope at w"
step = "Step a little way downhill"
check = "Nearly flat? If not, measure again"
done = "Stop"
guess -> slope
slope -> step
step -> check
check -> done: "yes"
:::
:::::
::::: frame {title="Decide whether to go again"}
::: diagram {direction=down highlight="check"}
guess = "Pick a starting guess w"
slope = "Measure the slope at w"
step = "Step a little way downhill"
check = "Nearly flat? If not, measure again"
done = "Stop"
guess -> slope
slope -> step
step -> check
check -> done: "yes"
:::
:::::
Each pass from measuring to checking is one step of gradient descent.
::::::

# The update rule {#sec:rule}

The loop fits in one line of algebra. Write $w_t$ for the guess after $t$
steps and $L'(w_t)$ for the slope of the loss there. [@fig:rule] builds the
rule one piece at a time.

::::: animation {#fig:rule transition=highlight title="Building the update rule"}
:::: frame {title="Stay where you are"}
$$
w_{t+1} = \key{w}{w_t}
$$
::::
:::: frame {title="Move against the slope"}
$$
w_{t+1} = \key{w}{w_t} - \key{slope}{L'(w_t)}
$$
::::
:::: frame {title="But only a fraction of it"}
$$
w_{t+1} = \key{w}{w_t} - \key{eta}{\eta}\, \key{slope}{L'(w_t)}
$$
::::
The new term in each frame is outlined as it appears.
:::::

Written out once more, so we can point at it:

$$
w_{t+1} = w_t - \eta\, L'(w_t)
$$ {#eq:rule}

Each part of [@eq:rule] has a job. The minus sign sends the guess against the
slope: if the loss rises to the right, the slope is positive and the guess moves
left. The slope also sets the size of the move, so the guess takes long strides
where the ground is steep and short ones where it is nearly flat. The Greek
letter $\eta$ (eta) is the *learning rate*, a positive number you choose. It
scales every step. Everything else in this article is about choosing it.

# A valley we can check by hand {#sec:valley}

To see the rule at work, take a loss whose answer we already know:

$$
L(w) = (w - 3)^2, \qquad L'(w) = 2(w - 3)
$$ {#eq:valley}

The bottom is at $w = 3$, where the loss is zero. Start the walker at $w_0 = 0$.
There the loss is 9 and the slope is $-6$: the ground falls to the right. With a
learning rate of $\eta = 0.15$ the first step moves the guess $0.15 \times 6 = 0.9$
to the right, to $w_1 = 0.9$, and the loss drops to 4.41. [@fig:valley] plays
the first five steps.

:::::: animation {#fig:valley transition=morph duration=600ms autoplay=true title="Five steps down the valley"}
::::: frame {title="Start: w = 0, loss 9"}
::: chart {type=line data=valley_step0.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
::::: frame {title="Step 1: w = 0.9, loss 4.41"}
::: chart {type=line data=valley_step1.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
::::: frame {title="Step 2: w = 1.53, loss 2.16"}
::: chart {type=line data=valley_step2.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
::::: frame {title="Step 3: w = 1.971, loss 1.06"}
::: chart {type=line data=valley_step3.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
::::: frame {title="Step 4: w = 2.2797, loss 0.52"}
::: chart {type=line data=valley_step4.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
::::: frame {title="Step 5: w = 2.4958, loss 0.25"}
::: chart {type=line data=valley_step5.csv x=w x-label="Weight w" y-label="Loss L(w)" height=tall y-max=20}
:::
:::::
Gradient descent on $L(w) = (w - 3)^2$ with learning rate 0.15, starting at
$w = 0$. The newest guess slides along the curve from frame to frame.
::::::

Watch the length of each step. The guess moves 0.9, then 0.63, then 0.441, then
0.3087, then 0.2161. Nobody told the walker to slow down. The slope flattens
near the bottom, and since the step is proportional to the slope, the steps
shrink on their own. Each step is 0.7 times the one before it. That ratio is not
a coincidence, and finding where it comes from explains everything that follows.

# Why every step shrinks by the same factor {#sec:factor}

Put the slope of our valley into the update rule and rearrange. Measure the
guess by its distance from the bottom, $w_t - 3$, and see what one step does to
that distance. [@fig:factor] does the algebra; the terms that carry over slide
into their new places.

::::: animation {#fig:factor transition=morph duration=500ms title="Rearranging the update for this valley"}
:::: frame {title="The rule with this valley's slope"}
$$
\key{lhs}{w_{t+1}} = \key{w}{w_t} - \key{eta}{\eta} \cdot \key{two}{2} \key{gap}{(w_t - 3)}
$$
::::
:::: frame {title="Subtract 3 from both sides"}
$$
\key{lhs}{w_{t+1}} - \key{three}{3} = \key{w}{(w_t - 3)} - \key{two}{2} \key{eta}{\eta} \key{gap}{(w_t - 3)}
$$
::::
:::: frame {title="Factor out the distance"}
$$
\key{lhs}{w_{t+1}} - \key{three}{3} = \key{one}{(1 -} \key{two}{2} \key{eta}{\eta} \key{close}{)} \key{gap}{(w_t - 3)}
$$
::::
Three lines of algebra on [@eq:rule] with $L'(w) = 2(w - 3)$.
:::::

The last line says the distance to the bottom gets multiplied by the same number,
$1 - 2\eta$, at every step. With $\eta = 0.15$ that number is 0.7, which is the
ratio we saw in [@fig:valley]. After $t$ steps the distance is $(1 - 2\eta)^t$
times where it started.

So the whole story of this valley sits in one factor. If it lies between $-1$
and $1$, the distance shrinks toward zero and the walker arrives. If it lies
outside that range, the distance grows. For this valley that means any learning
rate between 0 and 1 works, and any rate of 1 or more fails.

# Too small, about right, too large {#sec:rates}

[@fig:rates] runs eight steps from $w = 0$ for five learning rates. Each frame
plots where the guess is after each step; the dashed line is the bottom.

:::::: animation {#fig:rates transition=morph duration=600ms title="Eight steps at five learning rates"}
::::: frame {title="η = 0.05: factor 0.9, still creeping"}
::: chart {type=line data=rate_0_05.csv x=step y=w x-label="Step" y-label="Weight w" y-min=-5 y-max=15 hline="3: bottom"}
:::
:::::
::::: frame {title="η = 0.3: factor 0.4, there in a few steps"}
::: chart {type=line data=rate_0_3.csv x=step y=w x-label="Step" y-label="Weight w" y-min=-5 y-max=15 hline="3: bottom"}
:::
:::::
::::: frame {title="η = 0.9: factor −0.8, overshoots and zigzags in"}
::: chart {type=line data=rate_0_9.csv x=step y=w x-label="Step" y-label="Weight w" y-min=-5 y-max=15 hline="3: bottom"}
:::
:::::
::::: frame {title="η = 1: factor −1, bounces forever"}
::: chart {type=line data=rate_1.csv x=step y=w x-label="Step" y-label="Weight w" y-min=-5 y-max=15 hline="3: bottom"}
:::
:::::
::::: frame {title="η = 1.05: factor −1.1, flies off"}
::: chart {type=line data=rate_1_05.csv x=step y=w x-label="Step" y-label="Weight w" y-min=-5 y-max=15 hline="3: bottom"}
:::
:::::
The guess after each of eight steps, starting at $w = 0$, for learning rates
from 0.05 to 1.05. The points move between frames so the change of rate is
easy to follow.
::::::

The frames fall into three groups.

**Too small.** At $\eta = 0.05$ the factor is 0.9, so each step removes only a
tenth of the remaining distance. After eight steps the guess has reached
1.7086, still well short of 3. Getting within 0.01 of the bottom takes 55 steps.
Nothing breaks; it is just slow, and on a real model slow means hours of
computing.

**About right.** At $\eta = 0.3$ the factor is 0.4. The guess is at 2.998 after
eight steps and within 0.01 of the bottom after 7. For this valley the perfect
rate is $\eta = 0.5$, where the factor is 0 and the first step lands exactly on
the bottom. Real losses are never this tidy, so there is no perfect rate to
find, only a range of good ones.

**Too large.** At $\eta = 0.9$ the factor is $-0.8$. The minus sign means each
step jumps past the bottom to the other side: the first step lands at 5.4. The
size of the factor is still below 1, so the zigzag closes in, but it needs 26
steps to get within 0.01. At $\eta = 1$ the factor is exactly $-1$ and the guess
bounces between 0 and 6 forever. At $\eta = 1.05$ each jump is longer than the
last. After eight steps the guess sits at −3.4308, which is 6.43 from the
bottom against 3 at the start, and it keeps getting worse.

| Learning rate | Factor $1 - 2\eta$ | Guess after 8 steps | Steps to within 0.01 |
|--------------:|-------------------:|--------------------:|---------------------:|
| 0.05 | 0.9 | 1.7086 | 55 |
| 0.3 | 0.4 | 2.998 | 7 |
| 0.5 | 0 | 3 | 1 |
| 0.9 | −0.8 | 2.4967 | 26 |
| 1 | −1 | 0 | never |
| 1.05 | −1.1 | −3.4308 | never |

The zigzag is the warning sign to remember. When a training loss jumps up and
down instead of falling smoothly, the learning rate is usually too large.

# The same idea in code {#sec:code}

The whole method for our valley is a few lines. The script that made every
number in this article, `make_data.py`, runs the same loop:

```python
def descend(eta, steps, w=0.0):
    path = [w]
    for _ in range(steps):
        w = w - eta * 2 * (w - 3)  # slope of (w - 3)**2 is 2(w - 3)
        path.append(w)
    return path

print(descend(0.3, 8)[-1])  # 2.998..., close to the bottom at 3
```

# What changes in a real model {#sec:real}

A real loss has many weights, and the valley is steeper in some directions than
in others. The slope becomes a *gradient*, a vector with one entry per weight,
but the rule keeps its shape: subtract $\eta$ times the gradient. Our factor
$1 - 2\eta$ came from the curvature of $(w - 3)^2$, which is 2 everywhere. In a
real valley the curvature differs from direction to direction, and the steepest
direction sets the limit: a rate safe there is safe everywhere, while one that
is too large there will zigzag or diverge even if the other directions are
gentle. Meanwhile the shallow directions creep, as $\eta = 0.05$ did here, and
the more the curvatures differ, the slower plain gradient descent gets
[@nocedal2006]. That tension is why choosing a learning rate takes some
trial, and why so many refinements of gradient descent exist.

The practical advice follows from the frames above. Try a few learning rates
spread by factors of about three, watch the loss for the first few hundred
steps, and keep the largest rate whose loss falls without jumping around.

# How the figures were made {#sec:made}

This page is an Amatl example. Each figure is an `animation` block holding
`frame` blocks, and the transition decides how one frame becomes the next.
[@fig:loop] fades, so the highlighted box changes in place. [@fig:rule] uses
`highlight`, which outlines whatever is new in a frame. [@fig:valley],
[@fig:factor] and [@fig:rates] use `morph`: any mark that keeps the same
identity from one frame to the next slides to its new position. Chart marks get
their identity from the series and row, so the current guess in [@fig:valley]
is always the last row of its data file. In an equation you name a term
yourself:

```text
::: frame {title="Factor out the distance"}
$$
\key{lhs}{w_{t+1}} - \key{three}{3} =
  \key{one}{(1 -} \key{two}{2} \key{eta}{\eta} \key{close}{)}
  \key{gap}{(w_t - 3)}
$$
:::
```

The data files come from `make_data.py`, which uses no randomness and prints
every number quoted here.
