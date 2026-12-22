<a name="readme-top"></a>

<br />
<div align="center">
  <img src="docs/readme/icon.png" alt="KhotKhot logo" width="96" height="96">
  <h1>KhotKhot</h1>
  <p>
    Mechanical keyboard sounds for every Windows program.
    <br />One file, 200 sounds, and it lives quietly in the tray.
  </p>
  <p>
    <a href="https://github.com/genway/khotkhot/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/genway/khotkhot?label=release&style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="https://github.com/genway/khotkhot/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/genway/khotkhot/total?label=downloads&style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
    <a href="#getting-started"><img alt="Windows 10 and 11" src="https://img.shields.io/badge/windows-10%20%7C%2011-ff5a14?style=flat-square&labelColor=1c1b1a&color=ff5a14"></a>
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

<img src="docs/readme/banner.png" alt="The KhotKhot window with its drawn keyboard" width="100%">

<details>
  <summary>Table of contents</summary>
  <ol>
    <li><a href="#about-the-project">About the project</a></li>
    <li>
      <a href="#features">Features</a>
      <ul>
        <li><a href="#sound-library">Sound library</a></li>
        <li><a href="#stereo-by-key">Stereo by key</a></li>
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

It is a native Windows app written in Rust. There is no installer, no account and no background service. Every sound is inside one file, so it works without the internet.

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
      <td>200 sounds in ten types, with favorites and a sample button on each.</td>
    </tr>
    <tr>
      <td><b>Stereo by key</b></td>
      <td>Each key plays from its own place, with an optional room around it.</td>
    </tr>
    <tr>
      <td><b>Mouse clicks</b></td>
      <td>Mouse buttons can click too, from the place of the pointer.</td>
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
      <td>Eight themes, with Mica and Acrylic on Windows 11.</td>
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
<summary>All 200 sounds</summary>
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
| **Buttons** | 25 | Arcade Button, Bubble Popper, Camera Latch, Desk Switch, Dice Popper, Gamepad Clicky, Gamepad Snappy, Gamepad Soft, Guitar Toggle, Handheld Console, Handheld Resonant, Lamp Switch, Lock, Low Thumps, MX Ergo Mouse, MX Master 3 Mouse, Office Mouse, Pocket Microscope, Radio Button, Radio Button High, Rival 3 Mouse, Rubber Remote, Synth Button, Tonal Button, Treadmill Remote |
| **Fun** | 30 | Animal Farm, Bird, Bongos, Cat, Chicken, Click, Cow, Deep Drum, Droplet, Drum Kit, Duck, Folk Drum, Frog, Glass Marble, Kalimba, Mallet, Monkey, Music Box, Nylon Pluck, Pig, Pizzicato, Pop, Puppy, Quirky Quack, Sci-Fi, Sheep, Soft Piano, Toy Piano, Type Joy by WebDevCody, Wood Block |
| **Memes** | 48 | 8-Bit Jump, Air Horn, Boing, Bonk, Bruh, Bubble Pop, Burp, Camera, Cartoon Punch, Cha-Ching, Clap, Clown Horn, Coin, Crunch, Ding, Drama Boom, Fart, Finger Snap, Gasp, Hey!, Hiccup, Huh?, Kiss, Laser, Level Up, Meme Mix, Metal Pipe, Mouth Pop, Nope, Oof, Party Horn, Pew Pew, Record Scratch, Retro Game, Shotgun, Slide Whistle, Sneeze, Squeaky Toy, Squish, Ta-Da, Tongue Click, Typewriter Bell, Uh-Oh, Water Drop, Wow, Wrong Answer, Yay, Zap |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/stereo.png" alt="The keyboard with sound waves on both sides" width="100%">

### Stereo by key

Keys on the left play from the left, and keys on the right from the right. **Room sound** adds the soft echo of a desk and a room.

Turn on **Mouse click sounds** under **Extras**, and the mouse buttons join in, from wherever the pointer is on the screen.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<img src="docs/readme/quiet.png" alt="The Extras and Quiet apps settings" width="100%">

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

<img src="docs/readme/themes.png" alt="The keyboard in eight themes" width="100%">

### Themes

Light, Dark, Dark Grey, Midnight, Forest, Mocha, Rose and Sky, or let KhotKhot follow Windows. The window can also be see-through, with Mica, Mica Alt or Acrylic.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Getting started

> [!IMPORTANT]
> KhotKhot needs 64-bit Windows 10 or 11. It was tested on Windows 11. Mica and Acrylic need Windows 11 22H2 or later.

### Download (recommended)

