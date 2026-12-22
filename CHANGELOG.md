# Changelog

Every version of KhotKhot, newest first. New features raise the middle number, and fixes raise the last one.

## [0.7.0] - 2026-12-22

> Knows when to be quiet. Clicks along with your mouse.

### New features

- **Mouse click sounds**\
  The left, right and middle buttons can click too. Each click plays from the pointer's place on the screen.

- **Only with headphones**\
  KhotKhot stays silent while the sound goes to speakers, so only you hear it.

- **Quiet during calls**\
  Silent while any app uses the microphone. KhotKhot asks Windows whether a microphone is in use, and never listens to it.

- **Quiet while music plays**\
  Silent during songs and videos, in players and in browsers. The window says why it is quiet.

- **Change the sound from any program**\
  <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>PgDn</kbd> goes to your next favorite, and <kbd>PgUp</kbd> to the one before. A message beside the tray names it.

- **Clean the keyboard**\
  Holds back every key for a minute while you wipe. The mouse keeps working, and the keys always come back by themselves.

### Improvements

- **A new Extras page**\
  The switches above are in **Settings > Extras**. They are all off at first.

- **A new README**\
  With pictures of the app, a quick overview and every setting in one table.

## [0.6.5] - 2026-12-22

> The first public release.

### New features

- **One file, 200 sounds**\
  `KhotKhot.exe` needs no installer and no internet connection.

- **Open source**\
  The source code is public, with the license of every recording and library.

<details>
<summary><b>Before the first release</b></summary>
<br />

These versions were not published. They show how the app grew.

| Version | Date | What changed |
| --- | --- | --- |
| 0.6.4 | 2026-12-22 | A simpler About page |
| 0.6.3 | 2026-12-22 | New logo, with a simpler drawing for the tray |
| 0.6.0 to 0.6.2 | 2026-12-22 | Rounded screen corners |
| 0.5.1 | 2026-12-22 | Much less echo in stereo, and sounds no longer lean to one side |
| 0.5.0 | 2026-12-22 | Each key plays from its place, and the drawn keyboard has no gaps |
| 0.4.0 to 0.4.2 | 2026-12-22 | A compact keyboard with a row of F keys |
| 0.3.0 and 0.3.1 | 2026-12-22 | An About page |
| 0.2.0 | 2026-12-21 | The first version in Rust, with sounds by type, favorites, stereo, themes, quiet apps and your own sounds |

</details>

[0.7.0]: https://github.com/genway/khotkhot/releases/tag/v0.7.0
[0.6.5]: https://github.com/genway/khotkhot/releases/tag/v0.6.5
