# Persistence of store and UI state (design for approval)

Branch `unestable-dev`, worktree `wt-integ`. Binding input: `docs/plans/persistence-decisions.md`
(decisions **D1 to D12**, cited as "D#"). Also read: `framework-gaps.md` sections 2 and 3,
`blocks-and-motion-design.md` section 5 (state conventions), `ui-design-system.md` section 2.1
(SOLID rules, cited "R#" for 2.1.2 rule #). Paths are relative to `crates/`. "UI" = `greece-ui/src`,
"CORE" = `greece-core/src`.

Nothing in this document has been built or compiled. Every "today" claim was read from the code at
the lines cited.

---

## Part A. Inventory from the code

### A.1 Store system

| What | Where | Fact |
|---|---|---|
| `Store` trait | `CORE/store.rs:44-88` | `create`, `install`, `deps()`, `has_session_end_hook`, `on_session_end`, `global`, `store_def`. No persistence hook. |
| `StoreDef` | `CORE/store.rs:17-26` | `type_id`, `deps`, `factory`, `on_session_end`. No key, no version. |
| Init order | `CORE/store.rs:227-270`, `309-326` | `init_stores` sorts by `deps` (topological, cycle and missing-dep panics) and runs each factory once. **This is where a load step fits**: one call per store, already in dependency order. |
| Derive | `greece-macros/src/store.rs:7-109` | Struct only (`:9`), no generics (`:18`). `create` is `Default::default()` (`:41`) or `init = "path"` (`:29-36`). |
| Derive attributes | `greece-macros/src/store.rs:111-153` | Only `#[greece(init = "..", on_session_end = "..")]`. **Any other key is a hard error** (`:146`). `deps` has no attribute (gap 3, `framework-gaps.md:59-61`), although `Store::deps()` exists (`CORE/store.rs:52`). |
| Registration | `CORE/app/mod.rs:312-315`, facade `greece/src/facade.rs:226-229` | `App::store::<S>()` pushes `S::store_def()`. |
| Session end | `CORE/store.rs:286-291`, `312-326`, `378-386`; `CORE/app/root.rs:112-116`; `CORE/app/bootstrap.rs:182-188` | `end_session` emits `SessionEndEvent`; `Root::session_ended` runs the hooks. **Nothing in production calls `end_session`**: a grep of `core`, `greece` and `gallery` finds only the definition and the re-export (`CORE/lib.rs:56`). So "flush on close" has no trigger today. |
| Bootstrap order | `CORE/app/bootstrap.rs:31-55` | `install_globals` (theme runs here, `:129-131`), router, `init_stores` (`:48`), then `Io::new()` (`:51-52`), then shells (`:55`), then screens and window (`:79-99`). **`Io` does not exist yet when stores are created.** |
| `Io` | `CORE/io.rs:18-106` | tokio runtime. `spawn(future, cx, apply)` runs a `Send` future off-thread and applies the result on the main thread; dropping the `Task` aborts both. Gives us the async write path. It calls `notify_root` after every apply (`:103`), so a finished save would redraw the root; the design avoids that (see 4.5). |
| No persistence today | `framework-gaps.md:62` | Stores live in memory for one session. |

### A.2 Dependencies available

| Item | Fact |
|---|---|
| Workspace deps | `Cargo.toml:18-39`: gpui, gpui_platform, fluent-*, unic-langid, proptest, futures, log, tokio (`fs`, `io-util`, `sync`, `time` on). **No serde, no serde_json, no dirs, no keyring.** |
| Transitive only | `Cargo.lock` already contains `serde 1.0.230`, `serde_json 1.0.158`, `dirs 6.0.0`, `tempfile 3.27.0` (through gpui). They are not declared by any Greece crate, so each must be added to `[workspace.dependencies]`. No `keyring` in the lock. |
| `greece-core` deps | `greece-core/Cargo.toml:9-15`: gpui, gpui_platform, tokio, futures, log, **greece-ui**. Core already depends on ui. |
| `greece-ui` deps | `greece-ui/Cargo.toml:9-16`: fluent, gpui, log, unic-langid. Ui must stay free of core (`ui-design-system.md` principle 8, R7). |
| `greece-macros` deps | `greece-macros/Cargo.toml:12-15`: proc-macro2, quote, syn (full). Enough for a new derive. Generated code refers to `::greece_core::...` (`greece-macros/src/store.rs:32`). |
| App dir | `App::new(bundle_id)` keeps `bundle_id` (`CORE/app/mod.rs:96-99`), used today only as the window `app_id` (`CORE/app/bootstrap.rs:214`). It is the natural app-data folder name. |

### A.3 Places where state lives, and whether they persist

"Controlled" = the caller owns the value (blocks doc rule 1). "Keyed" = `window.use_keyed_state`
(rule 2). "Stable id?" = whether the id survives a rebuild and a restart.

| # | State | Where (file:line) | Kind | Stable id today? | Persist? (decision) |
|---|---|---|---|---|---|
| 1 | Side panel inline size, Left/Right/... | `RegionResizer.sizes: BTreeMap<Region, Pixels>` `CORE/shell/resizer.rs:123-133`; written by `resize_region` `:347-354`, cleared `:363-372`; owned by `Resize` `CORE/shell/kit/modules/resize.rs:49-51` | framework-owned field in the shell module | Yes: key is `Region` (enum) plus the shell id (`ShellId` is a name, `CORE/shell/identity.rs:10-14`) | **Yes** (D7: panel sizes) |
| 2 | Side panel open/closed | `Panel.open` `CORE/shell/panel.rs:6-10`, `Sides.regions` `CORE/shell/kit/modules/sides/mod.rs:28-41`, `set_panel_open` `:215-227`, `toggle` `:229-240` | framework field | Region + shell id | **Yes** (D7: open/closed) |
| 3 | "Hidden by drag" flag | `Sides.hidden_by_drag` `sides/mod.rs:39-41` | framework field | Region + shell id | **Yes**, it decides whether a panel restores at its old size (`SIDE_TOGGLE_RESTORE_SIZE` `:25`) |
| 4 | Side panel open springs | `Sides.springs` `sides/mod.rs:33-34` | animation | no | **No** (transient, restart at target) |
| 5 | Nav width (expanded, rail) | `Nav.expanded` `CORE/nav.rs`/`CORE/shell/kit/modules/nav.rs:33-71`; resized through `Region::Left` in (1) | config | n/a | Covered by (1) |
| 6 | NavBar folded groups | `NavBar::folded_groups(impl IntoIterator<usize>)` `UI/components/structure/nav_bar.rs:179-183`; `FoldState.folded: Vec<usize>` `UI/components/structure/nav_group.rs:21-33` | **controlled**, caller keeps `Vec<usize>` (`nav_bar.rs:16-17`, gallery `greece-gallery/src/demos/structure.rs:445-446`) | **No: group *position*, not a name.** Groups have a label `NavMetadata.group: Option<SharedString>` (`CORE/nav.rs:70`, `103`) that can serve as id | **Yes** (D7: NavBar folded groups) |
| 7 | Nav overlay hover, collapsed at Narrow | `Nav` `CORE/shell/kit/modules/nav.rs:218` (`collapsed` is computed from width and `hovered`) | derived | no | **No** |
| 8 | Footing overflow open | `FootingBar.overflow_open` `CORE/shell/kit/modules/footing.rs:26` | transient | no | **No** |
| 9 | Active route / trail | `Router` `CORE/routing.rs:162-` (`trail`, `at`); boot route from `App::initial` `CORE/app/mod.rs:129-138` | framework entity | `RouteKey = (TypeId, variant_index)` `CORE/routing.rs:15-19` | **Not required** by D1-D12. **`TypeId` is not stable between builds**, so it cannot be stored. See 6.4 (open question Q3). |
| 10 | Theme and appearance | `AppearanceSettings` (theme, scale, rounding, row size, opacity, blur, reduce motion, motion pace) `UI/components/settings/appearance.rs:55-88`, its doc says "It has no persistence: the application stores and restores it" (`:52-53`); applied by `apply` `:135-151` through `set_theme` `UI/theme/mod.rs:174-197` into global `ThemeState` `UI/theme/mod.rs:141-150`. The panel is controlled (`AppearanceSettingsPanel::new(id, value)` `:161`) | controlled value; derived global | Panel has an id. The value has no owner in the framework | **Yes** (D7: theme) |
| 11 | Window bounds | `Bounds::centered(.., DEFAULT_BOUNDS_SIZE)` `CORE/app/bootstrap.rs:210-213` | none | n/a | Not in D1-D12. **Not proposed**; see Q4 |
| 12 | Content scroll offset | `Content::render` wraps the view in one `ScrollArea::new("greece-scroll-center")` `CORE/shell/kit/modules/content.rs:80`; `ScrollArea` keeps a keyed `ScrollHandle` at `(id, "handle")` `UI/components/scroll/scroll_area.rs:340-343`, or takes a caller handle `:99-102` | **keyed** (or caller handle) | **One constant id for all screens.** All screens share one keyed handle, so it cannot be per screen as D12 needs | **Yes** (D12: scroll per screen) |
| 13 | Tabs selected index | `TabBar::selected(index)` `UI/components/structure/tabs.rs:142-144`, field `:114` | **controlled** (caller owns `usize`), default 0 | `TabBar::new(id)` has an id (`:123`), tab `id` per tab (`:65`) | **Yes** (D12: open tab per screen) |
| 14 | Tabs "More" menu | keyed `(id, "more")` `tabs.rs:325` | keyed, transient | id | **No** |
| 15 | SidePanel width | `SidePanel::new(id, width)` `UI/components/structure/panel.rs:101-106`; reports via `on_resize` (`:146`); doc: "The width stays with the caller" (`:5-6`) | **controlled** | id (`:101`) | **Yes when the caller is an app panel**; the value sits in the caller's store (a `#[persist]` field) |
| 16 | Dropdown/Menu/Popup/Popover open, select state | keyed `(id, "select-state" / "menu-state" / "popup-state" / "popover-state")` `UI/components/overlay/dropdown.rs:279`, `menu/mod.rs:415`, `popup.rs:123`, `popover.rs:280` | keyed, transient | id | **No**. A popup restored open at boot would surprise. D7 "open/closed" means panels and groups, not floating surfaces |
| 17 | Text input selection, focus, Slider lane, Switch thumb, press, swipe, ticker, carousel handle | keyed: `text_input.rs:328-330`, `slider/lane.rs:71`, `switch.rs:102`, `long_press.rs:245`, `swipe.rs:129`, `ticker.rs:45`, `carousel.rs:123` | keyed, transient | id | **No** |
| 18 | Other `ScrollArea` with an app id | `scroll_area.rs:340-350` | keyed | app-chosen | **Opt-in only** through `.remember()` (see 8.5) |
| 19 | Toast stack, dialog open | `CORE/toast.rs:160-187`, `CORE/app/chrome.rs` | transient | no | **No** |
| 20 | Screen entity fields | `Screen` trait `CORE/screen.rs:40-`, `ScreenReg` `:82-98`; screens are created lazily (`eager` flag `:92`) | app state in a screen | `ScreenReg.key: RouteKey` (not stable); **no name field** | App-owned. Persisted through `#[derive(Persist)]` on a store, or the `ui.json` facts below |
| 21 | `ShellId` | `CORE/shell/identity.rs:10-18` | name (`"Workspace"`, `"Fullscreen"`) | **Yes**, string | Used as key prefix |
| 22 | Route variant names | `#[derive(Route)]` builds `"Enum::Variant"` strings `greece-macros/src/route.rs:38`, exposed as `RouteRegistration::route_entries() -> Vec<(RouteKey, &'static str)>` (`CORE/routing.rs:61-`) | compile-time string | **Yes: stable while the variant is not renamed** | Source for the per-screen key (6.4) |

Findings that shape the design:

1. **Two different kinds of state must persist.** (a) *App stores* the app author defines (rows 15, 20), and (b) *framework UI facts* that today sit in private fields (rows 1-3), in a controlled value nobody owns (6, 10, 13), or in a keyed handle with a shared id (12).
2. **The controlled rule stays.** Rule 1 of `blocks-and-motion-design.md` section 5 says the value is controlled. So persistence must live in the owner of the value (a store or a shell module), never inside a `RenderOnce` component. Components only *read an initial value and report a change*.
3. **Stable ids are missing for three items**: folded groups (position only), screens (`TypeId`), content scroll (one shared id). Section 8.6 fixes each.
4. **Store derive cannot carry the new attributes** (`greece-macros/src/store.rs:146` rejects unknown `greece(..)` keys). The design therefore uses a separate `persist` attribute namespace (2.1).
5. **`Io` is created after stores** (`bootstrap.rs:48` vs `:51`) and **`end_session` is never called**. Both must change (phase 1).

---

## Part B. Design

### 1. Goal, non-goals, layers

**Goal.** A store or a piece of framework UI state marked as persistent survives a restart, with no
code beyond the mark (D1, D7). The app author decides where it is saved (D3).

**Non-goals** (owner scope): no user data, no database, no sync or cloud, no remote backend now, no
encryption of the JSON, no undo history. Secrets never touch the file (D8).

**Layers** (`blocks-and-motion-design.md:36-78`, principle 8):

| Layer | Crate | Adds |
|---|---|---|
| C2 State | `greece-core` new module `persist/` | `Persist` trait, `PersistDef`, `Storage` trait, `FileStorage`, envelope, autosave engine, `SecretStore`, `UiState` store. This is the only place that knows about files and GPUI stores. |
| macros | `greece-macros` new `persist.rs` | `#[derive(Persist)]` |
| UI (U1 foundations) | `greece-ui` new file `UI/ui_memory.rs` | A tiny trait `UiMemory` and a `UiKey` type. **No dependency on core.** Core installs the implementation as a GPUI global (dependency inversion, R8). |
| shell kit (U4, in core) | `greece-core` shell modules | Read and write their own facts through `UiState`. |
| facade | `greece` | re-export, `App::persisted::<S>()`, `App::storage(..)`. |

### 2. `#[derive(Persist)]`

#### 2.1 Attribute syntax

The draft shape `#[greece(persist(..))]` collides with the Store derive: its parser accepts only
`on_session_end` and `init` and errors on anything else (`greece-macros/src/store.rs:146`), and both
derives would read the same `greece` attribute. **Recommendation: a separate attribute `persist`**
(`attributes(persist)` on the new derive), which leaves the Store parser untouched.

```rust
#[derive(Store, Persist, Default)]
#[persist(key = "cart", version = 2, migrate = "Cart::migrate", scope = "app", storage = "default")]
struct Cart {
    #[persist] items: Vec<Item>,          // saved
    #[persist(secret)] api_token: String, // keyring, never in JSON
    loading: bool,                        // not marked: memory only (D1)
}
```

Struct attribute `#[persist(...)]`:

| Key | Required | Meaning |
|---|---|---|
| `key = "cart"` | yes | File stem (`cart.json`, D10) and keyring namespace. `[a-z0-9_-]+`, checked at compile time. Unique per storage; a duplicate panics at startup (like the duplicate node assert at `CORE/store.rs:112-115`). |
| `version = N` | no, default 1 | Schema version (D5). |
| `migrate = "path"` | no | `fn(from: u32, data: serde_json::Value) -> Result<serde_json::Value, MigrateError>`. Called when the stored version is lower than `version`. |
| `scope = "app"` (default) `\| "user" \| "screen"` | no | See section 6 (D6). `"user"` and `"screen"` add a runtime part to the file name. |
| `storage = "name"` | no, default `"default"` | Name of a `Storage` registered with `App::storage(name, impl Storage)` (D3). |

Field attribute: `#[persist]` or `#[persist(secret)]`. Optional `#[persist(rename = "old_name")]` is
**not** proposed (YAGNI; serde's own `#[serde(alias)]` works inside the generated type only via the
migrate function).

Compile errors (same style as `greece-macros/src/store.rs:11-23`): not a struct; generics (see 2.4);
no `#[persist]` field (an empty file is useless); `secret` on a type that is not `String`,
`Option<String>` or `Vec<u8>`; missing `key`.

#### 2.2 What it generates

Only the marked fields need serde. The derive does **not** require the whole store to be
`Serialize`. It generates a hidden mirror struct:

```rust
#[doc(hidden)]
#[derive(::greece_core::serde::Serialize, ::greece_core::serde::Deserialize)]
struct __CartPersisted {                 // borrowed twin for writing is generated too
    #[serde(default)] items: Vec<Item>,  // every field `default`: a field added later loads as default
}

impl ::greece_core::persist::Persist for Cart {
    const KEY: &'static str = "cart";
    const VERSION: u32 = 2;
    const SCOPE: Scope = Scope::App;
    const STORAGE: &'static str = "default";
    fn snapshot(&self) -> serde_json::Value;                    // persisted fields -> JSON
    fn restore(&mut self, data: serde_json::Value) -> Result<(), PersistError>;  // JSON -> fields
    fn migrate(from: u32, data: Value) -> Result<Value, MigrateError>;           // calls the user fn, or Err(NoMigration)
    fn secrets() -> &'static [SecretField];                     // names of `secret` fields
    fn take_secrets(&self) -> Vec<(&'static str, Option<String>)>;
    fn put_secret(&mut self, name: &str, v: Option<String>);
}
```

`#[serde(default)]` on every mirror field is what makes "add a field without a version bump" work.
A version bump is needed only for a rename, a type change or a meaning change.

#### 2.3 How it composes with `#[derive(Store)]`

Two independent derives on one struct. Store keeps creating the entity (`Default` or `init`,
`greece-macros/src/store.rs:29-44`); Persist adds a trait impl. They share nothing at the
macro level.

Wiring is a runtime step. `StoreDef` (`CORE/store.rs:17-26`) gets one optional field
`persist: Option<PersistDef>`. A new builder method registers both:

```rust
impl App {
    /// Registers a store that is also persisted.
    pub fn persisted<S: Store + Persist>(mut self) -> Self {
        let mut def = S::store_def();
        def.persist = Some(PersistDef::of::<S>());
        self.stores.push(def);
        self
    }
}
```

`init_stores` (`CORE/store.rs:309-326`) already runs factories in dependency order. After
`(store.factory)(cx)` it calls `persist.load(cx)`, then `persist.watch(cx)`. So a store that
depends on another (`Store::deps`) is loaded after it (the order the task asks for). Plain
`App::store::<S>()` is unchanged. This keeps open/closed (R4): no edit of existing stores.

`deps` attribute: `Store::deps()` exists but no attribute sets it (gap 3). Phase 1 adds
`#[greece(deps = "A, B")]` to the Store derive so that a persisted store that must load after
another can say so. Small and separate from persistence.

Loading before `init`: if a store has `init = "path"`, `create` builds it first, then `restore`
overwrites only the marked fields. Fields with no mark keep what `create` set. Rule for authors
(documented): `init` must not depend on persisted values; read them in a method after load if it
does.

#### 2.4 serde requirements and generics limits

* Marked field types: `Serialize + DeserializeOwned`. Nothing on the store itself.
* Non-serde GPUI types (`Pixels`, `SharedString`, `Entity<_>`) are not persisted directly. Use `f32`,
  `String`, or a small serde struct. `greece-ui` enums that the UI needs (`ThemeChoice`, `Rounding`,
  `RowSize`, `MotionPace`) get `serde` derives (section 8.4).
* Generic stores are rejected, as `#[derive(Store)]` already does (`greece-macros/src/store.rs:18-23`).
  Reason: one `KEY` per type; a generic type would give many types one key.
* Enums and structs in marked fields should carry `#[serde(default)]`/`#[serde(other)]` for forward
  compatibility. Documented, not enforced.
* Floats: NaN and infinity do not round-trip in JSON. The mirror rejects them on write (`snapshot`
  maps non-finite to the type default), so a bad value cannot create an unreadable file.

### 3. `Storage` trait and the default file backend

#### 3.1 Trait (D3)

Small, blocking, byte-level. The JSON codec is fixed (D2), so the trait does not need to know it.

```rust
pub trait Storage: Send + Sync + 'static {
    /// `Ok(None)` when nothing was saved yet (first run); not an error.
    fn load(&self, key: &StoreKey) -> Result<Option<Vec<u8>>, StorageError>;
    fn save(&self, key: &StoreKey, bytes: &[u8]) -> Result<(), StorageError>;
    fn remove(&self, key: &StoreKey) -> Result<(), StorageError>;
}

pub struct StoreKey { pub name: String /* "cart" */, pub part: Option<String> /* user or screen id */ }
pub enum StorageError { Io(std::io::Error), Unavailable(String), Other(String) }
```

Why blocking and `Send + Sync`: the autosave runs it inside `Io::spawn` (tokio worker,
`CORE/io.rs:59-68`), and the close flush must be synchronous (3.4). One trait, two callers, no
async trait. Object-safe, so it is stored as `Arc<dyn Storage>`. A second backend (DB, remote) can
implement it later without touching the derive (D3). Interface has three methods (R1, R6: two real
users: `FileStorage` and a test `MemoryStorage`).

`secrets` are a **separate** trait (`SecretStore`, section 7), not part of `Storage` (ISP, R-I).

#### 3.2 Default backend `FileStorage`

| Item | Choice |
|---|---|
| Directory | OS app-data dir by OS: Linux `$XDG_DATA_HOME/<bundle_id>/` (fallback `~/.local/share/<bundle_id>/`); macOS `~/Library/Application Support/<bundle_id>/`; Windows `%APPDATA%\<bundle_id>\`. Config-like state arguably fits the "config" dir on Linux (`~/.config`); the design uses **one** dir (data) to keep "where is my state" to one answer. Recommendation, cheap to flip. |
| Resolution | The `dirs` crate (`dirs 6.0.0` already in the lock through gpui). `dirs::data_dir().join(bundle_id)`. An app may override: `App::state_dir(path)` (tests, portable mode). |
| File name | `<key>.json`; with a part: `<key>--<part>.json` (part is sanitized to `[A-Za-z0-9_.-]`, other bytes become `_`, no `/` or `..`). D10: one file per store. |
| Read | `std::fs::read`. `NotFound` gives `Ok(None)`. |
| Write | Atomic: write `<file>.tmp` in the **same directory**, `sync_all`, then `rename` over the target (atomic on the same filesystem on POSIX and on Windows through `MoveFileEx` replace semantics of `std::fs::rename`). Create the dir with `create_dir_all` first. |
| Permissions | Files `0600` and dir `0700` on Unix. Not secret, but user-private. |
| Crash leftovers | A stale `.tmp` is overwritten by the next write; never read as data. |
| Concurrent instances | Not handled: two processes of one app would last-writer-win. Out of scope; noted as risk R5. |

New dependencies for this: `dirs` (declared in workspace), `tempfile` only in dev-deps for tests.

#### 3.3 Envelope on disk

```json
{ "greece": 1, "version": 2, "data": { "items": [ ... ] } }
```

`greece` is the envelope format number (lets the framework change the wrapper later). `version` is
the store's own (D5). `data` is the mirror struct. One file, one store (D10). Example for the UI
store is in 8.3.

#### 3.4 Async writes via `Io`, sync flush on exit

* **Autosave write**: the main thread serializes the snapshot (cheap, small) into `Vec<u8>`, then
  `io.spawn(async move { storage.save(..) }, cx, |result, cx| { record result })`. The `Task` is
  kept in the store's `Saver` state (dropping it would abort the write, `CORE/io.rs:57-58`).
* **Flush on close and `save()`**: blocking `storage.save` on the calling thread. Reason: on quit the
  runtime is going away; a spawned write could be cut (`on_app_quit` gives a future
  `gpui app.rs:3149-3160` but the process ends when it returns). Files are small (KBs), so a
  blocking write is a few ms.
* **`save()` on demand** (D4): `persist::save::<S>(cx)` and `persist::save_all(cx)`: serialize now,
  write blocking, cancel the pending timer.
* **Errors** (`StorageError`): a failed autosave is logged with `log::error!` (the crate already uses
  `log`), keeps the store dirty and retries at the next change or flush. No panic, no user dialog
  (non-goal). The app can read `Persistence::last_error(key)` and show its own message. A failed
  **load** is not an error of this type, see section 5.

### 4. Dirty tracking and batching autosave (D4, D9)

#### 4.1 How a change is noticed without a write per change

A store is a GPUI `Entity`. Every mutation goes through `update` and calls `cx.notify()`. GPUI's
`cx.observe(&entity, ..)` (`gpui app.rs:1505`) fires after that. `PersistDef::watch` installs one
observer per persisted store. The observer does **no IO**: it only sets `dirty = true` and
restarts the timer.

#### 4.2 The debounce (D9: 1 s of quiet, no maximum wait)

```text
notify --> observer: dirty = true; generation += 1; timer = spawn(sleep 1s, then if generation unchanged -> write)
notify again within 1 s --> generation += 1 ; old timer Task is dropped (cancelled); new timer starts
1 s with no notify --> write
```

The repo already uses this "generation counter and cancellable timer" shape (gap list
`framework-gaps.md:21`: `overlay/menu after/hover_gen`, `long_press.rs`, `ticker.rs`). The timer
is `cx.background_executor().timer(Duration::from_secs(1))` (`gpui executor.rs:208`) inside a
`cx.spawn` task stored in the saver; dropping the task is the cancel.

#### 4.3 Avoid writes for changes to unmarked fields

`notify()` also fires when an **unmarked** field changes (`loading`, a spinner). Without a guard
each would cause a write. At timer expiry the saver serializes the snapshot and **compares the
bytes with the last bytes written or loaded**; equal means skip. Cost: one small serialize per
quiet period (not per change). No per-field dirty bit is needed (simpler, cannot drift out of sync
with the field list).

#### 4.4 Rules

* One write in flight per store. A change during a write sets `dirty` again and a new timer starts;
  the next write runs after the current one finishes. Writes for one store never overlap, so the
  rename order is the change order.
* Stores are independent: each has its own timer and file (D10).
* No maximum wait (D9). **Consequence** (not a bug): a continuous stream of changes, for example a
  long drag, writes only after it stops. A crash in that window loses that window. Acceptable by
  D9; the close flush covers a normal exit.
* `on close`: `cx.on_app_quit(|cx| { persist::flush_all(cx); async {} })` (`gpui app.rs:3149`),
  installed in bootstrap. Also call `flush_all` in `Root::session_ended` after the hooks run
  (`CORE/app/root.rs:112-116`) so a session-end hook that mutates a store is saved. Because
  nothing calls `end_session` today (A.1), the design relies on `on_app_quit` and keeps
  `end_session` as the programmatic route.

#### 4.5 Do not redraw on save

`Io::spawn` ends with `notify_root` (`CORE/io.rs:103`, `129-135`), which redraws the whole root for
every finished write. A save changes nothing visible. Phase 1 adds `Io::spawn_silent` (same as
`spawn`, no `notify_root`) and the saver uses it. Without this, each autosave costs one frame.

### 5. Load path (D11)

Order, inside `init_stores` (`CORE/store.rs:309-326`), before any window (`open_main_window`
is the last bootstrap step, `bootstrap.rs:99`):

1. `App::run_in` builds `Persistence` (storage map, secret store, state dir) and installs it as a
   global **before** `init_stores` (new step between `install_globals` and the stores).
2. For each store in dependency order: factory creates the entity; then `PersistDef::load`:
   1. `storage.load(key)`. `Ok(None)` means first run: keep defaults, done.
   2. Parse the envelope. Parse error means **damaged**.
   3. If `version == S::VERSION`: `restore(data)`.
   4. If `version < S::VERSION`: `S::migrate(version, data)` then `restore`. No migrate fn means
      failed migration.
   5. If `version > S::VERSION` (a downgrade): treated as failed migration.
   6. `restore` error (a value of the wrong type) means damaged.
   7. Secrets are read from the keyring and applied (section 7).
3. **Damaged file or failed migration: start from scratch** (D11). The store keeps the values
   `create` gave it, the file is left as is until the first autosave replaces it, and one
   `log::warn!` says which key and why.
4. Only then `watch` (observer) is installed, so the restore itself does not schedule a write.

Loading is **synchronous** and uses plain `std::fs` (not `Io`): `Io` is not created yet
(`bootstrap.rs:48` vs `:51`), the files are small, and the window must not open with default
values and then jump. Phase 1 moves `Io::new()`/`set_global` above `init_stores` anyway (writes
need it); loads stay sync.

**Keeping a `.bad` copy (discussion).** D11 says reset. Risk: the first autosave after a reset
overwrites the damaged file, so a *migration bug in a new release* silently deletes every user's
old state with no recovery. The typical cause of "damaged" is not disk corruption but our own
schema change or a downgrade. **Recommendation: before the first overwrite, rename the unreadable
file to `<key>.json.bad` (one copy, replaced next time, never read by the framework).** It keeps
D11's behavior (the app starts from defaults) and adds one rename and up to one extra file per
store. Not in D1-D12, so it is flagged Q1 for the owner; the design works either way (one
`if` in `FileStorage::quarantine`, no trait change needed beyond an optional default method
`fn quarantine(&self, key) {}` on `Storage`).

### 6. Scopes (D6)

D6: global (app), per user/session, per screen; "the key names the scope".

#### 6.1 Key = scope + name

| Scope | File | Used by |
|---|---|---|
| `app` | `<key>.json` | config, theme, window-wide UI (`ui.json`) |
| `user` | `<key>--user-<id>.json` | per account or session: the app calls `persist::select_user::<S>(id, cx)` (or `Persistence::set_user(id)` for all `scope = "user"` stores) after login |
| `screen` | `<key>--screen-<name>.json` for app stores; UI facts of a screen live inside `ui.json` (6.4) | per-screen app stores |

`Scope` is part of `Persist` (2.2). The file name is built by `StoreKey { name, part }`
(3.1). The path rule is in one function, so a backend that is not a file maps `name`+`part` to a
row key.

#### 6.2 `user` scope at runtime

The user id is unknown at startup. A `scope = "user"` store:
* at boot has **no user**: it loads defaults and does not save (no file name yet);
* when `set_user(id)` runs it (a) flushes the previous user's file, (b) loads the new one,
  (c) resets the mutable fields to defaults if the file is absent (so user A's values never show
  for user B).

`set_user` is the only extra API for this scope. Secrets use the same part in their keyring name.

#### 6.3 Switching the user while screens are open

Stores notify after `restore`, so observers redraw. Persisted *controlled* values read through the
store update automatically. UI facts in `ui.json` are `app` scope, so they do not change with the
user (a user-specific layout would need a `scope = "user"` app store, left to the app).

#### 6.4 Per-screen keys (D12)

`ScreenReg.key` is a `RouteKey(TypeId, variant_index)` (`CORE/routing.rs:15-19`); `TypeId` changes
between compilations, so it cannot name a file or a map key. The route macro already has a stable
name at compile time, `"Enum::Variant"` (`greece-macros/src/route.rs:38`, and
`RouteRegistration::route_entries` `CORE/routing.rs:61-`). Design:

* `ScreenReg` gets `name: &'static str` (set by `#[derive(Screen)]` from the route, overridable by
  `#[screen(id = "home")]` so a variant can be renamed without losing state).
