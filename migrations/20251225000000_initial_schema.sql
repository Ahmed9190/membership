-- Enable UUID extension
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- Subscriptions Table
CREATE TABLE subscriptions (
    id UUID PRIMARY KEY,
    owner_id UUID NOT NULL,
    status VARCHAR(50) NOT NULL,
    slot_index INTEGER,
    queue_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    original_expiration_date TIMESTAMPTZ NOT NULL,
    adjusted_expiration_date TIMESTAMPTZ NOT NULL,
    total_freeze_duration INTERVAL NOT NULL DEFAULT '0',
    version INTEGER NOT NULL DEFAULT 1,
    CONSTRAINT unique_slot_per_queue UNIQUE (queue_id, slot_index)
);

CREATE INDEX idx_subscription_owner ON subscriptions(owner_id);
CREATE INDEX idx_subscription_status ON subscriptions(status);
CREATE INDEX idx_subscription_expiration ON subscriptions(adjusted_expiration_date);
CREATE INDEX idx_subscription_queue_slot ON subscriptions(queue_id, slot_index);

-- Subscription Events Table (Event Store)
CREATE TABLE subscription_events (
    event_id UUID PRIMARY KEY,
    aggregate_id UUID NOT NULL REFERENCES subscriptions(id),
    aggregate_type VARCHAR(50) NOT NULL DEFAULT 'Subscription',
    event_type VARCHAR(100) NOT NULL,
    event_data JSONB NOT NULL,
    event_version INTEGER NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    actor_id UUID,
    correlation_id UUID,
    CONSTRAINT unique_aggregate_version UNIQUE (aggregate_id, event_version)
);

CREATE INDEX idx_events_aggregate ON subscription_events(aggregate_id, event_version);
CREATE INDEX idx_events_type ON subscription_events(event_type);
CREATE INDEX idx_events_occurred ON subscription_events(occurred_at);
CREATE INDEX idx_events_correlation ON subscription_events(correlation_id);
