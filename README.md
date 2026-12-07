# Childhood Commander

A two-panel file manager for macOS: a Rust core, a Tauri 2 shell and a React interface.

Early days: the repository is set up, the file manager itself is not built yet. What it is for:
[`docs/goal.md`](./docs/goal.md).

## Develop

```bash
npm install   # also installs the git hooks
npm run dev   # the app in development mode
npm test      # Rust, UI and repository script tests
npm run sandbox -- <feature|all>   # writes sandbox/<feature> from its case file
npm run dev:sandbox -- <feature|path>   # the app inside a sandbox
```

A development build outside a sandbox runs a dry run: it writes nothing.

How to work in this repository: [`docs/`](./docs/README.md), starting with [`workflow.md`](./docs/workflow.md) and
[`quality.md`](./docs/quality.md).

## Licence

MIT OR Apache-2.0, at your option ([`LICENSE-MIT`](./LICENSE-MIT), [`LICENSE-APACHE`](./LICENSE-APACHE)).
