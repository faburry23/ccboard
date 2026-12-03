//! Which notifications to show (PLAN 3.7, additions.md 2.2): Claude needs approval, Claude
//! asks a question, Claude finished, and a finding (danger or secret). The text is the
//! state and the pane name, never anything from the session. One notification per event:
//! never twice for the same call, question or turn; none during a replay (the hub's rule).
//! The desktop app also skips them while its window is visible and focused.

use std::collections::{HashSet, VecDeque};

use crate::follow::LiveState;
use crate::model::{Event, EventBody, FindingKind, FindingLevel};

/// The four kinds, with the setting that turns each off (PLAN 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A permission prompt is open.
    Approval,
    /// Claude asks a question (AskUserQuestion).
    Question,
    /// Claude stopped working: your turn.
    Finished,
    /// The watchers found a dangerous command or a secret.
    Finding,
    /// Claude has been waiting for you for a while (phase 9.2a, `notify.idle_minutes`).
    Idle,
    /// A background task finished or failed (phase 9.2b).
    Task,
    /// What was held during quiet hours, in one notice (phase 9.2d).
    Away,
}

impl Kind {
    /// The webhook's name for it (step 6.2).
    pub fn event(self) -> &'static str {
        match self {
            Kind::Approval => "approval",
            Kind::Question => "question",
            Kind::Finished => "finished",
            Kind::Finding => "finding",
            Kind::Idle => "idle",
            Kind::Task => "task",
            Kind::Away => "away",
        }
    }

    /// The setting that turns this kind off.
    pub fn setting(self) -> &'static str {
        match self {
            Kind::Approval => "notify.approval",
            Kind::Question => "notify.question",
            Kind::Finished => "notify.finished",
            Kind::Finding => "notify.finding",
            // a number of minutes, 0 for off: the hub reads it before asking
            Kind::Idle => IDLE_MINUTES,
            Kind::Task => "notify.task",
            // never a bool: the summary goes whenever something was held
            Kind::Away => QUIET_FROM,
        }
    }
}

/// Quiet hours' settings: local "HH:MM", empty for off (phase 9.2d).
pub const QUIET_FROM: &str = "notify.quiet_from";
/// See [`QUIET_FROM`].
pub const QUIET_TO: &str = "notify.quiet_to";

/// Quiet hours: from one local minute of the day to another, across midnight when the
/// start is later than the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quiet {
    from: u32,
    to: u32,
}

impl Quiet {
    /// From the two settings; None when either is empty or not `HH:MM`, or they are equal.
    pub fn parse(from: &str, to: &str) -> Option<Self> {
        let minute = |t: &str| {
            let (h, m) = t.trim().split_once(':')?;
            let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
            (h < 24 && m < 60).then_some(h * 60 + m)
        };
        let (from, to) = (minute(from)?, minute(to)?);
        (from != to).then_some(Self { from, to })
    }

