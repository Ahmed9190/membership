# Initial Concept
A robust membership management system built in Rust.

# Product Guide

## Vision
To provide a secure, performant, and reliable backend system for managing user memberships, authentication, and authorization states.

## Target Audience
- Developers integrating membership functionality into their applications.
- End-users managing their own subscription/membership status.
- Administrators overseeing user bases.

## Core Goals
- **Security:** Ensure user data and authentication tokens are handled securely.
- **Performance:** Leverage Rust for low-latency responses.
- **Maintainability:** comprehensive type safety and clean architecture.

## Validation Source of Truth
**CRITICAL:** All implementations must pass the relevant test cases defined in [conductor/comprehensive_test_cases.md](./comprehensive_test_cases.md). This document contains the definitive list of edge cases, race conditions, and failure scenarios that must be handled.

## Key Features

- **User Management:** Registration, Login, Password Reset.
- **Role-Based Access Control (RBAC):** different tiers (e.g., Guest, Member, Admin).
- **Subscription Tracking:** Active, Expired, Cancelled states.
- **Persistence and Event Sourcing:** robust PostgreSQL storage with a complete audit trail of all subscription changes.

---

# Complete Architecture Guide: Subscription Freeze, Shift, and Ownership Transfer System

## Executive Summary

This architecture guide provides a comprehensive blueprint for building a highly consistent, scalable, and auditable subscription management system that handles freezes, slot shifting, ownership transfers, and accurate expiration date tracking. The solution employs a hybrid approach combining Event Sourcing for audit trails, ACID transactions for consistency, and Saga orchestration for scalability.

## System Goals and Requirements

### Primary Objectives
- **Consistency**: Strong ACID guarantees for subscription state, ownership, and slot positions
- **Scalability**: Handle high-volume concurrent operations across thousands of subscriptions
- **Auditability**: Complete, immutable history of all state changes with causal chain tracking
- **Expiration Accuracy**: Always provide correct expiration dates accounting for freeze periods
- **Reliability**: Graceful handling of partial failures with compensating transactions

### Core Invariants
1. No duplicate slot indices within a queue
2. No orphaned subscriptions (every subscription has valid owner)
3. Slot sequences have no permanent gaps (temporary gaps during transitions allowed)
4. Frozen subscriptions don't generate charges
5. Expiration dates always reflect total freeze duration
6. All state mutations are auditable via event log

## Architecture Overview

### Layered Architecture Pattern

```
┌─────────────────────────────────────────────────┐
│         API Layer (REST/GraphQL)                │
│  - Command validation                           │
│  - Rate limiting                                │
│  - Authentication/Authorization                 │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│      Command Handler Layer                      │
│  - Business logic                               │
│  - State machine enforcement                    │
│  - Transaction coordination                     │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│    Domain Layer (Event-Sourced Aggregates)      │
│  - Subscription aggregate                       │
│  - Queue aggregate                              │
│  - Event generation                             │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│   Persistence Layer (PostgreSQL)                │
│  - Subscription state table                     │
│  - Event store table (append-only)              │
│  - Slot index table (materialized)              │
│  - Outbox table (transactional outbox)          │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│      Saga Orchestration Layer (Temporal)        │
│  - Async workflow coordination                  │
│  - External service integration                 │
│  - Retry and compensation logic                 │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│    External Systems Integration                 │
│  - Billing service                              │
│  - Access control                               │
│  - Notifications (email, webhook)               │
│  - Analytics/reporting                          │
└─────────────────────────────────────────────────┘
```

## Data Model

### Core Tables

#### 1. subscriptions (Current State)
```sql
CREATE TABLE subscriptions (
    id UUID PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES users(id),
    plan_id UUID NOT NULL REFERENCES plans(id),
    status VARCHAR(50) NOT NULL,  -- active, frozen, cancelled, etc.
    slot_index INTEGER,
    queue_id UUID NOT NULL,  -- logical grouping (per-owner or global)
    created_at TIMESTAMPTZ NOT NULL,
    term_length INTERVAL NOT NULL,  -- e.g., '1 month'
    original_expiration_date TIMESTAMPTZ NOT NULL,
    adjusted_expiration_date TIMESTAMPTZ NOT NULL,
    total_freeze_duration INTERVAL DEFAULT '0',
    version INTEGER NOT NULL DEFAULT 1,  -- optimistic locking
    last_modified_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_modified_by UUID,
    CONSTRAINT unique_slot_per_queue UNIQUE (queue_id, slot_index)
);

CREATE INDEX idx_subscription_owner ON subscriptions(owner_id);
CREATE INDEX idx_subscription_status ON subscriptions(status);
CREATE INDEX idx_subscription_expiration ON subscriptions(adjusted_expiration_date);
CREATE INDEX idx_subscription_queue_slot ON subscriptions(queue_id, slot_index);
```

#### 2. subscription_events (Event Store)
```sql
CREATE TABLE subscription_events (
    event_id UUID PRIMARY KEY,
    aggregate_id UUID NOT NULL,  -- subscription_id
    aggregate_type VARCHAR(50) NOT NULL DEFAULT 'Subscription',
    event_type VARCHAR(100) NOT NULL,
    event_data JSONB NOT NULL,
    event_version INTEGER NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    actor_id UUID,
    actor_type VARCHAR(50),  -- user, admin, system
    correlation_id UUID,  -- links related operations
    causation_id UUID,  -- event that caused this event
    metadata JSONB,
    CONSTRAINT unique_aggregate_version UNIQUE (aggregate_id, event_version)
);

CREATE INDEX idx_events_aggregate ON subscription_events(aggregate_id, event_version);
CREATE INDEX idx_events_type ON subscription_events(event_type);
CREATE INDEX idx_events_occurred ON subscription_events(occurred_at);
CREATE INDEX idx_events_correlation ON subscription_events(correlation_id);
```

#### 3. slot_queue_state (Materialized View)
```sql
CREATE TABLE slot_queue_state (
    queue_id UUID NOT NULL,
    max_slot_index INTEGER NOT NULL,
    subscription_count INTEGER NOT NULL,
    last_shift_at TIMESTAMPTZ,
    version INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (queue_id)
);
```

#### 4. outbox (Transactional Outbox Pattern)
```sql
CREATE TABLE outbox (
    id UUID PRIMARY KEY,
    event_id UUID NOT NULL REFERENCES subscription_events(event_id),
    event_type VARCHAR(100) NOT NULL,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ,
    retry_count INTEGER DEFAULT 0,
    last_error TEXT,
    status VARCHAR(20) DEFAULT 'pending'  -- pending, processing, completed, failed
);

CREATE INDEX idx_outbox_pending ON outbox(status, created_at) 
    WHERE status = 'pending';
```

#### 5. ownership_transfers (Tracking Transfer State)
```sql
CREATE TABLE ownership_transfers (
    id UUID PRIMARY KEY,
    subscription_id UUID NOT NULL REFERENCES subscriptions(id),
    from_owner_id UUID NOT NULL,
    to_owner_id UUID NOT NULL,
    initiated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    status VARCHAR(50) NOT NULL,  -- pending, in_progress, completed, failed, cancelled
    original_slot_index INTEGER,
    new_slot_index INTEGER,
    transfer_metadata JSONB
);

CREATE INDEX idx_transfers_subscription ON ownership_transfers(subscription_id);
CREATE INDEX idx_transfers_status ON ownership_transfers(status);
```

