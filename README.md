<a name="readme-top"></a>

<br />
<div align="center">
  <img src="docs/readme/icon.png" alt="KhotKhot logo" width="96" height="96">
  <h1>KhotKhot</h1>
  <p>
    Mechanical keyboard sounds for every program, on Windows, Mac and Linux.
    <br />201 sounds inside, and it lives quietly in the tray.
  </p>
  <p>
    <a href="https://github.com/genway/khotkhot/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/genway/khotkhot?label=release&style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="https://github.com/genway/khotkhot/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/genway/khotkhot/total?label=downloads&style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="#getting-started"><img alt="Windows, Mac and Linux" src="https://img.shields.io/badge/for-windows%20%7C%20mac%20%7C%20linux-ff5a14?style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="#build-from-source"><img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-rust-ff5a14?style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-ff5a14?style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
  </p>
  <p>
    <a href="https://github.com/genway/khotkhot/releases/latest"><b>Download</b></a>
    &nbsp;·&nbsp; <a href="#features">Features</a>
    &nbsp;·&nbsp; <a href="CHANGELOG.md">Changelog</a>
    &nbsp;·&nbsp; <a href="https://github.com/genway/khotkhot/issues">Report a problem</a>
  </p>
</div>

<br />

<img src="docs/readme/banner.png" alt="The KhotKhot window with pictures of switches, a volume knob and its drawn keyboard" width="100%">

<details>
  <summary>Table of contents</summary>
  <ol>
    <li><a href="#about-the-project">About the project</a></li>
    <li>
      <a href="#features">Features</a>
      <ul>
        <li><a href="#sound-library">Sound library</a></li>
        <li><a href="#stereo-by-key">Stereo by key</a></li>
        <li><a href="#keystrokes-on-the-screen">Keystrokes on the screen</a></li>
        <li><a href="#smart-silence">Smart silence</a></li>
        <li><a href="#your-own-sounds">Your own sounds</a></li>
        <li><a href="#themes">Themes</a></li>
      </ul>
    </li>
    <li><a href="#getting-started">Getting started</a></li>
    <li><a href="#using-khotkhot">Using KhotKhot</a></li>
    <li><a href="#privacy">Privacy</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#acknowledgments">Acknowledgments</a></li>
  </ol>
</details>

## About the project

KhotKhot (খটখট, the Bangla word for a clatter) gives the keyboard you already own the sound of one you wish you had. Type in any program and hear a Cherry MX, a Topre or an old typewriter.

It is a native app written in Rust, for Windows, Mac and Linux. There is no account and no background service. Every sound is inside, so it works without the internet.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Features

<details>
<summary>Quick overview</summary>
<br />
<table>
  <thead>
    <tr>
      <th width="220">Feature</th>
      <th width="780">Description</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><b>Sound library</b></td>
      <td>201 sounds in ten types, with favorites and a sample button on each.</td>
    </tr>
    <tr>
      <td><b>Stereo by key</b></td>
      <td>Each key plays from its own place, with an optional room around it.</td>
    </tr>
    <tr>
      <td><b>Mouse sounds</b></td>
      <td>A real Razer mouse: five buttons and the wheel, from the place of the pointer.</td>
    </tr>
    <tr>
      <td><b>Keystrokes on the screen</b></td>
      <td>Shows pressed keys for lessons and recordings, in sixteen styles and any color.</td>
    </tr>
    <tr>
      <td><b>Mouse highlight</b></td>
      <td>A shape around the pointer, with ripples on clicks.</td>
    </tr>
    <tr>
      <td><b>Mouse cursors</b></td>
      <td>18 cursors in any size and color. Only on Windows.</td>
    </tr>
    <tr>
      <td><b>Smart silence</b></td>
      <td>Quiet in chosen apps, during calls, while music plays or without headphones.</td>
    </tr>
    <tr>
      <td><b>Your own sounds</b></td>
      <td>Add recordings, or packs made for Mechvibes.</td>
    </tr>
    <tr>
      <td><b>Themes</b></td>
      <td>Three looks, four keyboards and 11 themes, with Mica and Acrylic on Windows 11.</td>
    </tr>
    <tr>
      <td><b>Keyboard cleaning</b></td>
      <td>Hold back every key for a minute while you wipe.</td>
    </tr>
    <tr>
      <td><b>Shortcuts</b></td>
      <td>Turn sounds on or off, and change the sound, from any program.</td>
    </tr>
    <tr>
      <td><b>Updates</b></td>
      <td>Check for a new version in the app. On Windows it can also install new versions by itself.</td>
    </tr>
    <tr>
      <td><b>Accessible</b></td>
      <td>Every control works from the keyboard and has a name for screen readers.</td>
    </tr>
  </tbody>
