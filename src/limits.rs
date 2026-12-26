use rune_json::Node;
use rune_time::parse_rfc3339;
use std::{
    env,
    io::{self, ErrorKind},
    path::Path,
    process::{Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const COMMANDS: &[&str] = if cfg!(target_os = "linux") {
    &[".t3/bin/t3", ".local/bin/t3"]
} else if cfg!(windows) {
    &[".t3/bin/t3.cmd"]
} else {
    &[".t3/bin/t3"]
};
const COMMAND_NOT_FOUND: i32 = 127;
const DEADLINE: Duration = Duration::from_secs(60);
#[cfg(not(windows))]
const KILL: [&str; 2] = ["kill", "-9"];
#[cfg(windows)]
const KILL: [&str; 4] = ["taskkill", "/T", "/F", "/PID"];
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Session,
    Weekly,
    Monthly,
    Other,
}

#[derive(Clone, Debug)]
pub struct Window {
    pub id: String,
    pub kind: Kind,
    pub label: String,
    pub used: f64,
    pub resets_at: Option<i64>,
    pub minutes: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: String,
    pub driver: String,
    pub name: Option<String>,
    pub plan: Option<String>,
    pub checked_at: i64,
    pub windows: Vec<Window>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NotInstalled,
    NotRunning,
    NoLimits,
    Unreadable,
}

pub fn read() -> Result<Vec<Account>, Failure> {
    let home = env::home_dir().ok_or(Failure::NotInstalled)?;
    let mut failure = Failure::NotInstalled;
    for command in COMMANDS {
        match report(&home.join(command)) {
            Err(Failure::NotInstalled) => {}
            Err(other) => failure = other,
            accounts => return accounts,
        }
    }
    Err(failure)
}

fn report(command: &Path) -> Result<Vec<Account>, Failure> {
    if let Ok(false) = command.try_exists() {
        return Err(Failure::NotInstalled);
    }
    let output = run(Command::new(command).args(["usage", "limits"]), DEADLINE);
    let output = output.map_err(|error| match error.kind() {
        ErrorKind::NotFound => Failure::NotInstalled,
        _ => Failure::Unreadable,
    })?;
    if output.status.success() {
        str::from_utf8(&output.stdout)
            .ok()
            .and_then(parse)
            .ok_or(Failure::Unreadable)
    } else if output.status.code() == Some(COMMAND_NOT_FOUND) {
        Err(Failure::NotInstalled)
    } else if String::from_utf8_lossy(&output.stderr).contains("requires a running T3 Code") {
        Err(Failure::NotRunning)
    } else {
        Err(Failure::Unreadable)
    }
}

fn run(command: &mut Command, deadline: Duration) -> io::Result<Output> {
    let child = quiet(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let id = child.id().to_string();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    receiver.recv_timeout(deadline).unwrap_or_else(|_| {
        let [kill, args @ ..] = KILL;
        quiet(Command::new(kill).args(args).arg(&id)).status()?;
        Err(ErrorKind::TimedOut.into())
    })
}

fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    command
}

pub fn parse(json: &str) -> Option<Vec<Account>> {
    let document = rune_json::parse(json).ok()?;
    let accounts = document.root().get("accounts")?.iter_array()?;
    Some(accounts.filter_map(account).collect())
}

fn account(node: Node) -> Option<Account> {
    let limits = node.get("limits")?;
    let windows: Vec<_> = limits
        .get("windows")?
        .iter_array()?
        .filter_map(window)
        .collect();
    if windows.is_empty() {
        return None;
    }
    Some(Account {
        id: text(node, "id")?,
        driver: text(node, "driver")?,
        name: text(node, "displayName").filter(|name| !name.contains('@')),
        plan: text(node, "plan"),
        checked_at: time(limits, "checkedAt")?,
        windows,
    })
}

fn window(node: Node) -> Option<Window> {
    Some(Window {
        id: text(node, "id")?,
        kind: match node.get("kind")?.as_str()? {
            "session" => Kind::Session,
            "weekly" => Kind::Weekly,
            "monthly" => Kind::Monthly,
            _ => Kind::Other,
        },
        label: text(node, "label")?,
        used: node.get("usedPercent")?.as_f64()?.clamp(0.0, 100.0),
        resets_at: time(node, "resetsAt"),
        minutes: node
            .get("windowDurationMins")
            .and_then(Node::as_f64)
            .filter(|minutes| *minutes > 0.0),
    })
}

fn text(node: Node, key: &str) -> Option<String> {
    node.get(key)?.as_str().map(str::to_owned)
}

fn time(node: Node, key: &str) -> Option<i64> {
    let time = parse_rfc3339(node.get(key)?.as_str()?).ok()?;
    i64::try_from(time.to_unix_nanos().ok()? / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_command_that_hangs_times_out() {
        let hang: &[&str] = if cfg!(windows) {
            &["ping", "-n", "60", "127.0.0.1"]
        } else {
            &["sleep", "60"]
        };
        let mut command = Command::new(hang[0]);
        let error = run(command.args(&hang[1..]), Duration::from_millis(50)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
    }

    #[test]
    fn a_missing_command_is_not_installed() {
        let missing = report(Path::new("missing/.t3/bin/t3.cmd"));
        assert_eq!(missing.err(), Some(Failure::NotInstalled));
    }

    #[test]
    fn a_report_is_read_without_the_email() {
        let json = r#"{ "accounts": [
            { "id": "env:codex", "driver": "codex" },
            { "id": "env:grok", "driver": "grok", "limits": { "checkedAt": "2026-12-26T08:56:00.000Z", "windows": [] } },
            {
                "id": "env:claudeAgent",
                "driver": "claudeAgent",
                "displayName": "someone@example.com",
                "email": "someone@example.com",
                "plan": null,
                "limits": {
                    "checkedAt": "2026-12-26T08:56:00.000Z",
                    "windows": [
                        { "id": "seven_day", "kind": "weekly", "label": "Weekly", "usedPercent": 36, "resetsAt": "2026-12-26T09:56:00.000Z", "windowDurationMins": 10080 },
                        { "id": "extra", "kind": "new", "label": "Extra", "usedPercent": 120 }
                    ]
                }
            }
        ] }"#;
        let accounts = parse(json).unwrap();
        assert!(!format!("{accounts:?}").contains('@'));

        let [account] = &accounts[..] else {
            panic!("{accounts:?}")
        };
        let [weekly, extra] = &account.windows[..] else {
            panic!("{account:?}")
        };
        assert_eq!(weekly.kind, Kind::Weekly);
        assert_eq!(weekly.used, 36.0);
        assert_eq!(weekly.minutes, Some(10_080.0));
        assert_eq!(weekly.resets_at, Some(account.checked_at + 3_600_000));
        assert_eq!(extra.kind, Kind::Other);
        assert_eq!(extra.used, 100.0);
        assert_eq!((extra.resets_at, extra.minutes), (None, None));
    }

    #[test]
    fn other_output_is_refused() {
        assert!(parse("Usage requires a running T3 Code server.").is_none());
        assert!(parse(r#"{ "error": "unavailable" }"#).is_none());
    }
}
