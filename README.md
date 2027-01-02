# t3-usage

See what is left on your AI agent subscriptions, right in the macOS menu bar.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/menu-bar-dark.png">
    <img src="docs/menu-bar-light.png" width="400" alt="The t3-usage item in the macOS menu bar, with its panel open below. In this sample data, Antigravity has 64% of its session left, two Claude subscriptions have 19% of the week left in total, and Codex has nothing left for a day.">
  </picture>
</p>

t3-usage shows the limits that [T3 Code](https://github.com/pingdotgg/t3code) already tracks for Claude, Codex, Antigravity and other providers.

**This is an unofficial project. It is not affiliated with, endorsed by or supported by T3 Tools, Inc.**

## Install

You need a Mac with Apple Silicon, macOS 15 or later, and [T3 Code](https://t3.codes/download).

1. **[Download t3-usage for Mac](https://github.com/creolabshq/t3-usage/releases/latest/download/t3-usage-mac-arm64.dmg)** and open the file.
2. Drag **t3-usage** onto **Applications**.
3. Open t3-usage from Applications. macOS asks you to confirm, because the app comes from the internet. Click **Open**.

t3-usage opens no window and has no Dock icon: look for it in the menu bar. To start it with your Mac, click it, open the **⋯** menu and choose **Open at login**.

**On Windows and Ubuntu**, there is no download yet. t3-usage runs there, but you must [build it yourself](#build-it-yourself).

## In the menu bar

You see the logo of each provider and what is left of its lowest limit, in percent.

| In&nbsp;the&nbsp;menu&nbsp;bar | Meaning |
| --- | --- |
| <img src="docs/bar-plain.png" width="86" alt="The Antigravity logo and 64, with nothing around them"> | **Plain**: the limit lasts until it resets. |
| <img src="docs/bar-outlined.png" width="86" alt="The Claude logo and 19, with an outline"> | **Outlined**: at this pace, the limit runs out before it resets. |
| <img src="docs/bar-filled.png" width="86" alt="The Codex logo and 0, on a filled shape"> | **Filled**: the limit is used up, or almost. |
| <img src="docs/bar-dimmed.png" width="86" alt="The Antigravity logo and 80, dimmed"> | **Dimmed**: the number is old. T3 Code is not running, or has not checked this provider for more than 15 minutes. |
| <img src="docs/bar-gauges.png" width="86" alt="Three small gauges: green, orange and red"> | **Gauges**: a narrower item, in the same colors as in the panel. Open the **⋯** menu and turn off **Show percentages**. |

Limits that cover only some models, such as Fable, stay in the panel unless the provider has no other limit.

macOS hides menu bar items that do not fit. To open the panel anyway, start t3-usage a second time.

## In the panel

Click the item to see every limit and when it resets. Click anywhere else to close the panel.

- **Green**: the limit lasts until it resets.
- **Orange**: at this pace, it runs out sooner.
- **Red**: it is used up, or almost.

If a provider has several subscriptions, the gauge has one part for each of them. Totals follow the same rules as the Limits page in T3 Code.

The panel follows the light or dark mode of your system. To choose one yourself, open the **⋯** menu, then **Appearance**.

## On Windows and Ubuntu

<img src="docs/tile.png" width="48" align="left" alt="The tile, enlarged: a green, an orange and a red gauge">

A small tile shows one gauge for each provider: what is left of its lowest limit, in the same colors as in the panel. A gauge is dimmed when its number is old.
<br clear="left">

<p align="center">
  <img src="docs/windows.png" width="396" alt="The tile on the Windows taskbar, with the panel open above it in dark mode, showing the same sample data">&nbsp;
  <img src="docs/ubuntu.png" width="396" alt="The tile in the Ubuntu top bar, with the panel open below it in light mode, showing the same sample data">
</p>

**Windows** hides new icons behind the **^** button. To keep the tile on the taskbar, drag it there, or turn on t3-usage in **Settings › Personalization › Taskbar › Other system tray icons**. Click the tile to open the panel.

**Ubuntu** shows the tile with its **Ubuntu AppIndicators** extension, which is on by default. Double-click the tile to open the panel, or click it once and choose **Show limits**. Without the extension, the panel opens when you start t3-usage.

On both, starting t3-usage a second time also opens the panel. The panel follows the text size: on Windows in **Settings › Accessibility › Text size**, on Ubuntu in **Settings › Accessibility › Seeing › Text Size**.

## Updates

The downloaded app looks for a new version on GitHub when it starts, then every hour. It downloads and checks the update by itself. When the update is ready, the **⋯** menu shows **Restart to update**. If you do not click it, t3-usage installs the update when you quit.

If the menu shows **Download version** instead, t3-usage cannot install the update itself, for example because you run it from the disk image. Click it, then install the file as you did the first time.

### If an update fails

If the new version does not open after **Restart to update**, the previous version comes back. If t3-usage no longer opens, install it again:

1. In the [releases](https://github.com/creolabshq/t3-usage/releases), find the last version that worked and download its `t3-usage-mac-arm64.dmg`.
2. Open the file, drag **t3-usage** onto **Applications** and click **Replace**.

Your settings stay. When the menu offers the update again, click **Restart to update** rather than quit: only then can the previous version come back by itself.

## Where the numbers come from

t3-usage asks T3 Code for its limits every five minutes, on your computer. It does not connect to your providers. Its only internet connections are the update checks and downloads from GitHub, and only in the downloaded app.

You see the subscriptions connected on this computer, not those on machines linked to it in T3 Code. Custom HTTP quota sources are not shown.

## Build it yourself

You need T3 Code, [Rust](https://rustup.rs), and:

- on macOS 15 or later, the Xcode Command Line Tools;
- on Windows 11, the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++**, which includes the MSVC tools and the Windows SDK;
- on Ubuntu (tested on 26.04), `sudo apt install build-essential libxkbcommon-x11-0`.

```sh
git clone https://github.com/creolabshq/t3-usage.git
cd t3-usage
cargo run --release
```

On Windows and Ubuntu, **Open at login** starts the `t3-usage` program you ran, so keep it where it is. On macOS, it works only from an app bundle, not with `cargo run`.

On Ubuntu, `libxkbcommon-x11-0` lets the panel open in the corner of the screen and stay out of the dock. Without it, the desktop chooses the place, and the dock shows t3-usage while the panel is open.

To make an app bundle on a Mac with Apple Silicon, run `scripts/bundle`, then open `target/t3-usage Dev.app`. It has its own settings, runs beside the downloaded app and never updates itself.

## Development

```sh
cargo test
cargo run --features devtools -- --list-scenes
cargo run --features devtools -- --snap panel.png --scene busy --theme dark --size 359x705
```

The last command draws the panel into a PNG file with sample data and opens no window. On Linux, use `--size 387x737`: the panel has a margin for its shadow. To draw it at a larger text size, set `RUNE_TEXT_SCALE`, for example to `1.5`, and multiply the width and height in `--size` by the same number. The app started from the design in [`prototypes/panel.html`](prototypes/panel.html).

On Windows, builds without `devtools` open no console window, so they print nothing.

To publish a version, see [Release t3-usage](docs/releasing.md).

## License

[MIT](LICENSE). The app is built with [Rune](https://github.com/anomalyco/rune), and the provider logos come from [Lobe Icons](https://github.com/lobehub/lobe-icons), [Primer Octicons](https://github.com/primer/octicons) and [T3 Code](https://github.com/pingdotgg/t3code). See [third-party notices](THIRD_PARTY_NOTICES.md). Product names and logos belong to their owners.
