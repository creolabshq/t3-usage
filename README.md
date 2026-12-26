# t3-usage

See what is left on your AI agent subscriptions, in the macOS menu bar.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/panel-dark.png">
  <img src="docs/panel-light.png" width="359" alt="The panel with sample data. Antigravity has 64% of its session left, two Claude subscriptions have 19% of the week left in total, and Codex has nothing left for a day.">
</picture>

t3-usage shows the limits that [T3 Code](https://github.com/pingdotgg/t3code) already tracks for Claude, Codex, Antigravity and other providers. It reads them from T3 Code every five minutes and makes no network requests of its own.

**This is an unofficial project. It is not affiliated with, endorsed by or supported by T3 Tools, Inc.**

## In the menu bar

You see the logo of each provider and what is left of its lowest limit. Limits that cover only some models, such as Fable, stay in the panel unless the provider has no other limit.

- **Outlined**: at this pace, the limit runs out before it resets.
- **Filled**: the limit is used up, or almost.
- **Dimmed**: the number is old. T3 Code is not running, or has not checked this provider for more than 15 minutes.

Click the icon to see every limit and when it resets. Its gauge is **green** if the limit lasts until its reset, **orange** if it runs out sooner at this pace, and **red** if it is used up, or almost. If a provider has several subscriptions, the gauge has one part for each of them. Totals follow the same rules as the Limits page in T3 Code, but cover only the subscriptions connected on this Mac, not those on machines linked to it. Custom HTTP quota sources are not shown.

The panel follows the light or dark mode of macOS. To choose one yourself, open the **⋯** menu, then **Appearance**.

macOS hides menu bar items that do not fit. To open the panel anyway, start t3-usage a second time. For a narrower icon, open the **⋯** menu and turn off **Show percentages**: each provider becomes a small gauge in the same colors.

## Run it

There is no download yet. You need macOS 15 or later, T3 Code, [Rust](https://rustup.rs) and the Xcode Command Line Tools.

```sh
git clone https://github.com/creolabshq/t3-usage.git
cd t3-usage
cargo run --release
```

**Open at login** needs an app bundle, so it will only work once there is a download.

## Development

```sh
cargo test
cargo run --features devtools -- --list-scenes
cargo run --features devtools -- --snap panel.png --scene busy --theme dark --size 359x705
```

The last command draws the panel into a PNG file with sample data and opens no window. The app started from the design in [`prototypes/panel.html`](prototypes/panel.html).

## License

[MIT](LICENSE). The app is built with [Rune](https://github.com/anomalyco/rune), and the provider logos come from [Lobe Icons](https://github.com/lobehub/lobe-icons). See [third-party notices](THIRD_PARTY_NOTICES.md). Product names and logos belong to their owners.
