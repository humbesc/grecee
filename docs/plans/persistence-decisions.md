# State persistence: owner decisions (2027-01-01)

Scope: framework-level state only: app and screen UI state (what is open or
closed, layout, config). Not user data: an app keeps its own data (sessions,
records) in its own database.

| # | Topic | Decision |
|---|-------|----------|
| 1 | What is saved | Only fields that are marked (`#[persist]`); the rest stays in memory |
| 2 | Format | RON (Rust-native, readable) by default |
| 3 | Where | Mix: the framework ships a default backend (a file in the OS app-data dir) and a pluggable `Storage` trait; whoever creates a store (an app) decides where it is saved and the logic to save it |
| 4 | When | On close, and on demand (`save()`); no autosave by default |
| 5 | Version changes | A version number per store plus a migrate function |
| 6 | Scope | All are valid: global (app), per user/session, per screen. The key names the scope |
| 7 | UI state | Saved: panel sizes, NavBar folded groups, theme, open/closed state |
| 8 | Secrets | Go to the OS keyring, never to the file |

Draft shape (to be designed): `#[derive(Persist)]` with `#[greece(persist(key, version, migrate, scope, storage))]`
and `#[persist]` / `#[persist(secret)]` field attributes; a `Storage` trait in greece-core
(C2 State) with a default RON file backend; load before the window opens in store
dependency order; save on session end and on `save()` through `Io` with an atomic
write (temp file + rename); a framework `UiState` store for shell and component UI
state keyed by element id.

Assumption to confirm: item 2 was answered "v", read as b (RON).