### Event Types and Schemas

#### Freeze Events
```json
{
  "SubscriptionFrozen": {
    "subscription_id": "uuid",
    "frozen_at": "timestamp",
    "frozen_by": "uuid",
    "reason": "string",
    "original_slot_index": "integer",
    "billing_cycle_position": "partial|start|end"
  },
  
  "SlotsShifted": {
    "queue_id": "uuid",
    "affected_subscriptions": [
      {"subscription_id": "uuid", "old_slot": 5, "new_slot": 4}
    ],
    "shift_direction": "left|right",
    "shift_amount": "integer",
    "triggered_by_event": "uuid"
  },
  
  "SubscriptionUnfrozen": {
    "subscription_id": "uuid",
    "unfrozen_at": "timestamp",
    "frozen_duration": "interval",
    "reinsert_slot_index": "integer",
    "expiration_extended_by": "interval"
  }
}
```

#### Ownership Transfer Events
```json
{
  "OwnershipTransferInitiated": {
    "subscription_id": "uuid",
    "from_owner": "uuid",
    "to_owner": "uuid",
    "initiated_at": "timestamp",
    "requires_acceptance": "boolean"
  },
  
  "OwnershipTransferred": {
    "subscription_id": "uuid",
    "from_owner": "uuid",
    "to_owner": "uuid",
    "completed_at": "timestamp",
    "old_queue_id": "uuid",
    "new_queue_id": "uuid",
    "slot_reallocation": {
      "removed_from_slot": "integer",
      "inserted_at_slot": "integer"
    }
  }
}
```

#### Expiration Events
```json
{
  "ExpirationDateRecalculated": {
    "subscription_id": "uuid",
    "old_expiration": "timestamp",
    "new_expiration": "timestamp",
    "reason": "freeze|unfreeze|manual_adjustment",
    "freeze_duration_added": "interval"
  }
}
```

## State Machine

### Subscription States and Transitions

```
States:
- ACTIVE: Billing active, services enabled, slot occupied
- FROZEN: No billing, services suspended, slot behavior per policy
- PENDING_FREEZE: Validation in progress
- UNFREEZING: Reactivation in progress
- PENDING_TRANSFER: Transfer initiated, awaiting completion
- TRANSFERRING: Transfer transaction in flight
- CANCELLED: Terminal state
- SUSPENDED: Payment failure (different from freeze)
- EXPIRED: Term ended without renewal
- PENDING_OWNERSHIP_TRANSFER: Initialized transfer
- OWNERSHIP_TRANSFERRING: In-flight transfer
- OWNERSHIP_TRANSFERRED: Completed transfer
- PENDING_SUSPENSION: Grace period before suspension
- REACTIVATING: From cancelled/suspended back to active
- PENDING_CANCELLATION: Scheduled cancellation
- PAUSED: User-initiated pause
- MIGRATED: Moved to different model
- ARCHIVED: Soft-deleted for compliance
- PENDING_DELETION: Hard delete requested
- DISPUTED: Chargeback or fraud flag
- ON_HOLD: Admin hold

Valid Transitions:
ACTIVE → PENDING_FREEZE → FROZEN
FROZEN → UNFREEZING → ACTIVE
ACTIVE → PENDING_TRANSFER → TRANSFERRING → ACTIVE (different owner)
FROZEN → PENDING_TRANSFER → TRANSFERRING → FROZEN (different owner)
ACTIVE → CANCELLED
FROZEN → CANCELLED
ACTIVE → SUSPENDED (payment failure)
SUSPENDED → ACTIVE (payment recovered)

Invalid Transitions (Rejected):
FROZEN → TRANSFERRING (must be explicit: allow or deny)
CANCELLED → any state except CANCELLED
TRANSFERRING → FROZEN (must complete transfer first)
```

### State Validation Rules
```typescript
interface StateTransitionRule {
  from: SubscriptionState;
  to: SubscriptionState;
  preconditions: Condition[];
  effects: Effect[];
  events: EventType[];
}

const FREEZE_RULE: StateTransitionRule = {
  from: 'ACTIVE',
  to: 'FROZEN',
  preconditions: [
    'subscription.status === ACTIVE',
    'subscription.has_no_pending_operations',
    'billing_cycle_allows_freeze'
  ],
  effects: [
    'stop_billing',
    'shift_slots_left',
    'update_expiration_date',
    'suspend_services'
  ],
  events: ['SubscriptionFrozen', 'SlotsShifted', 'ExpirationDateRecalculated']
};
```

## Core Operation Workflows

### 1. Freeze Subscription Workflow

#### Phase 1: Command Validation (API Layer)
```typescript
async function freezeSubscription(subscriptionId: UUID, actorId: UUID, reason: string) {
  // 1. Rate limiting check
  await rateLimiter.checkLimit(actorId, 'freeze', maxFreezesPerHour);
  
  // 2. Permission validation
  await authService.validatePermission(actorId, subscriptionId, 'freeze');
  
  // 3. Business rule validation
  const subscription = await subscriptionRepo.findById(subscriptionId);
  if (!canFreeze(subscription)) {
    throw new InvalidOperationError('Subscription cannot be frozen in current state');
  }
  
  // 4. Generate correlation ID for operation tracking
  const correlationId = generateUUID();
  
  // 5. Dispatch command to handler
  return await commandHandler.handle({
    type: 'FreezeSubscription',
    subscriptionId,
    actorId,
    reason,
    correlationId
  });
}
```

