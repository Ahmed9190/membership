# Specification: Subscription Freeze Command Handler

## Overview
This track implements the core logic for the "Freeze Subscription" workflow. It establishes the Command Handler layer, implements the transactional logic for freezing a subscription, shifts subsequent slots in the queue, and ensures all state changes are captured via domain events and the outbox pattern.

## Requirements

### 1. Command Definition
- Define `FreezeSubscription` command struct:
  - `subscription_id`: UUID
  - `actor_id`: UUID
  - `reason`: String
  - `correlation_id`: UUID

### 2. Command Handler Layer
- Implement a `CommandHandler` trait (or similar abstraction) to standardize execution.
- Implement `FreezeSubscriptionHandler` that:
  1.  **Validates:** Checks rate limits (mocked for now), permissions (owner/admin), and business rules (`can_freeze`).
  2.  **Locks:** Acquires a pessimistic lock on the subscription row.
  3.  **Executes Transaction:**
      -   Verifies state is `ACTIVE`.
      -   Calculates affected subscriptions (slots to shift).
      -   Generates `SubscriptionFrozen` and `SlotsShifted` events.
      -   Updates subscription status to `FROZEN`.
      -   Decrements `slot_index` for affected subscriptions (Shift Left).
      -   Inserts events into `subscription_events`.
      -   Inserts events into `outbox`.
      -   Updates `slot_queue_state` (if table exists, otherwise skip/create).

### 3. Domain Events
- Define event structs:
  - `SubscriptionFrozen`: `frozen_at`, `frozen_by`, `reason`, `original_slot_index`.
  - `SlotsShifted`: `queue_id`, `affected_subscriptions` (list of old/new slots), `shift_direction`.

### 4. Outbox Integration
- Ensure that the transaction includes writing to the `outbox` table.

## Success Criteria
- **Transactional Integrity:** Either all updates (status change, slot shift, event log, outbox) happen, or none do.
- **Concurrency:** Optimistic locking (version check) or pessimistic locking prevents race conditions.
- **Auditability:** Every freeze operation produces a corresponding event in the event store.
- **Correctness:** Slot indices are updated correctly (no gaps created, order preserved).
