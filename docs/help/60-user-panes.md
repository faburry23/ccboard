# Your own panes

A pane is a folder with a `manifest.json` and an `index.html`. It runs sandboxed: it gets
the session's data from the board through messages, cannot read the board or its storage,
and reaches the network only at the addresses you accept when you install it.

1. Write the folder (the tutorial has a pane that counts letters).
2. `ccboard pane dev ./my-pane` opens a board with your pane alone and reloads it when a
   file changes.
3. `ccboard panes install ./my-pane`, then the pane menu ({key:pane_menu}) → Change pane
   to… → your pane's title.

The full tutorial and the API are in `docs/USER_PANES.md` in the source, next to the SDK
(`sdk/pane-sdk`).
