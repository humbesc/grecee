# Persistence of store and UI state (design v2, for approval)

Branch `unestable-dev`, worktree `wt-integ`. Binding input: `docs/plans/persistence-decisions.md`
(decisions **D1 to D19**, cited as "D#"; D13 to D19 were added after the review
`/tmp/greece-reports/persistence-design-review.md`, whose finding ids B1-B7, M1-M8, m1-m10 are cited in
brackets where a section changed). Changes in this version: `/tmp/greece-reports/persistence-design-v2-changes.md`. Also read: `framework-gaps.md` sections 2 and 3,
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
| Session end | `CORE/store.rs:286-291`, `312-326`, `378-386`; `CORE/app/root.rs:112-116`; `CORE/app/bootstrap.rs:182-188` | `end_session` emits `SessionEndEvent`; `Root::session_ended` runs the hooks. **Nothing in production calls `end_session`**: a grep of `core`, `greece` and `gallery` finds only the definition and the re-export (`CORE/lib.rs:56`). Nothing calls `quit` either, and `grep quit` in core, greece and gallery is empty. The only close trigger is gpui's `on_app_quit`, which runs from `App::shutdown`; see 4.6. |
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
| 9 | Active route / trail | `Router` `CORE/routing.rs:162-` (`trail`, `at`); boot route from `App::initial` `CORE/app/mod.rs:129-138` | framework entity | `RouteKey = (TypeId, variant_index)` `CORE/routing.rs:15-19` | **Not saved** (D18: later). **`TypeId` is not stable between builds**, so it cannot be stored; see 6.4. |
| 10 | Theme and appearance | `AppearanceSettings` (theme, scale, rounding, row size, opacity, blur, reduce motion, motion pace) `UI/components/settings/appearance.rs:55-88`, its doc says "It has no persistence: the application stores and restores it" (`:52-53`); applied by `apply` `:135-151` through `set_theme` `UI/theme/mod.rs:174-197` into global `ThemeState` `UI/theme/mod.rs:141-150`. The panel is controlled (`AppearanceSettingsPanel::new(id, value)` `:161`) | controlled value; derived global | Panel has an id. The value has no owner in the framework | **Yes** (D7, D13): however it is set (8.4) |
| 11 | Window bounds | `Bounds::centered(.., DEFAULT_BOUNDS_SIZE)` `CORE/app/bootstrap.rs:210-213` | none | n/a | **Yes** (D18: size and position). Last route is **not** (D18) |
| 12 | Content scroll offset | `Content::render` wraps the view in one `ScrollArea::new("greece-scroll-center")` `CORE/shell/kit/modules/content.rs:80`; `ScrollArea` keeps a keyed `ScrollHandle` at `(id, "handle")` `UI/components/scroll/scroll_area.rs:340-343`, or takes a caller handle `:99-102` | **keyed** (or caller handle) | **One constant id for all screens.** All screens share one keyed handle, so it cannot be per screen as D12 needs | **Yes, automatically** (D12, D13): every `ScrollArea` with a stable id |
| 13 | Tabs selected index | `TabBar::selected(index)` `UI/components/structure/tabs.rs:142-144`, field `:114` | **controlled** (caller owns `usize`), default 0 | `TabBar::new(id)` has an id (`:123`), tab `id` per tab (`:65`) | **Yes, automatically** (D12, D13): every `TabBar`/`Tabs` with a stable id |
| 14 | Tabs "More" menu | keyed `(id, "more")` `tabs.rs:325` | keyed, transient | id | **No** |
| 15 | SidePanel width | `SidePanel::new(id, width)` `UI/components/structure/panel.rs:101-106`; reports via `on_resize` (`:146`); doc: "The width stays with the caller" (`:5-6`) | **controlled** | id (`:101`) | **Yes when the caller is an app panel**; the value sits in the caller's store (a `#[persist]` field) |
| 16 | Dropdown/Menu/Popup/Popover open, select state | keyed `(id, "select-state" / "menu-state" / "popup-state" / "popover-state")` `UI/components/overlay/dropdown.rs:279`, `menu/mod.rs:415`, `popup.rs:123`, `popover.rs:280` | keyed, transient | id | **No**. A popup restored open at boot would surprise. D7 "open/closed" means panels and groups, not floating surfaces |
| 17 | Text input selection, focus, Slider lane, Switch thumb, press, swipe, ticker, carousel handle | keyed: `text_input.rs:328-330`, `slider/lane.rs:71`, `switch.rs:102`, `long_press.rs:245`, `swipe.rs:129`, `ticker.rs:45`, `carousel.rs:123` | keyed, transient | id | **No** |
| 18 | Other `ScrollArea` with an app id | `scroll_area.rs:340-350` | keyed | app-chosen | **Yes, automatically** (D13), same rule as row 12 |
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
| C2 State | `greece-core` new module `persistence/` (not `persist/`, so it does not read like the `#[persist]` attribute and the `Persist` trait, m2) | `Persist` trait, `PersistDef`, `Storage` trait, `FileStorage`, envelope, autosave engine, `SecretStore`, `UiState` store. This is the only place that knows about files and GPUI stores. |
| macros | `greece-macros` new `persist.rs` | `#[derive(Persist)]` |
| UI (U1 foundations) | `greece-ui` new file `UI/ui_memory.rs` | A tiny trait `UiMemory` and a `UiKey` type. **No dependency on core.** Core installs the implementation as a GPUI global (dependency inversion, R8). |
| shell kit (U4, in core) | `greece-core` shell modules | Read and write their own facts through `UiState`. |
| facade | `greece` | re-export of `greece_core` at that path (for the generated serde code, 2.2), `App::persisted::<S>()`, `App::storage(..)`. |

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
| `key = "cart"` | yes | File stem (`cart.json`, D10) and keyring namespace. Rule (B6): `[a-z0-9_]+` plus single `-`; **`--` is banned** (it is the part separator); lowercase only (case-insensitive file systems); length 1-48; Windows reserved names (`con`, `prn`, `aux`, `nul`, `com1`-`com9`, `lpt1`-`lpt9`) are rejected. All checked at compile time by the derive. The `ui` key is reserved for the framework. Unique per storage; a duplicate panics at startup (like the duplicate node assert at `CORE/store.rs:112-115`). |
| `version = N` | no, default 1 | Schema version (D5). |
| `migrate = "path"` | no | `fn(from: u32, data: serde_json::Value) -> Result<serde_json::Value, E>` with `E: Display`; the derive maps `E` to `PersistError::Migration`. Called when the stored version is lower than `version`. |
| `scope = "app"` (default) `\| "user"` | no | See section 6 (D6). `"user"` adds a runtime part to the file name. **`"screen"` is dropped in v1 (D19)**: per-screen UI state lives in `ui.json` (6.5). The derive rejects `scope = "screen"` with a message that says so. |
| `crate = "path"` | no, default `::greece_core` | Path of the core crate for generated code (2.2). |
| `storage = "name"` | no, default `"default"` | Name of a `Storage` registered with `App::storage(name, impl Storage)` (D3). A name that is not registered **fails at startup** with a panic that names the store (m9); there is no silent fallback. |

Field attribute: `#[persist]` or `#[persist(secret)]`. `secret` is allowed only on `String` and
`Option<String>` (B3): `Vec<u8>` is dropped because `SecretStore::set` takes `&str` (7.1). An app
with binary secrets base64-encodes them into a `String` field itself. Optional
`#[persist(rename = "old_name")]` is **not** proposed (YAGNI).

Compile errors (same style as `greece-macros/src/store.rs:11-23`): not a struct; generics (see 2.4);
no `#[persist]` field (an empty file is useless); `secret` on a type other than `String` or
`Option<String>`; missing or invalid `key`; `scope = "screen"`.

#### 2.2 What it generates

Only the marked fields need serde. The derive does **not** require the whole store to be
`Serialize`. It generates two hidden structs, a borrowed one to write and an owned one with every
field wrapped in `Option` to read (B3):

