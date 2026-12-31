use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TEAM: &str = include_str!("team.ics");
/// 2026-12-28 at midnight in Berlin, which is one hour before the one in UTC.
const MONDAY: i64 = 1_798_412_400;
const DAY: i64 = 86_400;

/// The names and the times of a day, on the clock in Berlin.
fn day(n: i64) -> Vec<(String, String)> {
    let start = MONDAY + n * DAY;
    let calendar = ics::parse(TEAM).unwrap();
    let clock = |at: i64| {
        let minutes = (at - start) / 60;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    ics::meetings(&calendar, start, start + DAY, "Europe/Berlin", "me")
        .into_iter()
        .map(|e| (e.name, format!("{} to {}", clock(e.from), clock(e.to))))
        .collect()
}

fn row(name: &str, time: &str) -> (String, String) {
    (name.into(), time.into())
}

#[test]
fn a_day_has_its_meetings_on_the_clock_of_the_person() {
    let review = "Design review, with a long name that goes on over the end of the line";
    assert_eq!(
        day(0),
        [
            row("Team standup", "09:30 to 10:00"),
            row(review, "11:00 to 11:45"),
            row("Client call", "15:00 to 15:30"),
            row("Planning", "16:00 to 17:00"),
            row("Course", "18:00 to 19:00"),
        ]
    );
}

#[test]
fn a_planned_routine_that_the_app_wrote_is_no_meeting() {
    let event = |id: &str, notes: &str| {
        // The line is as long as a calendar allows, so the mark goes on over the end of it.
        let notes = notes.replace('\n', "\\n");
        let line = format!("DESCRIPTION:{notes}");
        let (first, rest) = line.split_at(line.len().min(38));
        format!(
            "BEGIN:VEVENT\r\nUID:{id}\r\nSUMMARY:{id}\r\n{first}\r\n {rest}\r\n\
             DTSTART:20261228T100000Z\r\nDTEND:20261228T110000Z\r\nEND:VEVENT\r\n"
        )
    };
    let text = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}{}END:VCALENDAR\r\n",
        event("mine", &ours::notes("me", "a@20815")),
        event("of another computer", &ours::notes("you", "a@20815")),
    );
    let calendar = ics::parse(&text).unwrap();
    let found = ics::meetings(&calendar, MONDAY, MONDAY + DAY, "UTC", "me");
    let names: Vec<_> = found.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["of another computer"]);
}

#[test]
fn a_repeat_leaves_out_its_exceptions() {
    assert_eq!(day(1), [row("Planning", "16:00 to 17:00")]);
    // The end of the course was its last repeat, on the Monday before.
    assert!(!day(7).iter().any(|(name, _)| name == "Course"));
}

#[test]
fn one_repeat_that_moved_shows_once_and_keeps_its_id() {
    assert_eq!(
        day(2),
        [
            row("Team standup", "14:00 to 14:30"),
            row("Planning", "16:00 to 17:00"),
        ]
    );
    let start = MONDAY + 2 * DAY;
    let id = |text: &str| {
        let calendar = ics::parse(text).unwrap();
        let found = ics::meetings(&calendar, start, start + DAY, "Europe/Berlin", "me");
        let standup = found.into_iter().find(|e| e.name == "Team standup");
        standup.unwrap().id
    };
    let change = TEAM.find("BEGIN:VEVENT\nUID:standup\nSEQUENCE:3").unwrap();
    let end = change + TEAM[change..].find("END:VEVENT\n").unwrap() + "END:VEVENT\n".len();
    let before = format!("{}{}", &TEAM[..change], &TEAM[end..]);
    assert_eq!(id(TEAM), id(&before));
}

#[test]
fn a_repeat_in_utc_follows_the_clock_of_the_person() {
    // In July, Berlin is two hours ahead.
    let start = 1_783_375_200;
    let calendar = ics::parse(TEAM).unwrap();
    let found = ics::meetings(&calendar, start, start + DAY, "Europe/Berlin", "me");
    let planning = found.iter().find(|e| e.name == "Planning").unwrap();
    assert_eq!((planning.from - start) / 60, 17 * 60);
}

