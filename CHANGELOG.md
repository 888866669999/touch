# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- Simplified Chinese. Under General, **Language** offers Follow system language, English and 简体中文. Follow
  system language uses 简体中文 when the Windows display language is Simplified Chinese and English for anything
  else. The settings window and the tray menu switch at once, and the choice is kept in `ui.json` next to your
  settings. (#9, by @888866669999)
- **Vertical scroll** as a continuous action for edges and twists, next to horizontal scroll.
- **Start with Windows** keeps working after Touch is moved or rebuilt. The Run entry is rewritten to the running
  executable at startup, turning the setting on or off in Settings updates the tray menu right away, and path
  quoting is covered by a test.
- Internal: the engine reports config problems and update failures as typed values so the UI can translate them.
  (`skip-changelog` for the refactor itself; the visible result is the language setting.)

## [0.2.0] - 2026-12-05

### Added

- Updates from inside Touch. It checks GitHub once a day, never on a metered connection, and shows a new version in
  the tray menu and under General in Settings. **Update and restart** downloads the setup program, checks it against
  the release's `SHA256SUMS.txt`, and installs it. Turn checks off under General. (#4)

### Fixed

- Multi-finger gestures on touchpads that report several fingers per HID report (hybrid/parallel mode). Only the
  first finger of each report was read, so 3-, 4- and 5-finger gestures never fired on those pads. (#1, by @SABERBIRD)

## [0.1.0] - 2026-11-02

First release.

- Gestures: edge slides on all four edges, corner holds in all four corners, 3/4-finger swipes and taps, 4-finger
  twist, 5-finger pinch and twist, optional 3-finger drag.
- Actions: presets, custom keyboard shortcuts, launch app/file, open URL, and continuous volume, brightness, seek,
  horizontal scroll, zoom, tabs, desktops or custom shortcut pairs.
- GPUI settings window following the Windows theme, with live gesture feedback and a Test button.
- Warnings when Windows' own 3/4-finger gestures would also run.
- Tray icon with pause, start with Windows and quit; per-user NSIS installer and MSI.

[0.2.0]: https://github.com/SumirSeth/touch/releases/tag/v0.2.0
[0.1.0]: https://github.com/SumirSeth/touch/releases/tag/v0.1.0