</table>
</details>

<img src="docs/readme/sound-library.png" alt="Lists of thocky and retro sounds" width="100%">

### Sound library

Real recordings of mechanical switches, rubber domes, typewriters and old computers, next to instruments, animals and memes. A click on a row chooses a sound. The round button only plays a sample, and a star keeps a sound in **Favorites**.

Packs that recorded the release of a key play that too, so a slow press sounds like one.

<details>
<summary>All 201 sounds</summary>
<br />

| Type | Count | Sounds |
| --- | --- | --- |
| **Clicky** | 15 | Alps SKCM Blue, Cherry MX Blue ABS, Cherry MX Blue PBT, Clicky Mix, Crisp Click, Gateron Blue, IBM Buckling Spring, IBM Model F, IBM Model M, Kailh Box Jade, Kailh Box Navy, Kailh Box White, Razer Green, Spring Click, Unicomp Buckling Spring |
| **Tactile** | 14 | Akko Lavender, Apple ALPS Orange, Cherry MX Brown ABS, Cherry MX Brown PBT, Everglide Crystal Purple, Everglide Oreo, Gateron Baby Kangaroo, Glorious Panda, Keychron K7 Pro, Kinesis MX Brown, Leopold FC660M, Tactile Mix, Tactile Pop, WhiteFox Hako Violet |
| **Thocky** | 14 | Deep Thock, Drop Holy Panda, Felted Thock, Gateron Ink Black, Heavy Thock, HHKB Topre, ikki68 Aurora, Kliq Cherry, Kliq MT3, Kliq OEM, Pure Thock, Rainy 75, Topre, Topre Purple Hybrid PBT |
| **Creamy** | 8 | Creamy Linear, Custom Creamy, Durock Alpaca, Kliq XDA, Leobog Hi75 Reaper, NK Creams, NovelKeys Cream, NuPhy Halo75 Raspberry |
| **Smooth** | 10 | Cherry MX Black ABS, Cherry MX Black PBT, Cherry MX Red ABS, Cherry MX Red PBT, Gateron Black, Gateron Ink Red, Gateron Turquoise Tealios, Gateron Yellow, Tealios V2, Yellow Switch |
| **Soft** | 16 | Apple Pro Keyboard, Asus Rubber Dome, Cork Tap, Lenovo Laptop, Logitech K811, MacBook Pro, Marshmallow, Membrane Squish, Office Membrane, Phone Keyboard, Rubber Keys, Silent, Soft Pudding, Trust GXT, UHK60 Silent Pink, Velvet Whisper |
| **Retro** | 20 | 8-Bit Chiptune, Arcade, Beep, Brother Typewriter, Classic Typewriter, Close-Up Typewriter, Commodore 64, IBM Electric 85, Leipzig Typewriter, Little Typewriter, Office Typewriter, Old PC Keyboard, Olivetti College, Olympia Typewriter, Royal Quiet De Luxe, Smith Corona, Toy Typewriter, Typewriter, Vintage Typewriter, WW2 Typewriter |
| **Buttons** | 26 | Arcade Button, Bubble Popper, Camera Latch, Desk Switch, Dice Popper, Gamepad Clicky, Gamepad Snappy, Gamepad Soft, Guitar Toggle, Handheld Console, Handheld Resonant, Lamp Switch, Lock, Low Thumps, MX Ergo Mouse, MX Master 3 Mouse, Office Mouse, Pocket Microscope, Radio Button, Radio Button High, Razer Orochi V2 Mouse, Rival 3 Mouse, Rubber Remote, Synth Button, Tonal Button, Treadmill Remote |
| **Fun** | 30 | Animal Farm, Bird, Bongos, Cat, Chicken, Click, Cow, Deep Drum, Droplet, Drum Kit, Duck, Folk Drum, Frog, Glass Marble, Kalimba, Mallet, Monkey, Music Box, Nylon Pluck, Pig, Pizzicato, Pop, Puppy, Quirky Quack, Sci-Fi, Sheep, Soft Piano, Toy Piano, Type Joy by WebDevCody, Wood Block |
| **Memes** | 48 | 8-Bit Jump, Air Horn, Boing, Bonk, Bruh, Bubble Pop, Burp, Camera, Cartoon Punch, Cha-Ching, Clap, Clown Horn, Coin, Crunch, Ding, Drama Boom, Fart, Finger Snap, Gasp, Hey!, Hiccup, Huh?, Kiss, Laser, Level Up, Meme Mix, Metal Pipe, Mouth Pop, Nope, Oof, Party Horn, Pew Pew, Record Scratch, Retro Game, Shotgun, Slide Whistle, Sneeze, Squeaky Toy, Squish, Ta-Da, Tongue Click, Typewriter Bell, Uh-Oh, Water Drop, Wow, Wrong Answer, Yay, Zap |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/stereo.png" alt="The keyboard with sound waves on both sides" width="100%">

