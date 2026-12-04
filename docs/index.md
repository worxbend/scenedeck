# SceneDeck Documentation

This directory contains the detailed SceneDeck documentation.

## For Users

- [OBS operating workspace](obs-operating-workspace.md): native source/output
  controls, the Live scene wall, Studio Mode, Sources and output evidence.
- [User guide](user-guide.md): OBS setup, connection workflow, Live page,
  Sources, Inventory, Graph, Doctor, Settings, and troubleshooting.
- [Configuration](configuration.md): config files, registry files, keyring
  storage, and local scene roles.
- [Custom themes](custom-themes.md): built-in theme families, custom light/dark
  CSS files, fallback behavior, and reset instructions.
- [Theme CSS reference](theme-css-reference.md): stable CSS classes and safe
  theming patterns.

## For Developers

- [Developer guide](developer-guide.md): local setup, build commands,
  validation, logging, and contribution workflow.
- [Architecture overview](architecture.md): runtime model, controller flow,
  OBS boundary, state ownership, and threading rules.
- [ADR 0001: bounded contexts inside one crate](adr/0001-bounded-contexts.md):
  the contexts SceneDeck is reorganized around, their dependency rules, and the
  rename rule.
- [Ubiquitous language](ubiquitous-language.md): one term per concept, with
  today's and target identifiers.
- [ADR 0002: observation fences and counter policies](adr/0002-observation-fences-and-counters.md):
  why AppState keeps a revision fence and an Instant fence, and how its
  counters behave at `u64::MAX`.
- [Codebase overview](codebase-overview.md): directory-by-directory map of the
  repository and where common changes belong.
- [OBS WebSocket integration](obs-websocket.md): what SceneDeck currently reads,
  writes, and listens to over the OBS WebSocket protocol.
- [UI state updates](ui-state-updates.md): the timers that refresh widgets
  from `AppState`, and why pages update in place instead of rebuilding.

## Verification

- [Manual test plan](manual-test-plan.md): the checklist for validating
  SceneDeck against a real OBS instance.
- [Manual test runs](manual-test-runs.md): recorded manual runs, with their
  environment, results and non-claims.

## Packaging

- [Flatpak packaging](../packaging/flatpak/README.md): GNOME runtime Flatpak
  build and install workflow.

## Product site

- [Product site](../site/README.md): the static site's sources, scripts,
  tests and publishing steps.