1. Download `KhotKhot.exe` from the [latest release](https://github.com/genway/khotkhot/releases/latest).
2. Put it in a folder where it can stay, and double-click it.
3. Type in any program.

> [!NOTE]
> Windows may show a warning the first time, because the file is not signed with a paid certificate. Choose **More info**, then **Run anyway**. Some antivirus programs also warn about any app that listens to the keyboard.

<details>
<summary><b>Check your download</b></summary>
<br />

Compare this with the SHA-256 in the release notes:

```powershell
Get-FileHash .\KhotKhot.exe
```

</details>

<details>
<summary><b>Uninstall</b></summary>
<br />

1. Turn off **Start with Windows** in the settings, then right-click the tray icon and quit.
2. Delete `KhotKhot.exe`.
3. To remove your choices and added sounds too, delete the folder `%LOCALAPPDATA%\KhotKhot` and the registry key `HKEY_CURRENT_USER\Software\KhotKhot`.

</details>

### Build from source

1. Install [Rust](https://rustup.rs).
2. Clone the repository.
   ```sh
   git clone https://github.com/genway/khotkhot.git
   cd khotkhot
   ```
3. Build the app, which goes to `dist\KhotKhot.exe`.
   ```bat
   build.cmd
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
| `src/hook.rs`, `src/keys.rs` | Listening to keys and mouse buttons, and the place of each key |
| `src/sound.rs`, `src/pack.rs` | Playing sounds with WASAPI, and reading sound packs |
| `src/library.rs`, `src/mechvibes.rs` | Added sounds and Mechvibes packs |
| `src/watch.rs`, `src/front.rs` | Calls, music, headphones, quiet apps and password fields |
| `src/settings.rs`, `src/access.rs`, `src/corners.rs` | Saved choices, screen readers and rounded screen corners |
| `packs/`, `sounds/` | The recordings |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Using KhotKhot

| Shortcut | What it does |
| --- | --- |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>K</kbd> | Turns sounds on or off |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>PgDn</kbd> | Goes to your next favorite, or the next sound if you have none |
| <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>PgUp</kbd> | Goes to the one before |

Click the tray icon to open the window, and right-click it to pause or quit. Closing the window leaves KhotKhot running. The mouse wheel changes the volume over its slider, and the sound over the keyboard's name.

<details>
<summary><b>All settings</b></summary>
<br />

| Setting | At first | What it does |
| --- | --- | --- |
| **Sound** | | |
| Stereo | On | Wide sound that fills both speakers |
| Room sound | On | The soft echo of a real desk and room |
| Follow key position | On | Left keys play left, right keys play right. Needs **Stereo** |
| Vary every press | Off | Each press sounds a little different |
| Key release sounds | On | The second click when a key comes back up |
| Even loudness | On | Makes all keyboards about equally loud |
| **Appearance** | | |
| Theme | Follows Windows | One of eight themes |
| Background | Solid | Solid, Mica, Mica Alt or Acrylic. The last three also need **Transparency effects** in the Windows color settings |
| Tint | 70% | How much of the theme's color covers the background |
| **App** | | |
| Start with Windows | Off | Opens quietly in the tray |
| Minimize to the tray | On | Leaves the taskbar free |
| Keep running when closed | On | Quit from the tray icon instead |
| Keyboard shortcuts | On | The three shortcuts above |
| Mute the Windows error sound | On | No ding when there is nowhere to type. It mutes the whole Windows warning beep while KhotKhot is on, and restores it when you pause or quit |
| Quiet in password fields | Off | Stays silent while you type a password |
| **Extras** | | |
| Mouse click sounds | Off | Clicks play from their place on the screen |
| Only with headphones | Off | Silent while the sound goes to speakers. Some computers report wired headphones as speakers |
| Quiet during calls | Off | Silent while an app uses the microphone. Apps that always record keep KhotKhot silent too |
| Quiet while music plays | Off | Silent during songs and videos |
| Clean the keyboard | | Holds back every key for a minute, or until you click **Unlock**. The mouse keeps working |
| **Quiet apps** | None | Up to eight apps where KhotKhot is silent |
| **Screen** | Off | Rounds the corners of every screen by up to 40 pixels |

</details>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Privacy

To play a sound, KhotKhot has to know which key you press. It uses the key's code to pick a sound, and then forgets it.

- It never saves or sends what you type.
- It has no account, no ads and no tracking.
- The app in the release does not use the internet. Links on the About page open in your browser.
- **Quiet during calls** asks Windows whether a microphone is in use. It never listens to it.
- Your choices stay on your computer.

The code that listens is short: [src/hook.rs](src/hook.rs).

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
| [Arco](https://github.com/Gleptech/Arco) by Gleptech | The idea of rounded screen corners |
| Everyone on [Freesound](https://freesound.org) | More than half of the library |

[NOTICE.md](NOTICE.md) names the author and license of every recording, and [THIRD-PARTY.txt](THIRD-PARTY.txt) those of the Rust libraries.

<p align="right">(<a href="#readme-top">back to top</a>)</p>