#### Phase 2: Transactional Command Execution (Consistency Core)
```typescript
async function handleFreezeCommand(command: FreezeSubscriptionCommand) {
  return await db.transaction(async (trx) => {
    // 1. Acquire pessimistic lock
    const subscription = await trx('subscriptions')
      .where('id', command.subscriptionId)
      .forUpdate()
      .first();
    
    // 2. Validate state (double-check within transaction)
    if (subscription.status !== 'ACTIVE') {
      throw new ConcurrencyError('Subscription state changed');
    }
    
    // 3. Calculate slot shifts
    const affectedSubscriptions = await trx('subscriptions')
      .where('queue_id', subscription.queue_id)
      .where('slot_index', '>', subscription.slot_index)
      .forUpdate()
      .select();
    
    // 4. Generate domain events
    const events = [
      {
        event_id: generateUUID(),
        aggregate_id: subscription.id,
        event_type: 'SubscriptionFrozen',
        event_data: {
          frozen_at: new Date(),
          frozen_by: command.actorId,
          reason: command.reason,
          original_slot_index: subscription.slot_index
        },
        event_version: subscription.version + 1,
        correlation_id: command.correlationId
      }
    ];
    
    // Add slot shift events
    if (affectedSubscriptions.length > 0) {
      events.push({
        event_id: generateUUID(),
        aggregate_id: subscription.queue_id,
        aggregate_type: 'Queue',
        event_type: 'SlotsShifted',
        event_data: {
          affected_subscriptions: affectedSubscriptions.map(s => ({
            subscription_id: s.id,
            old_slot: s.slot_index,
            new_slot: s.slot_index - 1
          })),
          shift_direction: 'left',
          shift_amount: 1
        },
        event_version: 1,
        correlation_id: command.correlationId,
        causation_id: events[0].event_id
      });
    }
    
    // 5. Update subscription state
    await trx('subscriptions')
      .where('id', subscription.id)
      .update({
        status: 'FROZEN',
        version: subscription.version + 1,
        last_modified_at: new Date(),
        last_modified_by: command.actorId
      });
    
    // 6. Shift slots (atomic batch update with version check)
    if (affectedSubscriptions.length > 0) {
      await trx('subscriptions')
        .where('queue_id', subscription.queue_id)
        .where('slot_index', '>', subscription.slot_index)
        .decrement('slot_index', 1);
    }
    
    // 7. Persist events to event store
    await trx('subscription_events').insert(events);
    
    // 8. Write to outbox for async processing
    await trx('outbox').insert(
      events.map(e => ({
        id: generateUUID(),
        event_id: e.event_id,
        event_type: e.event_type,
        payload: e,
        status: 'pending'
      }))
    );
    
    // 9. Update queue metadata
    await trx('slot_queue_state')
      .where('queue_id', subscription.queue_id)
      .update({
        last_shift_at: new Date(),
        version: trx.raw('version + 1')
      });
    
    // Transaction commits here - all or nothing
    return {
      success: true,
      subscriptionId: subscription.id,
      correlationId: command.correlationId,
      events: events.map(e => e.event_id)
    };
  });
}
```

#### Phase 3: Saga Orchestration (Async Side Effects)
```typescript
// Temporal workflow definition
async function freezeSubscriptionSaga(context: WorkflowContext) {
  const { subscriptionId, correlationId } = context;
  
  try {
    // Step 1: Update billing service (cancel pending charges)
    await activities.updateBillingService({
      subscriptionId,
      action: 'cancel_pending_charges',
      reason: 'subscription_frozen'
    });
    
    // Step 2: Update access control (revoke API keys, suspend services)
    await activities.updateAccessControl({
      subscriptionId,
      action: 'suspend_access'
    });
    
    // Step 3: Send notifications (parallel execution)
    await Promise.all([
      activities.sendEmailNotification({
        subscriptionId,
        template: 'subscription_frozen',
        correlationId
      }),
      activities.sendWebhook({
        subscriptionId,
        event: 'subscription.frozen',
        correlationId
      })
    ]);
    
    // Step 4: Update analytics/reporting
    await activities.updateAnalytics({
      subscriptionId,
      event: 'frozen',
      timestamp: new Date()
    });
    
    return { success: true };
    
  } catch (error) {
    // Compensation logic
    await compensateFreezeOperation(subscriptionId, correlationId, error);
    throw error;
  }
}

async function compensateFreezeOperation(
  subscriptionId: UUID, 
  correlationId: UUID,
  error: Error
) {
  // Write compensating event
  await db.transaction(async (trx) => {
    const compensationEvent = {
      event_id: generateUUID(),
      aggregate_id: subscriptionId,
      event_type: 'FreezeCompensationInitiated',
      event_data: {
        original_correlation_id: correlationId,
        compensation_reason: error.message,
        compensated_at: new Date()
      },
      correlation_id: generateUUID()  // new correlation for compensation
    };
    
    await trx('subscription_events').insert(compensationEvent);
    await trx('outbox').insert({
      id: generateUUID(),
      event_id: compensationEvent.event_id,
      event_type: compensationEvent.event_type,
      payload: compensationEvent,
      status: 'pending'
    });
  });
  
  // Trigger unfreeze workflow to rollback
  await unfreezeSubscriptionSaga({
    subscriptionId,
    reason: 'compensation',
    correlationId: compensationEvent.correlation_id
  });
}
```

### 2. Unfreeze Subscription Workflow

```typescript
async function handleUnfreezeCommand(command: UnfreezeSubscriptionCommand) {
  return await db.transaction(async (trx) => {
    // 1. Lock subscription
    const subscription = await trx('subscriptions')
      .where('id', command.subscriptionId)
      .forUpdate()
      .first();
    
    if (subscription.status !== 'FROZEN') {
      throw new InvalidOperationError('Subscription is not frozen');
    }
    
    // 2. Calculate freeze duration from events
    const freezeEvents = await trx('subscription_events')
      .where('aggregate_id', subscription.id)
      .whereIn('event_type', ['SubscriptionFrozen', 'SubscriptionUnfrozen'])
      .orderBy('event_version', 'asc')
      .select();
    
    const currentFreezeDuration = calculateFreezeDuration(freezeEvents);
    
    // 3. Determine reinsertion slot (policy-based)
    const reinsertSlot = await determineReinsertSlot(
      trx,
      subscription,
      command.policy  // 'original' | 'end_of_queue' | 'computed'
    );
    
    // 4. Shift slots to make room (if needed)
    if (command.policy === 'original' || command.policy === 'computed') {
      await trx('subscriptions')
        .where('queue_id', subscription.queue_id)
        .where('slot_index', '>=', reinsertSlot)
        .increment('slot_index', 1);
    }
    
    // 5. Calculate new expiration date
    const newExpirationDate = new Date(
      subscription.original_expiration_date.getTime() + 
      currentFreezeDuration.getTime()
    );
    
    // 6. Generate events
    const unfreezeEvent = {
      event_id: generateUUID(),
      aggregate_id: subscription.id,
      event_type: 'SubscriptionUnfrozen',
      event_data: {
        unfrozen_at: new Date(),
        frozen_duration: currentFreezeDuration,
        reinsert_slot_index: reinsertSlot,
        expiration_extended_by: currentFreezeDuration
      },
      event_version: subscription.version + 1,
      correlation_id: command.correlationId
    };
    
    const expirationEvent = {
      event_id: generateUUID(),
      aggregate_id: subscription.id,
      event_type: 'ExpirationDateRecalculated',
      event_data: {
        old_expiration: subscription.adjusted_expiration_date,
        new_expiration: newExpirationDate,
        reason: 'unfreeze',
        freeze_duration_added: currentFreezeDuration
      },
      event_version: subscription.version + 2,
      correlation_id: command.correlationId,
      causation_id: unfreezeEvent.event_id
    };
    
    // 7. Update subscription
    await trx('subscriptions')
      .where('id', subscription.id)
      .update({
        status: 'ACTIVE',
        slot_index: reinsertSlot,
        adjusted_expiration_date: newExpirationDate,
        total_freeze_duration: trx.raw(
          `total_freeze_duration + interval '${currentFreezeDuration}'`
        ),
        version: subscription.version + 2,
        last_modified_at: new Date()
      });
    
    // 8. Persist events and outbox
    await trx('subscription_events').insert([unfreezeEvent, expirationEvent]);
    await trx('outbox').insert([unfreezeEvent, expirationEvent].map(e => ({
      id: generateUUID(),
      event_id: e.event_id,
      event_type: e.event_type,
      payload: e,
      status: 'pending'
    })));
    
    return { success: true, newExpirationDate, reinsertSlot };
  });
}

function calculateFreezeDuration(events: SubscriptionEvent[]): number {
  let totalDuration = 0;
  let lastFreezeStart = null;
  
  for (const event of events) {
    if (event.event_type === 'SubscriptionFrozen') {
      lastFreezeStart = new Date(event.event_data.frozen_at);
    } else if (event.event_type === 'SubscriptionUnfrozen' && lastFreezeStart) {
      const freezeEnd = new Date(event.event_data.unfrozen_at);
      totalDuration += freezeEnd.getTime() - lastFreezeStart.getTime();
      lastFreezeStart = null;
    }
  }
  
  // If currently frozen (no matching unfreeze), calculate duration till now
  if (lastFreezeStart) {
    totalDuration += Date.now() - lastFreezeStart.getTime();
  }
  
  return totalDuration;
}
```

