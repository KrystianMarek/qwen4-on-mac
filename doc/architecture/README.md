# System Architecture

Architecture documents for this project — components, data flow, trust model, deployment topology.

## Naming Convention

`<component>.md` — one file per major component or subsystem.

## Index

| Document | Description |
|----------|-------------|
| [qwen4-engine-codegraph-analysis.md](qwen4-engine-codegraph-analysis.md) | CodeGraph & source comparison of 6 cloned Apple Silicon Qwen4 engines (`omlx`, `mlx-serve`, `splash`, `TensorFold`, `nanoattention`, `llama.cpp`) |

## Document Template

```markdown
# <Component Name>

## Purpose
What this component does and who uses it.

## Context
Where it sits in the overall system.

## Interfaces
- Inputs, outputs, APIs, events

## Internals
- Key modules, data structures, algorithms

## Dependencies
- Other components, external services

## Operational Notes
- Scaling, failure modes, SLOs

## References
- Related ADRs, plans, runbooks
```

## Related

- Wiki hub: [Overview](../overview.md) · [Index](../index.md)
- [Architecture Decisions](../decisions/README.md)
- [Implementation Plans](../plans/README.md)
- [Development Guides](../development/README.md)
