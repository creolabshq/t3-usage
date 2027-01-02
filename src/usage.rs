use crate::{
    brand::Brand,
    limits::{Account, Kind, Window},
};
use rune::Color;
use std::collections::BTreeMap;

pub const MINUTE: i64 = 60_000;
pub const STALE_AFTER: i64 = 15 * MINUTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Fine,
    Short,
    Out,
}

impl Severity {
    pub fn color(self, dark: bool) -> Color {
        Color::srgb(match (self, dark) {
            (Self::Fine, true) => 0x58cf86,
            (Self::Fine, false) => 0x1d9a4e,
            (Self::Short, true) => 0xffb340,
            (Self::Short, false) => 0xc87000,
            (Self::Out, true) => 0xff776b,
            (Self::Out, false) => 0xc92324,
        })
    }
}

pub struct Section<'a> {
    pub driver: &'a str,
    pub checked_at: i64,
    pub accounts: Vec<&'a Account>,
    pub limits: Vec<Limit>,
}

pub struct Limit {
    pub id: String,
    pub label: String,
    pub left: u8,
    pub severity: Severity,
    pub parts: Vec<Option<Part>>,
}

pub struct Part {
    pub left: u8,
    pub severity: Severity,
    pub reset: Option<String>,
    pub runs_out: Option<String>,
}

impl<'a> Section<'a> {
    pub fn title(&self) -> &'a str {
        let first = self
            .accounts
            .iter()
            .find_map(|account| account.name.as_deref());
        let Some(brand) = Brand::of(self.driver) else {
            return first.unwrap_or(self.driver);
        };
        if brand.keep_reported_name
            && let Some(name) = first
            && self
                .accounts
                .iter()
                .all(|account| account.name.as_deref() == Some(name))
        {
            return name;
        }
        brand.name
    }

    pub fn lowest(&self) -> Option<&Limit> {
        let main = self.limits.iter().filter(|limit| !is_side(&limit.id));
        main.min_by_key(|limit| limit.left)
            .or_else(|| self.limits.iter().min_by_key(|limit| limit.left))
    }
}

fn is_side(id: &str) -> bool {
    id.starts_with("seven_day_")
        || id.starts_with("3p-")
        || matches!(id, "monthly_spend" | "individual")
}

pub fn sections(accounts: &[Account], now: i64) -> Vec<Section<'_>> {
    let mut drivers: BTreeMap<&str, Vec<&Account>> = BTreeMap::new();
    for account in accounts {
        drivers.entry(&account.driver).or_default().push(account);
    }
    let mut sections: Vec<Section> = drivers
        .into_iter()
        .map(|(driver, mut accounts)| {
            let first = accounts
                .iter()
                .flat_map(|account| &account.windows)
                .min_by(|a, b| rank(driver, a).cmp(&rank(driver, b)))
                .map(|window| pool_key(driver, window));
            accounts.sort_by_cached_key(|account| {
                let window = account
                    .windows
                    .iter()
                    .find(|window| Some(pool_key(driver, window)) == first);
                (
                    window
                        .and_then(|window| effective(account, window, now).resets_at)
                        .unwrap_or(i64::MAX),
                    account.name.as_ref().unwrap_or(&account.id).to_lowercase(),
                    account.id.clone(),
                )
            });
            let checked = accounts.iter().map(|account| account.checked_at);
            Section {
                driver,
                checked_at: checked.min().unwrap_or(now),
                limits: pool(driver, &accounts, now),
                accounts,
            }
        })
        .collect();
    sections.sort_by_cached_key(|section| section.title().to_lowercase());
    sections
}

fn rank<'a>(driver: &str, window: &'a Window) -> (bool, &'a str, Kind, &'a str) {
    if driver != "antigravity" {
        return (false, "", window.kind, "");
    }
    let id = window.id.as_str();
    let family = id.rsplit_once('-').map_or(id, |(family, _)| family);
    (!family.starts_with("gemini"), family, window.kind, id)
}

fn pool_key(driver: &str, window: &Window) -> (Kind, String) {
    let shared = driver == "codex" && window.id != "individual";
    (
        window.kind,
        if shared {
            String::new()
        } else {
            window.id.clone()
        },
    )
}

