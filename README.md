<p align="center"><img src="docs/img/banner.png" alt="JFP: Just F* Play. Open it, it plays, full screen, with the right subtitles."></p>

<p align="center">
  <a href="https://github.com/ben-bonobo/JFP/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ben-bonobo/JFP?color=8B5CF6&label=download"></a>
  <a href="https://github.com/ben-bonobo/JFP/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/ben-bonobo/JFP/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/ben-bonobo/JFP/actions/workflows/codeql.yml"><img alt="CodeQL" src="https://github.com/ben-bonobo/JFP/actions/workflows/codeql.yml/badge.svg?branch=main"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/ben-bonobo/JFP"><img alt="OpenSSF Scorecard" src="https://api.scorecard.dev/projects/github.com/ben-bonobo/JFP/badge"></a>
  <a href="LICENSE"><img alt="GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-8B5CF6"></a>
</p>

**JFP is a media player for Windows that does one thing: play.** Open a file and it fills the screen. Its subtitles are already on. When it ends, the next one starts. It works from the sofa with a remote, a gamepad or four arrow keys.

No ads, no account, no telemetry, no codec packs, no settings maze.

## Get it

| | File | For |
|---|---|---|
| **Install** | [**JFP-Setup.exe**](https://github.com/ben-bonobo/JFP/releases/latest/download/JFP-Setup.exe) | Opens your videos, music and pictures with JFP. Start menu, uninstaller, no admin rights |
| **Portable** | [JFP.exe](https://github.com/ben-bonobo/JFP/releases/latest/download/JFP.exe) | The whole player in one file. USB stick, TV PC, a friend's laptop |
| **Scoop** | `scoop bucket add jfp https://github.com/ben-bonobo/JFP`<br>`scoop install jfp/jfp` | The portable player, kept up to date from the command line |

Needs 64-bit Windows 10 (1809) or 11. Nothing else to install.

> **"Windows protected your PC"?** The files are not signed with a paid certificate yet, so SmartScreen warns about them. You can [check that a download really came from this source code](#trust-and-security), then choose *More info → Run anyway*.

<p align="center"><img src="docs/img/play.jpg" width="100%" alt="A film playing full screen with subtitles above a timeline and one row of controls"></p>

## What it does

- **Plays everything.** MKV, MP4, HEVC, AV1, VP9, DTS, TrueHD, FLAC, ISO, HEIC, AVIF: 80 file types, with graphics-card decoding. The engine is [mpv](https://mpv.io).
- **Opens full screen and keeps going.** A folder of photos becomes a slideshow, an album plays without gaps, and every codec is already inside.
- **Knows what an episode is.** *Skip intro*, *Next episode* at the credits, an episode list, and on to the next season. Links too: it finds the next episode's address on the same server.
- **Finds the subtitles.** Same name, same episode (`S01E02` or `1x02`), a `Subs` folder, or the only subtitle next to the only film. It never puts episode 3's subtitles on episode 2. [Missing ones can be downloaded](#missing-subtitles) in your languages.
- **Gets right-to-left right.** Hebrew files in the old Windows encoding are recognised from their text, and punctuation lands on the correct side.
- **Tells you what you're watching.** Press `I` for the story, the cast with their characters, what else you know them from, and the tropes. [More](#what-am-i-watching)
- **Your subtitles, your way.** 11 built-in fonts plus all of yours, 10 styles from a thin outline to neon, 7 colours, top to bottom, left to right. You see each choice on the film while you choose.
- **Plays what others give up on.** A file with holes, like an unfinished download, goes on behind the hole and tells you what it skipped.
- **Remembers.** Where you stopped (turn off *Settings → Resume videos* to always start at the beginning), which language you picked, how big you like the text. The home screen offers the next episode.
- **Speaks your language.** 15 of them, from Hebrew to Japanese, mirrored where people read from right to left. [Correct or add one](CONTRIBUTING.md#translations): it is one text file.
- **Made for the TV.** Large type, one clear highlight, safe margins, works with arrows + OK + Back.
- **One window.** Open another file while it runs and it plays there.
- **Updates itself.** It looks for a new version at start, fetches and checks it while you watch, and uses it the next time. One switch turns that off.

<table>
<tr><td><img src="docs/img/home.jpg" alt="Home screen: continue watching, media folders, settings"></td><td><img src="docs/img/browse.jpg" alt="Folder view with picture thumbnails and progress bars"></td></tr>
<tr><td><img src="docs/img/subs.jpg" alt="Subtitle menu with languages, size and timing"></td><td><img src="docs/img/music.jpg" alt="Music view with cover, title and artist"></td></tr>
<tr><td><img src="docs/img/style.jpg" alt="Subtitle settings with minus and plus buttons, beside the film"></td><td><img src="docs/img/hebrew.jpg" alt="Home screen in Hebrew, mirrored from right to left"></td></tr>
</table>

<sub>The films, songs and photos in these pictures are made up and were drawn for this page.</sub>

## Controls

Everything works with **arrows, OK and Back**. The rest is for speed. **`F1` shows this list in the player.**

| Do this | Keyboard | Gamepad | Mouse |
|---|---|---|---|
| Play / pause | `Space` `Enter` `K` | A, Start | Click |
| Stop video at 0:00 and keep it open | Media Stop key | | Stop button |
| Back 10 s / forward 10 s (hold: faster) | `←` `→`, `J` `L` | D-pad, stick | Drag the timeline |
| Back 5 s / forward 5 s | | | **Scroll on the film** |
| Controls, then buttons | `↓` | D-pad down | Move |
| Skip intro, next episode | `Enter` when the button shows | A | Click it |
| Episodes, or what's next | `E` | | Button |
| Story, cast and tropes | `I` | | Button |
| Previous / next file | `H` `N`, `PgUp` `PgDn` | LB RB | Forward button (next) |
| Next subtitles / on-off | `S` `C` / `V` | X | Button |
| Next sound track | `A` | | |
| Options | `O` `Tab` | Y | Button, right-click |
| Volume, mute | `+` `-`, `M` | Triggers | **Click, drag or scroll the volume bar** |
| Full screen | `F` `F11` | View | Double-click |
| Start over | `0` | | |
| Subtitle timing | `Z` `X` | | |
| Speed | `[` `]` | | |
| Frame by frame | `,` `.` | | |
| Rotate | `R` | | |
| Play a copied link or path | `Ctrl+V` | | Drop files |
| Scroll a menu | `PgUp` `PgDn` | | Wheel. It never changes what is selected |
| Back / quit | `Esc` / `Q` | B | Arrow, top left / `×`, top right |

Drop a subtitle file on a playing film to use it.

## What am I watching?

<img src="docs/img/info.jpg" width="100%" alt="A film playing beside a panel with its story, director and cast">

JFP works out which film or episode a file is from its name, its length, an IMDb number or a media library's `.nfo`. When it isn't certain it asks you once and remembers.

- **Shows:** [TVmaze](https://www.tvmaze.com). **Films:** [Wikidata](https://www.wikidata.org) and [Wikipedia](https://en.wikipedia.org). Free, open, no account.
- **Artwork:** Home checks for `Film-poster.jpg` or `Film.jpg` beside `Film.mkv` (PNG and WebP work too). With online lookups enabled, JFP also checks TVmaze and [Wikimedia Commons](https://commons.wikimedia.org) for posters. Cast portraits load as you scroll.
- **Tropes:** [All The Tropes](https://allthetropes.org), the open sister of TV Tropes. Examples stay hidden until you ask, because they are spoilers. The wiki turns some networks away; JFP then shows the film's themes and a link to TV Tropes.
- **IMDb** has no free service for apps, so JFP links to it.

It asks before the first lookup, and your home videos are never looked up by themselves. [PRIVACY.md](PRIVACY.md) says what is sent.

## Subtitles that look right

<img src="docs/img/styles.jpg" width="100%" alt="Four of the ten subtitle styles: yellow outline, comic, neon and purple box">

Press the subtitle button in the controls. Change font, style, colour, height, side, size and timing while the film plays. JFP keeps your choice for everything you watch.

The sound button shows the track count when there are alternatives. Open it to choose any track, including files like `Film.he.mka` beside `Film.mkv`.

## Missing subtitles

When a video has no subtitles in your language, JFP asks once whether it may look on [OpenSubtitles.com](https://www.opensubtitles.com). It checks every video for missing preferred languages, even short clips and videos in your language. Downloads stay available when subtitles are off. With more than five languages, choose *More* to see every track.

The service wants every app to carry a key. If Settings says *Needs a key*:

1. Choose that setting. The page where you [create a free key](https://www.opensubtitles.com/en/consumers) opens.
2. Copy the key and choose the setting again. JFP takes it from the clipboard. Done.

The key is kept in `opensubtitles.key` next to your other settings.

Free keys have a daily limit, set by the service. [PRIVACY.md](PRIVACY.md) says exactly what is sent.

## Portable, and your own settings

- JFP keeps its settings in `%LOCALAPPDATA%\JFP`. Make a folder called **`JFP-data`** next to `JFP.exe` and everything stays there instead. That folder and the exe are the whole installation.
- Drop `.ttf` or `.otf` files into its `fonts` folder and they appear in the subtitle menu.
- Experts can add `mpv.conf` to that folder; every [mpv option](https://mpv.io/manual/stable/#options) works.
- Share it: *Share JFP* on the home screen shows a code to scan.

## Trust and security

A media player opens files from everywhere, so this is taken seriously. [SECURITY.md](SECURITY.md) has the threat model.

- **Check a download.** Every release is built in public by GitHub Actions and carries a signed build record:
  ```
  gh attestation verify JFP-Setup.exe --repo ben-bonobo/JFP
  ```
  `SHA256SUMS.txt` is attached to each release too.
- **Updates are signed.** JFP installs an update only when it carries a valid signature from JFP's own release key, kept apart from the files on GitHub. [SECURITY.md](SECURITY.md#the-release-key) shows how to check one by hand.
- **Nothing phones home.** One request to GitHub at start to look for a new version, and you can turn it off. Films, shows and subtitles are looked up only after you said yes. [PRIVACY.md](PRIVACY.md) lists every connection.
- **Files can't pull strings.** No scripts, no helper programs, no links from one file to another. File names can't style or break the interface.
- **The engine is pinned.** The official mpv build, fixed by SHA-256, unpacked and checked before use.
- **Checked on every change.** Real files in a real window on Windows, install and uninstall, dependency audit, CodeQL.

## When another player is the better choice

- **VLC**: convert files, stream to the network, record, plugins, macOS and phones.
- **mpv**: you want to script everything yourself.
- **Plex, Jellyfin**: a library with posters that several devices share.

JFP does none of that on purpose.

## Build it

```powershell
git clone https://github.com/ben-bonobo/JFP; cd JFP
./scripts/fetch-engine.ps1          # the pinned mpv build
cargo build --release               # needs Rust and the Visual Studio C++ build tools
```

[CONTRIBUTING.md](CONTRIBUTING.md) has the tests and the house rules, [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains the code in two minutes, and the [ROADMAP](ROADMAP.md) shows what comes next. Linux builds and runs too (with the system's libmpv), but is not released yet.

## Questions

<details><summary><b>Why is the file over 50 MB?</b></summary>Every codec is inside it. That is why there is nothing else to install.</details>
<details><summary><b>Does it do HDR?</b></summary>The engine passes HDR to the display when Windows HDR is on and converts it otherwise. This comes from mpv and has not been measured on a range of TVs yet; reports are welcome.</details>
<details><summary><b>Do I need codecs?</b></summary>No. They are all in the file, and a check on every change proves it. Newer ones arrive with JFP's own updates, so nothing is ever downloaded from a third site.</details>
<details><summary><b>Why doesn't "Skip intro" always show?</b></summary>JFP reads the chapters in the file. When they don't name the intro, there is nothing to go by.</details>
<details><summary><b>How do I make it the default player?</b></summary>The installer does it. Where you chose another player before, Windows wants to hear it from you, so JFP opens that page: pick JFP and click <i>Set default</i>. Later: Settings → Make JFP the default player.</details>
<details><summary><b>How do I remove it?</b></summary>Windows Settings → Apps → JFP → Uninstall. For the portable version, delete the file and <code>%LOCALAPPDATA%\JFP</code>.</details>

## Licence

[GPL-3.0-or-later](LICENSE). JFP stands on [mpv](https://mpv.io), [FFmpeg](https://ffmpeg.org) and others, listed in [THIRD_PARTY.md](THIRD_PARTY.md). JFP is not affiliated with them or with VideoLAN.
