# Architecture

One process, one window, one event loop. mpv decodes, renders and owns the window; JFP decides what plays and draws the interface on top.

```mermaid
flowchart LR
  OS["Explorer, drop, paste,<br>second launch"] --> App
  Keys["Keyboard, mouse,<br>remote, gamepad"] --> App
  App["app.rs<br>event loop"] -->|commands| MPV["libmpv<br>decode, render, window"]
  MPV -->|events, properties| App
  App --> Draw["draw.rs<br>ASS shapes and text"] -->|overlay| MPV
  App --> Browse["browse.rs<br>pages and layout"]
  App --> Subs["subs.rs<br>find and pick"]
  App --> Episodes["episodes.rs<br>what comes next"]
  App <--> Online["online.rs<br>OpenSubtitles"]
  App <--> Info["info.rs<br>TVmaze, Wikidata,<br>Wikipedia, All The Tropes"]
  App --> Store["store.rs<br>state.json"]
  App <--> Thumbs["thumbs.rs<br>two silent mpv instances"]
  App <--> Update["update.rs<br>GitHub releases"]
```

| File | Job | Tested by |
|---|---|---|
| `main.rs` | Command line, start-up, log | smoke test |
| `engine.rs`, `build.rs` | Pack libmpv into the exe; unpack and verify it | smoke test |
| `mpv.rs` | The libmpv client API, wrapped safely | smoke test |
| `app.rs` | State, input, menus, drawing the player | smoke test |
| `browse.rs` | Home and folder pages: cards, layout, arrow keys | unit tests |
| `draw.rs` | Palette, text metrics, icons, escaping | unit tests |
| `lang.rs`, `assets/lang` | The languages of the interface; English is the text in the code | unit tests |
| `media.rs` | File types, natural order, what belongs together | unit tests |
| `episodes.rs` | Which episode this is; the next one in the folder, the next season or the next address; intro and credits chapters | unit tests |
| `online.rs` | Search, choose and keep missing subtitles | unit tests |
| `info.rs` | Which film or episode is this; story, cast, tropes; kept on disk | unit tests, [live check](../.github/workflows/services.yml) |
| `app/about.rs` | The screens for that | by looking |
| `queue.rs` | Order, repeat, shuffle | unit tests |
| `subs.rs` | Subtitle matching, language detection, choice | unit tests |
| `store.rs` | Settings, resume, continue watching | unit tests |
| `thumbs.rs` | Pictures for cards and seek previews, cached | smoke test |
| `update.rs` | Check, download, verify, swap | unit tests |
| `platform.rs` | Windows: file types, one running copy, displays | installer test |
| `pad.rs` | Gamepads become key presses | by hand |

## Decisions worth knowing

- **mpv owns the window.** Embedding mpv in a web or toolkit window costs HDR, timing accuracy and a second renderer. The price is that JFP draws its own interface.
- **The interface is ASS text on mpv's overlay.** Sharp at every size and composited by the same renderer as the video. Thumbnails are bitmaps on a layer above it, so nothing can be drawn over them: progress bars and ticks are baked in.
- **JFP keeps the queue.** mpv only holds the current file and the next one. That is enough for gapless playback and keeps order, repeat and shuffle in tested code.
- **Subtitles are attached before playback starts**, in mpv's `on_preloaded` hook, so the right track is there from the first frame.
- **Updates are two steps.** The new version is downloaded, checked and prepared while you watch; it runs the next time JFP starts, or when you choose *Restart*. Playback is never interrupted.
- **Certain or silent.** A wrong film is worse than none. A match needs the right title and a second fact: year, length, IMDb number or fingerprint. Otherwise the person picks.
- **A closed door stays closed.** When All The Tropes shows a human check, JFP stops asking until it starts again and shows Wikidata's themes. It never pretends to be a browser.
- **Windows keeps its own list of chosen players** and protects it. JFP registers itself, becomes the default where nothing was chosen, and opens Windows' page for the rest. It never forges the protected entry.
- **libmpv is loaded at run time.** The same source runs with the packed engine on Windows and the system one on Linux.
- **Design units.** Screens are laid out for 1080 lines and scaled. Small windows get a larger scale, so text never drops below a readable size.
