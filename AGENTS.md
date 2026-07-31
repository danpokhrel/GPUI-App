# AGENTS.md — Ledger

## 1. Project Overview

**Ledger** is a personal-finance desktop application written in Rust using
[GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) (the UI
framework behind the Zed editor). It tracks bank accounts, transactions,
hierarchical categories, and recurring monthly budgets; offers a dashboard,
reports with custom-painted charts, and CSV bank-statement import with
keyword-based auto-categorization. All data lives in a local SQLite database
at `~/.ledger/ledger.db`. The crate is named `ledger` (binary: `ledger`).

`gpui_reference.md` is an AI-generated GPUI reference;

## 2. Tech Stack

- **Language:** Rust, edition 2024 (verified with rustc 1.97.1)
- **Framework:** `gpui` 0.2.2 from crates.io (bundles the platform layer;
  there is **no** `gpui_platform` crate). Dev-dependency enables the
  `test-support` feature for the headless test platform.
- **Database:** SQLite via `rusqlite` 0.40 with the `bundled` feature
  (compiles native SQLite — **WASM is not a supported target**)
- **Key libraries:** `anyhow` (errors), `chrono` (dates), `csv` (import),
  `serde`/`serde_json` (model derives), `unicode-segmentation` (TextInput
  grapheme handling)
- **Package manager / build:** Cargo. No workspace, no build script, no
  rustfmt.toml/clippy.toml.
- **Deployment target:** native desktop (developed on macOS; GPUI default
  features include `font-kit`, `wayland`, `x11`)
- **CI/CD:** none — no `.github/workflows` or equivalent exists.

## 3. Quick Start

Prerequisites: a recent stable Rust toolchain (edition 2024 ⇒ Rust ≥ 1.85;
1.97.1 verified). On macOS with Xcode 26+, GPUI builds require Apple's Metal
Toolchain once per machine:

```sh
xcodebuild -runFirstLaunch
xcodebuild -downloadComponent MetalToolchain
```

```sh
# Install dependencies / compile
cargo build

# Environment setup: none. There is no .env, no migrations to run, no seeds
# to install — the app creates and seeds ~/.ledger/ledger.db on first launch.
# To reset all data:  rm -rf ~/.ledger

# Run the dev build (opens the 1280x800 "Ledger" window)
cargo run

# Production build → target/release/ledger
cargo build --release

# Tests (unit + GUI integration run together; 9 tests at time of writing)
cargo test

# GUI agent-harness tests only, with textual screen dumps on failure
cargo test agent -- --nocapture

# Linting (currently passes with ~23 warnings) / formatting
cargo clippy --all-targets
cargo fmt          # NOTE: the tree is NOT currently rustfmt-clean; see §7
```

## 4. Project Structure

```
gpui_app/
├── Cargo.toml              # crate "ledger"; gpui 0.2 deps; dev profile opt-level = 1
├── DECISIONS.md            # 28 numbered design decisions — read before refactoring
├── gpui_research_report.md # AI-generated GPUI reference (partially verified)
└── src/
    ├── main.rs             # bootstrap, actions! macro, global key bindings, FatalError view
    ├── app.rs              # AppState (root entity), RootView, Route, money/date parse helpers
    ├── theme.rs            # Catppuccin-Mocha color constants + fmt_money/month formatting
    ├── agent_test.rs       # #[cfg(test)] AgentHarness: LLM-drivable GUI tests (headless GPUI)
    ├── models/             # Plain data structs: Account, Category, Transaction(+New), Budget
    ├── db/                 # SQL layer: mod.rs (path/init/migrate/seed) + one file per table
    ├── import/csv.rs       # CSV analyze/parse/load + keyword auto-categorization RULES
    ├── components/         # Reusable RenderOnce widgets:
    │   ├── form.rs         #   TextInput (IME-aware entity), field(), dropdown()
    │   ├── button.rs       #   Button with Primary/Secondary/Danger/Ghost variants
    │   ├── chart.rs        #   canvas()-painted bar/line charts (labels are divs)
    │   └── …               #   amount, card, modal, progress_bar, table
    └── views/              # One Render entity per route: dashboard, transactions,
                            # accounts, budgets, categories, reports + sidebar
```

