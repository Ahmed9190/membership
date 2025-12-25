# Plan: Subscription Freeze Command Handler

This plan outlines the steps to implement the Command Handler layer and the Freeze Subscription workflow.

## Phase 1: Command and Event Definitions
*Goal: Define the core data structures for commands and events.* [checkpoint: 9be0d00]

- [x] Task: Define `FreezeSubscription` command struct (dbedb8c)
    - [x] Create `src/commands.rs` (or similar)
    - [x] Define struct with required fields (id, actor, reason, correlation)
- [x] Task: Define Domain Events for Freeze (84ce82e)
    - [x] Update `src/entities.rs` (or create `src/events.rs`)
    - [x] Define `SubscriptionFrozen` and `SlotsShifted` event structs
- [ ] Task: Conductor - User Manual Verification 'Phase 1: Command and Event Definitions' (Protocol in workflow.md)

## Phase 2: Command Handler Infrastructure
*Goal: Set up the trait/abstraction for handling commands.*

- [ ] Task: Define `CommandHandler` trait
    - [ ] Define trait with `handle` method returning `Result`
    - [ ] Ensure it supports async execution and database connections
- [ ] Task: Conductor - User Manual Verification 'Phase 2: Command Handler Infrastructure' (Protocol in workflow.md)

## Phase 3: Freeze Logic Implementation (TDD)
*Goal: Implement the FreezeSubscriptionHandler with transactional logic.*

- [ ] Task: Write failing tests for Freeze validation
    - [ ] Test: Reject if subscription not found
    - [ ] Test: Reject if status not ACTIVE
    - [ ] Test: Reject if permission denied (mock/stub)
- [ ] Task: Implement `FreezeSubscriptionHandler` validation
    - [ ] Implement `handle` method skeleton
    - [ ] Add basic validation checks
- [ ] Task: Write failing integration test for Transactional Freeze
    - [ ] Setup: Create active subscription and others in queue
    - [ ] Action: Execute freeze command
    - [ ] Assert: Status is FROZEN
    - [ ] Assert: Events persisted in `subscription_events`
    - [ ] Assert: Events persisted in `outbox`
    - [ ] Assert: Slot indices for subsequent subs are decremented
- [ ] Task: Implement Transactional Freeze Logic
    - [ ] Start transaction
    - [ ] Acquire lock
    - [ ] Update status and version
    - [ ] Perform slot shift query
    - [ ] Insert events
    - [ ] Commit transaction
- [ ] Task: Conductor - User Manual Verification 'Phase 3: Freeze Logic Implementation (TDD)' (Protocol in workflow.md)
