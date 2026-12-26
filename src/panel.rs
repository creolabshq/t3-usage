use crate::{
    State,
    brand::Brand,
    limits::Failure,
    usage::{self, Limit, MINUTE, Part, STALE_AFTER, Section, Severity, span},
};
use rune::{Color, Cx, El, Icon, ScrollSpec, SystemMaterial, TextStyle, col, el, icon, row, text};

pub const WIDTH: f32 = 359.0;
#[cfg(not(windows))]
pub const RADIUS: f32 = 16.0;
#[cfg(windows)]
pub const RADIUS: f32 = 8.0;
#[cfg(not(windows))]
pub const FAMILIES: (&str, &str) = ("system-ui, sans-serif", "monospace");
#[cfg(windows)]
pub const FAMILIES: (&str, &str) = ("Segoe UI Variable Text, Segoe UI, sans-serif", "monospace");
#[cfg(not(windows))]
const SURFACE: [(u32, f32); 2] = [(0xf7f7f9, 0.88), (0x242529, 0.84)];
#[cfg(windows)]
const SURFACE: [(u32, f32); 2] = [(0xf9f9fa, 0.93), (0x2b2b2d, 0.92)];
#[cfg(not(windows))]
const EDGE: (f32, [f32; 2]) = (0.5, [0.7, 0.2]);
#[cfg(windows)]
const EDGE: (f32, [f32; 2]) = (1.0, [0.0, 0.07]);

const BODY: TextStyle = TextStyle::new(13.0, 400.0).lh(16.9);
const BUTTON: TextStyle = TextStyle::new(13.0, 500.0).lh(16.9);
const HEADING: TextStyle = TextStyle::new(14.0, 600.0).lh(18.2);
const SMALL: TextStyle = TextStyle::new(12.0, 400.0).lh(15.6);
const FORECAST: TextStyle = TextStyle::new(12.0, 500.0).lh(15.6);
const FIGURE: TextStyle = TextStyle::new(12.0, 600.0).lh(15.6).features("'tnum' 1");
const VALUE: TextStyle = TextStyle::new(15.0, 600.0).lh(19.5).features("'tnum' 1");

const COLUMNS: usize = 3;
const GAUGE: f32 = 12.0;

static DOTS: Icon = Icon::svg(
    "dots",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="3" cy="8" r="1.3"/><circle cx="8" cy="8" r="1.3"/><circle cx="13" cy="8" r="1.3"/></svg>"#,
);

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    old: bool,
    ink: Color,
    soft: Color,
    track: Color,
    line: Color,
    hover: Color,
    surface: Color,
    edge: Color,
    on_ink: Color,
}

impl Theme {
    fn new(dark: bool) -> Self {
        let ink = Color::srgb(if dark { 0xf2f2f4 } else { 0x1b1b1d });
        let pick = |on_dark, on_light| if dark { on_dark } else { on_light };
        let shade = |alpha| if dark { Color::WHITE } else { Color::BLACK }.alpha(alpha);
        let (surface, alpha) = SURFACE[usize::from(dark)];
        Self {
            dark,
            old: false,
            ink,
            soft: ink.alpha(pick(0.66, 0.68)),
            track: ink.alpha(pick(0.14, 0.13)),
            line: shade(0.1),
            hover: shade(pick(0.1, 0.07)),
            surface: Color::srgb(surface).alpha(alpha),
            edge: Color::WHITE.alpha(EDGE.1[usize::from(dark)]),
            on_ink: Color::srgb(if dark { 0x1b1b1d } else { 0xffffff }),
        }
    }

    fn faded(self) -> Self {
        Self {
            old: true,
            ink: self.soft,
            ..self
        }
    }

