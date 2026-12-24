//! Update of the program from the releases of a public GitHub repository (`docs/updater.md`):
//! search, download with checksum and signature check, swap of the program file.
//! Repository, app name, version and public key come from the caller.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod swap;
#[cfg(test)]
mod tests;

use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig};

pub use swap::{Environment, cleanup, install, target};

const MAX_DOWNLOAD: u64 = 400 << 20;
const MAX_ANSWER: u64 = 1 << 20;
const MAX_SIGNATURE: u64 = 4 << 10;
/// A server that sends nothing for this long ends the download; a slow line only has to keep going.
const STALLED: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("update: {0}")]
    Http(String),
    #[error("unreadable release: {0}")]
    Format(String),
    #[error("the release has no {0}")]
    NoFile(String),
    #[error("the download of {0} is damaged")]
    Checksum(String),
    #[error("the signature of {0} is not valid")]
    Signature(String),
    #[error("cannot install: {0}")]
    Io(String),
    #[error("this program does not update itself: it is a development build")]
    DevelopmentBuild,
    #[error("this program does not update itself: the package manager does that")]
    SystemInstall,
    #[error("this program does not update itself: it does not run from an AppImage")]
    NotAnAppImage,
    #[error("this program does not update itself: only the window does")]
    NotTheWindow,
    #[error("no permission to write in {}", .0.display())]
    ReadOnly(PathBuf),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Where the releases are. Plain HTTP is accepted only when these name this computer (tests).
#[derive(Debug, Clone)]
pub struct Source {
    /// `owner/name`
    pub repo: String,
    /// `https://api.github.com`
    pub api: String,
    /// `https://github.com`
    pub web: String,
}

impl Source {
    pub fn github(repo: &str) -> Source {
        Source { repo: repo.into(), api: "https://api.github.com".into(), web: "https://github.com".into() }
    }
}

#[derive(Debug, Clone)]
pub struct Updater {
    pub source: Source,
    /// The name as in the release files: `<app>-linux-x86_64.AppImage`.
    pub app: String,
    /// The running version, `26.52.1` or `26.52.01`.
    pub version: String,
    /// The text of `minisign.pub`.
    pub public_key: String,
}

/// A release newer than the running program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The tag, `26.52.02`.
    pub version: String,
    /// Markdown.
    pub notes: String,
    /// The page for an update by hand.
    pub page: String,
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// The release file of `app` for this computer.
fn file_name(app: &str) -> Result<String> {
    let suffix = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86_64.AppImage",
        ("windows", "x86_64") => "windows-x86_64.exe",
        ("macos", "aarch64") => "macos-aarch64",
        (os, arch) => return Err(Error::NoFile(format!("build for {os} {arch}"))),
    };
    Ok(format!("{app}-{suffix}"))
}

/// Three numbers, so `26.52.01` equals `26.52.1`.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
    let out = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(out)
}

/// A tag is exactly `NN.NN.NN`: it goes into addresses and into the signed comment.
fn is_tag(tag: &str) -> bool {
    tag.len() == 8 && tag.split('.').count() == 3 && tag.split('.').all(|p| p.len() == 2) && numbers(tag).is_some()
}

fn is_local(uri: &Uri) -> bool {
    uri.scheme_str() == Some("http") && matches!(uri.host(), Some("127.0.0.1" | "localhost"))
}

fn parse_uri(url: &str) -> Result<Uri> {
    url.parse().map_err(|_| Error::Http(format!("not an address: {url}")))
}

