//! On-disk cache of per-source search results.
//!
//! One JSON file per (source, query), fresh for [`DEFAULT_TTL`] by file mtime.
//! The directory is versioned by crate version, so an upgrade (which may change
//! what an adapter returns) never serves an older adapter's results. Every IO
//! or parse error is a miss: the cache can only skip a request, never fail one.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::model::{Match, Query, Source};

/// How long a cached source result stays fresh.
pub const DEFAULT_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// A directory of cached per-source results.
#[derive(Debug, Clone)]
pub struct ResultCache {
    dir: PathBuf,
    ttl: Duration,
}

/// The file stores the query it answers, so a filename hash collision reads
/// as a miss instead of serving another query's results.
#[derive(Serialize, Deserialize)]
struct Entry {
    idea: String,
    keywords: Vec<String>,
    matches: Vec<Match>,
}

impl ResultCache {
    pub fn new(dir: PathBuf, ttl: Duration) -> Self {
        Self { dir, ttl }
    }

    /// `<user cache dir>/patent/results/<crate version>`, or `None` when the
    /// platform has no cache directory.
    pub fn default_location() -> Option<Self> {
        dirs::cache_dir().map(|d| {
            Self::new(
                d.join("patent")
                    .join("results")
                    .join(env!("CARGO_PKG_VERSION")),
                DEFAULT_TTL,
            )
        })
    }

    fn path(&self, source: Source, query: &Query) -> PathBuf {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        query.idea.hash(&mut h);
        query.keywords.hash(&mut h);
        self.dir
            .join(format!("{}-{:016x}.json", source.kebab_name(), h.finish()))
    }

    /// The cached result for `source` and `query`, if one is fresh.
    pub fn get(&self, source: Source, query: &Query) -> Option<Vec<Match>> {
        let path = self.path(source, query);
        let age = std::fs::metadata(&path)
            .ok()?
            .modified()
            .ok()?
            .elapsed()
            .ok()?;
        if age > self.ttl {
            return None;
        }
        let entry: Entry = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
        (entry.idea == query.idea && entry.keywords == query.keywords).then_some(entry.matches)
    }

    /// Store `matches` for `source` and `query`. Best-effort: a write failure
    /// only means the next run searches again.
    pub fn put(&self, source: Source, query: &Query, matches: &[Match]) {
        let _ = self.try_put(source, query, matches);
    }

    fn try_put(&self, source: Source, query: &Query, matches: &[Match]) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let path = self.path(source, query);
        let entry = Entry {
            idea: query.idea.clone(),
            keywords: query.keywords.clone(),
            matches: matches.to_vec(),
        };
        let json = serde_json::to_vec(&entry).map_err(std::io::Error::other)?;
        // Write then rename, so a concurrent reader never sees a partial file.
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache(name: &str, ttl: Duration) -> ResultCache {
        let dir =
            std::env::temp_dir().join(format!("patent-cache-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        ResultCache::new(dir, ttl)
    }

    fn query(idea: &str) -> Query {
        Query {
            idea: idea.to_string(),
            keywords: idea.split_whitespace().map(String::from).collect(),
        }
    }

    fn m(name: &str) -> Match {
        Match {
            name: name.to_string(),
            source: Source::CratesIo,
            url: format!("https://crates.io/crates/{name}"),
            description: "a crate".to_string(),
            popularity: Some(7),
            similarity: 0.0,
            last_updated: Some("2026-05-15T06:13:41Z".to_string()),
        }
    }

    #[test]
    fn round_trips_a_result() {
        let c = temp_cache("round-trip", DEFAULT_TTL);
        let q = query("port killer cli tool");
        c.put(Source::CratesIo, &q, &[m("a"), m("b")]);
        assert_eq!(c.get(Source::CratesIo, &q), Some(vec![m("a"), m("b")]));
    }

    #[test]
    fn misses_for_another_query_or_source() {
        let c = temp_cache("other-key", DEFAULT_TTL);
        let q = query("port killer cli tool");
        c.put(Source::CratesIo, &q, &[m("a")]);
        assert_eq!(
            c.get(Source::CratesIo, &query("json schema linter tool")),
            None
        );
        assert_eq!(c.get(Source::Npm, &q), None);
    }

    #[test]
    fn misses_once_expired() {
        let c = temp_cache("expired", Duration::ZERO);
        let q = query("port killer cli tool");
        c.put(Source::CratesIo, &q, &[m("a")]);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(c.get(Source::CratesIo, &q), None);
    }

    #[test]
    fn misses_on_a_corrupt_file() {
        let c = temp_cache("corrupt", DEFAULT_TTL);
        let q = query("port killer cli tool");
        c.put(Source::CratesIo, &q, &[m("a")]);
        std::fs::write(c.path(Source::CratesIo, &q), b"{not json").unwrap();
        assert_eq!(c.get(Source::CratesIo, &q), None);
    }

    #[test]
    fn misses_when_the_stored_query_differs() {
        let c = temp_cache("collision", DEFAULT_TTL);
        let q = query("port killer cli tool");
        let other = query("json schema linter tool");
        c.put(Source::CratesIo, &other, &[m("a")]);
        // Simulate a hash collision: `other`'s entry sitting at `q`'s path.
        std::fs::rename(
            c.path(Source::CratesIo, &other),
            c.path(Source::CratesIo, &q),
        )
        .unwrap();
        assert_eq!(c.get(Source::CratesIo, &q), None);
    }
}
