# winget

These files describe JFP for `winget install ben-bonobo.JFP`. winget reads them from Microsoft's
[winget-pkgs](https://github.com/microsoft/winget-pkgs) repository, so they have to be sent there once:

```powershell
winget install Microsoft.WingetCreate
wingetcreate submit packaging\winget
```

`wingetcreate` asks you to sign in to GitHub and opens the pull request from your account. Microsoft's checks and a
moderator then accept it, usually within a few days. After that, `./scripts/bump-packages.sh x.y.z` followed by the
same `submit` sends a new version. JFP updates itself either way, so winget only needs a new version now and then.
