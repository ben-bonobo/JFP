
---
**Which file?** `JFP-Setup.exe` installs JFP for you. `JFP.exe` is the whole player in one file: put it anywhere and open it.

Windows may say "Windows protected your PC" because the files are not signed with a paid certificate yet. Check the download first, then choose *More info → Run anyway*:

```
gh attestation verify JFP-Setup.exe --repo ben-bonobo/JFP
```
