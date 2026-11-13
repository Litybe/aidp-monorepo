# Epic — Support multi-currency orders

Today, OrderService accepts an arbitrary `Currency` string but does no validation, no FX conversion, and no display formatting per locale. We want to support EUR, GBP, USD as first-class currencies, with conversion to a canonical EUR for reporting and locale-aware display in API responses.

## Goals

- Reject unsupported currencies on POST /orders.
- Convert non-EUR amounts to EUR at write time using a configurable rate provider.
- Return amounts in the original currency on GET, but include `amountEur` field.

## Out of scope

- Real-time FX (use static rates from config for now).
- Refund currency handling (separate epic).

## Constraints

- Must not break existing `Order` API consumers.
- Decision logged as ADR.
