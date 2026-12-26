# Words

Asked for on 2026-12-25, for a later version: a command palette where a word makes something appear or happen, as
in the game *Scribblenauts*.

## What it is

<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>, or Home pressed twice on the remote, opens a rectangle in the middle of the drawing: black
inside, a thin white border, nothing else. You write a word, large and centered, and press <kbd>Enter</kbd>.

- What matches so far stands below in gray, at most three; <kbd>Tab</kbd> or ↓ takes one. An unknown word shakes the rectangle and offers the
  nearest one. <kbd>Esc</kbd> closes it.
- A word can have a number, a color or a size: `3 balls`, `red ball`, `door 80x210`, `snow heavy`.
- **Things** appear where the pointer was, at real size, as normal objects: undo takes them away.
- **Events** happen over the whole drawing and fade out after some 8 seconds. They change nothing in it and are
  never saved. The same word again, or `stop`, ends one sooner; `rain on` keeps it going.

## Events to start with

| Word | What happens | While it [plays](play.md) |
|---|---|---|
| `earthquake` | Everything shakes, strongly and then less | Loose things topple and roll |
| `rain` | Slanted white lines, with small splashes where they land on things | Things get slippery |
| `thunderstorm` | Rain, with branching lightning and a dim flash | Lightning kicks what it hits |
| `snow` | Flakes that drift, and settle on the tops of things until it fades | Slows the figure |
| `wind` | Lines and leaves blow past | Pushes light things |
| `fog` | A soft gray veil drifts through | – |
| `night` | Everything dims but a circle around the pointer, like a torch | The same around the figure |
| `fireworks` | They rise from the floor and burst in the drawing's colors | – |
| `flood` | Water rises from the floor, and sinks again | Light things float |
| `zero gravity` | – | Loose things drift |
| `confetti`, `bubbles`, `stars` | As they say | – |

## Things to start with

| | |
|---|---|
| Scale | `person`, `child`, `desk`, `chair`, `sofa`, `bed`, `door`, `window`, `car`, `bicycle`, `tree`, `cat`, `dog` |
| To play with | `ball`, `box`, `ramp`, `seesaw`, `balloon`, `spring`, `fan`, `rocket`, `domino` |
| Commands | `grid`, `clear`, `undo`, `new version`, `full screen`, `play`, `stop`, `save`, `help` |

Every command in the app would also be a word, so nothing has to be looked up. `help` lists the words.

## With the remote

Home once opens the dial and twice the palette (the owner's choice, 2026-12-25). So that the dial doesn't have to wait for a second
press, it opens at the first and turns into the palette at the second.

No keyboard is at hand. The rectangle opens with a ring of the last and most used words, to point at. Below it is a row of letters, large
enough to hit from afar; the matches keep it to two or three letters a word.

## How it could be built

- The words are one table in the core, with other names for each (`storm` for `thunderstorm`) and translations, tested without a window.
- Things come from the [objects folder](objects-folder.md), so new ones are new words. Ophanim's own are line drawings in the manner of the person and desk, from Carbon icons where there's one.
- Events are particles and lines drawn over the canvas, a few thousand at most, started from a number so that each can be tested. Without play mode they
  only look at the drawing, to land on it.
- **Flashes:** lightning is one or two dim flashes, never more than three a second, as bright ones can cause seizures and a projection
  fills a room. A setting turns flashing and shaking off.

## Steps

1. The palette with the app's commands, and the things that exist now.
2. `rain`, `snow`, `earthquake`, `thunderstorm`, `night`.
3. More things, then what events do while it plays.

## Open

1. Should events make sound? They do; Settings turns them off.
2. Should words from the room's language work, such as Greek, along with English? Greek does, but only typed.