### Stereo by key

Turn on **Stereo**, and keys on the left play from the left, and keys on the right from the right. **Room sound** adds the soft echo of a desk and a room.

Turn on **Mouse sounds** under **Effects**, and the mouse joins in, from wherever the pointer is on the screen. The left, right, middle, back and forward buttons and the wheel each have their own recording of a Razer Orochi V2.

The volume knob of a keyboard sounds like a knob, not like a key.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/keystrokes.png" alt="Key caps on the screen, and the settings for their style and colors" width="100%">

### Keystrokes on the screen

Teaching, recording or streaming? KhotKhot can show the keys that you press as key caps, so that everyone sees the shortcut. Turn it on under **Keystrokes** in the settings, or with <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd>.

- **Style**: eight drawn ones, from flat to neon, and eight like real keyboards: Cherry, Domed, Retro, Typewriter, Laptop, Curved, Pudding and RGB, with your own size, roundness, spacing and opacity
- **Colors**: the app's theme, 16 more palettes, or your own color for every part
- **Place**: drag the keys to any place on any screen
- **Keys**: everything or only shortcuts, words or symbols, a plus sign between keys, and mouse clicks too
- **Motion**: five animations from any side and to any side, what a key does on each press and how strongly, their speed, how long keys stay, and how many are shown at once

**Mouse** puts a shape around the pointer, and each click spreads like a ripple. On Windows it can also change the cursor itself: 18 cursors in any size and color. Your old cursor comes back when you turn this off or quit.

> Keys stay hidden while the cursor is in a password field, or while Windows asks for a PIN. This works in programs that mark their password fields, as browsers do.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/quiet.png" alt="The Quiet settings" width="100%">

### Smart silence

KhotKhot can tell when a clatter is not welcome. Each of these is a switch:

- **Quiet apps**: silent while an app that you chose is in front
- **Quiet during calls**: silent while any app uses the microphone
- **Quiet while music plays**: silent during songs and videos, also in a browser
- **Only with headphones**: silent while the sound goes to speakers
- **Quiet in password fields**: silent while you type a password

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/your-sounds.png" alt="A list of added sounds" width="100%">

### Your own sounds