    /// Whether a local minute of the day (0..1440) is inside.
    pub fn contains(self, minute: u32) -> bool {
        if self.from < self.to {
            (self.from..self.to).contains(&minute)
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

/// The idle reminder's setting: minutes, 0 (the default) for off.
pub const IDLE_MINUTES: &str = "notify.idle_minutes";

/// One notification: what kind, its two lines, and the turn it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// What kind.
    pub kind: Kind,
    /// The title ("Claude needs your approval").
    pub title: String,
    /// The body: the state and the pane name only.
    pub body: String,
    /// The turn it is about.
    pub turn: u32,
    /// For a finding: `danger` or `secret`.
    pub finding: Option<&'static str>,
}

fn notice(kind: Kind, title: &str, body: &str, turn: u32) -> Notice {
    Notice {
        kind,
        title: title.into(),
        body: body.into(),
        turn,
        finding: None,
    }
}

/// "While you were away: 2 turns finished, 1 question".
fn away(held: &[Notice]) -> Notice {
    let count = |k: Kind| held.iter().filter(|n| n.kind == k).count();
    let parts: Vec<String> = [
        (Kind::Finished, "turn finished", "turns finished"),
        (Kind::Question, "question", "questions"),
        (Kind::Approval, "approval", "approvals"),
        (Kind::Task, "background task", "background tasks"),
        (Kind::Idle, "reminder", "reminders"),
    ]
    .into_iter()
    .filter_map(|(k, one, many)| match count(k) {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    })
    .collect();
    let turn = held.last().map_or(0, |n| n.turn);
    notice(Kind::Away, "While you were away", &parts.join(", "), turn)
}

fn found(what: &'static str, body: &str, turn: u32) -> Notice {
    Notice {
        finding: Some(what),
        ..notice(Kind::Finding, "ccboard found something", body, turn)
    }
}

/// The notifications of one followed session.
///
/// A danger finding about a call that has no result yet is held: if a permission prompt
/// opens for that call, the approval notification says it is dangerous and the finding
/// sends nothing more (one notification per call, additions.md 2.2); otherwise the
/// finding is sent when the call's result arrives. A finding about a call whose result
/// came already is sent at once: the watchers append findings after the events they come
/// from, so a fast command arrives as call, result, finding (review.md B.17).
#[derive(Debug, Default)]
pub struct Notifier {
    state: Option<LiveState>,
    sent: HashSet<String>,
    held: Vec<(String, u32)>,
    /// Notices held during quiet hours (phase 9.2d).
    away: Vec<Notice>,
    /// The newest calls that have their result, at most [`FINISHED_MAX`].
    finished: VecDeque<String>,
}

/// How many finished call ids the notifier remembers: a finding comes in the same poll as
/// its call's result or soon after, never hundreds of calls later.
const FINISHED_MAX: usize = 256;

const DANGER: &str = "A dangerous command (errors pane)";

impl Notifier {
    fn once(&mut self, key: String) -> bool {
        self.sent.insert(key)
    }

    /// The live state is `state`. `call`: the newest call without a result, when there is
    /// one (what makes a prompt or question unique); `since`: when the state started, for
    /// a prompt without a call.
    pub fn status(
        &mut self,
        state: LiveState,
        call: Option<&str>,
        since: Option<i64>,
        turn: u32,
    ) -> Option<Notice> {
        let before = self.state.replace(state);
        // a prompt or question for another call is new even in the same state: each is
        // posted once by its key (review PRO-13)
        let asking = matches!(state, LiveState::NeedsApproval | LiveState::NeedsInput);
        if before == Some(state) && !asking {
            return None;
        }
        let key = call.map_or_else(|| format!("at:{}", since.unwrap_or(0)), str::to_string);
        match state {
            LiveState::NeedsApproval if self.once(format!("call:{key}")) => {
                let held = self.held.iter().position(|(id, _)| *id == key);
                let danger = held.map(|i| self.held.remove(i)).is_some();
                let body = if danger {
                    "Needs approval · a dangerous command (commands pane)"
                } else {
                    "Needs approval (questions pane)"
                };
                Some(notice(
                    Kind::Approval,
                    "Claude needs your approval",
                    body,
                    turn,
                ))
            }
            LiveState::NeedsInput if self.once(format!("question:{key}")) => Some(notice(
                Kind::Question,
                "Claude asks a question",
                "Needs input (questions pane)",
                turn,
            )),
            LiveState::YourTurn
                if before == Some(LiveState::Working)
                    && self.once(format!("finished:{turn}:{key}")) =>
            {
                Some(notice(
                    Kind::Finished,
                    "Claude finished",
                    "Your turn (messages pane)",
                    turn,
                ))
            }
            _ => None,
        }
    }

    /// Quiet hours (phase 9.2d): what to show now. Inside the window every notice but a
    /// finding (safety goes through) is held; outside it, what was held comes back as one
    /// "While you were away" notice with the counts per kind, never their content.
    /// `minute` is the local minute of the day, given by the caller.
    pub fn quiet(
        &mut self,
        notices: Vec<Notice>,
        quiet: Option<Quiet>,
        minute: u32,
    ) -> Vec<Notice> {
        if quiet.is_some_and(|q| q.contains(minute)) {
            let (now, later): (Vec<_>, Vec<_>) =
                notices.into_iter().partition(|n| n.kind == Kind::Finding);
            self.away.extend(later);
            return now;
        }
        let mut out = Vec::new();
        if !self.away.is_empty() {
            out.push(away(&std::mem::take(&mut self.away)));
        }
        out.extend(notices);
        out
    }

    /// Whether notices are held for after quiet hours.
    pub fn holding(&self) -> bool {
        !self.away.is_empty()
    }

    /// The idle reminder (phase 9.2a): once the state has been your turn, needs approval
    /// or needs input for at least `minutes` (since `since`, in ms since 1970, compared
    /// with `now_ms`), one notice, once per `since`. Never while working; never with
    /// `minutes` 0.
    pub fn idle(
        &mut self,
        state: LiveState,
        since: Option<i64>,
        now_ms: i64,
        minutes: u64,
        turn: u32,
    ) -> Option<Notice> {
        let word = match state {
            LiveState::YourTurn => "Your turn",
            LiveState::NeedsApproval => "Needs approval",
            LiveState::NeedsInput => "Needs input",
            LiveState::Working | LiveState::NotRunning => return None,
        };
        let since = since?;
        let waited = now_ms.saturating_sub(since) / 60_000;
        if minutes == 0 || waited < minutes as i64 || !self.once(format!("idle:{since}")) {
            return None;
        }
        Some(notice(
            Kind::Idle,
            "Claude is waiting for you",
            &format!("{word} for {waited} min"),
            turn,
        ))
    }

    /// New events: danger and secret findings, once per call and kind. The "awaiting your
    /// approval" finding is the approval notification's business.
    pub fn events(&mut self, events: &[Event]) -> Vec<Notice> {
        let mut out = Vec::new();
        for e in events {
            match &e.body {
                EventBody::ToolResult(r) => {
                    if let Some(i) = self.held.iter().position(|(id, _)| *id == r.tool_use_id) {
                        let (_, turn) = self.held.remove(i);
                        out.push(found("danger", DANGER, turn));
                    }
                    self.finished.push_back(r.tool_use_id.clone());
                    if self.finished.len() > FINISHED_MAX {
                        self.finished.pop_front();
                    }
                }
                // phase 9.2b: a background task's end, once per task; the body names the
                // pane, never the command
                EventBody::BackgroundEvent(b) => {
                    let title = match b.status.as_deref() {
                        Some("completed") => "Background task finished",
                        Some("failed" | "killed") => "Background task failed",
                        _ => continue,
                    };
                    if self.once(format!("task:{}", b.task_id)) {
                        out.push(notice(Kind::Task, title, "tasks pane", e.turn));
                    }
                }
                EventBody::Finding(f) if f.text != crate::model::AWAITING_APPROVAL => {
                    let call = f.call_id.clone().unwrap_or_default();
                    match (f.kind, f.level) {
                        (FindingKind::Danger, FindingLevel::Danger) => {
                            if call.is_empty() {
                                if self.once(format!("danger:{}", e.seq)) {
                                    out.push(found("danger", DANGER, e.turn));
                                }
                            } else if self.once(format!("danger:{call}")) {
                                if self.finished.contains(&call) {
                                    // it ran and finished without a prompt: say so now
                                    out.push(found("danger", DANGER, e.turn));
                                } else {
                                    self.held.push((call, e.turn));
                                }
                            }
                        }
                        (FindingKind::Secret, _) => {
                            let key = if call.is_empty() {
                                e.seq.to_string()
                            } else {
                                call
                            };
                            if self.once(format!("secret:{key}")) {
                                out.push(found(
                                    "secret",
                                    "A secret in the log (errors pane)",
                                    e.turn,
                                ));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Finding;

    fn finding(kind: FindingKind, level: FindingLevel, text: &str, call: &str) -> Event {
        Event {
            turn: 4,
            body: EventBody::Finding(Finding {
                kind,
                level,
                text: text.into(),
                detail: "rm -rf ~/secret-project && echo sk-ant-123".into(),
                call_id: Some(call.into()),
            }),
            seq: 9,
            ts: None,
            sidechain: false,
            uuid: None,
        }
    }

    fn result(call: &str) -> Event {
        Event {
            body: EventBody::ToolResult(crate::model::ToolResult {
                tool_use_id: call.into(),
                content: "deleted".into(),
                is_error: false,
                ..Default::default()
            }),
            ..finding(FindingKind::Danger, FindingLevel::Danger, "", "")
        }
    }

    #[test]
    fn a_second_prompt_notifies_with_no_other_state_between() {
        // review PRO-13: two prompts in a row, never `working` between them on the hub's
        // side: the second was dropped as "the same state"
        let mut n = Notifier::default();
        assert!(
            n.status(LiveState::NeedsApproval, Some("c1"), Some(1), 1)
                .is_some()
        );
        assert_eq!(
            n.status(LiveState::NeedsApproval, Some("c2"), Some(2), 1)
                .map(|x| x.kind),
            Some(Kind::Approval)
        );
        assert!(
            n.status(LiveState::NeedsApproval, Some("c2"), Some(2), 1)
                .is_none(),
            "still once per call"
        );
        assert!(
            n.status(LiveState::NeedsInput, Some("q1"), Some(3), 1)
                .is_some()
        );
        assert_eq!(
            n.status(LiveState::NeedsInput, Some("q2"), Some(4), 1)
                .map(|x| x.kind),
            Some(Kind::Question)
        );
        // the same state with nothing new stays quiet
        assert!(n.status(LiveState::Working, None, Some(5), 1).is_none());
        assert!(n.status(LiveState::Working, None, Some(5), 1).is_none());
    }

    #[test]
    fn each_event_once_and_finished_only_after_working() {
        let mut n = Notifier::default();
        assert_eq!(
            n.status(LiveState::YourTurn, None, Some(1), 1),
            None,
            "not after working"
        );
        assert!(n.status(LiveState::Working, None, Some(2), 2).is_none());
        let done = n.status(LiveState::YourTurn, None, Some(3), 2).unwrap();
        assert_eq!(
            (done.kind, done.body.as_str()),
            (Kind::Finished, "Your turn (messages pane)")
        );
        let ask = n
            .status(LiveState::NeedsApproval, Some("c1"), Some(4), 3)
            .unwrap();
        assert_eq!(ask.body, "Needs approval (questions pane)");
        assert!(
            n.status(LiveState::Working, Some("c1"), Some(5), 3)
                .is_none()
        );
        assert!(
            n.status(LiveState::NeedsApproval, Some("c1"), Some(6), 3)
                .is_none(),
            "the same prompt once"
        );
        assert_eq!(
            n.status(LiveState::NeedsInput, Some("q1"), Some(7), 3)
                .unwrap()
                .kind,
            Kind::Question
        );
    }

    #[test]
    fn a_risky_prompt_sends_one_notification() {
        let mut n = Notifier::default();
        let danger = finding(
            FindingKind::Danger,
            FindingLevel::Danger,
            "rm -rf outside the project",
            "c1",
        );
        assert!(
            n.events(std::slice::from_ref(&danger)).is_empty(),
            "held while the call runs"
        );
        let ask = n
            .status(LiveState::NeedsApproval, Some("c1"), None, 4)
            .unwrap();
        assert_eq!(
            ask.body,
            "Needs approval · a dangerous command (commands pane)"
        );
        assert!(
            n.events(&[result("c1")]).is_empty(),
            "the finding sends nothing more"
        );
        // a dangerous command that runs without a prompt: sent when its result arrives
        let other = finding(
            FindingKind::Danger,
            FindingLevel::Danger,
            "rm -rf outside the project",
            "c2",
        );
        assert!(n.events(&[other]).is_empty());
        let got = n.events(&[result("c2")]);
        assert_eq!(
            got.iter().map(|x| x.body.as_str()).collect::<Vec<_>>(),
            [DANGER]
        );
        assert!(n.events(&[result("c2")]).is_empty());
    }

    #[test]
    fn a_fast_dangerous_command_without_a_prompt_notifies() {
        // review.md B.17: the watchers append their findings after the events they come
        // from, so a command whose call and result land in one poll arrives as
        // [call, result, finding]; the finding was held for a result already gone
        let mut n = Notifier::default();
        let danger = finding(
            FindingKind::Danger,
            FindingLevel::Danger,
            "recursive delete outside the project",
            "c7",
        );
        let got = n.events(&[result("c7"), danger.clone()]);
        assert_eq!(
            got.iter().map(|x| x.body.as_str()).collect::<Vec<_>>(),
            [DANGER]
        );
        assert!(n.events(&[danger]).is_empty(), "once per call");
        // across two polls too: the result came in an earlier batch
        let mut n = Notifier::default();
        assert!(n.events(&[result("c8")]).is_empty());
        let late = finding(FindingKind::Danger, FindingLevel::Danger, "rm -rf", "c8");
        assert_eq!(n.events(&[late]).len(), 1);
    }

    #[test]
    fn the_idle_reminder_comes_once_per_wait() {
        // phase 9.2a: nothing before the limit, once after, not again for the same wait,
        // again for a new one; never while working; never when off
        let mut n = Notifier::default();
        let at = 1_700_000_000_000_i64;
        let min = 60_000;
        let idle = |n: &mut Notifier, state, since, now, minutes| {
            n.idle(state, Some(since), now, minutes, 3)
        };
        assert!(idle(&mut n, LiveState::YourTurn, at, at + 9 * min, 10).is_none());
        let got = idle(&mut n, LiveState::YourTurn, at, at + 10 * min, 10).unwrap();
        assert_eq!(
            (got.kind, got.title.as_str(), got.body.as_str()),
            (
                Kind::Idle,
                "Claude is waiting for you",
                "Your turn for 10 min"
            )
        );
        assert!(idle(&mut n, LiveState::YourTurn, at, at + 30 * min, 10).is_none());
        let later = at + 60 * min;
        let again = idle(
            &mut n,
            LiveState::NeedsApproval,
            later,
            later + 12 * min,
            10,
        );
        assert_eq!(again.unwrap().body, "Needs approval for 12 min");
        assert!(idle(&mut n, LiveState::Working, at - min, later, 10).is_none());
        assert!(idle(&mut n, LiveState::NeedsInput, at + min, later, 0).is_none());
        assert!(n.idle(LiveState::YourTurn, None, later, 1, 3).is_none());
    }

    #[test]
    fn a_background_task_that_ends_notifies_once() {
        // phase 9.2b: mixed.jsonl has two tasks that completed, web.jsonl one that failed
        // and a monitor's progress event (no status: nothing)
        use crate::adapter::Adapter;
        let events = |log: &str| {
            let mut a = crate::adapter::claude::ClaudeAdapter::new();
            log.lines()
                .flat_map(|l| a.feed(format!("{l}\n").as_bytes()))
                .collect::<Vec<_>>()
        };
        let mixed = events(include_str!("../../../../tests/fixtures/mixed.jsonl"));
        let web = events(include_str!("../../../../tests/fixtures/web.jsonl"));
        let mut n = Notifier::default();
        let got: Vec<Notice> = n
            .events(&mixed)
            .into_iter()
            .chain(n.events(&web))
            .filter(|x| x.kind == Kind::Task)
            .collect();
        assert_eq!(
            got.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
            [
                "Background task finished",
                "Background task finished",
                "Background task failed"
            ]
        );
        assert!(
            got.iter().all(|x| x.body == "tasks pane"),
            "no command text"
        );
        assert!(
            n.events(&mixed).iter().all(|x| x.kind != Kind::Task),
            "once"
        );
    }

    #[test]
    fn quiet_hours_hold_all_but_findings_and_sum_up_after() {
        // phase 9.2d: 23:00–07:00 crosses midnight; times are given, never read
        let quiet = Quiet::parse("23:00", "07:00");
        let at = |h: u32, m: u32| h * 60 + m;
        let finished = notice(Kind::Finished, "Claude finished", "Your turn", 4);
        let question = notice(Kind::Question, "Claude asks a question", "Needs input", 5);
        let danger = found("danger", DANGER, 5);
        let mut n = Notifier::default();
        let shown = n.quiet(vec![finished.clone(), danger.clone()], quiet, at(23, 30));
        assert_eq!(
            shown,
            std::slice::from_ref(&danger),
            "a finding goes through"
        );
        assert!(n.holding());
        assert!(
            n.quiet(vec![finished.clone(), question], quiet, at(2, 0))
                .is_empty()
        );
        assert!(n.quiet(Vec::new(), quiet, at(6, 59)).is_empty());
        let after = n.quiet(Vec::new(), quiet, at(7, 0));
        assert_eq!(after.len(), 1);
        assert_eq!(
            (
                after[0].kind,
                after[0].title.as_str(),
                after[0].body.as_str()
            ),
            (
                Kind::Away,
                "While you were away",
                "2 turns finished, 1 question"
            )
        );
        assert!(!n.holding());
        assert!(n.quiet(Vec::new(), quiet, at(7, 5)).is_empty(), "once");
        // a window inside one day
        let lunch = Quiet::parse("12:00", "13:30").unwrap();
        assert!(lunch.contains(at(12, 0)) && lunch.contains(at(13, 29)));
        assert!(!lunch.contains(at(13, 30)) && !lunch.contains(at(11, 59)));
        // no window when a setting is empty or wrong
        for (from, to) in [
            ("", "07:00"),
            ("23:00", ""),
            ("25:00", "07:00"),
            ("7", "8"),
            ("08:00", "08:00"),
        ] {
            assert_eq!(Quiet::parse(from, to), None, "{from}–{to}");
        }
        let mut n = Notifier::default();
        assert_eq!(
            n.quiet(vec![finished.clone()], None, at(23, 30)),
            [finished]
        );
    }

    #[test]
    fn unverified_claims_do_not_notify() {
        // additions.md 9.5: frequent and not urgent; they stay in the errors pane
        let mut n = Notifier::default();
        let claim = finding(FindingKind::Claim, FindingLevel::Danger, "tests pass", "c9");
        assert!(n.events(&[claim, result("c9")]).is_empty());
    }

    #[test]
    fn findings_never_carry_session_content() {
        let mut n = Notifier::default();
        let got = n.events(&[
            finding(
                FindingKind::Danger,
                FindingLevel::Danger,
                "rm -rf outside the project",
                "c1",
            ),
            finding(
                FindingKind::Danger,
                FindingLevel::Danger,
                "rm -rf outside the project",
                "c1",
            ),
            finding(
                FindingKind::Danger,
                FindingLevel::Danger,
                "awaiting your approval",
                "c1",
            ),
            finding(FindingKind::Danger, FindingLevel::Caution, "sudo", "c2"),
            finding(
                FindingKind::Secret,
                FindingLevel::Danger,
                "Anthropic API key in command output",
                "c3",
            ),
            result("c2"),
            result("c1"),
        ]);
        let bodies: Vec<&str> = got.iter().map(|x| x.body.as_str()).collect();
        assert_eq!(
            bodies,
            [
                "A secret in the log (errors pane)",
                "A dangerous command (errors pane)"
            ]
        );
        // nothing of the session: not the command, not the path, not the key, not the finding's text
        for x in &got {
            for word in [
                "rm -rf",
                "secret-project",
                "sk-ant",
                "outside",
                "Anthropic",
                "API key",
            ] {
                assert!(
                    !x.title.contains(word) && !x.body.contains(word),
                    "{word} in {x:?}"
                );
            }
        }
    }
}
