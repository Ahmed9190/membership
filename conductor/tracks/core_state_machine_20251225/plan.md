# Plan: Core Subscription Data Model and State Machine

This plan outlines the steps to implement the core subscription data model and state machine in Rust.

## Phase 1: Domain Entities and Basic Structures
*Goal: Define the core enums and structs with basic validation.*

- [ ] Task: Define `SubscriptionStatus` and `Subscription` entities
    - [ ] Write failing tests for entity creation and default states
    - [ ] Implement `SubscriptionStatus` enum
    - [ ] Implement `Subscription` struct with necessary fields
- [ ] Task: Implement basic validation and helper methods
    - [ ] Write failing tests for validation logic (e.g., owner_id not null)
    - [ ] Implement validation logic for `Subscription` fields
- [ ] Task: Conductor - User Manual Verification 'Phase 1: Domain Entities and Basic Structures' (Protocol in workflow.md)

## Phase 2: State Transition Logic
*Goal: Implement the state machine transition function and rules.*

- [ ] Task: Implement transition function skeleton and basic states
    - [ ] Write failing tests for valid transitions (Active -> Cancelled)
    - [ ] Implement basic `transition` method
- [ ] Task: Implement complex transition rules (Freeze/Unfreeze flow)
    - [ ] Write failing tests for Freeze/Unfreeze state sequences
    - [ ] Implement validation logic for Freeze/Unfreeze transitions
- [ ] Task: Implement invalid transition rejection
    - [ ] Write failing tests for illegal transitions (e.g., Cancelled -> Active)
    - [ ] Ensure `transition` returns errors for invalid moves
- [ ] Task: Conductor - User Manual Verification 'Phase 2: State Transition Logic' (Protocol in workflow.md)
