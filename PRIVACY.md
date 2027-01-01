# Privacy

JFP has no account, no analytics, no advertising and no crash reporting. What you watch stays on your computer.

## Connections JFP makes

| When | To | What is sent | Turn it off |
|---|---|---|---|
| Once a day at start | `api.github.com` | A request for the latest release. GitHub sees your IP address and the JFP version | Settings → *Look for updates daily* |
| When you choose to update | `github.com` and its download servers | A request for the new file | Don't update |
| When you open a link | The address you opened | What any player sends to fetch a stream | Don't open it |

Nothing else. Local files are never uploaded, looked up or identified.

## What JFP stores

In `%LOCALAPPDATA%\JFP`, or in `JFP-data` next to the exe:

| File | Contents |
|---|---|
| `state.json` | Your settings, and for videos and long recordings: path, position, date |
| `thumbs` | Small pictures of files you browsed |
| `JFP.log` | Problems, with file names. Look through it before you attach it to an issue |
| `engine`, `fonts` | Parts of the player |

Delete the folder to forget everything. The uninstaller offers to do it.
