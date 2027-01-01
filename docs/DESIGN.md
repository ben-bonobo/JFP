# Design

Read from three metres, used with five buttons.

- **Two colours, one job each.** Yellow `#FFD93D` is where you are: focus, the button OK presses, the handle under your pointer. Purple `#8B5CF6` is state: how far you got, what is switched on.
- **Night purple, not grey.** `#0D0916` behind everything, `#191227` for cards and menus, `#2C2145` for the focus. No shadows, no glass.
- **The mark** is a rounded purple square with a yellow play triangle. Two shapes, readable at 16 pixels.
- **Type:** JFP Sans, 20 px at least at 1080 lines. Names 24 to 26, titles 36 to 56. Digits have equal width, so clocks don't jump.
- **5% margins** keep clear of TV overscan.
- **The picture comes first.** Controls appear on request and leave after 3 seconds, the pointer after 2. Subtitles move out of their way, and a menu stands beside the film, not on it.
- **One smooth shade behind the controls**, never stacked bands: bands show as stripes on real screens.
- **Familiar from streaming:** the last thing you watched large on top, *Skip intro*, *Next episode* and the episode list where people look for them.
- **Motion explains, nothing decorates.** Controls fade in 180 ms, a pause flashes its symbol for 450 ms. No idle animation.
- **Every screen works with arrows, OK and Back.** Left and right change a value, OK confirms, Back always goes one step up.
- **With a mouse it behaves like everything else.** The wheel scrolls and never selects. Back is a button you can see, in every menu and over every film. Close sits in the top right corner. Nothing is reachable by right-click alone.
- **A value shows how it changes.** Minus and plus for numbers, two arrows for choices, a switch for on and off, one arrow for what leads on. A click on the name changes nothing.
- **Right-to-left languages turn everything around** except the timeline and the play buttons: time runs from left to right everywhere.
- **Spoilers need a press.** Names of tropes sit one level down, how they are used one more.
- **Words:** sentence case, short, the name people would say. "Sound", not "Audio tracks".

Colours and icons live in [`src/draw.rs`](../src/draw.rs).
