# Roadmap

What JFP should become, in order. The test for every item: **does it make "open it, it plays" more true?** If it needs a manual, it doesn't go in.

Sizes: **S** under a day, **M** a few days, **L** a week or more. Dates are not promised; the order is.

## 0.1: It plays (done)

- [x] Everything-plays engine, full screen, hardware decoding
- [x] Automatic next episode, slideshow, gapless albums
- [x] Subtitle matching by name, episode, folder and content; Hebrew and Arabic recognised
- [x] TV interface for remote, gamepad, keyboard, mouse
- [x] Resume, continue watching, watched marks
- [x] One-file portable player, installer, in-app update, share code

## 0.2: Feels like streaming (done)

- [x] Skip intro and recap, next episode at the credits, episode list
- [x] Next season, and the next episode of a link
- [x] Download missing subtitles, off until you say yes
- [x] Subtitle fonts, styles, colours and positions, remembered
- [x] Updates itself
- [x] Becomes the default player, and gives the old one back
- [x] Volume bar, scroll to seek, list of shortcuts
- [x] Hint on first run

## 0.3: What am I watching (done)

- [x] Story, cast, characters, themes and links for films and shows
- [x] Recognises files by name, length, IMDb number and fingerprint; asks when unsure
- [x] Tropes, with spoilers behind a press
- [x] Stories on the home screen

## 0.4: In your language (done)

- [x] 15 interface languages, mirrored for Hebrew and Arabic
- [x] Menus with visible buttons, and Back, Stop and Close by mouse
- [x] Damaged films play on

## 0.5: Trust

| Item | Why | Size | Done when |
|---|---|---|---|
| Code signing | Removes the SmartScreen warning, the largest hurdle for a new user | M | Windows shows a verified publisher. Route: [SignPath Foundation](https://signpath.org) (free for open source) |
| ~~Signed updates~~ (done) | The checksum comes from the same place as the file; a second key closes that gap | S | The updater refuses a file without a valid signature |
| winget and Scoop packages (Scoop done, winget ready to submit) | `winget install JFP` | S | Both install the latest release, and releases update them by themselves |
| Hardware test round | HDR TVs, gamepads, remotes and two-screen setups are only checked on few machines | M | [docs/TESTING.md](docs/TESTING.md) has a filled-in table |
| Crash reports you can read | Today there is only a log | S | After a crash JFP offers to open a pre-filled issue. Nothing is sent by itself |

## 0.6: The best TV player

| Item | Why | Size | Done when |
|---|---|---|---|
| Match the screen's refresh rate | 24p film without judder on a TV | M | 23.976 content switches the TV and switches back |
| Automatic HDR switch | Nobody should open Windows settings to watch a film | M | HDR goes on for HDR files and off afterwards |
| Surround passthrough | Dolby and DTS to the receiver | M | One switch, with a fallback when the receiver refuses |
| Night sound | Loud explosions, quiet voices | S | One switch in the sound menu |
| Sleep timer | It is a bedroom feature | S | End of this episode, 30, 60, 90 minutes |
| Kids' lock | Small hands on the remote | S | Hold OK for three seconds to turn it off |

## 0.7: Subtitles nobody else gets right

| Item | Why | Size | Done when |
|---|---|---|---|
| Choose another downloaded subtitle | The first match is not always the best | S | A list with release names |
| Automatic timing | Subtitles for another release drift | L | One button lines them up with the speech in the file |
| Two languages at once | For learners | S | Second track on top |
| Spoken subtitles | For people who can't read them | M | Uses the Windows voice, one switch |

## 0.8: From the phone and the network

| Item | Why | Size | Done when |
|---|---|---|---|
| Phone as remote | No app to install: scan a code, get buttons | L | Pairing with a one-time code, local network only, off by default |
| Send a file or link from the phone | "Look at this" | M | Same page, same pairing |
| Network folders | NAS in the home screen | M | Windows shares show up under *Play from* and wake the NAS |
| DLNA | TVs and older servers | M | Browse and play, never serve |

## 0.9: Reach

| Item | Why | Size |
|---|---|---|
| Stories in your language | Wikipedia has them in many; JFP asks only the English one | M |
| Screen reader and high-contrast support | The interface is drawn, so Windows can't read it yet | L |
| Linux release (Flatpak, AppImage) | It already builds and runs | M |
| Windows on ARM | mpv ships the engine | S |
| macOS | Needs its own window code | L |
| Search and A–Z jump in large folders | 500 films | S |

## 1.0: Boring, in the best way

- No known crash for 90 days
- Every item in the [hardware table](docs/TESTING.md) checked by someone other than the author
- Outside security review of the update and pairing code
- [OpenSSF Best Practices](https://www.bestpractices.dev) badge: passing
- The settings file and command line stay compatible from here on

## Ideas that need a champion

Picture-in-picture · music behind a slideshow · watch together · GIF and clip export · thumbnails on the timeline for the remote · posters for films (local files only) · intro detection without chapters · photos for film casts, with each photographer named

## Not planned

- **Accounts, ads, telemetry, recommendations.** Ever.
- **Converting, recording, streaming out.** VLC does it well.
- **A plug-in system.** Experts already have `mpv.conf`.
- **Breaking copy protection.**

Want something from this list sooner, or something that isn't on it? [Open a feature request](https://github.com/ben-bonobo/JFP/issues/new/choose). A thumbs-up on an existing one counts.