Record your own keyboard, or bring a sound pack made for [Mechvibes](https://mechvibes.com). Open the page of sounds, go to **My sounds** and choose **Add your own sounds**.

> **Supported**: WAV, MP3, M4A, AAC, FLAC, OGG, WMA and Mechvibes `.zip` packs

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/themes.png" alt="The window in nine themes, with different looks and keyboards" width="100%">

### Themes

Choose one of three looks: **Classic** is only the keyboard, **Switches** adds a picture of each sound, and **Studio** adds a volume knob too. Each goes with four keyboards and every theme.

Light, Dark, Dark Grey, Midnight, Forest, Mocha, Rose, Sky, Steel, Black and Azure, or let KhotKhot follow your system. On Windows 11, the window can also be see-through, with Mica, Mica Alt or Acrylic.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Getting started

### Download (recommended)

Get the file for your computer from the [latest release](https://github.com/genway/khotkhot/releases/latest).

| System | File | Needs |
| --- | --- | --- |
| Windows | `KhotKhot.exe` | 64-bit Windows 10 or 11 |
| Windows on ARM | `KhotKhot-arm64.exe` | Windows 11 |
| Mac | `KhotKhot.dmg` | macOS 11 or later, with an Apple or Intel chip. Tested on macOS 15 |
| Ubuntu, Debian, Mint | `khotkhot_…_amd64.deb` or `…_arm64.deb` | Ubuntu 22.04, Debian 12 or later |
| Fedora, openSUSE | `khotkhot-…x86_64.rpm` or `…aarch64.rpm` | glibc 2.35 or later |
| Any other Linux | `khotkhot-…x86_64.flatpak` or `…aarch64.flatpak` | [Flatpak](https://flatpak.org/setup/) |

<details open>
<summary><b>Windows</b></summary>
<br />

Put the file in a folder where it can stay, double-click it, and type in any program.

Windows may show a warning the first time, because the file is not signed with a paid certificate. Choose **More info**, then **Run anyway**. Some antivirus programs also warn about any app that listens to the keyboard.

</details>

<details>
<summary><b>Mac</b></summary>
<br />

1. Open `KhotKhot.dmg` and drag KhotKhot to Applications.
2. Open it. The Mac refuses the first time, because the app is not signed with a paid Apple account. Go to **System Settings > Privacy & Security**, and choose **Open Anyway**.
3. Allow KhotKhot under **Privacy & Security > Input Monitoring**, or it cannot hear your keys.

KhotKhot lives in the menu bar. **Clean the keyboard** also needs **Privacy & Security > Accessibility**.

</details>

<details>
<summary><b>Linux</b></summary>
<br />

```sh
sudo apt install ./khotkhot_*.deb       # Ubuntu, Debian, Mint
sudo dnf install ./khotkhot-*.rpm       # Fedora
flatpak install ./khotkhot-*.flatpak    # any other
```

**With X11**, it works at once.

**With Wayland**, no program may hear keys that are typed in others. Give yourself permission to read the keyboard once, then sign out and in again:

```sh
sudo usermod -aG input $USER
```

> Every program that you start can then read the keyboard. Take it back with `sudo gpasswd -d $USER input`.

GNOME shows tray icons only with an extension such as [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/), which Ubuntu already has. Without it, start KhotKhot again to bring its window back.

</details>

<details>
<summary><b>Check your download</b></summary>
<br />

Compare one of these with the SHA-256 in the release notes:

```sh
Get-FileHash .\KhotKhot.exe      # Windows
shasum -a 256 KhotKhot.dmg       # Mac
sha256sum khotkhot*              # Linux
```

</details>

<details>
<summary><b>Uninstall</b></summary>
<br />

Turn off starting with the system in **Settings > General**, quit from the tray icon, and delete the app or remove the package. Your choices and added sounds stay here until you delete them:

| System | Place |
| --- | --- |
| Windows | `%LOCALAPPDATA%\KhotKhot`, and the registry key `HKEY_CURRENT_USER\Software\KhotKhot` |
| Mac | `~/Library/Application Support/khotkhot` |
| Linux | `~/.config/khotkhot` and `~/.local/share/khotkhot` |
| Flatpak | `~/.var/app/io.github.genway.khotkhot` |

</details>

### Build from source

1. Install [Rust](https://rustup.rs).
2. Clone the repository.
   ```sh
   git clone https://github.com/genway/khotkhot.git
   cd khotkhot
   ```
3. Build the app.
   ```sh
   build.cmd                                      # Windows: dist\KhotKhot.exe
   cargo build --release && linux/bundle.sh dist  # Linux: .deb and .rpm
   mac/bundle.sh dist                             # Mac: .app and .dmg, see the file for what to build first
   ```

<details>
<summary><b>More about building</b></summary>
<br />

Run the tests:

```bat
build.cmd test
```

**Add a pack to the app itself.** Put its `.zip` in `sounds/` and build again. The packs there show the format: PCM16 WAV files, and a `config.json` that has the name, the type and a `default` key.

**Make a smaller app** that brings each sound from the web when it is first used. Give the address of the folder that will hold them, then upload everything in `dist\github` to it, including the files in its `sounds` folder:

```bat
build.cmd https://github.com/you/your-repo/releases/download/v1/
```

| Path | Contents |
| --- | --- |
| `src/main.rs` | The window, the tray icon and what each control does |
| `src/ui.rs`, `src/draw.rs`, `src/motion.rs` | Layout, drawing with Direct2D, and animation |
| `src/ui/looks.rs` | The looks and keyboards, and the picture of each sound |
| `src/ui/menu.rs` | The menu of the tray icon |
| `src/strokes.rs`, `src/pointer.rs`, `src/layer.rs` | Keys and the mouse highlight on the screen |
| `src/cursor.rs` | The mouse cursors |
| `src/update.rs` | New versions from GitHub |
| `src/ui/stage.rs`, `src/dials.rs` | Their settings pages, and every choice about them |
| `src/hook.rs`, `src/keys.rs` | Listening to keys and mouse buttons, and the place of each key |
| `src/sound.rs`, `src/pack.rs` | Playing sounds with WASAPI, and reading sound packs |
| `src/library.rs`, `src/mechvibes.rs` | Added sounds and Mechvibes packs |
| `src/watch.rs`, `src/front.rs` | Calls, music, headphones, quiet apps and password fields |
| `src/settings.rs`, `src/access.rs`, `src/corners.rs` | Saved choices, screen readers and rounded screen corners |
| `port/`, `src/unix/`, `src/*/unix.rs` | What stands in for Windows on Mac and Linux |
| `mac/`, `linux/` | Icons and packages |
| `packs/`, `sounds/` | The recordings |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Using KhotKhot

| Shortcut | What it does |
| --- | --- |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>K</kbd> | Turns sounds on or off |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>PgDn</kbd> | Goes to your next favorite, or the next sound if you have none |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>PgUp</kbd> | Goes to the one before |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> | Shows keystrokes on the screen, or hides them |

On a Mac, these are <kbd>⌥</kbd> <kbd>⇧</kbd> with the same keys, and the drawn keyboard has the keys of a Mac.

Click the tray icon to open the window. Right-click it for a menu with the switch, the volume and every sound by type. Closing the window leaves KhotKhot running. The mouse wheel changes the volume over its slider, and the sound over the keyboard's name.

<details>
<summary><b>All settings</b></summary>
<br />

| Setting | At first | What it does |
| --- | --- | --- |
| **Effects** | | |
| Stereo | Off | Wide sound that fills both speakers |
| Room sound | Off | The soft echo of a real desk and room |
| Follow key position | On | Left keys play left, right keys play right. Needs **Stereo** |
| Vary every press | Off | Each press sounds a little different |
| Key release sounds | On | The second click when a key comes back up |
| Even loudness | Off | Makes all keyboards about equally loud |
| Mouse sounds | Off | Buttons and wheel, from their place on the screen |
| **Quiet** | | |
| Only with headphones | Off | Silent while the sound goes to speakers. Some computers report wired headphones as speakers |
| Quiet during calls | Off | Silent while an app uses the microphone. Apps that always record keep KhotKhot silent too |
| Quiet while music plays | Off | Silent during songs and videos |
| Quiet in password fields | Off | Stays silent while you type a password |
| Quiet apps | None | Up to eight apps where KhotKhot is silent |
| **Keystrokes** | Off | Shows pressed keys on the screen. Its page has five parts, for style, colors, place, keys and motion |
| **Mouse** | Off | A shape around the pointer, with ripples on clicks. Under **Cursor**, another cursor for all of Windows. In Wayland, the shape cannot follow the mouse over most programs |
| **Look** | | |
| Look | Switches | Classic, Switches or Studio |
| Keyboard | Console | Classic, Console, Booth or Stage |
| Window size | Medium | Small, Medium or Large. On Windows, dragging an edge sets any size |
| **Theme** | | |
| Theme | Follows the system | One of 11 themes |
| Background (Windows) | Solid | Solid, Mica, Mica Alt or Acrylic. The last three also need **Transparency effects** in the Windows color settings |
| Tint | 40% | How much of the theme's color covers the background |
| **Corners** | 10 pixels | Rounds the corners of every screen by up to 40 pixels. 0 turns it off |
| **General** | | |
| Start with Windows, or at sign-in | Off | Opens quietly in the tray |
| Minimize to the tray | On | Leaves the taskbar free |
| Keep running when closed | On | Quit from the tray icon instead |
| Keyboard shortcuts | On | The four shortcuts above |
| Mute the Windows error sound (Windows) | On | No ding when there is nowhere to type. It mutes the whole Windows warning beep while KhotKhot is on, and restores it when you pause or quit |
| Clean the keyboard | | Holds back every key for a minute, or until you click **Unlock**. The mouse keeps working |
| **About**, updates | Manual | **Check for updates** looks for a new version now. **Automatic** looks once a day. On Windows it restarts while you are away, and on Mac and Linux it tells you |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Privacy

To play a sound, KhotKhot has to know which key you press. It uses the key's code to pick a sound, and then forgets it. **Show keystrokes** keeps a key only while it is on the screen.

- It never saves or sends what you type.
- It has no account, no ads and no tracking.
- The app in the release uses the internet only for updates: when you click **Check for updates**, or once a day if you choose **Automatic**. It asks GitHub for the newest version and sends nothing about you. Links on the About page open in your browser.
- **Quiet during calls** asks the system whether a microphone is in use. It never listens to it.
- Your choices stay on your computer.

The code that listens is short: [src/hook.rs](src/hook.rs) for Windows, [hear.rs](port/src/linux/hear.rs) for Linux and [hear.rs](port/src/mac/hear.rs) for Mac.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## License

Distributed under the MIT License. See [LICENSE](LICENSE).

The recordings belong to their authors and keep their own licenses, among them CC0, CC BY 4.0, MIT, GPL-2.0 and GPL-3.0. If you share the app, include `LICENSES.txt` from the same release.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Acknowledgments

KhotKhot is made by [GenWay](https://github.com/GenWay), with thanks to:

| Project | For |
| --- | --- |
| [Clackety](https://github.com/hunvreus/clackety) by Ronan Berder | The app that KhotKhot is based on |
| [Thock](https://github.com/kamillobinski/thock) by Kamil Lobinski | The ideas behind the extras, and the first sound packs |
| [Mechvibes](https://github.com/hainguyents13/mechvibes) and [kbsim](https://github.com/tplai/kbsim) | Switch recordings, and a pack format to share |
| [button-sounds](https://github.com/joshwcomeau/button-sounds) by Josh Comeau | Buttons and mouse clicks |
| [Keystro](https://keystro.app) and [Keyviz](https://github.com/mulaRahul/keyviz) | The ideas behind keystrokes on the screen |
| [Arco](https://github.com/Gleptech/Arco) by Gleptech | The idea of rounded screen corners |
| Everyone on [Freesound](https://freesound.org) | More than half of the library |

[NOTICE.md](NOTICE.md) names the author and license of every recording, and [THIRD-PARTY.txt](THIRD-PARTY.txt) those of the Rust libraries, with [another list](port/THIRD-PARTY.txt) for Mac and Linux.

<p align="right">(<a href="#readme-top">back to top</a>)</p>
