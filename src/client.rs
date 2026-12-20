use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use reqwest::header::{ACCEPT, HeaderMap, LOCATION, RETRY_AFTER, USER_AGENT};
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

use crate::backend::lobid::SearchDto;
use crate::error::Error;
use crate::id::{GndId, IdStatus};
use crate::model::Record;
use crate::vocab::EntityType;

/// Maximum number of redirects followed while fetching a record.
const MAX_REDIRECTS: usize = 3;
const DEFAULT_USER_AGENT: &str = concat!("gnd/", env!("CARGO_PKG_VERSION"));
const DEFAULT_MAX_RETRIES: u32 = 3;
const DEFAULT_RETRY_DELAY: Duration = Duration::from_millis(500);
const DEFAULT_MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

/// A data source for GND records.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    /// lobid-gnd JSON.
    Lobid,
    /// Direct DNB Turtle access.
    #[cfg(feature = "dnb")]
    Dnb,
}

impl Backend {
    /// A stable, human-readable name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lobid => "lobid",
            #[cfg(feature = "dnb")]
            Self::Dnb => "dnb",
        }
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An asynchronous GND client.
///
/// `Client` is cheap to clone (the inner HTTP client is shared).
///
/// Throttling (`429 Too Many Requests`) and transient gateway errors
/// (`408`, `502`, `503`, `504`) are retried with exponential backoff. A
/// `Retry-After` header is honoured when it requests a longer wait. Retries
/// are disabled with `ClientBuilder::max_retries(0)`.
///
/// Requests can additionally be paced per host with
/// `ClientBuilder::min_request_interval`.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    lobid_base: Url,
    #[cfg(feature = "dnb")]
    dnb_base: Url,
    primary: Backend,
    fallback: Option<Backend>,
    user_agent: String,
    max_retries: u32,
    retry_delay: Duration,
    max_retry_delay: Duration,
    min_request_interval: Duration,
    throttle: Arc<Mutex<HashMap<String, Instant>>>,
}

impl Client {
    /// Creates a client for lobid with the default user agent.
    pub fn new() -> Result<Self, Error> {
        Self::builder().build()
    }

    /// Starts building a client.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Fetches one record, following same-host redirects (at most three).
    ///
    /// If a fallback backend is configured, `NotFound` and HTTP 500 are
    /// retried there.
    pub async fn get(&self, id: &GndId) -> Result<Record, Error> {
        let (backend, bytes) = self.fetch_with_fallback(id).await?;
        parse_record(backend, &bytes)
    }

    /// Resolves an ID without following redirects and without parsing the
    /// record.
    pub async fn resolve(&self, id: &GndId) -> Result<IdStatus, Error> {
        match self.resolve_once(self.primary, id).await {
            Ok(status) => Ok(status),
            Err(error) => {
                if let Some(fallback) = self.fallback.filter(|_| self.should_fallback(&error)) {
                    match self.resolve_once(fallback, id).await {
                        Ok(status) => Ok(status),
                        Err(Error::NotFound(_)) => Ok(IdStatus::NotFound),
                        Err(fallback_error) => Err(fallback_error),
                    }
                } else if self.primary == Backend::Lobid && is_server_error(&error) {
                    // lobid reports unknown IDs as 500; without a fallback that
                    // is the most useful interpretation.
                    Ok(IdStatus::NotFound)
                } else {
                    Err(error)
                }
            }
        }
    }

    /// Follows redirects and reports whether the final ID is current.
    pub async fn resolve_final(&self, id: &GndId) -> Result<IdStatus, Error> {
        match self.fetch_with_fallback(id).await {
            Ok(_) => Ok(IdStatus::Current),
            Err(Error::NotFound(_)) => Ok(IdStatus::NotFound),
            Err(error) => Err(error),
        }
    }

