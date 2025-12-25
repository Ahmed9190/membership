# Specification: PostgreSQL Schema and Event Store Persistence

## Overview
This track focuses on setting up the persistence layer for the membership system. We will implement the PostgreSQL schema for the `subscriptions` table and the `subscription_events` table (Event Store). We will also set up the `sqlx` database connection and implement the repositories to save and load data.

**CRITICAL:** This implementation must strictly adhere to the requirements and edge cases defined in `conductor/comprehensive_test_cases.md`, specifically related to data persistence and event sourcing.

## Requirements

### 1. Database Schema
- **subscriptions:**
  - `id`: UUID (Primary Key)
  - `owner_id`: UUID
  - `status`: VARCHAR
  - `slot_index`: INTEGER (Nullable)
  - `queue_id`: UUID
  - `created_at`: TIMESTAMPTZ
  - `original_expiration_date`: TIMESTAMPTZ
  - `adjusted_expiration_date`: TIMESTAMPTZ
  - `total_freeze_duration`: INTERVAL (or BIGINT milliseconds)
  - `version`: INTEGER (Optimistic Locking)
- **subscription_events:**
  - `event_id`: UUID (Primary Key)
  - `aggregate_id`: UUID (Foreign Key to subscriptions.id)
  - `aggregate_type`: VARCHAR
  - `event_type`: VARCHAR
  - `event_data`: JSONB
  - `event_version`: INTEGER
  - `occurred_at`: TIMESTAMPTZ
  - `actor_id`: UUID (Nullable)
  - `correlation_id`: UUID (Nullable)

### 2. Rust Implementation
- **Dependencies:** `sqlx` (Postgres, Runtime Tokio), `tokio`.
- **Repository Pattern:**
  - `SubscriptionRepository` trait.
  - `PostgresSubscriptionRepository` implementation.
  - Methods: `save`, `find_by_id`, `append_event`.
- **Event Sourcing:**
  - Ensure events are appended transactionally.
  - Ensure the `subscriptions` projection (read model) is updated transactionally with the event append (Dual Write / State Update in same transaction for consistency as per architecture).

## Success Criteria
- PostgreSQL migrations run successfully.
- Can save a new `Subscription` to the database.
- Can retrieve a `Subscription` by ID.
- Can append events to `subscription_events`.
- Optimistic locking prevents concurrent updates (version check).
- Integration tests with a real (Dockerized) Postgres database pass.
