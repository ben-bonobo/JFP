# Changelog

Newest first. Versions follow [semantic versioning](https://semver.org).

## Unreleased

**Trust**
- Updates are signed with JFP's own key. The player refuses an update without a valid signature, and the signature names the version, so an old file can't come back as a new one

**Install**
- Scoop: `scoop bucket add jfp https://github.com/ben-bonobo/JFP`, then `scoop install jfp/jfp`
- winget manifests are ready in `packaging/winget`, to be submitted to Microsoft's catalogue

**Fixed**
- Episodes named with season and episode as two words (`Show.S01.E02`, `Show S01 E02`) are recognised: they get their own subtitles, never a neighbour's, and the next episode follows the right season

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