    /// Starts a lobid search.
    ///
    /// Returns [`Error::Unsupported`] if no lobid backend is configured.
    pub fn search(&self, query: impl Into<String>) -> SearchRequest<'_> {
        SearchRequest {
            client: self,
            query: query.into(),
            entity_type: None,
            filters: Vec::new(),
            from: 0,
            size: 10,
        }
    }

    fn base_url(&self, backend: Backend) -> &Url {
        match backend {
            Backend::Lobid => &self.lobid_base,
            #[cfg(feature = "dnb")]
            Backend::Dnb => &self.dnb_base,
        }
    }

    fn lobid_enabled(&self) -> bool {
        self.primary == Backend::Lobid || self.fallback == Some(Backend::Lobid)
    }

    fn request_url(&self, backend: Backend, id: &GndId) -> Result<Url, Error> {
        let path = match backend {
            Backend::Lobid => format!("gnd/{id}.json"),
            #[cfg(feature = "dnb")]
            Backend::Dnb => format!("gnd/{id}/about/lds.ttl"),
        };
        join(self.base_url(backend), &path)
    }

    fn request(&self, url: Url, accept: &'static str) -> reqwest::RequestBuilder {
        self.http
            .get(url)
            .header(USER_AGENT, self.user_agent.clone())
            .header(ACCEPT, accept)
    }

    async fn send_with_retry<F>(
        &self,
        backend: Backend,
        url: &Url,
        make_request: F,
    ) -> Result<reqwest::Response, Error>
    where
        F: Fn() -> reqwest::RequestBuilder,
    {
        let mut attempt = 0;
        loop {
            self.wait_for_host(url).await;
            match make_request().send().await {
                Ok(response)
                    if attempt >= self.max_retries || !is_retryable(backend, response.status()) =>
                {
                    return Ok(response);
                }
                Ok(response) => {
                    let delay = retry_delay(
                        response.headers(),
                        self.retry_delay,
                        attempt,
                        self.max_retry_delay,
                    );
                    drop(response);
                    tokio::time::sleep(delay).await;
                }
                Err(error) if attempt < self.max_retries && is_transient(&error) => {
                    let delay = retry_delay(
                        &HeaderMap::new(),
                        self.retry_delay,
                        attempt,
                        self.max_retry_delay,
                    );
                    tokio::time::sleep(delay).await;
                }
                Err(error) => return Err(error.into()),
            }
            attempt += 1;
        }
    }

    async fn wait_for_host(&self, url: &Url) {
        if self.min_request_interval.is_zero() {
            return;
        }
        let key = host_key(url);
        let wait = {
            let mut slots = self
                .throttle
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let now = Instant::now();
            let next = slots.get(&key).copied().unwrap_or(now).max(now);
            slots.insert(key, next + self.min_request_interval);
            next.saturating_duration_since(now)
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }

    async fn fetch_with_fallback(&self, id: &GndId) -> Result<(Backend, Vec<u8>), Error> {
        match self.fetch_bytes_once(self.primary, id).await {
            Ok(bytes) => Ok((self.primary, bytes)),
            Err(error) => {
                let Some(fallback) = self.fallback.filter(|_| self.should_fallback(&error)) else {
                    return Err(error);
                };
                match self.fetch_bytes_once(fallback, id).await {
                    Ok(bytes) => Ok((fallback, bytes)),
                    Err(Error::NotFound(_)) => Err(Error::NotFound(id.clone())),
                    Err(fallback_error) => Err(fallback_error),
                }
            }
        }
    }

    fn should_fallback(&self, error: &Error) -> bool {
        self.fallback.is_some() && (matches!(error, Error::NotFound(_)) || is_server_error(error))
    }

    async fn fetch_bytes_once(&self, backend: Backend, id: &GndId) -> Result<Vec<u8>, Error> {
        let base = self.base_url(backend).clone();
        let base_host = base.host_str().map(str::to_owned);
        let mut url = self.request_url(backend, id)?;

        for hop in 0..=MAX_REDIRECTS {
            let response = self
                .send_with_retry(backend, &url, || self.request(url.clone(), accept(backend)))
                .await?;
            let status = response.status();

            if status.is_redirection() {
                if hop == MAX_REDIRECTS {
                    return Err(Error::TooManyRedirects(id.clone()));
                }
                let location = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| {
                        Error::Redirect(format!("redirect without Location for {id}"))
                    })?;
                let next = url
                    .join(location)
                    .map_err(|error| Error::Redirect(error.to_string()))?;
                if !matches!(next.scheme(), "http" | "https") {
                    return Err(Error::Redirect(format!("unsupported scheme in {next}")));
                }
                if next.host_str() != base_host.as_deref() {
                    return Err(Error::Redirect(format!(
                        "refusing cross-host redirect to {next}"
                    )));
                }
                url = next;
                continue;
            }

            if status == StatusCode::NOT_FOUND {
                return Err(Error::NotFound(id.clone()));
            }
            if !status.is_success() {
                return Err(Error::Status(status));
            }
            return Ok(response.bytes().await?.to_vec());
        }

        Err(Error::TooManyRedirects(id.clone()))
    }

    async fn resolve_once(&self, backend: Backend, id: &GndId) -> Result<IdStatus, Error> {
        let url = self.request_url(backend, id)?;
        let response = self
            .send_with_retry(backend, &url, || self.request(url.clone(), accept(backend)))
            .await?;
        let status = response.status();

        if status.is_success() {
            return Ok(IdStatus::Current);
        }
        if status.is_redirection() {
            let location = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| Error::Redirect(format!("redirect without Location for {id}")))?;
            let target = response
                .url()
                .join(location)
                .map_err(|error| Error::Redirect(error.to_string()))?;
            let into = target
                .as_str()
                .parse()
                .map_err(|_| Error::Parse(format!("invalid redirect target {target}")))?;
            return Ok(IdStatus::Merged { into });
        }
        if status == StatusCode::NOT_FOUND {
            return Ok(IdStatus::NotFound);
        }
        Err(Error::Status(status))
    }
}

