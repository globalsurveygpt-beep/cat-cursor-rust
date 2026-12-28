# Cat Cursor, in Rust

Your mouse pointer, replaced by a little cat that runs after your mouse. Or a fox. Or a bunny.

This is a Rust port of [Cat Cursor](https://github.com/brocketdesign/cat-cursor) by [brocketdesign](https://github.com/brocketdesign), maintained by [globalsurveygpt-beep](https://github.com/globalsurveygpt-beep). It is not the official app.

![Characters running and talking](docs/demo.gif)

## What this repository does

The original is written in Swift for Mac and C# for Windows. We rewrote it as one Rust code base for both, mainly so that it is lighter on slower Windows PCs.

| Original, by brocketdesign and contributors | Ours |
|---|---|
| The idea of the app and how the cat behaves | The port of all of it to Rust, replacing the Swift and C# code |
| Characters, heroes, toys and both designs of the settings | Settings in a second process, so they cost nothing while closed |
| Sounds, pictures and the five languages | Tests that compare moves, bones and powers with the old code's numbers |
| | Self-tests on real Windows and Mac machines in CI |

globalsurveygpt-beep sets the direction and maintains this port. The Rust code was written with [Claude Code](https://claude.com/claude-code).

## Lighter on Windows

Both apps measured on the same GitHub Windows machine, which has no graphics card, so the processor draws everything. 100 % is one processor core.

| | C# | Rust |
|---|---|---|
| Standing still | 97 % | 28 % |
| Running after the mouse | 114 % | 82 % |
| Settings open | 376 % | 167 % |
| Memory | 72 MB | 30 MB |

Later runs of the Rust app on other machines gave higher figures: 38 to 43 % standing still, 71 to 103 % running and 179 to 244 % with the settings open. A PC with a graphics card has not been measured.

## Status

There are **no releases yet**. To try the app, [build it yourself](#build-it-yourself). It runs on Windows 10 or 11 and on macOS 14 or later. The Apple Silicon half of the Mac build is not tested, because the test machine is Intel.

The app has an icon next to the clock or in the menu bar, and Control-Alt-Shift-C on Windows turns the cat on or off.

## Turning it off

The app asks for no permissions and never goes online. On a Mac, to turn the cat off, press Control-Option-Command-C or use its menu bar icon. Quitting brings your normal arrow back.

## What it does

![Every reaction](docs/reactions.png)

Clicks, scrolling, purring and dizzy falls have soft sound effects, and each animal has its own voice. Turn them on or off in the app's icon menu, or set the volume in the **Cursor** tab.

It also has a ball of yarn you can throw around the screen (in the same menu).

## Toys

![Batting yarn, stalking a wind-up mouse, swatting a feather, hugging a plush fish](docs/toys.png)

Leave the mouse alone for a few seconds and your cat starts to play. Pick its toy in the **Cursor** tab: a ball of yarn, a wind-up mouse, a feather, a plush fish, a surprise, or nothing.

## 12 characters

![The built-in characters](docs/characters.png)

## 6 superheroes

![Voltpaw, Emberfox, Frostbun, Bouldor, Duskclaw and Novahound](docs/heroes.png)

Move fast or click to see their powers: lightning, fire, ice, earthquakes, shadow smoke and stars. They're at the end of the **Styles** row. You can also give a cape, a hero suit or a power to your own characters.

## Your language

![The language picker, where every language has its own meow](docs/languages.png)

English, 简体中文, Français, 日本語 and Español. The app follows your computer, and the speech bubble at the top of its window changes it.

Yours isn't there? Click the speech bubble, then **Create a language…**. You get a small text file to translate, and **Add a language…** puts it in the app right away. To share it with everyone, see [how to translate](Languages/README.md).

## Make your own

Change the colours, pattern, eyes, ears, tail and accessories, use any emoji or your own picture, or press **Surprise me**. The app's icons change to match.

The settings come in two designs, red yarn and golden cat parts. Switch between them at the top of the window.

![The settings in both designs](docs/make-your-own.png)

## Build it yourself

You need [Rust](https://rustup.rs). `cargo run --release` builds the app and starts it, on Windows and on a Mac. `packaging/mac.sh` makes `dist/Cat Cursor.app` for Apple Silicon and Intel, and a zip of it.

| Folder | What's in it |
|---|---|
| `crates/core` | What the cat does and how it moves: moves, bones, reactions to the mouse, characters, powers, toys, languages |
| `crates/art` | Drawings that need no graphics card: the speech bubble, toys, pictures and icons |
| `crates/gpu` | The live drawing, with one shader for both systems |
| `crates/ui` | The settings in both designs, and the Mac menu |
| `crates/app` | The app itself. `windows/` and `mac/` hold what each system does its own way |
| `Languages` | One file for each language. New ones are found by themselves |
| `promo` | Films the videos and pictures: `cargo run --release -p promo` says how |

`cargo test --workspace` checks everything that needs no screen, on any computer. The app also tests itself on a real screen, where it moves the pointer for half a minute: `"Cat Cursor.exe" --self-test <folder for pictures>`.

Your own styles are saved in `%APPDATA%\Cat Cursor` on Windows and in `~/Library/Application Support/Cat Cursor` on a Mac. Set `CATCURSOR_DIR` to try the app with another folder.

GitHub builds the apps when a commit message asks for it: `[windows]`, `[mac]`, or both. Without a marker only the quick checks run. A pull request into `main` builds both unless it only changes Markdown, and `main` itself always does.

Until version 1.4 the app was written in Swift and C#. Version 2 opens the settings and styles of those apps.

## Credits and license

Cat Cursor was created by [brocketdesign](https://github.com/brocketdesign/cat-cursor), inspired by the "Cat cursor" concept by [bitan paul (@bitan_builds)](https://x.com/bitan_builds/status/2136065279038029899).

**Neither the original nor this port has a license.** We cannot grant rights to the original code, drawings, sounds or translations, so please do not take this repository as permission to reuse or redistribute them. We have [asked the author for an MIT license](https://github.com/brocketdesign/cat-cursor/issues/78) and are waiting for an answer.
