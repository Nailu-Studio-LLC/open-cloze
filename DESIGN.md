---
name: open-cloze
description: Words fixed into their sentences, like specimens on a sheet.
colors:
  folder-green: "#b5dcc3"
  mounting-sheet: "#f3f7f4"
  tile: "#dce9e1"
  ink: "#10231e"
  ink-soft: "#456057"
  ink-shell: "#2a4a3d"
  line: "#6c897c"
  action: "#1f6149"
  action-dark: "#174a38"
  strap: "#c8d86a"
  error: "#99182b"
typography:
  display:
    fontFamily: "Besley, Georgia, serif"
    fontSize: "3.125rem"
    fontWeight: 500
    lineHeight: 1.6
    letterSpacing: "-0.01em"
  title:
    fontFamily: "Besley, Georgia, serif"
    fontSize: "1.375rem"
    fontWeight: 500
    lineHeight: 1.3
  clue:
    fontFamily: "Public Sans, system-ui, sans-serif"
    fontSize: "1.375rem"
    fontWeight: 400
    lineHeight: 1.45
  body:
    fontFamily: "Public Sans, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
rounded:
  sm: "4px"
components:
  button:
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 1.25rem"
    height: "3.125rem"
  button-primary:
    backgroundColor: "{colors.action}"
    textColor: "#ffffff"
    rounded: "{rounded.sm}"
    padding: "0 1.75rem"
    height: "3.125rem"
  button-primary-hover:
    backgroundColor: "{colors.action-dark}"
  blank:
    backgroundColor: "{colors.tile}"
    textColor: "{colors.ink}"
    width: "8.4em"
    height: "1.32em"
---

# Design System: open-cloze

The values are in `apps/web/src/styles.css`. If this file and the code differ, fix one.

## Overview

**Creative North Star: "The Plant Collection"**

Botanists strap a plant to a white sheet and keep the sheets in coloured folders. Here
the word is the specimen: it is strapped into its sentence, on a white sheet, in a pale
green folder. The idea lives in the colour, the type and the straps. Everything else is
an ordinary, quiet tool.

**Key characteristics:**

- One white sheet on a green ground, and one large sentence on the sheet.
- Lime straps on both sides of the blank. They close on the word when it is right.
- Flat surfaces. Nothing floats.
- Nothing moves except the straps, and the sentence closing up to a right or given answer.

## Colors

Greens from one family, a lime that only holds things, and a dark red for what went wrong.

### Primary

- **Folder green** (#b5dcc3): the ground of every page.
- **Action green** (#1f6149): the main button, the line under the blank, focus rings.

### Secondary

- **Strap lime** (#c8d86a): the straps, and selected text. Never text or a button.

### Tertiary

- **Dried red** (#99182b): wrong answers, missed words, errors and the text cursor.

### Neutral

- **Mounting sheet** (#f3f7f4) holds content, and **tile** (#dce9e1) sits behind the blank.
- **Ink** (#10231e) is for what the user reads first, and **soft ink** (#456057) for the
  rest. On the green ground, use **shell ink** (#2a4a3d) instead of soft ink.
- **Line** (#6c897c) is for the borders of controls.

**The Strap Rule.** Lime straps mean "this is held in place": the blank, or a count on
Home. They are not decoration.

**The Red Rule.** Red always comes with words that say what happened.

## Typography

**Display font:** Besley, for English being learned: sentences, words, part of speech,
and the main statement of a page. **Body font:** Public Sans, for the interface.

- **Display** (500, 3.125rem, 1.6): the sentence. 2.5rem up to 70rem wide, 1.625rem on phones.
- **Title** (500, 1.375rem): words in the session list, headings in Credits.
- **Clue** (400, 1.375rem, at most 46rem wide): the definition.
- **Body** (400 and 600, 1rem): everything else.

Both fonts are served by the app. Do not load fonts from another site.

## Layout

A bar on top, a 17rem column on the ground, and the sheet. The main statement of every
page starts where the sentence starts in practice. The main button of a step is always
at the bottom right of the sheet, and the secondary ones at the bottom left.

- Up to 70rem wide: a 13rem column, and smaller type.
- Up to 48rem wide: one column. The session list becomes one line, and the buttons follow
  the text, so that the on-screen keyboard does not cover them.

**The Still Sentence Rule.** The sentence does not move while the user is typing, not even
after a wrong answer. It closes up to the word once the answer is right, or at once when
the user gives up. After giving up, only text wider than the word moves it.

## Elevation & Depth

No shadows. Depth is the white sheet on the green ground.

## Shapes

Corners are 4px. The straps and the blank are square.

## Components

### Buttons

Outlined, with their key after the label. The main one is filled. Hover fills the outline
with tile, or darkens the filled one. Focus is a 3px action-green ring, 3px away. A button
that cannot be used yet is tile with soft ink. Key names are hidden on phones.

### The blank

8.4em wide for every word, so that it says nothing about the answer. It is one text field
that keeps the focus for the whole card.

- **Question:** empty tile, action-green line, straps at the ends.
- **Hint:** the first and last letters are faint inside the blank, as `s…e`, to type over.
  The blank keeps its width. If the typed text starts with another letter, the hint is a
  line under the clue instead.
- **Near miss:** red line, and a message below the clue.
- **Wrong:** the answer is faint inside the blank, to type over.
- **Gave up:** as for wrong, but the blank shrinks to the word, so that no gap is left.
- **Correct:** no line. The blank shrinks to the word, so that no gap is left, and the
  straps close on it in 0.15s. With reduced motion they are there at once.

### Session list

Words on the ground, newest first. Shell ink while a question is open, ink after it.
Missed words are only a red count. The list scrolls by itself, and never makes the page longer.

### Fields

White, with a line border, and Besley for the value. Red border when the value is not valid.

## Do's and Don'ts

### Do:

- **Do** keep every state within WCAG 2.2 AA.
- **Do** let the user press Enter at any time. Motion never delays input.
- **Do** put messages under the clue.

### Don't:

- **Don't** draw plants, paper textures, tape or pins.
- **Don't** put the sentence in a small centred card, or add a progress bar.
- **Don't** celebrate. A right answer gets the strap and the word "Correct."
- **Don't** add points, streaks or reminders.
