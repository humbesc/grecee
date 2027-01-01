# State persistence: owner decisions (2027-01-01)

Scope: framework-level state only: app and screen UI state (what is open or
closed, layout, config). Not user data: an app keeps its own data (sessions,
records) in its own database.

| # | Topic | Decision |
|---|-------|----------|
| 1 | What is saved | Only fields that are marked (`#[persist]`); the rest stays in memory |
| 2 | Format | JSON by default |
| 3 | Where | Only the local file backend for now. Design stays a mix: the framework ships a default backend (a file in the OS app-data dir) and a pluggable `Storage` trait; whoever creates a store (an app) decides where it is saved and the logic to save it |
| 4 | When | Autosave with a batching debounce: changes are collected and written together after a quiet period, never one write per change. Also on close and on demand (`save()`) |
| 5 | Version changes | A version number per store plus a migrate function |
| 6 | Scope | All are valid: global (app), per user/session, per screen. The key names the scope |
| 7 | UI state | Saved automatically by the framework (no opt-in): panel sizes, NavBar folded groups, theme, open/closed state |
| 8 | Secrets | Go to the OS keyring, never to the file |

Draft shape (to be designed): `#[derive(Persist)]` with `#[greece(persist(key, version, migrate, scope, storage))]`
and `#[persist]` / `#[persist(secret)]` field attributes; a `Storage` trait in greece-core
(C2 State) with a default JSON file backend; load before the window opens in store
dependency order; save on a batching debounce, on session end and on `save()` through `Io` with an atomic
write (temp file + rename); a framework `UiState` store for shell and component UI
state keyed by element id.

Updated 15:09: format JSON (not RON), batching autosave, UI state saved automatically, local file backend only for now.

## Details (15:11)

| # | Topic | Decision |
|---|-------|----------|
| 9 | Batch timing | Write after 1 s with no changes (no maximum wait) |
| 10 | Files | One file per store (e.g. `cart.json`, `ui.json`) |
| 11 | Errors | Damaged file or failed migration: start from scratch (defaults) |
| 12 | Per-screen UI state | Saved too: scroll position and the open tab of each screen |