fn accept(backend: Backend) -> &'static str {
    match backend {
        Backend::Lobid => "application/json",
        #[cfg(feature = "dnb")]
        Backend::Dnb => "text/turtle",
    }
}

fn join(base: &Url, path: &str) -> Result<Url, Error> {
    let base = base.as_str().trim_end_matches('/');
    Url::parse(&format!("{base}/{path}"))
        .map_err(|error| Error::Parse(format!("invalid URL {base}/{path}: {error}")))
}

fn parse_record(backend: Backend, bytes: &[u8]) -> Result<Record, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| Error::Parse(format!("record is not valid UTF-8: {error}")))?;
    match backend {
        Backend::Lobid => Record::from_lobid_json(text),
        #[cfg(feature = "dnb")]
        Backend::Dnb => Record::from_dnb_turtle(text),
    }
}

fn is_server_error(error: &Error) -> bool {
    matches!(error, Error::Status(status) if status.is_server_error())
}

/// Statuses worth retrying on an idempotent GET.
///
/// 500 is only retried for DNB; lobid uses it for unknown IDs, so retrying it
/// would only add latency.
fn is_retryable(backend: Backend, status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::REQUEST_TIMEOUT
            | StatusCode::TOO_MANY_REQUESTS
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    ) || (retries_server_errors(backend) && status == StatusCode::INTERNAL_SERVER_ERROR)
}

const fn retries_server_errors(backend: Backend) -> bool {
    match backend {
        Backend::Lobid => false,
        #[cfg(feature = "dnb")]
        Backend::Dnb => true,
    }
}

fn is_transient(error: &reqwest::Error) -> bool {
    error.is_timeout() || error.is_connect()
}

fn host_key(url: &Url) -> String {
    match (url.host_str(), url.port_or_known_default()) {
        (Some(host), Some(port)) => format!("{host}:{port}"),
        (Some(host), None) => host.to_owned(),
        _ => url.as_str().to_owned(),
    }
}

/// Exponential backoff, taking a longer `Retry-After` into account.
fn retry_delay(headers: &HeaderMap, initial: Duration, attempt: u32, max: Duration) -> Duration {
    let backoff = initial.saturating_mul(1u32 << attempt.min(10));
    let requested = retry_after(headers).unwrap_or(Duration::ZERO);
    backoff.max(requested).min(max)
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    httpdate::parse_http_date(value)
        .ok()
        .and_then(|when| when.duration_since(SystemTime::now()).ok())
}

