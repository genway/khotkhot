# KhotKhot

**Mechanical keyboard sounds for every Windows program.** Type on any keyboard and hear a Cherry MX, a Topre, an old typewriter or a rubber duck instead.

KhotKhot is a small tray app written in Rust. It is one file, it works without the internet, and it has 200 sounds inside.

[**Download KhotKhot.exe**](https://github.com/genway/khotkhot/releases/latest) · [Changelog](CHANGELOG.md) · [License](LICENSE) · [Sound credits](NOTICE.md)

## Contents

- [Download and start](#download-and-start)
- [Features](#features)
- [Using the app](#using-the-app)
- [Settings](#settings)
- [Sounds](#sounds)
- [Your own sounds](#your-own-sounds)
- [Privacy](#privacy)
- [Uninstall](#uninstall)
- [Build it yourself](#build-it-yourself)
- [Releases](#releases)
- [License and credits](#license-and-credits)

## Download and start

1. Open the [latest release](https://github.com/genway/khotkhot/releases/latest) and download `KhotKhot.exe`.
2. Put it in a folder where it can stay, then double-click it. There is no installer.
3. Type in any program.

KhotKhot needs 64-bit Windows 10 or 11. It was tested on Windows 11. Mica and Acrylic backgrounds need Windows 11 22H2 or later.

**Windows may show a warning** the first time, because the file is not signed with a paid certificate. Choose **More info**, then **Run anyway**. To check your download first, compare its SHA-256 with the one in the release notes:

```powershell
Get-FileHash .\KhotKhot.exe
```

If you give the app to someone else, include `LICENSES.txt` from the same release. The authors of the recordings require it.

## Features

- **Every program.** Sounds play wherever you type, not only in one browser or editor.
- **200 sounds** in ten types, from clicky switches and typewriters to buttons, instruments, animals and memes.
- **Your own sounds**, as single files or [Mechvibes](https://mechvibes.com) packs.
- **Stereo by key.** Keys on the left play from the left, and keys on the right from the right.
- **Press and release.** Packs that recorded both play both.
- **Quiet where you want it**, in chosen apps and in password fields.
- **Eight themes**, with Mica and Acrylic backgrounds.
- **Works with Avro** and other Bangla keyboards or key remappers. Each key keeps its own sound.
- **Accessible.** Every control works from the keyboard and has a name for screen readers.

## Using the app

| To | Do this |
| --- | --- |
| Turn sounds on or off | Press **Alt+Shift+K** in any program, or use the switch in the window |
| Choose a sound | Click the keyboard's name, then a row |
| Hear a sample without choosing it | Click the round button in the row |
| Keep a sound in **Favorites** | Click its star |
| Change the volume, up to 200% | Drag the slider, or turn the mouse wheel over it |
| Step through the sounds | Turn the mouse wheel over the keyboard's name |
| Open the settings | Click the button beside the switch |
| Open the window again | Click the tray icon |
| Pause or quit | Right-click the tray icon |

Minimizing or closing the window leaves KhotKhot running in the tray. The tray icon is grey while sounds are off.

## Settings

### Sound

| Setting | At first | What it does |
| --- | --- | --- |
| Stereo | On | Wide sound that fills both speakers |
| Room sound | On | The soft echo of a real desk and room |
| Follow key position | On | Left keys play left, right keys play right. Needs **Stereo** |
| Vary every press | Off | Each press sounds a little different |
| Key release sounds | On | The second click when a key comes back up |
| Even loudness | On | Makes all keyboards about equally loud |

### Appearance

| Setting | At first | Choices |
| --- | --- | --- |
| Theme | Follows Windows | Light, Dark, Dark Grey, Midnight, Forest, Mocha, Rose and Sky |
| Background | Solid | Solid, Mica, Mica Alt and Acrylic. The last three also need **Transparency effects** in the Windows color settings |
| Tint | 70% | How much of the theme's color covers the background, from 40% to 100% |

### App

| Setting | At first | What it does |
| --- | --- | --- |
| Start with Windows | Off | Opens quietly in the tray |
| Minimize to the tray | On | Leaves the taskbar free |
| Keep running when closed | On | Quit from the tray icon instead |
| Alt+Shift+K shortcut | On | Turns sounds on or off from any app |
| Mute the Windows error sound | On | No ding when there is nowhere to type. It mutes the whole Windows warning beep while KhotKhot is on, and restores it when you pause or quit |
| Quiet in password fields | Off | Stays silent while you type a password |

### Quiet apps

KhotKhot is silent while one of these apps is in front. The list holds up to eight.

### Screen

Rounds the corners of every screen by up to 40 pixels. It is off at first. Small black windows cover the corners, and clicks go through them. They also show in screenshots and over full-screen apps.

## Sounds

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

[NOTICE.md](NOTICE.md) names the author, source and license of every recording.

## Your own sounds

Open the page of sounds, go to **My sounds** and choose the button that adds files. KhotKhot accepts:

- one recording as WAV, MP3, M4A, AAC, FLAC, OGG or WMA. Silence and hiss are cut from its ends
- a sound pack made for [Mechvibes](https://mechvibes.com), as a `.zip`

The app copies each file to `%LOCALAPPDATA%\KhotKhot\Sounds`. The × beside a sound moves that copy to the recycle bin.

## Privacy

To play a sound, KhotKhot must know which key you press, so Windows lets it listen to the keyboard. It uses the key's code to pick a sound and then forgets it.

- It never saves or sends what you type.
- It has no account, no ads and no tracking.
- The app in the release has every sound inside and does not use the internet. Links on the About page open in your browser.
- Your choices stay on your computer, in the registry under `HKEY_CURRENT_USER\Software\KhotKhot`.

Some antivirus programs warn about any app that listens to the keyboard. The listening code is in [src/hook.rs](src/hook.rs).

## Uninstall

1. Turn off **Start with Windows** in the settings, then right-click the tray icon and quit.
2. Delete `KhotKhot.exe`.
3. To remove your choices and added sounds too, delete the folder `%LOCALAPPDATA%\KhotKhot` and the registry key `HKEY_CURRENT_USER\Software\KhotKhot`.

## Build it yourself

Install [Rust](https://rustup.rs). Then download this repository and run in its folder:

```bat
build.cmd
```

This writes `dist\KhotKhot.exe` and `dist\LICENSES.txt`. Run the tests with:

```bat
build.cmd test
```

**To put a pack inside the app**, add its `.zip` to `sounds/` and build again. The packs there show the format: PCM16 WAV files, and a `config.json` that has the name, the type and a `default` key.

**To make a smaller app** that brings each sound from the web when it is first used, give the address of the folder that will hold them:

```bat
build.cmd https://github.com/you/your-repo/releases/download/v1/
```

Then upload everything in `dist\github` to that address, including the files in its `sounds` folder. The app keeps what it downloads in `%LOCALAPPDATA%\KhotKhot\Downloads`.

### What is in this repository

| Path | Contents |
| --- | --- |
| `src/main.rs` | The window, the tray icon and what each control does |
| `src/ui.rs`, `src/draw.rs`, `src/motion.rs` | Layout, drawing with Direct2D, and animation |
| `src/hook.rs`, `src/keys.rs` | Listening to keys, and the place of each key |
| `src/sound.rs`, `src/pack.rs` | Playing sounds with WASAPI, and reading sound packs |
| `src/library.rs`, `src/mechvibes.rs` | Your own sounds and Mechvibes packs |
| `src/settings.rs`, `src/front.rs` | Saved choices, quiet apps and password fields |
| `src/access.rs`, `src/corners.rs` | Screen readers, and rounded screen corners |
| `packs/`, `sounds/` | The recordings |
| `build.rs`, `build.cmd` | Put the sounds and icons inside the app |

## Releases

Every version has its own [release](https://github.com/genway/khotkhot/releases) with:

- `KhotKhot.exe`, the whole app
- `LICENSES.txt`, the licenses of the app, its recordings and its libraries
- what was added, changed and fixed, and the SHA-256 of the app

The same history is in [CHANGELOG.md](CHANGELOG.md).

## License and credits

KhotKhot is made by [GenWay](https://github.com/GenWay) under the [MIT License](LICENSE). It is based on [Clackety](https://github.com/hunvreus/clackety) by Ronan Berder.

The recordings belong to their authors and keep their own licenses, among them CC0, CC BY 4.0, MIT, GPL-2.0 and GPL-3.0. [NOTICE.md](NOTICE.md) lists them all, and [THIRD-PARTY.txt](THIRD-PARTY.txt) lists the Rust libraries.
