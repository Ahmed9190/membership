# Specification: Core Subscription Data Model and State Machine

## Overview
This track implements the foundational data structures and state transition logic for the membership system. It focuses on the internal Rust representation of a subscription and the rules governing its lifecycle.

**CRITICAL:** This implementation must strictly adhere to the requirements and edge cases defined in `conductor/comprehensive_test_cases.md`, specifically:
- **Core Entity States:** Complete state space coverage.
- **Category 11:** State Machine and Invariant Violations.
- **Category 1:** Single-Operation Base Cases (where relevant to state transitions).

## Requirements

### 1. Data Structures
- **SubscriptionStatus (Enum):**
  - `Active`
  - `Frozen`
  - `PendingFreeze`
  - `Unfreezing`
  - `PendingTransfer`
  - `Transferring`
  - `Cancelled`
  - `Suspended`
  - `Expired`
- **Subscription (Struct):**
  - `id: Uuid`
  - `owner_id: Uuid`
  - `status: SubscriptionStatus`
  - `slot_index: Option<i32>`
  - `queue_id: Uuid`
  - `created_at: DateTime<Utc>`
  - `original_expiration_date: DateTime<Utc>`
  - `adjusted_expiration_date: DateTime<Utc>`
  - `total_freeze_duration: Duration`
  - `version: i32`

### 2. State Machine Logic
Implement a transition function: `transition(target_state: SubscriptionStatus) -> Result<(), Error>`
- **Validation Rules:**
  - `Active` -> `PendingFreeze` -> `Frozen` (Valid)
  - `Frozen` -> `Unfreezing` -> `Active` (Valid)
  - `Active` -> `Cancelled` (Valid)
  - `Cancelled` -> (Any State) (Invalid)
  - Refer to the Architecture Guide in `product.md` for full transition matrix.

### 3. Consistency & Validation
- Use optimistic locking via the `version` field.
- Ensure all transitions are validated against the current state.
- Implement basic validation for ID and owner fields.

## Success Criteria
- Rust structs and enums are defined with appropriate types.
- State transition logic passes all unit tests for valid and invalid moves.
- Code coverage for the new module is >80%.
