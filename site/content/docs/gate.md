---
title: Ways past the gate
weight: 4
---

This page lists each known way a change could pass the gate. The *gate* is the command `whyshelf gate`: it fails a build in CI when an *approval* no longer holds. An approval is a record that a person read a document and decided it holds.

For each way, the page says whether the gate fails the change or a *decision* of the project leaves the way open. A decision is a document in which the whyshelf project records a choice and its reasons.

## The gate and its answer

The manual's section [The gate on a change]({{< reference-url >}}#the-gate-on-a-change) describes the parts of the answer of `whyshelf gate`.

## How to read the list

Each row is one way past the gate. A test of whyshelf makes the change of each row on a small project and runs `whyshelf gate` on it. The test fails when the gate gives another answer than the row. The table comes from the same list as the test.

- **fails**: the gate fails the change. The column Parts that fail names the parts of the answer that fail.
- **passes**: the gate lets the change through on purpose. The column Why links the decision that says why the project leaves this way open.

## The list

{{< gate-scenarios >}}

## Report a new way

If you find another way past the gate, add it to the list first, as the guide for contributors says in [A way past the gate](https://github.com/ynishi/whyshelf/blob/main/CONTRIBUTING.md#a-way-past-the-gate).
