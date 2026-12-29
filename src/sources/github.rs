//! GitHub source — `GET /search/repositories`. Reads optional `GITHUB_TOKEN`
//! from the environment to raise the unauthenticated rate limit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Deserialize;

use super::SourceAdapter;
use crate::freshness;
use crate::model::{Match, Query, Source};
use crate::Result;

const DEFAULT_BASE_URL: &str = "https://api.github.com";

/// Keywords in the any-term search. GitHub answers 422 to a query with more
/// than five `AND`/`OR`/`NOT` operators, so six terms is the most it accepts.
const ANY_TERM_KEYWORDS: usize = 6;

/// Keywords in the all-terms search. A repo has to contain every one of them, so
/// a whole sentence of keywords matches almost nothing on topic.
const ALL_TERM_KEYWORDS: usize = 3;

/// Results per search, GitHub's maximum. A deeper list costs no extra request.
const PAGE: &str = "100";

/// How far back the recent search looks.
const RECENT_DAYS: i64 = 365;

/// Searches GitHub repositories.
#[derive(Debug, Clone)]
pub struct GitHub {
    client: reqwest::Client,
    base_url: String,
    /// Personal access token, if `GITHUB_TOKEN` was set. Lifts the rate limit.
    token: Option<String>,
    /// Set once a search lost one of its result lists.
    partial: Arc<AtomicBool>,
}

impl GitHub {
    /// Construct against the live GitHub API, reading `GITHUB_TOKEN` if present.
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            base_url: DEFAULT_BASE_URL.to_string(),
            token: std::env::var("GITHUB_TOKEN").ok().filter(|t| !t.is_empty()),
            partial: Arc::default(),
        }
    }

    /// Construct against an arbitrary base URL (used by tests). No token.
    pub fn with_base_url(client: reqwest::Client, base_url: String) -> Self {
        Self {
            client,
            base_url,
            token: None,
            partial: Arc::default(),
        }
    }

    /// Construct against an arbitrary base URL with an explicit token (used by tests).
    pub fn with_base_url_and_token(
        client: reqwest::Client,
        base_url: String,
        token: String,
    ) -> Self {
        Self {
            client,
            base_url,
            token: Some(token),
            partial: Arc::default(),
        }
    }

    /// Run one repository search for the raw GitHub query `q`.
    async fn search_repositories(&self, q: &str) -> Result<Vec<Match>> {
        let url = format!("{}/search/repositories", self.base_url);

        // No `sort`: GitHub then orders by its default "best match" (text
        // relevance) rather than raw stars, so a low-star but on-topic repo
        // isn't buried below the page window by popular-but-less-relevant ones.
        // rank.rs does the final semantic ordering; popularity stays an
        // informational signal (Match.popularity), not a gate on inclusion.
        let mut request = self
            .client
            .get(&url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .query(&[("q", q), ("per_page", PAGE)]);
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }

        let response = request.send().await?;
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(crate::Error::Parse(
                "GitHub API returned 401 — check that GITHUB_TOKEN is valid".into(),
            ));
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            if self.token.is_some() {
                return Err(crate::Error::Parse(
                    "GitHub API rate limit exceeded even with token — try again later".into(),
                ));
            } else {
                return Err(crate::Error::Parse(
                    "GitHub API rate limit exceeded — set GITHUB_TOKEN env var for higher limits"
                        .into(),
                ));
            }
        }
        let body: SearchResponse = response.error_for_status()?.json().await?;

        Ok(body
            .items
            .into_iter()
            .filter(|r| r.description.as_ref().is_some_and(|d| !d.is_empty()))
            .map(|r| Match {
                name: r.full_name,
                source: Source::GitHub,
                url: r.html_url,
                description: r.description.unwrap_or_default(),
                popularity: r.stargazers_count,
                similarity: 0.0,
                last_updated: r.pushed_at.as_deref().and_then(freshness::from_rfc3339),
            })
            .collect())
    }
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    items: Vec<Repo>,
}

#[derive(Debug, Deserialize)]
struct Repo {
    full_name: String,
    #[serde(default)]
    description: Option<String>,
    html_url: String,
    #[serde(default)]
    stargazers_count: Option<u64>,
    /// Last push to any branch. Preferred over `updated_at`, which also moves
    /// on metadata-only events like a star or a description edit.
    #[serde(default, deserialize_with = "crate::freshness::lenient")]
    pushed_at: Option<String>,
}

/// The keywords without repeats, in their original order.
fn unique(keywords: &[String]) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();
    for k in keywords {
        if !unique.contains(k) {
            unique.push(k.clone());
        }
    }
    unique
}

/// Repos containing all of the longest keywords, in any field. Longest and not
/// rarest: READMEs are searched too, and measured live the two picks find
/// different repos, so this one complements the any-term search.
fn all_terms_query(unique: &[String]) -> String {
    let mut terms: Vec<&str> = unique.iter().map(String::as_str).collect();
    terms.sort_by_key(|t| std::cmp::Reverse(t.len()));
    terms.truncate(ALL_TERM_KEYWORDS);
    terms.sort_by_key(|t| unique.iter().position(|k| k == t));
    format!("{} in:name,description,topics,readme", terms.join(" "))
}

/// The all-terms search favours repos with huge READMEs and misses short
/// on-topic ones. This matches any of the rarest keywords against the name and
/// description instead. Callers can append further `in:` fields and qualifiers.
fn any_term_query(unique: &[String]) -> Option<String> {
    let terms = super::narrowed(unique, ANY_TERM_KEYWORDS).replace(' ', " OR ");
    (!terms.is_empty()).then(|| format!("{terms} in:name,description"))
}

#[async_trait::async_trait]
impl SourceAdapter for GitHub {
    fn id(&self) -> Source {
        Source::GitHub
    }

    /// An authenticated search can return the token's private repos, which
    /// must not be written to disk or served to a run without that token. A
    /// partial result must not be served for the cache's whole lifetime.
    fn cacheable(&self) -> bool {
        self.token.is_none() && !self.partial.load(Ordering::Relaxed)
    }

    async fn search(&self, query: &Query) -> Result<Vec<Match>> {
        let keywords = unique(&query.keywords);
        let all_terms = all_terms_query(&keywords);
        let Some(any_term) = any_term_query(&keywords) else {
            return self.search_repositories(&all_terms).await;
        };
        // Older repos fill both lists above, so a tool from the last year
        // rarely makes either.
        let since = (freshness::now() - time::Duration::days(RECENT_DAYS)).date();
        let recent = format!("{any_term},topics created:>{since}");

        let (all, any, recent) = tokio::join!(
            self.search_repositories(&all_terms),
            self.search_repositories(&any_term),
            self.search_repositories(&recent),
        );
        let mut found = Vec::new();
        let mut failed = Vec::new();
        for list in [all, any, recent] {
            match list {
                Ok(matches) => found.push(matches),
                Err(e) => failed.push(e),
            }
        }
        if found.is_empty() {
            return Err(failed.swap_remove(0));
        }
        if !failed.is_empty() {
            self.partial.store(true, Ordering::Relaxed);
        }
        Ok(super::dedup(found.into_iter().flatten().collect()))
    }
}
