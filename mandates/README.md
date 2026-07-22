# Mandate Templates

This directory contains example mandate definitions for common agent delegation patterns.

## Templates

- `basic-spend.yaml` — Agent authorized to spend up to a daily limit on any category
- `api-only.yaml` — Agent authorized to spend only on API/compute services
- `escrow-agent.yaml` — Agent authorized to create and release escrow payments

## Mandate Fields

| Field | Type | Description |
|---|---|---|
| `principal_id` | UUID | The KYC'd human who issues the mandate |
| `agent_id` | UUID | The autonomous agent receiving authority |
| `max_spend` | Koin | Maximum total spend over mandate lifetime |
| `daily_limit` | Koin | Maximum spend per day |
| `allowed_categories` | string[] | Restrict spending to specific service categories |
| `expires_at` | datetime | Optional expiration timestamp |
