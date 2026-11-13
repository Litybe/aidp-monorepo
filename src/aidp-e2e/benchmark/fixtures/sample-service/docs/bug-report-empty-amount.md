# Bug report — POST /orders crashes on empty amount

A user reported that submitting an order with `amount: ""` returns 500. Stack trace points to `AmountParser.Parse`. Expected: 422 with a clear message, or treat empty as 0 (TBD).

Repro:
1. POST /orders with body `{"customerId":"c1","amount":"","currency":"EUR"}`
2. Observe 500 response.

Steps to reproduce attached. No data loss observed.