/// Builder for [`Client`].
pub struct ClientBuilder {
    primary: Backend,
    fallback: Option<Backend>,
    lobid_base: String,
    #[cfg(feature = "dnb")]
    dnb_base: String,
    user_agent: String,
    http: Option<reqwest::Client>,
    max_retries: u32,
    retry_delay: Duration,
    max_retry_delay: Duration,
    min_request_interval: Duration,
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            primary: Backend::Lobid,
            fallback: None,
            lobid_base: "https://lobid.org".to_owned(),
            #[cfg(feature = "dnb")]
            dnb_base: "https://d-nb.info".to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            http: None,
            max_retries: DEFAULT_MAX_RETRIES,
            retry_delay: DEFAULT_RETRY_DELAY,
            max_retry_delay: DEFAULT_MAX_RETRY_DELAY,
            min_request_interval: Duration::ZERO,
        }
    }
}

impl ClientBuilder {
    /// Selects the primary backend (lobid by default).
    pub fn backend(mut self, backend: Backend) -> Self {
        self.primary = backend;
        self
    }

    /// Retries with this backend when the primary answers 404 or 500.
    pub fn fallback(mut self, backend: Backend) -> Self {
        self.fallback = Some(backend);
        self
    }

    /// Overrides a backend's base URL (useful for tests and mirrors).
    pub fn base_url(mut self, backend: Backend, url: impl Into<String>) -> Self {
        match backend {
            Backend::Lobid => self.lobid_base = url.into(),
            #[cfg(feature = "dnb")]
            Backend::Dnb => self.dnb_base = url.into(),
        }
        self
    }

    /// Sets the `User-Agent` header sent with every request.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    /// Shares an existing HTTP client.
    ///
    /// The client's redirect policy is left untouched. `gnd` follows
    /// redirects itself, so a supplied client should use
    /// `reqwest::redirect::Policy::none()`, otherwise `resolve` cannot see
    /// the `Location` header.
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// Sets how often a throttled or transiently unavailable request is
    /// retried. Defaults to 3; `0` disables retries.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Sets the base delay for exponential backoff (default: 500 ms).
    ///
    /// The delay doubles after each attempt and is capped by
    /// [`Self::max_retry_delay`]. A longer `Retry-After` header takes
    /// precedence.
    pub fn retry_delay(mut self, delay: Duration) -> Self {
        self.retry_delay = delay;
        self
    }

    /// Sets the maximum delay for a single retry (default: 30 seconds).
    pub fn max_retry_delay(mut self, delay: Duration) -> Self {
        self.max_retry_delay = delay;
        self
    }

    /// Sets a minimum interval between requests to the same host.
    ///
    /// Disabled by default (zero). The pacing state is shared across clones
    /// of the built [`Client`].
    pub fn min_request_interval(mut self, interval: Duration) -> Self {
        self.min_request_interval = interval;
        self
    }

    /// Builds the client.
    pub fn build(self) -> Result<Client, Error> {
        let lobid_base = Url::parse(&self.lobid_base)
            .map_err(|error| Error::Parse(format!("invalid lobid base URL: {error}")))?;
        #[cfg(feature = "dnb")]
        let dnb_base = Url::parse(&self.dnb_base)
            .map_err(|error| Error::Parse(format!("invalid DNB base URL: {error}")))?;

        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        };
        let fallback = self.fallback.filter(|fallback| *fallback != self.primary);
        let retry_delay = self.retry_delay.min(self.max_retry_delay);

        Ok(Client {
            http,
            lobid_base,
            #[cfg(feature = "dnb")]
            dnb_base,
            primary: self.primary,
            fallback,
            user_agent: self.user_agent,
            max_retries: self.max_retries,
            retry_delay,
            max_retry_delay: self.max_retry_delay,
            min_request_interval: self.min_request_interval,
            throttle: Arc::new(Mutex::new(HashMap::new())),
        })
    }
}

/// A builder for a lobid search request.
pub struct SearchRequest<'a> {
    client: &'a Client,
    query: String,
    entity_type: Option<EntityType>,
    filters: Vec<String>,
    from: usize,
    size: usize,
}