### 3. Ownership Transfer Workflow

```typescript
async function handleTransferOwnershipCommand(command: TransferOwnershipCommand) {
  return await db.transaction(async (trx) => {
    // 1. Lock subscription
    const subscription = await trx('subscriptions')
      .where('id', command.subscriptionId)
      .forUpdate()
      .first();
    
    // 2. Validate current owner
    if (subscription.owner_id !== command.fromOwnerId) {
      throw new AuthorizationError('Only current owner can initiate transfer');
    }
    
    // 3. Check for conflicting operations
    const pendingTransfer = await trx('ownership_transfers')
      .where('subscription_id', subscription.id)
      .where('status', 'in_progress')
      .first();
    
    if (pendingTransfer) {
      throw new ConcurrencyError('Transfer already in progress');
    }
    
    // 4. Create transfer record
    const transfer = {
      id: generateUUID(),
      subscription_id: subscription.id,
      from_owner_id: command.fromOwnerId,
      to_owner_id: command.toOwnerId,
      status: 'in_progress',
      original_slot_index: subscription.slot_index,
      initiated_at: new Date()
    };
    
    await trx('ownership_transfers').insert(transfer);
    
    // 5. Determine slot reallocation strategy
    const oldQueueId = subscription.queue_id;
    const newQueueId = await getQueueIdForOwner(trx, command.toOwnerId);
    
    let newSlotIndex: number;
    
    if (command.preserveSlot && oldQueueId === newQueueId) {
      // Same queue, keep slot
      newSlotIndex = subscription.slot_index;
    } else {
      // Different queue or policy requires reallocation
      
      // Remove from old queue and shift
      await trx('subscriptions')
        .where('queue_id', oldQueueId)
        .where('slot_index', '>', subscription.slot_index)
        .decrement('slot_index', 1);
      
      // Find insertion point in new queue
      const maxSlot = await trx('subscriptions')
        .where('queue_id', newQueueId)
        .max('slot_index as max')
        .first();
      
      newSlotIndex = (maxSlot?.max ?? 0) + 1;
    }
    
    // 6. Generate events
    const transferEvent = {
      event_id: generateUUID(),
      aggregate_id: subscription.id,
      event_type: 'OwnershipTransferred',
      event_data: {
        from_owner: command.fromOwnerId,
        to_owner: command.toOwnerId,
        completed_at: new Date(),
        old_queue_id: oldQueueId,
        new_queue_id: newQueueId,
        slot_reallocation: {
          removed_from_slot: subscription.slot_index,
          inserted_at_slot: newSlotIndex
        }
      },
      event_version: subscription.version + 1,
      correlation_id: command.correlationId
    };
    
    // 7. Update subscription
    await trx('subscriptions')
      .where('id', subscription.id)
      .update({
        owner_id: command.toOwnerId,
        queue_id: newQueueId,
        slot_index: newSlotIndex,
        version: subscription.version + 1,
        last_modified_at: new Date()
      });
    
    // 8. Update transfer record
    await trx('ownership_transfers')
      .where('id', transfer.id)
      .update({
        status: 'completed',
        completed_at: new Date(),
        new_slot_index: newSlotIndex
      });
    
    // 9. Persist events and outbox
    await trx('subscription_events').insert(transferEvent);
    await trx('outbox').insert({
      id: generateUUID(),
      event_id: transferEvent.event_id,
      event_type: transferEvent.event_type,
      payload: transferEvent,
      status: 'pending'
    });
    
    return {
      success: true,
      transferId: transfer.id,
      newOwnerId: command.toOwnerId,
      newSlotIndex
    };
  });
}
```

## Expiration Date Management

### Expiration Calculation Service

```typescript
class ExpirationCalculationService {
  
  async calculateAdjustedExpiration(
    subscriptionId: UUID,
    trx: Transaction
  ): Promise<Date> {
    // 1. Get subscription base data
    const subscription = await trx('subscriptions')
      .where('id', subscriptionId)
      .first();
    
    // 2. Get all freeze/unfreeze events
    const freezeEvents = await trx('subscription_events')
      .where('aggregate_id', subscriptionId)
      .whereIn('event_type', ['SubscriptionFrozen', 'SubscriptionUnfrozen'])
      .orderBy('event_version', 'asc')
      .select();
    
    // 3. Calculate total freeze duration
    const totalFreezeDuration = this.calculateTotalFreezeDuration(freezeEvents);
    
    // 4. Add freeze duration to original expiration
    const adjustedExpiration = new Date(
      subscription.original_expiration_date.getTime() + totalFreezeDuration
    );
    
    return adjustedExpiration;
  }
  
  private calculateTotalFreezeDuration(events: SubscriptionEvent[]): number {
    let totalMs = 0;
    let freezeStack: Date[] = [];
    
    for (const event of events) {
      if (event.event_type === 'SubscriptionFrozen') {
        freezeStack.push(new Date(event.event_data.frozen_at));
      } else if (event.event_type === 'SubscriptionUnfrozen') {
        if (freezeStack.length > 0) {
          const freezeStart = freezeStack.pop()!;
          const freezeEnd = new Date(event.event_data.unfrozen_at);
          totalMs += freezeEnd.getTime() - freezeStart.getTime();
        }
      }
    }
    
    // Handle currently frozen (unclosed freeze period)
    if (freezeStack.length > 0) {
      const freezeStart = freezeStack[0];
      totalMs += Date.now() - freezeStart.getTime();
    }
    
    return totalMs;
  }
  
  async recalculateAndUpdate(
    subscriptionId: UUID,
    trx: Transaction,
    correlationId: UUID
  ): Promise<Date> {
    const newExpiration = await this.calculateAdjustedExpiration(
      subscriptionId,
      trx
    );
    
    const oldExpiration = await trx('subscriptions')
      .where('id', subscriptionId)
      .select('adjusted_expiration_date')
      .first();
    
    // Only update if changed
    if (oldExpiration.adjusted_expiration_date.getTime() !== newExpiration.getTime()) {
      await trx('subscriptions')
        .where('id', subscriptionId)
        .update({
          adjusted_expiration_date: newExpiration
        });
      
      // Generate expiration recalculated event
      const event = {
        event_id: generateUUID(),
        aggregate_id: subscriptionId,
        event_type: 'ExpirationDateRecalculated',
        event_data: {
          old_expiration: oldExpiration.adjusted_expiration_date,
          new_expiration: newExpiration,
          reason: 'manual_recalculation',
          calculated_at: new Date()
        },
        correlation_id: correlationId
      };
      
      await trx('subscription_events').insert(event);
    }
    
    return newExpiration;
  }
}
```

