//! The notes of each version, as written in its release on GitHub.

mod notes;

use crate::application::ports::{NotesError, PublishedNotes};
use crate::domain::{ReleaseNotes, Version};
use serde::Deserialize;
use std::time::Duration;
use ureq::Agent;

const RELEASES: &str = "https://api.github.com/repos/markdomkan/xat/releases?per_page=30";
/// GitHub refuses a request that does not say who asks.
const USER_AGENT: &str = concat!("Xat/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(20);

pub struct GitHubReleases;

impl PublishedNotes for GitHubReleases {
    fn fetch(&self) -> Result<Vec<ReleaseNotes>, NotesError> {
        download()
            .and_then(|json| parse(&json))
            .map_err(|e| NotesError(e.to_string()))
    }
}

fn download() -> anyhow::Result<String> {
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(USER_AGENT)
        .build()
        .into();
    let response = agent
        .get(RELEASES)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    Ok(response.into_body().read_to_string()?)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}

impl Release {
    fn notes(self) -> Option<ReleaseNotes> {
        if self.draft || self.prerelease {
            return None;
        }
        let version = Version::parse(self.tag_name.strip_prefix('v')?)?;
        notes::parse(version, &self.body?)
    }
}

fn parse(json: &str) -> anyhow::Result<Vec<ReleaseNotes>> {
    let releases: Vec<Release> = serde_json::from_str(json)?;
    Ok(releases.into_iter().filter_map(Release::notes).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_published_versions_with_written_notes_count() {
        let release = |tag: &str, body: &str, prerelease: bool| {
            serde_json::json!({
                "tag_name": tag, "body": body, "draft": false, "prerelease": prerelease
            })
        };
        let written = "### Nuevo\n- Algo";
        let json = serde_json::json!([
            release("v0.8.0", written, false),
            release("v0.8.1-beta.1", written, true),
            release("v0.7.0", "## What's Changed\n* a title by @someone", false),
        ]);
        let versions: Vec<_> = parse(&json.to_string())
            .unwrap()
            .iter()
            .map(|notes| notes.version.to_string())
            .collect();
        assert_eq!(versions, ["0.8.0"]);
    }

    #[test]
    #[ignore = "it asks GitHub"]
    fn fetch_real_notes() {
        println!("{:#?}", GitHubReleases.fetch().unwrap());
    }
}