fn effective(account: &Account, window: &Window, now: i64) -> Window {
    let spent_weekly = account.windows.iter().find(|other| {
        window.kind == Kind::Session
            && other.used >= 100.0
            && match &*account.driver {
                "claudeAgent" => other.id == "seven_day",
                "codex" => other.kind == Kind::Weekly,
                _ => false,
            }
    });
    let Some(weekly) = spent_weekly else {
        return window.clone();
    };
    let cutoff = now.max(account.checked_at);
    let resets_at = match (window.resets_at, weekly.resets_at) {
        (Some(session), Some(weekly)) if session > cutoff && weekly > cutoff => {
            Some(if window.used >= 100.0 {
                session.max(weekly)
            } else {
                weekly
            })
        }
        _ => None,
    };
    Window {
        used: 100.0,
        resets_at,
        minutes: None,
        ..window.clone()
    }
}

fn plan_weight(account: &Account, kind: Kind) -> Option<f64> {
    let plan = account.plan.as_deref()?;
    match (&*account.driver, kind) {
        ("codex", Kind::Session | Kind::Weekly) => match plan {
            "ChatGPT Plus Subscription" => Some(1.0),
            "ChatGPT Pro 100 Subscription" => Some(5.0),
            "ChatGPT Pro 200 Subscription" => Some(20.0),
            _ => None,
        },
        ("claudeAgent", Kind::Session) => match plan {
            "Pro" => Some(1.0),
            "Max" => Some(5.0),
            "Ultra" => Some(20.0),
            _ => None,
        },
        _ => None,
    }
}

struct Pool {
    key: (Kind, String),
    first: Window,
    columns: Vec<Option<Window>>,
}

fn pool(driver: &str, accounts: &[&Account], now: i64) -> Vec<Limit> {
    let mut pools: Vec<Pool> = Vec::new();
    for (column, account) in accounts.iter().enumerate() {
        for window in &account.windows {
            let window = effective(account, window, now);
            let mut key = pool_key(driver, &window);
            let taken = |pool: &Pool| pool.key == key && pool.columns[column].is_some();
            if pools.iter().any(taken) {
                key.1.clone_from(&window.id);
            }
            let index = pools.iter().position(|pool| pool.key == key);
            let index = index.unwrap_or_else(|| {
                pools.push(Pool {
                    key,
                    first: window.clone(),
                    columns: vec![None; accounts.len()],
                });
                pools.len() - 1
            });
            pools[index].columns[column] = Some(window);
        }
    }
    pools.sort_by(|a, b| rank(driver, &a.first).cmp(&rank(driver, &b.first)));
    let pools = pools.into_iter();
    pools.map(|pool| limit(accounts, pool, now)).collect()
}

fn limit(accounts: &[&Account], pool: Pool, now: i64) -> Limit {
    let members = || {
        accounts
            .iter()
            .zip(&pool.columns)
            .filter(|(_, window)| window.is_some())
    };
    let weights: Option<Vec<f64>> = members()
        .map(|(account, _)| plan_weight(account, pool.first.kind))
        .collect();
    let weights = weights.unwrap_or_else(|| vec![1.0; accounts.len()]);
    let mean = |value: &dyn Fn(&Window) -> Option<f64>| {
        let mut sum = 0.0;
        let mut total = 0.0;
        for (window, weight) in pool.columns.iter().flatten().zip(&weights) {
            if let Some(value) = value(window) {
                sum += value * weight;
                total += weight;
            }
        }
        (total > 0.0).then_some(sum / total)
    };
    let left = percent_left(mean(&|window| Some(window.used)).unwrap_or(0.0));
    Limit {
        left,
        severity: severity(left, mean(&|window| time_left(window, now))),
        parts: pool
            .columns
            .iter()
            .map(|window| window.as_ref().map(|window| part(window, now)))
            .collect(),
        id: pool.first.id,
        label: pool.first.label,
    }
}