### Expiration Query Optimization

```sql
-- Materialized view for fast expiration queries
CREATE MATERIALIZED VIEW subscription_expiration_view AS
SELECT 
    s.id AS subscription_id,
    s.owner_id,
    s.status,
    s.original_expiration_date,
    s.adjusted_expiration_date,
    s.total_freeze_duration,
    EXTRACT(EPOCH FROM (s.adjusted_expiration_date - NOW())) AS seconds_until_expiration,
    CASE 
        WHEN s.adjusted_expiration_date < NOW() THEN 'expired'
        WHEN s.adjusted_expiration_date < NOW() + INTERVAL '7 days' THEN 'expiring_soon'
        ELSE 'active'
    END AS expiration_status
FROM subscriptions s
WHERE s.status IN ('ACTIVE', 'FROZEN');

CREATE UNIQUE INDEX idx_exp_view_subscription ON subscription_expiration_view(subscription_id);
CREATE INDEX idx_exp_view_expiring ON subscription_expiration_view(adjusted_expiration_date);
CREATE INDEX idx_exp_view_status ON subscription_expiration_view(expiration_status);

-- Refresh strategy: event-driven incremental refresh
CREATE OR REPLACE FUNCTION refresh_expiration_view_for_subscription(sub_id UUID)
RETURNS void AS $$
BEGIN
    -- Refresh only the affected row
    DELETE FROM subscription_expiration_view WHERE subscription_id = sub_id;
    
    INSERT INTO subscription_expiration_view
    SELECT 
        s.id,
        s.owner_id,
        s.status,
        s.original_expiration_date,
        s.adjusted_expiration_date,
        s.total_freeze_duration,
        EXTRACT(EPOCH FROM (s.adjusted_expiration_date - NOW())),
        CASE 
            WHEN s.adjusted_expiration_date < NOW() THEN 'expired'
            WHEN s.adjusted_expiration_date < NOW() + INTERVAL '7 days' THEN 'expiring_soon'
            ELSE 'active'
        END
    FROM subscriptions s
    WHERE s.id = sub_id AND s.status IN ('ACTIVE', 'FROZEN');
END;
$$ LANGUAGE plpgsql;
```

### Expiration API Endpoints

```typescript
// Fast query using materialized view
async function getExpiringSubscriptions(daysAhead: number): Promise<Subscription[]> {
  return await db('subscription_expiration_view')
    .where('adjusted_expiration_date', '<=', 
           db.raw(`NOW() + INTERVAL '${daysAhead} days'`))
    .where('status', 'ACTIVE')
    .orderBy('adjusted_expiration_date', 'asc')
    .select();
}

// Real-time accurate calculation from events
async function getExactExpirationDate(subscriptionId: UUID): Promise<Date> {
  return await db.transaction(async (trx) => {
    const expirationService = new ExpirationCalculationService();
    return await expirationService.calculateAdjustedExpiration(subscriptionId, trx);
  });
}

// Client-facing API with caching
async function getSubscriptionDetails(subscriptionId: UUID): Promise<SubscriptionDetails> {
  // Check cache first
  const cached = await cache.get(`subscription:${subscriptionId}`);
  if (cached) return cached;
  
  // Query from materialized view (fast, slightly stale)
  const details = await db('subscription_expiration_view')
    .where('subscription_id', subscriptionId)
    .first();
  
  // Cache for 5 minutes
  await cache.set(`subscription:${subscriptionId}`, details, 300);
  
  return details;
}
```

## Transactional Outbox Pattern Implementation

### Outbox Processor (Background Worker)

```typescript
class OutboxProcessor {
  private readonly batchSize = 100;
  private readonly maxRetries = 5;
  private readonly processingInterval = 1000; // 1 second
  
  async start() {
    while (true) {
      try {
        await this.processBatch();
        await sleep(this.processingInterval);
      } catch (error) {
        console.error('Outbox processor error:', error);
        await sleep(this.processingInterval * 5);
      }
    }
  }
  
  private async processBatch() {
    // 1. Fetch pending messages with pessimistic lock
    const messages = await db('outbox')
      .where('status', 'pending')
      .where('retry_count', '<', this.maxRetries)
      .orderBy('created_at', 'asc')
      .limit(this.batchSize)
      .forUpdate()
      .skipLocked()  // Allow concurrent processors
      .select();
    
    if (messages.length === 0) return;
    
    // 2. Mark as processing
    await db('outbox')
      .whereIn('id', messages.map(m => m.id))
      .update({ status: 'processing' });
    
    // 3. Process each message
    await Promise.allSettled(
      messages.map(msg => this.processMessage(msg))
    );
  }
  
  private async processMessage(message: OutboxMessage) {
    try {
      // Publish to message queue (Kafka, RabbitMQ, etc.)
      await messageQueue.publish(message.event_type, message.payload);
      
      // Mark as completed
      await db('outbox')
        .where('id', message.id)
        .update({
          status: 'completed',
          processed_at: new Date()
        });
        
    } catch (error) {
      // Increment retry count
      await db('outbox')
        .where('id', message.id)
        .update({
          status: 'pending',
          retry_count: message.retry_count + 1,
          last_error: error.message
        });
      
      // If max retries exceeded, move to dead letter
      if (message.retry_count + 1 >= this.maxRetries) {
        await this.moveToDeadLetter(message, error);
      }
    }
  }
  
  private async moveToDeadLetter(message: OutboxMessage, error: Error) {
    await db.transaction(async (trx) => {
      await trx('outbox')
        .where('id', message.id)
        .update({ status: 'failed' });
      
      await trx('dead_letter_queue').insert({
        id: generateUUID(),
        original_message_id: message.id,
        payload: message.payload,
        error_message: error.message,
        failed_at: new Date()
      });
      
      // Alert operations team
      await alerting.send({
        severity: 'high',
        message: `Outbox message ${message.id} moved to dead letter after ${message.retry_count} retries`,
        details: { message, error: error.message }
      });
    });
  }
}
```

## Concurrent Operation Handling

### Optimistic Locking Strategy

