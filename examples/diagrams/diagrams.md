---
title: Diagrams for a first course in categories
author: Amatl examples
kind: notes
---

These notes draw the standard diagrams of a first course. Each one is
written in the language of tikz-cd, inside display math.

# Squares and triangles

A natural transformation $\eta \colon F \Rightarrow G$ is a family of arrows
$\eta_X$ such that [@eq:natural] commutes for every $f \colon X \to Y$.

$$
\begin{tikzcd}
F(X) \arrow[r, "\eta_X"] \arrow[d, "F(f)"'] & G(X) \arrow[d, "G(f)"] \\
F(Y) \arrow[r, "\eta_Y"']                   & G(Y)
\end{tikzcd}
$$ {#eq:natural}

The free group on a set $S$ is known by its maps out. Every function $f$ to
a group $H$ extends along $\iota$ to one homomorphism.

$$
\begin{tikzcd}
S \arrow[r, hook, "\iota"] \arrow[dr, "f"'] & F(S) \arrow[d, dashed, "\exists!\, \bar f"] \\
                                            & H
\end{tikzcd}
$$

# Limits

::: definition {#def:pullback title="Pullback"}
The square in [@eq:pullback] is a *pullback* when every pair $(x, y)$ with
$f x = g y$ factors through $X \times_Z Y$ by exactly one arrow.
:::

$$
\begin{tikzcd}
T \arrow[drr, bend left, "x"] \arrow[ddr, bend right, "y"'] \arrow[dr, dotted, "{(x,y)}" description] & & \\
  & X \times_Z Y \arrow[r, "p"] \arrow[d, "q"'] \arrow[dr, phantom, "\lrcorner", very near start] & X \arrow[d, "f"] \\
  & Y \arrow[r, "g"'] & Z
\end{tikzcd}
$$ {#eq:pullback}

An equalizer is the limit of a parallel pair.

$$
\begin{tikzcd}
E \arrow[r, hook, "e"] & X \arrow[r, shift left, "f"] \arrow[r, shift right, "g"'] & Y
\end{tikzcd}
$$

# Adjunctions

The left adjoint $F$ goes on top. A phantom arrow puts $\perp$ between the
two categories.

$$
\begin{tikzcd}[column sep=large]
\mathcal{C} \arrow[r, bend left, "F"] \arrow[r, phantom, "\perp"] & \mathcal{D} \arrow[l, bend left, "G"]
\end{tikzcd}
$$

# Exact sequences

A map between two short exact sequences is a ladder. In the five lemma, if
$\alpha$ and $\gamma$ are isomorphisms, so is $\beta$.

$$
\begin{tikzcd}
0 \rar & A \rar[tail, "i"] \dar["\alpha"] & B \rar[two heads, "p"] \dar["\beta"] & C \rar \dar["\gamma"] & 0 \\
0 \rar & A' \rar[tail, "i'"']             & B' \rar[two heads, "p'"']            & C' \rar                & 0
\end{tikzcd}
$$

# A cube

An arrow in front of another takes `crossing over`, which opens a gap in the
one behind.

$$
\begin{tikzcd}[row sep=small, column sep=small]
& A' \arrow[rr, "f'"] \arrow[dd] \arrow[dl] & & B' \arrow[dd, "h'"] \arrow[dl] \\
A \arrow[rr, crossing over, "f" near start] \arrow[dd, "g"'] & & B \\
& C' \arrow[rr] \arrow[dl] & & D' \arrow[dl] \\
C \arrow[rr, "k"'] & & D \arrow[from=uu, crossing over]
\end{tikzcd}
$$

# Step by step

With `transition=morph`, objects and arrows that appear in both frames move
to their new places.

:::: animation {#fig:compose transition=morph caption="Composition fills in the long side."}
::: frame {title="Two arrows"}
$$
\begin{tikzcd}
A \arrow[r, "f"] & B \arrow[r, "g"] & C
\end{tikzcd}
$$
:::
::: frame {title="Their composite"}
$$
\begin{tikzcd}
A \arrow[r, "f"] \arrow[dr, dashed, "g \circ f"'] & B \arrow[d, "g"] \\
                                                  & C
\end{tikzcd}
$$
:::
::::
