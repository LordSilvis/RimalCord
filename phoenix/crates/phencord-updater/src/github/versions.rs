//! rimalcord: pick any released version in the updater (upgrade or downgrade), not only the newest.

use std::io::Read;

use anyhow::{bail, Context, Result};

use super::semver::parse_semver;
use super::{
    build_http_agent, fetch_github_api_or_fallback, gh_release_to_info, GhRelease, ReleaseInfo,
    UpdateChannel, RIMALCORD_API,
};

/// Every published RimalCord Phoenix version (tags like `v1.0.23`), newest first.
pub fn list_versions() -> Result<Vec<String>> {
    let agent = build_http_agent();
    let url = format!("{RIMALCORD_API}/releases?per_page=50");
    let Some(resp) = fetch_github_api_or_fallback(&agent, &url, "listing RimalCord versions failed")? else {
        bail!("rimals.wtf did not answer");
    };
    let releases: Vec<GhRelease> = serde_json::from_reader(resp.into_reader().take(4 << 20))
        .context("rimals.wtf sent an unexpected version list")?;
    let mut tags: Vec<String> = releases
        .into_iter()
        .filter(|r| !r.draft && r.tag_name.starts_with('v') && parse_semver(&r.tag_name).is_some())
        .map(|r| r.tag_name)
        .collect();
    tags.sort_by(|a, b| {
        if super::semver::is_newer_semver(a, b) {
            std::cmp::Ordering::Greater
        } else if super::semver::is_newer_semver(b, a) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
    tags.dedup();
    Ok(tags)
}

/// The release of one version, for [`super::download_verified_release_asset`].
pub fn release_for_version(tag: &str) -> Result<ReleaseInfo> {
    if !tag.starts_with('v') || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        bail!("{tag} is not a RimalCord version");
    }
    let agent = build_http_agent();
    let url = format!("{RIMALCORD_API}/releases/tags/{tag}");
    let Some(resp) = fetch_github_api_or_fallback(&agent, &url, "fetching that RimalCord version failed")? else {
        bail!("rimals.wtf did not answer");
    };
    let gh: GhRelease = serde_json::from_reader(resp.into_reader().take(1 << 20))
        .context("rimals.wtf sent an unexpected release")?;
    gh_release_to_info(gh, UpdateChannel::Stable)
}