    fn figure(&self, severity: Severity) -> Color {
        match severity {
            Severity::Out if !self.old => severity.color(self.dark),
            _ => self.ink,
        }
    }
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let text_scale = if cfg!(target_os = "macos") {
        1.0
    } else {
        cx.system_text_scale()
    };
    state.text_scale.set(Some(text_scale));
    let zoom = state.zoom.unwrap_or(text_scale);
    cx.zoom(zoom);
    let theme = Theme::new(state.scheme.is_dark(cx.system_dark()));
    let now = cx.unix_ms();
    cx.wake_at_unix(now + MINUTE);
    let checked_at = state
        .accounts
        .iter()
        .map(|account| account.checked_at)
        .max();
    let sections = usage::sections(&state.accounts, now);
    let mut panel = col()
        .key("panel")
        .role("dialog")
        .label("t3-usage")
        .w(WIDTH)
        .radius(RADIUS)
        .fill(theme.surface)
        .border(EDGE.0, theme.edge);
    if let Some(max_height) = state.max_height {
        panel = panel.max_h(max_height);
        if zoom != 1.0 {
            panel = panel.min_h(max_height);
        }
    }
    if let Some(failure) = state.failure {
        panel = panel.child(notice(failure, &theme));
        if !sections.is_empty() {
            panel = panel.child(line(&theme).key("divider"));
        }
    }
    if !sections.is_empty() {
        let accounts = sections.iter().map(|section| {
            let age = now - section.checked_at;
            let lags = checked_at.is_some_and(|newest| newest - section.checked_at > STALE_AFTER);
            let dim = state.failure.is_some() || age > STALE_AFTER;
            let theme = if dim { theme.faded() } else { theme };
            account(section, lags.then(|| checked(age)), &theme)
        });
        panel = panel.child(
            col()
                .key("limits")
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(24.0)
                .child(
                    col()
                        .px(20.0)
                        .pt(22.0)
                        .pb(24.0)
                        .gap(36.0)
                        .children(accounts),
                ),
        );
    }
    let loading = state.failure.is_none() && sections.is_empty();
    let status = match checked_at {
        Some(at) => Some(checked(now - at)),
        None => loading.then(|| "Checking…".into()),
    };
    el().radius(RADIUS)
        .items_start()
        .system_material(SystemMaterial::Popover)
        .child(
            panel
                .children((zoom != 1.0).then(|| el().grow(1.0)))
                .children((!loading).then(|| line(&theme).key("rule")))
                .child(footer(status, &theme)),
        )
}

fn footer(status: Option<String>, theme: &Theme) -> El {
    row()
        .key("footer")
        .h(44.0)
        .pl(20.0)
        .pr(14.0)
        .items_center()
        .children(status.map(|status| text(status).font(SMALL).color(theme.soft)))
        .child(el().grow(1.0))
        .child(
            row()
                .key("settings")
                .role("button")
                .label("Settings")
                .size(28.0, 28.0)
                .center()
                .radius(6.0)
                .hover_group()
                .hover(theme.hover)
                .focusable(true)
                .keyboard_focus_only()
                .focus_ring(2.0, -1.0, theme.ink)
                .on_press(State::open_menu)
                .child(icon(&DOTS, 16.0).color(theme.soft).group_color(theme.ink)),
        )
}

fn checked(age: i64) -> String {
    format!("Checked {} ago", span(age))
}

fn line(theme: &Theme) -> El {
    el().h(1.0).fill(theme.line)
}

pub fn message(failure: Failure) -> [&'static str; 3] {
    match failure {
        Failure::NotInstalled => [
            "T3 Code isn’t installed",
            "t3-usage reads its limits.",
            "Get T3 Code",
        ],
        Failure::NotRunning => [
            "T3 Code isn’t running",
            "Open it to get the latest limits.",
            "Open T3 Code",
        ],
        Failure::NoLimits => [
            "No limits yet",
            "T3 Code hasn’t reported any.",
            "Open T3 Code",
        ],
        Failure::Unreadable => [
            "Can’t read T3 Code’s limits",
            "Check that it’s up to date.",
            "Open T3 Code",
        ],
    }
}

fn notice(failure: Failure, theme: &Theme) -> El {
    let [title, hint, action] = message(failure);
    row()
        .key("notice")
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(HEADING).color(theme.ink))
                .child(text(hint).font(SMALL).color(theme.soft).wrap()),
        )
        .child(
            row()
                .key("open")
                .role("button")
                .px(12.0)
                .py(6.0)
                .radius(6.0)
                .fill(theme.ink)
                .focusable(true)
                .keyboard_focus_only()
                .focus_ring(2.0, 2.0, theme.ink)
                .on_press(State::open_t3_code)
                .child(text(action).font(BUTTON).color(theme.on_ink)),
        )
}

