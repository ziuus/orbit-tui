# Contributing to orbit

## Setup

```bash
# libdbus is needed for MPRIS media control
sudo pacman -S dbus            # Arch
sudo apt install libdbus-1-dev # Debian/Ubuntu

git clone https://github.com/ziuus/orbit-tui.git && cd orbit-tui
cargo run --release
```

Optional runtime tools that light up extra panels: `cava` (visualizer),
`nmcli` (wifi), `docker`, `checkupdates` (Arch), `nvidia-smi`.

## Before opening a PR

CI runs exactly this; make it pass locally first:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## How the code is organised

- `src/monitors/` — data collection. Each module owns a `static` snapshot and a
  `sample()` that runs on the **sampler thread** (`monitors/mod.rs`). Never do
  I/O in a `render()`; read the snapshot instead. Do the slow work *before*
  taking the lock so the UI never waits on it. A TTL cache is not enough for an
  *unbounded* wait — anything that shells out to the network (`checkupdates`,
  `nmcli`) gets its own thread, or it stalls every other monitor behind it and
  `Summary` (assigned last) never lands. That shipped once as `cpu 0%` in the
  title bar; `monitors::facts_thread` is the pattern.
- `src/widgets/` — pure drawing helpers (clock glyphs, gauges, graphs, meters).
- `src/custom/` — user-defined widgets from `[[custom_widgets]]` in the config.
  Each enabled widget gets its own `DataWorker` thread (`source.rs`) that polls a
  command or file and writes a `FetchResult` the renderer only reads — never the
  sampler thread, so a user's slow command can't stall telemetry. Commands run
  through `Command::new` with an argv split, **never** `sh -c`: a config file is
  not a trust boundary you can hand a shell. Timeouts must `wait()` after
  `kill()` or the child is left a zombie.
- `src/screens/` — one file per page; `screens::panel()` is the shared chrome.
- `src/app.rs` — state, key handling, title/status bars.
- `src/theme.rs` — palettes. Add a built-in theme by adding a row to
  `PALETTES` and its name to `BUILTIN_THEMES`.
- `themes/` — community TOML presets. See
  [themes/README.md](themes/README.md).

## Conventions

- Panels must degrade, not overflow: check `area.width/height` and return
  early or drop detail when tight. Test at 100×34 and 200×50 (`tmux -x -y`).
- Truncate strings with `meter::ellipsize` (char-safe), never byte slicing.
- Colours come from the theme (`theme.usage(pct)`, `theme.temp(c)`), not
  literals.
- Commit messages: imperative subject, body explains *why*.

## Releasing

Release automation is tag-driven. Read [the release-readiness gate](docs/RELEASE_READINESS.md) before preparing a version. Do not create or push a release tag until all native build and installer checks have passed and the maintainer has approved publication.

The release workflow builds four target archives (Linux x64, macOS x64 and arm64, Windows x64). After those assets exist on the exact GitHub release, the npm job checks the tag against Cargo metadata and pins the official SHA-256 digests and byte sizes in the package. The npm package is `@ziuus/orbit`, with one `orbit` command; the unscoped crates.io name belongs to a different project. Do not publish that crate or install it by bare registry name.

The npm workflow uses provenance and GitHub's configured trusted publishing. The checked-in digest manifest is for the current public version only; a new package must have its exact manifest generated from authenticated release metadata. Do not issue a manual npm publish with stale metadata. The workflow copies README and LICENSE into the npm package and includes the pinned manifest. Those README/LICENSE copies are build output, not source.

By contributing you agree your work is licensed under the MIT License.
