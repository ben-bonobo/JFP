# Privacy

JFP has no account, no analytics, no advertising and no crash reporting. What you watch stays on your computer.

## Connections JFP makes

| When | To | What is sent | Turn it off |
|---|---|---|---|
| At start | `api.github.com` | A request for the latest release. GitHub sees your IP address and the JFP version | Settings → *Update by itself* |
| When there is a new version | `github.com` and its download servers | A request for the new file | The same switch |
| When a video has no subtitles in your language, **after you said yes once** | `api.opensubtitles.com` and its download servers | The title, season and episode, or the year, a fingerprint of the file (from its size and 128 KB of it) and your languages | Settings → *Download missing subtitles* |
| When you play or continue a film or show whose name says what it is, **after you said yes once**; or when you press `I` | `api.tvmaze.com`, `static.tvmaze.com` (photos), `www.wikidata.org`, `en.wikipedia.org` | The title and year, season and episode, or an IMDb number | Settings → *Look up films and shows* |
| When Home shows a recognized video and lookups are enabled | `api.tvmaze.com`, `static.tvmaze.com`, `www.wikidata.org`, `en.wikipedia.org`, `upload.wikimedia.org` | Provider ID or poster filename and thumbnail request | Settings → *Look up movies and shows* |
| When you view the cast or open an actor | `api.tvmaze.com`, `static.tvmaze.com`, `www.wikidata.org`, `en.wikipedia.org`, `upload.wikimedia.org` | Actor ID, article title and thumbnail request | Skip cast details |
| When you open *Tropes* or follow its title search | `allthetropes.org`, `www.wikidata.org` | The title, and the tropes you open | Don't open it |
| When you open a link | The address you opened | What any player sends to fetch a stream | Don't open it |
| When that link is an episode | The same server | A question whether the next episode's address exists | Settings → *Play the next file* |

Nothing else. Files are never uploaded. JFP asks before it looks up anything, and "Never" means never. A name like `Holiday in Rome.mp4` has no year or episode, so it is not sent anywhere unless you press `I`.

## What JFP stores

In `%LOCALAPPDATA%\JFP`, or in `JFP-data` next to the exe:

| File | Contents |
|---|---|
| `state.json` | Your settings, and for videos and long recordings: path, position, date. Links are kept without the part after `?`, where passwords hide |
| `thumbs` | Small pictures of files you browsed |
| `subs` | Downloaded subtitles |
| `info` | Stories, cast and photos that were looked up, and your choices |
| `opensubtitles.key` | Your own key, if you added one |
| `JFP.log` | Problems, with file names. Look through it before you attach it to an issue |
| `engine`, `fonts` | Parts of the player, and fonts you added |

Delete the folder to forget everything. The uninstaller offers to do it.