fn account(section: &Section, checked: Option<String>, theme: &Theme) -> El {
    let brand = Brand::of(section.driver);
    let color = brand.map_or(theme.ink, |brand| brand.color(theme.dark));
    let count = section.accounts.len();
    let aside = checked.or_else(|| (count > 1).then(|| format!("{count} subscriptions")));
    col()
        .gap(20.0)
        .child(
            row()
                .mb(-6.0)
                .gap(8.0)
                .items_center()
                .children(brand.map(|brand| icon(&brand.logo, 16.0).color(color)))
                .child(
                    text(section.title())
                        .font(HEADING)
                        .color(color)
                        .role("heading"),
                )
                .child(el().grow(1.0))
                .children(aside.map(|aside| text(aside).font(SMALL).color(theme.soft))),
        )
        .children(section.limits.iter().map(|item| limit(item, theme)))
}

fn limit(limit: &Limit, theme: &Theme) -> El {
    let count = limit.parts.len();
    let split = count > 1;
    let reset = limit
        .parts
        .iter()
        .flatten()
        .next()
        .and_then(|part| part.reset.as_deref());
    let columns = if count == 4 { 2 } else { count.min(COLUMNS) };
    let cells = limit.parts.iter().enumerate().map(|(index, part)| {
        let label = if split {
            format!("{}, subscription {} of {count}", limit.label, index + 1)
        } else {
            limit.label.clone()
        };
        cell(part.as_ref(), label, columns, theme)
    });
    let head = row()
        .gap(8.0)
        .items_baseline()
        .child(text(limit.label.as_str()).font(BODY).color(theme.ink))
        .children(
            reset
                .filter(|_| !split)
                .map(|reset| text(reset).font(SMALL).color(theme.soft)),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .gap(3.6)
                .items_baseline()
                .child(
                    text(format!("{}%", limit.left))
                        .font(VALUE)
                        .color(theme.figure(limit.severity)),
                )
                .child(text("left").font(SMALL).color(theme.soft)),
        );
    col()
        .gap(8.0)
        .child(if split { head } else { head.a11y_hidden() })
        .child(el().equal_columns(columns).gaps(12.0, 17.0).children(cells))
}

fn cell(part: Option<&Part>, label: String, columns: usize, theme: &Theme) -> El {
    let Some(part) = part else {
        return row().h(GAUGE).items_center().child(
            text("Not reported")
                .font(SMALL)
                .color(theme.soft)
                .label(format!("{label}: not reported")),
        );
    };
    let fill = part.severity.color(theme.dark);
    let rest = match part.severity {
        Severity::Out => fill.alpha(0.35),
        _ => theme.track,
    };
    let left = f64::from(part.left);
    let ticks = match columns {
        1 => 46,
        2 => 22,
        _ => 14,
    };
    let lit = (left / 100.0 * f64::from(ticks)).round() as u8;
    let lit = lit.max(part.left.min(1));
    let runs_out = part.runs_out.as_deref().filter(|_| !theme.old);
    let details = [part.reset.as_deref(), runs_out].into_iter().flatten();
    let spoken = details.fold(format!("{left}% left"), |spoken, detail| {
        spoken + ", " + detail
    });
    let gauge = row()
        .role("meter")
        .label(label)
        .range_value(left, 0.0, 100.0)
        .a11y_value(spoken)
        .gap(3.0)
        .children((0..ticks).map(|tick| {
            let color = if tick < lit { fill } else { rest };
            el().w(4.0).h(GAUGE).radius(1.5).fill(color)
        }))
        .opacity(if theme.old { 0.5 } else { 1.0 });
    let note = |content: &str| {
        text(content)
            .font(FORECAST)
            .color(theme.ink)
            .wrap()
            .no_wrap_range("Runs out in ".len()..content.len())
            .a11y_hidden()
    };
    let split = columns > 1;
    let mut cell = col().child(gauge);
    if split {
        cell = cell.child(
            if columns < COLUMNS { row() } else { col() }
                .a11y_hidden()
                .mt(8.0)
                .gaps(0.0, 6.3)
                .child(
                    text(format!("{}%", part.left))
                        .font(FIGURE)
                        .color(theme.figure(part.severity)),
                )
                .children(
                    part.reset
                        .as_deref()
                        .map(|reset| text(reset).font(SMALL).color(theme.soft)),
                ),
        );
    }
    cell.children(runs_out.map(|runs_out| match split {
        true => note(runs_out).mt(2.0),
        false => note(&format!("{runs_out} at this pace")).mt(8.0),
    }))
}