```typescript
async function handleConcurrentOperations(subscriptionId: UUID) {
  const maxRetries = 3;
  let attempt = 0;
  
  while (attempt < maxRetries) {
    try {
      return await db.transaction(async (trx) => {
        // Read current version
        const subscription = await trx('subscriptions')
          .where('id', subscriptionId)
          .first();
        
        const expectedVersion = subscription.version;
        
        // ... perform business logic ...
        
        // Update with version check
        const updated = await trx('subscriptions')
          .where('id', subscriptionId)
          .where('version', expectedVersion)  // Optimistic lock
          .update({
            // ... updates ...
            version: expectedVersion + 1
          });
        
        if (updated === 0) {
          throw new ConcurrencyError('Subscription was modified by another transaction');
        }
        
        return { success: true };
      });
      
    } catch (error) {
      if (error instanceof ConcurrencyError && attempt < maxRetries - 1) {
        attempt++;
        await sleep(Math.pow(2, attempt) * 100);  // Exponential backoff
        continue;
      }
      throw error;
    }
  }
  
  throw new ConcurrencyError('Max retries exceeded');
}
```

### Queue-Level Locking

```typescript
async function acquireQueueLock(queueId: UUID, trx: Transaction): Promise<void> {
  // Advisory lock at database level
  await trx.raw('SELECT pg_advisory_xact_lock(?)', [hashUUID(queueId)]);
}

async function performQueueOperation(queueId: UUID, operation: Function) {
  return await db.transaction(async (trx) => {
    // Acquire queue-level lock
    await acquireQueueLock(queueId, trx);
    
    // Now perform operation with exclusive access to queue
    return await operation(trx);
  });
}
```

## Testing Strategy

### Unit Tests (State Machine Validation)

```typescript
describe('Subscription State Machine', () => {
  it('should allow ACTIVE → FROZEN transition', () => {
    const subscription = new Subscription({ status: 'ACTIVE' });
    expect(subscription.canTransitionTo('FROZEN')).toBe(true);
  });
  
  it('should reject CANCELLED → FROZEN transition', () => {
    const subscription = new Subscription({ status: 'CANCELLED' });
    expect(subscription.canTransitionTo('FROZEN')).toBe(false);
  });
  
  it('should reject TRANSFERRING → FROZEN transition', () => {
    const subscription = new Subscription({ status: 'TRANSFERRING' });
    expect(subscription.canTransitionTo('FROZEN')).toBe(false);
  });
});
```

### Integration Tests (Transaction Atomicity)

```typescript
describe('Freeze Operation Transaction', () => {
  it('should rollback freeze if slot shift fails', async () => {
    const subscriptionId = await createTestSubscription();
    
    // Inject failure in slot shift
    jest.spyOn(db, 'update').mockRejectedValueOnce(new Error('DB error'));
    
    await expect(
      freezeSubscription(subscriptionId)
    ).rejects.toThrow();
    
    // Verify subscription still ACTIVE (rollback occurred)
    const subscription = await db('subscriptions')
      .where('id', subscriptionId)
      .first();
    
    expect(subscription.status).toBe('ACTIVE');
    
    // Verify no events were persisted
    const events = await db('subscription_events')
      .where('aggregate_id', subscriptionId)
      .where('event_type', 'SubscriptionFrozen');
    
    expect(events.length).toBe(0);
  });
});
```

### Property-Based Tests (Invariant Validation)

```typescript
import { fc } from 'fast-check';

describe('Slot Invariants', () => {
  it('should never have duplicate slot indices after random operations', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.array(
          fc.oneof(
            fc.constant({ type: 'freeze' }),
            fc.constant({ type: 'unfreeze' }),
            fc.constant({ type: 'transfer' })
          ),
          { minLength: 10, maxLength: 50 }
        ),
        async (operations) => {
          const queueId = await setupTestQueue();
          
          // Apply random operations
          for (const op of operations) {
            await applyOperation(queueId, op);
          }
          
          // Verify no duplicate slots
          const slots = await db('subscriptions')
            .where('queue_id', queueId)
            .select('slot_index');
          
          const uniqueSlots = new Set(slots.map(s => s.slot_index));
          expect(slots.length).toBe(uniqueSlots.size);
        }
      ),
      { numRuns: 100 }
    );
  });
});
```

### Chaos Engineering Tests

```typescript
describe('Failure Injection', () => {
  it('should maintain consistency under network partitions', async () => {
    const subscriptionId = await createTestSubscription();
    
    // Simulate network partition between app and external service
    const networkPartition = simulateNetworkPartition();
    
    try {
      await freezeSubscription(subscriptionId);
    } catch (error) {
      // Operation may fail, that's ok
    }
    
    networkPartition.restore();
    
    // Verify system eventually reaches consistent state
    await waitForConsistency();
    
    const subscription = await db('subscriptions')
      .where('id', subscriptionId)
      .first();
    
    const events = await db('subscription_events')
      .where('aggregate_id', subscriptionId)
      .orderBy('event_version');
    
    // State must match events
    const reconstructedState = replayEvents(events);
    expect(subscription.status).toBe(reconstructedState.status);
  });
});
```

## Monitoring and Observability

### Metrics to Track

```typescript
const metrics = {
  // Operation metrics
  'subscription.freeze.count': counter,
  'subscription.freeze.duration': histogram,
  'subscription.freeze.errors': counter,
  
  'subscription.unfreeze.count': counter,
  'subscription.transfer.count': counter,
  
  // Performance metrics
  'slot.shift.duration': histogram,
  'slot.shift.affected_count': histogram,
  
  // Consistency metrics
  'slot.duplicate.detected': counter,
  'slot.gap.detected': counter,
  'event.version.conflict': counter,
  
  // Saga metrics
  'saga.compensation.triggered': counter,
  'saga.step.retry.count': counter,
  
  // Outbox metrics
  'outbox.pending.count': gauge,
  'outbox.processing.duration': histogram,
  'outbox.dead_letter.count': counter
};
```

### Distributed Tracing

```typescript
async function freezeSubscriptionWithTracing(subscriptionId: UUID) {
  const span = tracer.startSpan('freeze_subscription');
  span.setTag('subscription_id', subscriptionId);
  
  try {
    // Inject trace context into correlation ID
    const correlationId = generateCorrelationId(span.context());
    
    const result = await commandHandler.handle({
      type: 'FreezeSubscription',
      subscriptionId,
      correlationId
    });
    
    span.setTag('slots_shifted', result.slotsShifted);
    span.finish();
    
    return result;
    
  } catch (error) {
    span.setTag('error', true);
    span.log({ event: 'error', message: error.message });
    span.finish();
    throw error;
  }
}
```

### Alerting Rules

```yaml
alerts:
  - name: HighFreezeDuration
    condition: subscription.freeze.duration > 5s
    severity: warning
    message: "Freeze operation taking longer than expected"
    
  - name: SlotDuplicateDetected
    condition: slot.duplicate.detected > 0
    severity: critical
    message: "Data integrity violation: duplicate slot indices"
    action: page_on_call
    
  - name: OutboxBacklog
    condition: outbox.pending.count > 1000
    severity: warning
    message: "Outbox backlog building up"
    
  - name: CompensationFrequency
    condition: saga.compensation.triggered > 10 per hour
    severity: critical
    message: "High compensation rate indicates systemic issue"
```

## Deployment and Operations

### Database Migrations

