# Plan: Unfreeze Subscription Workflow

This plan outlines the steps to implement the unfreeze subscription workflow, including command handling, domain logic, and event generation.

## Phase 1: Command and Event Definitions [checkpoint: 1d2567d]
*Goal: Define the core data structures for unfreezing.*

- [x] Task: Define `UnfreezeSubscription` command struct (a8d7e52)
    - [ ] Create/Update `src/commands.rs`
    - [ ] Define struct with required fields (id, actor, reason, correlation)
- [x] Task: Define Domain Events for Unfreeze (40f2605)
    - [ ] Update `src/events.rs`
    - [ ] Define `SubscriptionUnfrozen` event struct
    - [ ] Define `ExpirationDateRecalculated` event struct
- [x] Task: Conductor - User Manual Verification 'Phase 1: Command and Event Definitions' (bc083d7)

## Phase 2: Unfreeze Logic Implementation (TDD)
*Goal: Implement the UnfreezeSubscriptionHandler with transactional logic and expiration extension.*

- [x] Task: Write failing tests for Unfreeze validation (8ee4b9d)
    - [ ] Test: Reject if subscription not found
    - [ ] Test: Reject if status not FROZEN
    - [ ] Test: Reject if permission denied
- [x] Task: Implement `UnfreezeSubscriptionHandler` validation (0f13dc9)
    - [ ] Implement `handle` method skeleton
    - [ ] Add basic validation checks
- [x] Task: Write failing integration test for Transactional Unfreeze (8ee4b9d)
    - [ ] Setup: Create frozen subscription with past `original_expiration`
    - [ ] Action: Execute unfreeze command
    - [ ] Assert: Status is ACTIVE
    - [ ] Assert: `adjusted_expiration_date` extended by freeze duration
    - [ ] Assert: Events persisted in `subscription_events` and `outbox`
    - [ ] Assert: Slot restoration logic (if applicable/mocked for now)
- [x] Task: Implement Transactional Unfreeze Logic (0809fb5)
    - [ ] Start transaction
    - [ ] Acquire lock
    - [ ] Calculate freeze duration
    - [ ] Update expiration date
    - [ ] Update status and version
    - [ ] Insert events
    - [ ] Commit transaction
- [ ] Task: Conductor - User Manual Verification 'Phase 2: Unfreeze Logic Implementation (TDD)' (Protocol in workflow.md)
