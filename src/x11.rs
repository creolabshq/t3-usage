use rune::{WindowHandle, raw_window_handle::RawWindowHandle};
use rune_x11::{
    XcbConn,
    properties::{WmSizeHints, WmSizeHintsSpecification},
};
use std::{
    env,
    error::Error,
    os::unix::process::CommandExt,
    process::Command,
    sync::{
        Once,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

const BACKEND: &str = "RUNE_UNIX_BACKEND";
const X11: &str = "x11";
const NO_WINDOW: u32 = 0;

static PANEL: AtomicU32 = AtomicU32::new(NO_WINDOW);
static CREATED: Once = Once::new();

pub fn prefer() {
    if env::var_os(BACKEND).is_none()
        && rune_xkb::x11::xkbcommon_x11_option().is_some()
        && XcbConn::connect(None).is_ok()
        && let Ok(program) = env::current_exe()
    {
        let mut command = Command::new(program);
        let error = command
            .args(env::args_os().skip(1))
            .env(BACKEND, X11)
            .exec();
        eprintln!("Couldn’t switch to X11: {error}");
    }
}

pub fn remember(panel: &WindowHandle) {
    let id = panel.with_raw_handle(|handle| match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        _ => NO_WINDOW,
    });
    PANEL.store(id.unwrap_or(NO_WINDOW), Relaxed);
    CREATED.call_once(|| {});
}

pub fn wait_for_panel() {
    if env::var_os(BACKEND).is_some_and(|backend| backend == X11) {
        CREATED.wait();
    }
}

pub fn claim_position((x, y): (i32, i32)) -> Result<(), Box<dyn Error>> {
    let panel = PANEL.load(Relaxed);
    if panel == NO_WINDOW {
        return Ok(());
    }
    let hints = WmSizeHints {
        position: Some((WmSizeHintsSpecification::ProgramSpecified, x, y)),
        ..WmSizeHints::new()
    };
    let (connection, _) = XcbConn::connect(None)?;
    hints.set_normal_hints(&connection, panel)?.check()?;
    Ok(())
}
