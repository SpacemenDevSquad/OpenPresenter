//! Finding the newest release of the web remote on GitHub.

use super::WebRemoteError;
use serde::Deserialize;
use std::time::Duration;

/// The list of releases, newest first.
const RELEASES_URL: &str =
    "https://api.github.com/repos/SpacemenDevSquad/OpenPresenter-Remote-Web/releases?per_page=30";
/// The zip each release carries: the contents of the remote's build.
const ZIP_NAME: &str = "openpresenter-remote-web.zip";
/// The list is a few kilobytes; anything far bigger is refused.
const MAX_LIST_BYTES: u64 = 4 * 1024 * 1024;
/// The zip is about 300 KB; anything far bigger is refused.
pub(crate) const MAX_ZIP_BYTES: u64 = 64 * 1024 * 1024;

/// A release of the web remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Its version, like `0.2.0` or `0.3.0-beta.1` (the tag without "v").
    pub version: String,
    /// Where its zip is (https).
    pub zip_url: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Asks GitHub for the newest release with the web remote's zip; a
/// pre-release counts only with `pre_releases`. Blocking.
pub fn latest_release(pre_releases: bool) -> Result<Release, WebRemoteError> {
    let list = agent()
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(network)?
        .body_mut()
        .with_config()
        .limit(MAX_LIST_BYTES)
        .read_to_vec()
        .map_err(network)?;
    newest(&list, pre_releases)
}

/// The newest release in GitHub's list (`json`, newest first) that has the
/// zip, leaving out drafts, and pre-releases unless `pre_releases`.
pub(crate) fn newest(json: &[u8], pre_releases: bool) -> Result<Release, WebRemoteError> {
    let releases: Vec<GitHubRelease> = serde_json::from_slice(json)
        .map_err(|error| WebRemoteError::Network(format!("unexpected answer: {error}")))?;
    releases
        .into_iter()
        .filter(|release| !release.draft && (pre_releases || !release.prerelease))
        .find_map(|release| {
            let zip = release
                .assets
                .into_iter()
                .find(|asset| asset.name == ZIP_NAME)?;
            zip.browser_download_url
                .starts_with("https://")
                .then(|| Release {
                    version: release.tag_name.trim_start_matches('v').to_owned(),
                    zip_url: zip.browser_download_url,
                })
        })
        .ok_or(WebRemoteError::NoRelease)
}

/// Downloads a release's zip into memory. Blocking.
pub(crate) fn download(release: &Release) -> Result<Vec<u8>, WebRemoteError> {
    agent()
        .get(&release.zip_url)
        .call()
        .map_err(network)?
        .body_mut()
        .with_config()
        .limit(MAX_ZIP_BYTES)
        .read_to_vec()
        .map_err(network)
}

/// An HTTPS client that trusts what this computer trusts (so it also works
/// behind a church's filtering proxy) and says only that it is
/// OpenPresenter.
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("OpenPresenter")
        .https_only(true)
        .build()
        .into()
}

fn network(error: ureq::Error) -> WebRemoteError {
    WebRemoteError::Network(error.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/web_remote/releases.rs"]
mod tests;
