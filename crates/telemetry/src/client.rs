//! HTTP to our backend: post a batch, ask for deletion, download a league's aggregates.
//!
//! Short timeouts and no retries here (the caller's [`crate::queue::Backoff`] decides when
//! to try again). Errors never carry the request body or the installation id.

use std::time::Duration;

use crate::record::Batch;
use crate::weights::{MAX_WEIGHTS_BYTES, WeightsFile, league_slug};

/// The telemetry API (Lambda behind API Gateway, `exiled-site` repository).
pub const API_URL: &str = "https://api.exiledoverlay.com";
/// The site that publishes the aggregates (`/telemetry/<league>/weights.json`).
pub const SITE_URL: &str = "https://exiledoverlay.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// The backend asked to slow down (429); try again later.
    RateLimited { retry_after: Option<Duration> },
    /// The backend refused the request (other 4xx): sending it again would not help.
    Rejected { status: u16 },
    /// Network error or 5xx: try again later.
    Failed(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RateLimited { .. } => write!(f, "the telemetry server asked to wait"),
            Self::Rejected { status } => write!(f, "the telemetry server refused it ({status})"),
            Self::Failed(e) => write!(f, "the telemetry server is unreachable: {e}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    api: String,
    site: String,
}

impl Client {
    pub fn new(api: &str, site: &str, user_agent: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            site: site.trim_end_matches('/').to_owned(),
        }
    }

    /// Our endpoints, with the app's User-Agent.
    pub fn production() -> Self {
        Self::new(
            API_URL,
            SITE_URL,
            concat!(
                "exiled/",
                env!("CARGO_PKG_VERSION"),
                " (+https://exiledoverlay.com)"
            ),
        )
    }

    async fn post(&self, path: &str, body: &impl serde::Serialize) -> Result<(), SendError> {
        let res = self
            .http
            .post(format!("{}{path}", self.api))
            .json(body)
            .send()
            .await
            .map_err(|e| SendError::Failed(e.without_url().to_string()))?;
        let status = res.status();
        if status.is_success() {
            return Ok(());
        }
        if status.as_u16() == 429 {
            let retry_after = res
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(Duration::from_secs);
            return Err(SendError::RateLimited { retry_after });
        }
        if status.is_client_error() {
            return Err(SendError::Rejected {
                status: status.as_u16(),
            });
        }
        Err(SendError::Failed(format!("status {}", status.as_u16())))
    }

    /// `POST /v1/batches`.
    pub async fn send(&self, batch: &Batch) -> Result<(), SendError> {
        self.post("/v1/batches", batch).await
    }

    /// `POST /v1/events`: usage and gameplay events (schema 2).
    pub async fn send_events(&self, batch: &crate::events::EventBatch) -> Result<(), SendError> {
        self.post("/v1/events", batch).await
    }

    /// `POST /v1/deletions`: deletes everything stored for the installation.
    pub async fn delete(&self, install_id: &str) -> Result<(), SendError> {
        self.post(
            "/v1/deletions",
            &serde_json::json!({ "install_id": install_id }),
        )
        .await
    }

    /// The league's aggregates. `etag`: the one of the file already held, so an unchanged
    /// file costs no download (`304`).
    pub async fn weights(&self, league: &str, etag: Option<&str>) -> Result<Fetched, String> {
        let slug = league_slug(league);
        if slug.is_empty() {
            return Ok(Fetched::Missing);
        }
        let mut req = self
            .http
            .get(format!("{}/telemetry/{slug}/weights.json", self.site));
        if let Some(etag) = etag {
            req = req.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        let mut res = req.send().await.map_err(|e| e.without_url().to_string())?;
        if res.status().as_u16() == 304 {
            return Ok(Fetched::NotModified);
        }
        // S3 behind CloudFront answers 403 for a missing object.
        if matches!(res.status().as_u16(), 403 | 404) {
            return Ok(Fetched::Missing);
        }
        let etag = res
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        if !res.status().is_success() {
            return Err(format!("status {}", res.status().as_u16()));
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|e| e.without_url().to_string())? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_WEIGHTS_BYTES {
                return Err("weights file too large".into());
            }
        }
        let text = String::from_utf8(body).map_err(|_| "weights file is not UTF-8".to_owned())?;
        let file = WeightsFile::from_json(&text)?;
        Ok(Fetched::Fresh { file, etag })
    }
}

