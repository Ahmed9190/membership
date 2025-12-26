# membership

A robust Rust-based Membership Management System implementing Subscription Freeze, Shift, and Ownership Transfer logic using Domain-Driven Design and Clean Architecture constraints.

## Logic Implemented

- **Subscription Domain**: Active, Frozen, Unfreezing, OwnershipTransfer states.
- **Queue Logic**: Slot shifting logic for freezing (remove & shift left) and unfreezing (insert & shift right).
- **Persistence**: Event Sourcing approach with PostgreSQL (Events + Current State View).
- **API**: HTTP endpoints via Axum.

## Architecture

- **Domain Layer**: `src/domain` - Pure logic (Subscription, Queue).
- **Application Layer**: `src/application` - Command Handlers (Freeze, Unfreeze, Transfer).
- **Infrastructure Layer**: `src/infrastructure` - PostgreSQL Persistence using SQLx.
- **API Layer**: `src/api` - Axum Routes.

## Pre-requisites

- Rust 1.75+
- PostgreSQL
- `sqlx-cli`

## Setup

1. **Environment**:
   create `.env` with:

   ```bash
   DATABASE_URL=postgres://user:password@localhost:5432/membership_db
   ```

2. **Migrations**:

   ```bash
   sqlx db create
   sqlx migrate run --source migrations
   ```

3. **Run**:
   ```bash
   cargo run
   ```

## Testing

Run unit tests covering domain logic and command handling:

```bash
cargo test
```

## Reference

See `product.md` and `tech-stack.md` for detailed specifications.
