//! The connection to Slack through the browser of the person. The app never sees the password.
//!
//! An app on a computer cannot keep a secret of its own, so it proves with a random word that it is the
//! one that began (PKCE). Slack sends the browser back to an address on this computer.

use super::Failure;
use super::api::Api;
use super::token::Token;
use crate::phrases::phrases;
use crate::secrets::Secret;
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const SCOPES: &str = "users.profile:read,users.profile:write,dnd:read,dnd:write";
/// The address in the settings of the Slack app has the same port.
pub const PORT: u16 = 47_391;
const LONGEST: Duration = Duration::from_secs(300);
const LOOK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoLogin {
    /// The person said no in the browser.
    Declined,
    TooLate,
    /// The app cannot listen for the answer of the browser.
    NoPort,
    NoStore,
    Slack(Failure),
}

/// The Slack app that asks, and the places it talks to.
#[derive(Clone)]
pub struct Asks {
    pub client: String,
    pub page: String,
    pub base: String,
    pub port: u16,
}

/// The wait for the person in the browser. Dropping it gives up.
pub struct Login(Arc<AtomicBool>);

impl Drop for Login {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Login {
    /// Opens the browser, waits, and saves the token. `tell` gets the name of the workspace.
    pub fn start(
        asks: Asks,
        secret: impl Secret + 'static,
        open: impl FnOnce(&str) + Send + 'static,
        tell: impl FnOnce(Result<String, NoLogin>) + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let result = log_in(&asks, &secret, open, &stopped);
            if !stopped.load(Ordering::Relaxed) {
                tell(result);
            }
        });
        Self(stop)
    }
}

fn random() -> Result<String, NoLogin> {
    let mut bytes = [0; 32];
    let filled = rand::fill(&mut bytes);
    filled.map_err(|_| NoLogin::Slack(Failure::Refused))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

fn log_in(
    asks: &Asks,
    secret: &impl Secret,
    open: impl FnOnce(&str),
    stop: &AtomicBool,
) -> Result<String, NoLogin> {
    // Another computer cannot reach this address.
    let listener =
        TcpListener::bind((Ipv4Addr::LOCALHOST, asks.port)).map_err(|_| NoLogin::NoPort)?;
    listener
        .set_nonblocking(true)
        .map_err(|_| NoLogin::NoPort)?;
    let (word, state) = (random()?, random()?);
    let proof = BASE64_URL_SAFE_NO_PAD.encode(digest(&SHA256, word.as_bytes()));
    let (page, client, port) = (&asks.page, &asks.client, asks.port);
    let scopes = SCOPES.replace(':', "%3A").replace(',', "%2C");
    open(&format!(
        "{page}?client_id={client}&user_scope={scopes}&state={state}&code_challenge={proof}\
         &code_challenge_method=S256&redirect_uri=http%3A%2F%2Flocalhost%3A{port}%2Fslack"
    ));
    let code = wait(&listener, &state, stop)?;
    let back = format!("http://localhost:{port}/slack");
    let fields = [
        ("client_id", client.as_str()),
        ("code", &code),
        ("code_verifier", &word),
        ("redirect_uri", &back),
    ];
    let answer = Api::new(&asks.base).form("oauth.v2.access", &fields);
    let answer = answer.map_err(NoLogin::Slack)?;
    let token = Token::of_answer(&answer, super::now());
    let token = token.ok_or(NoLogin::Slack(Failure::Refused))?;
    if stop.load(Ordering::Relaxed) {
        return Err(NoLogin::Declined);
    }
    secret.write(&token.text()).map_err(|e| {
        eprintln!("The secret store does not take the token: {e}");
        NoLogin::NoStore
    })?;
    Ok(answer["team"]["name"].as_str().unwrap_or("Slack").into())
}

fn wait(listener: &TcpListener, state: &str, stop: &AtomicBool) -> Result<String, NoLogin> {
    let end = Instant::now() + LONGEST;
    while Instant::now() < end && !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = talk(stream, state) {
                    return answer;
                }
            }
            Err(_) => std::thread::sleep(LOOK),
        }
    }
    Err(NoLogin::TooLate)
}

/// Reads one request of the browser. Only the answer to our own question counts.
fn talk(mut stream: TcpStream, state: &str) -> Option<Result<String, NoLogin>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut line = String::new();
    let mut reader = BufReader::new(std::io::Read::take(&stream, 8192));
    reader.read_line(&mut line).ok()?;
    // Closing with unread bytes would cut off the answer.
    let mut rest = String::new();
    while reader.read_line(&mut rest).is_ok_and(|n| n > 2) {
        rest.clear();
    }
    let answer = answer(&line, state);
    let words = phrases();
    let (status, text) = match &answer {
        Some(Ok(_)) => ("200 OK", &words.connected),
        Some(Err(_)) => ("200 OK", &words.not_connected),
        None => ("404 Not Found", &words.nothing),
    };
    let page = format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=width=device-width><title>Midmari</title><p dir=auto>{text}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    answer
}

fn answer(line: &str, state: &str) -> Option<Result<String, NoLogin>> {
    let query = line.strip_prefix("GET /slack?")?.split(' ').next()?;
    let find = |name: &str| {
        let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        pairs.find(|(key, _)| *key == name).map(|(_, value)| value)
    };
    if find("state")? != state {
        return None;
    }
    let good = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    match find("code") {
        Some(code) if !code.is_empty() && code.chars().all(good) => Some(Ok(code.into())),
        _ => Some(Err(NoLogin::Declined)),
    }
}