fn part(window: &Window, now: i64) -> Part {
    let left = percent_left(window.used);
    let time_left = time_left(window, now);
    let severity = severity(left, time_left);
    let returns = if left == 0 { "back" } else { "resets" };
    Part {
        left,
        severity,
        reset: match window.resets_at {
            Some(at) if at > now => Some(format!("{returns} in {}", span(at - now))),
            Some(at) => Some(format!("reset {} ago", span(now - at))),
            None if window.used == 0.0 => Some("not used yet".into()),
            None => None,
        },
        runs_out: window
            .minutes
            .zip(time_left)
            .filter(|_| severity != Severity::Fine && left > 0)
            .map(|(minutes, time_left)| {
                let elapsed = minutes * (1.0 - time_left / 100.0);
                let lasts = elapsed * f64::from(left) / f64::from(100 - left);
                format!("Runs out in about {}", span((lasts * MINUTE as f64) as i64))
            }),
    }
}

fn percent_left(used: f64) -> u8 {
    (100.0 - used).round() as u8
}

fn time_left(window: &Window, now: i64) -> Option<f64> {
    let length = window.minutes? * MINUTE as f64;
    Some(((window.resets_at? - now) as f64 / length * 100.0).clamp(0.0, 100.0))
}

fn severity(left: u8, time_left: Option<f64>) -> Severity {
    let Some(time_left) = time_left else {
        return if left == 0 {
            Severity::Out
        } else {
            Severity::Fine
        };
    };
    let left = f64::from(left);
    if left <= 10.0 && left < time_left {
        Severity::Out
    } else if left < time_left * 0.9 {
        Severity::Short
    } else {
        Severity::Fine
    }
}

