use crate::{
    State,
    limits::{Account, Failure, Kind, Window},
    now,
    usage::MINUTE,
};

type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    ("normal", |state| state.accounts = normal(5)),
    ("busy", |state| state.accounts = busy()),
    ("closed", |state| {
        state.accounts = normal(180);
        state.failure = Some(Failure::NotRunning);
    }),
    ("missing", |state| {
        state.failure = Some(Failure::NotInstalled);
    }),
    ("many", |state| state.accounts = many()),
    ("providers", |state| state.accounts = providers()),
];

pub fn session(left: u8, resets_in: i64) -> Window {
    window("five_hour", Kind::Session, "Session", left, Some(resets_in))
}

pub fn weekly(left: u8, resets_in: i64) -> Window {
    window("seven_day", Kind::Weekly, "Weekly", left, Some(resets_in))
}

pub fn window(id: &str, kind: Kind, label: &str, left: u8, resets_in: Option<i64>) -> Window {
    Window {
        id: id.into(),
        kind,
        label: label.into(),
        used: f64::from(100 - left),
        resets_at: resets_in.map(|minutes| now() + minutes * MINUTE),
        minutes: match kind {
            Kind::Session => Some(300.0),
            Kind::Weekly => Some(10_080.0),
            Kind::Monthly | Kind::Other => None,
        },
    }
}

pub fn account(driver: &str, id: u8, age: i64, windows: impl Into<Vec<Window>>) -> Account {
    Account {
        id: format!("{driver}-{id}"),
        driver: driver.into(),
        name: None,
        plan: None,
        checked_at: now() - age * MINUTE,
        windows: windows.into(),
    }
}

fn fable(left: u8, resets_in: i64) -> Window {
    window(
        "seven_day_fable",
        Kind::Weekly,
        "Fable",
        left,
        Some(resets_in),
    )
}

fn antigravity(age: i64, session: (u8, i64), weekly: (u8, i64)) -> Account {
    let windows = [
        window(
            "gemini-5h",
            Kind::Session,
            "Session",
            session.0,
            Some(session.1),
        ),
        window(
            "gemini-weekly",
            Kind::Weekly,
            "Weekly",
            weekly.0,
            Some(weekly.1),
        ),
        window("3p-weekly", Kind::Weekly, "Claude and GPT", 100, None),
    ];
    account("antigravity", 1, age, windows)
}

fn normal(age: i64) -> Vec<Account> {
    vec![
        account(
            "claudeAgent",
            1,
            age,
            [session(88, 140), weekly(64, 3000), fable(90, 3000)],
        ),
        account("claudeAgent", 2, age, [weekly(85, 5200), fable(97, 5200)]),
        account("codex", 1, age, [weekly(92, 8800)]),
        antigravity(age, (80, 170), (88, 6900)),
    ]
}

fn busy() -> Vec<Account> {
    vec![
        account(
            "claudeAgent",
            1,
            5,
            [session(0, 1988), weekly(0, 1988), fable(58, 1988)],
        ),
        account(
            "claudeAgent",
            2,
            5,
            [session(72, 191), weekly(38, 7140), fable(66, 7140)],
        ),
        account("codex", 1, 5, [weekly(0, 1900)]),
        antigravity(5, (64, 160), (81, 7238)),
    ]
}

fn many() -> Vec<Account> {
    let mut accounts = normal(5);
    accounts.push(account(
        "claudeAgent",
        3,
        5,
        [session(41, 60), weekly(9, 9000)],
    ));
    accounts.push(account(
        "claudeAgent",
        4,
        5,
        [session(100, 300), weekly(77, 8000)],
    ));
    let monthly = window("monthly", Kind::Monthly, "Monthly", 47, Some(20_000));
    accounts.push(Account {
        name: Some("Cursor".into()),
        ..account("cursor", 1, 5, [monthly])
    });
    accounts.push(Account {
        name: Some("Grok".into()),
        ..account("grok", 1, 45, [weekly(100, 9000)])
    });
    accounts
}

fn providers() -> Vec<Account> {
    [
        "acpRegistry",
        "antigravity",
        "claudeAgent",
        "codex",
        "cursor",
        "fx",
        "githubCopilot",
        "grok",
        "kiro",
        "muse",
        "opencode",
        "pi",
    ]
    .into_iter()
    .map(|driver| account(driver, 1, 5, [weekly(72, 6000)]))
    .collect()
}