```sql
-- Migration 001: Initial schema
CREATE TABLE subscriptions (...);
CREATE TABLE subscription_events (...);
CREATE TABLE outbox (...);

-- Migration 002: Add expiration tracking
ALTER TABLE subscriptions 
ADD COLUMN total_freeze_duration INTERVAL DEFAULT '0',
ADD COLUMN adjusted_expiration_date TIMESTAMPTZ;

-- Backfill expiration dates
UPDATE subscriptions 
SET adjusted_expiration_date = original_expiration_date
WHERE adjusted_expiration_date IS NULL;

-- Migration 003: Add ownership transfers table
CREATE TABLE ownership_transfers (...);
```

### Reconciliation Jobs

```typescript
// Daily reconciliation job
async function reconcileSlotIntegrity() {
  const queues = await db('slot_queue_state').select();
  
  for (const queue of queues) {
    await db.transaction(async (trx) => {
      // Get all subscriptions in queue
      const subscriptions = await trx('subscriptions')
        .where('queue_id', queue.queue_id)
        .orderBy('slot_index')
        .select();
      
      // Check for duplicates
      const slots = subscriptions.map(s => s.slot_index);
      const duplicates = slots.filter((s, i) => slots.indexOf(s) !== i);
      
      if (duplicates.length > 0) {
        await alerting.send({
          severity: 'critical',
          message: `Duplicate slots detected in queue ${queue.queue_id}`,
          details: { duplicates }
        });
      }
      
      // Check for gaps
      const expectedSlots = Array.from(
        { length: subscriptions.length },
        (_, i) => i + 1
      );
      const actualSlots = subscriptions.map(s => s.slot_index);
      const gaps = expectedSlots.filter(s => !actualSlots.includes(s));
      
      if (gaps.length > 0) {
        // Auto-repair: compress gaps
        for (let i = 0; i < subscriptions.length; i++) {
          if (subscriptions[i].slot_index !== i + 1) {
            await trx('subscriptions')
              .where('id', subscriptions[i].id)
              .update({ slot_index: i + 1 });
          }
        }
        
        await alerting.send({
          severity: 'warning',
          message: `Gaps repaired in queue ${queue.queue_id}`,
          details: { gaps, repaired: true }
        });
      }
    });
  }
}

// Expiration recalculation job
async function reconcileExpirationDates() {
  const subscriptions = await db('subscriptions')
    .whereIn('status', ['ACTIVE', 'FROZEN'])
    .select();
  
  const expirationService = new ExpirationCalculationService();
  
  for (const subscription of subscriptions) {
    await db.transaction(async (trx) => {
      const calculatedExpiration = await expirationService
        .calculateAdjustedExpiration(subscription.id, trx);
      
      if (calculatedExpiration.getTime() !== 
          subscription.adjusted_expiration_date.getTime()) {
        
        await trx('subscriptions')
          .where('id', subscription.id)
          .update({
            adjusted_expiration_date: calculatedExpiration
          });
        
        // Log discrepancy
        console.warn(
          `Expiration mismatch for ${subscription.id}: ` +
          `stored=${subscription.adjusted_expiration_date}, ` +
          `calculated=${calculatedExpiration}`
        );
      }
    });
  }
}
```

### Operational Runbooks

#### Runbook: Handle Stuck Transfer

```markdown
## Scenario: Ownership transfer stuck in "in_progress" state

### Detection
- Alert: ownership_transfer.stuck > 1 hour
- Query: SELECT * FROM ownership_transfers WHERE status = 'in_progress' 
         AND initiated_at < NOW() - INTERVAL '1 hour'

### Investigation
1. Check saga workflow status in Temporal UI
2. Review event log for subscription
3. Check outbox for pending messages

### Resolution
1. If saga workflow failed: manually trigger compensation
2. If workflow lost: mark transfer as failed, restore original state
3. Notify affected users

### SQL Commands
```
-- Mark transfer as failed
UPDATE ownership_transfers 
SET status = 'failed', 
    completed_at = NOW() 
WHERE id = '<transfer_id>';

-- Restore subscription to original owner if needed
UPDATE subscriptions 
SET owner_id = '<original_owner>',
    version = version + 1
WHERE id = '<subscription_id>';
```
```

## Performance Optimization

### Indexing Strategy

```sql
-- Critical read paths
CREATE INDEX CONCURRENTLY idx_subscription_owner_status 
ON subscriptions(owner_id, status);

CREATE INDEX CONCURRENTLY idx_subscription_expiration_status
ON subscriptions(adjusted_expiration_date, status)
WHERE status IN ('ACTIVE', 'FROZEN');

CREATE INDEX CONCURRENTLY idx_events_aggregate_version
ON subscription_events(aggregate_id, event_version);

CREATE INDEX CONCURRENTLY idx_outbox_pending
ON outbox(created_at)
WHERE status = 'pending';

-- Partial indexes for specific queries
CREATE INDEX CONCURRENTLY idx_subscription_frozen
ON subscriptions(queue_id, slot_index)
WHERE status = 'FROZEN';
```

### Query Optimization

```typescript
// BAD: N+1 query problem
async function getSubscriptionsWithExpiration(ownerIds: UUID[]) {
  const subscriptions = await db('subscriptions')
    .whereIn('owner_id', ownerIds)
    .select();
  
  for (const sub of subscriptions) {
    sub.expiration = await calculateExpiration(sub.id);  // N queries!
  }
  
  return subscriptions;
}

// GOOD: Use materialized view and batch load
async function getSubscriptionsWithExpirationOptimized(ownerIds: UUID[]) {
  return await db('subscription_expiration_view')
    .whereIn('owner_id', ownerIds)
    .select();
}
```

### Caching Strategy

```typescript
class SubscriptionCache {
  private redis: Redis;
  
  async getSubscription(id: UUID): Promise<Subscription | null> {
    // Check L1: in-memory cache (very fast, local)
    const l1 = memoryCache.get(`sub:${id}`);
    if (l1) return l1;
    
    // Check L2: Redis (fast, distributed)
    const l2 = await this.redis.get(`sub:${id}`);
    if (l2) {
      const sub = JSON.parse(l2);
      memoryCache.set(`sub:${id}`, sub, 60);  // L1 TTL: 1 min
      return sub;
    }
    
    // Miss: load from database
    const sub = await db('subscription_expiration_view')
      .where('subscription_id', id)
      .first();
    
    if (sub) {
      await this.redis.setex(`sub:${id}`, 300, JSON.stringify(sub));  // L2 TTL: 5 min
      memoryCache.set(`sub:${id}`, sub, 60);
    }
    
    return sub;
  }
  
  async invalidate(id: UUID) {
    memoryCache.delete(`sub:${id}`);
    await this.redis.del(`sub:${id}`);
  }
}

// Invalidate cache on state change (event handler)
eventBus.on('SubscriptionFrozen', async (event) => {
  await subscriptionCache.invalidate(event.aggregate_id);
});
```

## Security Considerations

### Authorization Model