impl Updater {
    /// The newest release, when it is newer than the running program. No release at all is `None`.
    pub fn check(&self) -> Result<Option<Release>> {
        let url = format!("{}/repos/{}/releases/latest", self.source.api, self.source.repo);
        let uri = parse_uri(&url)?;
        if !(uri.scheme_str() == Some("https") || is_local(&uri)) {
            return Err(Error::Http(format!("refusing {url}")));
        }
        let response = self.get(&url, Duration::from_secs(30))?;
        match response.status().as_u16() {
            404 => return Ok(None),
            200 => {}
            status => return Err(Error::Http(format!("HTTP {status} for {url}"))),
        }
        let body = read(response, MAX_ANSWER, &url, &mut |_| {})?;
        let release: ApiRelease = serde_json::from_slice(&body).map_err(|e| Error::Format(e.to_string()))?;

        let tag = release.tag_name;
        if !is_tag(&tag) {
            return Err(Error::Format(format!("the tag {tag:?} is no version")));
        }
        let running =
            numbers(&self.version).ok_or_else(|| Error::Format(format!("running version {}", self.version)))?;
        if numbers(&tag).is_none_or(|new| new <= running) {
            return Ok(None);
        }

        let name = file_name(&self.app)?;
        let asset =
            |name: &str| release.assets.iter().find(|a| a.name == name).ok_or_else(|| Error::NoFile(name.to_string()));
        let file = asset(&name)?;
        let signature = asset(&format!("{name}.minisig"))?;
        for a in [file, signature] {
            // The download builds the address itself; a release that names another one is not ours.
            if a.browser_download_url != self.download_url(&tag, &a.name) {
                return Err(Error::Format(format!("foreign address for {}", a.name)));
            }
        }
        let sha256 = file
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| Error::Format(format!("no checksum for {name}")))?
            .to_ascii_lowercase();
        if file.size > MAX_DOWNLOAD {
            return Err(Error::Format(format!("{name} is too large")));
        }
        Ok(Some(Release {
            page: format!("{}/{}/releases/tag/{tag}", self.source.web, self.source.repo),
            notes: release.body.unwrap_or_default(),
            size: file.size,
            sha256,
            version: tag,
        }))
    }

    /// The program file of `release`, only when checksum and signature fit.
    /// `progress` gets the bytes loaded and the size GitHub names.
    pub fn download(&self, release: &Release, progress: &mut dyn FnMut(u64, u64)) -> Result<Vec<u8>> {
        let name = file_name(&self.app)?;
        let url = self.download_url(&release.version, &name);
        let data = self.fetch(&url, MAX_DOWNLOAD, Duration::from_secs(3 * 3600), &mut |n| progress(n, release.size))?;
        let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if sum != release.sha256 {
            return Err(Error::Checksum(name));
        }

        let signature = self.fetch(&format!("{url}.minisig"), MAX_SIGNATURE, Duration::from_secs(30), &mut |_| {})?;
        let invalid = || Error::Signature(name.clone());
        let key = PublicKey::decode(&self.public_key).map_err(|_| invalid())?;
        let signature = std::str::from_utf8(&signature).ok().and_then(|s| Signature::decode(s).ok());
        let signature = signature.ok_or_else(invalid)?;
        key.verify(&data, &signature, false).map_err(|_| invalid())?;
        // The comment is signed too: it keeps an old file from passing as a new one.
        if signature.trusted_comment() != format!("file:{name} version:{}", release.version) {
            return Err(invalid());
        }
        Ok(data)
    }

    fn download_url(&self, tag: &str, name: &str) -> String {
        format!("{}/{}/releases/download/{tag}/{name}", self.source.web, self.source.repo)
    }

    /// A release file: its address answers itself or redirects once to GitHub's file server.
    fn fetch(&self, url: &str, limit: u64, timeout: Duration, loaded: &mut dyn FnMut(u64)) -> Result<Vec<u8>> {
        let local = is_local(&parse_uri(&self.source.web)?);
        let first = parse_uri(url)?;
        if !(first.scheme_str() == Some("https") || (local && is_local(&first))) {
            return Err(Error::Http(format!("refusing {url}")));
        }
        let mut response = self.get(url, timeout)?;
        if response.status().is_redirection() {
            let to = response.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            let uri = parse_uri(&to)?;
            let github =
                uri.scheme_str() == Some("https") && uri.host().is_some_and(|h| h.ends_with(".githubusercontent.com"));
            if !(github || (local && is_local(&uri))) {
                return Err(Error::Http(format!("refusing the redirect to {:?}", uri.host())));
            }
            response = self.get(&to, timeout)?;
        }
        if response.status().as_u16() != 200 {
            return Err(Error::Http(format!("HTTP {} for {url}", response.status())));
        }
        read(response, limit, url, loaded)
    }

    /// One request, without credentials and without following anything.
    fn get(&self, url: &str, timeout: Duration) -> Result<ureq::http::Response<ureq::Body>> {
        // ring by D18; rustls deprecates it for its lack of post-quantum key exchange.
        #[allow(deprecated)]
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(STALLED))
            .timeout_global(Some(timeout))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(format!("{}/{}", self.app, self.version))
            .build()
            .into();
        agent.get(url).call().map_err(|e| Error::Http(e.to_string()))
    }
}

/// The body in pieces, at most `limit` bytes.
fn read(
    response: ureq::http::Response<ureq::Body>,
    limit: u64,
    url: &str,
    loaded: &mut dyn FnMut(u64),
) -> Result<Vec<u8>> {
    let mut reader = response.into_body().into_reader().take(limit.saturating_add(1));
    let mut out = Vec::new();
    let mut piece = vec![0; 64 << 10];
    loop {
        let n = reader.read(&mut piece).map_err(|e| Error::Http(e.to_string()))?;
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(piece.get(..n).unwrap_or_default());
        if out.len() as u64 > limit {
            return Err(Error::Http(format!("{url} is larger than {limit} bytes")));
        }
        loaded(out.len() as u64);
    }
}