/// Result of [`Client::weights`].
#[derive(Debug, Clone, PartialEq)]
pub enum Fetched {
    /// The backend has no aggregates for the league (yet).
    Missing,
    /// Same as the file held (its `etag` matched).
    NotModified,
    Fresh {
        file: WeightsFile,
        etag: Option<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::TestServer;

    fn batch() -> Batch {
        Batch {
            schema: 1,
            terms_version: 1,
            data_types: vec![domain::TelemetryDataType::CraftingOutcomes],
            install_id: "0123456789abcdef0123456789abcdef".into(),
            app_version: "0.3.0".into(),
            league: "Standard".into(),
            records: vec![],
        }
    }

    #[tokio::test]
    async fn send_maps_statuses() {
        let server = TestServer::start(|_, path, _| match path {
            "/ok/v1/batches" => (202, "{}".into(), None),
            "/slow/v1/batches" => (429, "{}".into(), Some("120")),
            "/bad/v1/batches" => (400, "{}".into(), None),
            _ => (503, "{}".into(), None),
        });
        let client = |p: &str| Client::new(&format!("{}/{p}", server.url), &server.url, "t");
        assert_eq!(client("ok").send(&batch()).await, Ok(()));
        assert_eq!(
            client("slow").send(&batch()).await,
            Err(SendError::RateLimited {
                retry_after: Some(Duration::from_secs(120))
            })
        );
        assert_eq!(
            client("bad").send(&batch()).await,
            Err(SendError::Rejected { status: 400 })
        );
        assert!(matches!(
            client("down").send(&batch()).await,
            Err(SendError::Failed(_))
        ));
        let bodies = server.bodies();
        assert!(bodies[0].contains("\"install_id\""));
        let unreachable = Client::new(&crate::test_server::closed_url(), "http://x", "t");
        assert!(matches!(
            unreachable.send(&batch()).await,
            Err(SendError::Failed(_))
        ));
    }

    #[tokio::test]
    async fn events_go_to_their_own_endpoint() {
        let server = TestServer::start(|_, _, _| (202, "{}".into(), None));
        let client = Client::new(&server.url, &server.url, "t");
        let batch = crate::events::EventBatch {
            schema: 2,
            terms_version: 2,
            data_types: vec![domain::TelemetryDataType::AppUsage],
            install_id: "0123456789abcdef0123456789abcdef".into(),
            app_version: "1.0.0".into(),
            events: vec![],
        };
        client.send_events(&batch).await.unwrap();
        assert_eq!(server.requests(), ["POST /v1/events"]);
        assert!(server.bodies()[0].contains("\"schema\":2"));
    }

    #[tokio::test]
    async fn deletion_posts_the_install_id() {
        let server = TestServer::start(|_, _, _| (202, "{}".into(), None));
        let client = Client::new(&server.url, &server.url, "t");
        client.delete("abc").await.unwrap();
        assert_eq!(server.requests(), ["POST /v1/deletions"]);
        assert_eq!(server.bodies(), [r#"{"install_id":"abc"}"#]);
    }

    #[tokio::test]
    async fn weights_download() {
        let server = TestServer::start(|_, path, _| match path {
            "/telemetry/conquerors-of-wraeclast/weights.json" => (
                200,
                r#"{"source":"s","weights":[{"mod":"a","weight":1.5,"samples":3}]}"#.into(),
                None,
            ),
            "/telemetry/same/weights.json" => (304, String::new(), None),
            "/telemetry/broken/weights.json" => (200, "{".into(), None),
            _ => (403, "<Error/>".into(), None),
        });
        let client = Client::new(&server.url, &server.url, "t");
        let Fetched::Fresh { file, .. } = client
            .weights("Conquerors of Wraeclast", None)
            .await
            .unwrap()
        else {
            panic!("no file")
        };
        assert_eq!(file.weights[0].samples, 3);
        assert_eq!(
            client.weights("Same", Some("\"abc\"")).await,
            Ok(Fetched::NotModified)
        );
        assert_eq!(client.weights("Standard", None).await, Ok(Fetched::Missing));
        assert!(client.weights("Broken", None).await.is_err());
        assert_eq!(client.weights("---", None).await, Ok(Fetched::Missing));
    }
}
