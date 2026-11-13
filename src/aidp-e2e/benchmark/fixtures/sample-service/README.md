# sample-service (benchmark fixture)

A minimal, deliberately-flawed multi-language repo used by `aidp-bench` to compare v3 vs v4 pipelines.

- `src/OrderService/` — .NET 8 Web API (orders + amounts).
- `lambdas/refund-handler/` — TypeScript AWS Lambda (refund processing).
- `tests/OrderService.Tests/` — xUnit tests.
- `lambdas/refund-handler/tests/` — Jest tests.
- `docs/` — README + ADRs.

The repo is intentionally seeded with bugs and missing features keyed by scenario id (see `benchmark/scenarios/`).
