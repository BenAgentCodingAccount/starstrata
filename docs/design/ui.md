# The look of the UI

Every window, menu, button and tooltip is made of the same few parts, so they
look and act alike. Change the look in one place, not per screen.

- **Data, not drawing.** A screen gives a list of `UiElement`
  (`src/render/ui/mod.rs`) each frame. `src/render/graphics/ui_draw/` draws
  them, the same on the CPU and the GPU.
- **`theme.rs`:** every colour, text size and spacing. No screen names a colour
  of its own, unless the colour means something (health, a warning).
- **`widgets.rs`:** windows with a title and a close button, buttons
  (plain, on, hovered, disabled), headings, rows, bars and tooltips. Screens
  use these, never their own boxes.
- **`UiElement::Menu`:** lists to pick from (the Escape menu, a right-click
  menu, the helm). `MenuLook` says how it looks; `ui_draw/menu.rs` lays it out,
  and the clicks read the same layout, so what is drawn is what is clicked.
- **Layout and clicks share one function.** Each panel has a `layout` that both
  its drawing and its hit test use.
- **Order:** the readout, bar and panels first, then an open screen over them
  all, then messages.
- **Sizes:** everything fits in 1280x720. `src/app/graphics/pictures.rs` draws
  every window at 1280x720 and 2176x1224 and fails if one is off the window or
  a label is cut. To look at them:

  ```
  STARSTRATA_UI_PICTURES=some/folder cargo test --features graphics --bin starstrata pictures
  ```

  Add a scene there for each new window.
- **Keys:** `W`/`S` move in a menu and `A`/`D` turn its pages or change a value,
  but the build palette takes only the arrow keys and the mouse.

## The resource readout

`ResourceGroup` (`src/game/view/resources/group.rs`) puts each item in one broad
group: Materials, Fuel and batteries, Food, Medical items, Weapons and ammo,
Tools, Clothing and gear, Other items. Materials and fuel have a line for each
kind by default; the others are one line, with the full list in a tooltip. The
player can change that for each group, or pin or hide a kind. The choices are in
`starstrata.toml` (`[resources]`), never in a save.

## The activity log

- Closed it is one slim bar with the newest line, so it never takes the screen; open it is at most 680 x 560.
- It sits bottom right: above the free camera's bar where that reaches under it, and with someone possessed above their health display and clear of the middle of the window, where they are.
- The strip before an entry says its topic; the text's colour says how good or bad it is. Plain entries are white.
- It follows the newest entry until scrolled back; then it stays put and offers a button back.
- An entry is written whole, wrapped rather than cut. Only the closed bar cuts its line short.
