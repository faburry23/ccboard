# Notifications

The desktop app tells you, with a system notification, when:

- **Claude needs your approval** for a command;
- **Claude asks a question**;
- **Claude finished** and it is your turn;
- **ccboard found something**: a dangerous command or a secret in the log;
- **Background task finished** (or failed): a command Claude left running in the
  background ended; the tasks pane has it;
- **Claude is waiting for you**, once, when it has been your turn (or waiting for an
  approval or an answer) for longer than you chose (off by default).

None while the board's window is in front. Each says the state and which pane to look at,
never anything from the session: no command, no file, no text. A click brings the board
forward.

## Turn them on or off

Settings ({key:settings}) → Notify: needs approval, a question, finished, a finding, a
background task ended. All on by default. "Remind me after Claude waited" sets the minutes for the reminder; 0 (the
default) means never. macOS asks once whether ccboard may notify.

## Quiet hours

Settings → Quiet hours: from and to, in your local time; the window may cross midnight
(23:00 to 07:00). During it notifications are held, except a dangerous command or a secret,
which always go through. When it ends you get one notification instead: "While you were
away: 2 turns finished, 1 question". Leave either time empty for none.

## A webhook

Settings → Webhook URL: ccboard posts the same events to that address as JSON
(`event`, `session`, `turn`, `state`, `kind`), from the server, never with the session's
content. Leave it empty for none. **Send a test** posts
`{"event":"test","session":"","turn":0,"state":"test","kind":null}` to the address in the
box (saved or not) and says how it went: "sent (200)" when it arrived, another status when
the address refused it, or the error (the address never shown past its host).

**To your phone with ntfy:** install the ntfy app and subscribe to a topic with a name
nobody would guess (`ccboard-` and random letters: anyone who knows it can read it). Type
`https://ntfy.sh/<that topic>` in Webhook URL, then Send a test: the phone shows the JSON
as the message. The webhook gets every event, whatever the Notify settings and the quiet
hours (those are for the system notifications).
