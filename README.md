# grecee

Greece is a desktop-first Rust application framework built on
[sonorahq/gpui](https://github.com/sonorahq/gpui). It provides typed routing,
persistent screens, responsive shells, stores, async work, dialogs, toasts,
motion, themes, Fluent localization, and accessible UI primitives.

## Documentation

- [User guide](https://humbesc.github.io/grecee/) - installation, quick start,
  application APIs, components, and accessibility.
- [Maintainer guide](https://humbesc.github.io/grecee/maintainers/) - C4
  architecture, code map, dependency rules, build/test commands, and release
  guidance.

The documentation source is plain HTML and CSS in [`docs/`](docs/). It has no
JavaScript framework, package manager, or build step.

### Preview locally

From the repository root, run:

```sh
python3 -m http.server 8000 --directory docs
```

Then open:

- <http://127.0.0.1:8000/> for the user guide.
- <http://127.0.0.1:8000/maintainers/> for the maintainer guide.

GitHub Pages deployment uses `.github/workflows/pages.yml`. To enable it, set
**Settings > Pages > Build and deployment > Source** to **GitHub Actions**.

## Workspace

- `crates/greece` - application facade and core-to-UI integration.
- `crates/greece-core` - app, routing, screens, shells, stores, Io, overlays,
  toasts, motion, and layout.
- `crates/greece-ui` - themes, localization, accessible components, and test
  helpers.
- `crates/greece-macros` - `Route`, `Screen`, and `Store` derive macros.

Build and test the workspace with:

```sh
cargo build --workspace
cargo test --workspace
```

Greece is licensed under the terms in [LICENSE](LICENSE).
