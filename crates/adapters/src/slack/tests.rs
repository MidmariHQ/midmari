use super::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const TOKEN: &str = "test-token";

/// A Slack on this computer that remembers one person.
#[derive(Default)]
struct Server {
    text: String,
    emoji: String,
    until: i64,
    quiet_until: Option<i64>,
    calls: Vec<String>,
    /// The answer to the next calls instead of the real one: a status, and a body.
    trouble: Option<(u16, Value)>,
    /// The token that the next answer brings, instead of one that never ends.
    user: Option<Value>,
    /// Addresses and forms, to look for things that do not belong there.
    seen: String,
}

type Shared = Arc<Mutex<Server>>;

fn serve(server: Server) -> (String, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = Arc::new(Mutex::new(server));
    let shared = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            answer(stream.unwrap(), &shared);
        }
    });
    (base, server)
}

fn answer(mut stream: TcpStream, server: &Shared) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let (mut length, mut authorized) = (0, false);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let line = line.trim().to_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("content-length: ") {
            length = n.parse().unwrap();
        }
        authorized |= line == format!("authorization: bearer {TOKEN}");
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();
    let mut s = server.lock().unwrap();
    let method = first.split(' ').nth(1).unwrap().trim_start_matches('/');
    s.calls.push(method.into());
    s.seen += &first;
    let (status, reply) = match s.trouble.clone() {
        Some(trouble) => trouble,
        None if method == "oauth.v2.access" => {
            s.seen += &body;
            let user = s.user.clone();
            let user = user.unwrap_or_else(|| json!({ "access_token": TOKEN }));
            (
                200,
                json!({ "ok": true, "team": { "name": "Home" }, "authed_user": user }),
            )
        }
        None if !authorized => (200, json!({ "ok": false, "error": "invalid_auth" })),
        None => (200, s.reply(method, &body)),
    };
    let reply = reply.to_string();
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nRetry-After: 1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
}

impl Server {
    fn reply(&mut self, method: &str, body: &str) -> Value {
        let body: Value = serde_json::from_str(body).unwrap_or_default();
        match method {
            "users.profile.get" => json!({ "ok": true, "profile": {
                "status_text": self.text, "status_emoji": self.emoji, "status_expiration": self.until,
            }}),
            "users.profile.set" => {
                let p = &body["profile"];
                self.text = p["status_text"].as_str().unwrap().into();
                self.emoji = p["status_emoji"].as_str().unwrap().into();
                self.until = p["status_expiration"].as_i64().unwrap();
                json!({ "ok": true })
            }
            "dnd.info" => json!({
                "ok": true, "snooze_enabled": self.quiet_until.is_some(), "snooze_endtime": self.quiet_until,
            }),
            "dnd.setSnooze" => {
                let minutes: i64 = body["num_minutes"].as_str().unwrap().parse().unwrap();
                self.quiet_until = Some(now() + minutes * 60);
                json!({ "ok": true, "snooze_enabled": true, "snooze_endtime": self.quiet_until })
            }
            "dnd.endSnooze" => {
                self.quiet_until = None;
                json!({ "ok": true })
            }
            _ => json!({ "ok": false, "error": "unknown_method" }),
        }
    }

