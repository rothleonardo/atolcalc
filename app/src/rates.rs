//! Exchange rates of the European Central Bank, through Frankfurter.

use atolcalc_core::{CalcError, Session, units};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;
use std::{fs, io};

const FILE: &str = "rates.json";
pub const SERVICE: &str = "https://api.frankfurter.dev/v1/latest";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FetchError {
    Network,
    BadReply,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rates {
    /// Day of the quote, as `YYYY-MM-DD`.
    pub date: String,
    /// Units of each currency for one euro, kept as decimal text.
    pub per_euro: BTreeMap<String, String>,
}

fn is_date(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

fn is_code(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|b| b.is_ascii_uppercase())
}

/// A plain positive decimal of reasonable size.
fn is_rate(text: &str) -> bool {
    let plain = !text.is_empty()
        && text.len() <= 20
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && text.bytes().filter(|&b| b == b'.').count() <= 1;
    plain && text.bytes().any(|b| matches!(b, b'1'..=b'9'))
}

fn valid(rates: &Rates) -> bool {
    is_date(&rates.date)
        && rates.per_euro.len() > 1
        && rates
            .per_euro
            .iter()
            .all(|(code, rate)| is_code(code) && is_rate(rate))
}

/// Reads the service reply; `None` for anything unexpected.
pub fn parse(body: &str) -> Option<Rates> {
    #[derive(Deserialize)]
    struct Reply {
        base: String,
        date: String,
        rates: BTreeMap<String, Box<RawValue>>,
    }
    let reply: Reply = serde_json::from_str(body).ok()?;
    if reply.base != "EUR" || reply.rates.is_empty() {
        return None;
    }
    // The raw text of each number, so no rate passes through a float.
    let mut per_euro: BTreeMap<String, String> = reply
        .rates
        .into_iter()
        .map(|(code, rate)| (code, rate.get().to_string()))
        .collect();
    per_euro.insert("EUR".into(), "1".into());
    let rates = Rates {
        date: reply.date,
        per_euro,
    };
    valid(&rates).then_some(rates)
}

pub fn load(data_dir: &Path) -> Option<Rates> {
    let text = fs::read_to_string(data_dir.join(FILE)).ok()?;
    serde_json::from_str(&text).ok().filter(valid)
}

pub fn save(data_dir: &Path, rates: &Rates) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let temporary = data_dir.join(format!("{FILE}.tmp{}", std::process::id()));
    fs::write(&temporary, serde_json::to_string(rates)?)?;
    fs::rename(temporary, data_dir.join(FILE))
}

/// Converts the value of the expression `value` from one currency to another.
pub fn convert(
    session: &mut Session,
    value: &str,
    rates: &Rates,
    from: &str,
    to: &str,
) -> Result<String, CalcError> {
    // One unit of a currency is 1/rate euros.
    let factor = |code: &str| {
        rates
            .per_euro
            .get(code)
            .map(|rate| format!("1/{rate}"))
            .ok_or_else(|| CalcError::UnknownName(code.into()))
    };
    let (from, to) = (factor(from)?, factor(to)?);
    let value = session.value(value)?;
    let result = units::convert_with(session.engine(), &value, (&from, "0"), (&to, "0"))?;
    Ok(session.show(&result))
}

/// Downloads the latest rates. Sends nothing about the user.
pub fn fetch(url: &str) -> Result<Rates, FetchError> {
    fetch_within(url, TIMEOUT)
}

