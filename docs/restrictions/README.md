# Restrictions

Hard constraints of this project. Each entry gives the rule, the reason and where it is enforced. Read these before
writing a plan.

- [deletion-safety.md](deletion-safety.md) — destructive file operations: only on the user's explicit action, Trash
  first, no links followed out, one deletion point, a development build only inside a sandbox, tests away from the
  real home, an agent's commands no way round them.
- [privacy.md](privacy.md) — no network, no telemetry, local data only, the dry run's log, the agent's socket (no port),
  the debug journal.
- [dependencies.md](dependencies.md) — permissive licences in the app, the MPL-2.0 exception for Tauri, exact versions,
  locked builds and sources.
- [repository.md](repository.md) — English only, clean room, documentation in `docs/`, licence, commit messages,
  generated and protected files, hooks.

## Format

```markdown
## <Short name>

- **Rule:** what is required or forbidden.
- **Why:** the reason.
- **Enforced by:** the code, lint, test or hook that holds it (or "review" when nothing automatic does yet).
```