Largest files: `views/transactions.rs` (~1.4k lines: list, filters, sort, edit
form, CSV import state machine), `components/form.rs` (~750), `agent_test.rs`
(~530).

## 5. Architecture & Key Patterns

Single-window native app; no network, no async runtime — background work uses
`cx.spawn()` on GPUI's executor.

- **Single root entity (Decision 13).** `Entity<AppState>` (src/app.rs) owns
  the `rusqlite::Connection`, the current `Route`, and in-memory caches of
  every table (`accounts`, `balances`, `categories`, `transactions`,
  `budgets`). All mutations are **write-through**: SQL → `reload()` caches →
  `cx.notify()`. Views observe `AppState` and re-render on notify; there is
  exactly one data-flow path, so views can never show stale data. Follow this
  pattern for new mutations — never write to the DB from a view directly.
- **Routing.** `Route` enum (6 variants) in src/app.rs; `RootView` renders a
  fixed `Sidebar` plus the active view as `AnyView`. Navigation is driven by
  GPUI actions declared in `main.rs` (`NavigateDashboard` …, `NewTransaction`)
  with `cmd-1…6` / `cmd-n` bindings under the `"Ledger"` key context.
- **DB layer** (src/db/): free functions per table taking `&Connection` and
  returning `anyhow::Result<…>`. Schema lives in `db::mod.rs::migrate()`
  (`CREATE TABLE IF NOT EXISTS` — idempotent, no migration versioning).
  `seed_if_empty()` inserts sample data only when `accounts` is empty.
  `open_in_memory()` gives tests a migrated + seeded in-memory DB.
- **Models** (src/models/) are plain structs/enums; `NewTransaction` is the
  insert/update DTO (no `id`).
- **Components** (src/components/) are `RenderOnce` widgets with builder-style
  methods and `#[derive(gpui::IntoElement)]` (required — `RenderOnce` alone
  is not embeddable, Decision 15). `TextInput` is a full `Entity`-based input
  (IME, selection, clipboard) with its own `"TextInput"` key context.
- **CSV import** (src/import/csv.rs + views/transactions.rs): state machine
  `Picking → Parsing → Mapping → Importing → Done/Failed` run inside
  `cx.spawn()` so the UI never blocks. One signed amount column (invert
  toggle supported); dates parsed against 7 formats (two-digit years
  rejected); auto-categorization is a hardcoded keyword `RULES` table.
- **GUI test harness** (src/agent_test.rs): `AgentHarness` boots the real app
  against a seeded in-memory DB on GPUI's headless platform. `snapshot()`
  (textual screen dump), `click(selector)` (real hit-testing via
  `debug_bounds`), `type_text`, `keystrokes("cmd-2")`, `state(...)` for
  assertions on `AppState` directly.

## 6. Coding Conventions

- **Naming:** standard Rust — `snake_case` files/functions/variables,
  `CamelCase` types, `SCREAMING_SNAKE_CASE` consts. View structs end in
  `View` (`DashboardView`); DB modules are named after tables.
- **Imports:** ordered std → external crates → `crate::…`, one group per
  layer (see any file, e.g. src/views/transactions.rs).
- **Errors:** `anyhow::Result` everywhere in the DB/import layers with
  `.with_context(...)`; **never panic on I/O**. In `AppState`, mutations go
  through the private `record()` helper which stores failures in
  `last_error: Option<String>` (rendered as a red banner by `RootView`) and
  still calls `cx.notify()`. App bootstrap failures show a `FatalError`
  window instead of panicking (src/main.rs).
- **Money is `i64` cents** everywhere (Decision 7) — no floats in the data
  model. Format only at the UI edge with `theme::fmt_money()`; parse user
  input with `app::parse_amount_to_cents()`. Literal cents use `_00` style
  (`2_500_00` = $2,500.00).
