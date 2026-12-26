#![deny(unsafe_code)]

mod brand;
mod limits;
#[cfg(target_os = "macos")]
mod menu_bar;
mod panel;
mod sample;
mod strip;
mod usage;
#[cfg(target_os = "linux")]
mod x11;

use limits::{Account, Failure};
use rune::{
    App, AppHandle, AppSpec, ColorScheme, Key, KeyEvent, PopupItem, PopupMenu, PopupMenuRequest,
    ResizeAnchor, Tray, TrayEvent, TrayItem, TraySpec, Tx, WindowOptions,
    login_item::{self, LoginItemOptions, LoginItemStatus},
    prefs::{Prefs, ToPrefsValue},
};
use std::{
    env,
    error::Error,
    process::Command,
    sync::{
        Once,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use strip::Reading;
use usage::{STALE_AFTER, Severity};

const ID: &str = "com.joancaron.t3-usage.dev";
const NAME: &str = "t3-usage";
const PERCENTAGES: &str = "show_percentages";
const APPEARANCE: &str = "appearance";
const AT_LOGIN: &str = "--at-login";
const REFRESH: Duration = Duration::from_secs(5 * 60);
const REOPEN: Duration = Duration::from_millis(300);
const RETRY: Duration = Duration::from_secs(60);
const MARGIN: f32 = 10.0;
const DAY: i64 = 24 * 60 * usage::MINUTE;
const LINUX: bool = cfg!(target_os = "linux");
const SANS: &str = if LINUX {
    "Adwaita Sans, Ubuntu Sans, Cantarell, Inter, system-ui, sans-serif"
} else {
    "system-ui, sans-serif"
};
const SCHEMES: [(&str, ColorScheme); 3] = [
    ("System", ColorScheme::System),
    ("Light", ColorScheme::Light),
    ("Dark", ColorScheme::Dark),
];

#[derive(Default)]
struct State {
    accounts: Vec<Account>,
    failure: Option<Failure>,
    hide_percentages: bool,
    scheme: ColorScheme,
    open_at_login: bool,
    closed_at: Option<Instant>,
    max_size: Option<(f32, f32)>,
    size: Option<(f32, f32)>,
    menu: Option<PopupMenuRequest>,
    desktop: Option<Desktop>,
}

struct Desktop {
    app: AppHandle<State>,
    tray: Tray,
    prefs: Prefs,
    requests: Sender<Request>,
}

enum Request {
    Refresh,
    OpenAtLogin(bool),
}

impl State {
    fn receive(&mut self, read: Result<Vec<Account>, Failure>, open_at_login: bool) {
        self.open_at_login = open_at_login;
        self.failure = read.as_ref().err().copied();
        if let Ok(reported) = read {
            let now = now();
            self.accounts.retain(|known| {
                now - known.checked_at < DAY
                    || reported.iter().any(|account| account.id == known.id)
            });
            for account in reported {
                match self
                    .accounts
                    .iter_mut()
                    .find(|known| known.id == account.id)
                {
                    Some(known) => *known = account,
                    None => self.accounts.push(account),
                }
            }
            if self.accounts.is_empty() {
                self.failure = Some(Failure::NoLimits);
            }
        }
        self.draw_tray();
    }

    fn draw_tray(&self) {
        let Some(Desktop { tray, .. }) = &self.desktop else {
            return;
        };
        let now = now();
        let sections = usage::sections(&self.accounts, now);
        let mut readings = Vec::new();
        let mut summary = Vec::new();
        for section in &sections {
            let Some(lowest) = section.lowest() else {
                continue;
            };
            let title = section.title();
            let age = now - section.checked_at;
            let stale = age > STALE_AFTER;
            readings.push(Reading {
                title,
                brand: brand::Brand::of(section.driver),
                left: lowest.left,
                severity: lowest.severity,
                dim: stale || self.failure.is_some(),
            });
            let mut spoken = format!("{title} {}%", lowest.left);
            if lowest.severity != Severity::Fine && lowest.left > 0 {
                spoken += ", runs out before it resets";
            }
            if stale {
                spoken += &format!(", {} ago", usage::span(age));
            }
            summary.push(spoken);
        }
        summary.extend(
            self.failure
                .map(|failure| panel::message(failure)[0].into()),
        );
        if let Err(error) = set_icon(tray, &readings, !self.hide_percentages) {
            eprintln!("Couldn’t draw the menu bar item: {error}");
        }
        let summary = summary.join("; ");
        tray.set_accessibility_label(format!("{NAME}: {summary}"));
        tray.set_tooltip(summary);
    }

    fn open_menu(&mut self, tx: &mut Tx) {
        let schemes =
            SCHEMES.map(|(name, scheme)| PopupItem::new(name, name).checked(scheme == self.scheme));
        let percentages = cfg!(target_os = "macos").then(|| {
            PopupItem::new("percentages", "Show percentages").checked(!self.hide_percentages)
        });
        let menu = PopupMenu::new()
            .items(percentages)
            .submenu("Appearance", PopupMenu::new().items(schemes))
            .item(PopupItem::new("login", "Open at login").checked(self.open_at_login))
            .separator()
            .item(PopupItem::new("open", "Open T3 Code"))
            .item(PopupItem::new("quit", "Quit t3-usage"));
        tx.popup_menu(
            menu,
            "settings",
            |state: &mut Self, picked, tx| match picked {
                Some("percentages") => state.toggle_percentages(),
                Some("login") => state.request(Request::OpenAtLogin(!state.open_at_login)),
                Some("open") => state.open_t3_code(tx),
                Some("quit") => tx.quit(),
                Some(name) => state.set_scheme(name, tx),
                None => {}
            },
        );
    }

    fn toggle_percentages(&mut self) {
        self.hide_percentages = !self.hide_percentages;
        self.save(PERCENTAGES, &!self.hide_percentages);
        self.draw_tray();
    }

    fn set_scheme(&mut self, name: &str, tx: &mut Tx) {
        let Some(scheme) = scheme(name) else { return };
        self.scheme = scheme;
        self.save(APPEARANCE, name);
        tx.set_color_scheme(scheme);
    }

    fn save(&mut self, key: &str, value: &(impl ToPrefsValue + ?Sized)) {
        if let Some(desktop) = &mut self.desktop
            && let Err(error) = desktop.prefs.set(key, value)
        {
            eprintln!("Couldn’t save the setting: {error}");
        }
    }

    fn open_t3_code(&mut self, tx: &mut Tx) {
        thread::spawn(|| {
            let open = |args: &[&str]| {
                let status = Command::new(if LINUX { "xdg-open" } else { "open" })
                    .args(args)
                    .status();
                status.is_ok_and(|status| status.success())
            };
            let opened = if LINUX {
                has_t3_code_links() && open(&["t3code://"])
            } else {
                open(&["-b", "com.t3tools.t3code"])
            };
            opened || open(&["https://t3.codes/download"])
        });
        tx.close_window();
    }

    fn request(&self, request: Request) {
        if let Some(desktop) = &self.desktop {
            desktop.requests.send(request).ok();
        }
    }

    fn toggle(&mut self, token: Option<String>, tx: &mut Tx) {
        let Some(desktop) = &self.desktop else { return };
        if desktop.app.is_visible() {
            tx.close_window();
        } else if self.closed_at.is_none_or(|at| at.elapsed() > REOPEN) {
            self.show(token, tx);
        }
    }

    fn show(&mut self, token: Option<String>, tx: &mut Tx) {
        let Some(Desktop { app, tray, .. }) = &self.desktop else {
            return;
        };
        let (width, height) = self.size.unwrap_or(panel::WINDOW);
        let place = if LINUX { corner(width) } else { below(tray) };
        if let Some((_, max_size)) = place {
            if LINUX {
                tx.resize_window_instant((width.min(max_size.0), height.min(max_size.1)));
            }
            self.max_size = Some(max_size);
        }
        tray.set_highlighted(true);
        let panel = app.clone();
        let open = move || {
            if let Some((position, _)) = place {
                #[cfg(target_os = "linux")]
                if let Err(error) = x11::claim_position(position) {
                    eprintln!("Couldn’t place the panel: {error}");
                }
                panel.set_position(position);
            }
            match token {
                Some(token) => panel.activate(token),
                None => panel.open(),
            }
        };
        if LINUX {
            app.update(move |_, _| open());
        } else {
            open();
        }
        self.request(Request::Refresh);
    }

    fn closed(&mut self, _: &mut Tx) {
        self.closed_at = Some(Instant::now());
        if let Some(desktop) = &self.desktop {
            desktop.tray.set_highlighted(false);
        }
    }

    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        match event.key {
            Key::Escape | Key::Command('w') => tx.close_window(),
            Key::Command('q') => tx.quit(),
            _ => return false,
        }
        true
    }
}

#[cfg(target_os = "macos")]
fn set_icon(tray: &Tray, readings: &[Reading], percentages: bool) -> Result<(), Box<dyn Error>> {
    let icons = strip::icons(readings, percentages)?;
    Ok(menu_bar::set_icon(tray, icons)?)
}

#[cfg(not(target_os = "macos"))]
fn set_icon(tray: &Tray, readings: &[Reading], _: bool) -> Result<(), Box<dyn Error>> {
    Ok(tray.set_icon(strip::tile(readings)?)?)
}

fn scheme(name: &str) -> Option<ColorScheme> {
    let known = SCHEMES.iter().find(|(known, _)| *known == name);
    known.map(|(_, scheme)| *scheme)
}

fn below(tray: &Tray) -> Option<((i32, i32), (f32, f32))> {
    let [x, y, width, height] = tray.rect()?;
    let center = x + width / 2;
    let display = rune::displays().into_iter().find(|display| {
        let (left, top) = display.position;
        (left..left + display.size.0 as i32).contains(&center)
            && (top..top + display.size.1 as i32).contains(&y)
    })?;
    let pixels = |points: f32| (f64::from(points) * display.scale) as i32;
    let panel = pixels(panel::WIDTH);
    let ((area_left, area_top), (area_width, area_height)) = display.work_area();
    let (first, last) = (
        area_left + pixels(MARGIN),
        area_left + area_width as i32 - panel - pixels(MARGIN),
    );
    let top = (y + height).max(area_top) + pixels(6.0);
    let room = area_top + area_height as i32 - top - pixels(MARGIN);
    Some((
        ((center - panel / 2).min(last).max(first), top),
        (panel::WIDTH, (f64::from(room) / display.scale) as f32),
    ))
}

fn corner(width: f32) -> Option<((i32, i32), (f32, f32))> {
    let displays = rune::displays();
    let primary = displays.iter().find(|display| display.primary);
    let display = primary.or(displays.first())?;
    let ((left, top), (area_width, area_height)) = display.work_area();
    let width = ((f64::from(width) * display.scale).round() as i32).min(area_width as i32);
    let points = |pixels: u32| (f64::from(pixels) / display.scale) as f32;
    Some((
        (left + area_width as i32 - width, top),
        (points(area_width), points(area_height)),
    ))
}

fn has_t3_code_links() -> bool {
    let handler = Command::new("xdg-mime")
        .args(["query", "default", "x-scheme-handler/t3code"])
        .output();
    handler.is_ok_and(|handler| !handler.stdout.trim_ascii().is_empty())
}

fn login_options() -> LoginItemOptions {
    LoginItemOptions::new().display_name(NAME).arg(AT_LOGIN)
}

fn set_open_at_login(enabled: bool) {
    let result = match login_item::set_enabled_with(enabled, &login_options()) {
        Ok(LoginItemStatus::RequiresApproval) => login_item::open_settings(),
        other => other.map(drop),
    };
    if let Err(error) = result {
        eprintln!("Couldn’t change Open at login: {error}");
    }
}

fn now() -> i64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |since_epoch| since_epoch.as_millis() as i64)
}

