# Plan: Core Subscription Data Model and State Machine

This plan outlines the steps to implement the core subscription data model and state machine in Rust.

## Phase 1: Domain Entities and Basic Structures
*Goal: Define the core enums and structs with basic validation.*

- [x] Task: Define `SubscriptionStatus` and `Subscription` entities (5aba094)
    - [ ] Write failing tests for entity creation and default states
    - [ ] Implement `SubscriptionStatus` enum
    - [ ] Implement `Subscription` struct with necessary fields
- [x] Task: Implement basic validation and helper methods (5bb1bc1)
    - [ ] Write failing tests for validation logic (e.g., owner_id not null)
    - [ ] Implement validation logic for `Subscription` fields
- [x] Task: Conductor - User Manual Verification 'Phase 1: Domain Entities and Basic Structures' (Protocol in workflow.md) [checkpoint: PENDING]

## Phase 2: State Transition Logic [checkpoint: 14c8f93]
*Goal: Implement the state machine transition function and rules.*

- [x] Task: Implement transition function skeleton and basic states (PENDING_COMMIT)
    - [ ] Write failing tests for valid transitions (Active -> Cancelled)
    - [ ] Implement basic `transition` method
- [x] Task: Implement complex transition rules (Freeze/Unfreeze flow) (PENDING_COMMIT)
    - [ ] Write failing tests for Freeze/Unfreeze state sequences
    - [ ] Implement validation logic for Freeze/Unfreeze transitions
- [x] Task: Implement invalid transition rejection (PENDING_COMMIT)
    - [ ] Write failing tests for illegal transitions (e.g., Cancelled -> Active)
    - [ ] Ensure `transition` returns errors for invalid moves
- [x] Task: Validate against Comprehensive Test Cases (82f490e)
    - [x] Review `conductor/comprehensive_test_cases.md` and ensure all "Core Entity States" are represented.
    - [x] Write unit tests for "Category 11: State Machine and Invariant Violations" scenarios.
    - [x] Verify that invalid transitions (e.g., Cancelled -> Frozen) are rejected as per test case #155.
- [x] Task: Conductor - User Manual Verification 'Phase 2: State Transition Logic' (82f490e) (Protocol in workflow.md)
