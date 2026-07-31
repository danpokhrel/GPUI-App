> **GPUI 0.2.2 (crates.io) reference — field-verified against the published crate.**
>
> This document describes the **`gpui` 0.2.2 crate published on crates.io** —
> the version this project depends on. Every API, feature flag, example, and
> dependency listed below was checked against the actual crate source at
> `~/.cargo/registry/src/*/gpui-0.2.2/`. Where Zed's `main` branch diverges
> from the published 0.2.2 crate, the 0.2.2 behavior is authoritative here and
> the `main`-branch-only variant is noted only as context (marked
> **[main-branch only]**) or omitted.
>
> The single most important `main` vs. 0.2.2 divergence: **there is no
> `gpui_platform` crate on crates.io, no accessibility (`accesskit`) API, no
> `text!` macro, and no `Role`/`AccessibleAction`/`a11y_*` methods** in the
> published crate. See the *Accessibility* and *Setup* sections.
>
> If you need behavior beyond this document, the ground truth is the published
> crate source (`~/.cargo/registry/src/*/gpui-0.2.2/`) and
> [docs.rs/gpui/0.2.2](https://docs.rs/gpui/0.2.2/gpui/). The Zed `main` branch
> (`github.com/zed-industries/zed`) is *ahead* of this crate and is **not** a
> reliable reference for the APIs below.

---

# GPUI — Rust GUI Framework Reference

**GPUI** (`gpui` on crates.io, v0.2.2, Apache-2.0) is a hybrid immediate/retained-mode, GPU-accelerated UI framework for Rust. It is the rendering foundation of the [Zed code editor](https://github.com/zed-industries/zed). It combines retained application state with a declarative, immediate-style rendering API and a Tailwind-inspired styling system.

## Setup

**[0.2.2-verified]** The published crates.io release is a **single crate**.
**There is no `gpui_platform` crate on crates.io** (nor `gpui_web`) — those
exist only in the zed monorepo. The published `gpui` crate bundles the
platform layer, including `gpui::Application`:

```toml
[dependencies]
gpui = "0.2"
# For GUI tests (adds the headless test platform; additive features only
# affect test builds):
[dev-dependencies]
gpui = { version = "0.2", features = ["test-support"] }
```

Platform-specific feature selection (features of the **`gpui`** crate itself;
default = `["font-kit", "wayland", "x11", "windows-manifest"]` — `font-kit` is
an implicit feature from the optional `zed-font-kit` dep, not a `[features]`
key; see *Feature Flags* for the full list):

| Platform | `gpui` features | Notes |
|---|---|---|
| macOS | `[]` (none required; `font-kit` on via `default`) | Metal rendering; `font-kit` (`zed-font-kit`) active by default |
| Linux/FreeBSD | `["wayland"]`, `["x11"]`, or both (default = both) | Blade (Vulkan) rendering; each pulls in `font-kit`, `cosmic-text`, `xkbcommon` |
| Windows | `[]` (none required) | Win32 windowing; DirectWrite text; `windows-manifest` on by default |
| Web (WASM) | **not supported on crates.io** — `gpui_web` is monorepo-only and not published; there is no crates.io WASM path for 0.2.2 |

Linux system dependencies (Ubuntu/Debian):
```sh
sudo apt install libxkbcommon-dev libx11-dev libwayland-dev libxcb1-dev libxrandr-dev libxi-dev libgl1-mesa-dev
```

macOS: install Xcode + command line tools (`xcode-select --install`).
**[0.2.2-verified]** On Xcode 26+ the Metal shader compiler is a *separate
downloadable component*; if GPUI's build script fails with `cannot execute
tool 'metal' due to missing Metal Toolchain`, run:

```sh
xcodebuild -runFirstLaunch
xcodebuild -downloadComponent MetalToolchain
```

---

## Architecture: Registers & Contexts

GPUI operates at three abstraction levels ("registers"):

### Register 1 — Entities (State Management)
- `Entity<T>`: reference-counted smart pointer to app-owned state. Similar to `Rc<T>` but access requires a context.
- Created via `cx.new(|cx| ...)` on any context implementing `AppContext`.
- The `App` owns all entity state; `Entity<T>` handles are inert identifiers without a context.
- Used for any application state that communicates between parts of the app.

### Register 2 — Views (Declarative UI)
- A **view** is an `Entity<T>` where `T: Render`.
- GPUI calls `render()` on the root view each frame to build an element tree.
- Styled via Tailwind-inspired utility methods on `div()`.
- Views are the primary way to build UI in GPUI.

### Register 3 — Elements (Low-Level Imperative)
- `Element` trait gives total control over layout and painting.
- Implement `request_layout()` → `prepaint()` → `paint()`.
- Used for custom layout algorithms, virtualized lists, code editors, custom drawing.
- Most apps use `div()` and built-in elements instead of implementing `Element` directly.

### Context Types

| Context | Scope | Key Methods |
|---|---|---|
| `App` | Application-wide | `new()`, `open_window()`, `activate()`, `quit()`, `bind_keys()`, `on_action()` |
| `Context<T>` | Per-entity | `notify()`, `observe()`, `subscribe()`, `emit()`, `spawn()`, `listener()`, `focus_handle()` |
| `Window` | Per-window | `use_state()`, `show_character_palette()`, `play_system_bell()`, rendering ops |
| `TestAppContext` | Testing (no window) | `new()`, `update()`, `read_with()`, `add_window_view()` |
| `VisualTestContext` | Testing (with window) | `simulate_click()`, `simulate_input()`, `simulate_keystrokes()`, `debug_bounds()`, `run_until_parked()` |

**[0.2.2-verified]** Two context facts that matter constantly in practice:

- `Context<'_, T>` implements `Deref<Target = App>` (and `DerefMut`), so every
  `App` method — `prompt_for_paths()`, `read_from_clipboard()`,
  `bind_keys()`, etc. — is callable on any `Context<T>`.
- `Context::entity()` returns the `Entity<T>` handle for the current view —
  the idiomatic way to capture "self" in event closures inside `render()`
  (e.g. `let this = cx.entity();` then `this.update(cx, ...)` inside
  `on_click`).

The `AppContext` trait allows different contexts to be used interchangeably for entity creation:
```rust
pub trait AppContext {
    fn new<T: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T>;
    fn reserve_entity<T: 'static>(&mut self) -> Reservation<T>;
    fn insert_entity<T: 'static>(&mut self, reservation: Reservation<T>, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T>;
    fn update_entity<T, R>(&mut self, handle: &Entity<T>, update: impl FnOnce(&mut T, &mut Context<T>) -> R) -> R where T: 'static;
    fn as_mut<'a, T>(&'a mut self, handle: &Entity<T>) -> GpuiBorrow<'a, T> where T: 'static;
}
```

---

## Entities & State Management

### Creating and Updating Entities

```rust
struct Counter { count: usize }

// Create entity — ownership transferred to App
let counter: Entity<Counter> = cx.new(|_cx| Counter { count: 0 });

// Read state (immutable)
let val = counter.read(cx).count;

// Update state (mutable) + notify observers
counter.update(cx, |counter, cx| {
    counter.count += 1;
    cx.notify();
});
```

Key methods on `Entity<T>`:
- `read(&self, cx: &App) -> &T` — immutable borrow
- `read_with(cx, |t, cx| ...) -> R` — read with closure (works in `TestAppContext` too)
- `update(cx, |t: &mut T, cx: &mut Context<T>| ...) -> R` — mutable access + context
- `clone()` — increments refcount (cheap)
- `downgrade() -> WeakEntity<T>` — weak handle

### observe / notify — React to State Changes

```rust
// Observer entity reacts to changes in another entity
let second = cx.new(|cx: &mut Context<Counter>| {
    cx.observe(&first, |second: &mut Counter, first: Entity<Counter>, cx| {
        second.count = first.read(cx).count * 2;
    }).detach();
    Counter { count: 0 }
});
```

- `cx.observe(&entity, callback)` returns a `Subscription`.
- `.detach()` keeps subscription alive for entity's lifetime; dropping cancels it.
- `cx.notify()` triggers all observers; call after mutating state.

### subscribe / emit / EventEmitter — Typed Events

```rust
// 1. Define event type
struct CounterChangeEvent { increment: usize }

// 2. Implement EventEmitter for your entity
impl EventEmitter<CounterChangeEvent> for Counter {}

// 3. Subscribe (in observer)
cx.subscribe(&first, |second: &mut Counter, _first: Entity<Counter>, event, _cx| {
    second.count += event.increment * 2;
}).detach();

// 4. Emit (in emitter)
first.update(cx, |first, cx| {
    first.count += 2;
    cx.emit(CounterChangeEvent { increment: 2 });
});
```

Also: `cx.subscribe_self(callback)` — subscribe to events emitted by the entity itself.

### Subscription Lifecycle

`Subscription` is the handle returned by `observe()` and `subscribe()`. Dropping it cancels the subscription. `.detach()` keeps it alive. Can be stored in a struct field for manual cancellation:
```rust
struct MyView { _subscription: Subscription }
```

---

## Rendering

### Render Trait (Views)

```rust
pub trait Render: 'static {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}
```

Called at the start of each frame (or when entity is notified). Returns an element tree.

### RenderOnce Trait (Stateless Components)

For reusable, stateless UI components — no entity backing, no `Context`:

```rust
#[derive(IntoElement)]
struct CursorReadout { editor: Entity<Editor> }

impl gpui::RenderOnce for CursorReadout {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div().text_sm().child(format!("cursor @ {}", self.editor.read(cx).cursor))
    }
}
```

- `#[derive(IntoElement)]` generates `impl IntoElement`.
- `RenderOnce` takes `self` by value (consumed on render).
- Use `App` context (not `Context<T>`) since there's no backing entity.
- Can be embedded as a child: `.child(CursorReadout::new(editor))`

### Element Trait (Custom Low-Level Elements)

```rust
pub trait Element: 'static + IntoElement {
    type RequestLayoutState: 'static;
    type PrepaintState: 'static;

    fn id(&self) -> Option<ElementId>;
    fn source_location(&self) -> Option<&'static panic::Location<'static>>;
    fn request_layout(&mut self, id, inspector_id, window, cx) -> (LayoutId, Self::RequestLayoutState);
    fn prepaint(&mut self, id, inspector_id, bounds, request_layout_state, window, cx) -> Self::PrepaintState;
    fn paint(&mut self, id, inspector_id, bounds, request_layout_state, prepaint_state, window, cx);
    fn into_any(self) -> AnyElement;  // default impl exists
}
```

Lifecycle: `request_layout` → `prepaint` → `paint`. State flows through associated types. Use only when you need manual control over layout/painting (e.g., custom layout algorithms, code editors, efficient virtualized lists).

> **[0.2.2-verified]** The published 0.2.2 `Element` trait has **no accessibility
> methods** — there is no `a11y_role`, no `a11y_synthetic_children`, no
> `accesskit::Role`. Those exist only on Zed's `main` branch (see
> *Accessibility*). The method set above is the complete trait.

### IntoElement Trait

```rust
pub trait IntoElement: Sized {
    type Element: Element;
    fn into_element(self) -> Self::Element;
}
```

Implemented for strings, `Entity<T>` (where `T: Render`), `AnyView`, and all elements. Allows `.child(...)` to accept diverse types.

---

## div() & Built-in Elements

### div() — Primary Container Element

Combines `Interactivity` (event handling) and `StyleRefinement` (Tailwind-like styling). Analogous to HTML `<div>`.

```rust
div()
    .id("my-div")           // ID enables stateful events, focus, drag/drop
    .flex()                 // display: flex
    .flex_col()             // flex-direction: column
    .size_full()            // width/height: 100%
    .bg(rgb(0x1e1e2e))     // background color
    .text_color(white())    // text color
    .child("Hello")         // add child element
    .children(items)        // add multiple children from iterator
    .on_click(|event, window, cx| { /* ... */ })
```

### Built-in Elements

| Element | Constructor | Purpose |
|---|---|---|
| `div()` | `div()` | Container: flexbox/grid layout, styling, events |
| `img()` | `img()` | Image rendering (local/remote) |
| `svg()` | `svg()` | SVG rendering |
| `text!()` | **[main-branch only]** — no `text!` macro exists in 0.2.2; use `div().child("...")` / `div().child(String)` / `.child(SharedString)` for text |
| `list()` | `list(state, render_fn)` | Virtualized list (variable-height items) |
| `uniform_list()` | `uniform_list(id, item_count, render_range_fn)` | Virtualized list (uniform-height items; range-based in 0.2.2) |
| `canvas()` | `canvas(prepaint_fn, paint_fn)` | Custom drawing surface — **[0.2.2-verified]** takes *two* closures: `prepaint(bounds, window, cx) -> T` produces state, `paint(bounds, state, window, cx)` consumes it |
| `anchored()` | `anchored()` | Anchored positioning (tooltips, popovers) |
| `deferred()` | `deferred(child)` | Paints the child *after all its ancestors* — the z-order escape hatch for popovers/menus |
| `surface()` | `surface()` | Platform surface embedding |

### ParentElement Trait

Methods for adding children:
- `.child(element)` — add single child (implements `IntoElement`)
- `.children(iterable)` — add multiple children from an iterator
- `.children_static(iterable)` — optimized for static-sized iterables

### AnyView / AnyElement — Type Erasure

```rust
// AnyView: type-erased view, can be embedded like any view
let any_view: AnyView = my_entity.into();
div().child(any_view.cached(style))  // cached rendering

// AnyElement: type-erased element
element.into_any()  // convert to AnyElement
```

---

## Styling API Reference

All styling methods are on the `Styled` trait, implemented for `div()` and other elements. Methods return `Self` for chaining. Inspired by Tailwind CSS utility classes.

### Display

| Method | CSS Equivalent |
|---|---|
| `.flex()` | `display: flex` |
| `.grid()` | `display: grid` |
| `.block()` | `display: block` |
| `.hidden()` | `display: none` |

### Flexbox

| Method | CSS Equivalent |
|---|---|
| `.flex_col()` | `flex-direction: column` |
| `.flex_row()` | `flex-direction: row` |
| `.flex_wrap()` | `flex-wrap: wrap` |
| `.flex_1()` | `flex: 1` |
| `.flex_shrink_0()` | `flex-shrink: 0` |
| `.justify_center()` | `justify-content: center` |
| `.justify_start()` | `justify-content: flex-start` |
| `.justify_end()` | `justify-content: flex-end` |
| `.justify_between()` | `justify-content: space-between` |
| `.justify_around()` | `justify-content: space-around` |
| `.items_center()` | `align-items: center` |
| `.items_start()` | `align-items: flex-start` |
| `.items_end()` | `align-items: flex-end` |
| `.gap_2()` | `gap: 0.5rem` |
| `.gap_3()` | `gap: 0.75rem` |
| `.gap_4()` | `gap: 1rem` |
| `.gap_5()` | `gap: 1.25rem` |

### Sizing

| Method | Effect |
|---|---|
| `.size_full()` | width: 100%; height: 100% |
| `.size_8()` | width/height: 2rem (32px) |
| `.size(px(w), px(h))` | explicit pixel size |
| `.w_full()` | width: 100% |
| `.w_128()` | width: 32rem |
| `.h_full()` | height: 100% |
| `.h(px(150.))` | explicit pixel height |
| `.min_h_0()` | min-height: 0 (flexbox fix) |
| `.min_w_0()` | min-width: 0 (flexbox fix) |
| `.max_w_full()` | max-width: 100% |

### Colors (Background, Text, Border)

```rust
div()
    .bg(rgb(0x505050))              // background: hex RGB
    .bg(hsla(0.0, 0.0, 0.5, 1.0))  // background: HSLA
    .bg(gpui::white())              // built-in color constants
    .bg(gpui::black().opacity(0.5))// with opacity
    .text_color(rgb(0xffffff))
    .text_color(gpui::red())
    .border_color(rgb(0x0000ff))
```

Built-in color functions: `gpui::white()`, `gpui::black()`, `gpui::red()`, `gpui::green()`, `gpui::blue()`, `gpui::yellow()`, `gpui::hsla(h, s, l, a)`.

Color types: `Hsla`, `Rgba` (via `rgb()`), `rgba(r, g, b, a)`.

### Borders

| Method | Effect |
|---|---|
| `.border_1()` | border-width: 1px |
| `.border_2()` | border-width: 2px |
| `.border_3()` | border-width: 3px |
| `.border_t_1()` | border-top-width: 1px |
| `.border_b_1()` | border-bottom-width: 1px |
| `.border_dashed()` | border-style: dashed |
| `.border_color(c)` | border-color |
| `.rounded_md()` | border-radius: medium |
| `.rounded_sm()` | border-radius: small |
| `.rounded_full()` | border-radius: fully round |

### Padding & Margin

| Method | Effect |
|---|---|
| `.p_4()` | padding: 1rem (all sides) |
| `.p_2()` | padding: 0.5rem |
| `.px_3()` | padding-left/right: 0.75rem |
| `.py_2()` | padding-top/bottom: 0.5rem |
| `.pl(n)` / `.pr(n)` / `.pt(n)` / `.pb(n)` | individual sides |
| `.m_4()` | margin: 1rem |
| `.mx_3()` | margin-left/right: 0.75rem |
| `.my_2()` | margin-top/bottom: 0.5rem |

Numeric scale: `_1` = 0.25rem, `_2` = 0.5rem, `_3` = 0.75rem, `_4` = 1rem, `_5` = 1.25rem, `_8` = 2rem, `_10` = 2.5rem, `_16` = 4rem, `_32` = 8rem, `_128` = 32rem.

### Text Styling

| Method | Effect |
|---|---|
| `.text_xl()` | font-size: extra-large |
| `.text_lg()` | font-size: large |
| `.text_sm()` | font-size: small |
| `.text_3xl()` | font-size: 3xl |
| `.text_center()` | text-align: center |
| `.text_left()` | text-align: left |
| `.text_right()` | text-align: right |
| `.truncate()` | overflow: hidden + nowrap + ellipsis |
| `.text_ellipsis()` | text-overflow: ellipsis |
| `.text_ellipsis_start()` | ellipsis at start (for file paths) |
| `.text_ellipsis_middle()` | ellipsis in middle (for filenames) |
| `.whitespace_nowrap()` | white-space: nowrap |
| `.whitespace_normal()` | white-space: normal |
| `.line_clamp(n)` | clamp to N lines |

### Overflow & Position

| Method | Effect |
|---|---|
| `.overflow_hidden()` | overflow: hidden |
| `.overflow_y_scroll()` | overflow-y: scroll |
| `.overflow_x_scroll()` | overflow-x: scroll |
| `.overflow_scroll()` | overflow: scroll (both) |
| `.relative()` | position: relative |
| `.absolute()` | position: absolute |
| `.top(px(n))` | top offset |
| `.left(px(n))` | left offset |
| `.right(px(n))` | right offset |
| `.bottom(px(n))` | bottom offset |

### Shadows, Opacity, Cursor

| Method | Effect |
|---|---|
| `.shadow_lg()` | box-shadow: large |
| `.shadow_md()` | box-shadow: medium |
| `.shadow_sm()` | box-shadow: small |
| `.opacity(0.5)` | opacity: 0.5 |
| `.cursor_pointer()` | cursor: pointer |
| `.cursor_move()` | cursor: move |
| `.scrollbar_width(px(12.))` | scrollbar gutter width |

### Conditional Styling

```rust
// when_some — apply styling only when Option is Some
div()
    .when_some(self.active_color, |this, color| this.bg(color))

// when — apply styling only when bool is true
div()
    .when(self.is_active, |this| this.bg(green()))

// hover — apply styling on hover state
div()
    .hover(|style| style.bg(rgb(0x45475a)))
```

### Grid Layout

**[0.2.2-verified]** In the published 0.2.2 crate, `grid_cols` / `grid_rows` take
a **`u16` column/row count** — *not* a `Vec` of `fr()` track definitions (there
is **no `gpui::fr` function** in 0.2.2; track sizing is handled internally by
Taffy). Use `col_start` / `row_start` / `col_end` / `row_end` for item placement.

```rust
div()
    .grid()
    .grid_cols(2u16)   // two equal columns
    .grid_rows(2u16)   // two rows
    .gap_2()
    .child(div().id("a").col_start(1).row_start(1))
    .child(div().id("b").col_start(2).row_start(1))
```

The `grid_layout` example in the crate demonstrates the full placement API.

---

## Event Handling

### Event Dispatch Phases

Events have two phases:
1. **Capture** (top-down, parent to child) — use `capture_*` methods
2. **Bubble** (bottom-up, child to parent) — use default `on_*` methods

**[0.2.2-verified]** What actually happens under the hood (verified in
`window.rs::dispatch_mouse_event`) — this matters enormously for overlapping
elements:

- Every painted element registers its mouse listeners on the frame **in paint
  order**. A mouse event is offered to **every listener whose hitbox contains
  the cursor** — *not* just the topmost element.
- Capture phase iterates **back-to-front** (paint order); bubble phase
  iterates **front-to-back** (reverse paint order).
- If two elements' hitboxes overlap at the click point, **both handlers
  fire** (the frontmost first during bubble) unless one calls
  `cx.stop_propagation()`. A classic symptom: clicking a dropdown menu option
  *also* activates the button/toggle rendered beneath the menu.
- Elements painted later sit on top. Absolutely-positioned children keep the
  z-band of their parent, so a dropdown menu painted mid-tree is *below*
  later siblings — wrap floating layers in `deferred()` (see "Popovers,
  Dropdowns & Overlays") to paint them after all ancestors.

### Mouse Events

```rust
div()
    .id("my-element")  // ID required for stateful events
    .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| { })
    .on_mouse_up(MouseButton::Left, |event: &MouseUpEvent, window, cx| { })
    .on_mouse_move(|event: &MouseMoveEvent, window, cx| { })
    .on_click(|event: &ClickEvent, window, cx| { })
    .on_scroll_wheel(|event: &ScrollWheelEvent, window, cx| { })
    // Capture phase variants:
    .capture_mouse_down(MouseButton::Left, |event, window, cx| { })
    .capture_any_mouse_down(|event, window, cx| { })
    .on_any_mouse_down(|event, window, cx| { })
    // "Outside" variants (fire when the cursor is NOT in this element's hitbox):
    .on_mouse_down_out(|event, window, cx| { })                    // no button arg!
    .on_mouse_up_out(MouseButton::Left, |event, window, cx| { })   // takes a button arg
```

**[0.2.2-verified]** The scroll handler is **`on_scroll_wheel`**, not
`on_scroll`. `ScrollWheelEvent` is the event type.

**[0.2.2-verified]** `on_mouse_down_out` / `on_mouse_up_out` are
*capture-phase* handlers that fire when the click is **outside the element's
own hitbox** (`!hitbox.contains(mouse_position)`). Note the asymmetric
signatures: `on_mouse_down_out(listener)` takes no `MouseButton`, while
`on_mouse_up_out(MouseButton, listener)` takes one. For dismissal of
popovers, prefer `on_mouse_up_out`: `on_mouse_down_out` fires during the
capture phase of the *same* click that selects a menu option (the option is
outside the container's hitbox), closing the menu before the option's
`on_click` can land; `on_mouse_up_out` runs in the same dispatch as the
option's click, which still completes.

Event structs contain: `position: Point<Pixels>`, `modifiers: Modifiers`, `button: MouseButton`, `click_count: usize` (for mouse events). Use `hitbox.is_hovered(window)` in imperative API to check if element is hovered.

### Keyboard Events & Actions

GPUI uses an Action system for keyboard shortcuts. Actions are user-defined structs generated by the `actions!` macro.

```rust
// 1. Define actions
actions!(counter, [Increment, Decrement, Quit]);

// 2. Bind keystrokes to actions (in App setup)
cx.bind_keys([
    KeyBinding::new("up", Increment, Some("Counter")),
    KeyBinding::new("down", Decrement, Some("Counter")),
    KeyBinding::new("cmd-q", Quit, None),
]);

// 3. Register global action handler
cx.on_action(|_: &Quit, cx| cx.quit());

// 4. Handle actions on a view (in render)
div()
    .id("counter")
    .key_context("Counter")  // enables context-specific key bindings
    .on_action(cx.listener(Self::increment))
    .on_action(cx.listener(Self::decrement))

// 5. Action handler method signature
impl Counter {
    fn increment(&mut self, _: &Increment, _window: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
    }
}
```

`cx.listener(method_ref)` creates a closure that provides `&mut self`, the event/action, `&mut Window`, and `&mut Context<Self>`. This is the standard way to wire event handlers to view methods.

**[0.2.2-verified] `on_action` closure arity.** There are two distinct
signatures, and mixing them up is a common compile error:
- On a `div()` (the `InteractiveElement`/`Stateful<Div>` fluent API), `on_action`
  takes a **3-argument** closure: `Fn(&A, &mut Window, &mut App)`. Use this inside
  `RenderOnce` components or when wiring a `div` directly (e.g. the modal panel
  in this project: `.on_action(move |_: &Dismiss, _window, cx| ...)`).
- `cx.listener(Self::method)` produces the **4-argument** form
  (`&mut self`, `&A`, `&mut Window`, `&mut Context<Self>`) expected by view-method
  handlers — that's what the `div().on_action(cx.listener(Self::increment))`
  pattern above uses.

A `Div` built inside `RenderOnce` has no `&mut self`, so it must use the 3-arg
`(&A, &mut Window, &mut App)` form, not `cx.listener`.

### Focus System

```rust
struct Counter {
    focus_handle: FocusHandle,
}

// Create focus handle in constructor
impl Counter {
    fn new(cx: &mut Context<Self>) -> Self {
        Self { focus_handle: cx.focus_handle(), }
    }
}

// Implement Focusable trait
impl Focusable for Counter {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

// Track focus in render
div()
    .id("counter")
    .track_focus(&self.focus_handle)

// Programmatically focus — NOTE: one argument in 0.2.2 (no cx) [0.2.2-verified]
counter.focus_handle(cx).focus(window);
```

### Drag and Drop

Typed drag state — the drag payload type is specified at both source and target:

```rust
#[derive(Clone, Copy)]
struct DragInfo { ix: usize, color: Hsla, position: Point<Pixels> }

// Implement Render for drag info (shows drag preview)
impl Render for DragInfo { /* ... */ }

// Draggable element
div()
    .id(("item", ix))  // unique ID
    .on_drag(DragInfo::new(ix, color), |info: &DragInfo, position, _, cx| {
        cx.new(|_| info.position(position))  // create drag preview view
    })

// Drop target
div()
    .id("drop-target")
    .on_drop(cx.listener(|this, info: &DragInfo, _, _| {
        this.drop_on = Some(*info);
    }))

// Drag move (for visual feedback on drag-over)
div()
    .on_drag_move(|event: &DragMoveEvent<DragInfo>, window, cx| {
        let info = event.drag(cx);
        let bounds = event.bounds;
    })
```

### Touch and Pointer Events

**[0.2.2-verified]** The published 0.2.2 crate does **not** expose
`on_mouse_pressure`, `capture_mouse_pressure`, or `on_touch` as public element
handlers — those are `main`-branch only. The types `TouchPhase` (enum:
`Started`, `Moved`, `Ended`, `Cancelled`) and a `touch_phase` field exist on
platform events, but there is no fluently-chainable touch/pressure handler on
`div()` in 0.2.2. Pointer pressure and raw touch are consumed internally by the
platform backends (macOS, Wayland, X11, Windows) and surfaced as ordinary
mouse events. For scroll/pointer needs in 0.2.2, use `on_scroll_wheel` and the
mouse handlers above. (The `mouse_pressure` example listed in some Zed repo
catalogs is **not present** in the published 0.2.2 tarball.)

### Tooltips

```rust
div()
    .id("hoverable-element")
    .tooltip(|window, cx| {
        // Return a view that renders the tooltip content
        cx.new(|_| TooltipView { text: "Help text".into() })
    })
```

Default show delay: 500ms. Hide delay for hoverable tooltips: 500ms.

---

## Async Tasks

GPUI includes an async executor integrated with the platform event loop.

```rust
impl Counter {
    fn load(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            // `this` is a weak entity handle (safe across await points)
            // `cx` is an async context
            this.update(cx, |counter, _| {
                counter.count = 100;
            }).ok();  // returns Result, .ok() discards error if entity dropped
        })
    }

    fn reload(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            this.update(cx, |counter, _| {
                counter.count += 50;
            }).ok();
        }).detach();  // fire-and-forget
    }
}
```

Key details:
- `cx.spawn(async move |this, cx| { ... })` — `this` is `WeakEntity<T>`, `cx` is async context.
- Returns `Task<T>` — can be `.detach()`ed for fire-and-forget, or stored/awaited.
- `this.update(cx, |t, cx| ...)` — safe entity access; returns `Result` (Err if entity was dropped).
- `.ok()` commonly used to discard the error case.

---

## Testing

GPUI provides a dedicated testing framework. Requires `test-support` feature on `gpui`.

### Basic Test (No Window)

```rust
#[gpui::test]
fn basic_testing(cx: &mut TestAppContext) {
    let counter = cx.new(|cx| Counter::new(cx));

    counter.update(cx, |counter, _| {
        counter.count = 42;
    });

    // TestAppContext doesn't support read(cx) — use read_with
    let updated = counter.read_with(cx, |counter, _| counter.count);
    assert_eq!(updated, 42);
}
```

### Window-Based Test — **[0.2.2-verified, corrected]**

The original example here used `VisualTestContext::from(cx)`, `cx.open_window(...)`,
and `window.simulate_click("increment", ...)` — **none of those exist in 0.2.2**.
The real API is:

```rust
#[gpui::test]
fn window_test(cx: &mut TestAppContext) {
    // add_window_view returns the root view entity + a VisualTestContext.
    let (view, cx) = cx.add_window_view(|window, cx| {
        let view = Counter::new(cx);
        view.focus_handle(cx).focus(window); // one arg in 0.2.2
        view
    });
    cx.run_until_parked();  // pump async executor

    // Window is redrawn after every update* call
    view.update(cx, |view, _window, cx| {
        view.count = 10;
        cx.notify();
    });

    // Clicks are by POSITION, not by element id. Instrument the app with
    // .debug_selector(...) (a no-op outside test builds), then look the
    // element up and click its center:
    let bounds = cx.debug_bounds("increment").expect("button not rendered");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}
```

Marking elements for tests (compiles to a no-op in non-test builds):

```rust
div().id("increment").debug_selector(|| "increment".to_string())
```

### VisualTestContext API — **[0.2.2-verified]**

| Method | Purpose |
|---|---|
| `cx.add_window_view(f)` | Create window + root view; returns `(Entity<V>, &mut VisualTestContext)` |
| `cx.add_window(f)` / `cx.add_empty_window()` | Variants returning `WindowHandle<V>` / plain context |
| `update(|window, cx| ...)` | Run a closure with `&mut Window` + `&mut App` |
| `run_until_parked()` | Flush the async executor (all spawned tasks) |
| `simulate_click(point, modifiers)` | Mouse down+up at a **position** (not by id!) |
| `simulate_mouse_move/down/up(point, ...)` | Individual mouse events |
| `simulate_keystrokes("cmd-p escape")` | Space-separated keystroke sequence through full key dispatch |
| `simulate_input("hello")` | Type text (per-char keystrokes) into the focused input handler |
| `dispatch_action(action)` | Dispatch an action to the focused node |
| `debug_bounds(selector) -> Option<Bounds<Pixels>>` | Bounds of an element tagged with `.debug_selector(...)` |
| `simulate_resize(size)` | Resize the test window |
| `window_title()` | Read the window title |

### Key Testing Rules

| Rule | Detail |
|---|---|
| `TestAppContext` | Logic-only tests; no window. Use `read_with(cx, ...)` not `read(cx)`. |
| `VisualTestContext` | Window tests; extends `TestAppContext`. Window redraws after each `update*`. |
| `#[gpui::test]` | Macro for test functions; takes `&mut TestAppContext` as argument. |
| Sync side effects | Run immediately after `update*` completes (before function returns). |
| Async operations | Use `cx.run_until_parked()` to flush pending tasks. |
| Simulated input | `simulate_click(point, modifiers)`, `simulate_keystrokes("...")`, `simulate_input("...")` |
| Element lookup | Instrument with `.debug_selector(...)`; query with `debug_bounds(selector)` |

### Testing Caveats — **[0.2.2-verified]**

- **Stale `debug_bounds`**: `Frame::clear()` never clears the debug-bounds
  map, so `debug_bounds(selector)` returns stale bounds for elements that
  have *disappeared*. Presence is reliable on first appearance; absence is
  not reliable. Assert open/close state via view state instead.
- **The Open File dialog cannot be simulated**: the test platform's
  `prompt_for_paths` is `unimplemented!()` (panics). The *Save* dialog is
  simulatable via `TestAppContext::simulate_new_path_selection(...)`.
- Enable with a dev-dependency (additive features affect test builds only):
  `[dev-dependencies] gpui = { version = "0.2", features = ["test-support"] }`

---

## Accessibility

> ⚠️ **[0.2.2-verified]** **None of this section applies to the published
> `gpui` 0.2.2 crate on crates.io.** There is **no `accesskit` dependency**, no
> `Role`, no `.role(...)` method, no `AccessibleAction` / `on_a11y_action`,
> no `a11y_role` / `a11y_synthetic_children`, and **no `text!` macro** (use
> `div().child("...")` for text). This accessibility model exists only on
> GPUI's `main` branch. **For 0.2.2, the only affordances available are:**
> unique `.id(...)` on every interactive element, focus tracking via
> `Focusable` + `track_focus`, and keyboard shortcuts via the Actions system.
>
> The text below is **archived `main`-branch reference** kept only for context
> if you ever track `main`. Do not use any of it against the 0.2.2 crate — it
> will not compile.

<details>
<summary><b>Archived: main-branch accessibility model (does NOT apply to 0.2.2)</b></summary>

GPUI integrates with [AccessKit](https://accesskit.dev/) for screen reader, Braille display, and voice control support.

### Element IDs & GlobalElementId

- Elements with `.id("name")` get a `GlobalElementId` composed of all ancestor IDs.
- Global IDs must be unique per-frame; duplicates cause bugs (nodes silently dropped in release).
- IDs track elements across frames for state persistence and accessibility.

```rust
// Global ID is ["outer-id", "inner-id"]
let inner = div().id("inner-id");
let outer = div().id("outer-id").child(inner);
```

### Roles

Elements need both an ID and a role to appear in the accessibility tree:

```rust
div()
    .id("my-button")
    .role(Role::Button)
    // Role variants: Button, Label, Slider, TextInput, TextRun, Document, etc.
```

### The `text!` Macro ID Footgun

The `text!` macro auto-derives its ID from the **source code location** of the invocation. Multiple `text!` calls in a loop share the same ID, causing accessibility conflicts and silent node dropping in release builds.

```rust
// WRONG — all items share same source location → same ID
todos.into_iter().map(|todo| text!(todo))

// FIX 1 — explicit unique IDs via .with_id()
todos.into_iter().enumerate().map(|(i, todo)| text!(todo).with_id(i))

// FIX 2 — wrapping div with unique ID (global ID includes ancestor IDs)
todos.into_iter().enumerate().map(|(i, todo)| div().id(i).child(text!(todo)))

// FIX 3 — use the id= syntax in the macro
todos.into_iter().enumerate().map(|(i, todo)| text!(id = i, todo))
```

Also: `Text::new_inaccessible()` creates text with no ID (for when parent sets an a11y label).

### Accessible Actions

Assistive technology can dispatch actions to specific nodes. These are separate from GPUI's `Action` system — they use `accesskit::Action` (re-exported as `AccessibleAction`):

```rust
div()
    .id("my-slider")
    .role(Role::Slider)
    .on_a11y_action(AccessibleAction::Increment, |_, _, cx| {
        position += 1;
        cx.notify();
    })
```

`.on_click()` automatically registers an `AccessibleAction::Click` handler.

### Synthetic Children

Custom `Element` implementations can inject accessibility nodes that don't correspond to real GPUI elements (e.g., text runs in a code editor):

```rust
impl Element for MyCustomTextField {
    fn a11y_role(&self) -> Option<Role> { Some(Role::TextInput) }

    fn a11y_synthetic_children(&mut self, _prepaint: &mut Self::PrepaintState, builder: &mut A11ySubtreeBuilder) {
        let mut run = accesskit::Node::new(Role::TextRun);
        run.set_value(self.text.clone());
        let run_id = builder.synthetic_node_id(0);
        builder.push_child(run_id, run);
    }
}
```

</details>

---

## Platform Support & Feature Flags

### Platform Matrix

| Platform | Windowing | Rendering | Text | `gpui` features [0.2.2-verified] |
|---|---|---|---|---|
| macOS | AppKit | Metal (or Blade via `macos-blade`) | Core Text | **none required** (`font-kit` is on via `default`; it is an implicit feature from the optional `zed-font-kit` dep, not a `[features]` key) |
| Linux/FreeBSD | Wayland and/or X11 | Blade (Vulkan) | cosmic-text | `wayland`, `x11`, or both (each pulls in `font-kit`, `cosmic-text`, etc.) |
| Windows | Win32 | Blade (DirectX 12) | DirectWrite | `[]` (none required; `windows-manifest` on by default) |
| Web (WASM) | — | — | — | **not supported on crates.io** — `gpui_web` is monorepo-only and not published; no `gpui_platform` crate |

### Feature Flags (`gpui` crate)

**[0.2.2-verified]** These are the `[features]` declared by the published
`gpui-0.2.2` `Cargo.toml` (plus `font-kit`, which is an *implicit* feature from
the optional `zed-font-kit` dependency — see the note below). Features listed in
some Zed repo catalogs that do **not** exist in 0.2.2 are omitted (notably
`bench`, `profiler`, and `input-latency-histogram` are **absent**).

| Feature | Effect |
|---|---|
| `default` | Enables: `font-kit`, `wayland`, `x11`, `windows-manifest` |
| `font-kit` | Implicit feature (from the optional `zed-font-kit` dep). On by default; always active on macOS, and also pulled in by `wayland`/`x11` on Linux. Glyph rasterization |
| `wayland` | Wayland windowing backend (Linux); pulls in `font-kit`, `cosmic-text`, `blade-graphics`, `xkbcommon`, etc. |
| `x11` | X11 windowing backend (Linux); pulls in the same set plus `x11rb`, `xim`, `x11-clipboard` |
| `windows-manifest` | Embed a Windows application manifest (on by default) |
| `test-support` | Testing infra: leak detection, `#[gpui::test]`, `TestAppContext`/`VisualTestContext`; also enables `wayland`+`x11` |
| `inspector` | UI inspector/debugging (debug builds); forwards to `gpui_macros/inspector` |
| `leak-detection` | Backtrace-based leak detection (implied by `test-support`) |
| `screen-capture` | Screen capture via `scap` |
| `macos-blade` | Blade-based rendering on macOS (experimental alternative to Metal) |
| `runtime_shaders` | Runtime shader compilation |

> **`font-kit` is an implicit feature, not a `[features]` key.** There is no
> `font-kit = [...]` line in `[features]`; Cargo exposes the *optional*
> target-specific dependency `zed-font-kit` (declared with `optional = true`
> under `[target.'cfg(target_os = ...')'.dependencies.font-kit]`) as an
> implicit feature of the same name. It appears in `default` and in the
> `wayland`/`x11` feature dep lists, so it is active in any default build.

### Rendering Backends

GPUI uses GPU-accelerated rendering with platform-specific shaders:
- **Metal Shading Language** for Metal (macOS default)
- **HLSL** for DirectX 12 (Windows)
- **WGSL** for WebGPU (Web/Linux via Blade)
- ~900 lines of shader code per backend

---

## Code Patterns

### Application Bootstrap (Desktop) — **[0.2.2-verified, corrected]**

On crates.io there is **no `gpui_platform` crate** and **no `application()` free function**. The entry point is the `Application` struct exported from the `gpui` crate: build it with `Application::new()` (or `Application::headless()` for an offscreen/SSH context), optionally chain `.with_assets(...)` / `.with_http_client(...)`, then call `.run(on_finish_launching)`.

```rust
use gpui::*;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(500.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| MyView { /* ... */ }),
        ).unwrap();
        cx.activate(true);
    });
}
```

**macOS build note.** The Metal shader toolchain is downloaded lazily by Xcode. A first build on a fresh machine fails with a Metal toolchain error until you run, once:

```sh
xcodebuild -runFirstLaunch
xcodebuild -downloadComponent MetalToolchain
```

These commands did not require `sudo` in practice. Without them `cargo build` fails before it reaches your code.

### Application Bootstrap (WASM) — **not supported on crates.io / main-branch only**

The published `gpui` 0.2.2 crate does **not** support a WASM target. There is
no `gpui_platform` crate and no `gpui_web` crate on crates.io, and the crate's
`Cargo.toml` has no `wasm32` target dependencies. The `#![cfg_attr(target_family
= "wasm", no_main)]` hook some apps keep is forward-looking only — `cargo build
--target wasm32-unknown-unknown` will fail at the platform/backend layer.

The pattern below is preserved from Zed's `main` branch and is **illustrative
only**; it does not compile against the published 0.2.2 crate.

```rust
#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(not(target_family = "wasm"))]
fn main() { run_example(); }

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    run_example();
}
```

### Complete Interactive View

```rust
use gpui::*;

actions!(counter, [Increment, Decrement]);

struct Counter {
    count: i32,
    focus_handle: FocusHandle,
}

impl Counter {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            count: 0,
            focus_handle: cx.focus_handle(),
        }
    }

    fn increment(&mut self, _: &Increment, _window: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
    }

    fn decrement(&mut self, _: &Decrement, _window: &mut Window, cx: &mut Context<Self>) {
        self.count -= 1;
        cx.notify();
    }
}

impl Focusable for Counter {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Counter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("counter")
            .key_context("Counter")
            .on_action(cx.listener(Self::increment))
            .on_action(cx.listener(Self::decrement))
            .track_focus(&self.focus_handle)
            .flex().flex_col().gap_4()
            .bg(rgb(0x1e1e2e))
            .size_full()
            .justify_center()
            .items_center()
            .child(
                div()
                    .text_3xl()
                    .text_color(rgb(0xcdd6f4))
                    .child(format!("{}", self.count))
            )
            .child(
                div()
                    .flex().gap_2()
                    .child(
                        div()
                            .id("decrement")
                            .px_4().py_2()
                            .bg(rgb(0x313244))
                            .hover(|s| s.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.decrement(&Decrement, _, cx);
                            }))
                            .child("−")
                    )
                    .child(
                        div()
                            .id("increment")
                            .px_4().py_2()
                            .bg(rgb(0x313244))
                            .hover(|s| s.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.increment(&Increment, _, cx);
                            }))
                            .child("+")
                    )
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("up", Increment, Some("Counter")),
            KeyBinding::new("down", Decrement, Some("Counter")),
        ]);

        let bounds = Bounds::centered(None, size(px(300.), px(200.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let counter = cx.new(|cx| Counter::new(cx));
                counter.focus_handle(cx).focus(window);  // one arg in 0.2.2 [0.2.2-verified]
                counter
            },
        ).unwrap();
    });
}
```

### Animation

```rust
use gpui::{Animation, AnimationExt, Transformation, bounce, ease_in_out, percentage};
use std::time::Duration;

div()
    .id("content")
    .with_animation(
        "image_circle",  // animation name (unique per frame)
        Animation::new(Duration::from_secs(2))
            .repeat()                          // loop forever
            .with_easing(bounce(ease_in_out)), // easing function
        |svg, delta| {  // delta: 0.0 to 1.0 progress
            svg.with_transformation(Transformation::rotate(percentage(delta)))
        },
    )
```

### Virtualized List (Variable Height)

```rust
use gpui::{ListAlignment, ListState, list};

const ITEM_COUNT: usize = 40;

struct MyView {
    list_state: ListState,
}

impl MyView {
    fn new() -> Self {
        Self {
            list_state: ListState::new(ITEM_COUNT, ListAlignment::Top, px(500.)),
        }
    }
}

impl Render for MyView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child(
            list(self.list_state.clone(), |index, _window, _cx| {
                div()
                    .h(px(30.))
                    .w_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .child(format!("Item {index}"))
                    .into_any()  // convert to AnyElement
            })
            .flex_1()
        )
    }
}
```

`ListState` methods: `.measure_all()`, `.scroll_px_offset_for_scrollbar()`, `.max_offset_for_scrollbar()`, `.viewport_bounds()`. `ListAlignment::Top` or `ListAlignment::Bottom`.

### Virtualized List (Uniform Height) — **[0.2.2-verified, corrected]**

There is **no `UniformListState` type** and **no per-item closure** in the published 0.2.2 `uniform_list`. The element is **range-based**: you supply an `ElementId`, a total item count, and a single callback that receives a `Range<usize>` of the currently-visible rows and must return a `Vec<R>` (one element per index in the range). `uniform_list` measures the first item to determine the uniform row height — there is no `px(30.)` argument.

```rust
use gpui::{uniform_list, ElementId};

// id: any Into<ElementId> (e.g. "my-list", or ("my-list", 0u64) for a loop).
// The closure gets the visible Range<usize> and must return one element per row.
uniform_list(
    "my-list",
    ITEM_COUNT,
    |range: std::ops::Range<usize>, _window, _cx| {
        range
            .map(|ix| div().child(format!("Row {ix}")).into_any_element())
            .collect::<Vec<_>>()
    },
)
```

The container must have `overflow-y: scroll` (the element sets this for you) and a fixed/max height, otherwise `uniform_list` renders every item. Useful methods on the returned element: `.with_sizing_behavior(...)`, `.with_horizontal_sizing_behavior(...)`. To drive scrolling from elsewhere, pass an `id` you can re-address (the element keeps its own scroll state keyed by that id).

> **Variable-height alternative.** For rows whose heights differ, use the `list(state, render_fn)` element + `ListState::new(count, ListAlignment::Top, px(fallback_height))` shown in the previous section. `ListState` also has `.reset(count)` — call it whenever the underlying item count changes, or the list keeps stale bounds and renders the wrong rows.

### Custom Assets

```rust
use gpui::{AssetSource, SharedString};
use anyhow::Result;

struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        std::fs::read(path).map(Into::into).map_err(Into::into).map(Some)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(std::fs::read_dir(path)?
            .filter_map(|entry| {
                Some(SharedString::from(entry.ok()?.path().to_string_lossy().into_owned()))
            })
            .collect())
    }
}

// Use in application (crates.io 0.2.2 — no `gpui_platform`, no `application()`):
Application::new().with_assets(Assets).run(|cx: &mut App| { /* ... */ });
```

`Application::with_assets(self, impl AssetSource) -> Self` is a builder method on `gpui::Application` (app.rs:155) — it consumes and returns `Self`, so it chains between `Application::new()` and `.run(...)`.

### Stateless Component (RenderOnce)

```rust
#[derive(IntoElement)]
struct CursorReadout {
    editor: Entity<Editor>,
}

impl CursorReadout {
    fn new(editor: Entity<Editor>) -> Self {
        Self { editor }
    }
}

impl gpui::RenderOnce for CursorReadout {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cursor = self.editor.read(cx).cursor;
        div()
            .text_sm()
            .text_color(hsla(0., 0., 0.45, 1.))
            .child(SharedString::from(format!("cursor @ {cursor}")))
    }
}

// Usage:
div().child(CursorReadout::new(my_editor))
```

### SVG Rendering

```rust
div().child(
    svg()
        .size_20()
        .overflow_hidden()
        .path("path/to/file.svg")  // loads via AssetSource
        .text_color(gpui::black())
)
```

### Setting Application Menus

**[0.2.2-verified]** `App::set_menus` takes a `Vec<Menu>`. A `Menu` is a struct
`{ name: SharedString, items: Vec<MenuItem> }`, and `MenuItem` is an **enum**
with constructors like `MenuItem::action(name, action)`,
`MenuItem::separator()`, and `MenuItem::os_submenu(name, SystemMenuType)` —
*not* a recursive struct with `keystroke`/`items` fields. (See the crate's
`examples/set_menus.rs`.)

```rust
use gpui::{Menu, MenuItem, SystemMenuType};

actions!(app, [Quit]);

// ...inside Application::run(|cx: &mut App| { ... }):
cx.on_action(quit);  // register the action handler first
cx.set_menus(vec![Menu {
    name: "File".into(),
    items: vec![
        MenuItem::action("New", New),
        MenuItem::separator(),
        MenuItem::action("Quit", Quit),
        MenuItem::os_submenu("Services", SystemMenuType::Services),
    ],
}]);
```

Keystrokes for menu items are resolved via `KeyBinding`s registered with
`cx.bind_keys(...)`, not via a field on `MenuItem`.

### System Notifications

**[0.2.2-verified]** The published 0.2.2 crate has **no `show_notification`
API** (or any other public OS-notification helper). The Zed monorepo's
`system_notifications` example is **not present** in the 0.2.2 tarball. To show
OS notifications from a crates.io-based app, use a dedicated crate (e.g.
`notify-rust`) alongside GPUI rather than looking for a method on `App`/`Window`.

### Window Types

```rust
WindowOptions {
    window_bounds: Some(WindowBounds::Windowed(bounds)),  // Windowed(bounds), Fullscreen(bounds), or Maximized
    titlebar: Some(TitlebarOptions {
        title: Some("My App".into()),
        appears_transparent: false,
        ..Default::default()
    }),
    kind: WindowKind::Normal,  // Normal, PopUp, or floating
    focus: true,
    show: true,
    ..Default::default()
}
```

### Observing + EventEmitter Combined

```rust
struct CounterChangeEvent { increment: usize }
impl EventEmitter<CounterChangeEvent> for Counter {}

// In observer entity:
cx.subscribe(&first, |second: &mut Counter, _first: Entity<Counter>, event, _cx| {
    second.count += event.increment * 2;
}).detach();

// In emitter entity:
cx.emit(CounterChangeEvent { increment: 2 });

// Self-subscription (react to own events):
let subscription = cx.subscribe_self(|this: &mut Self, _event: &MyEvent, _cx| {
    this.count = 999;
});
```

---

## Popovers, Dropdowns & Overlays — **[0.2.2-verified]**

GPUI has no built-in `popover`/`dropdown`/`modal` widget. You build overlays from primitives. The key tools:

- **`deferred()`** — defers a child so it paints *after* (i.e. on top of) its later siblings. Without it, an absolutely-positioned menu rendered inside a flex row paints *under* the elements that come after it in the tree.
- **`cx.stop_propagation()`** — inside an `on_click`/`on_mouse_up`, prevents the event from continuing to hitboxes beneath this one.
- **`on_mouse_up_out`** (capture-phase `on_mouse_down_out` runs too early — see below) — fires when a mouse-up lands outside this element; the canonical way to dismiss a menu "click outside to close".

### Why clicks hit *every* overlapping hitbox

GPUI dispatches a click to **all** listeners whose hitbox contains the click point, not just the topmost one. Capture phase runs front-to-back (deepest first... actually: document-to-target / outer-to-inner), bubble phase runs back-to-front. So a dropdown option that overlaps an "open/close" toggle beneath it will fire **both** the option's click *and* the toggle's click unless one of them calls `cx.stop_propagation()`. The fix for menus:

```rust
div()
    .id("menu-root")
    .child(/* the toggle button */)
    .when(self.open, |d| d.child(
        deferred(
            div()
                .absolute()
                .child(/* ...options... */)
        )
    ))
    .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| {
        if this.open { this.open = false; cx.notify(); }
    }))
```

Each option's `on_click` should call `cx.stop_propagation()` before flipping state, so the toggle beneath it doesn't also fire.

### `on_mouse_down_out` vs `on_mouse_up_out`

- `on_mouse_down_out`/`on_mouse_up_out` fire when the corresponding event is *outside* the element's hitbox (they use a capture-phase hook that checks `!hitbox.contains(point)`).
- For "click outside to dismiss a menu", use **`on_mouse_up_out`**, not `on_mouse_down_out`: the down-out handler runs during capture, *before* the mouse-up that selects an option lands, so it closes the menu and the option click never registers.

### Modal dialog pattern

A full-window modal is an absolutely-positioned overlay covering `size_full()` with a semi-transparent backdrop and the dialog card centered. Put it in a `deferred()` wrapper at the end of your root view so it paints above everything:

```rust
div()
    .child(/* normal UI */)
    .when_some(self.modal.as_ref(), |d, modal| d.child(deferred(render_modal(modal, cx))))
```
The backdrop's `on_mouse_up_out` (or an explicit backdrop `on_click` + `stop_propagation` on the card) closes the modal. There is no built-in focus trap; manage focus manually with `FocusHandle`.

---

## Text Input (Not Built In) — **[0.2.2-verified]**

There is **no `input()`/`<input>` element** and **no `text!` macro** in the published 0.2.2 crate. Text editing is implemented by handling raw keyboard events yourself. The canonical reference is the `input` example in the published crate (`examples/input.rs` inside `gpui-0.2.2`, ~700 lines), which builds a fully-featured editor from `on_key_down`, `on_mouse_down`, `on_scroll_wheel`, etc.

The two entry points for programmatically changing focused text:

- **`window.handle_input(&keystroke, focus_handle, cx) -> bool`** — the same routing the platform uses for keystrokes; returns `true` if handled.
- **`ElementInputHandler` / `EntityInputHandler` traits** — implement on your input element/entity to receive text-insertion / IME callbacks (e.g. `replace_text_range`, `selected_text_range`, `replace_text_range_in_range`). `cx.set_input_handler(Some(handler), window)` registers the active input handler for IME/platform integration.

Minimal shape (see `input.rs` for the real thing):

```rust
struct TextInput {
    text: String,
    cursor: usize,
    focus: FocusHandle,
}

impl TextInput {
    fn on_key_down(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // e.keystroke.key, .modifiers, .ime_key
        // apply insert/backspace/arrow edits to self.text / self.cursor
        cx.notify();
    }
}

impl Focusable for TextInput { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
impl Render for TextInput { /* render text + cursor, .track_focus(&self.focus), .on_key_down(...) */ }
```

In tests, drive text via `cx.simulate_input(window, "hello world")` (sends keystrokes that your `on_key_down`/input-handler will receive) rather than trying to synthesize per-character `KeyDownEvent`s by hand.

---

## File Dialogs — **[0.2.2-verified]**

Native file open/save dialogs live on the `App` context (not on `Window`):

```rust
// Open
let rx: oneshot::Receiver<Result<Option<Vec<PathBuf>>>> =
    cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });

// Save
let rx: oneshot::Receiver<Result<Option<PathBuf>>> =
    cx.prompt_for_new_path(std::path::Path::new("/"), Some("untitled.csv"));
```

`PathPromptOptions { files, directories, multiple, prompt: Option<SharedString> }`. The returned `oneshot::Receiver` yields a **nested `Result`**: the *outer* `Result` is the channel outcome (e.g. `Err` if canceled/dropped), the *inner* `Result` is the platform's (e.g. `Err` on Linux if the picker failed to open), and `None` inside means the user cancelled.

Consume it in a `cx.spawn` task (don't hold entity borrows across the await):

```rust
cx.spawn(async move |this, cx| {
    match rx.await {
        Ok(Ok(Some(paths))) => { /* import paths[0] */ }
        Ok(Ok(None)) => { /* user cancelled */ }
        Ok(Err(e)) => { /* platform error */ }
        Err(_) => { /* channel canceled */ }
    }
}).detach();
```

**Testing.** The test platform's `prompt_for_paths` is **`unimplemented!()`** — calling it in a `#[gpui::test]` panics. To exercise import/save logic in tests, drive the code path that *consumes* a path directly (e.g. call `begin_analysis(&path)` on your importer) instead of going through the dialog. For save dialogs, `VisualTestContext::simulate_new_path_selection(|dir| Some(dir.join("name")))` injects a fake choice into a pending `prompt_for_new_path` receiver.

---

## Painting Cookbook (Custom Drawing) — **[0.2.2-verified]**

`canvas()` is the escape hatch for custom drawing without implementing a full `Element`. It takes **two** closures (a single-argument form does not exist):

```rust
pub fn canvas<T>(
    prepaint: impl 'static + FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> T,
    paint:    impl 'static + FnOnce(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T>
```

`prepaint` returns a value `T` (commonly `()` or computed geometry) that is handed to `paint`. Both run only if the element is laid out with a non-zero size. Set the size with `.size_full()` / `.h(px(...))` etc. on the returned `Canvas`.

### Filled rectangles & outlines

```rust
window.paint_quad(fill(bounds, rgb(0x89b4fa)));          // solid fill
window.paint_quad(quad(bounds, 4., color, Edges::all(1.), border, BorderStyle::Solid));
window.paint_quad(outline(bounds, rgb(0xff0000), BorderStyle::Solid)); // 1px outline only
```

`fill(bounds, impl Into<Background>) -> PaintQuad`; `outline(bounds, impl Into<Hsla>, BorderStyle) -> PaintQuad`; `quad(bounds, corner_radii, background, border_widths, border_color, border_style) -> PaintQuad`. `PaintQuad` has a `.background(...)` builder too.

### Paths (lines, polylines, curves, fills)

```rust
use gpui::{PathBuilder, point, px};

let mut b = PathBuilder::stroke(px(2.));      // .fill() for a filled shape
b.move_to(point(px(0.), px(0.)));
b.line_to(point(px(10.), px(40.)));
b.line_to(point(px(20.), px(5.)));
b.close();                                    // close current sub-path
let path = match b.build() {                  // -> Result<Path<Pixels>, Error>
    Ok(p) => p,
    Err(_) => return,
};
window.paint_path(path, rgb(0x89b4fa));       // impl Into<Background>
```

`PathBuilder` methods: `.stroke(px(width))` / `.fill()` constructors; `.with_style(PathStyle)`; `.dash_array(&[Pixels])`; `.move_to`, `.line_to`, `.curve_to` (quadratic Bézier), `.cubic_bezier_to`, `.arc_to`, `.relative_arc_to`, `.close`; transforms `.transform/.translate/.scale/.rotate`; `.build() -> Result<Path<Pixels>, Error>`.

`window.paint_path(path, color)` paints at the current z-index with the element's content mask + opacity applied. Colors accept `impl Into<Background>` (so `Hsla` via `rgb()`/`hsla()`, etc.).

### No text inside `canvas`

`canvas` has no text API — `paint_path`/`paint_quad` are geometry only. To label a chart axis or a bar's value, render `text` (or `div().child(format!(...))`) as siblings of the canvas in a flex container, *not* inside the canvas. `Pixels` supports `+ - * /` with `f32` (and other `Pixels`), so coordinate math is ergonomic.

---

## Gotchas & Field Notes — **[0.2.2-verified]**

- **`.id()` returns `Stateful<Div>`, not `Div`.** Helper functions that build an interactive element must return `gpui::Stateful<gpui::Div>` (or `impl IntoElement`); returning `gpui::Div` after a `.id()` call won't compile.
- **Scrollable divs need `.id()`.** `overflow_y_scroll()` only engages when the element is stateful (has an id) — otherwise the scroll offset has nowhere to live and content just overflows.
- **`ListState` vs item-count changes.** `ListState::new(count, ...)` snapshots the count. When the backing data grows/shrinks, call `list_state.reset(new_count)` (and notify) or the list renders stale rows / blanks.
- **`#[derive(gpui::IntoElement)]` is required for `RenderOnce`.** A struct `impl RenderOnce` is not itself an `IntoElement` until derived. To erase the type (e.g. return from a `list`/`uniform_list` render closure), call `.into_any_element()` on an instance.
- **`ElementId` `From` impls (window.rs:4922).** Accepted: `usize`, `i32`, `&'static str`, `SharedString`, `Arc<Path>`, `&FocusHandle`, `Uuid`, `&'static panic::Location`, and tuples `(&'static str, usize | u32 | u64 | EntityId)`, `(SharedString, usize)`, `(ElementId, T: Into<SharedString>)`. **There is no `From<String>`** and **no `From<(&str, &str)>`** — use `("name", i)` tuples or unique `&'static str`s, and convert owned strings with `SharedString::from(...)`.
- **`text!` macro / `Role` / accesskit — absent in 0.2.2.** See the *Accessibility* section. Render text as `div().child(string)` / `SharedString`.
- **Styling coverage.** `rounded_sm/_md/_lg/_xl/_full` all exist (generated); `text_xs`, `text_sm`, `text_base`, `text_lg`, `text_xl`, `text_2xl`, `text_3xl` all exist; numeric scales `_1.._128` for `p_*`/`m_*`/`gap_*`/`w_*`/`h_*` are generated by `gpui_macros` from a numeric list — if a `_<N>` you reach for isn't generated, use the explicit `px(...)` / `.size(px, px)` form instead of guessing.
- **`Application::new()` vs `Application::headless()`.** `headless()` builds the app with a no-window platform — useful for tests/headless rendering, but `open_window` will not produce a visible window.
- **Async on `App` (no entity).** `cx.spawn` exists on `Context<T>` (gives `WeakEntity<T>`). For app-level background work, use `cx.background_executor().spawn(...)` which returns a `Task`.

---

## Example Catalog — **[0.2.2-verified]**

> **Which examples ship in the published 0.2.2 tarball.** The crates.io package bundles a subset of Zed's examples. Examples present in `gpui-0.2.2/examples/`: `animation`, `data_table`, `drag_drop`, `gif_viewer`, `gradient`, `grid_layout`, `hello_world`, `image`, `image_gallery`, `image_loading`, `input`, `on_window_close_quit`, `opacity`, `ownership_post`, `painting`, `paths_bench`, `pattern`, `scrollable`, `set_menus`, `shadow`, `svg`, `tab_stop`, `text`, `text_layout`, `text_wrapper`, `tree`, `uniform_list`, `window`, `window_positioning`, `window_shadow`.
>
> **NOT present in the 0.2.2 tarball** (despite being listed in Zed's repo catalog): `popover`, `a11y`, `testing`, `anchor`, `focus_visible`, `mouse_pressure`, `view_example`, `list_example`, `layer_shell`, `system_notifications`, `window_movable`, `move_entity_between_windows`. Rows below for these are kept for completeness but the example does not exist in the published crate.

All examples live in `examples/` inside the published `gpui-0.2.2` crate source
(`~/.cargo/registry/src/*/gpui-0.2.2/examples/`). From a checkout of that
crate you can run them with:
```sh
cargo run -p gpui --example hello_world
```

| Example | Category | Description |
|---|---|---|
| `hello_world` | Getting Started | Basic app: Application, window, div |
| `input` | Getting Started | Text input: cursor, selection, clipboard, keyboard |
| `uniform_list` | Getting Started | Virtualized list (uniform height) |
| `ownership_post` | Getting Started | Entity ownership & data-flow patterns |
| `grid_layout` | Layout | CSS-grid-style layout |
| `opacity` | Layout | Opacity styling |
| `pattern` | Layout | Patterned backgrounds |
| `shadow` | Layout | Box shadows |
| `text` | Layout | Styled text rendering |
| `text_layout` | Layout | Text alignment, decoration, weights, wrapping |
| `text_wrapper` | Layout | Wrapping text content |
| `gradient` | Layout | Linear gradients and color spaces |
| `data_table` | Interaction | Virtualized table + custom scrollbar |
| `drag_drop` | Interaction | Draggable elements + drop targets |
| `scrollable` | Interaction | Scrollable content |
| `tab_stop` | Interaction | Keyboard tab navigation |
| `animation` | Drawing | Animations + animated SVG transforms |
| `gif_viewer` | Drawing | GIF rendering |
| `image` | Drawing | Local + remote image loading |
| `image_gallery` | Drawing | Image caching + remote loading |
| `image_loading` | Drawing | Image loading states |
| `painting` | Drawing | Custom drawing (paths, canvas) |
| `svg` | Drawing | SVG rendering |
| `paths_bench` | Drawing | Path-building benchmark |
| `on_window_close_quit` | Windows | Quit on window close |
| `set_menus` | Windows | Application menu setup |
| `window` | Windows | Normal, dialog, popup, floating windows |
| `window_positioning` | Windows | Window bounds and placement |
| `window_shadow` | Windows | Window shadow styling |
| `tree` | Specialized | Deep tree of nested elements |

**❌ NOT present in the 0.2.2 tarball** (listed in some Zed repo catalogs but
absent from the published crate — do not expect to run these against 0.2.2):

| Example | Category | Why it's absent / notes |
|---|---|---|
| `testing` | Getting Started | Not bundled in 0.2.2; use this project's `agent_test.rs` + the *Testing* section above as the reference |
| `view_example` | Getting Started | Monorepo-only |
| `anchor` | Interaction | Monorepo-only (use `anchored()` element directly) |
| `focus_visible` | Interaction | Monorepo-only |
| `mouse_pressure` | Interaction | Monorepo-only; no `on_mouse_pressure` API in 0.2.2 (see *Touch and Pointer Events*) |
| `popover` | Interaction | Monorepo-only; build popovers from `deferred()` + `anchored()` (see *Popovers, Dropdowns & Overlays*) |
| `move_entity_between_windows` | Windows | Monorepo-only |
| `system_notifications` | Windows | Monorepo-only; no `show_notification` API in 0.2.2 (see *System Notifications*) |
| `window_movable` | Windows | Monorepo-only |
| `layer_shell` | Windows | Monorepo-only (Linux layer-shell) |
| `list_example` | Specialized | Monorepo-only; use the `list()` element + `ListState` (see *Virtualized List*) |
| `a11y` | Specialized | Monorepo-only; no accessibility API in 0.2.2 (see *Accessibility*) |

---

## Dependencies & Related Crates

### Key Dependencies — **[0.2.2-verified]**

> These are the dependencies the *Zed monorepo* `gpui` pulls in. The **published crates.io `gpui-0.2.2`** is a slimmer crate and does **not** depend on `accesskit`, `sum_tree`, `stacksafe`, or `inventory` (those accessibility/registry features are monorepo-only). The published crate does bundle `taffy`, `blade-graphics`, `lyon`, `etagere`, `cosmic-text`/`font-kit`, `resvg`/`usvg`, `image`, `futures`/`async-task`, `parking_lot`, `smallvec`, `refineable`, `schemars`/`serde`/`serde_json`, and its own `gpui_macros` + `gpui_shared_string`.

| Dependency | In 0.2.2 crate? | Purpose |
|---|---|---|
| `taffy` (0.12.2) | ✅ | Flexbox/Grid layout engine (web-standard CSS layout) |
| `blade-graphics` | ✅ | GPU abstraction (Vulkan/DirectX/WebGPU) |
| `cosmic-text` | ✅ (Linux) | Text shaping and layout (Linux) |
| `lyon` (1.0) | ✅ | 2D path tessellation for shapes/painting |
| `etagere` | ✅ | Texture atlas packing (glyph caching) |
| `image` (0.25) | ✅ | Image decoding |
| `resvg` / `usvg` | ✅ | SVG rendering |
| `futures` / `async-task` | ✅ | Async runtime support |
| `parking_lot` / `parking` | ✅ | Synchronization primitives |
| `gpui_macros` | ✅ (✅ crates.io) | Procedural macros: `actions!`, `#[derive(IntoElement)]`, `#[gpui::test]`, style helpers |
| `gpui_shared_string` | ✅ (✅ crates.io) | `SharedString` — reference-counted string type |
| `smallvec` | ✅ | Inline-allocated small vectors |
| `refineable` | ✅ | Refineable style types (`StyleRefinement`) |
| `schemars` / `serde` / `serde_json` | ✅ | Serialization (settings, themes) |
| `accesskit` | ❌ monorepo only | Cross-platform accessibility (see *Accessibility* — absent in published crate) |
| `sum_tree` | ❌ monorepo only | B-tree for efficient list/data structures |
| `stacksafe` | ❌ monorepo only | Stack-overflow-safe recursion |
| `inventory` | ❌ monorepo only | Distributed trait object registration (for actions) |

### Ecosystem Crates — **[0.2.2-verified, corrected]**

> **Publication status.** As of gpui 0.2.2, only the **`gpui`** crate and a few small support crates are published on crates.io. The platform/backend crates (`gpui_platform`, `gpui_macos`, `gpui_linux`, `gpui_windows`, `gpui_web`) are **not independently published** — they live in the Zed monorepo and are pulled in as path/git dependencies of `gpui` (or compiled in-tree). Do **not** add `gpui_platform` / `gpui_web` / `gpui-shell` etc. to a crates.io-based `Cargo.toml` — the resolver will fail to find them. `gpui_macros`, `gpui_shared_string`, and `gpui_http_client` *are* published.

| Crate | Published? | Purpose |
|---|---|---|
| `gpui` | ✅ crates.io | Core framework (traits, elements, contexts, entities, `Application`) |
| `gpui_macros` | ✅ crates.io | Procedural macros: `actions!`, `#[derive(IntoElement)]`, `#[gpui::test]`, style method generation |
| `gpui_shared_string` | ✅ crates.io | `SharedString` — reference-counted string type |
| `gpui_http_client` | ✅ crates.io | HTTP client abstraction trait |
| `gpui_platform` | ❌ monorepo only | (Originally documented as the bootstrap crate — superseded by `gpui::Application` on crates.io) |
| `gpui_macros`-internal / `gpui_collections` / `gpui_util` | ❌ monorepo only | Internal support crates |
| `gpui_macos` / `gpui_linux` / `gpui_windows` / `gpui_web` | ❌ monorepo only | Platform backends; bundled into `gpui` via feature flags on crates.io |

---

## Key Types Quick Reference

| Type | Purpose |
|---|---|
| `App` | Top-level application context; owns all entities |
| `Context<T>` | Entity-specific context; provides notify/observe/subscribe/emit/spawn |
| `Window` | Window context for rendering and input |
| `Entity<T>` | Smart pointer to app-owned entity state |
| `WeakEntity<T>` | Weak reference to entity |
| `AnyView` | Type-erased view (`AnyView::from(entity)`) |
| `AnyElement` | Type-erased element (`.into_any()`) |
| `SharedString` | Reference-counted string (cheaper than `String` for shared text) |
| `Hsla` | HSLA color type (`hsla(h, s, l, a)`) |
| `Pixels` | Pixel length unit (`px(500.)`) |
| `Bounds<T>` | Rectangular bounds (`Bounds::centered(...)`) |
| `Point<T>` | 2D point (`point(x, y)`) |
| `Size<T>` | 2D size (`size(w, h)`) |
| `StyleRefinement` | Mutable style builder (used internally by `Styled`) |
| `FocusHandle` | Focus tracking handle (via `cx.focus_handle()`) |
| `ListState` | Virtualized list state (variable-height `list()`) |
| `Animation` | Animation definition (`Animation::new(duration)`) |
| `Task<T>` | Async task handle (from `cx.spawn()`) |
| `Subscription` | Subscription handle (from `observe()`/`subscribe()`) |
| `KeyBinding` | Keyboard shortcut binding |
| `AssetSource` | Trait for custom asset loading |
| `ElementId` | Element identifier (string, int, or tuple — see *Gotchas* for the exact `From` set) |
| `GlobalElementId` | Composed ID for element identity across frames |
| `Application` | App builder (`Application::new() / .with_assets() / .run()`) [0.2.2-verified] |
| `PathPromptOptions` | File-dialog options (`cx.prompt_for_paths(...)`) [0.2.2-verified] |
| `PathBuilder` | Custom path builder (`PathBuilder::fill()/stroke(px)`) [0.2.2-verified] |
| `Canvas<T>` | Custom-drawing element (`canvas(prepaint, paint)`) [0.2.2-verified] |
| `Role` | ❌ **absent in 0.2.2** — monorepo-only accesskit role |
| `AccessibleAction` | ❌ **absent in 0.2.2** — monorepo-only accesskit action |

---

## Resources

| Resource | URL |
|---|---|
| Homepage | https://gpui.rs |
| Repository | https://github.com/zed-industries/zed (GPUI lives in `crates/gpui/` on `main`; note `main` is *ahead* of the published 0.2.2 crate) |
| crates.io | https://crates.io/crates/gpui/0.2.2 |
| Community | https://zed.dev/community-links (Zed Discord) |
| Blog | https://zed.dev/blog |
| Examples | `examples/` inside the published `gpui-0.2.2` crate source (`~/.cargo/registry/src/*/gpui-0.2.2/examples/`) — see *Example Catalog* |
| README | `README.md` at the crate root (also rendered on docs.rs) |
| Ownership Guide | `src/_ownership_and_data_flow.rs` in the crate (exposed as `gpui::_ownership_and_data_flow` under `#[cfg(doc)]`) |
| Internal docs | `docs/contexts.md` and `docs/key_dispatch.md` inside the crate source |
| API Docs | https://docs.rs/gpui/0.2.2/gpui/ (pin to the 0.2.2 version; `latest` may track a newer release) |