- **Dates:** `chrono::NaiveDate` in models; stored as ISO `YYYY-MM-DD` text
  in SQLite, parsed at the query boundary (`db/*/parse_date`).
- **Colors:** always use `theme::*` constants (`BG`, `SURFACE`, `ACCENT`,
  `GREEN`, `RED`, …) with `rgb(...)`; the palette is Catppuccin Mocha.
  Interactivity is shown with `hover` states (GPUI 0.2.2 has no CSS-style
  transitions, Decision 24).
- **Derived data over stored state:** account balances are computed by SQL
  (`starting_balance + income − expenses`), never stored (Decision 9).
- **Testing:** unit tests in `#[cfg(test)] mod tests` at the bottom of the
  file under test (plain `#[test]`, `Result`-returning). GUI tests use
  `#[gpui::test]` + `AgentHarness` in src/agent_test.rs. **Any new
  interactive element MUST carry a `.debug_selector(...)` marker** using the
  established namespaces (`nav:*`, `button:*`, `input:*`, `dropdown:*`,
  `dropdown-option:*`, `modal`, `<page>-page`, `txn-row:<id>`) so the harness
  can find it — the `Button` component does this automatically via its `id`.
- **Formatting/linting:** stock `rustfmt`/`clippy` with no config files.
  Neither is currently clean-tree enforced (see §7) — match the surrounding
  style rather than reformatting whole files.

## 7. Important Notes & Gotchas

- **Database location:** `~/.ledger/ledger.db`, auto-created and seeded with
  sample data (3 accounts, 8 categories, 20 transactions, 5 budgets) when
  empty. Delete `~/.ledger` to reset. Foreign keys are enabled per-connection
  in `db::init`/`open_in_memory` — keep that `pragma_update` when opening new
  connections.
- **Deletes are asymmetric:** deleting an **account** cascades its
  transactions (`ON DELETE CASCADE`); deleting a **category** re-parents its
  children and nulls `transactions.category_id` (`ON DELETE SET NULL`), so
  history survives (Decision 12).
- **Formatting/linting:** `cargo fmt --check` and `cargo clippy --all-targets`
  both pass clean. Don't mass-reformat unrelated code; fix warnings
  opportunistically in code you're touching.
- **GPUI 0.2.2 vs. docs:** the published crate differs from GPUI `main`
  (DECISIONS.md §1–5): no `gpui_platform`, no accessibility API, `canvas()`
  takes two closures, `FocusHandle::focus(&self, window)` takes one arg.
  Cross-check APIs against `~/.cargo/registry/src/*/gpui-0.2.2/`.
- **Worked-around GPUI bugs** (DECISIONS.md §27–28) — preserve these patterns:
  - Dropdown menus must be wrapped in `deferred()` + `cx.stop_propagation()`
    or clicks leak through to elements painted on top of the menu.
  - Menus close on `on_mouse_up_out`, **not** `on_mouse_down_out` (the latter
    fires before the option's click lands).
  - `debug_bounds` is never cleared between frames: `AgentHarness::has()` is
    reliable for first appearance only; assert open/close via semantic state
    (`form_state()`, `import_state()`), not selector absence.
  - The test platform's `prompt_for_paths` is `unimplemented!()` — tests call
    `begin_analysis` directly instead of simulating the file dialog.
- **Naming collision:** the cmd-N action `NewTransaction` (declared in
  main.rs) is imported in app.rs as `NewTransactionAction` to avoid clashing
  with the `models::NewTransaction` struct (Decision 22).
- **Net-worth history is approximate** (Decision 23): end-of-month balances
  are walked backwards from the current balance, treating "now" as
  month-end.
- **Build noise:** `block v0.1.6` and `proc-macro-error2 v2.0.1` (transitive
  deps) emit future-incompatibility warnings — harmless, not ours to fix.
- **No WASM target** despite the `#![cfg_attr(target_family = "wasm",
  no_main)]` hook in main.rs (Decision 16).