```rust
#[doc(hidden)]
#[derive(::greece_core::serde::Serialize)]
#[serde(crate = "::greece_core::serde")]
struct __CartWrite<'a> { items: &'a Vec<Item> }

#[doc(hidden)]
#[derive(::greece_core::serde::Deserialize)]
#[serde(crate = "::greece_core::serde")]
struct __CartRead {
    #[serde(default)] items: Option<Vec<Item>>,   // Option mirror: a missing field is `None`
}

impl ::greece_core::persistence::Persist for Cart {
    const KEY: &'static str = "cart";
    const VERSION: u32 = 2;
    const SCOPE: Scope = Scope::App;
    const STORAGE: &'static str = "default";
    fn snapshot(&self) -> Result<Value, PersistError>;          // persisted fields -> JSON; a serialize failure is an Err, never a partial file
    fn restore(&mut self, data: Value) -> Result<(), PersistError>;  // all-or-nothing
    fn migrate(from: u32, data: Value) -> Result<Value, PersistError>; // provided: identity; the derive calls the user fn
    // Provided methods (default: no secrets). Frozen signatures; later additions are provided methods only.
    fn secrets() -> &'static [SecretField] { &[] }             // names of `secret` fields
    fn take_secrets(&self) -> Vec<(&'static str, Option<String>)> { Vec::new() }
    fn put_secret(&mut self, name: &str, v: Option<String>) {}
}
```

Rules (B3):

* **Option mirror, not `#[serde(default)]` on the field.** A field-level `#[serde(default)]` would
  need `T: Default` and would give a missing field `T::default()`, not the value `create` or `init`
  gave the store (which 2.3 promises to keep). With `Option<T>`, `None` means "keep the current
  value". Adding a field without a version bump still works: the old file has no key, the field is
  `None`, the store keeps its created value. A version bump is needed only for a rename, a type
  change or a meaning change.
* **`restore` is all-or-nothing.** It deserializes the whole `__CartRead` first. Only when that
  succeeds does it assign the fields, one after another, with no further failure point. A type
  error in field 3 therefore leaves fields 1 and 2 untouched, and the store is exactly the
  "start from scratch" state of D11.
* **serde path.** The generated code uses `#[serde(crate = "<core>::serde")]`, so the user crate
  needs no direct `serde` dependency for the generated structs (it still needs serde for its own
  field types). `<core>` defaults to `::greece_core`, the same path the Store derive already emits
  (`greece-macros/src/store.rs:32`). `greece_core` re-exports `serde` and `serde_json`. A crate that
  depends only on the `greece` facade (as `greece-gallery` does, `Cargo.toml` `[dependencies]`) has
  no `::greece_core` name, so the facade adds `#[doc(hidden)] pub mod __private { pub use greece_core; }`
  and the struct attribute accepts `crate = "::greece::__private::greece_core"`. P2 first checks how
  the Store derive resolves `::greece_core` for facade-only crates and reuses that answer; P2 adds a
  test crate that depends on the facade only.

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

* Marked field types: `Serialize + DeserializeOwned` (for the read mirror, plain `Deserialize`).
  **No `Default` bound** (B3). Nothing on the store itself.
* Non-serde GPUI types (`Pixels`, `SharedString`, `Entity<_>`) are not persisted directly. Use `f32`,
  `String`, or a small serde struct. `greece-ui` enums that the UI needs (`ThemeChoice`, `Rounding`,
  `RowSize`, `MotionPace`) get `serde` derives (section 8.4).
* Generic stores are rejected, as `#[derive(Store)]` already does (`greece-macros/src/store.rs:18-23`).
  Reason: one `KEY` per type; a generic type would give many types one key.
* Enums and structs in marked fields should carry `#[serde(default)]`/`#[serde(other)]` for forward
  compatibility. Documented, not enforced.
* Floats: NaN and infinity do not round-trip in JSON. `snapshot` maps a non-finite float to `null`
  (so the file stays valid) and the read mirror treats `null` for a float as a type error, which
  means "damaged" (5). A bad value therefore cannot create an unreadable file.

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