#[test]
fn a_calendar_has_a_name_and_other_text_is_no_calendar() {
    assert_eq!(ics::name(&ics::parse(TEAM).unwrap()), Some("Team".into()));
    for text in [
        "",
        "<!doctype html><title>Log in</title>",
        "BEGIN:VCARD\nEND:VCARD\n",
    ] {
        assert!(ics::parse(text).is_none(), "{text}");
    }
}

#[test]
fn only_a_safe_address_is_a_link() {
    let good = Some("https://calendar.test/a/private-1/basic.ics".into());
    assert_eq!(tidy(" https://calendar.test/a/private-1/basic.ics\n"), good);
    assert_eq!(tidy("webcal://calendar.test/a/private-1/basic.ics"), good);
    for text in [
        "",
        "http://calendar.test/a.ics",
        "file:///etc/hosts",
        "calendar.test/a.ics",
        "https://a b.test/",
    ] {
        assert_eq!(tidy(text), None, "{text}");
    }
}

/// Answers each call with this status and text.
fn serve(answer: Arc<Mutex<(u16, String)>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!(
        "http://{}/private-1/basic.ics",
        listener.local_addr().unwrap()
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let (status, text) = answer.lock().unwrap().clone();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    address
}

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Option<String>>>, Arc<AtomicBool>);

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

fn start(secret: &Memory) -> (Calendars, Receiver<News>) {
    let (to, from) = channel();
    let to = Mutex::new(to);
    let tell = move |news| {
        let _ = to.lock().unwrap().send(news);
    };
    (Calendars::start(secret.clone(), tell), from)
}

fn next(from: &Receiver<News>) -> News {
    from.recv_timeout(Duration::from_secs(10)).unwrap()
}

fn look(links: &[&str]) -> Look {
    Look {
        from: MONDAY,
        to: MONDAY + DAY,
        system: None,
        links: links.iter().map(|id| (*id).into()).collect(),
        mark: String::new(),
    }
}

#[test]
fn a_link_is_kept_as_a_secret_and_read_again_after_a_restart() {
    let answer = Arc::new(Mutex::new((200, TEAM.to_owned())));
    let address = serve(answer.clone());
    let secret = Memory::default();
    let (calendars, heard) = start(&secret);
    calendars.add(address.clone());
    let News::Added(Ok((id, name))) = next(&heard) else {
        panic!("the link was not added");
    };
    assert_eq!(name, "Team");
    assert!(secret.read().unwrap().unwrap().contains(&address));
    drop(calendars);

    let (calendars, heard) = start(&secret);
    calendars.look(look(&[&id]));
    let News::Link(found, Ok(meetings)) = next(&heard) else {
        panic!("the link was not read");
    };
    assert_eq!((found, meetings.len()), (id.clone(), 5));
    *answer.lock().unwrap() = (503, String::new());
    calendars.look(look(&[&id]));
    assert!(matches!(next(&heard), News::Link(_, Err(Problem::Offline))));
    secret.1.store(true, Ordering::Relaxed);
    calendars.forget(id.clone());
    assert!(matches!(
        next(&heard),
        News::Forgot(_, Err(Problem::NoStore))
    ));
    secret.1.store(false, Ordering::Relaxed);
    calendars.forget(id.clone());
    assert!(matches!(next(&heard), News::Forgot(gone, Ok(())) if gone == id));
    calendars.look(look(&[&id]));
    assert!(matches!(next(&heard), News::Link(_, Err(Problem::NoStore))));
    assert_eq!(secret.read(), Ok(Some("{}".into())));
}

#[test]
fn a_page_that_is_no_calendar_is_not_kept() {
    let page = "<!doctype html><title>Log in</title>".to_owned();
    for (status, problem) in [
        (200, Problem::NoCalendar),
        (404, Problem::NoCalendar),
        (500, Problem::Offline),
    ] {
        let secret = Memory::default();
        let (calendars, heard) = start(&secret);
        calendars.add(serve(Arc::new(Mutex::new((status, page.clone())))));
        let News::Added(result) = next(&heard) else {
            panic!("no answer");
        };
        assert_eq!(result, Err(problem));
        assert_eq!(secret.read(), Ok(None));
    }
}
