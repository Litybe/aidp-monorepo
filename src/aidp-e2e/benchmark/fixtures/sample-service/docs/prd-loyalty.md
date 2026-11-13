# PRD — Loyalty points for OrderService customers

## Vision

Reward repeat customers with points earned on each completed order, redeemable as discount on future orders. Encourage retention without complex tier system.

## Audience

Existing customers placing 2+ orders per quarter.

## Success criteria

- 30% of returning customers redeem at least once within first 90 days.
- No more than 1% increase in p95 order latency.

## Constraints

- Must not break existing Order schema for non-loyalty customers.
- Points have monetary value; auditability is non-negotiable.
- GDPR: customer consent required to enroll.

## Open questions (intentional)

- Earn rate (1 point / EUR? / order?)
- Expiration policy?
- Tier or flat?
