//! Web requests that can be interrupted, for example when the addon is unloaded.

use crate::transport::TcpConnector;
use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{Connector, NextTimeout, RustlsConnector, time},
    },
};

const TIMEOUT: Duration = Duration::from_secs(10);

/// Unloading the addon has to wait while a connection is being opened, so this must be short.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq)]
pub enum HttpError {
    /// The server answered with this error code.
    Status(u16),
    Failed(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(code) => write!(f, "the server answered with HTTP {code}"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

impl From<ureq::Error> for HttpError {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(code) => Self::Status(code),
            // Contains the URL, which is a secret for webhooks.
            ureq::Error::BadUri(_) => Self::Failed("the URL is invalid".into()),
            other => Self::Failed(other.to_string()),
        }
    }
}

pub trait Http {
    fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError>;
    fn post_json(&self, url: &str, body: &str) -> Result<(), HttpError>;
}

#[derive(Clone)]
pub struct HttpClient {
    agent: Agent,
    is_shut_down: Arc<AtomicBool>,
}

impl HttpClient {
    pub fn new(user_agent: &str) -> Self {
        let config = Agent::config_builder()
            .proxy(None) // not supported by the connector
            .timeout_global(Some(TIMEOUT))
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .user_agent(user_agent)
            .build();

        let resolver = SameThreadResolver::default();
        let is_shut_down = resolver.is_shut_down.clone();
        let connector = TcpConnector.chain(RustlsConnector::default());

        Self {
            agent: Agent::with_parts(config, connector, resolver),
            is_shut_down,
        }
    }

    /// Interrupts the running request and prevents new ones, also those of clones.
    pub fn shut_down(self) {
        self.is_shut_down.store(true, Ordering::Relaxed);
        self.agent.shutdown();
    }
}

impl Http for HttpClient {
    fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError> {
        let mut request = self.agent.get(url);
        if let Some(key) = api_key {
            request = request.header("Authorization", format!("Bearer {key}"));
        }

        Ok(request.call()?.body_mut().read_to_string()?)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<(), HttpError> {
        self.agent
            .post(url)
            .content_type("application/json")
            .send(body)?;
        Ok(())
    }
}

/// Looks up names on the calling thread. With a timeout, ureq would do so on a thread that it
/// never waits for. That thread would crash the game if the addon was unloaded in the meantime.
///
/// A running lookup cannot be interrupted, so at least no further one may start after the shutdown.
#[derive(Debug, Default)]
struct SameThreadResolver {
    resolver: DefaultResolver,
    is_shut_down: Arc<AtomicBool>,
}

impl Resolver for SameThreadResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        if self.is_shut_down.load(Ordering::Relaxed) {
            return Err(ureq::Error::HostNotFound);
        }

        let without_timeout = NextTimeout {
            after: time::Duration::NotHappening,
            ..timeout
        };

        self.resolver.resolve(uri, config, without_timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::Instant,
    };

    /// Answers a single request and returns what was sent.
    fn serve_once(response: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://localhost:{}/",
            listener.local_addr().unwrap().port()
        );

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let mut request = String::new();

            while !request.contains("\r\n\r\n")
                || request.contains("POST") && !request.ends_with('}')
            {
                let length = stream.read(&mut buffer).unwrap();
                request += std::str::from_utf8(&buffer[..length]).unwrap();
            }

            stream.write_all(response.as_bytes()).unwrap();
            request
        });

        (url, server)
    }

    #[test]
    fn sends_the_api_key() {
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");

        assert_eq!(
            HttpClient::new("GW2RPC-Test").get(&url, Some("KEY")),
            Ok("hi".into())
        );
        let request = server.join().unwrap().to_lowercase();
        assert!(request.contains("authorization: bearer key"));
        assert!(request.contains("user-agent: gw2rpc-test"));
    }

    #[test]
    fn posts_json() {
        let (url, server) = serve_once("HTTP/1.1 204 No Content\r\n\r\n");

        assert_eq!(
            HttpClient::new("GW2RPC-Test").post_json(&url, r#"{"a":1}"#),
            Ok(())
        );
        let request = server.join().unwrap();
        assert!(request.contains("application/json"));
        assert!(request.ends_with(r#"{"a":1}"#));
    }

    #[test]
    fn reports_error_codes() {
        let (url, server) = serve_once("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");

        assert_eq!(
            HttpClient::new("GW2RPC-Test").get(&url, None),
            Err(HttpError::Status(404))
        );
        server.join().unwrap();
    }

    #[test]
    fn shutting_down_interrupts_a_request() {
        for scheme in ["http", "https"] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("{scheme}://{}/", listener.local_addr().unwrap());
            let client = HttpClient::new("GW2RPC-Test");

            let request = thread::spawn({
                let (client, url) = (client.clone(), url.clone());
                move || client.get(&url, None)
            });

            let _never_answered = listener.accept().unwrap();
            thread::sleep(Duration::from_millis(100)); // until it waits for the answer

            let started = Instant::now();
            let other = client.clone();
            client.shut_down();

            assert!(request.join().unwrap().is_err());
            assert!(other.get(&url, None).is_err());
            assert!(started.elapsed() < Duration::from_secs(1), "{scheme}");
        }
    }

    #[test]
    fn looks_up_no_names_after_the_shutdown() {
        let resolver = SameThreadResolver::default();
        let resolve = || {
            let uri = Uri::from_static("http://localhost:80");
            resolver.resolve(&uri, &Config::default(), NextTimeout::default())
        };

        assert!(resolve().is_ok());
        resolver.is_shut_down.store(true, Ordering::Relaxed);
        assert!(resolve().is_err());
    }

    #[test]
    fn connections_are_reused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            for _ in 0..2 {
                assert!(stream.read(&mut [0; 4096]).unwrap() > 0);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi")
                    .unwrap();
            }
        });

        let client = HttpClient::new("GW2RPC-Test");
        assert_eq!(client.get(&url, None), Ok("hi".into()));
        assert_eq!(client.get(&url, None), Ok("hi".into()));
        server.join().unwrap();
    }

    /// Uses the real APIs: cargo test -- --ignored
    #[test]
    #[ignore = "needs the internet"]
    fn live_apis_are_understood() {
        let http = HttpClient::new("GW2RPC-Test");

        crate::registry::Registry::load_live(&http).unwrap();

        let mut maps = crate::api::MapService::default();
        let map = maps.get(&http, 15, "de", Instant::now());
        assert_eq!(map.name, "Königintal");
        assert_eq!(map.bounds, crate::test_data::queensdale().bounds);
        assert!(map.points_of_interest.len() > 10);
    }
}