* The `ScreenHost` sets a global `ActiveScreen(SharedString)` when it activates a screen
  (`CORE/app/screen_host.rs`, `Root::transition_to` `CORE/app/root.rs:133-`). Core code and
  components build keys with `UiKey::screen("tab")`, which reads it (6.5).
* Renaming a variant without `id =` orphans the old entries (8.6).

#### 6.5 Decision on stores vs UI facts for screens

D12's two items (scroll position and open tab) are UI facts, not app data, so they live in the
framework `UiState` (section 8), keyed `screen/<name>/...`. An app that wants its own per-screen
state in its own store uses `scope = "screen"`.

### 7. Secrets (D8)

#### 7.1 API

Fields marked `#[persist(secret)]` are excluded from the JSON mirror (2.2). They are read and
written through a `SecretStore`:

```rust
pub trait SecretStore: Send + Sync + 'static {
    fn get(&self, service: &str, name: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, service: &str, name: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, service: &str, name: &str) -> Result<(), SecretError>;
}
```

`service` = `bundle_id` (`CORE/app/mod.rs:96`), `name` = `"<store key>/<field>"` (plus `--user-<id>`
for user scope). Default impl `KeyringSecrets`. Replaceable for tests with `MemorySecrets`.

#### 7.2 Crate choice per OS

