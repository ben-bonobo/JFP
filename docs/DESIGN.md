# Design

Read from three metres, used with five buttons.

- **One accent: subtitle yellow `#FFD83D`.** It marks where you are and how far you got. Nothing else is yellow.
- **Near-black, not grey.** `#0A0A0B` behind everything, one lighter step for cards, one more for the focus. No shadows, no glass.
- **Type:** JFP Sans, 20 px at least at 1080 lines. Names 24 to 26, titles 36 to 56. Digits have equal width, so clocks don't jump.
- **5% margins** keep clear of TV overscan.
- **The picture comes first.** Controls appear on request and leave after 3 seconds. Subtitles move out of their way.
- **Motion explains, nothing decorates.** Controls fade in 180 ms, a pause flashes its symbol for 450 ms. No idle animation.
- **Every screen works with arrows, OK and Back.** Left and right change a value, OK confirms, Back always goes one step up.
- **Words:** sentence case, short, the name people would say. "Sound", not "Audio tracks".

Colours and icons live in [`src/draw.rs`](../src/draw.rs).
