//! A small layer over the HTTP client, which tests can replace.

use std::fmt;
use std::time::Duration;

#[derive(Debug)]
pub struct HttpError {
    pub status: Option<u16>,
    message: String,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.message)
    }
}

pub trait Http: Send + Sync {
    fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError>;
    fn post(&self, url: &str, body: &serde_json::Value) -> Result<(), HttpError>;
}

pub struct HttpClient(ureq::Agent);

impl HttpClient {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder();
        // Uses the certificates and encryption of Windows.
        #[cfg(windows)]
        let config = config.tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        );
        let config = config
            .timeout_global(Some(Duration::from_secs(10)))
            .user_agent(concat!("GW2RPC v", env!("CARGO_PKG_VERSION")))
            .build();
        Self(config.into())
    }
}

impl Http for HttpClient {
    fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError> {
        let mut request = self.0.get(url);
        if let Some(key) = api_key {
            request = request.header("Authorization", format!("Bearer {key}"));
        }
        Ok(request.call()?.body_mut().read_to_string()?)
    }

    fn post(&self, url: &str, body: &serde_json::Value) -> Result<(), HttpError> {
        self.0.post(url).send_json(body)?;
        Ok(())
    }
}

impl From<ureq::Error> for HttpError {
    fn from(error: ureq::Error) -> Self {
        let status = match error {
            ureq::Error::StatusCode(status) => Some(status),
            _ => None,
        };
        Self { status, message: error.to_string() }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Answers from a table and remembers what was sent. Nothing leaves the computer.
    #[derive(Default)]
    pub struct FakeHttp {
        pub answers: Mutex<HashMap<String, String>>,
        /// Addresses that contain one of these texts fail with status 502.
        pub broken: Mutex<Vec<String>>,
        pub requests: Mutex<Vec<(String, serde_json::Value)>>,
    }

    impl FakeHttp {
        pub fn answer(self, url: &str, body: &str) -> Self {
            self.answers.lock().unwrap().insert(url.to_owned(), body.to_owned());
            self
        }

        pub fn urls(&self) -> Vec<String> {
            self.requests.lock().unwrap().iter().map(|(url, _)| url.clone()).collect()
        }

        fn record(&self, url: &str, body: serde_json::Value) -> Result<(), HttpError> {
            self.requests.lock().unwrap().push((url.to_owned(), body));
            if self.broken.lock().unwrap().iter().any(|part| url.contains(part.as_str())) {
                return Err(HttpError { status: Some(502), message: "broken".into() });
            }
            Ok(())
        }
    }

    impl Http for FakeHttp {
        fn get(&self, url: &str, _: Option<&str>) -> Result<String, HttpError> {
            self.record(url, serde_json::Value::Null)?;
            let answer = self.answers.lock().unwrap().get(url).cloned();
            answer.ok_or(HttpError { status: Some(404), message: "not found".into() })
        }

        fn post(&self, url: &str, body: &serde_json::Value) -> Result<(), HttpError> {
            self.record(url, body.clone())
        }
    }
}