fn app() -> App<State> {
    let spec = AppSpec {
        families: (SANS, "monospace"),
        on_key: Some(State::key),
        scenes: sample::SCENES,
        ..AppSpec::new(NAME, panel::WINDOW, State::default, panel::view)
    };
    let app = App::new(spec)
        .window_options(
            WindowOptions::launcher_panel()
                .linux(|linux| linux.skip_taskbar(true))
                .macos(|macos| {
                    macos
                        .corner_radius(panel::RADIUS)
                        .shadow(true)
                        .nonactivating_panel(cfg!(target_os = "macos"))
                }),
        )
        .accessory()
        .keep_running()
        .on_focus(|_, focused, tx| {
            if !focused {
                tx.close_window();
            }
        })
        .on_close(State::closed)
        .on_popup_menu(|state, menu, _| state.menu = Some(menu))
        .on_reopen(|state, _, tx| {
            state.show(None, tx);
            true
        });
    if LINUX {
        app.resize_anchor(ResizeAnchor::TopRight)
    } else {
        app.fit_content_height()
    }
}

fn main() {
    let app = app();
    if rune::is_headless() {
        return app.run();
    }
    #[cfg(target_os = "linux")]
    let app = {
        x11::prefer();
        app.on_window(x11::remember)
    };
    rune::set_app_id(ID);
    if !rune::single_instance(ID) {
        return;
    }
    let handle = app.handle();
    let clicks = handle.clone();
    #[cfg(target_os = "macos")]
    let icon = strip::icons(&[], false).map(|[icon, _]| icon.template(true));
    #[cfg(not(target_os = "macos"))]
    let icon = strip::tile(&[]);
    let icon = icon.expect("the empty strip is a fixed drawing");
    let mut spec = TraySpec::new(ID, NAME, icon);
    if LINUX {
        spec = spec.menu(vec![
            TrayItem::action("show", "Show limits"),
            TrayItem::Separator,
            TrayItem::action("quit", "Quit t3-usage"),
        ]);
    }
    let at_login = env::args().any(|argument| argument == AT_LOGIN);
    let first_answer = Once::new();
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => clicks.update(|state, tx| state.toggle(token, tx)),
        TrayEvent::MenuOpened if !LINUX => clicks.update(|state, tx| state.toggle(None, tx)),
        TrayEvent::Menu(id) if id == "quit" => clicks.quit(),
        TrayEvent::Menu(_) => clicks.update(|state, tx| state.show(None, tx)),
        TrayEvent::HostChanged(shown) => first_answer.call_once(|| {
            if !shown && !at_login {
                #[cfg(target_os = "linux")]
                x11::wait_for_panel();
                clicks.update(|state, tx| state.show(None, tx));
            }
        }),
        _ => {}
    });
    let tray = match tray {
        Ok(tray) => tray,
        Err(error) => {
            eprintln!("Couldn’t add the menu bar item: {error}");
            std::process::exit(1);
        }
    };
    let prefs = Prefs::open(ID);
    let (requests, inbox) = mpsc::channel();
    let appearance = prefs.get::<String>(APPEARANCE);
    let scheme = appearance
        .and_then(|name| scheme(&name))
        .unwrap_or_default();
    let state = State {
        hide_percentages: prefs.get(PERCENTAGES) == Some(false),
        scheme,
        desktop: Some(Desktop {
            app: handle.clone(),
            tray,
            prefs,
            requests,
        }),
        ..State::default()
    };
    thread::spawn(move || {
        loop {
            let read = limits::read();
            let pause = if read.is_ok() { REFRESH } else { RETRY };
            let open_at_login = login_item::status_with(&login_options()).is_enabled();
            handle.update(move |state, _| state.receive(read, open_at_login));
            let first = match inbox.recv_timeout(pause) {
                Err(RecvTimeoutError::Disconnected) => return,
                request => request.ok(),
            };
            for request in first.into_iter().chain(inbox.try_iter()) {
                if let Request::OpenAtLogin(enabled) = request {
                    set_open_at_login(enabled);
                }
            }
        }
    });
    app.color_scheme(scheme).with_state(state).run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Env;
    use sample::{account, weekly};

    #[test]
    fn a_missing_provider_keeps_its_last_value_for_a_day() {
        let codex = || account("codex", 1, 0, [weekly(92, 8800)]);
        let grok = |age| account("grok", 1, age, [weekly(88, 6900)]);
        let mut state = State::default();
        let drivers = |state: &State| {
            let accounts = state.accounts.iter();
            accounts
                .map(|account| account.driver.clone())
                .collect::<Vec<_>>()
        };

        state.receive(Ok(vec![codex(), grok(1430)]), false);
        state.receive(Ok(vec![codex()]), false);
        assert_eq!(drivers(&state), ["codex", "grok"]);

        state.receive(Ok(vec![codex(), grok(1450)]), false);
        assert_eq!(drivers(&state), ["codex", "grok"]);

        state.receive(Err(Failure::NotRunning), false);
        assert_eq!(drivers(&state), ["codex", "grok"]);
        assert_eq!(state.failure, Some(Failure::NotRunning));

        state.receive(Ok(vec![codex()]), false);
        assert_eq!(drivers(&state), ["codex"]);
        assert_eq!(state.failure, None);
    }

    #[test]
    fn the_menu_in_the_panel_answers_once() {
        let app = app().in_window_popup_menus(true);
        let mut panel = app.headless_runtime(panel::WINDOW, Env::new(true, 1.0));
        let is_open = |state: &State| state.menu.as_ref().is_some_and(PopupMenuRequest::is_open);

        panel.click("settings");
        assert!(is_open(&panel.state));

        panel.click("menu-Dark");
        assert_eq!(panel.state.scheme, ColorScheme::Dark);
        assert!(!is_open(&panel.state));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_large_text_size_keeps_the_panel_on_the_screen() {
        let screens = [
            ((1280.0, 688.0), (701.0, 688.0)),
            ((500.0, 900.0), (500.0, 491.0)),
        ];
        for (screen, size) in screens {
            let app = app().in_window_popup_menus(true);
            let mut panel = app.headless_runtime(screen, Env::new(true, 1.0));
            panel.state.max_size = Some(screen);
            panel.set_system_text_scale(2.0);

            panel.click("settings");
            panel.frame(0.0);
            let drawn = panel.state.size.map(|(w, h)| (w.round(), h.round()));
            assert_eq!(drawn, Some(size));
        }
    }

    #[test]
    fn an_empty_report_says_so() {
        let mut state = State::default();
        state.receive(Ok(Vec::new()), false);
        assert_eq!(state.failure, Some(Failure::NoLimits));
    }
}
