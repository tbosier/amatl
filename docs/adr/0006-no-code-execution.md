# 6. Documents do not run code

Status: accepted

## Context

Notebook formats run code to make their figures. That makes a document
depend on an environment, and it means opening someone else's document
can run their code.

## Decision

Amatl documents cannot execute anything. Data come in as CSV files or
Markdown tables. File paths must stay inside the document's folder. SVG
images are cleaned of scripts, event handlers and outside references. The
web page allows only its own script.

## Consequences

Building a document is safe and gives the same result every time. Analysis
happens elsewhere (a script, a notebook) and hands Amatl its results as
files, which also keeps the numbers in the text traceable to the script
that made them.
