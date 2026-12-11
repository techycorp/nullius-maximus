//! nmax-fetch: the quote check's I/O edge (R4). HTTP calls only: the
//! rules (redirects, what response is accepted) are the core's pure
//! functions. A [`Fetcher`] fetches each URL once and keeps the result,
//! failures included; production uses one process-wide [`shared`] fetcher,
//! tests build their own.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use nmax_core::quote::{
    FetchError, FetchFailure, MAX_BODY, MAX_REDIRECTS, Page, Schemes, Url, accept, is_redirect,
    next_hop, request_headers,
};
use ureq::tls::{TlsConfig, TlsProvider};

/// How a [`Fetcher`] fetches.
#[derive(Clone, Debug)]
pub struct Config {
    /// The longest wait for any one read.
    pub read_timeout: Duration,
    /// The longest one fetch may take: every redirect and body included.
    pub call_timeout: Duration,
    pub max_body: usize,
    /// Honour `HTTP(S)_PROXY` and friends from the environment.
    pub proxy_from_env: bool,
    /// Which schemes a source may use; `http` only for local tests.
    pub schemes: Schemes,
}

impl Config {
    /// What `nmax` uses against real sites.
    pub fn production() -> Self {
        Self {
            read_timeout: Duration::from_secs(30),
            call_timeout: Duration::from_secs(60),
            max_body: MAX_BODY,
            proxy_from_env: true,
            schemes: Schemes::HttpsOnly,
        }
    }
}

/// A response as received: no rule applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl RawResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// A fetch's result, shared by every caller of the same URL.
pub type Fetched = Result<Arc<Page>, FetchFailure>;

/// Fetches pages, each URL once.
pub struct Fetcher {
    config: Config,
    agent: ureq::Agent,
    cache: Mutex<HashMap<String, Arc<OnceLock<Fetched>>>>,
}

impl Fetcher {
    pub fn new(config: Config) -> Self {
        // The ring provider (Q49a: its C builds without cmake). rustls
        // 0.23.48 deprecates it for lacking post-quantum key exchange;
        // classical TLS is enough to fetch public pages.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let mut builder = ureq::Agent::config_builder()
            .tls_config(tls)
            .max_redirects(0)
            .http_status_as_error(false)
            .max_idle_connections(0)
            .timeout_per_read(Some(config.read_timeout));
        if !config.proxy_from_env {
            builder = builder.proxy(None);
        }
        Self {
            agent: builder.build().new_agent(),
            config,
            cache: Mutex::default(),
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The page at `url`, fetched once per `Fetcher`; a second call, or a
    /// concurrent one, gets the first call's result.
    pub fn fetch(&self, url: &Url) -> Fetched {
        let cell = {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(cache.entry(url.to_string()).or_default())
        };
        cell.get_or_init(|| self.fetch_uncached(url)).clone()
    }

    /// Fetches `url`, following at most [`MAX_REDIRECTS`] same-origin
    /// redirects, and applies the response rules.
    pub fn fetch_uncached(&self, url: &Url) -> Fetched {
        let deadline = Instant::now() + self.config.call_timeout;
        let mut at = url.clone();
        for hop in 0..=MAX_REDIRECTS {
            let failed = |at: &Url, error| FetchFailure {
                at: at.clone(),
                error,
            };
            let r = self.request(&at, deadline).map_err(|e| failed(&at, e))?;
            if is_redirect(r.status) {
                if hop == MAX_REDIRECTS {
                    return Err(failed(&at, FetchError::TooManyRedirects));
                }
                at = next_hop(&at, r.header("location")).map_err(|e| failed(&at, e))?;
                continue;
            }
            return accept(&at, r.status, &r.headers, r.body, self.config.max_body)
                .map(Arc::new)
                .map_err(|e| failed(&at, e));
        }
        unreachable!("the last hop returns")
    }

    /// One request to `url`, redirects not followed, no rule applied (the
    /// body is still capped at `max_body`).
    pub fn raw_response(&self, url: &Url) -> Result<RawResponse, FetchError> {
        self.request(url, Instant::now() + self.config.call_timeout)
    }

    fn request(&self, url: &Url, deadline: Instant) -> Result<RawResponse, FetchError> {
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(FetchError::Timeout)?;
        let mut req = self
            .agent
            .get(url.to_string())
            .config()
            .timeout_global(Some(left))
            .build();
        for (name, value) in request_headers(env!("CARGO_PKG_VERSION")) {
            req = req.header(name, value);
        }
        let mut resp = req.call().map_err(fetch_error)?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_owned(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = resp
            .body_mut()
            .with_config()
            .limit(self.config.max_body as u64)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => FetchError::TooLarge {
                    limit: self.config.max_body,
                },
                e => fetch_error(e),
            })?;
        Ok(RawResponse {
            status,
            headers,
            body,
        })
    }
}

fn fetch_error(e: ureq::Error) -> FetchError {
    match e {
        ureq::Error::Timeout(ureq::Timeout::PerRead) => FetchError::ReadTimeout,
        ureq::Error::Timeout(_) => FetchError::Timeout,
        ureq::Error::Io(e) if e.kind() == io::ErrorKind::TimedOut => FetchError::Timeout,
        e => FetchError::Connection(e.to_string()),
    }
}

/// The process-wide fetcher `nmax` uses: one fetch per URL per process.
pub fn shared() -> &'static Fetcher {
    static SHARED: OnceLock<Fetcher> = OnceLock::new();
    SHARED.get_or_init(|| Fetcher::new(Config::production()))
}
