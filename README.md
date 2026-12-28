# Cat Cursor

Your mouse pointer, replaced by a little cat that runs after your mouse. Or a fox. Or a bunny.

![Characters running and talking](docs/demo.gif)

**[Download for Mac](https://github.com/brocketdesign/cat-cursor/releases/latest/download/Cat-Cursor.zip)** · macOS 14 or later, Apple Silicon and Intel

**[Download for Windows](https://github.com/brocketdesign/cat-cursor/releases/latest/download/Cat-Cursor-Windows.zip)** · Windows 10 or 11

[Watch the video](https://github.com/brocketdesign/cat-cursor/releases/latest/download/cat-cursor-square.mp4)

## Install on a Mac

1. Download and open the zip, then drag **Cat Cursor** to your Applications folder.
2. Open it. macOS blocks it the first time, because the app isn't registered with Apple (that needs a paid developer account).
3. Go to **System Settings > Privacy & Security**, scroll down and click **Open Anyway**. You only do this once.

## Install on Windows

1. Download the zip, right-click it and choose **Extract All**.
2. Open **Cat Cursor.exe**. Windows shows a blue warning, because the app isn't signed (that needs a paid certificate). Click **More info > Run anyway**.

There is nothing else to install. The cat's icon sits next to the clock, and Control-Alt-Shift-C turns it on or off. To remove the app, quit it from that icon and delete the file.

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

[Watch them in action](https://www.youtube.com/shorts/15-0VEQwVsY)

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

GitHub builds the apps when a commit message asks for it: `[windows]`, `[mac]`, or both. Without a marker only the quick checks run. A pull request into `main` always builds both, and so does `main` itself.

Until version 1.4 the app was written in Swift and C#. Version 2 opens the settings and styles of those apps.

Inspired by the "Cat cursor" concept by [bitan paul (@bitan_builds)](https://x.com/bitan_builds/status/2136065279038029899). All code and drawings here were made from scratch.
