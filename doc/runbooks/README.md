# Runbooks

Operational runbooks for this project. Each runbook captures the **exact commands that work** in production, including gotchas and troubleshooting steps discovered during setup.

These are living documents — update them when configuration changes.

## Naming Convention

`<procedure-name>.md` — descriptive kebab-case (e.g., `deploy-production.yml`, `rotate-secrets.md`, `db-restore.md`).

## Index

| Runbook | Description |
|---------|-------------|
| [daily-driver-splash-qwen4.md](daily-driver-splash-qwen4.md) | Designated daily-driver launch, verification, sampling policy, and fallback recipes (`Splash 1.7.7 + DFlash2`, `UD-Q6_K_XL`, 1M context) |
| [model-screening.md](model-screening.md) | Gate 1 third-party checkpoint intake (`gguf-radar` + `modelaudit`), integrity verification, and localhost runtime containment |
| [wiki-lint.md](wiki-lint.md) | Health-check the `doc/` LLM Wiki: freshness, contradictions, orphans, coverage, ticket↔wiki consistency |

## Runbook Template

````markdown
# <Procedure Name>

## Purpose
What problem this runbook solves.

## When to Use
Trigger conditions or schedule.

## Prerequisites
- Credentials, tools, access

## Procedure

### Step 1 — <Action>

```shell
# exact command
```

Expected output:

```
...
```

### Step 2 — <Action>
...

## Verification
How to confirm the procedure succeeded.

## Rollback
How to undo if something goes wrong.

## Gotchas
Known failure modes and fixes.
````

## Related

- Wiki hub: [Overview](../overview.md) · [Index](../index.md)
- [Implementation Plans](../plans/README.md)
- [System Architecture](../architecture/README.md)
