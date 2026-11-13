# ADR-001 — Event-driven refund flow

- Status: accepted
- Decision: Refunds triggered via SNS topic `refund-requested`. Lambda handler subscribes.
- Consequences: requires idempotency since SNS may redeliver. Logs structured JSON for Datadog.
