# Web app design

The web app is a board-first chess workbench. Play and Analysis share the same arrangement so a player can examine positions without losing their orientation. The approved visual direction uses steel blue squares, cool graphite surfaces, restrained blue selection states, and Geist.

## Visual system

| Role | Dark | Light |
| --- | --- | --- |
| Canvas | `#181d25` | `#f4f6f8` |
| Header | `#171c23` | `#fafbfd` |
| Inspector | `#1c232d` | `#f8fafb` |
| Control surface | `#222c37` | `#ffffff` |
| Primary text | `#e8edf3` | `#202b37` |
| Secondary text | `#a9b8c7` | `#526273` |
| Accent and focus | `#81b9ef` | `#255d94` |
| Selection | `#244c70` | `#d2e3f4` |
| Light square | `#dce7ef` | `#dce7ef` |
| Dark square | `#7895ab` | `#7895ab` |

Dark is the initial appearance. Settings also offers a light palette and a system-following option. All colors are defined as semantic CSS variables in `src/page/style.css`.

Use Geist across the interface, with a compact 14 px base, medium-weight actionable labels, and tabular numerals for move indices, evaluations, and position counts. Use small, consistent line icons to support familiar actions. Reserve higher contrast and blue accents for selection, focus, and active controls.

## Workspace and interactions

- The header contains mode navigation, new game, and settings.
- The board is the focal point, sized to its available width and height, with external coordinates, evaluation bar in Analysis, and orientation-aware player strips.
- Board navigation stays directly underneath the board. The inspector uses one continuous surface, with current status, notation, and contextual actions.
- New game opens a focused configuration dialog for difficulty and side. The difficulty can also be changed directly in Play.
- Analysis places the score, search depth, principal variation, and search toggle above notation. Import and export are available through a disclosure.
- On narrow screens, the board and controls stack before the inspector. Controls, status, and move navigation remain available with touch and keyboard input.

Use the shared chessboard and session APIs for chess state, legal moves, promotion, and engine interaction. Keep game semantics in `src/core` and presentation in `src/page`.