pub struct StoreKey { pub name: String /* "cart", validated by 3.2 */, pub part: Option<String> /* user id, raw; the backend encodes it */ }
pub enum StorageError { Io(std::io::Error), Unavailable(String), Other(String) }
```

Why blocking and `Send + Sync`: the autosave runs it inside `tokio::task::spawn_blocking` started
from `Io` (3.4; M6a), and the close flush must be synchronous (3.4). One trait, two callers, no
async trait. Object-safe, so it is stored as `Arc<dyn Storage>`. A second backend (DB, remote) can
implement it later without touching the derive (D3). Interface has three methods (R1, R6: two real
users: `FileStorage` and a test `MemoryStorage`).

`secrets` are a **separate** trait (`SecretStore`, section 7), not part of `Storage` (ISP, R-I).

#### 3.2 Default backend `FileStorage`

| Item | Choice |
|---|---|
| Directory | OS app-data dir by OS: Linux `$XDG_DATA_HOME/<bundle_id>/` (fallback `~/.local/share/<bundle_id>/`); macOS `~/Library/Application Support/<bundle_id>/`; Windows `%APPDATA%\<bundle_id>\`. One dir (data) keeps "where is my state" to one answer (Q2, recommendation, cheap to flip). |
| Resolution | The `dirs` crate (`dirs 6.0.0` already in the lock through gpui). `dirs::data_dir().join(bundle_id)`. An app may override: `App::state_dir(path)` (tests, portable mode). |
| File name (B6) | `<key>.json`; with a part: `<key>--<enc(part)>.json`. **Key**: validated by the derive (2.1): lowercase `[a-z0-9_-]`, no `--`, not a Windows reserved name. `FileStorage` re-checks the same rule at runtime for hand-made `StoreKey`s and fails with `StorageError::Other`. **Part** (user id): encoded by `enc`. `enc` keeps `[a-z0-9_]` and turns every other byte (`-`, `.`, `/`, upper-case letters, any non-ASCII byte) into `%xx` (lowercase hex). So `enc` is injective (two ids never share a file, unlike the old "everything else becomes `_`"), never contains `-` (so `--` cannot appear inside a part), and is safe on case-insensitive file systems (`User-A` becomes `%55ser%2d%41`, `user-a` becomes `user%2da`). If `enc(part)` is longer than 64 bytes it is replaced by `h_` plus 32 hex chars of SHA-256 of the raw id. The raw id is also written inside the envelope as `"part"`; a mismatch at load is treated as damaged (5.2). Because `--` is banned in keys and never occurs in a part, a name like `a--user-x` belongs to one (key, part) pair only. Tests in 10.2. D10: one file per store. |
| Read | `std::fs::read`. `NotFound` gives `Ok(None)`. |
| Write | Atomic: write a **unique** temp file `<file>.<pid>.<counter>.tmp` in the **same directory** (a process-wide `AtomicU64` counter, so two writers never open the same temp file, B1), `sync_all`, then `rename` over the target. Create the dir with `create_dir_all` first. On any failure after the temp file was created, it is removed. The write runs under the per-store lock and generation rule of 3.4. |
| Directory fsync | Not done after the rename. A power loss right after a save can lose that one rename and leave the previous file. Accepted for UI state (M7), because the previous file is a complete older state. |
| Windows rename | `std::fs::rename` over a target that an antivirus or indexer has open can fail with access denied. `FileStorage` retries 3 times with 20, 60 and 180 ms pauses, then returns the error (which keeps the store dirty, 3.5). Test: a held-open target in a Windows-only test (M7). |
| Permissions | Files `0600` and dir `0700` on Unix. Not secret, but user-private. |
| Crash leftovers | Stale `*.tmp` files are ignored by load and deleted at startup when older than 1 minute (they carry our name pattern only). |
| Damaged or newer file | Damaged: `quarantine` keeps `.bad` (5.2). Newer than the app: left untouched (5.3). |
| Concurrent instances | Not handled: two processes of one app would last-writer-win. Out of scope; noted as risk R5. |

New dependencies for this: `dirs`, `sha2` (for the long-part hash; or reuse a hash already in the lock, verify in P1), `tempfile` only in dev-deps for tests.

#### 3.3 Envelope on disk

```json
{ "greece": 1, "version": 2, "data": { "items": [ ... ] } }
```

`greece` is the envelope format number (lets the framework change the wrapper later). `version` is
the store's own (D5). `data` is the mirror struct. One file, one store (D10). Example for the UI
store is in 8.3.

#### 3.4 One writer per store: lock, generation, async and blocking paths (B1)

Every store has one `Writer` (in the `Saver`) shared as `Arc<Writer>` between the async path and the
blocking path:

```rust
struct Writer {
    lock: Mutex<()>,          // held around every storage.save for this store
    latest: AtomicU64,        // generation handed out to the newest snapshot
    written: AtomicU64,       // generation of the last write that reached storage (under `lock`)
}
// snapshot time (main thread): let gen = latest.fetch_add(1) + 1; bytes = serialize();
fn write(&self, storage: &dyn Storage, key: &StoreKey, gen: u64, bytes: &[u8]) -> Result<Wrote, StorageError> {
    let _g = self.lock.lock();                       // serializes async and blocking writers
    if gen <= self.written.load() { return Ok(Wrote::Stale); }   // a newer write already landed: do nothing
    storage.save(key, bytes)?;                       // unique temp name (3.2), then rename
    self.written.store(gen);
    Ok(Wrote::Done)
}
```

* **Autosave**: the main thread serializes the snapshot (small) into a `Vec<u8>` with its
  generation, then starts `tokio::task::spawn_blocking(move || writer.write(..))` through `Io`
  (blocking `std::fs` must not run on a tokio worker future, M6a). The `JoinHandle` and the
  `Task` that awaits it are kept in the `Saver` (`in_flight`).
* **Flush on close and `save()`**: snapshot with a new generation on the calling thread, then
  `writer.write(..)` on the same thread. It blocks on `lock` while an async write is running
  (**wait for the in-flight write**), then writes its own newer generation. Result: torn files are
  impossible (unique temp plus one lock), and an old write that was queued behind the flush sees
  `gen <= written` and does nothing, so stale data never renames over newer data.
* **Dropping the `Task`** (`CORE/io.rs:57`) does not stop a `spawn_blocking` closure that has
  started. With the lock and generation that is harmless: it finishes, or it finds itself stale.
* **`save()` on demand** (D4): `persistence::save::<S>(cx)` and `persistence::save_all(cx)`: serialize
  now, write blocking, cancel the pending timer.
* **Test (P1, required)**: `MemoryStorage` with a gated `save` (a barrier). Start an async write for
  generation 1 and hold it inside `save`; call `flush` for generation 2 on another thread; release the
  gate. Assert: flush returned only after write 1 ended; the final stored bytes are generation 2; no
  interleaving (each `save` call saw the lock held); a third, older generation queued late is
  `Stale` and never stored. A second test uses `FileStorage` in a temp dir with two threads and
  checks no file other than the target remains.

#### 3.5 Errors

A failed autosave is logged with `log::error!`, keeps the store dirty and retries at the next change
or flush. No panic, no user dialog (non-goal). The app can read `Persistence::last_error(key)` and
show its own message. A failed **load** is not an error of this type, see section 5.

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
bytes with the last bytes written or loaded**; equal means skip. After a damaged or newer-version load the "last bytes" are the damaged or foreign bytes, so the defaults snapshot never equals them and is written, with one exception: a downgrade (5.3) never writes. Without this the reset would never reach disk (m1). Cost: one small serialize per
quiet period (not per change). No per-field dirty bit is needed (simpler, cannot drift out of sync
with the field list).

#### 4.4 Rules

* One write at a time per store, enforced by the lock and generation of 3.4 (not only by
  convention). A change during a write sets `dirty` again and a new timer starts; the next write
  runs after the current one finishes. The rename order is the generation order.
* Stores are independent: each has its own timer, lock and file (D10).
* No maximum wait (D9). **Consequence** (not a bug): a continuous stream of changes, for example a
  long drag, writes only after it stops. A crash in that window loses that window.
* **Accepted crash window (D15, B5)**: up to 1 s of changes after the last change, plus one
  write in flight, is lost on a crash, SIGKILL, power loss or a platform kill that skips the quit
  path. A normal quit flushes everything (4.6).

#### 4.5 Do not redraw on save

`Io::spawn` ends with `notify_root` (`CORE/io.rs:103`, `129-135`), which redraws the whole root for
every finished write. A save changes nothing visible. Phase 1 adds `Io::spawn_silent` (same as
`spawn`, no `notify_root`) and the saver uses it. Without this, each autosave costs one frame.

#### 4.6 Closing the app: quit mode, window close, flush (D15, B5)

gpui runs `on_app_quit` observers from `App::shutdown`, synchronously and before it closes the
windows (`gpui app.rs:1289-1300`); only the future they return has the 200 ms `SHUTDOWN_TIMEOUT`
(`app.rs:3149`). So a blocking flush inside the closure runs to the end (the review settled this).
But `shutdown` only runs when the app quits, and nothing in Greece quits it today. Design:

1. **Quit on last window (D15).** `App::run` builds the gpui application with
   `gpui_platform::application().with_quit_mode(QuitMode::LastWindowClosed)` (`gpui app.rs:272`,
   enum at `:499`). gpui's default is `Explicit` on macOS and `LastWindowClosed` elsewhere
   (`:500`), so the explicit call changes macOS: closing the window quits the app. `run_with` takes a
   caller-made `Application`, so `run_in` also asserts the mode is `LastWindowClosed` and logs a
   `log::warn!` if not (the mode has no public getter, so `run_in` instead installs the window-close
   flush of point 2, which covers `Explicit` too). P1 verifies on Linux, macOS and Windows that
   closing the only window reaches `on_app_quit`.
2. **Flush on window close.** Bootstrap registers `cx.on_window_closed(|cx| persistence::flush_all(cx))`
   (gpui `App::on_window_closed`; P1 confirms the name), so state is written on the close itself even
   if quit is later skipped (tray apps that switch to `Explicit` keep working).
3. **Flush on quit.** `cx.on_app_quit(|cx| { persistence::flush_all(cx); async {} })`, installed in
   bootstrap. Blocking, per 3.4 (it waits for any in-flight write). Also `flush_all` in
   `Root::session_ended` after the hooks (`CORE/app/root.rs:112-116`), so a session-end hook that
   mutates a store is saved. `end_session` stays a programmatic route.
4. **Accepted loss (D15)**: SIGTERM, Windows logoff, a kill, a crash or power loss may skip 1-3.
   The loss is bounded by 1 s of changes plus one in-flight write (4.4). Not mitigated in v1.
5. **Manual test (P1)** on Linux, macOS and Windows: change a persisted field, close the window within
   1 s, relaunch, value present. Repeat with quit from the menu.

### 5. Load path (D11, D14)

Order, inside `init_stores` (`CORE/store.rs:309-326`), before any window (`open_main_window`
is the last bootstrap step, `bootstrap.rs:99`):

#### 5.1 Steps

1. `App::run_in` builds `Persistence` (storage map, secret store, state dir) and installs it as a
   global **before** `init_stores` (a new step between `install_globals` and the stores). It also
   moves `Io::new()`/`set_global` above `init_stores` (`bootstrap.rs:48` vs `:51`) because writes
   need it. **Unregistered `storage = "name"`: panic at this step** (m9).
2. For each store in dependency order: factory creates the entity; then `PersistDef::load`:
   1. `storage.load(key)`. `Ok(None)` means first run: keep defaults, done.
   2. Parse the envelope. Parse error, or an empty file, or a `"part"` mismatch means **damaged**.
   3. If `version == S::VERSION`: `restore(data)`.
   4. If `version < S::VERSION`: `S::migrate(version, data)` then `restore`. No migrate fn, or
      `Err` from it, means **failed migration**.
   5. If `version > S::VERSION` (a **downgrade**): see 5.3. Not a reset.
   6. `restore` error (a value of the wrong type) means damaged. `restore` is all-or-nothing (2.2),
      so the store is still exactly what `create` made.
   7. Secrets are read from the keyring (7.4).
3. Only then `watch` (observer) is installed, so the restore itself does not schedule a write (R12).
4. `UiState` loads like any store (it is registered first, see 8.3), and **theme restore runs after
   it**, see 8.4 (B2).

Loading is **synchronous** and uses plain `std::fs`: the files are small and the window must not
open with default values and then jump. Secret reads are not synchronous (7.4).

#### 5.2 Damaged file or failed migration (D11, D14)

**D14: keep a copy as `<key>.json.bad`, then start from scratch.** The store keeps the values
`create` gave it, one `log::warn!` names the key and the reason, and `FileStorage::quarantine(key)`
(an optional default method `fn quarantine(&self, key: &StoreKey) -> Result<(), StorageError> { Ok(()) }`
on `Storage`) runs **before** the first autosave can overwrite the file:

* It renames `<file>` to `<file>.bad` with `rename`, which replaces an older `.bad` atomically
  (one copy kept, never read by the framework). With a part: `<key>--<enc>.json.bad`.
* An **empty** (0 byte) damaged file is not kept: nothing to recover, so it is simply replaced.
* If the rename fails, the error is logged and the file stays; the first write still proceeds.
* The reset to defaults is written (4.3), so the reset reaches disk.

#### 5.3 File newer than the app: downgrade (D14)

If `version > S::VERSION` the file came from a newer build. The framework **does not touch it**:

* The store runs on its `create` defaults, in memory.
* The store is marked `read_only_on_disk`: the saver does not write, the flush skips it, and
  `persistence::save::<S>` returns `Err(NewerFile)`. No `.bad` copy is made (the file is intact).
* One `log::warn!` says the file is from a newer version and saving is off for this run.
* When the user upgrades again, the file loads normally (nothing was lost).
* `persistence::reset::<S>` is the only way to overwrite it (explicit, app-initiated).

The same rule applies to the envelope number: `"greece"` greater than the known envelope format is
treated like a newer file.

### 6. Scopes (D6)

D6: global (app), per user/session, per screen; "the key names the scope".

#### 6.1 Key = scope + name

| Scope | File | Used by |
|---|---|---|
| `app` | `<key>.json` | config, theme, window-wide UI (`ui.json`) |
| `user` | `<key>--<enc(id)>.json` (3.2) | per account or session: the app calls `persistence::set_user(id, cx)` after login (applies to every `scope = "user"` store) |

**No `screen` scope for app stores in v1 (D19).** Per-screen UI state (scroll, tab) lives in
`ui.json` (6.5). An app that needs its own per-screen data keeps it in a normal store with its own
key, or a `user`-scope store. `Scope` stays an enum so a later scope is additive.

`Scope` is part of `Persist` (2.2). The file name is built by `StoreKey { name, part }`
(3.1). The path rule is in one function, so a backend that is not a file maps `name`+`part` to a
row key.

#### 6.2 `user` scope at runtime

The user id is unknown at startup. A `scope = "user"` store:
* at boot has **no user**: it loads defaults and does not save (no file name yet). Changes made
  before `set_user` are **not saved and are lost when `set_user` resets the fields** (m3); the app
  must call `set_user` before it lets the user edit, or copy what it needs after (documented, and
  the store logs one `debug!` when it drops pre-login changes);
* when `set_user(id)` runs it (a) flushes the previous user's file **under the store's lock** (3.4), so a pending timer for the old user cannot write into the new user's file and a timer of the old key is cancelled (m4), (b) loads the new one,
  (c) resets the mutable fields to defaults if the file is absent (so user A's values never show
  for user B).

`set_user` is the only extra API for this scope. Secrets use the same part in their keyring name.

#### 6.3 Switching the user while screens are open

Stores notify after `restore`, so observers redraw. Persisted *controlled* values read through the
store update automatically. UI facts in `ui.json` are `app` scope, so they do not change with the
user (a user-specific layout would need a `scope = "user"` app store, left to the app).

#### 6.4 Per-screen keys (D12, M1, M2)

`ScreenReg.key` is a `RouteKey(TypeId, variant_index)` (`CORE/routing.rs:15-19`); `TypeId` changes
between compilations (its doc says "must remain stable"; that holds inside one build only), so it
cannot name a file or a map key. The route macro already has a stable name at compile time,
`"Enum::Variant"` (`greece-macros/src/route.rs:38`, `RouteRegistration::route_entries`
`CORE/routing.rs:61-`). Design:

* `ScreenReg` gets `name: &'static str` (set by `#[derive(Screen)]` from the route, overridable by
  `#[screen(id = "home")]` so a variant can be renamed without losing state).