```typescript
interface Permission {
  resource: 'subscription';
  action: 'freeze' | 'unfreeze' | 'transfer' | 'view';
  constraints?: {
    owner_only?: boolean;
    admin_override?: boolean;
  };
}

async function checkPermission(
  actorId: UUID,
  subscriptionId: UUID,
  action: string
): Promise<boolean> {
  const subscription = await db('subscriptions')
    .where('id', subscriptionId)
    .first();
  
  const actor = await db('users')
    .where('id', actorId)
    .first();
  
  // Owner can perform all operations
  if (subscription.owner_id === actorId) {
    return true;
  }
  
  // Admin can override
  if (actor.role === 'admin' && action !== 'transfer') {
    await auditLog.record({
      action: 'admin_override',
      actor_id: actorId,
      subscription_id: subscriptionId,
      timestamp: new Date()
    });
    return true;
  }
  
  return false;
}
```

### Audit Logging

```typescript
class AuditLogger {
  async logOperation(operation: {
    actor_id: UUID;
    actor_type: 'user' | 'admin' | 'system';
    action: string;
    resource_type: string;
    resource_id: UUID;
    ip_address?: string;
    user_agent?: string;
    success: boolean;
    error_message?: string;
    metadata?: object;
  }) {
    await db('audit_log').insert({
      id: generateUUID(),
      ...operation,
      timestamp: new Date()
    });
  }
}

// Usage in command handler
async function handleCommand(command: Command, context: RequestContext) {
  const startTime = Date.now();
  let success = false;
  let error = null;
  
  try {
    const result = await executeCommand(command);
    success = true;
    return result;
  } catch (e) {
    error = e;
    throw e;
  } finally {
    await auditLogger.logOperation({
      actor_id: context.userId,
      actor_type: context.userRole,
      action: command.type,
      resource_type: 'subscription',
      resource_id: command.subscriptionId,
      ip_address: context.ipAddress,
      user_agent: context.userAgent,
      success,
      error_message: error?.message,
      metadata: {
        duration_ms: Date.now() - startTime,
        correlation_id: command.correlationId
      }
    });
  }
}
```

## Disaster Recovery

### Backup Strategy

```bash
#!/bin/bash
# Daily backup script

# Full database backup
pg_dump -h $DB_HOST -U $DB_USER -d $DB_NAME \
  -F custom -f /backups/db_$(date +%Y%m%d).dump

# Event store backup (most critical)
pg_dump -h $DB_HOST -U $DB_USER -d $DB_NAME \
  -t subscription_events \
  -F custom -f /backups/events_$(date +%Y%m%d).dump

# Upload to S3 with encryption
aws s3 cp /backups/db_$(date +%Y%m%d).dump \
  s3://backups/subscriptions/ \
  --sse AES256

# Retain 30 days
find /backups -name "*.dump" -mtime +30 -delete
```

### Event Store Replay

```typescript
async function rebuildStateFromEvents(subscriptionId: UUID) {
  // Load all events
  const events = await db('subscription_events')
    .where('aggregate_id', subscriptionId)
    .orderBy('event_version', 'asc')
    .select();
  
  // Initialize empty state
  let state: SubscriptionState = {
    id: subscriptionId,
    status: null,
    owner_id: null,
    slot_index: null,
    total_freeze_duration: 0
  };
  
  // Replay events
  for (const event of events) {
    state = applyEvent(state, event);
  }
  
  // Verify against current database state
  const currentState = await db('subscriptions')
    .where('id', subscriptionId)
    .first();
  
  if (!statesMatch(state, currentState)) {
    throw new Error(
      `State mismatch for ${subscriptionId}: ` +
      `events=${JSON.stringify(state)}, ` +
      `db=${JSON.stringify(currentState)}`
    );
  }
  
  return state;
}

function applyEvent(state: SubscriptionState, event: Event): SubscriptionState {
  switch (event.event_type) {
    case 'SubscriptionFrozen':
      return { ...state, status: 'FROZEN' };
      
    case 'SubscriptionUnfrozen':
      return {
        ...state,
        status: 'ACTIVE',
        total_freeze_duration: state.total_freeze_duration + 
          event.event_data.frozen_duration
      };
      
    case 'OwnershipTransferred':
      return {
        ...state,
        owner_id: event.event_data.to_owner,
        slot_index: event.event_data.slot_reallocation.inserted_at_slot
      };
      
    default:
      return state;
  }
}
```

## Implementation Checklist

### Phase 1: Foundation (Weeks 1-3)
- [ ] Set up PostgreSQL database with replication
- [ ] Implement core domain models (Subscription, Queue)
- [ ] Build state machine with transition validation
- [ ] Create event store table and persistence logic
- [ ] Implement command handlers for freeze/unfreeze/transfer
- [ ] Write unit tests for state machine
- [ ] Implement slot shift algorithm with locking

### Phase 2: Consistency (Weeks 4-5)
- [ ] Implement transactional outbox pattern
- [ ] Add optimistic locking with version numbers
- [ ] Build expiration calculation service
- [ ] Create materialized views for expiration queries
- [ ] Write integration tests for transaction boundaries
- [ ] Implement reconciliation jobs

### Phase 3: Scalability (Weeks 6-7)
- [ ] Set up Temporal workflow engine
- [ ] Implement saga orchestration for freeze/transfer
- [ ] Build compensation handlers
- [ ] Create outbox processor (background worker)
- [ ] Integrate message queue (Kafka/RabbitMQ)
- [ ] Load testing and performance tuning

### Phase 4: Observability (Week 8)
- [ ] Add distributed tracing (OpenTelemetry)
- [ ] Implement metrics collection (Prometheus)
- [ ] Set up dashboards (Grafana)
- [ ] Configure alerting rules
- [ ] Create operational runbooks

### Phase 5: Production Readiness (Weeks 9-10)
- [ ] Security audit (permission model, SQL injection)
- [ ] Implement rate limiting and abuse prevention
- [ ] Set up backup and disaster recovery
- [ ] Write API documentation
- [ ] Create admin tools for manual operations
- [ ] Perform chaos engineering tests
- [ ] User acceptance testing

## Conclusion

This architecture provides a comprehensive, production-ready solution for managing subscription freezes, slot shifting, ownership transfers, and expiration date tracking with the following guarantees:[1]

**Consistency (95/100)**: ACID transactions ensure strong consistency for core state, event sourcing provides complete audit trail, and optimistic locking prevents race conditions.

**Scalability (90/100)**: Horizontal scaling via saga workers, non-blocking async processing, and materialized views for read performance allow the system to handle high volume.

**Audit/Debug (98/100)**: Event sourcing captures every state change with causal chain tracking, enabling point-in-time reconstruction, forensic analysis, and compliance reporting.

**Expiration Tracking (100/100)**: Deterministic calculation from immutable events, materialized views for fast queries, and reconciliation jobs ensure expiration dates are always accurate and easily identifiable.

The hybrid architecture balances the strengths of multiple patterns—event sourcing for audit, ACID transactions for consistency, and saga orchestration for scalability—into a cohesive system that handles all identified edge cases reliably.[1]

[1](https://ppl-ai-file-upload.s3.amazonaws.com/web/direct-files/attachments/66050307/b9394180-18ca-4f3f-a804-d40b76d6e645/paste.txt)
[2](https://ppl-ai-file-upload.s3.amazonaws.com/web/direct-files/attachments/66050307/109260cd-622f-40e2-b744-2ee218241096/paste-2.txt)
