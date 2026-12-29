# What was changed in winit 0.31.0-beta.5

Search for `(patched)`.

- **winit-wayland**: a pen's first side button is `Barrel` and no longer counts as touching the tablet; the
  second is `Other(2)`. The pen has a visible cursor that follows `set_cursor` and `set_cursor_visible`, and can
  drag and resize the window. Pressure-only frames are forwarded even without motion.
  `focus_window` comes to the front with the token in `ACTIVATE`, given by the program that asked for it.
- **winit-x11**: pens are reported as tablet tools with pressure. They were dropped before. Pen tip state is reconciled from the XI2 motion mask, and pressure is initialized from the device's current valuator.
- **winit-win32**: each report between two frames carries its own pressure instead of the newest one.