pub fn span(millis: i64) -> String {
    let minutes = ((millis + MINUTE / 2) / MINUTE).max(1);
    let (days, hours) = (minutes / 1440, minutes % 1440 / 60);
    let parts = if days > 0 {
        [(days, 'd'), (hours, 'h')]
    } else {
        [(hours, 'h'), (minutes % 60, 'm')]
    };
    let parts = parts.iter().filter(|(amount, _)| *amount > 0);
    parts
        .map(|(amount, unit)| format!("{amount}{unit}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        now,
        sample::{account, session, weekly, window},
    };

    fn limits(accounts: &[Account]) -> Vec<Limit> {
        sections(accounts, now()).remove(0).limits
    }

    fn parts(limit: &Limit) -> Vec<String> {
        let describe = |part: &Part| {
            let reset = part.reset.as_deref().unwrap_or("no reset");
            format!("{}% {reset}", part.left)
        };
        let parts = limit.parts.iter();
        parts
            .map(|part| part.as_ref().map_or("not reported".into(), describe))
            .collect()
    }

    #[test]
    fn plans_weigh_the_total_only_when_t3_knows_them_all() {
        let total = |plans: [&str; 2]| {
            let mut accounts = [
                account("codex", 1, 5, [weekly(0, 3000)]),
                account("codex", 2, 5, [weekly(84, 3000)]),
            ];
            for (account, plan) in accounts.iter_mut().zip(plans) {
                account.plan = Some(plan.into());
            }
            limits(&accounts)[0].left
        };
        assert_eq!(
            total(["ChatGPT Plus Subscription", "ChatGPT Pro 200 Subscription"]),
            80
        );
        assert_eq!(
            total(["ChatGPT Plus Subscription", "ChatGPT Team Subscription"]),
            42
        );
    }

    #[test]
    fn a_spent_week_blocks_the_session() {
        let limits = limits(&[account(
            "claudeAgent",
            1,
            5,
            [session(50, 100), weekly(0, 1988)],
        )]);
        assert_eq!(limits[0].severity, Severity::Out);
        assert_eq!(parts(&limits[0]), ["0% back in 1d 9h"]);
    }

    #[test]
    fn subscriptions_follow_their_first_reset() {
        let limits = limits(&[
            account("claudeAgent", 1, 5, [weekly(85, 5200)]),
            account("claudeAgent", 2, 5, [weekly(64, 3000), session(88, 140)]),
        ]);
        assert_eq!(limits[0].label, "Session");
        assert_eq!(parts(&limits[0]), ["88% resets in 2h 20m", "not reported"]);
        assert_eq!(limits[1].label, "Weekly");
        assert_eq!(
            parts(&limits[1]),
            ["64% resets in 2d 2h", "85% resets in 3d 14h"]
        );
    }

    #[test]
    fn providers_follow_the_alphabet() {
        let named = |driver, name: &str| Account {
            name: Some(name.into()),
            ..account(driver, 1, 5, [weekly(50, 3000)])
        };
        let accounts = [
            named("codex", "Work"),
            named("other", "beta"),
            named("claudeAgent", "Personal"),
        ];
        let sections = sections(&accounts, now());
        let titles = sections.iter().map(Section::title).collect::<Vec<_>>();
        assert_eq!(titles, ["beta", "Claude", "Codex"]);
    }

    #[test]
    fn shared_and_renamed_drivers_keep_agreed_reported_names() {
        let named = |driver, id, name: Option<&str>| Account {
            name: name.map(str::to_owned),
            ..account(driver, id, 5, [weekly(50, 3000)])
        };
        let title = |accounts: &[Account]| sections(accounts, now())[0].title().to_owned();

        assert_eq!(title(&[named("cursor", 1, Some("Cursor"))]), "Cursor");
        assert_eq!(
            title(&[named("cursor", 1, Some("Grok Build"))]),
            "Grok Build"
        );
        assert_eq!(title(&[named("cursor", 1, None)]), "Grok Build");
        assert_eq!(
            title(&[named("grok", 1, Some("Grok Build (legacy ACP)"))]),
            "Grok Build (legacy ACP)"
        );
        assert_eq!(title(&[named("acpRegistry", 1, Some("Devin"))]), "Devin");
        assert_eq!(
            title(&[
                named("acpRegistry", 1, Some("Devin")),
                named("acpRegistry", 2, Some("Devin")),
            ]),
            "Devin"
        );
        assert_eq!(
            title(&[
                named("acpRegistry", 1, Some("Devin")),
                named("acpRegistry", 2, Some("Goose")),
            ]),
            "ACP Registry"
        );
        assert_eq!(
            title(&[
                named("acpRegistry", 1, Some("Devin")),
                named("acpRegistry", 2, None),
            ]),
            "ACP Registry"
        );
    }

    #[test]
    fn side_limits_stay_out_of_the_menu_bar() {
        let fable = window("seven_day_fable", Kind::Weekly, "Fable", 10, Some(3000));
        let other = window("3p-weekly", Kind::Weekly, "Claude and GPT", 20, Some(3000));
        let lowest = |windows: Vec<Window>| {
            let accounts = [account("antigravity", 1, 5, windows)];
            sections(&accounts, now())[0]
                .lowest()
                .map(|limit| limit.left)
        };
        assert_eq!(
            lowest(vec![weekly(64, 3000), fable, other.clone()]),
            Some(64)
        );
        assert_eq!(lowest(vec![other]), Some(20));
    }

    #[test]
    fn severity_compares_what_is_left_with_the_time_left() {
        assert_eq!(severity(10, Some(10.1)), Severity::Out);
        assert_eq!(severity(10, Some(10.0)), Severity::Fine);
        assert_eq!(severity(11, Some(12.3)), Severity::Short);
        assert_eq!(severity(11, Some(12.2)), Severity::Fine);
        assert_eq!(severity(0, None), Severity::Out);
        assert_eq!(severity(1, None), Severity::Fine);
    }

    #[test]
    fn a_limit_tells_when_it_runs_out_or_resets() {
        let part = |window: Window| {
            let part = part(&window, now());
            (part.reset.unwrap(), part.runs_out)
        };
        assert_eq!(
            part(weekly(38, 7140)),
            (
                "resets in 4d 23h".into(),
                Some("Runs out in about 1d 6h".into())
            )
        );
        assert_eq!(
            part(weekly(9, 9000)),
            (
                "resets in 6d 6h".into(),
                Some("Runs out in about 1h 47m".into())
            )
        );
        assert_eq!(part(weekly(0, 1988)), ("back in 1d 9h".into(), None));
        assert_eq!(part(weekly(92, 8800)), ("resets in 6d 2h".into(), None));
        assert_eq!(part(weekly(50, -20)), ("reset 20m ago".into(), None));
        assert_eq!(
            part(window("3p-weekly", Kind::Weekly, "", 100, None)),
            ("not used yet".into(), None)
        );
    }

    #[test]
    fn a_span_has_two_units_at_most() {
        let spans = [0, 59, 60, 191, 1988, 7238].map(|minutes| span(minutes * MINUTE));
        assert_eq!(spans, ["1m", "59m", "1h", "3h 11m", "1d 9h", "5d"]);
        assert_eq!(span(60 * MINUTE - 1), "1h");
    }
}
