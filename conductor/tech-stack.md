# Technology Stack

## Core
- **Programming Language:** Rust (Edition 2024)
- **Architecture:** Hybrid approach combining Event Sourcing, ACID transactions, and Saga orchestration.

## Persistence
- **Primary Database:** PostgreSQL (Targeting high consistency and ACID compliance)
- **Message Store:** `subscription_events` table (PostgreSQL-based event store)
- **Outbox Pattern:** Transactional outbox implementation within PostgreSQL.
- **ORM/Query Builder:** `sqlx` (with `postgres`, `runtime-tokio-rustls`, `chrono`, `uuid`, `json`, and `time` features)

## Orchestration & Messaging
- **Workflow Engine:** Temporal (for Saga orchestration)
- **Message Queue:** Kafka or RabbitMQ (for async event distribution)

## Infrastructure & Observability
- **Containerization:** Docker (Used for external services including PostgreSQL, Temporal, Redis, and Message Queues)
- **Caching:** Redis (for fast read access to subscription states)
- **Tracing:** OpenTelemetry
- **Metrics:** Prometheus & Grafana
