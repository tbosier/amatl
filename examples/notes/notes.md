---
title: Probability for decision making
subtitle: Lecture notes for a one-term course
author: Amatl example
date: December 2026
kind: notes
theme: monograph
numbering: section
toc: true
bibliography: refs.bib
---

These notes cover the probability a person needs to make decisions when the outcome is uncertain. They start from events and end with a question that managers, doctors and engineers ask often: how much should I pay to learn more before I decide? Each section builds on the ones before it. Definitions, theorems, examples and remarks share one counter within each section, so [@thm:basic] comes right after [@def:probability]. Exercises close each section, and answers to most of them are in the appendix.

The examples are small on purpose. Every number in them can be checked by hand, and the script `make_data.py` that ships with these notes recomputes all of them and writes the data behind the figures. Only one figure uses simulated data, and the script fixes its random seed so the result is the same on every run.

For a fuller treatment of the probability, read Blitzstein and Hwang ([-@blitzstein2019]) or Grimmett and Stirzaker ([-@grimmett2001]). For the decision side, Raiffa ([-@raiffa1968]) is still the clearest book-length introduction.

# Events and probability {#sec:events}

## Sample spaces and events {#sec:sample-spaces}

Probability starts with a list of everything that could happen. We do not need to know which outcome will occur, only what the possibilities are.

