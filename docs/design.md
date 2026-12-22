# Design

Solstice has its own identity. It shares ideas with other sidebar-first browsers; its name, mark,
colours, shapes, icons and words are original. Do not copy the look or the copy of any product.

## Idea: the light of a day

Each space is a sky: one to three colours that wash the window behind the page. The space switcher
is a **horizon**: a thin line at the foot of the sidebar on which the icons of the spaces rest. The
active one rises above the line like a sun, with a soft halo; the others sit half dimmed.

The mark is a disc resting on two bars of unequal length, the longest and the shortest day.

## Colours

| Name | Hex | Use |
|---|---|---|
| Ink | `#16172b` | Dark surfaces, text on light |
| Frost | `#f4f5fa` | Light surfaces, text on dark |
| Ember | `#ff8a5c` | Accent, focus, selection |
| Dawn | `#ffc27a` | Highlights, warnings |
| Dusk | `#6c5ce0` | Links, information |
| Tide | `#2f9e8f` | Success, secure connection |
| Rose | `#e5566d` | Errors, destructive actions |

Surfaces over a sky are translucent Ink or Frost; contrast of text is at least 4.5:1, checked by
code against the actual sky.

## Shapes

- Window margin 8, gap 8. Page card radius 12. Rows: height 34, radius 9. Controls: radius 8.
- The selected row is a raised surface with a 3 px **ember bar** at its leading edge.
- Favourites are round **pebbles** (44 px discs) in a wrapping row; the active one gets an ember ring.
- Folders indent their content by 14 and draw a hairline guide.
- Icons: our own set, 20 px grid, 1.6 px round strokes, in `assets/icons`.

## Type

Geist, 13/18 for rows, 15/22 for the command bar, 11/14 semi-bold for section labels. Geist Mono for
addresses under inspection and code.

## Motion

Springs, not curves: things have mass, and can be interrupted.

| Use | Stiffness | Damping |
|---|---|---|
| Hover, press, colour | 700 | 50 |
| Rows, reorder, folders | 420 | 36 |
| Panels, command bar, preview | 320 | 28 |
| Sidebar, space swipe | 260 | 30 |

What a hand holds has no spring: it is where the hand is, and leaves with its speed. The colours of
a window are one light: when the space changes, they all go with the sidebar, whatever each element
does by itself. What replaces something starts from its place, and nothing that floats comes or goes
in one frame.

With "reduce motion" everything settles at once, except opacity over 120 ms.

## Words

Short, plain, sentence case. A button says what it does. An error says what happened and what to do.
English and French are written, not translated word for word.
