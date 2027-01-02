# Changelog

Newest first. Versions follow [semantic versioning](https://semver.org).

## Unreleased

- Show up to five sound tracks and reveal the rest with More. Remove the track count from the sound button.

## 0.4.2

- Show actor portraits directly in the cast list. Try Wikimedia Commons and Wikipedia for films and TVmaze for shows.
- Look for posters beside videos and online on the home screen. Keep the video preview when artwork is missing.
- Put Tropes first in the information menu, with a search fallback for unmatched titles.
- Use a gear for Settings and playback options.

## 0.4.1

- Stop pauses video at the beginning. Settings → Resume videos controls whether reopening continues playback.
- The sound button shows available tracks, including matching audio files beside a video.
- Check missing subtitle languages on every video after consent. Show five languages first and expand with More.
- Menu buttons share fixed columns. Actor details show a portrait when available.

## 0.4.0

JFP in your language.

**Languages**
- The interface speaks 15 languages: English, Hebrew, Arabic, Spanish, Portuguese, French, German, Italian, Russian, Polish, Turkish, Hindi, Chinese, Japanese and Korean. Pick one in *Settings*, at the top. English is the default
- Hebrew and Arabic turn the whole interface around. The timeline still runs from left to right
- Each language is one text file, so a correction is a one-line change

**Menus**
- Subtitles have two menus now: which language to show, and how it looks
- Values have buttons you can see: minus and plus for numbers, arrows for choices, switches for on and off. Clicking on *Size* no longer makes it grow
- Languages are picked from a list instead of one by one

**Fixed**
- Badly damaged films: after a dozen broken places in a row JFP stopped looking for whole pictures, for the rest of the film
- The graphics card is taken back only after ten calm seconds, not in the middle of the damage

## 0.3.1

Menus that behave.

**Menus and buttons**
- Close, minimise and window buttons in the top right corner, and a Back arrow in every menu and over every film
- A Stop button that closes the film and goes to the home screen
- The wheel scrolls menus and no longer changes what is selected
- *Read it all* opens the whole story in place, and scrolls
- A shorter home screen: what you were watching, then Videos, Music, Pictures, Downloads and This PC. Settings moved to the corner

**Playing**
- Scrolling through a film adds up to one clean jump instead of a chain of small ones
- **Damaged files play on.** An unfinished download has holes in it. JFP used to stand still at the first one; now it goes on with the next whole picture, says how much it skipped, and doesn't mark the film as watched
- One broken spot no longer costs you the graphics card for the rest of the film
- A film that stands still for any other reason is noticed: JFP nudges it, then tries without the graphics card, and writes what it saw to `JFP.log`

**Also fixed**
- Scrolling or double-clicking in a menu could move the film behind it, or skip to another one
- Long stories made the player stutter

**Trust**
- Updates are signed with JFP's own key. The player refuses an update without a valid signature, and the signature names the version, so an old file can't come back as a new one
- `scripts/owner-setup.ps1` checks everything before it changes anything, stops at the first failed step, and turns on Dependabot alerts before its fixes
- CI proves on every change to `main` that the release key is one the player trusts

**Install**
- Scoop: `scoop bucket add jfp https://github.com/ben-bonobo/JFP`, then `scoop install jfp/jfp`
- winget manifests are ready in `packaging/winget`, to be submitted to Microsoft's catalogue

**Subtitles**
- Episodes named with season and episode as two words (`Show.S01.E02`, `Show S01 E02`) are recognised: they get their own subtitles, never a neighbour's, and the next episode follows the right season

## 0.3.0

What am I watching?

- **Story, cast and characters** of the film or episode, beside it while it plays: `I`, or the new button. With photos for shows, and what else each person was in
- **Recognises files** by name and year, season and episode, an IMDb number in the name or a media library's `.nfo`, the length of the film, and its fingerprint if you use OpenSubtitles
- **Certain or silent:** when JFP isn't sure it shows the candidates. Pick once and it remembers, for a whole show at a time
- **Tropes:** the list from All The Tropes, what each one means, and how the film uses it, hidden until you ask. Opens the page on TV Tropes too. All The Tropes turns some networks away; then you see the film's themes instead
- Links to IMDb, Wikipedia and TVmaze
- The home screen tells the story of what you would continue
- One question covers looking things up and finding subtitles. Home videos are never looked up by themselves

## 0.2.0

Feels like streaming, looks like JFP.

**Watching**
- Skip intro, skip recap and next episode buttons, from the file's chapters
- Episodes continue into the next season's folder, and links continue to the next episode's address
- Episode list in the controls (`E`)
- Downloads missing subtitles in your languages from OpenSubtitles, after asking once. Needs a free key for now, see the README
- Updates itself at start, quietly, and runs the new version the next time

**Look**
- New icon, yellow and purple on a dark night purple, and a home screen with your last film on top
- The shade behind the controls is smooth: no more stripes
- Menus stand beside the film instead of covering it

**Subtitles**
- 11 built-in fonts, most with Hebrew, every font in Windows, and any font file you drop in the `fonts` folder
- 10 styles, 7 colours, 5 heights and 3 sides, shown live on the film

**Mouse**
- Scrolling on the film goes back and forward; scrolling on the volume bar changes the volume
- A volume control you can click, drag, scroll or reach with the arrows
- The pointer hides after two seconds

**Windows**
- Installing makes JFP the player for its file types. Windows asks you to confirm types you already chose a player for. Removing JFP puts the old choices back
- All shortcuts in one list: `F1`

**Fixed**
- A film that breaks halfway is no longer offered under *Continue watching*, and keeps its place
- Changing shuffle during the last file no longer leaves an empty screen at its end
- Every unfinished film is offered, not one per folder

## 0.1.1

- "Continue" no longer offers an episode that could not be played
- The installer is 64-bit and a little clearer
- Every release now proves that the previous version can update itself to it

## 0.1.0

The first release.

- Opens full screen and plays video, music and photos, with hardware decoding. Engine: mpv 0.42
- Plays the next episode, song or photo by itself; skips files that are broken
- Finds subtitles by name, episode, `Subs` folder or content, and picks your language
- Reads Hebrew subtitles in the old Windows encoding
- Home screen with continue watching, folders with thumbnails, progress and watched marks
- Works with a remote, gamepad, keyboard, mouse and touch
- Seek previews, subtitle size and timing, speed, rotate, fill, repeat, shuffle
- Installer without admin rights, one-file portable version, in-app updates, share code