impl SearchRequest<'_> {
    /// Restricts results to one entity type.
    pub fn entity_type(mut self, entity_type: EntityType) -> Self {
        self.entity_type = Some(entity_type);
        self
    }

    /// Adds a raw lobid filter, e.g. `"geographicAreaCode.id:…"`.
    pub fn filter(mut self, filter: impl Into<String>) -> Self {
        self.filters.push(filter.into());
        self
    }

    /// Sets the zero-based offset.
    pub fn from(mut self, from: usize) -> Self {
        self.from = from;
        self
    }

    /// Sets the page size.
    pub fn size(mut self, size: usize) -> Self {
        self.size = size;
        self
    }

    /// Executes the search.
    pub async fn send(self) -> Result<SearchResult, Error> {
        if !self.client.lobid_enabled() {
            return Err(Error::Unsupported("search requires the lobid backend"));
        }

        let mut params = vec![
            ("q", self.query),
            ("format", "json".to_owned()),
            ("size", self.size.to_string()),
            ("from", self.from.to_string()),
        ];
        if let Some(entity_type) = self.entity_type {
            params.push(("filter", format!("type:{entity_type}")));
        }
        for filter in self.filters {
            params.push(("filter", filter));
        }

        let url = join(&self.client.lobid_base, "gnd/search")?;
        let response = self
            .client
            .send_with_retry(Backend::Lobid, &url, || {
                self.client
                    .request(url.clone(), "application/json")
                    .query(&params)
            })
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Status(status));
        }
        let body = response.text().await?;
        let dto: SearchDto = serde_json::from_str(&body)?;

        let records = dto
            .member
            .into_iter()
            .map(Record::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SearchResult {
            total: dto.total_items,
            records,
        })
    }
}

/// Results of a lobid search.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResult {
    pub total: usize,
    pub records: Vec<Record>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn retries_throttling_and_gateway_errors() {
        for status in [408, 429, 502, 503, 504] {
            assert!(is_retryable(
                Backend::Lobid,
                StatusCode::from_u16(status).unwrap()
            ));
        }
        assert!(!is_retryable(
            Backend::Lobid,
            StatusCode::INTERNAL_SERVER_ERROR
        ));
        assert!(!is_retryable(Backend::Lobid, StatusCode::NOT_FOUND));
        #[cfg(feature = "dnb")]
        assert!(is_retryable(
            Backend::Dnb,
            StatusCode::INTERNAL_SERVER_ERROR
        ));
    }

    #[test]
    fn groups_throttling_by_host_and_port() {
        let url = Url::parse("https://d-nb.info/gnd/132539691").unwrap();
        assert_eq!(host_key(&url), "d-nb.info:443");
        let url = Url::parse("http://127.0.0.1:8080/gnd/search").unwrap();
        assert_eq!(host_key(&url), "127.0.0.1:8080");
    }

    #[test]
    fn computes_exponential_backoff() {
        let headers = HeaderMap::new();
        assert_eq!(
            retry_delay(
                &headers,
                Duration::from_millis(500),
                0,
                Duration::from_secs(30)
            ),
            Duration::from_millis(500)
        );
        assert_eq!(
            retry_delay(
                &headers,
                Duration::from_millis(500),
                2,
                Duration::from_secs(30)
            ),
            Duration::from_secs(2)
        );
        assert_eq!(
            retry_delay(
                &headers,
                Duration::from_secs(10),
                5,
                Duration::from_secs(30)
            ),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn honours_retry_after_seconds() {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static("7"));
        assert_eq!(
            retry_delay(
                &headers,
                Duration::from_millis(500),
                0,
                Duration::from_secs(30)
            ),
            Duration::from_secs(7)
        );
    }

    #[test]
    fn caps_retry_after() {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static("3600"));
        assert_eq!(
            retry_delay(
                &headers,
                Duration::from_millis(500),
                0,
                Duration::from_secs(30)
            ),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn parses_retry_after_http_date() {
        let when = SystemTime::now() + Duration::from_secs(20);
        let mut headers = HeaderMap::new();
        headers.insert(
            RETRY_AFTER,
            HeaderValue::from_str(&httpdate::fmt_http_date(when)).unwrap(),
        );
        let delay = retry_after(&headers).unwrap();
        assert!(delay >= Duration::from_secs(15) && delay <= Duration::from_secs(25));
    }
}
