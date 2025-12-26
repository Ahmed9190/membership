-- 1. subscriptions (Current State)
CREATE TABLE IF NOT EXISTS subscriptions (
    id UUID PRIMARY KEY,
    owner_id UUID NOT NULL, -- REFERENCES users(id) -- users table not defined in snippet, assuming external or skipped
    plan_id UUID NOT NULL, -- REFERENCES plans(id)
    status VARCHAR(50) NOT NULL,
    slot_index INTEGER,
    queue_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    term_length INTERVAL NOT NULL,
    original_expiration_date TIMESTAMPTZ NOT NULL,
    adjusted_expiration_date TIMESTAMPTZ NOT NULL,
    total_freeze_duration INTERVAL DEFAULT '0',
    version INTEGER NOT NULL DEFAULT 1,
    last_modified_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_modified_by UUID,
    CONSTRAINT unique_slot_per_queue UNIQUE (queue_id, slot_index) DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX IF NOT EXISTS idx_subscription_owner ON subscriptions(owner_id);
CREATE INDEX IF NOT EXISTS idx_subscription_status ON subscriptions(status);
CREATE INDEX IF NOT EXISTS idx_subscription_expiration ON subscriptions(adjusted_expiration_date);
CREATE INDEX IF NOT EXISTS idx_subscription_queue_slot ON subscriptions(queue_id, slot_index);

-- 2. subscription_events (Event Store)
CREATE TABLE IF NOT EXISTS subscription_events (
    event_id UUID PRIMARY KEY,
    aggregate_id UUID NOT NULL,
    aggregate_type VARCHAR(50) NOT NULL DEFAULT 'Subscription',
    event_type VARCHAR(100) NOT NULL,
    event_data JSONB NOT NULL,
    event_version INTEGER NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    actor_id UUID,
    actor_type VARCHAR(50),
    correlation_id UUID,
    causation_id UUID,
    metadata JSONB,
    CONSTRAINT unique_aggregate_version UNIQUE (aggregate_id, event_version)
);

CREATE INDEX IF NOT EXISTS idx_events_aggregate ON subscription_events(aggregate_id, event_version);
CREATE INDEX IF NOT EXISTS idx_events_type ON subscription_events(event_type);
CREATE INDEX IF NOT EXISTS idx_events_occurred ON subscription_events(occurred_at);
CREATE INDEX IF NOT EXISTS idx_events_correlation ON subscription_events(correlation_id);

-- 3. slot_queue_state (Materialized View / Table)
CREATE TABLE IF NOT EXISTS slot_queue_state (
    queue_id UUID NOT NULL,
    max_slot_index INTEGER NOT NULL,
    subscription_count INTEGER NOT NULL,
    last_shift_at TIMESTAMPTZ,
    version INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (queue_id)
);

-- 4. outbox (Transactional Outbox Pattern)
CREATE TABLE IF NOT EXISTS outbox (
    id UUID PRIMARY KEY,
    event_id UUID NOT NULL REFERENCES subscription_events(event_id),
    event_type VARCHAR(100) NOT NULL,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ,
    retry_count INTEGER DEFAULT 0,
    last_error TEXT,
    status VARCHAR(20) DEFAULT 'pending'
);

CREATE INDEX IF NOT EXISTS idx_outbox_pending ON outbox(status, created_at) 
    WHERE status = 'pending';

-- 5. ownership_transfers (Tracking Transfer State)
CREATE TABLE IF NOT EXISTS ownership_transfers (
    id UUID PRIMARY KEY,
    subscription_id UUID NOT NULL REFERENCES subscriptions(id),
    from_owner_id UUID NOT NULL,
    to_owner_id UUID NOT NULL,
    initiated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    status VARCHAR(50) NOT NULL,
    original_slot_index INTEGER,
    new_slot_index INTEGER,
    transfer_metadata JSONB
);

CREATE INDEX IF NOT EXISTS idx_transfers_subscription ON ownership_transfers(subscription_id);
CREATE INDEX IF NOT EXISTS idx_transfers_status ON ownership_transfers(status);
