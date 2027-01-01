# Third-party software

JFP is GPL-3.0-or-later. `JFP.exe` contains:

| Part | Licence | Source |
|---|---|---|
| mpv 0.42.0, as `libmpv-2.dll`, with FFmpeg, libplacebo, libass and the libraries they use | GPL-3.0 as built | [Binary used](https://github.com/mpv-player/mpv/releases/tag/v0.42.0), [mpv source](https://github.com/mpv-player/mpv/tree/v0.42.0), [build scripts with the exact versions of every library](https://github.com/mpv-player/mpv/tree/v0.42.0/ci) |
| JFP Sans: [Rubik](https://github.com/googlefonts/rubik), fixed at two weights with even-width digits, renamed | [OFL 1.1](assets/fonts/OFL.txt) | `assets/fonts` |
| Subtitle fonts, unchanged from [Google Fonts](https://fonts.google.com): Heebo, Assistant, Varela Round, Fredoka, Miriam Libre, Frank Ruhl Libre, Secular One, Suez One, Amatic SC | [OFL 1.1](assets/fonts/OFL.txt), with each copyright line | `assets/fonts` |
| Rust crates | MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, CDLA-Permissive | [Cargo.lock](Cargo.lock) lists each one; `cargo deny check licenses` verifies them on every change |

JFP can show text from [TVmaze](https://www.tvmaze.com) (CC BY-SA 4.0), [Wikipedia](https://en.wikipedia.org) (CC BY-SA 4.0), [Wikidata](https://www.wikidata.org) (CC0) and [All The Tropes](https://allthetropes.org) (CC BY-SA 4.0), named and linked where it appears. It uses nothing from IMDb or TV Tropes, and only links to them.

JFP can fetch subtitles from [OpenSubtitles.com](https://www.opensubtitles.com) through its public API. Its content belongs to its authors and its use follows its own terms.

`JFP-Setup.exe` is made with [Inno Setup](https://jrsoftware.org/isinfo.php).

**Source for the GPL parts:** the links above. If one stops working, [open an issue](https://github.com/ben-bonobo/JFP/issues) and the source will be provided.

mpv, FFmpeg, VLC and other names belong to their owners. JFP is not affiliated with or endorsed by them.