    fn at_home() -> Self {
        Self {
            text: "At home &amp; free".into(),
            emoji: ":house:".into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Option<String>>>, Arc<AtomicBool>);

impl Memory {
    fn with(answer: Value) -> Self {
        let text = Token::of_answer(&answer, now()).unwrap().text();
        Self(Arc::new(Mutex::new(Some(text))), Arc::default())
    }

    fn token(&self) -> Option<Token> {
        Token::of_text(self.0.lock().unwrap().as_ref()?)
    }

    fn with_token() -> Self {
        Self::with(json!({ "access_token": TOKEN }))
    }
}

impl Secret for Memory {
    fn read(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn write(&self, value: &str) -> Result<(), String> {
        if self.1.load(Ordering::Relaxed) {
            return Err("locked".into());
        }
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
    fn delete(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

type Disk = Arc<Mutex<Option<Kept>>>;

fn start(base: &str, disk: &Disk, secret: Memory) -> (Slack, Receiver<Result<(), Failure>>) {
    let (to, from) = channel();
    let kept = disk.lock().unwrap().clone();
    let disk = disk.clone();
    let keep = move |kept: Option<&Kept>| {
        *disk.lock().unwrap() = kept.cloned();
        true
    };
    let settle = Duration::from_millis(50);
    let tell = move |result| {
        let _ = to.send(result);
    };
    (
        Slack::start(base, "12.34", settle, secret, kept, keep, tell),
        from,
    )
}

fn wish(clock: &str) -> Wish {
    Wish {
        status: Status::focus(
            "Focus & <more>",
            |w| format!("{w} until {clock}"),
            now() + 600,
        ),
        until: now() + 600,
        quiet: true,
    }
}

fn next(from: &Receiver<Result<(), Failure>>) -> Result<(), Failure> {
    from.recv_timeout(Duration::from_secs(10)).unwrap()
}

#[test]
fn the_status_shows_and_the_earlier_one_comes_back() {
    let (base, server) = serve(Server::at_home());
    let disk = Disk::default();
    let (slack, heard) = start(&base, &disk, Memory::with_token());
    slack.want(Some(wish("10:50")));
    next(&heard).unwrap();
    {
        let s = server.lock().unwrap();
        assert_eq!(s.text, "Focus &amp; &lt;more&gt; until 10:50");
        assert!(s.until > now() && s.quiet_until.is_some());
        let kept = disk.lock().unwrap().clone().unwrap();
        assert_eq!(kept.before.text, "At home & free");
    }
    slack.want(None);
    next(&heard).unwrap();
    let s = server.lock().unwrap();
    assert_eq!((s.text.as_str(), s.until), ("At home &amp; free", 0));
    assert_eq!((s.quiet_until, disk.lock().unwrap().clone()), (None, None));
    assert!(
        !s.seen.contains(TOKEN),
        "the token is in an address: {}",
        s.seen
    );
}

#[test]
fn a_crash_brings_the_earlier_status_back_at_the_next_start() {
    let (base, server) = serve(Server::at_home());
    let disk = Disk::default();
    let (slack, heard) = start(&base, &disk, Memory::with_token());
    slack.want(Some(wish("10:50")));
    next(&heard).unwrap();
    std::mem::forget(slack);
    let (_slack, heard) = start(&base, &disk, Memory::with_token());
    next(&heard).unwrap();
    assert_eq!(server.lock().unwrap().text, "At home &amp; free");
    assert_eq!(*disk.lock().unwrap(), None);
}

#[test]
fn the_end_of_the_app_brings_the_earlier_status_back() {
    let (base, server) = serve(Server::at_home());
    let (slack, heard) = start(&base, &Disk::default(), Memory::with_token());
    slack.want(Some(wish("10:50")));
    next(&heard).unwrap();
    drop(slack);
    assert_eq!(server.lock().unwrap().text, "At home &amp; free");
}

#[test]
fn a_pause_of_notifications_that_you_began_stays() {
    let yours = Some(now() + 7200);
    let (base, server) = serve(Server {
        quiet_until: yours,
        ..Server::at_home()
    });
    let (slack, heard) = start(&base, &Disk::default(), Memory::with_token());
    slack.want(Some(wish("10:50")));
    next(&heard).unwrap();
    slack.want(None);
    next(&heard).unwrap();
    assert_eq!(server.lock().unwrap().quiet_until, yours);
}

#[test]
fn quick_changes_become_one() {
    let (base, server) = serve(Server::at_home());
    let (slack, heard) = start(&base, &Disk::default(), Memory::with_token());
    for _ in 0..10 {
        slack.want(Some(wish("10:50")));
        slack.want(None);
    }
    slack.want(Some(wish("11:20")));
    next(&heard).unwrap();
    let s = server.lock().unwrap();
    assert!(s.text.ends_with("11:20"));
    let changes = s.calls.iter().filter(|c| *c == "users.profile.set").count();
    assert_eq!(changes, 1);
}

#[test]
fn slack_says_when_to_try_again() {
    let (base, server) = serve(Server {
        trouble: Some((429, json!({ "ok": false, "error": "ratelimited" }))),
        ..Server::at_home()
    });
    let (slack, heard) = start(&base, &Disk::default(), Memory::with_token());
    slack.want(Some(wish("10:50")));
    let wait = Duration::from_secs(1);
    assert_eq!(next(&heard), Err(Failure::Busy(wait)));
    server.lock().unwrap().trouble = None;
    let began = Instant::now();
    next(&heard).unwrap();
    assert!(began.elapsed() > wait / 2);
    assert!(server.lock().unwrap().text.starts_with("Focus"));
}

#[test]
fn each_failure_has_its_reason() {
    let refused = |error: &str| Some((200, json!({ "ok": false, "error": error })));
    for (trouble, failure) in [
        (refused("token_revoked"), Failure::NotConnected),
        (refused("missing_scope"), Failure::NotConnected),
        (refused("profile_set_failed"), Failure::Refused),
        (Some((502, json!("a proxy"))), Failure::Offline),
    ] {
        let (base, server) = serve(Server::at_home());
        server.lock().unwrap().trouble = trouble;
        let (slack, heard) = start(&base, &Disk::default(), Memory::with_token());
        slack.want(Some(wish("10:50")));
        assert_eq!(next(&heard), Err(failure));
    }
    // Nobody listens there.
    let disk = Disk::default();
    let (slack, heard) = start("http://127.0.0.1:9", &disk, Memory::with_token());
    slack.want(Some(wish("10:50")));
    assert_eq!(next(&heard), Err(Failure::Offline));
    let (slack, heard) = start("http://127.0.0.1:9", &disk, Memory::default());
    slack.want(Some(wish("10:50")));
    assert_eq!(next(&heard), Err(Failure::NotConnected));
}

/// Opens the page as a browser does, and gives what the app answers.
fn browse(port: u16, path: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    text
}

fn part<'a>(url: &'a str, name: &str) -> &'a str {
    let mut pairs = url.split(['?', '&']).filter_map(|p| p.split_once('='));
    pairs.find(|(key, _)| *key == name).unwrap().1
}

fn log_in(
    base: &str,
    secret: &Memory,
    browser: impl FnOnce(u16, &str) + Send + 'static,
) -> Result<String, NoLogin> {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let asks = Asks {
        client: "12.34".into(),
        page: "https://slack.test/authorize".into(),
        base: base.into(),
        port,
    };
    let open = move |url: &str| {
        let url = url.to_owned();
        std::thread::spawn(move || browser(port, &url));
    };
    let (to, from) = channel();
    let _login = Login::start(asks, secret.clone(), open, move |r| to.send(r).unwrap());
    from.recv_timeout(Duration::from_secs(10)).unwrap()
}

#[test]
fn the_browser_brings_the_token_into_the_secret_store() {
    let (base, server) = serve(Server::default());
    let secret = Memory::default();
    let team = log_in(&base, &secret, |port, url| {
        assert_eq!(part(url, "code_challenge_method"), "S256");
        assert_eq!(part(url, "client_id"), "12.34");
        // Another page cannot answer in the place of Slack.
        assert!(browse(port, "/slack?code=bad&state=guess").starts_with("HTTP/1.1 404"));
        assert!(browse(port, "/favicon.ico").starts_with("HTTP/1.1 404"));
        let path = format!("/slack?code=1.2.ab&state={}", part(url, "state"));
        assert!(browse(port, &path).contains("go back to Midmari"));
    });
    assert_eq!(team, Ok("Home".into()));
    assert!(secret.token().is_some_and(|token| token.access == TOKEN));
    let seen = server.lock().unwrap().seen.clone();
    assert!(seen.contains("code=1.2.ab") && seen.contains("code_verifier="));
    assert!(!seen.contains("client_secret"));
}

#[test]
fn a_no_in_the_browser_connects_nothing() {
    let secret = Memory::default();
    let result = log_in("http://127.0.0.1:9", &secret, |port, url| {
        let path = format!("/slack?error=access_denied&state={}", part(url, "state"));
        browse(port, &path);
    });
    assert_eq!(result, Err(NoLogin::Declined));
    assert_eq!(secret.read(), Ok(None));
}

#[test]
fn a_token_that_ends_is_replaced_without_a_secret() {
    let (base, server) = serve(Server {
        user: Some(
            json!({ "access_token": TOKEN, "refresh_token": "second", "expires_in": 43200 }),
        ),
        ..Server::at_home()
    });
    let secret =
        Memory::with(json!({ "access_token": "old", "refresh_token": "first", "expires_in": 60 }));
    let (slack, heard) = start(&base, &Disk::default(), secret.clone());
    secret.1.store(true, Ordering::Relaxed);
    slack.want(Some(wish("10:50")));
    next(&heard).unwrap();
    // The store takes the new token later, so it is not lost with the app.
    secret.1.store(false, Ordering::Relaxed);
    slack.want(None);
    next(&heard).unwrap();
    let s = server.lock().unwrap();
    let renewed = s.calls.iter().filter(|c| *c == "oauth.v2.access").count();
    assert_eq!(renewed, 1, "the new token lasts");
    assert!(s.seen.contains("refresh_token=first") && s.seen.contains("client_id=12.34"));
    assert!(!s.seen.contains("client_secret"));
    let saved = secret.token().unwrap().text();
    assert!(saved.contains(TOKEN) && saved.contains("second"));
}

#[test]
fn a_token_that_slack_does_not_replace_needs_a_new_connection() {
    let (base, server) = serve(Server::at_home());
    server.lock().unwrap().trouble = Some((
        200,
        json!({ "ok": false, "error": "invalid_refresh_token" }),
    ));
    let secret =
        Memory::with(json!({ "access_token": "old", "refresh_token": "first", "expires_in": 60 }));
    let (slack, heard) = start(&base, &Disk::default(), secret);
    slack.want(Some(wish("10:50")));
    assert_eq!(next(&heard), Err(Failure::NotConnected));
}

#[test]
fn a_token_at_the_top_of_the_answer_counts_too() {
    let answer = json!({ "access_token": "a", "refresh_token": "b", "token_type": "user" });
    let token = Token::of_answer(&answer, 0).unwrap();
    assert!(token == Token::of_text(&token.text()).unwrap());
    assert!(token.text().contains("43200"));
}
