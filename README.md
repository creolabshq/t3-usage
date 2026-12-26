# t3-usage

See what is left on your AI agent subscriptions, in the macOS menu bar, the Ubuntu top bar or the Windows notification area.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/panel-dark.png">
  <img src="docs/panel-light.png" width="359" alt="The panel with sample data. Antigravity has 64% of its session left, two Claude subscriptions have 19% of the week left in total, and Codex has nothing left for a day.">
</picture>

t3-usage shows the limits that [T3 Code](https://github.com/pingdotgg/t3code) already tracks for Claude, Codex, Antigravity and other providers. It reads them from T3 Code every five minutes and makes no network requests of its own.

**This is an unofficial project. It is not affiliated with, endorsed by or supported by T3 Tools, Inc.**

## In the macOS menu bar

You see the logo of each provider and what is left of its lowest limit. Limits that cover only some models, such as Fable, stay in the panel unless the provider has no other limit.

- **Outlined**: at this pace, the limit runs out before it resets.
- **Filled**: the limit is used up, or almost.
- **Dimmed**: the number is old. T3 Code is not running, or has not checked this provider for more than 15 minutes.

macOS hides menu bar items that do not fit. To open the panel anyway, start t3-usage a second time. For a narrower icon, open the **⋯** menu and turn off **Show percentages**: each provider becomes a small gauge in the same colors as in the panel.

## In the Ubuntu top bar

A small tile shows one gauge for each provider: what is left of its lowest limit, in the same colors as in the panel. A gauge is dimmed when its number is old.

The tile needs the **Ubuntu AppIndicators** extension, which Ubuntu turns on by default. Without it, the panel opens when you start t3-usage. Starting t3-usage a second time always opens the panel.

## In the Windows notification area

A small tile shows one gauge for each provider: what is left of its lowest limit, in the same colors as in the panel. A gauge is dimmed when its number is old.

Windows hides new icons behind the **^** button. To keep the tile on the taskbar, drag it there, or turn on t3-usage in **Settings › Personalization › Taskbar › Other system tray icons**. Starting t3-usage a second time also opens the panel.

## The panel

Click the icon to see every limit and when it resets. On Ubuntu, double-click it, or click it once and choose **Show limits**. Click anywhere else to close the panel. On macOS and Windows, a second click on the icon also closes it.

The gauge of a limit is **green** if the limit lasts until its reset, **orange** if it runs out sooner at this pace, and **red** if it is used up, or almost. If a provider has several subscriptions, the gauge has one part for each of them. Totals follow the same rules as the Limits page in T3 Code, but cover only the subscriptions connected on this computer, not those on machines linked to it. Custom HTTP quota sources are not shown.

The panel follows the light or dark mode of your system. To choose one yourself, open the **⋯** menu, then **Appearance**. The panel also follows the text size: on Ubuntu in **Settings › Accessibility › Seeing › Text Size**, on Windows in **Settings › Accessibility › Text size**.

## Run it

There is no download yet. You need T3 Code, [Rust](https://rustup.rs), and:

- on macOS 15 or later, the Xcode Command Line Tools;
- on Ubuntu (tested on 26.04), `sudo apt install build-essential libxkbcommon-x11-0`;
- on Windows 11, the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++**, which includes the MSVC tools and the Windows SDK.

```sh
git clone https://github.com/creolabshq/t3-usage.git
cd t3-usage
cargo run --release
```

On macOS, **Open at login** needs an app bundle, so it will only work once there is a download. On Ubuntu and Windows, it starts the `t3-usage` program you ran, so keep it where it is.

On Ubuntu, `libxkbcommon-x11-0` lets the panel open in the corner of the screen and stay out of the dock. Without it, the desktop chooses the place, and the dock shows t3-usage while the panel is open.

## Development

```sh
cargo test
cargo run --features devtools -- --list-scenes
cargo run --features devtools -- --snap panel.png --scene busy --theme dark --size 359x705
```

The last command draws the panel into a PNG file with sample data and opens no window. On Linux, use `--size 387x737`: the panel has a margin for its shadow. To draw it at a larger text size, set `RUNE_TEXT_SCALE`, for example to `1.5`, and multiply the width and height in `--size` by the same number. The app started from the design in [`prototypes/panel.html`](prototypes/panel.html).

On Windows, builds without `devtools` open no console window, so they print nothing.

## License

[MIT](LICENSE). The app is built with [Rune](https://github.com/anomalyco/rune), and the provider logos come from [Lobe Icons](https://github.com/lobehub/lobe-icons). See [third-party notices](THIRD_PARTY_NOTICES.md). Product names and logos belong to their owners.
