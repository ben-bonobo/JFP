# Opens the real window, plays real files with real key presses, and checks what the player reports.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$work = Join-Path ([IO.Path]::GetTempPath()) "jfp smoke $(Get-Random)"   # the space is deliberate
New-Item -ItemType Directory "$work\JFP-data", "$root\shots" -Force | Out-Null
Copy-Item $Exe "$work\JFP.exe"
Copy-Item "$root\tests\media" "$work\media" -Recurse
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$app = "$work\JFP.exe"
$shots = Resolve-Path "$root\shots"

function Play([string]$name, [string]$steps, [string]$target, [int]$snap) {
  $a = @('--script', "`"$steps`"")
  if ($target) { $a += "`"$work\media\$target`"" }
  $p = Start-Process $app -ArgumentList $a -PassThru
  $null = $p.Handle   # keeps the exit code readable
  if ($snap) {
    # A picture of the desktop: what a person would see, also while nothing plays.
    Start-Sleep $snap
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = [Drawing.Bitmap]::new($b.Width, $b.Height)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    $bmp.Save("$shots\desktop-$($name -replace '\W+', '-').png")
  }
  $done = $p.WaitForExit(120000)
  if (-not $done) { $p.Kill() }
  if (-not $done -or $p.ExitCode) {
    if (Test-Path "$work\JFP-data\JFP.log") { Get-Content "$work\JFP-data\JFP.log" } else { 'no log' }
    throw $(if ($done) { '{0} failed with 0x{1:X8}' -f $name, $p.ExitCode } else { "$name timed out" })
  }
  "ok  $name"
}

Play 'home screen' "wait 14; expect idle-active == true; quit" -snap 8
# Local poster and a cached, synthetic cast portrait. The test makes no request for artwork.
$film = "$work\media\Harbor.2021.mkv"
Copy-Item "$work\media\Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv" $film
$art = "$work\media\Harbor.2021-poster.png"
$bmp = [Drawing.Bitmap]::new(200,300)
$graphics = [Drawing.Graphics]::FromImage($bmp)
$graphics.Clear([Drawing.Color]::Teal)
$graphics.FillEllipse([Drawing.Brushes]::Gold,40,50,120,120)
$graphics.Dispose()
$bmp.Save($art,[Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
$cache = "$work\JFP-data\info"
New-Item -ItemType Directory -Force $cache | Out-Null
function ArtKey([string]$s) {
  [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($s))).Substring(0,24).ToLowerInvariant()
}
$url = 'https://static.tvmaze.com/test-portrait.jpg'
Copy-Item $art "$cache\$(ArtKey $url).jpg"
@{id='wikidata:Q1';title='Harbor';cast=@(@{id='tvmaze:1';name='Alex Sky';photo=$url})} | ConvertTo-Json -Depth 5 | Set-Content "$cache\$(ArtKey '1|harbor|Some(2021)|None').json"
@{items=@{$film=@{pos=25;dur=150;at=1}};prefs=@{info_online=$false;sub_online=$false}} | ConvertTo-Json -Depth 5 | Set-Content "$work\JFP-data\state.json"
Play 'poster and settings' "wait 7; quit" -snap 5
Play 'cast and tropes' "expect time-pos > 0.5; key p; key i; wait 1; shot $shots\cast.png; do set fullscreen no; do set geometry 640x480; wait 1; shot $shots\cast-small.png; quit" 'Harbor.2021.mkv'
Remove-Item $film,$art,"$work\JFP-data\state.json"
# Nothing to download later: every codec people meet is in the engine.
Play 'all codecs are inside' "decodes h264 hevc av1 vp9 vp8 vvc mpeg1video mpeg2video mpeg4 msmpeg4v3 h263 vc1 wmv3 wmv2 flv1 vp6f theora prores dnxhd mjpeg rv40 cinepak dvvideo ffv1 aac aac_latm ac3 eac3 dts truehd mlp mp3 mp2 flac opus vorbis alac ape wavpack tta wmav2 wmapro wmalossless amr_nb amr_wb cook atrac3 dsd_lsbf adpcm_ms pcm_s16le pcm_s24le webp png gif tiff bmp; quit"
Play 'HEVC 10-bit + AC3, Hebrew subtitles by hand' "expect time-pos > 0.5; key s; key s; expect current-tracks/sub/lang == he; expect sub-text has 3; wait 1.9; shot $shots\hebrew.png; key DOWN; wait 0.5; shot $shots\controls.png; key o; wait 0.4; shot $shots\options.png; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
Play 'next episode, its subtitles, broken file, back to folder' "expect time-pos > 0.5; key n; expect path has S01E02; expect current-tracks/sub/external == true; expect idle-active == true; wait 12; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv' -snap 24
Play 'music with cover' "expect time-pos > 0.5; wait 0.5; shot $shots\music.png; quit" 'Music\01 First Light.flac'
Play 'wheel, volume bar, pointer' "expect time-pos > 0.5; mouse .3 .8; wait .4; at-volume .9; wait .4; key WHEEL_DOWN; key WHEEL_DOWN; expect volume < 91; at-volume .3; wait .3; click; expect volume < 60; mouse .5 .4; expect cursor-autohide == always; key WHEEL_UP; quit" 'Music\01 First Light.flac'
Play 'help and options' "expect time-pos > 0.5; key F1; wait 0.6; shot $shots\help.png; key ESC; wait 0.3; key o; wait 0.6; shot $shots\menu.png; key ESC; wait 0.3; key i; wait 2; shot $shots\about.png; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
Play 'menus scroll, the film stays' "expect time-pos > 0.5; key p; expect pause == true; key F1; wait 0.5; key WHEEL_DOWN; key WHEEL_DOWN; key WHEEL_DOWN; key WHEEL_DOWN; key PGDWN; wait 0.5; expect time-pos < 5; expect path has S01E01; shot $shots\help-scrolled.png; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
Play 'the last jump wins' "expect time-pos > 0.5; key l; key l; key HOME; wait 1; expect time-pos < 4; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
# The subtitle menus by keyboard in a mirrored interface: right is less, left is more.
Set-Content "$work\JFP-data\state.json" '{"prefs":{"lang":"he","hinted":true,"info_online":false,"sub_online":false}}'
Play 'Hebrew interface, subtitle size' "expect time-pos > 0.5; key p; key F1; wait 0.5; shot $shots\hebrew-help.png; key ESC; wait 0.3; subtitle-settings; wait 0.5; key LEFT; key LEFT; wait 0.3; expect sub-scale > 1.15; key RIGHT; wait 0.3; expect sub-scale < 1.15; shot $shots\hebrew-style.png; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
Remove-Item "$work\JFP-data\state.json"
$dub = "$work\media\Night Shift\Night.Shift.S01E01.Pilot.1080p.fr.flac"
Copy-Item "$work\media\Music\01 First Light.flac" $dub
Play 'separate audio track' "expect time-pos > 0.5; expect track-list has fr.flac; key p; key DOWN; wait 0.4; shot $shots\alternate-audio.png; subtitle-settings; wait 0.5; shot $shots\menu-grid.png; do set fullscreen no; do set geometry 640x480; wait 1; shot $shots\menu-grid-small.png; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
Remove-Item $dub
Play 'video Stop resets and stays open' "expect time-pos > 1; key STOP; expect pause == true; expect time-pos < 0.5; expect path has S01E01; key p; expect time-pos > 0.5; quit" 'Night Shift\Night.Shift.S01E01.Pilot.1080p.mkv'
# A minute of film with zeros where seconds 18 to 39 should be, like an unfinished download. It must not wait there.
Copy-Item "$root\tests\damaged" "$work\media\Damaged" -Recurse
Play 'damaged film goes on behind the hole' "expect time-pos > 1; do seek 15 absolute+exact; expect time-pos > 38; expect time-pos < 50; wait 0.5; shot $shots\damaged.png; quit" 'Damaged\Hole.2020.mp4'
Remove-Item "$work\media\Damaged" -Recurse
Play 'photos advance' "expect path has Coast 1; wait 1; shot $shots\photo.png; expect path has Coast 2; quit" 'Photos\Coast 1.jpg'
Play 'whole folder' "expect path has First; expect time-pos > 0.5; quit" '.'
if (-not (Test-Path "$work\JFP-data\engine")) { throw 'portable mode did not keep its files next to the exe' }
'ok  portable: everything stayed in JFP-data'