fn fetch_within(url: &str, timeout: Duration) -> Result<Rates, FetchError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent("atolcalc")
        .build()
        .into();
    let mut reply = agent.get(url).call().map_err(|_| FetchError::Network)?;
    let body = reply
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => FetchError::BadReply,
            _ => FetchError::Network,
        })?;
    parse(&body).ok_or(FetchError::BadReply)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str =
        r#"{"amount":1.0,"base":"EUR","date":"2026-12-08","rates":{"BRL":6.2513,"USD":1.0846}}"#;

    #[test]
    fn parses_the_service_reply() {
        let r = parse(REPLY).unwrap();
        assert_eq!(r.date, "2026-12-08");
        assert_eq!(r.per_euro["BRL"], "6.2513");
        assert_eq!(r.per_euro["EUR"], "1");
        assert_eq!(r.per_euro.len(), 3);
    }

    #[test]
    fn rejects_strange_replies() {
        for body in [
            "<html></html>".to_string(),
            "{}".into(),
            r#"{"base":"EUR","date":"2026-12-08","rates":{}}"#.into(),
            REPLY.replace("6.2513", "0"),
            REPLY.replace("6.2513", "-1"),
            REPLY.replace("6.2513", "\"abc\""),
            REPLY.replace("6.2513", "null"),
            REPLY.replace("6.2513", "1e999999"),
            REPLY.replace("\"EUR\"", "\"USD\""),
            REPLY.replace("2026-12-08", "ontem"),
            REPLY.replace("BRL", "1+1"),
        ] {
            assert!(parse(&body).is_none(), "{body}");
        }
    }

    #[test]
    fn save_load_and_damaged_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).is_none());
        let r = parse(REPLY).unwrap();
        save(dir.path(), &r).unwrap();
        assert_eq!(load(dir.path()), Some(r));
        std::fs::write(dir.path().join("rates.json"), "{{{").unwrap();
        assert!(load(dir.path()).is_none());
        // A file edited into nonsense is not trusted either.
        std::fs::write(
            dir.path().join("rates.json"),
            r#"{"date":"2026-12-08","per_euro":{"USD":"0"}}"#,
        )
        .unwrap();
        assert!(load(dir.path()).is_none());
    }

    #[test]
    fn converts_between_currencies() {
        let r = parse(REPLY).unwrap();
        let mut s = Session::new();
        assert_eq!(
            convert(&mut s, "10", &r, "USD", "BRL").unwrap(),
            "57.6369168357"
        );
        assert_eq!(convert(&mut s, "2*5", &r, "EUR", "USD").unwrap(), "10.846");
        assert_eq!(
            convert(&mut s, "1", &r, "EUR", "XXX"),
            Err(CalcError::UnknownName("XXX".into()))
        );
    }

    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    /// Serves one request with `reply`; returns the address and the request.
    fn server(reply: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/latest", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let n = stream.read(&mut buffer).unwrap();
            // The client may hang up early on a body it refuses.
            let _ = stream.write_all(reply.as_bytes());
            String::from_utf8_lossy(&buffer[..n]).into_owned()
        });
        (url, handle)
    }

    fn http(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn fetches_a_good_reply() {
        let (url, request) = server(http("200 OK", REPLY));
        assert_eq!(fetch(&url), Ok(parse(REPLY).unwrap()));
        let request = request.join().unwrap().to_lowercase();
        assert!(request.contains("user-agent: atolcalc\r\n"), "{request}");
        assert!(request.starts_with("get /v1/latest http"), "{request}");
    }

    #[test]
    fn server_error_is_network() {
        let (url, _) = server(http("500 Oops", "no"));
        assert_eq!(fetch(&url), Err(FetchError::Network));
    }

    #[test]
    fn strange_body_is_bad_reply() {
        let (url, _) = server(http("200 OK", "<html>"));
        assert_eq!(fetch(&url), Err(FetchError::BadReply));
    }

    #[test]
    fn closed_port_is_network() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(fetch(&url), Err(FetchError::Network));
    }

    #[test]
    fn silent_server_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let start = std::time::Instant::now();
        let result = fetch_within(&url, Duration::from_millis(200));
        assert_eq!(result, Err(FetchError::Network));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn oversized_body_is_bad_reply() {
        let (url, _) = server(http("200 OK", &" ".repeat(70_000)));
        assert_eq!(fetch(&url), Err(FetchError::BadReply));
    }
}
