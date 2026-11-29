# Example panes

Your own panes, built with `@ccboard/pane-sdk` (docs/USER_PANES.md):

| folder | what it shows |
|---|---|
| `letter-count` | how often Claude wrote "a": the total small, a bar per turn large (events) |
| `letter-count-sql` | the same count from the database with read-only SQL (`query`; recording on). It reads the `answers` table, final answers only, so an API error's text is not counted as it is from events |
| `clock` | an active pane: its timer runs only while it is on screen; it lists what the board tells it |
| `plot` | the built-in plot pane rebuilt as a user pane (id `plot-user`, since `plot` is the built-in's): a series from the turns and cost slices, the pick kept in its settings |

Each needs the SDK in its folder first (`make examples` builds it and copies it in):

```
make examples
ccboard panes install examples/panes/letter-count
ccboard panes install examples/panes/letter-count-sql   # asks about the database
ccboard panes install examples/panes/clock
ccboard panes install examples/panes/plot
```

Then on the board: `Ctrl+p` → Change pane to… → the pane's id. While you change one:
`ccboard pane dev examples/panes/clock`.
