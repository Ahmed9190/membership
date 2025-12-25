# Specification: Unfreeze Subscription Workflow

## Overview
Implement the logic to transition a subscription from `Frozen` to `Active` (Unfreeze). This involves calculating the total freeze duration, extending the subscription's expiration date, and restoring the subscription to a valid slot in the queue.

## Functional Requirements

### 1. Command Handling (`UnfreezeSubscription`)
- **Input:** `subscription_id`, `actor_id`, `reason`, `correlation_id`.
- **Validation:**
    - Subscription must exist.
    - Status must be `Frozen`.
    - Actor must have permission (owner or admin).

### 2. Domain Logic
- **Freeze Duration Calculation:**
    - Calculate the duration between `SubscriptionFrozen` and `now`.
    - Handle multiple freeze/unfreeze cycles if applicable (though this track focuses on the current cycle).
- **Expiration Extension:**
    - `adjusted_expiration_date` = `original_expiration_date` + `total_freeze_duration` (including the current freeze).
- **Slot Re-insertion:**
    - **Policy:** Attempt to restore to `original_slot_index`.
    - **Conflict Handling:** If the slot is occupied, shift existing subscriptions at that slot and above to the right (increment slot index) to make room.
    - **Gap Handling:** If restoring creates a gap (unlikely if queue is compressed, but possible), ensure integrity.

### 3. Event Generation
- **`SubscriptionUnfrozen`:**
    - Fields: `unfrozen_at`, `frozen_duration`, `reinsert_slot_index`, `expiration_extended_by`.
- **`ExpirationDateRecalculated`:**
    - Fields: `old_expiration`, `new_expiration`, `reason`.
- **`SlotsShifted` (if applicable):**
    - If other subscriptions were moved to make room.

### 4. Persistence
- Update `subscriptions` table (status -> `Active`, `slot_index`, `adjusted_expiration_date`, `total_freeze_duration`, `version`).
- Append events to `subscription_events`.
- Add events to `outbox` for async processing.

## Non-Functional Requirements
- **Atomicity:** The status update, slot shifts, and event persistence must happen in a single transaction.
- **Concurrency:** Use optimistic locking (`version` check) to prevent race conditions.

## Acceptance Criteria
- [ ] Valid `UnfreezeSubscription` command transitions status to `Active`.
- [ ] `total_freeze_duration` is accurately updated.
- [ ] `adjusted_expiration_date` is correctly extended by the freeze duration.
- [ ] Subscription is placed back in a valid slot (original slot, shifting others if needed).
- [ ] All relevant events (`SubscriptionUnfrozen`, `ExpirationDateRecalculated`) are persisted and outboxed.
- [ ] Invalid transitions (e.g., unfreezing a `Cancelled` or `Active` subscription) are rejected.