::: definition {#def:sample-space title="Sample space and event"}
The *sample space* $\Omega$ is the set of all possible outcomes of an experiment. An *event* is a subset $A \subseteq \Omega$. We say $A$ occurs when the outcome that actually happens is an element of $A$.
:::

Events are sets, so we combine them with set operations. The event "$A$ or $B$" is the union $A \cup B$, the event "$A$ and $B$" is the intersection $A \cap B$, and the event "not $A$" is the complement $A^c = \Omega \setminus A$. Two events are *disjoint* when $A \cap B = \emptyset$, which means they cannot both happen.

::: example {#ex:dice-space title="Two dice"}
Roll a red die and a blue die. A natural sample space is the set of 36 ordered pairs $(r, b)$ with $r, b \in \{1, \ldots, 6\}$. The event "the sum is 7" is
$$
A = \{(1,6), (2,5), (3,4), (4,3), (5,2), (6,1)\},
$$
a set of six outcomes. The event "at least one die shows a six" has eleven outcomes: six with a red six, six with a blue six, minus the pair $(6,6)$ that was counted twice.
:::

Choosing the sample space is a modeling decision. For the sum of two dice we could have used $\{2, \ldots, 12\}$ instead, but those eleven outcomes are not equally likely, and the ordered pairs are. A good sample space is one in which the probabilities are easy to state.

## The axioms {#sec:axioms}

::: definition {#def:probability title="Probability"}
A *probability* on $\Omega$ assigns to each event $A$ a number $\Pr(A)$ such that

1. $\Pr(A) \ge 0$ for every event $A$;
2. $\Pr(\Omega) = 1$;
3. if $A_1, A_2, \ldots$ are pairwise disjoint, then $\Pr\left(\bigcup_i A_i\right) = \sum_i \Pr(A_i)$.
:::

These three rules are due in this form to Kolmogorov, and everything else in these notes follows from them.[^kolmogorov] The first says probabilities are not negative, the second that something must happen, and the third that probabilities of disjoint events add.

[^kolmogorov]: The axioms appeared in Kolmogorov's 1933 monograph on the foundations of probability. Chapter 1 of Grimmett and Stirzaker ([-@grimmett2001]) gives a careful modern account, including why events must form a so-called $\sigma$-field when $\Omega$ is uncountable. We ignore that subtlety here. The examples have finite sample spaces; where the notes use an infinite sequence of trials or the normal distribution of [@sec:normal], the probabilities are taken as given.

::: theorem {#thm:basic title="Consequences of the axioms"}
For any events $A$ and $B$:

1. $\Pr(A^c) = 1 - \Pr(A)$;
2. if $A \subseteq B$ then $\Pr(A) \le \Pr(B)$;
3. $\Pr(A \cup B) = \Pr(A) + \Pr(B) - \Pr(A \cap B)$.
:::

::: proof
For the first, $A$ and $A^c$ are disjoint and their union is $\Omega$, so $\Pr(A) + \Pr(A^c) = 1$. For the second, write $B$ as the disjoint union of $A$ and $B \cap A^c$; then $\Pr(B) = \Pr(A) + \Pr(B \cap A^c) \ge \Pr(A)$. For the third, $A \cup B$ is the disjoint union of $A$ and $B \cap A^c$, while $B$ is the disjoint union of $A \cap B$ and $B \cap A^c$. Subtract the second identity from the first.
:::

Part 3 is the simplest case of *inclusion and exclusion*. When we add $\Pr(A)$ and $\Pr(B)$, outcomes in both events are counted twice, so we take them away once.

## Counting equally likely outcomes {#sec:counting}

When $\Omega$ is finite and every outcome is equally likely, the axioms force
$$
\Pr(A) = \frac{\lvert A \rvert}{\lvert \Omega \rvert},
$$ {#eq:classical}
the number of outcomes in $A$ divided by the number of outcomes in total. This is the classical definition of probability, and it reduces many problems to counting.

::: example {#ex:dice-prob title="Two dice, continued"}
With the 36 equally likely pairs of [@ex:dice-space], equation [@eq:classical] gives $\Pr(\text{sum is } 7) = 6/36 = 1/6$. For "at least one six", part 3 of [@thm:basic] gives
$$
\frac{1}{6} + \frac{1}{6} - \frac{1}{36} = \frac{11}{36}.
$$
The complement rule gives the same answer faster: the chance that neither die shows a six is $(5/6)^2 = 25/36$, and $1 - 25/36 = 11/36$.
:::

::: remark
The complement is often the easier route. "At least one" events are unions of many overlapping pieces, while their complements, "none at all", are single intersections. We will use this trick again for supplier failures in [@sec:independence].
:::

Counting is not the subject of these notes, but one formula appears later. The number of ways to choose $k$ items from $n$, ignoring order, is the binomial coefficient
$$
\binom{n}{k} = \frac{n!}{k!\,(n-k)!}.
$$ {#eq:binom-coef}

## Exercises {#sec:ex-events}

1. A gambler bets that at least one six will appear in four rolls of a die. Find the probability that he wins, as an exact fraction and to four decimal places.
2. Extend part 3 of [@thm:basic] to three events: show that $\Pr(A \cup B \cup C)$ equals $\Pr(A) + \Pr(B) + \Pr(C) - \Pr(A \cap B) - \Pr(A \cap C) - \Pr(B \cap C) + \Pr(A \cap B \cap C)$.
3. Show that $\Pr(A \cup B) \le \Pr(A) + \Pr(B)$ for any events $A$ and $B$. When does equality hold?

# Conditional probability {#sec:conditional}

## Conditioning as restricting the sample space {#sec:restricting}

Decisions are made with partial information. A doctor knows the test result but not the disease; a buyer knows the supplier's record but not next month's delivery. Conditional probability is the rule for updating a probability when we learn that some event has occurred.

::: definition {#def:conditional title="Conditional probability"}
If $\Pr(B) > 0$, the *conditional probability of $A$ given $B$* is
$$
\Pr(A \mid B) = \frac{\Pr(A \cap B)}{\Pr(B)}.
$$ {#eq:conditional}
:::

The idea behind equation [@eq:conditional] is that once we know $B$ has occurred, outcomes outside $B$ are no longer possible. The new sample space is $B$, and we rescale so that it has total probability one. With equally likely outcomes this is just counting inside $B$.

::: example {#ex:dice-cond title="Conditioning on a six"}
Given that at least one die shows a six, what is the chance that the sum is 7? Of the eleven outcomes with a six, two have sum 7, namely $(1,6)$ and $(6,1)$. So the answer is $2/11$, a little higher than the unconditional $1/6$.
:::

Conditional probabilities obey the same axioms as ordinary ones, once $B$ is fixed. In particular $\Pr(A^c \mid B) = 1 - \Pr(A \mid B)$. A common mistake is to confuse $\Pr(A \mid B)$ with $\Pr(B \mid A)$. They are different numbers, often very different, and [@sec:bayes] is about the rule that connects them.

## The multiplication rule and total probability {#sec:total}

Rearranging equation [@eq:conditional] gives the *multiplication rule*,
$$
\Pr(A \cap B) = \Pr(B)\,\Pr(A \mid B),
$$ {#eq:multiplication}
which builds the probability of a joint event from a sequence of stages. It is how we usually compute: first the chance of the first stage, then the chance of the second given the first.

::: theorem {#thm:total title="Law of total probability"}
Let $B_1, \ldots, B_n$ be disjoint events with positive probability whose union is $\Omega$. Then for any event $A$,
$$
\Pr(A) = \sum_{i=1}^{n} \Pr(A \mid B_i)\,\Pr(B_i).
$$ {#eq:total}
:::

::: proof
The events $A \cap B_i$ are disjoint and their union is $A$. By the third axiom $\Pr(A) = \sum_i \Pr(A \cap B_i)$, and by equation [@eq:multiplication] each term equals $\Pr(A \mid B_i) \Pr(B_i)$.
:::

The events $B_i$ are called a *partition*. The law says that to find the chance of $A$ we may split the world into cases, find the chance of $A$ in each case, and average with weights equal to the chances of the cases.

::: example {#ex:factory title="Two machines"}
A factory makes parts on two machines. Machine A makes 60% of the parts and 2% of its parts are defective. Machine B makes the other 40% and 5% of its parts are defective. A part is chosen at random from the day's output. By [@thm:total],
$$
\Pr(\text{defect}) = 0.6 \times 0.02 + 0.4 \times 0.05 = 0.012 + 0.020 = 0.032.
$$
About 3.2% of all parts are defective. Machine B makes fewer parts but contributes more of the defects, which we will quantify in [@ex:factory-bayes].
:::

## Independence {#sec:independence}

Sometimes learning that $B$ occurred tells us nothing about $A$. Then $\Pr(A \mid B) = \Pr(A)$, and equation [@eq:multiplication] becomes a product.

::: definition {#def:independent title="Independence"}
Events $A$ and $B$ are *independent* if $\Pr(A \cap B) = \Pr(A)\,\Pr(B)$. Events $A_1, \ldots, A_n$ are independent if for every subcollection the probability of the intersection is the product of the probabilities.
:::

The definition is symmetric and does not need $\Pr(B) > 0$, which is why it is stated as a product rather than through conditional probability. Independence is a modeling assumption. Two dice rolled separately are independent because nothing links them physically. Two suppliers that use the same port are probably not, however different their names.

::: example {#ex:suppliers title="Redundant suppliers"}
A firm buys a component from two suppliers. Each fails to deliver in a given month with probability 0.1, and we assume failures are independent. The chance that both fail is $0.1 \times 0.1 = 0.01$, so the chance that at least one delivers is $1 - 0.01 = 0.99$. A second supplier cuts the chance of going without from 10% to 1%.
:::

::: warning {title="Independence is the fragile part"}
The calculation in [@ex:suppliers] is only as good as the independence assumption. If a storm closes the port both suppliers use, they fail together, and the true chance of going without can be close to 10% again. Before multiplying probabilities, ask what common cause could make the events move together.
:::

Independence of three or more events needs more than independence of each pair. The standard example tosses two fair coins and lets $A$ be "the first is heads", $B$ "the second is heads" and $C$ "the two coins agree". Each pair is independent, yet $\Pr(A \cap B \cap C) = 1/4$ while $\Pr(A)\Pr(B)\Pr(C) = 1/8$.

## Exercises {#sec:ex-conditional}

1. Two cards are drawn without replacement from a standard deck of 52. Use equation [@eq:multiplication] to find the probability that both are aces.
2. Show that if $A$ and $B$ are independent then so are $A$ and $B^c$.
3. The firm in [@ex:suppliers] adds a third supplier with the same failure probability, again independent of the others. What is the probability that at least one of the three delivers?
4. Check the claims about the three coin events $A$, $B$ and $C$ at the end of [@sec:independence].

# Bayes' rule {#sec:bayes}

## Inverting a conditional probability {#sec:inverting}

We often know how likely the evidence is under each explanation, and want to know how likely each explanation is given the evidence. A test's accuracy is measured on people whose disease status is known; the doctor needs the reverse. Bayes' rule turns one into the other [@bayes1763].

::: theorem {#thm:bayes title="Bayes' rule"}
Let $B_1, \ldots, B_n$ be a partition of $\Omega$ into events of positive probability, and let $\Pr(A) > 0$. Then for each $j$,
$$
\Pr(B_j \mid A) = \frac{\Pr(A \mid B_j)\,\Pr(B_j)}{\sum_{i=1}^{n} \Pr(A \mid B_i)\,\Pr(B_i)}.
$$ {#eq:bayes}
:::

::: proof
By [@def:conditional] and the multiplication rule, equation [@eq:multiplication], $\Pr(B_j \mid A) = \Pr(A \cap B_j)/\Pr(A) = \Pr(A \mid B_j)\Pr(B_j)/\Pr(A)$. The denominator is expanded with the law of total probability, [@thm:total].
:::

In the language of inference, $\Pr(B_j)$ is the *prior* probability of explanation $j$, $\Pr(A \mid B_j)$ is the *likelihood* of the evidence under it, and $\Pr(B_j \mid A)$ is the *posterior*. The numerator weighs each explanation by how well it predicted what we saw; the denominator rescales the weights to sum to one.

::: example {#ex:factory-bayes title="Which machine?"}
In [@ex:factory] a part turns out to be defective. The chance that it came from machine B is
$$
\Pr(B \mid \text{defect}) = \frac{0.4 \times 0.05}{0.032} = \frac{0.020}{0.032} = 0.625.
$$
Machine B made 40% of the parts but 62.5% of the defective ones.
:::

## Base rates {#sec:base-rates}

The most important lesson of Bayes' rule is that the prior matters, and it matters most when it is extreme. The classic illustration is a screening test.

::: example {#ex:screening title="A screening test"}
A disease affects 1% of a population. A test detects it in 90% of people who have it (its *sensitivity*) and correctly clears 95% of people who do not (its *specificity*), so 5% of healthy people test positive. A person chosen at random tests positive. Write $D$ for "has the disease" and $+$ for "tests positive". Then
$$
\Pr(+) = 0.01 \times 0.90 + 0.99 \times 0.05 = 0.009 + 0.0495 = 0.0585,
$$
and by [@thm:bayes]
$$
\Pr(D \mid +) = \frac{0.009}{0.0585} = \frac{2}{13} \approx 0.154.
$$
Fewer than one positive in six has the disease.
:::

The result surprises most people, including many professionals. Casscells, Schoenberger and Graboys ([-@casscells1978]) put a version of this question, with a prevalence of 1 in 1,000 and a false positive rate of 5%, to physicians and students at Harvard Medical School teaching hospitals. If the test never misses the disease, the correct answer is $20/1019$, about 2%. The most common answer they received was 95%.

A way to see the answer, suggested by Gigerenzer and Hoffrage ([-@gigerenzer1995]), is to replace probabilities with counts of people. Imagine 10,000 people. One hundred have the disease, and 90 of them test positive. Of the 9,900 healthy people, 5% or 495 test positive. So there are $90 + 495 = 585$ positives, of whom 90 are sick, and $90/585 = 2/13$ again. The healthy group is so much larger that its small error rate produces more positives than the sick group does.

::: chart {#fig:base-rate type=line data=bayes.csv x=prevalence y="Specificity 95%,Specificity 99%" x-label="Prevalence of the disease (%)" y-label="Chance of disease after a positive test (%)" vline="1: 1%"}
The chance that a positive result is a true positive depends on prevalence. Both curves use a sensitivity of 90%. At 1% prevalence a test with 95% specificity gives 15.4%, and one with 99% specificity gives 47.6%.
:::

[@fig:base-rate] shows how the posterior depends on the prior. At low prevalence even a good test produces mostly false positives, and improving specificity from 95% to 99% matters far more than any change in sensitivity would. As prevalence rises, both curves climb toward certainty. A test that is useless for screening a general population can be very useful for confirming a diagnosis in a patient who already has symptoms, because the symptoms raise the prior.

## The odds form and repeated evidence {#sec:odds}

With only two hypotheses, Bayes' rule is easiest to use in terms of odds. The *odds* of an event $A$ are $\Pr(A)/\Pr(A^c)$; a probability of $1/4$ is odds of $1/3$, often written 1 to 3.

::: proposition {#prop:odds title="Bayes' rule in odds form"}
For an event $D$ and evidence $E$ with $\Pr(E \mid D^c) > 0$,
$$
\frac{\Pr(D \mid E)}{\Pr(D^c \mid E)} = \frac{\Pr(D)}{\Pr(D^c)} \times \frac{\Pr(E \mid D)}{\Pr(E \mid D^c)}.
$$ {#eq:odds}
The last factor is the *likelihood ratio* of the evidence.
:::

::: proof
Write equation [@eq:bayes] for $D$ and for $D^c$ with the partition $\{D, D^c\}$, and divide. The denominators cancel.
:::

Posterior odds are prior odds times the likelihood ratio. For the test in [@ex:screening], the likelihood ratio of a positive result is $0.90/0.05 = 18$. The prior odds are 1 to 99, so the posterior odds are $18/99 = 2/11$, which is the probability $2/(2 + 11) = 2/13$ found before.

The odds form makes repeated evidence simple. If a second test result is independent of the first given the disease status, and also given its absence, the likelihood ratios multiply.[^conditional-independence] After two positive results the odds are
$$
\frac{1}{99} \times 18 \times 18 = \frac{36}{11},
$$
a probability of $36/47 \approx 0.766$. One positive moved us from 1% to 15%; a second, independent positive moves us to 77%.

[^conditional-independence]: This is *conditional independence*, and it is a strong assumption. If the same lab error or the same unusual biology fooled the first test, it may fool the second, and the second result then carries less information than the calculation assumes.

::: remark
Logarithms turn the product in equation [@eq:odds] into a sum. Each piece of evidence adds its log likelihood ratio to the log odds. Evidence with a ratio near one adds almost nothing, however vivid it seems.
:::

## Exercises {#sec:ex-bayes}

1. Repeat [@ex:screening] for a population in which 10% have the disease. What is $\Pr(D \mid +)$?
2. In [@ex:screening], what is the chance that a person who tests negative has the disease?
3. Use [@thm:bayes] to check the value of the 99% specificity curve in [@fig:base-rate] at a prevalence of 1%.
4. Explain in words why a positive result moves the odds by the same factor regardless of the prior, but moves the probability by very different amounts.

# Random variables and expectation {#sec:expectation}

## Random variables and distributions {#sec:random-variables}

Decisions are usually about quantities, such as profit, demand or the number of defective parts, rather than about events. A random variable attaches a number to each outcome.

::: definition {#def:rv title="Random variable"}
A *random variable* is a function $X : \Omega \to \mathbb{R}$. It is *discrete* if it takes finitely or countably many values. Its *probability mass function* is $p_X(x) = \Pr(X = x)$, where $\{X = x\}$ is shorthand for the event $\{\omega \in \Omega : X(\omega) = x\}$.
:::

Two families of discrete random variables appear throughout these notes. A *Bernoulli* random variable with parameter $p$ takes the value 1 with probability $p$ and 0 with probability $1 - p$. It is the indicator of an event: 1 if the event happens, 0 if not. The number of successes in $n$ independent Bernoulli trials, each with success probability $p$, has the *binomial* distribution, written $\operatorname{Bin}(n, p)$, with mass function
$$
\Pr(X = k) = \binom{n}{k} p^k (1 - p)^{n - k}, \qquad k = 0, 1, \ldots, n.
$$ {#eq:binomial}
The binomial coefficient in equation [@eq:binom-coef] counts the orders in which the $k$ successes can occur, and each order has probability $p^k (1-p)^{n-k}$ by independence.

## Expectation {#sec:expectation-def}

::: definition {#def:expectation title="Expectation"}
The *expectation*, or *expected value*, of a discrete random variable $X$ is
$$
\operatorname{E}[X] = \sum_x x \Pr(X = x),
$$ {#eq:expectation}
provided the sum converges absolutely. For a function $g$, $\operatorname{E}[g(X)] = \sum_x g(x) \Pr(X = x)$.
:::

The expectation is a weighted average of the values, with the probabilities as weights. It is the balance point of the distribution. It need not be a value $X$ can take: a fair die has expectation $(1 + 2 + \cdots + 6)/6 = 7/2 = 3.5$.

::: example {#ex:launch title="A product launch"}
A firm must decide whether to launch a product. If demand turns out high, which it judges to have probability 0.3, the launch earns 400 (all amounts in thousands of dollars). If demand is low, the launch loses 100. Not launching earns 0. Let $X$ be the payoff of launching. Then
$$
\operatorname{E}[X] = 0.3 \times 400 + 0.7 \times (-100) = 120 - 70 = 50.
$$
:::

We will return to this launch several times. [@tbl:payoff] collects its payoffs.

::: table {#tbl:payoff}
| Action | High demand (0.3) | Low demand (0.7) | Expected payoff |
|--------|------------------:|-----------------:|----------------:|
| Launch | 400 | −100 | 50 |
| Do not launch | 0 | 0 | 0 |

Payoffs of the launch decision in [@ex:launch], in thousands of dollars.
:::

## Linearity {#sec:linearity}

The most useful property of expectation is that it passes through sums, whether or not the terms are independent.

::: theorem {#thm:linearity title="Linearity of expectation"}
For random variables $X$ and $Y$ with finite expectations and constants $a$ and $b$,
$$
\operatorname{E}[aX + bY] = a \operatorname{E}[X] + b \operatorname{E}[Y].
$$ {#eq:linearity}
:::

::: proof
For discrete $\Omega$, $\operatorname{E}[X] = \sum_{\omega} X(\omega) \Pr(\{\omega\})$, which is equation [@eq:expectation] with the outcomes grouped by the value of $X$. Then
$$
\operatorname{E}[aX + bY] = \sum_{\omega} \bigl(aX(\omega) + bY(\omega)\bigr) \Pr(\{\omega\}) = a \operatorname{E}[X] + b \operatorname{E}[Y],
$$
splitting the sum, which is allowed because both parts converge absolutely.
:::

::: corollary {#cor:binomial-mean title="Mean of the binomial"}
If $X \sim \operatorname{Bin}(n, p)$ then $\operatorname{E}[X] = np$.
:::

::: proof
Write $X = I_1 + \cdots + I_n$, where $I_j$ is the indicator that trial $j$ succeeds. Each $\operatorname{E}[I_j] = 1 \cdot p + 0 \cdot (1 - p) = p$, so by [@thm:linearity] $\operatorname{E}[X] = np$.
:::

Computing the same mean directly from equation [@eq:binomial] takes a page of algebra. Writing a count as a sum of indicators and using linearity is one of the most reliable tricks in probability, and it works even when the indicators are dependent, as they are when cards are drawn without replacement.

## Expected value as a decision rule {#sec:ev-rule}

In [@ex:launch] launching has expected payoff 50 and not launching has expected payoff 0. The *expected value rule* says to choose the action with the higher expected payoff, so the firm launches.

The rule needs a justification, because the firm will see one outcome, not an average: it will gain 400 or lose 100, never gain 50. Two justifications are standard. The first comes from [@sec:lln]: a firm that makes many independent decisions of this kind will, in total, earn close to the sum of their expectations. The second is the theory of expected utility, which shows that a decision maker whose preferences satisfy a few consistency conditions acts as if maximizing the expectation of some utility function of the payoff [@raiffa1968]. Measured in utility rather than dollars, the rule then applies even to a single decision.

::: remark {#rem:risk}
The expected value rule ignores risk. A firm for which a loss of 100 would be ruinous may rationally decline the launch. In utility terms, such a firm has a concave utility function, and the expected utility of launching can be below that of not launching even though the expected payoff is higher. [@sec:variance] introduces the variance, the standard first measure of how spread out a payoff is.
:::

The launch is worth undertaking only when its expected payoff is positive. With a probability $p$ of high demand, the expected payoff is $400p - 100(1 - p) = 500p - 100$, which is positive exactly when $p > 0.2$. The firm's judgment of 0.3 clears this threshold, but not by much. That narrow margin is what will make information valuable in [@sec:voi].

## Exercises {#sec:ex-expectation}

1. Let $X \sim \operatorname{Bin}(10, 0.3)$, the number of successful launches among ten independent ones like [@ex:launch]. Find $\Pr(X = 0)$, $\Pr(X \ge 1)$ and $\Pr(X = 3)$ to four decimal places, and $\operatorname{E}[X]$.
2. Show from [@def:expectation] that $\operatorname{E}[aX + b] = a\operatorname{E}[X] + b$.
3. Draw five cards without replacement. Use indicators and [@thm:linearity] to find the expected number of aces.

# Variance and the law of large numbers {#sec:variance}

## Variance {#sec:variance-def}

Two payoffs can have the same expectation and very different risks. Variance measures how far a random variable typically falls from its mean.

::: definition {#def:variance title="Variance and standard deviation"}
If $X$ has mean $\mu = \operatorname{E}[X]$, its *variance* is
$$
\operatorname{Var}(X) = \operatorname{E}\bigl[(X - \mu)^2\bigr],
$$ {#eq:variance}
and its *standard deviation* is $\operatorname{SD}(X) = \sqrt{\operatorname{Var}(X)}$.
:::

The standard deviation has the same units as $X$, which makes it easier to interpret. The variance has better algebra.

::: proposition {#prop:variance title="Computing the variance"}
$\operatorname{Var}(X) = \operatorname{E}[X^2] - (\operatorname{E}[X])^2$, and $\operatorname{Var}(aX + b) = a^2 \operatorname{Var}(X)$ for constants $a$ and $b$.
:::

::: proof
Expand $(X - \mu)^2 = X^2 - 2\mu X + \mu^2$ and apply [@thm:linearity]: $\operatorname{E}[X^2] - 2\mu^2 + \mu^2 = \operatorname{E}[X^2] - \mu^2$. For the second claim, $aX + b$ has mean $a\mu + b$, so its deviation from its mean is $a(X - \mu)$, whose square has expectation $a^2 \operatorname{Var}(X)$.
:::

::: example {#ex:variances title="Two variances"}
For a fair die, $\operatorname{E}[X^2] = (1 + 4 + 9 + 16 + 25 + 36)/6 = 91/6$, so $\operatorname{Var}(X) = 91/6 - 49/4 = 35/12 \approx 2.917$ and the standard deviation is about 1.708.

For the launch payoff of [@ex:launch], $\operatorname{E}[X^2] = 0.3 \times 400^2 + 0.7 \times 100^2 = 48{,}000 + 7{,}000 = 55{,}000$. The variance is $55{,}000 - 50^2 = 52{,}500$ and the standard deviation is about 229. The typical distance from the mean is more than four times the mean itself.
:::

For sums we need one more fact. If $X$ and $Y$ are independent, then $\operatorname{E}[XY] = \operatorname{E}[X]\operatorname{E}[Y]$; see chapter 7 of Blitzstein and Hwang ([-@blitzstein2019]) for a proof. Expanding the square as in [@prop:variance] then gives
$$
\operatorname{Var}(X_1 + \cdots + X_n) = \operatorname{Var}(X_1) + \cdots + \operatorname{Var}(X_n)
$$ {#eq:var-sum}
for independent $X_1, \ldots, X_n$. Unlike equation [@eq:linearity], this needs independence: the cross terms $\operatorname{E}[(X_i - \mu_i)(X_j - \mu_j)]$ vanish only then, or more generally when the variables are uncorrelated. Applied to indicators, equation [@eq:var-sum] shows that a $\operatorname{Bin}(n, p)$ variable has variance $np(1 - p)$.

## Two inequalities {#sec:inequalities}

Variance controls how likely large deviations are. The next two results make that precise using nothing but the mean and the variance.

::: lemma {#lem:markov title="Markov's inequality"}
If $X \ge 0$ and $a > 0$, then $\Pr(X \ge a) \le \operatorname{E}[X]/a$.
:::

::: proof
Let $I$ be the indicator of $\{X \ge a\}$. Since $X \ge 0$, we have $aI \le X$ at every outcome: if $I = 1$ then $X \ge a$, and if $I = 0$ the left side is 0. Taking expectations, $a \Pr(X \ge a) \le \operatorname{E}[X]$.
:::

::: theorem {#thm:chebyshev title="Chebyshev's inequality"}
If $X$ has mean $\mu$ and finite variance $\sigma^2$, then for every $k > 0$
$$
\Pr\bigl(\lvert X - \mu \rvert \ge k\bigr) \le \frac{\sigma^2}{k^2}.
$$ {#eq:chebyshev}
:::

::: proof
The event $\lvert X - \mu \rvert \ge k$ is the event $(X - \mu)^2 \ge k^2$. Apply [@lem:markov] to the nonnegative variable $(X - \mu)^2$, whose expectation is $\sigma^2$.
:::

Chebyshev's inequality holds for every distribution with a finite variance, which is its strength and its weakness. It is never badly wrong, but it is rarely tight. With $k = 2\sigma$ it says that at most a quarter of the probability lies two or more standard deviations from the mean. For the normal distribution of [@sec:normal] the true figure is about 5%.

## The weak law of large numbers {#sec:lln}

Suppose we repeat an experiment many times, independently, and average the results. Intuition says the average should settle down near the expectation. The weak law of large numbers proves it.

::: theorem {#thm:lln title="Weak law of large numbers"}
Let $X_1, X_2, \ldots$ be independent random variables with the same distribution, mean $\mu$ and finite variance $\sigma^2$. Let $\bar{X}_n = (X_1 + \cdots + X_n)/n$. Then for every $\varepsilon > 0$,
$$
\Pr\bigl(\lvert \bar{X}_n - \mu \rvert \ge \varepsilon\bigr) \le \frac{\sigma^2}{n \varepsilon^2} \to 0 \quad \text{as } n \to \infty.
$$ {#eq:lln}
:::

::: proof
By [@thm:linearity], $\operatorname{E}[\bar{X}_n] = \mu$. By equation [@eq:var-sum] and [@prop:variance], $\operatorname{Var}(\bar{X}_n) = n\sigma^2/n^2 = \sigma^2/n$. Apply [@thm:chebyshev] to $\bar{X}_n$ with $k = \varepsilon$.
:::

The proof shows more than the statement. The standard deviation of the average is $\sigma/\sqrt{n}$, so to halve the typical error we need four times as many observations. That square root is one of the most important facts in applied statistics, and [@sec:clt] will refine it.

::: chart {#fig:lln type=line data=running_mean.csv x=rolls y="Run 1,Run 2,Run 3" y-min=2 x-label="Number of rolls" y-label="Average of the rolls so far" hline="3.5: expected value 3.5"}
Running averages of three independent sequences of 1,000 simulated rolls of a fair die. Early averages wander widely; by 1,000 rolls all three are within 0.05 of 3.5.
:::

[@fig:lln] shows the law at work on simulated die rolls. After ten rolls the three running averages are 3.9, 3.7 and 2.7. After a hundred they are 3.53, 3.62 and 3.25, and after a thousand they are 3.547, 3.490 and 3.465. The paths differ, but all of them close in on 3.5.

::: example {#ex:chebyshev-dice title="How many rolls?"}
For the average of 1,000 die rolls, equation [@eq:lln] with $\sigma^2 = 35/12$ and $\varepsilon = 0.2$ gives
$$
\Pr\bigl(\lvert \bar{X}_{1000} - 3.5 \rvert \ge 0.2\bigr) \le \frac{35/12}{1000 \times 0.04} \approx 0.073.
$$
The bound is safe but loose. The standard deviation of the average is $\sqrt{35/12000} \approx 0.054$, so a deviation of 0.2 is about 3.7 standard deviations, and the normal approximation of [@sec:normal] puts its probability near 0.0002.
:::

## What the law does and does not say {#sec:lln-meaning}

The law of large numbers justifies the expected value rule for a decision maker who faces many similar, independent decisions. Suppose the firm of [@ex:launch] makes 25 independent launches of this kind. The total payoff has mean $25 \times 50 = 1{,}250$ and, by equation [@eq:var-sum], standard deviation $\sqrt{25} \times 229.1 \approx 1{,}146$. The average payoff per launch has mean 50 and standard deviation about 45.8, a fifth of the standard deviation of a single launch. Averaging over many bets shrinks the risk of each.

The law says nothing about a single decision, and it does not say that luck evens out. After a run of low die rolls, the next roll is still a fair die. The average recovers because later rolls swamp the early ones, not because the die compensates.[^gambler] The proof above also needs a finite variance (stronger versions need only a finite mean) and independent trials, and with strong dependence the average can fail to settle at the mean. Twenty-five launches that all depend on the same economy are closer to one large bet than to twenty-five small ones.

[^gambler]: The belief that a fair die is "due" for a six after a long run without one is called the gambler's fallacy. Chapter III of Feller ([-@feller1968]), on fluctuations in coin tossing, shows how far intuition about runs of luck can be from the truth.

## Exercises {#sec:ex-variance}

1. Show that a Bernoulli random variable with parameter $p$ has variance $p(1 - p)$. For which $p$ is the variance largest?
2. How many rolls of a fair die does [@thm:lln] require to guarantee $\Pr(\lvert \bar{X}_n - 3.5 \rvert \ge 0.1) \le 0.05$?
3. Give an example of a nonnegative random variable for which Markov's inequality, [@lem:markov], holds with equality for a particular $a$.

# The normal approximation {#sec:normal}

## The normal distribution {#sec:normal-dist}

The law of large numbers tells us that averages converge. To decide how much to trust an average after a finite number of trials, we need the shape of its distribution, and that shape is almost always the same: the normal curve.

::: definition {#def:normal title="Normal distribution"}
A continuous random variable $Y$ has the *normal distribution* with mean $\mu$ and variance $\sigma^2 > 0$, written $Y \sim N(\mu, \sigma^2)$, if for all $a < b$
$$
\Pr(a < Y \le b) = \int_a^b \frac{1}{\sigma\sqrt{2\pi}} \exp\left(-\frac{(y - \mu)^2}{2\sigma^2}\right) dy.
$$ {#eq:normal}
The *standard normal* distribution is $N(0, 1)$, and its cumulative distribution function is written $\Phi(z) = \Pr(Z \le z)$.
:::

If $Y \sim N(\mu, \sigma^2)$, then $Z = (Y - \mu)/\sigma$ is standard normal, so every normal probability reduces to a value of $\Phi$. The integral in equation [@eq:normal] has no closed form, and $\Phi$ is computed numerically. Two values are worth remembering: about 68% of the probability lies within one standard deviation of the mean, and $\Pr(\lvert Z \rvert \ge 1.96) \approx 0.05$.

## The central limit theorem {#sec:clt}

::: theorem {#thm:clt title="Central limit theorem"}
Let $X_1, X_2, \ldots$ be independent with the same distribution, mean $\mu$ and finite variance $\sigma^2 > 0$, and let $S_n = X_1 + \cdots + X_n$. Then for every real $z$,
$$
\Pr\left(\frac{S_n - n\mu}{\sigma\sqrt{n}} \le z\right) \to \Phi(z) \quad \text{as } n \to \infty.
$$ {#eq:clt}
:::

We do not prove [@thm:clt] here; chapter 5 of Grimmett and Stirzaker ([-@grimmett2001]) gives a proof with characteristic functions, and chapter 10 of Blitzstein and Hwang ([-@blitzstein2019]) one with moment generating functions. The remarkable part is that the limit does not depend on the distribution of the $X_i$. Die rolls, launch payoffs and coin tosses all produce sums whose standardized distribution approaches the same curve.

The theorem is a limit, and it does not say how large $n$ must be. The answer depends on the shape of the distribution of each $X_i$. Symmetric distributions converge quickly; skewed ones, like the launch payoff with its rare large gain, need many more terms.

## Approximating the binomial {#sec:binomial-approx}

A binomial variable is a sum of $n$ independent indicators, so [@thm:clt] applies to it directly. This special case, the de Moivre-Laplace theorem, was known long before the general result.

::: corollary {#cor:demoivre title="Normal approximation to the binomial"}
If $S \sim \operatorname{Bin}(n, p)$ with $n$ large and $p$ not too close to 0 or 1, then $S$ is approximately $N\bigl(np,\ np(1 - p)\bigr)$. For integers $a \le b$,
$$
\Pr(a \le S \le b) \approx \Phi\left(\frac{b + \tfrac12 - np}{\sqrt{np(1-p)}}\right) - \Phi\left(\frac{a - \tfrac12 - np}{\sqrt{np(1-p)}}\right).
$$ {#eq:continuity}
:::

The half units in equation [@eq:continuity] are the *continuity correction*. A binomial variable puts its probability on whole numbers, and a smooth curve spreads the probability of the integer $k$ over the interval from $k - \frac12$ to $k + \frac12$. Leaving out the correction can matter a great deal when the standard deviation is small.

::: example {#ex:launch-total title="Will 25 launches lose money?"}
Return to the 25 independent launches of [@sec:lln-meaning], and let $K \sim \operatorname{Bin}(25, 0.3)$ be the number that meet high demand. The total payoff is $400K - 100(25 - K) = 500K - 2{,}500$, which is negative exactly when $K \le 4$. Summing equation [@eq:binomial] for $k = 0, \ldots, 4$ gives the exact probability, 0.0905.

$K$ has mean 7.5 and standard deviation $\sqrt{25 \times 0.3 \times 0.7} \approx 2.291$. Using the normal curve for $\Pr(K < 5)$ without a correction gives $\Phi(-1.091) \approx 0.138$, too large by half. With the correction, equation [@eq:continuity] gives $\Phi\bigl((4.5 - 7.5)/2.291\bigr) = \Phi(-1.309) \approx 0.095$, close to the truth.
:::

## An overbooking decision {#sec:overbooking}

Airlines sell more tickets than they have seats because some passengers do not show up. The decision is how many to sell, and the normal approximation makes the trade-off visible.

::: example {#ex:overbooking title="Selling 215 tickets for 200 seats"}
A flight has 200 seats. Each ticket holder shows up with probability 0.9, independently of the others. The airline sells 215 tickets. The number who show, $S$, is $\operatorname{Bin}(215, 0.9)$, with mean $193.5$, variance $215 \times 0.9 \times 0.1 = 19.35$ and standard deviation about 4.399. The flight is overbooked when $S \ge 201$. By equation [@eq:continuity],
$$
\Pr(S \ge 201) \approx 1 - \Phi\left(\frac{200.5 - 193.5}{4.399}\right) = 1 - \Phi(1.591) \approx 0.056.
$$
The exact binomial probability is 0.0496. Without the continuity correction the approximation would be 0.070.
:::

::: chart {#fig:shows type=line data=shows.csv x=shows y=Binomial,Normal x-label="Ticket holders who show up" y-label="Probability" vline="200.5: seats"}
Distribution of the number of passengers who show up when 215 tickets are sold, with the approximating normal density. The flight is overbooked to the right of the line.
:::

[@fig:shows] compares the binomial probabilities with the normal density. The fit is good near the center. In the right tail, which is the part the airline cares about, the normal curve sits slightly above the binomial, because $\operatorname{Bin}(215, 0.9)$ is a little skewed to the left: it can fall far below its mean but cannot exceed 215.

To choose how many tickets to sell, the airline needs a payoff. Suppose each ticket earns a nonrefundable fare of 300 dollars, and each passenger who shows up and finds no seat costs the airline 800 dollars in compensation. Selling $m$ tickets then has expected net revenue
$$
300m - 800\,\operatorname{E}\bigl[\max(S_m - 200,\ 0)\bigr],
$$ {#eq:overbooking}
where $S_m \sim \operatorname{Bin}(m, 0.9)$. [@tbl:overbooking] evaluates this for several values of $m$.

The expected net revenue peaks at 221 tickets, and a marginal argument explains why. Selling ticket $m + 1$ adds 300 dollars for sure. It costs 800 dollars only if its holder shows up and at least 200 of the first $m$ holders do too, which happens with probability $0.9 \Pr(S_m \ge 200)$. The extra ticket is worth selling while $300 > 800 \times 0.9 \Pr(S_m \ge 200)$. At $m = 220$ the right side is about 272 dollars, so the 221st ticket is worth selling; at $m = 221$ it is about 330 dollars, so the 222nd is not.

::: table {#tbl:overbooking src=overbooking.csv}
Overbooking with 200 seats, a show-up probability of 0.9, a fare of 300 dollars and a cost of 800 dollars per bumped passenger. The normal column uses the continuity correction.
:::

::: remark
At the best choice the flight is overbooked more than a third of the time. Whether that is acceptable is not a probability question. The 800 dollar cost stands in for everything the airline dislikes about bumping passengers, including lost goodwill; if that cost is set too low, the arithmetic will recommend a policy that customers hate.
:::

## Exercises {#sec:ex-normal}

1. Verify the normal approximation in the row for 220 tickets of [@tbl:overbooking].
2. A fair coin is tossed 400 times. Use [@cor:demoivre] to approximate the probability of at least 220 heads.
3. Show that $\operatorname{E}[\max(S_m - 200, 0)]$ increases by $0.9 \Pr(S_m \ge 200)$ when one more ticket is sold, and so derive the marginal rule in [@sec:overbooking].

# The expected value of information {#sec:voi}

Return to the launch of [@ex:launch]. The firm judges the chance of high demand to be 0.3, which makes launching worth 50 in expectation. Before committing, it could commission a market study. How much should it be willing to pay for one?

The answer is a comparison of two expected values. Without the study, the firm takes the best action under its current beliefs. With the study, it will see the result, update its beliefs by Bayes' rule, and then take the best action under the updated beliefs. The difference between the two, computed before the study is run, is the *expected value of sample information*. Raiffa ([-@raiffa1968]) develops this way of thinking at length, and Howard ([-@howard1966]) called it information value theory.

To state it generally, let $\theta$ be the unknown state, $a$ an action chosen from a finite set, and $u(a, \theta)$ the payoff. The value of deciding now is
$$
V_0 = \max_a \operatorname{E}\bigl[u(a, \theta)\bigr].
$$ {#eq:v0}
For the launch, $V_0 = \max(50, 0) = 50$.

## Perfect information {#sec:evpi}

The easiest case is a clairvoyant who will tell us $\theta$ before we act.

::: definition {#def:evpi title="Expected value of perfect information"}
The *expected value of perfect information* is
$$
\operatorname{EVPI} = \operatorname{E}\Bigl[\max_a u(a, \theta)\Bigr] - V_0.
$$ {#eq:evpi}
:::

With perfect information the firm launches only when demand will be high. It earns 400 with probability 0.3 and 0 otherwise, so the first term of equation [@eq:evpi] is $0.3 \times 400 = 120$, and $\operatorname{EVPI} = 120 - 50 = 70$. No study, however good, can be worth more than 70 thousand dollars to this firm. That makes EVPI a useful first screen: if it is smaller than the cost of any available study, there is nothing more to compute.

The value of perfect information depends on the prior. With a probability $p$ of high demand, perfect information is worth $400p$ in expectation and deciding now is worth $\max(0, 500p - 100)$, so
$$
\operatorname{EVPI}(p) = 400p - \max(0,\ 500p - 100).
$$
This rises from 0 at $p = 0$ to a peak of 80 at the break-even prior $p = 0.2$, then falls back to 0 at $p = 1$. Information is most valuable when the decision is a close call, and worth nothing when we are already sure.

## Imperfect information {#sec:evsi}

Real studies make mistakes. Suppose the market study returns a favorable report with probability 0.8 when demand will be high and with probability 0.2 when it will be low.

::: definition {#def:evsi title="Expected value of sample information"}
Let $Y$ be an observation whose distribution depends on $\theta$. The *expected value of sample information* is
$$
\operatorname{EVSI} = \operatorname{E}_Y\Bigl[\max_a \operatorname{E}\bigl[u(a, \theta) \mid Y\bigr]\Bigr] - V_0.
$$ {#eq:evsi}
:::

The inner expectation is the posterior expected payoff of action $a$ after seeing $Y$; the firm takes the best action for each possible report; the outer expectation averages over the reports it might receive.

::: example {#ex:study title="Valuing the market study"}
By the law of total probability, the report is favorable with probability $0.3 \times 0.8 + 0.7 \times 0.2 = 0.24 + 0.14 = 0.38$. By Bayes' rule, a favorable report raises the chance of high demand to $0.24/0.38 = 12/19 \approx 0.632$, and an unfavorable one lowers it to $0.06/0.62 = 3/31 \approx 0.097$.

After a favorable report, launching is worth $(0.24 \times 400 - 0.14 \times 100)/0.38 = 82/0.38 \approx 215.8$, so the firm launches. After an unfavorable report, launching is worth $(0.06 \times 400 - 0.56 \times 100)/0.62 = -32/0.62 \approx -51.6$, so the firm does not launch and earns 0. Before the study, the firm can expect
$$
0.38 \times 215.8 + 0.62 \times 0 = 82,
$$
and the study is worth $\operatorname{EVSI} = 82 - 50 = 32$. The firm should pay up to 32 thousand dollars for it, less than half the 70 that perfect information would be worth.
:::

::: diagram {#fig:tree direction=right caption="The launch decision with the option of a market study. Probabilities are on the arrows, expected payoffs in thousands of dollars in the boxes."}
skip = "Decide now"
study = "Run the study"
fav = "Favorable report"
unf = "Unfavorable report"
skip -> "Launch: 50"
study -> fav: "0.38"
study -> unf: "0.62"
fav -> "Launch: 215.8"
unf -> "Do not launch: 0"
:::

[@fig:tree] lays out the two routes. The study is worth running because the two reports lead to different actions. That is the general principle, and the next section proves it.

## When information is worth buying {#sec:when}

::: theorem {#thm:evsi-bounds title="Bounds on the value of information"}
For any observation $Y$, $0 \le \operatorname{EVSI} \le \operatorname{EVPI}$.
:::

::: proof
For the lower bound, fix any action $a'$. For each value of $Y$, $\max_a \operatorname{E}[u(a, \theta) \mid Y] \ge \operatorname{E}[u(a', \theta) \mid Y]$. Taking expectations over $Y$, the first term of equation [@eq:evsi] is at least $\operatorname{E}[u(a', \theta)]$. This holds for every $a'$, so the first term is at least $V_0$.

For the upper bound, $u(a, \theta) \le \max_b u(b, \theta)$ for every $a$, so $\operatorname{E}[u(a, \theta) \mid Y] \le \operatorname{E}[\max_b u(b, \theta) \mid Y]$, and the same holds for the maximum over $a$. Taking expectations over $Y$ and using the law of total probability in the form $\operatorname{E}\bigl[\operatorname{E}[W \mid Y]\bigr] = \operatorname{E}[W]$, the first term of equation [@eq:evsi] is at most the first term of equation [@eq:evpi].
:::

The lower bound says that free information never hurts an expected value maximizer: in the worst case it can be ignored. The upper bound says that no study is worth more than knowing the answer.

::: proposition {#prop:no-change title="Information that cannot change the decision"}
If one action $a^*$ is optimal after every possible value of $Y$, then $\operatorname{EVSI} = 0$.
:::

::: proof
If $a^*$ is optimal for every $Y$, the first term of equation [@eq:evsi] equals $\operatorname{E}_Y\bigl[\operatorname{E}[u(a^*, \theta) \mid Y]\bigr] = \operatorname{E}[u(a^*, \theta)] \le V_0$. Combined with [@thm:evsi-bounds], $\operatorname{EVSI} = 0$.
:::

For the launch, the study changes the decision only when a favorable report leads to launching and an unfavorable one does not. A favorable report leads to launching when $320p > 20(1 - p)$, that is $p > 1/17 \approx 0.059$. An unfavorable report leads to not launching when $80p < 80(1 - p)$, that is $p < 1/2$. Outside the interval from $1/17$ to $1/2$ the study cannot change what the firm does, and by [@prop:no-change] it is worth nothing.

::: chart {#fig:voi type=line data=value_of_information.csv x=p y="Perfect information,The market study" x-label="Prior probability of high demand" y-label="Expected value (thousands of dollars)" vline="0.3: the firm's prior"}
The value of perfect information and of the market study as functions of the prior. Both peak at the break-even prior of 0.2, where perfect information is worth 80 and the study 48. The study is worth something only for priors between 1/17 and 1/2.
:::

[@fig:voi] plots both values against the prior. The market study curve always lies below the perfect information curve, as [@thm:evsi-bounds] requires, and is zero outside the interval just found. At the firm's prior of 0.3 the two curves stand at 70 and 32, the values of [@sec:evpi] and [@ex:study].

::: insight {title="Three questions before buying information"}
Could the information change what I would do? If not, it is worth nothing to this decision, however interesting it is. If it could, how close is the decision now? Value peaks at the break-even point. And how reliable is the source? A study's value lies between zero and the value of perfect information, and it approaches the upper end only as its errors become rare.
:::

The framework has limits worth stating. It assumes the decision maker can state a prior and the error rates of the study, and the answer is only as good as those inputs. It values information only through the decision at hand; a study may have other uses that this calculation ignores. And it uses expected payoff, so the cautions of [@rem:risk] apply here as well. Within those limits it turns a vague question, "should we learn more first?", into a number that can be compared with a price.

## Exercises {#sec:ex-voi}

1. A better study reports correctly 90% of the time in both states: favorable with probability 0.9 under high demand and unfavorable with probability 0.9 under low demand. Find its EVSI for the firm with prior 0.3.
2. Derive the formula for $\operatorname{EVPI}(p)$ in [@sec:evpi] and show that its maximum is 80, at $p = 0.2$.
3. Show that the market study of [@ex:study] is worth 48 to a firm whose prior is 0.2.
4. A colleague argues that the study is worthless because its report is wrong 20% of the time. Using [@ex:study], explain what is wrong with that argument.

::: appendix

# Answers to selected exercises {#app:answers}

The answers are grouped by the exercise section they belong to, and numbered as the exercises are.

**Exercises of [@sec:ex-events]**

- *1.* The complement is "no six in four rolls", with probability $(5/6)^4 = 625/1296$. The answer is $671/1296 \approx 0.5177$, so the bet is slightly favorable.
- *3.* By part 3 of [@thm:basic], $\Pr(A \cup B) = \Pr(A) + \Pr(B) - \Pr(A \cap B)$, and the last term is not negative. Equality holds exactly when $\Pr(A \cap B) = 0$.

**Exercises of [@sec:ex-conditional]**

- *1.* $\frac{4}{52} \times \frac{3}{51} = \frac{1}{221}$.
- *2.* $\Pr(A \cap B^c) = \Pr(A) - \Pr(A \cap B) = \Pr(A) - \Pr(A)\Pr(B) = \Pr(A)\Pr(B^c)$.
- *3.* All three fail with probability $0.1^3 = 0.001$, so at least one delivers with probability 0.999.

**Exercises of [@sec:ex-bayes]**

- *1.* $\Pr(+) = 0.1 \times 0.9 + 0.9 \times 0.05 = 0.135$ and $\Pr(D \mid +) = 0.09/0.135 = 2/3$.
- *2.* $\Pr(D \mid -) = (0.01 \times 0.1)/(0.01 \times 0.1 + 0.99 \times 0.95) = 0.001/0.9415 = 2/1883 \approx 0.0011$.
- *3.* $0.009/(0.009 + 0.99 \times 0.01) = 0.009/0.0189 = 10/21 \approx 0.476$, the 47.6% in the caption of [@fig:base-rate].

**Exercises of [@sec:ex-expectation]**

- *1.* $\Pr(X = 0) = 0.7^{10} \approx 0.0282$, so $\Pr(X \ge 1) \approx 0.9718$. Next, $\Pr(X = 3) = \binom{10}{3} 0.3^3\, 0.7^7 \approx 0.2668$, and $\operatorname{E}[X] = 10 \times 0.3 = 3$.
- *3.* Each of the five cards is an ace with probability $4/52$, so the expected number is $5 \times 4/52 = 5/13$.

**Exercises of [@sec:ex-variance]**

- *1.* $\operatorname{E}[X^2] = \operatorname{E}[X] = p$, so the variance is $p - p^2 = p(1 - p)$, largest at $p = 1/2$.
- *2.* We need $(35/12)/(n \times 0.01) \le 0.05$, that is $n \ge 5833.3$, so 5,834 rolls.
- *3.* Let $X$ equal $a$ with probability $q$ and 0 otherwise. Then $\Pr(X \ge a) = q = \operatorname{E}[X]/a$.

**Exercises of [@sec:ex-normal]**

- *1.* With 220 tickets, $S$ has mean 198 and standard deviation $\sqrt{19.8} \approx 4.450$, so the approximation is $1 - \Phi\bigl((200.5 - 198)/4.450\bigr) = 1 - \Phi(0.562) \approx 0.287$.
- *2.* The number of heads has mean 200 and standard deviation 10, so $\Pr(S \ge 220) \approx 1 - \Phi(1.95) \approx 0.026$. The exact value is 0.0255.

**Exercises of [@sec:ex-voi]**

- *1.* Launching after a favorable report contributes $0.27 \times 400 - 0.07 \times 100 = 108 - 7 = 101$ to the expected payoff. After an unfavorable report, launching would contribute $0.03 \times 400 - 0.63 \times 100 = -51$, so the firm does not launch. The firm can expect 101, and $\operatorname{EVSI} = 101 - 50 = 51$.
- *3.* At $p = 0.2$ deciding now is worth 0. The favorable branch contributes $0.2 \times 0.8 \times 400 - 0.8 \times 0.2 \times 100 = 64 - 16 = 48$, and the unfavorable branch leads to not launching, so $\operatorname{EVSI} = 48$.
- *4.* The value of a study depends on whether its reports change the decision, not on whether it is ever wrong. This study changes the decision, and even with its errors it is worth 32.

:::