Crate `keyring` (v3 line; the maintained cross-platform crate), backends chosen by Cargo feature
per target so no unused backend is built:

| OS | Backend | Feature (to verify against the crate docs when implementing) |
|---|---|---|
| macOS | Keychain | `apple-native` |
| Windows | Credential Manager | `windows-native` |
| Linux | Secret Service (GNOME Keyring, KWallet) over D-Bus | `sync-secret-service` (sync keeps us off an extra async runtime; calls run through `Io` anyway) |

Not in the lock today, so it is a new dependency and must be reviewed (build time, `dbus` system
library on Linux CI). It is a **default feature** of core (`keyring` feature, on) so an embedder can
turn it off and supply a `SecretStore`.

#### 7.3 When there is no keyring

Common on headless Linux, containers and CI. `set` and `get` return `SecretError::Unavailable`.
Behavior, in order:
1. The secret stays **in memory for the session** (the field holds it; the app works).
2. It is **never** written to the JSON or any fallback file (D8, and a plaintext fallback would
   break the decision). `log::warn!` once per store.
3. `Persistence::secrets_available()` lets the app show "not saved".

Recommendation: no encrypted-file fallback now (new crypto, key management: out of scope); the
trait allows an app to plug one.

#### 7.4 Timing

Keyring calls can block (D-Bus prompt, unlock dialog). Reads happen at load, synchronously, with a
timeout-free call (a locked keyring may prompt once at startup, which is the OS's normal behavior).
Writes run on `Io`. Secrets are saved when the field changed since the last save (compared with
the last stored value in memory), not on every autosave tick. Secrets do not take part in the
JSON byte comparison (4.3).

### 8. Framework UI state: `UiState`

#### 8.1 Problem

The UI facts are in components that cannot import core (R7) and are mostly controlled (A.3 rows 6,
10, 13). D7 says the framework saves them automatically.

#### 8.2 Seam in greece-ui: `UiMemory` (dependency inversion, R-D, R8)

One new file `UI/ui_memory.rs`, no serde types needed in the signature if we use JSON `Value`; the
decision is to add `serde` and `serde_json` to `greece-ui` (small, already in the lock, generic,
not core). Alternative (Q5): a tiny `UiFact` enum (`Size(f32)`, `Flag(bool)`, `Index(u32)`,
`Offset(f32, f32)`, `Set(Vec<String>)`, `Text(String)`) so ui needs no serde; core converts to JSON.
Fewer dependencies, more code. Recommendation: the enum is **not** worth it; use `serde_json::Value`.

```rust
// greece-ui/src/ui_memory.rs
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UiKey(SharedString);            // "shell/Workspace/left/size", "screen/Home::Index/scroll"
impl UiKey {
    pub fn new(path: impl Into<SharedString>) -> Self;
    pub fn screen(leaf: &str, cx: &App) -> Self;   // prefixes the ActiveScreen name (6.4); panics in debug with no screen
}

/// Where the UI reads and writes facts that should outlive the run. Installed by the host (greece-core).
pub trait UiMemory: 'static {
    fn recall(&self, key: &UiKey) -> Option<serde_json::Value>;
    fn remember(&self, key: &UiKey, value: serde_json::Value, cx: &mut App);   // marks dirty, schedules the batch
    fn forget(&self, key: &UiKey, cx: &mut App);
}

pub struct UiMemoryHandle(Rc<dyn UiMemory>);   impl Global for UiMemoryHandle {}

pub trait UiMemoryExt { fn ui_memory(&self) -> Option<&dyn UiMemory>; }   // None when not installed (ui alone, tests, gallery)
pub fn recall<T: DeserializeOwned>(key: &UiKey, cx: &App) -> Option<T>;
pub fn remember<T: Serialize>(key: &UiKey, value: &T, cx: &mut App);
```

`None` when nothing is installed is required: `greece-ui` tests and the gallery run without core
(R10 tests at the seam; a `FakeMemory` is the second implementer, so the trait is justified, R6).

#### 8.3 `UiState` store in greece-core

```rust
// CORE/persist/ui_state.rs
#[derive(Store, Default)]                           // persisted by hand, not by the derive (see below)
pub struct UiState { facts: BTreeMap<String, serde_json::Value>, touched: BTreeSet<String> }
impl UiMemory for UiStateHandle { ... }             // recall/remember over `facts`
```

It is registered automatically by bootstrap (D7: no opt-in): `ui.json`, `app` scope, version 1,
through the same `Saver` (timer, compare, atomic write, flush). It does not use the derive
because its data is an open map, not marked fields; it implements `Persist` by hand with the
same trait (so the engine has one path).

```json
{ "greece": 1, "version": 1, "data": {
  "shell/Workspace/left/size": 312.0,
  "shell/Workspace/left/open": true,
  "shell/Workspace/left/hidden_by_drag": false,
  "nav/groups/folded": ["Tools", "Admin"],
  "theme/appearance": { "theme": "Dark", "scale": 1.0, "rounding": "Soft", "row_size": "Comfortable",
                        "opacity": 1.0, "blur": true, "reduce_motion": false, "motion_pace": "Normal" },
  "screen/Home::Index/scroll": [0.0, 412.0],
  "screen/Home::Index/tab/main": 2
} }
```

Keys are path-like strings. The map is flat on purpose: adding a fact needs no schema edit (open
for extension, R4).

`remember` only marks the store dirty if the value **differs** from the stored one, so
scroll events that do not move the offset do not restart the timer.

#### 8.4 Who registers which fact (no core import in ui)

| Fact | Owner (writes and reads) | Key | Mechanism |
|---|---|---|---|
| Panel size (row 1) | `Resize`/`RegionResizer` in core | `shell/<ShellId>/<region>/size` | On `resize_region` (`resizer.rs:347-354`) core calls `remember`. At shell build it calls `recall` and `resize_region` to apply it (clamped by the existing `clamp_inline_size`, `resizer.rs:296-298`, so a saved size from a bigger screen is clamped). `RegionResizer` stays data-only; the **shell module** `Resize` (`resize.rs:49`) does the calls, so the resizer has no GPUI dependency added. |
| Panel open, hidden_by_drag (rows 2, 3) | `Sides` | `shell/<ShellId>/<region>/open`, `/hidden_by_drag` | On `set_panel_open` (`sides/mod.rs:215`). Restored before first render, springs start at the target (no animate on boot). |
| NavBar folded groups (row 6) | The nav module in core (`CORE/shell/kit/modules/nav.rs`) keeps the `Vec`; today nobody keeps it for the default nav | `nav/groups/folded` as a **set of group labels** | See 8.6: switch from positions to labels. `NavBar` stays controlled (`nav_bar.rs:179-183`); the nav module owns the set and stores it. |
| Theme (row 10) | core, on startup | `theme/appearance` | `AppearanceSettings` (ui) derives `Serialize/Deserialize` (and its enums `ThemeChoice` `appearance.rs:30`, `Rounding`, `RowSize`, `MotionPace`). Core restores it **in `install_globals`, at the place where the theme initializer runs** (`bootstrap.rs:129-131`): `recall::<AppearanceSettings>` then `.apply(cx)`. Changes: ui gets a tiny hook, `AppearanceSettings::apply` calls `remember(..)` (`appearance.rs:135`), so any app using the panel gets persistence (D7 automatic). Order with `App::theme(..)`: the app initializer runs first, then the saved appearance overrides it. If the app wants to force a theme it simply omits the settings panel; a saved value still applies. Flagged Q6. |
| Content scroll per screen (row 12) | `Content` shell module | `screen/<name>/scroll` | `ScrollArea::remember(key)` (8.5). |
| Open tab per screen (row 13) | `TabBar` | `screen/<name>/tab/<tabbar id>` | `TabBar::remember()` (8.5). |
| App `SidePanel` width (row 15) | the app's own store | n/a | App marks the field `#[persist]`. Not a UI fact. |

#### 8.5 Component changes (ui), kept small

Rule from `blocks-and-motion-design.md` section 5, rule 3 (`open` is both) is reused: a component is
**controlled when the caller passes the value, keyed-and-remembered when it does not**, and reports
the change in both modes. No mode switch between frames.

* `ScrollArea::remember(key: UiKey)` (`scroll_area.rs`): on the first frame after the handle
  exists, `recall` the offset and `handle.set_offset(..)`; on scroll end (the area already tracks
  scroll state in `ScrollbarState`) `remember` the offset. Debounced by the store (4.2), so a
  scroll burst is one write. Restoring runs after content layout has a size; if the saved offset is
  past the new max it is clamped (GPUI clamps in the handle; verify in implementation).
* `TabBar::remember(key)`: if `.selected(i)` was **not** given, the initial index comes from
  `recall` (default 0) and a keyed `usize` holds it; `on_change` fires as before, and the new index
  is `remember`ed. If `.selected(i)` is given, the caller owns it and `remember` is ignored
  (debug-assert a conflict).
* `NavBar`: unchanged API. The nav module (core) converts labels to positions for
  `folded_groups(..)` and back in `on_group_toggle` (`nav_bar.rs:179-183`).
* Components never call `UiMemory` unless they were given a key. No key, no persistence: no
  surprise writes from demos or popups (A.3 rows 16-19).

"Automatic" (D7, D12) is from the **app author's** view: the shell (core) passes the keys for
panels, nav, content scroll and tab bars it builds. An app's own `ScrollArea` or `TabBar` needs one
`.remember()` call (a deliberate, greppable opt-in), because the framework cannot tell a screen's
main tabs from a throwaway demo.

#### 8.6 Stable ids required, and what happens when ids change

| Fact | Stable id | Today | Change |
|---|---|---|---|
| Shell facts | `ShellId` name + `Region` | stable (A.3 rows 1, 21) | none |
| Folded groups | group **label** string (`NavMetadata.group`, `nav.rs:70`) | position index (`nav_group.rs:25`) | nav module maps label to index; positions are never stored. Labels are translated text? `NavMetadata.group` is a `SharedString` set in code, not an i18n message (`nav.rs:84-86`), so the value is stable across locales. If it becomes a `Msg`, the store must use its id instead. |
| Screens | `ScreenReg.name` from `"Enum::Variant"` or `#[screen(id = ..)]` | none (`RouteKey` only) | add field, phase 4 |
| Content scroll | `screen/<name>/scroll` | one shared id `"greece-scroll-center"` (`content.rs:80`) | make the id `greece-scroll-center:<screen name>` so each screen has its own keyed `ScrollHandle` (also fixes the shared offset between screens today) |
| TabBar | `TabBar::new(id)` (`tabs.rs:123`) | stable if the app chooses a fixed id | doc rule: ids of remembered elements are literals, never built from counters or addresses |

**When an id changes**: the old entry stays in `ui.json`, unused; the new id starts from defaults.
No error. v1 never prunes and caps the file at 1000 keys (oldest-written dropped first); pruning is Q7. Renaming a screen variant
loses that screen's scroll and tab: use `#[screen(id = "..")]` to pin it.

A recalled value of the wrong shape (for example a tab index past the last tab, a folded label
that no longer exists, a size of NaN) is **ignored**: each consumer clamps or filters
(`clamp_inline_size`, label filter, `selected.min(len-1)`). It never panics and never triggers a
reset of `ui.json`.

### 9. Example API for an app developer

```rust
use greece::prelude::*;
use serde::{Serialize, Deserialize};

#[derive(Clone, Serialize, Deserialize, Default)]
struct Filters { status: String, sort_desc: bool }

#[derive(Store, Persist, Default)]
#[persist(key = "inbox", version = 2, migrate = "Inbox::migrate")]
struct Inbox {
    #[persist] filters: Filters,                  // saved to inbox.json
    #[persist] page_size: u32,
    #[persist(secret)] api_token: Option<String>, // keyring, never in the file
    messages: Vec<Message>,                       // not marked: memory only (user data lives in the app's DB)
}

impl Inbox {
    // stored version 1 had `sort: String`; version 2 has `sort_desc: bool`
    fn migrate(from: u32, mut data: serde_json::Value) -> Result<serde_json::Value, MigrateError> {
        if from < 2 {
            let sort = data["filters"]["sort"].take();
            data["filters"]["sort_desc"] = (sort == "desc").into();
        }
        Ok(data)            // Err(..) means "start from defaults" (D11)
    }
}

fn main() {
    greece::App::new("com.acme.inbox")
        .persisted::<Inbox>()                      // Store + Persist; loaded before the window opens
        .run();
}
```

Builder surface:

| Call | Meaning |
|---|---|
| `App::persisted::<S>()` | register a store that loads and autosaves |
| `App::storage("name", impl Storage)` | register a non-default backend, used by `storage = "name"` (D3) |
| `App::state_dir(path)` | override the default backend's directory |
| `App::secrets(impl SecretStore)` | replace the keyring |

Use at run time:

```rust
// read and write: the store is a normal GPUI entity; a change to a #[persist] field is saved
// ~1 s after the last change without any extra call.
let inbox = Inbox::global(cx);
inbox.update(cx, |inbox, cx| { inbox.filters.status = "open".into(); cx.notify(); });

persist::save::<Inbox>(cx);        // D4: now, blocking
persist::save_all(cx);             // D4: every persisted store
persist::reset::<Inbox>(cx);       // defaults + delete the file (and secrets)

// a screen remembers its scroll and its tab (per-screen key is added for you)
ScrollArea::new("inbox-list").remember(UiKey::screen("scroll", cx))
TabBar::new("inbox-tabs").remember(UiKey::screen("tab/main", cx))
```

Custom backend for one store (D3):

```rust
struct SqliteStorage { /* ... */ }
impl Storage for SqliteStorage { fn load(..) {..} fn save(..) {..} fn remove(..) {..} }

App::new("com.acme.inbox").storage("db", SqliteStorage::open()?)
// and on the store: #[persist(key = "inbox", storage = "db")]
```

---

### 10. Breaking changes, migration phases, tests, risks, open questions

#### 10.1 Breaking or visible changes

| Change | Who is affected |
|---|---|
| `StoreDef` gains `persist: Option<PersistDef>` (`CORE/store.rs:17`) | Any code building `StoreDef` by hand (tests in `CORE/tests/store_system.rs`). Use a constructor; add field with `None`. |
| `Io` created before stores, new `Io::spawn_silent` | Bootstrap only. |
| `ScreenReg.name` new field (`CORE/screen.rs:82`) | Hand-built `ScreenReg` (`ScreenReg::new(..)`) needs a name. Keep `new(..)` signature and add `.name(..)`; default name from `type_name` of the route so nothing breaks. |
| `AppearanceSettings::apply` now writes to `UiMemory` when installed (`appearance.rs:135`) | Apps that stored it themselves keep working; their value and the saved one may disagree (Q6). |
| Content scroll id per screen (`content.rs:80`) | Tests that look for `"greece-scroll-center"`. |
| New deps: `serde`, `serde_json`, `dirs`, `keyring`, dev `tempfile` | workspace `Cargo.toml` and lock. |
| `Store` derive: new `deps` attribute (additive) | none |

Everything else is additive; `App::store::<S>()` stays for non-persisted stores.

#### 10.2 Phases with disjoint file ownership

Each phase is one agent, one worktree, and only its own files. Phases 2, 3 and 4 run in parallel
after phase 1 is merged. Run each agent's own package tests once at the end.

| Phase | Owner files (no one else touches them) | Content | Tests |
|---|---|---|---|
| **P1 Engine** (blocking) | new `CORE/persist/{mod,storage,file,envelope,saver,secrets}.rs`; `CORE/store.rs`; `CORE/io.rs`; `CORE/app/bootstrap.rs`; `CORE/lib.rs`; workspace `Cargo.toml`; `greece-core/Cargo.toml` | `Storage`, `FileStorage`, envelope, `Saver` (timer, compare, atomic write), `Persist` trait, `PersistDef`, `init_stores` load and watch, `Io` earlier and `spawn_silent`, `on_app_quit` flush, `persist::{save, save_all, reset}`, `MemoryStorage` for tests | `CORE/tests/persist_engine.rs` (new): atomic write leaves no partial file, debounce (N notifies in 1 s give 1 write, with a test clock), no write when only unmarked fields change, damaged file gives defaults, version up migrates, downgrade resets, order follows `deps` |
| **P2 Derive** | `greece-macros/src/persist.rs` (new), `greece-macros/src/lib.rs`, `greece-macros/src/store.rs` (only the `deps` attribute), `greece-macros/tests/persist_derive.rs` (new) | `#[derive(Persist)]`, compile errors of 2.1, `#[greece(deps = "..")]` | trybuild-style failures are not in the repo today (`greece-macros/tests/derive_macros.rs` uses stubs): follow that stub style; check each error message |
| **P3 Secrets + facade** | new `CORE/persist/keyring.rs`; `greece/src/facade.rs`; `greece/src/lib.rs`; `greece/Cargo.toml` | `KeyringSecrets`, `MemorySecrets`, fallback rules of 7.3, `App::{persisted, storage, state_dir, secrets}` (core builder edit is a 10-line change; P3 owns `CORE/app/mod.rs` only for those four methods, P1 does not edit that file) | fake `SecretStore`: secret never in the JSON bytes; `Unavailable` keeps the value in memory |
| **P4 UI seam + UI state** | new `UI/ui_memory.rs`, `UI/lib.rs`, `UI/components/settings/appearance.rs`, `UI/components/scroll/scroll_area.rs`, `UI/components/structure/tabs.rs`, `greece-ui/Cargo.toml`; new `CORE/persist/ui_state.rs` | `UiMemory` seam, `UiState` store and its registration, `ScrollArea::remember`, `TabBar::remember`, serde on appearance enums, `AppearanceSettings::apply` hook | ui: `FakeMemory` tests (recall applied, remember on change, none installed is a no-op). core: `ui.json` round trip |
| **P5 Shell facts + ids** | `CORE/shell/resizer.rs` (no, see note), `CORE/shell/kit/modules/{resize,sides/mod,nav,content}.rs`, `CORE/screen.rs`, `CORE/app/screen_host.rs`, `CORE/app/root.rs`, `greece-macros/src/screen.rs` | Region size, open, hidden_by_drag, nav folded labels, content scroll with per-screen id, `ScreenReg.name`, `ActiveScreen` | shell tests in `CORE/shell/tests.rs` (P5 owns): restored size is clamped; a saved open state wins over the default; switching screens gives separate scroll offsets |
| **P6 Gallery and docs** | `greece-gallery/src/**`, `docs/plans/persistence-design.md` status notes | demo of a persisted store, clear-state button | gallery build |

Note for P5: `RegionResizer` (`resizer.rs`) is not edited; only the `Resize` module that owns it
(`resize.rs:49`) calls `recall/remember`. P4 and P5 both need `UiMemory`, so P4 lands first
(P5 starts when the trait file is merged; the trait is the only shared item, and it is 40 lines
that P4 can land as its first commit).

Dependencies: P1 -> (P2, P3, P4) -> P5 -> P6. P2 and P3 do not depend on P4.

#### 10.3 Risks

| # | Risk | Mitigation |
|---|---|---|
| R1 | Reset on damage silently deletes state after a faulty migration (D11) | `.bad` copy (Q1), a `log::warn!` with key and reason, and a migrate test per version in the app |
| R2 | `notify()` also fires for unmarked fields; a naive design would write constantly | byte compare at timer expiry (4.3) |
| R3 | Continuous change for a long time defers the write (no maximum wait, D9) | flush on quit; documented; reconsider a max wait if crashes are seen |
| R4 | A blocking write in `on_app_quit` could delay exit on a slow disk | files are KBs; log the time; no retry at exit |
| R5 | Two running instances overwrite each other | out of scope; a lock file is a later option |
| R6 | A saved panel size from a larger monitor hides content on a smaller one | clamp on restore with existing limits (`resizer.rs:296`) |
| R7 | A restored scroll offset applies before layout is known | apply after first layout, clamp |
| R8 | `keyring` needs D-Bus on Linux and can prompt | behind a default feature; unavailable path in 7.3; CI uses `MemorySecrets` |
| R9 | `ui.json` grows with every renamed id | key cap and Q7 |
| R10 | Generated serde code bloats compile time for every store | only marked fields; one mirror struct per store |
| R11 | The Store `init` constructor reads fields that are later replaced by `restore` | documented rule in 2.3 |
| R12 | A store mutated by `restore` from inside `init_stores` triggers the observer | `watch` is installed after `load` (5, step 4) |

#### 10.4 Open questions for the owner

| # | Question | Recommendation |
|---|---|---|
| Q1 | Keep a `.bad` copy when a file is damaged or migration fails? D11 says start from scratch and is silent on the file | Yes, one `<key>.json.bad`, never read. It costs one rename and removes the "a release bug wipes everyone" case |
| Q2 | One directory for all state (data dir) or split config (`~/.config`) and data (`~/.local/share`) on Linux? | One data directory |
| Q3 | Restore the last open screen at boot (router trail)? Not in D1-D12 | No for now; needs a stable screen id (6.4) first, then it is one more `ui.json` key |
| Q4 | Save window size and position? Not in D1-D12, but the spec word is "layout" and it is the most visible part | Add as a fact `window/bounds` in phase P5 if the owner agrees; restore must check it is on a connected display |
| Q5 | `serde_json::Value` in the ui seam, or a small `UiFact` enum so ui has no serde? | `Value` (less code) |
| Q6 | Theme precedence: saved appearance or the code in `App::theme(..)`? Proposed: saved wins after the app initializer | Saved wins; apps that want a fixed theme do not use the settings panel |
| Q7 | Prune stale `ui.json` keys? | No pruning in v1, 1000-key cap |
| Q8 | `scope = "user"` login timing: is `set_user(id)` explicit enough, or should the framework know the session? | Explicit call in v1 |
| Q9 | Should an app's own `ScrollArea`/`TabBar` persist automatically when it has an id? | No: explicit `.remember()` (8.5), or every demo writes state |

#### 10.5 Not checked

Nothing was compiled or run (design-only task, no cargo). The exact `keyring` feature names, the
GPUI behavior of `ScrollHandle::set_offset` past the maximum, and whether `on_app_quit` waits for a
blocking closure were read from the source or recalled, not executed. Items to verify first in P1 and
P4.
