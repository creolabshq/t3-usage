use crate::{
    LINUX, State,
    brand::Brand,
    limits::Failure,
    usage::{self, Limit, MINUTE, Part, STALE_AFTER, Section, Severity, span},
};
use rune::{
    Align, Color, Cx, El, HasPopup, Icon, PopupEntry, PopupItem, PopupMenu, ScrollSpec, Side,
    SystemMaterial, TextStyle, Tx, col, el, icon, row, text,
};

pub const WIDTH: f32 = 359.0;
pub const RADIUS: f32 = if LINUX {
    15.0
} else if cfg!(windows) {
    8.0
} else {
    16.0
};
const SURFACE: [(u32, f32); 2] = if cfg!(windows) {
    [(0xf9f9fa, 0.93), (0x2b2b2d, 0.92)]
} else {
    [(0xf7f7f9, 0.88), (0x242529, 0.84)]
};
const EDGE: (f32, [f32; 2]) = if cfg!(windows) {
    (1.0, [0.0, 0.07])
} else {
    (0.5, [0.7, 0.2])
};
const MARGINS: [f32; 4] = if LINUX {
    [6.0, 8.0, 26.0, 20.0]
} else {
    [0.0; 4]
};
pub const WINDOW: (f32, f32) = (
    WIDTH + MARGINS[1] + MARGINS[3],
    if LINUX { 1000.0 } else { 400.0 },
);
const MENU_ROOM: f32 = 380.0;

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
static CHECK: Icon = Icon::svg(
    "check",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="m3.5 8.5 3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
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
            surface: match (LINUX, dark) {
                (true, true) => Color::srgb(0x36363a),
                (true, false) => Color::WHITE,
                (false, _) => Color::srgb(surface).alpha(alpha),
            },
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
    let theme = Theme::new(state.scheme.is_dark(cx.system_dark()));
    let mut scale = 1.0;
    if LINUX {
        scale = cx.system_text_scale();
        if let Some((width, height)) = state.max_size {
            scale = scale.min(width / WINDOW.0).min(height / MENU_ROOM);
        }
        cx.zoom(scale);
        cx.press_on_return();
    } else if cfg!(windows) {
        let text_scale = cx.system_text_scale();
        state.text_scale.set(Some(text_scale));
        scale = state.zoom.unwrap_or(text_scale);
        cx.zoom(scale);
    }
    let pinned = state.zoom.is_some_and(|zoom| zoom != 1.0);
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
        .fill(theme.surface);
    if let Some((_, max_height)) = state.max_size {
        let height = max_height / scale - MARGINS[0] - MARGINS[2];
        panel = panel.max_h(height);
        if pinned {
            panel = panel.min_h(height);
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
    let menu = state.menu.as_ref().filter(|menu| menu.is_open());
    let panel = panel
        .children(pinned.then(|| el().grow(1.0)))
        .children((!loading).then(|| line(&theme).key("rule")))
        .child(footer(status, menu.is_some(), &theme));
    let root = if LINUX {
        el().child(framed(panel, menu.is_some(), scale, &theme))
    } else {
        el().radius(RADIUS)
            .items_start()
            .system_material(SystemMaterial::Popover)
            .child(panel.border(EDGE.0, theme.edge))
    };
    root.children(menu.map(|request| menu_over(request.menu(), &theme)))
}

fn framed(panel: El, menu_open: bool, scale: f32, theme: &Theme) -> El {
    let [top, right, bottom, left] = MARGINS;
    let alphas = if theme.dark {
        [0.06, 0.35, 0.3]
    } else {
        [0.0, 0.08, 0.18]
    };
    col()
        .absolute(0.0, 0.0)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .min_h(if menu_open { MENU_ROOM } else { 0.0 })
        .on_layout_tx(move |state: &mut State, [_, _, width, height], tx| {
            let size = (width * scale, height * scale);
            state.size = Some(size);
            tx.resize_window_instant(size);
        })
        .child(raised(panel, [1.0, 6.0, 20.0], alphas))
}

fn raised(surface: El, [line, y, blur]: [f32; 3], [inner, outer, shadow]: [f32; 3]) -> El {
    surface
        .border(line, Color::WHITE.alpha(inner))
        .outline(line, 0.0, Color::BLACK.alpha(outer))
        .shadow(y, blur, Color::BLACK.alpha(shadow))
}

fn menu_over(menu: &PopupMenu, theme: &Theme) -> El {
    let (surface, alphas) = if theme.dark {
        (0x323338, [0.16, 0.6, 0.4])
    } else {
        (0xfdfdfe, [0.0, 0.18, 0.2])
    };
    let list = col()
        .key("menu")
        .role("menu")
        .label("Settings")
        .anchored("settings", Side::Top, Align::End, 6.0)
        .modal_tx(true, |_: &mut State, tx| tx.resolve_popup_menu(None))
        .focus_group()
        .focus_return("settings")
        .min_w(182.0)
        .padding(5.0)
        .radius(10.0)
        .fill(Color::srgb(surface))
        .children(menu.entries().iter().map(|entry| menu_entry(entry, theme)));
    raised(list, [0.5, 10.0, 30.0], alphas)
}

fn menu_entry(entry: &PopupEntry, theme: &Theme) -> El {
    let separator = || line(theme).mx(10.0).my(5.0);
    match entry {
        PopupEntry::Item(item) => menu_item(item, theme),
        PopupEntry::Submenu { title, menu, .. } => col()
            .role("group")
            .label(title.as_str())
            .child(
                text(title.as_str())
                    .font(SMALL)
                    .color(theme.soft)
                    .px(10.0)
                    .py(4.0)
                    .a11y_hidden(),
            )
            .children(menu.entries().iter().map(|entry| menu_entry(entry, theme)))
            .child(separator()),
        _ => separator(),
    }
}

fn menu_item(item: &PopupItem, theme: &Theme) -> El {
    let id = item.id().to_owned();
    let choice = row()
        .key(format!("menu-{id}"))
        .label(item.title())
        .py(5.0)
        .pl(26.0)
        .pr(10.0)
        .radius(5.0)
        .hover(theme.hover)
        .focusable(true)
        .keyboard_focus_only()
        .focus_ring(2.0, -1.0, theme.ink)
        .on_press(move |_: &mut State, tx: &mut Tx| tx.resolve_popup_menu(Some(&id)))
        .child(text(item.title()).font(BODY).color(theme.ink));
    let choice = match item.id() {
        "update" | "open" | "quit" => choice.role("menuitem"),
        "percentages" | "login" => choice.role("menuitemcheckbox").checked(item.is_checked()),
        _ => choice.role("menuitemradio").checked(item.is_checked()),
    };
    let tick = || icon(&CHECK, 14.0).color(theme.ink).absolute(7.0, 6.0);
    choice.children(item.is_checked().then(tick))
}

fn footer(status: Option<String>, menu_open: bool, theme: &Theme) -> El {
    let mut settings = row()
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
        .on_press(State::open_menu);
    if LINUX {
        settings = settings.has_popup(HasPopup::Menu).expanded(menu_open);
    }
    let dots = icon(&DOTS, 16.0).group_color(theme.ink);
    let settings = if menu_open {
        settings.fill(theme.hover).child(dots.color(theme.ink))
    } else {
        settings.child(dots.color(theme.soft))
    };
    row()
        .key("footer")
        .h(44.0)
        .pl(20.0)
        .pr(14.0)
        .items_center()
        .children(status.map(|status| text(status).font(SMALL).color(theme.soft)))
        .child(el().grow(1.0))
        .child(settings)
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