* **Name collisions (M2).** `format!("{}::{}", name, variant)` uses the bare enum name, so two enums
  with one name in different modules collide. The route macro adds `module_path!()` to the
  *default* name: `"<module_path>::Enum::Variant"`. `#[screen(id = ..)]` replaces it. Bootstrap
  asserts all `ScreenReg.name`s are unique (a manual `ScreenReg` that reuses a derived name panics
  at startup with both names).
* **Segment escaping (M2).** `UiKey` is built from segments, never from a raw joined string:
  `UiKey::new([seg, seg, ..])`. Each segment is escaped (`/` becomes `%2f`, `%` becomes `%25`), then
  joined with `/`. So a `ShellId` (a free string) or a screen name with `/` cannot break the path.
* **Screen name passed down, not read from a global at render (M1).** `ActiveScreen`, `UiKey` and
  `UiMemory` live in **greece-ui** (phase P4a), so ui can read them without importing core, and core
  only sets them. A key is **not** computed from "the screen now active". Instead the `ScreenHost`
  wraps the call of each screen's `render` in a guard, `UiScope::enter(name)`, that sets a
  main-thread thread-local for the duration of that one synchronous call. Components read the scope
  in their **constructor** (`ScrollArea::new`, `TabBar::new`, which run inside the screen's render),
  and keep the resulting `UiKey` in the struct. So a transition, an eager screen or a cached
  screen renders each with its own name, and the value cannot leak to the next screen. Elements built
  later in a closure (for example a list row builder) run outside the guard and get the scope
  `global` (`app/...`); that is documented and is the reason the shell passes its keys explicitly.

#### 6.5 Stores vs UI facts for screens (D12, D19)

D12's two items (scroll position and open tab) are UI facts, not app data, so they live in the
framework `UiState` (section 8), keyed `screen/<name>/...`. D19: there is no `scope = "screen"`
store in v1.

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

`service` = `bundle_id` (`CORE/app/mod.rs:96`), `name` = `"<store key>/<field>"` (plus `/<enc(id)>`
for user scope, 7.4). Default impl `KeyringSecrets`. Replaceable for tests with `MemorySecrets`.

#### 7.2 Crate choice per OS (M5)

Crate `keyring` **4.2** (pinned in P3 step 1; the "v3" feature names of design v1 are gone), with
`default-features = false, features = ["v1"]`. `v1` picks the store per OS: Keychain on macOS,
Credential Manager on Windows, Secret Service (GNOME Keyring, KWallet) over D-Bus on Linux
(pure Rust, `crypto-rust`; no libdbus, no openssl, no second async runtime: it reuses the `zbus` 5
already in the lock).

**Never enable `cli`** (it turns on a sample store) **or `keyutils`** (kernel keyring, lost at
reboot). There is no silent mock any more: without a store, `Entry::new` returns `NoDefaultStore`,
which `KeyringSecrets` maps to `SecretError::Unavailable` (7.3), never to "nothing stored". Errors
`NoDefaultStore`, `NoStorageAccess` and `PlatformFailure` map to `Unavailable`; `NoEntry` is `Ok(None)`
on `get` and `Ok(())` on `delete`; the rest is `SecretError::Other`.

```toml
keyring = { version = "4.2", default-features = false, features = ["v1"], optional = true }
[features]
default = ["keyring"]   # an embedder turns it off and calls App::secrets(..)
keyring = ["dep:keyring"]
```

Not done in P3: a real-keyring round trip (`GREECE_KEYRING_TEST=1`) needs a desktop session.

#### 7.3 When there is no keyring (D16)

Common on headless Linux, containers and CI. `set` and `get` return `SecretError::Unavailable`.
**D16: secrets stay in memory for the session only.** Behavior, in order:
1. The secret stays **in memory for the session** (the field holds it; the app works). It is gone
   at exit.
2. It is **never** written to the JSON or any fallback file (D8, and a plaintext fallback would
   break the decision). There is **one** `log::warn!` per store and then **no more `set`
   retries**: after the first `Unavailable` the store's secret channel is marked `memory_only`
   for the run, so later changes skip the keyring call (M5).
3. `Persistence::secrets_available()` lets the app show "not saved".

No encrypted-file fallback (new crypto, key management: out of scope); the `SecretStore` trait
lets an app plug one.

#### 7.4 Timing (M5)

Keyring calls can block (a D-Bus prompt, an unlock dialog, a missing D-Bus that never answers), so
**secret reads do not run on the main thread before the window opens**. Non-secret fields load
synchronously (5.1). The secret fields are read through `Io` (`spawn_blocking`) with a **5 s
timeout** right after the window opens; each result is applied on the main thread with
`put_secret` and the store notifies (`cx.notify()`, and it is not marked dirty, because secrets do
not take part in the JSON byte comparison, 4.3). A timeout counts as `Unavailable`
(memory-only, 7.3). Until the value arrives the field holds its `create` value (`None` or empty), and
the doc tells app authors to treat a secret as "may arrive a moment later". Writes run on `Io` too,
and only when the field changed since the last save (compared with the last stored value in memory).

Naming: `service` = `bundle_id`; `name` = `"<key>/<field>"`, plus `/<enc(part)>` for user scope (the
same `enc` as 3.2, so two user ids cannot share a keyring entry). Other apps with the same
`bundle_id` share the service; fine.

### 8. Framework UI state: `UiState`

#### 8.1 Problem

The UI facts are in components that cannot import core (R7) and are mostly controlled (A.3 rows 6,
10, 13). D7 and D13 say the framework saves them automatically, without an opt-in.

#### 8.2 Seam in greece-ui: `UiMemory` (dependency inversion, R-D, R8; M6b)

One new file `UI/ui_memory.rs`. The decision is to add `serde` and `serde_json` to `greece-ui`
(small, already in the lock, generic, not core). A `UiFact` enum was considered (Q5) and rejected:
more code, little gain.

```rust
// greece-ui/src/ui_memory.rs
/// Escaped segments joined with '/': "shell/Workspace/left/size", "screen/<name>/scroll/<id>".
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UiKey(SharedString);
impl UiKey {
    pub fn new<'a>(segments: impl IntoIterator<Item = &'a str>) -> Self;   // escapes '/' and '%' (6.4)
    pub fn scoped(kind: &str, id: &str) -> Self;   // reads the UiScope thread-local (6.4); scope `app` when none
}

/// Where the UI reads and writes facts that outlive the run. Installed by the host (greece-core).
/// `&App` is passed because the host keeps the facts in a GPUI entity, which cannot be read without cx.
pub trait UiMemory: 'static {
    fn recall(&self, key: &UiKey, cx: &App) -> Option<serde_json::Value>;
    fn remember(&self, key: &UiKey, value: serde_json::Value, cx: &mut App);   // marks dirty, schedules the batch
    fn forget(&self, key: &UiKey, cx: &mut App);
}
pub struct UiMemoryHandle(Rc<dyn UiMemory>);   impl Global for UiMemoryHandle {}
pub fn recall<T: DeserializeOwned>(key: &UiKey, cx: &App) -> Option<T>;   // None when not installed or wrong shape
pub fn remember<T: Serialize>(key: &UiKey, value: &T, cx: &mut App);       // no-op when not installed

pub struct UiScope;   // guard: UiScope::enter(name) sets the thread-local, drop restores the previous one
```

**Status (P4a/P4c):** `UiMemory::forget` is implemented. `UiStateHandle::forget` removes the
fact from the map and notifies only when the key existed, so the next save drops it from
`ui.json`. The free function `greece::ui::forget(&key, cx)` calls it and is a no-op when no memory
is installed. Nothing else calls it yet: there is no `persistence::forget_ui` (the name used in
8.4 for the theme key); apps call `greece::ui::forget` with the key.

`recall` takes `&App` (M6b): the handle holds the `Entity<UiState>` and reads it with `cx`, so no
`Rc<RefCell<..>>` outside the entity is needed. The trait is `'static` and not `Send`: it is only used
on the main thread.

`None` when nothing is installed is required: `greece-ui` tests and the gallery run without core
(a `FakeMemory` is the second implementer, so the trait is justified, R6).

#### 8.3 `UiState` store in greece-core

```rust
// CORE/persistence/ui_state.rs
pub struct UiState { facts: BTreeMap<String, serde_json::Value>, touched: BTreeSet<String> }
impl UiMemory for UiStateHandle { ... }             // recall/remember over `facts`
```

It is registered automatically by bootstrap, **first** in the store order (D7: no opt-in): `ui.json`,
`app` scope, version 1, through the same `Saver` (timer, compare, lock, atomic write, flush). It
does not use the derive because its data is an open map, not marked fields; it implements `Persist`
by hand with the same trait (so the engine has one path).

```json
{ "greece": 1, "version": 1, "data": {
  "shell/Workspace/left/size": 312.0,
  "shell/Workspace/left/open": true,
  "shell/Workspace/left/hidden_by_drag": false,
  "nav/groups/folded": ["Tools", "Admin"],
  "theme/appearance": { "theme": "Dark", "scale": 1.0, "rounding": "Soft", "row_size": "Comfortable",
                        "opacity": 1.0, "blur": true, "reduce_motion": false, "motion_pace": "Normal" },
  "window/bounds": { "x": 120.0, "y": 80.0, "w": 1280.0, "h": 800.0, "mode": "windowed" },
  "screen/app::routes::Home::Index/scroll/greece-scroll-center": [0.0, 412.0],
  "screen/app::routes::Home::Index/tab/main": 2
} }
```

Keys are path-like strings. The map is flat on purpose: adding a fact needs no schema edit (open
for extension, R4).

* `remember` only marks the store dirty if the value **differs** from the stored one, so scroll
  events that do not move the offset do not restart the timer.
* **Damage (M4).** `ui.json` is damaged as a whole on a parse error (D11/D14 apply): every panel
  size, tab and scroll resets, and the bad file is kept as `ui.json.bad`. A single fact of the wrong
  shape is not damage: that consumer ignores it (8.6).
* **No key cap in v1 (M4).** The earlier "1000 keys, oldest written dropped" rule is removed:
  the map keeps no order or time, so the cap could evict a panel size. Growth is bounded in practice
  by the number of ids and screens; pruning is left to Q7.

#### 8.4 Who registers which fact (no core import in ui)

| Fact | Owner (writes and reads) | Key | Mechanism |
|---|---|---|---|
| Panel size (row 1) | `Resize`/`RegionResizer` in core | `shell/<ShellId>/<region>/size` | On `resize_region` (`resizer.rs:347-354`) core calls `remember`. At shell build it calls `recall` and `resize_region` to apply it (clamped by the existing `clamp_inline_size`, `resizer.rs:296-298`). `RegionResizer` stays data-only; the **shell module** `Resize` (`resize.rs:49`) does the calls. |
| Panel open, hidden_by_drag (rows 2, 3) | `Sides` | `shell/<ShellId>/<region>/open`, `/hidden_by_drag` | On `set_panel_open` (`sides/mod.rs:215`). Restored before first render, springs start at the target (no animate on boot). |
| NavBar folded groups (row 6) | The nav module in core (`CORE/shell/kit/modules/nav.rs`) keeps the `Vec` | `nav/groups/folded` as a **set of group labels** | See 8.7: switch from positions to labels. `NavBar` stays controlled (`nav_bar.rs:179-183`); the nav module owns the set and stores it. |
| Theme and appearance (row 10) | core, in two parts below | `theme/appearance` | D13, D17, B2, m6. |
| Content scroll, every `ScrollArea` with an id (rows 12, 18) | the component itself, through `UiMemory` | `screen/<name>/scroll/<id>` | 8.5. The shared id `"greece-scroll-center"` (`content.rs:80`) gets a per-screen handle, 8.7. |
| Tab selection, every `TabBar`/`Tabs` with an id (row 13) | the component itself | `screen/<name>/tab/<id>` | 8.5. |
| Window bounds (row 11) | `Root`/bootstrap in core | `window/bounds` | D18, below. |
| App `SidePanel` width (row 15) | the app's own store | n/a | App marks the field `#[persist]`. Not a UI fact. |

**Theme, saved however it is set (D13, m6).** `Theme` is a computed struct (colors, metrics), not a
serializable value, and `set_theme` (`UI/theme/mod.rs:175`) is a free function that any app can call,
as can `set_motion_pace` and `set_reduce_motion` (`UI/motion/settings.rs:181-190`). So the hook is on
the **globals**, not on the settings panel:

* `AppearanceSettings` (ui, `appearance.rs:55-88`) and its enums (`ThemeChoice` `:30`, `Rounding`,
  `RowSize`, `MotionPace`) get `serde` derives. It gets the inverse of `apply`:
  `AppearanceSettings::from_globals(cx) -> Option<Self>`, which reads the active `ThemeState`, the
  metrics (`scale`, `rounding`, `row_size`, `opacity`, `blur`) and `MotionSettings`. It returns
  `None` when the active theme is not one of the built-in choices (a custom `Theme` the app built
  itself cannot be named; it is then not saved, and the app keeps its own).
* Core installs `cx.observe_global::<ThemeState>()` and `cx.observe_global::<MotionSettings>()`
  (gpui `App::observe_global`, `app.rs:2879`). Each callback calls `from_globals`, then
  `remember(UiKey::new(["theme","appearance"]), ..)`. The store dedupes equal values (8.3). This
  covers `set_theme`, `set_motion_pace`, `set_reduce_motion`, the settings panel and any app code.
  **The key constant `THEME_KEY` lives in core** (`CORE/persistence/keys.rs`); ui does not know it,
  and `AppearanceSettings::apply` does not call `remember` (m6). The panel needs no change beyond
  serde.
* **Restore order (B2).** `install_globals` runs first (`bootstrap.rs:35`) and runs the app's
  `App::theme(..)` initializer; `UiState` is not loaded then. So restore is a **new bootstrap step
  after `init_stores`** (which loads `UiState` first, 5.1): `recall::<AppearanceSettings>` then
  `.apply(cx)`. `apply` needs `cx.window_appearance()` (`appearance.rs:137`), which is an `App`
  method and needs no window, so it runs in that step. The observers of the point above are
  installed **after** this restore, so it is not written back. Steps, in order: `install_globals`
  (app theme) -> `init_stores` (UiState loaded) -> restore appearance -> install theme observers ->
  shells and window.
* **D17: the saved theme wins over `App::theme(..)`.** If `theme/appearance` exists it overrides
  whatever the initializer set. If nothing is saved, the initializer's theme stays. An app that wants
  to force a theme again calls `persistence::forget_ui(THEME_KEY)` or sets it after startup.

**Window bounds (D18).** `open_main_window` (`bootstrap.rs:210-213`) reads `window/bounds`. It
is restored only if the rectangle still shows at least 120 x 60 logical pixels on a connected
display (`cx.displays()`, `gpui app.rs:1779`); the size is clamped to `window_min_size`; otherwise
`Bounds::centered(..)` as today. Mode `maximized` or `fullscreen` is restored as that
`WindowBounds` variant, with the windowed rectangle kept. It is saved through
`Context::observe_window_bounds` on the `Root` entity (gpui `window.rs:9945` shows the pattern); the
store dedupes and debounces, so a drag is one write. **The last route is not saved (D18)**; it is a
later item and would need the stable screen name of 6.4.

#### 8.5 Components: automatic save, framework-owned default, caller values (D13, B4, B7)

D13 is binding: **every `TabBar`/`Tabs` selection and every `ScrollArea` offset that has a stable id
is saved automatically. There is no `.remember()`** (the method and `UiKey::screen` from v1 are
removed). The key is `screen/<scope>/tab/<id>` and `screen/<scope>/scroll/<id>`, with the scope
from 6.4. An element with **no id** (or one built from a counter) is not saved. Components stay
**controlled for their value**; the rule is:

| Caller | Initial value | Changes | Saved? |
|---|---|---|---|
| **Does not pass a value** (`TabBar::new(id)` without `.selected(..)`, `ScrollArea::new(id)` without a caller handle) | framework-owned default: `recall(key)` if present and valid, else today's default (tab 0, offset 0) | the component holds the value in its keyed state, and reports through `on_change` as before | **Yes, on user actions** |
| **Passes a value** (`.selected(i)`, or `ScrollArea::handle(h)`, `scroll_area.rs:99-102`) | the caller's value, always. The saved value is **not** applied | the caller owns it | **No.** The framework saves nothing for this element (the app keeps its own state; a `debug_assert`-free `log::debug!` once names the id). A caller who wants the saved value can `recall`/`remember` itself with `UiKey::scoped("tab", id)` |
| Passes a value in one frame and none in the next | switching mode between frames is a caller bug: documented, the keyed state is simply reused | | |

So the component is "controlled when the caller passes the value, framework-held when it does not",
the same shape as `open` in `blocks-and-motion-design.md` section 5, rule 3. **That document must be
amended** (it lists `open` only): rule 3 now also covers `TabBar::selected` and `ScrollArea`
offset, by decision D13, and its line "Keyed state is not persisted" (line 662) changes to "keyed
state of an element with a stable id may be persisted through `UiMemory`".

**Restore must not be overwritten by a clamp (B7).** Two rules:

1. **Write only on user action.** The saved value is updated only from a user event: a tab click or
   key, a wheel, drag, scrollbar or keyboard scroll. Programmatic offsets (restore, a clamp, a
   content change, `scroll_to`) never write. So a clamp to 0 while async content has not arrived
   cannot overwrite the saved offset.
2. **Restore with retry.** `ScrollArea` keeps `pending: Option<Point>` (the recalled offset). Each
   frame, while `pending` is set and no user scroll happened, it compares the content size with the
   target; when `max_offset >= target` it calls `set_offset(target)` and clears `pending`. It gives
   up (clears `pending`, keeps the saved value untouched on disk) when a user scrolls, or after the
   content size has been stable for 1 s and is still too small (then it applies the clamped offset
   **without writing it**). `TabBar` restores the same way: a recalled index `>= tabs.len()` is
   shown as `min(index, len-1)` but is **not** written; when the tab list grows late and the index
   fits, the saved index is applied.

`NavBar` keeps its API. Components never call `UiMemory` for elements without an id, and never for
popups, overlays or transient state (A.3 rows 16-19), so demos and popups do not write.

#### 8.6 Wrong-shape values

A recalled value of the wrong shape (a tab index past the last tab, a folded label that no longer
exists, a size of NaN, a string where a number is expected) is **ignored** by that consumer; each
consumer clamps or filters (`clamp_inline_size`, label filter, `min(len-1)` without writing). It
never panics and never resets `ui.json`. A test feeds each consumer a wrong-shape value (10.2).

#### 8.7 Stable ids required, and what happens when ids change

| Fact | Stable id | Today | Change |
|---|---|---|---|
| Shell facts | `ShellId` name + `Region` | stable (A.3 rows 1, 21) | none; the `ShellId` string is escaped as a segment (6.4) |
| Folded groups | group **label** string (`NavMetadata.group`, `nav.rs:70`) | position index (`nav_group.rs:25`) | nav module maps label to index; positions are never stored. `NavMetadata.group` is a `SharedString` set in code, not an i18n message (`nav.rs:84-86`), so it is stable across locales. If it becomes a `Msg`, the store must use its id instead. |
| Screens | `ScreenReg.name` from `"<module>::Enum::Variant"` or `#[screen(id = ..)]` | none (`RouteKey` only) | add field (P5) |
| Content scroll | `screen/<name>/scroll/greece-scroll-center` | one shared id (`content.rs:80`) | the content id becomes `greece-scroll-center:<screen name>` so each screen has its own keyed `ScrollHandle` (also fixes the shared offset today). This creates a new `SharedString` per frame and keeps one keyed handle per visited screen alive for the window's life (m5); acceptable, the handle is small. |
| TabBar, ScrollArea | the element's `id` (`tabs.rs:123`) | stable if the app chooses a fixed id | doc rule: ids of saved elements are literals, never built from counters or addresses |

**When an id changes**: the old entry stays in `ui.json`, unused; the new id starts from defaults. No
error. v1 never prunes (8.3). Renaming a screen variant loses that screen's scroll and tab: pin it
with `#[screen(id = "..")]`.

### 9. Example API for an app developer

```rust
use greece::prelude::*;
use serde::{Serialize, Deserialize};   // for the app's own field types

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

`App::theme(..)` still sets the startup theme, but a saved theme wins over it (D17).

Use at run time:

```rust
// read and write: the store is a normal GPUI entity; a change to a #[persist] field is saved
// ~1 s after the last change without any extra call.
let inbox = Inbox::global(cx);
inbox.update(cx, |inbox, cx| { inbox.filters.status = "open".into(); cx.notify(); });

persistence::save::<Inbox>(cx);  // D4: now, blocking (waits for an in-flight write)
persistence::save_all(cx);       // D4: every persisted store
persistence::reset::<Inbox>(cx);     // defaults + delete the file (and secrets)

// a screen's scroll and tab are saved for you: no call, just a stable id
ScrollArea::new("inbox-list")          // offset saved under screen/<name>/scroll/inbox-list
TabBar::new("inbox-tabs")              // selection saved under screen/<name>/tab/inbox-tabs
TabBar::new("inbox-tabs").selected(i)  // caller owns the value: nothing saved by the framework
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

#### 10.1 Breaking or visible changes (complete list, m7)

| Change | Who is affected |
|---|---|
| `StoreDef` gains `persist: Option<PersistDef>` (`CORE/store.rs:17-26`); all its fields are `pub` | Any struct-literal `StoreDef` (tests in `CORE/tests/store_system.rs`, and any app). Add `StoreDef::new(..)`/builder, keep fields, add the field with `None` in every literal. |

**Status:** landed in P1a (`5faf216`). `StoreDef.persist` is `Option<PersistDef>`; the derived
`Store::store_def()` sets it to `None`, and `App::persisted::<S>()` sets `PersistDef::of::<S>(..)`.
`init_stores` runs `load` then `watch` right after the store factory. No `StoreDef::new(..)` was
added: literals were updated with `persist: None`.
| `ScreenReg` gains `name` (`CORE/screen.rs:82-98`, all fields `pub`) | Struct-literal `ScreenReg`s break. `ScreenReg::new(..)` keeps its signature and defaults the name from the route; `.name(..)` overrides. Unique names asserted at startup. |
| `Io` created before stores; new `Io::spawn_silent` and a `spawn_blocking` helper | Bootstrap only. |
| `App` gains fields (storage map, state dir, secrets) in the struct `bootstrap.rs:25-30` destructures | Internal. `App` builders: `persisted`, `storage`, `state_dir`, `secrets`. |
| gpui application built with `QuitMode::LastWindowClosed` (D15) | **macOS apps now quit when the last window closes** (gpui default there is `Explicit`). Tray-style apps must opt out (a later `App::keep_running()`; not in v1). |
| Theme saved and restored; a saved theme beats `App::theme(..)` (D13, D17) | Apps that set a fixed theme at startup see the user's saved one after the first change. Apps that stored `AppearanceSettings` themselves: two values may disagree; remove the app's copy. |
| `AppearanceSettings` and its enums gain serde derives; `from_globals` added | Additive. |
| Every `TabBar`/`ScrollArea` with an id now saves and restores (D13) | **Behavior change for existing apps**: a tab bar with an id and no `.selected(..)` now starts on its saved tab, not tab 0. Callers that pass `.selected(..)` or a scroll handle are unchanged. Gallery demos that use `TabBar::new(id)` without `selected` now write `ui.json`; the gallery sets a test `UiMemory` or `state_dir` to keep demos from persisting (P6). |
| `TabBar::remember`, `ScrollArea::remember`, `UiKey::screen` from v1 of this doc | Never shipped (design only); removed. |
| Content scroll id per screen (`content.rs:80`) | Tests and gallery demos that look for `"greece-scroll-center"`. |
| `scope = "screen"` is rejected by the derive (D19) | none today. |
| Window bounds restored (D18) | First run unchanged; later runs open where they were. |
| Store keys: lowercase, no `--`, no reserved names (B6) | New derive only. |
| New deps: `serde`, `serde_json`, `dirs`, `keyring` (per-target features), `sha2` (or a hash already in the lock), dev `tempfile`; `greece-ui` gains `serde`, `serde_json` | workspace `Cargo.toml`, crate `Cargo.toml`s, lock. |
| `blocks-and-motion-design.md` rule 3 and line 662 amended (8.5) | docs only. |
| `Store` derive: new `deps` attribute (additive) | none |

Everything else is additive; `App::store::<S>()` stays for non-persisted stores.

#### 10.2 Phases: one writer per file, early starts (M8)

Each phase is one agent, one worktree, and **owns its files exclusively**; the table lists every
file once. Run each agent's own package tests once at the end.

Rules that fix the review's overlaps:

* **`CORE/app/mod.rs`, `CORE/app/bootstrap.rs`, `CORE/app/root.rs`, `CORE/store.rs`, `CORE/io.rs`,
  `CORE/lib.rs`, workspace `Cargo.toml`, `greece-core/Cargo.toml` are P1's.** P1 also owns the four
  `App` builder methods and the new `App` fields. The facade (P3) only forwards to them.
* `greece-macros/src/lib.rs` is **P2's alone**. P2 also declares `attributes(screen)` changes for
  `#[screen(id = ..)]`; P5 edits only `greece-macros/src/screen.rs`.
* P4's `UiMemory`, `UiKey`, `UiScope` and `ActiveScreen` types (40 lines, ui only) are split out as
  **P4a**, which breaks the P4-P5 cycle. P4b and P5 both start after P4a.
* `scroll_area.rs`, `tabs.rs` and `nav_bar.rs` are also rewritten to `Scope::slot` in
  `blocks-and-motion-design.md` section 5 (each `use_keyed_state` becomes `slot()`). **P4b runs after
  that work lands, or inside it (one agent)**; the owner of the blocks refactor and P4b must not run
  at the same time on those files.

| Phase | Starts when | Owner files | Content | Tests |
|---|---|---|---|---|
| **P0 Freeze** | now | this doc only | Freeze the `Persist` trait signature (2.2), `Storage` trait (3.1), `UiMemory` trait (8.2), `UiKey` rules (6.4). These are the only shared items. | none |
| **P1 Engine** | P0 | new `CORE/persistence/{mod,storage,file,envelope,saver,writer,secrets_api,keys}.rs`; `CORE/store.rs`; `CORE/io.rs`; `CORE/app/{mod,bootstrap,root}.rs`; `CORE/lib.rs`; workspace `Cargo.toml`; `greece-core/Cargo.toml` (non-keyring part) | `Storage`, `FileStorage` (3.2), envelope, `Writer` (3.4), `Saver`, `Persist`, `PersistDef`, `init_stores` load/watch, downgrade rule, `.bad` quarantine, `Io` earlier, `spawn_silent`, `spawn_blocking`, quit mode, `on_window_closed` and `on_app_quit` flush, `App::{persisted, storage, state_dir, secrets}`, `persistence::{save, save_all, reset, set_user}`, `MemoryStorage`, startup restore step for appearance and window bounds (calls P4b/P5 code through a trait object, so no wait) | `CORE/tests/persistence_engine.rs`: atomic write leaves no partial file; **async write vs flush race (B1, 3.4)**; stale `.tmp` at start; debounce (N notifies in 1 s give 1 write, with `advance_clock`; `Io::spawn` uses `block_on` in tests (`io.rs:84-86`), so the write path uses `MemoryStorage`); no write when only unmarked fields change; damaged file gives defaults and `.bad`; empty damaged file gives no `.bad`; version up migrates; **downgrade leaves the file byte-identical and never writes**; order follows `deps`; **file-name collisions** (`a--user-x` vs `a` + `user-x`, `a/b` vs `a_b`, `User-A` vs `user-a`, reserved names, long part hash); **user switch** (A then B never shows A's values; pre-login edits lost as documented); unregistered storage panics; manual close-flush check on Linux, macOS, Windows (4.6) |
| **P2 Derive** | P0 (needs only the frozen trait) | `greece-macros/src/persist.rs` (new), `greece-macros/src/lib.rs`, `greece-macros/src/store.rs` (only the `deps` attribute), `greece-macros/tests/persist_derive.rs` (new) | `#[derive(Persist)]`, compile errors of 2.1 (incl. key rules, `scope = "screen"`, `secret` type), Option mirror, all-or-nothing `restore`, `crate` path, `#[greece(deps = "..")]` | stub style of `greece-macros/tests/derive_macros.rs`; each error message; missing field keeps the created value; type error in field 3 leaves fields 1-2 untouched; facade-only crate compiles |
| **P3 Secrets + facade** | P1 merged (for `App` fields); step 1 (feature pinning) can start at P0 | new `CORE/persistence/keyring.rs`; `greece-core/Cargo.toml` (keyring part, **edited after P1 lands**); `greece/src/facade.rs`; `greece/src/lib.rs`; `greece/Cargo.toml` | step 1: pin `keyring` features and versions, mock-backend guard (7.2); `KeyringSecrets`, `MemorySecrets`, 7.3 and 7.4 rules (read through `Io` with 5 s timeout, one warn and no retry); facade forwards `App` methods and adds `__private` | fake `SecretStore`: secret never in the JSON bytes; `Unavailable` keeps the value in memory, one warn, no retry; timeout counts as unavailable |
| **P4a UI seam** | P0 (needs only `serde`, `serde_json` in ui) | new `UI/ui_memory.rs`, `UI/lib.rs`, `greece-ui/Cargo.toml` | `UiKey`, `UiScope`, `UiMemory`, `UiMemoryHandle`, `recall`/`remember`, `FakeMemory` | escaping; no memory installed is a no-op; scope guard nests and restores |
| **P4b Components** | P4a and the blocks refactor of those files | `UI/components/scroll/scroll_area.rs`, `UI/components/structure/tabs.rs`, `UI/components/settings/appearance.rs`, `UI/theme/**` (serde and `from_globals` only) | automatic scroll and tab persistence (8.5), write-on-user-action, restore with retry, serde on appearance enums, `from_globals` | ui with `FakeMemory`: recall applied; no write on clamp; restore after late content; caller value wins and nothing is saved; no id, no save; wrong-shape ignored |
| **P4c UiState** | P1 and P4a | new `CORE/persistence/ui_state.rs`, `CORE/persistence/theme_sync.rs`, `CORE/persistence/window_sync.rs` | `UiState` store and handle, theme observers and restore order (8.4), window bounds (D18) | `ui.json` round trip; `ui.json` damaged gives `ui.json.bad`; saved theme beats `App::theme`; `set_theme` called directly is saved; restore not written back; bounds off-screen fall back to centered |
| **P5 Shell facts + ids** | P1 and P4a | `CORE/shell/kit/modules/{resize,sides/mod,nav,content}.rs`, `CORE/screen.rs`, `CORE/app/screen_host.rs`, `greece-macros/src/screen.rs`, `CORE/routing.rs` (name only, if needed) | Region size, open, hidden_by_drag, nav folded labels, per-screen content scroll id, `ScreenReg.name` (unique check is P1's bootstrap), `UiScope::enter` around each screen render, `module_path!()` in names | `CORE/shell/tests.rs`: restored size is clamped; saved open state wins over the default; switching screens gives separate scroll offsets; a transition renders each screen with its own scope; `ShellId` with `/` is escaped |
| **P6 Gallery and docs** | P3 merged (can start against the facade) | `greece-gallery/src/**`, `docs/plans/persistence-design.md` status notes, `docs/plans/blocks-and-motion-design.md` (rule 3, line 662) | demo of a persisted store, clear-state button, demos isolated from `ui.json` | gallery build |

**Status (commit ids from `git log unestable-dev`):**

| Phase | State | Commits |
|---|---|---|
| P0 Freeze | done | `0fc75da` (owner's draft, as written) |
| P1 Engine | landed | `5faf216` (P1a: `Persist` freeze, `valid_key`, secret types, module split, `PersistDef` as fn pointers, gpui-clock debounce), `73349e9` (P1b: shared spawn, `last_error`, unavailable-storage warning, engine tests); merges `b442f43`, `b3b98cf` |
| P2 Derive | landed | `a688c92` (hygiene, spans, Display of migrate errors, trybuild), `c9da470` (key const assert, secret codegen, trybuild cases, derive tests) |
| P3 Secrets + facade | landed | `b0218e8` (`KeyringSecrets`, `SecretChannel`, `App::secrets`, facade re-exports, 7.2 rewritten); merge `682d3a1` |
| P4a UI seam | landed | `2b33547` (`UiScope`, `ActiveScreen`, scoped keys, `FakeMemory`) |
| P4b Components | landed | `276b8aa` (scroll offset and tab choice through `UiMemory`, appearance serde, `from_globals`); merge `0bfd391` |
| P4c UiState | landed | `b35485d` (window bounds sync, `ui_state` tests), `d8d93cc` (theme sync: restore, then observe); merges `d1aea21`, `6cc2329` |
| P5 Shell facts + ids | landed | `3d485c1` (screen names, screen scope, shell facts), `37b2a31` (`ScreenScope` moved to `screen.rs`, shell fact tests); merge `06a7a1e` |
| P6 Gallery and docs | this change | gallery `PersistedStore` demo (`GalleryPrefs`, key `gallery-prefs`) with a "Clear saved state" button; these notes |

Known gaps after P6: the nav folded state is not fed to the bar yet (request `nav` in
`/tmp/greece-reports/requests.md`); demos are **not** isolated from `ui.json` (the gallery
writes its tab and scroll facts to the default state directory like any app; a per-demo
`UiMemory` would need a core hook); the unique `ScreenReg.name` assert is not in bootstrap yet;
tests for these phases run at the promotion gate, not per change.

Ordering: P0 -> (P1, P2, P4a, P3 step 1) in parallel -> (P3 rest, P4c, P5) after P1 and P4a -> P4b
after P4a and the blocks refactor -> P6 after P3. Longest chain: P0 -> P1 -> P4c/P5 -> P6.

#### 10.3 Risks

| # | Risk | Mitigation |
|---|---|---|
| R1 | Reset on damage deletes state after a faulty migration (D11) | `<key>.json.bad` copy (D14, 5.2), a `log::warn!`, a migrate test per version in the app; downgrade never overwrites (5.3) |
| R2 | `notify()` also fires for unmarked fields; a naive design would write constantly | byte compare at timer expiry (4.3) |
| R3 | Continuous change for a long time defers the write (no maximum wait, D9) | flush on window close and quit; accepted crash window (D15, 4.4) |
| R4 | A blocking write in `on_app_quit` could delay exit on a slow disk | files are KBs; log the time; no retry at exit |
| R5 | Two running instances overwrite each other | out of scope; a lock file is a later option |
| R6 | A saved panel size or window rect from a bigger monitor hides content | clamp on restore (`resizer.rs:296`); window rect must intersect a connected display (8.4) |
| R7 | A restored scroll or tab is overwritten by a clamp before content is ready | write only on user action, restore with retry (8.5) |
| R8 | `keyring` needs D-Bus on Linux, can prompt or hang, and silently mocks without features | per-target features plus mock guard (7.2), reads off the main thread with timeout (7.4), memory-only fallback (D16) |
| R9 | `ui.json` grows with every renamed id | no cap in v1; Q7 |
| R10 | Generated serde code bloats compile time for every store | only marked fields; one read and one write struct per store |
| R11 | The Store `init` constructor reads fields that are later replaced by `restore` | documented rule in 2.3 |
| R12 | A store mutated by `restore` from inside `init_stores` triggers the observer | `watch` is installed after `load` (5.1 step 3) |
| R13 | Saving every id-bearing tab bar and scroll area (D13) writes more keys and changes defaults of existing apps | dedupe on equal value, no write on clamp, listed in 10.1; elements without id or with a caller value save nothing |
| R14 | Closing the last window now quits on macOS (D15) | listed in 10.1; `Explicit` mode stays available to embedders through `run_with` (the window-close flush still runs) |

#### 10.4 Owner decisions and the questions that remain

Decisions D13-D19 (`persistence-decisions.md`) settle review questions 1-7:

| Review question | Settled by |
|---|---|
| Q1 `.bad` copy, downgrade | D14 (5.2, 5.3) |
| Q3 last route | D18: not saved now |
| Q4 window bounds | D18: saved now (8.4) |
| Q6 theme precedence | D17 (8.4) |
| Q9 automatic tabs and scroll | D13 (8.5) |
| scope `screen` | D19 (2.1, 6.1) |
| quit on last window | D15 (4.6) |
| keyring missing | D16 (7.3, 7.4) |

Still open, with a recommendation:

| # | Question | Recommendation |
|---|---|---|
| Q2 | One directory for all state (data dir) or split config and data on Linux? | One data directory |
| Q5 | `serde_json::Value` in the ui seam, or a `UiFact` enum? | `Value` (decided in 8.2 unless the owner objects) |
| Q7 | Prune stale `ui.json` keys? | No pruning and no cap in v1 |
| Q8 | `scope = "user"` login timing: explicit `set_user(id)` or session-aware? | Explicit call in v1 |

#### 10.5 Not checked

Nothing was compiled or run (design-only task, no cargo). Read from source in this revision:
`QuitMode` and `with_quit_mode` (`gpui app.rs:272, 499`), `on_window_closed` (`app.rs:3174`),
`observe_global` (`app.rs:2879`), `displays` (`app.rs:1779`), `observe_window_bounds`
(`window.rs:9945`), `set_motion_pace`/`set_reduce_motion` (`motion/settings.rs:181-190`). Not
verified: exact `keyring` feature names, `ScrollHandle::set_offset` clamp behavior, Windows rename
retry behavior, whether `Theme` carries an id for `from_globals` (if not, P4b adds a small
`Theme::id`), how the Store derive's `::greece_core` resolves for facade-only crates (P2 step 1),
and whether `on_window_closed` fires before `shutdown` on each platform (P1 manual test).
