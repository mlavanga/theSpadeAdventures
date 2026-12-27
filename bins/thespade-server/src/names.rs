//! Under which names the server answers.
//!
//! Whoever owns a name decides where it leads: to a hostile page at first, and to this computer a moment later (DNS rebinding). For the browser
//! page and server are then the same place, so that page could read and replace the saved game. That is why nobody gets an answer who asks for a
//! name that a stranger may own.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::HOST;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::texts::{TEXTS, fill};

/// Ends of names that nobody can buy: only this computer or a home network knows where they lead. The last one belongs to the maker of a
/// router.
const AT_HOME: [&str; 8] = [
    ".localhost",
    ".local",
    ".lan",
    ".home",
    ".home.arpa",
    ".internal",
    ".localdomain",
    ".fritz.box",
];

/// No computer at home has a longer name.
const LONGEST: usize = 100;

/// A name or an address of a computer as browsers write it, in small letters, without the port and without the dot that may end it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Name(String);

impl Name {
    /// From the value of `Host`. `None` if that is no name.
    pub fn read(host: &[u8]) -> Option<Self> {
        let host = std::str::from_utf8(host).ok()?.to_ascii_lowercase();
        let is_port = |(_, port): &(&str, &str)| port.bytes().all(|digit| digit.is_ascii_digit());
        let name = host.rsplit_once(':').filter(is_port).map_or(&*host, |(name, _)| name);
        let name = name.strip_suffix('.').unwrap_or(name);
        let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || matches!(letter, b'-' | b'_');
        let is_name = name
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(is_plain));
        (is_name || is_address(name)).then(|| Self(name.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether no stranger can own it.
    fn is_at_home(&self) -> bool {
        let name = self.as_str();
        is_address(name) || !name.contains('.') || AT_HOME.iter().any(|end| name.ends_with(end))
    }
}

/// From the configuration.
impl TryFrom<String> for Name {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        Self::read(value.as_bytes()).ok_or_else(|| fill(&TEXTS.wrong_name, &[("value", &value)]))
    }
}

fn is_address(name: &str) -> bool {
    match name.strip_prefix('[').and_then(|name| name.strip_suffix(']')) {
        Some(name) => name.parse::<Ipv6Addr>().is_ok(),
        None => name.parse::<Ipv4Addr>().is_ok(),
    }
}

/// Lets a request through if no stranger can own the name that it asks for, or if that is one of `own`, which the player has added. Every
/// browser gives a name. A request without any comes from a simple program, and no page speaks through that.
pub async fn guard(State(own): State<Arc<[Name]>>, request: Request, next: Next) -> Response {
    // HTTP/2 has the name in the target. If somebody gives several, none may be foreign.
    let target = request.uri().authority().map(|target| target.as_str().as_bytes());
    let hosts = request.headers().get_all(HOST).iter().map(HeaderValue::as_bytes);
    let is_foreign = |name: &Name| !name.is_at_home() && !own.contains(name);
    let mut names = target.into_iter().chain(hosts).map(Name::read);
    match names.find(|name| name.as_ref().is_none_or(is_foreign)) {
        Some(foreign) => refusal(foreign),
        None => next.run(request).await,
    }
}

/// What the player reads instead of the page, as plain text. A stranger may have written the name, so nothing odd or long is repeated.
fn refusal(foreign: Option<Name>) -> Response {
    let name = foreign.filter(|name| name.as_str().len() <= LONGEST);
    let name = name.as_ref().map_or("…", Name::as_str);
    let text = fill(&TEXTS.foreign_name, &[("name", &name)]);
    (StatusCode::MISDIRECTED_REQUEST, text).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_without_its_port() {
        for (host, name) in [
            ("Salotto.Local.:8080", Some("salotto.local")),
            ("localhost:", Some("localhost")),
            ("[FD00::20]:8080", Some("[fd00::20]")),
            ("[::1]", Some("[::1]")),
            ("192.168.1.20:80", Some("192.168.1.20")),
            ("", None),
            (":8080", None),
            (".", None),
            (".local", None),
            ("salotto..local", None),
            ("::1", None),
            ("[::1", None),
            ("[salotto]", None),
            ("example.com:8080:80", None),
            ("http://salotto.local", None),
        ] {
            let read = Name::read(host.as_bytes());
            assert_eq!(read.as_ref().map(Name::as_str), name, "{host}");
        }
    }

    #[test]
    fn no_trick_makes_a_foreign_name_one_of_this_home() {
        for host in [
            "example.com",
            "example.com.",
            "local.example.com",
            "examplelocal.com",
            "example-fritz.box",
            "fritz.box",
            "home.arpa",
            "1.2.3",
            "192.168.1.256",
            "127.0.0.1.example.com",
            "example.com:x.local",
            "example.com/.local",
            "example.com@salotto.local",
            "example.com\0.local",
            "[::1].example.com",
        ] {
            let name = Name::read(host.as_bytes());
            assert!(!name.is_some_and(|name| name.is_at_home()), "{host}");
        }
    }
}
