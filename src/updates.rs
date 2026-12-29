mod feed;
mod stage;
#[cfg(test)]
mod tests;

use crate::{ID, State};
use rune::{AppHandle, MessageDialog, PopupItem, Tx, dirs::AppDirs};
use rune_base64::STANDARD;
use rune_update::{model::UpdateErrorKind, transport::UreqTransport};
use stage::Installation;
use std::{
    env,
    sync::{
        Arc, LazyLock,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FIRST_CHECK: Duration = Duration::from_secs(10);
const CHECK: Duration = Duration::from_secs(60 * 60);
const CHECK_AFTER_REFUSAL: Duration = Duration::from_secs(24 * 60 * 60);

#[cfg(feature = "distribution")]
const PINS: Option<(&str, &str)> = Some((env!("UPDATE_PUBLIC_KEY"), env!("APPLE_TEAM_ID")));
#[cfg(not(feature = "distribution"))]
const PINS: Option<(&str, &str)> = None;

static INSTALLATION: LazyLock<Option<Installation>> = LazyLock::new(|| {
    let (key, team) = PINS?;
    let key = STANDARD.decode(key).ok()?.try_into().ok()?;
    Some(Installation::new(
        feed::config(VERSION, key, team),
        env::current_exe().ok()?,
        AppDirs::new(ID)?.state().join("Updates"),
    ))
});

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Restart(String),
    Download(String),
}

#[derive(Default)]
pub struct Updates {
    offer: Option<Update>,
    restart: Option<Sender<()>>,
}

pub fn apply_if_asked() {
    rune_update::macos::run_if_asked(|| None);
}

fn install_on_quit() {
    if let Some(installation) = &*INSTALLATION {
        installation.install(false).ok();
    }
}

impl Updates {
    pub fn start(app: AppHandle<State>) -> Self {
        let Some(installation) = &*INSTALLATION else {
            return Self::default();
        };
        rune::fast_exit(install_on_quit);
        let (restart, clicks) = mpsc::channel();
        thread::spawn(move || {
            let mut pause = FIRST_CHECK;
            loop {
                match clicks.recv_timeout(pause) {
                    Ok(()) => match installation.install(true) {
                        Ok(()) => return app.quit(),
                        Err(error) => {
                            eprintln!("Couldn’t install the update: {error}");
                            app.update(|_, _| {
                                MessageDialog::error("t3-usage couldn’t install the update.")
                                    .detail(format!("Version {VERSION} keeps running."))
                                    .show();
                            });
                        }
                    },
                    Err(RecvTimeoutError::Timeout) => {
                        pause = CHECK;
                        match installation.check(Arc::new(UreqTransport::new())) {
                            Ok(offer) => app.update(|state, _| state.updates.offer = offer),
                            Err(error) => {
                                eprintln!("Couldn’t check for updates: {error}");
                                if !matches!(error.kind(), UpdateErrorKind::Io(_)) {
                                    pause = CHECK_AFTER_REFUSAL;
                                }
                            }
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Self {
            offer: None,
            restart: Some(restart),
        }
    }

    pub fn item(&self) -> Option<PopupItem> {
        let title = match self.offer.as_ref()? {
            Update::Restart(version) => format!("Restart to update to {version}"),
            Update::Download(version) => format!("Download version {version}"),
        };
        Some(PopupItem::new("update", title))
    }

    pub fn accept(&self, tx: &mut Tx) {
        match &self.offer {
            Some(Update::Restart(_)) => {
                if let Some(restart) = &self.restart {
                    restart.send(()).ok();
                }
            }
            Some(Update::Download(version)) => {
                if let Err(error) = tx.open_url(&feed::installer(version)) {
                    eprintln!("Couldn’t open the download: {error}");
                }
            }
            None => {}
        }
    }
}
