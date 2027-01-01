# What has been tested

## On every change, by CI (Windows Server 2025, software graphics)

Home screen · HEVC 10-bit with AC3 · H.264 with DTS · FLAC with cover · photos advancing · every common codec present in the engine · wheel, volume bar and pointer · menus that scroll without moving the film or the selection · Stop, Back and Close by mouse · every text in every language present, with its numbers and names · the interface in Hebrew · Hebrew subtitles in windows-1255 · subtitles by episode tag · next episode · a film with 21 seconds of it missing plays on · broken file skipped · whole folder · portable mode · silent install, default player for free types, old defaults restored, Start menu, uninstall · after a release: the previous version updates itself

Weekly and when its code changes: TVmaze, Wikidata and Wikipedia still answer as expected.

## By hand or not yet

CI has no TV, sound card, gamepad or graphics card. Help fill this in: [report a hardware test](https://github.com/ben-bonobo/JFP/issues/new?template=hardware.yml).

| What | Status |
|---|---|
| Hardware decoding: NVIDIA | RTX 40 series, 0.3.0: 9 films played and jumped through without an error. 4K HEVC 10-bit, HDR10, Dolby Vision profile 8, 1080p HEVC and H.264 |
| Hardware decoding: AMD, Intel | Wanted |
| HDR10 and Dolby Vision on a TV | Wanted |
| Xbox and PlayStation gamepads | Wanted |
| Windows remotes, media keys | Wanted |
| Two displays, *Show on* setting | Wanted |
| Touch screen | Wanted |
| 4K at 150% and 200% scaling | Wanted |
| Files on a NAS | Wanted |
| All The Tropes from a home connection | Wanted. It turns CI's servers away |
| OpenSubtitles with a real key | Wanted. Tested against a stand-in server |
