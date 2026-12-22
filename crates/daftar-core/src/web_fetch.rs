//! A web page fetched and clipped into a new note: the page and its
//! pictures come over HTTP with `ureq` (rustls, so no system TLS library on
//! any OS), and `WebClip` makes the note. Behind the `web` feature, for the
//! command line's `clip` and the app's Clip Web Page.

use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ureq::ResponseExt;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::{Day, WebClip};

/// The most a page, or a picture, may weigh.
const PAGE_LIMIT: u64 = 20 * 1024 * 1024;
const PICTURE_LIMIT: u64 = 30 * 1024 * 1024;

/// What a clip wrote: the note's vault path, and the pictures kept as links
/// with why.
pub struct Clip {
    pub path: String,
    pub skipped: Vec<(String, String)>,
}

/// Whether [address] is this computer's or its local network's: a
/// loopback, private, link-local, shared (100.64.0.0/10, a VPN's too) or
/// unspecified one, in IPv4, IPv6 or IPv4 written as IPv6.
fn is_local(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || first == 0 || (first == 100 && second & 0xc0 == 64)
        }
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(
            || ip.is_loopback() || ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local(),
            |ip| is_local(IpAddr::V4(ip)),
        ),
    }
}

/// Looks up the hosts of a clip. The person chose the page's address, and
/// the page chooses its pictures': one at a local address would be a
/// request to a router or a camera, and its answer a file in the vault. So
/// a picture there is refused, unless the page is on the local network
/// itself. It is judged at the look-up, so a redirect and a name that
/// answers a local address are too. Behind a proxy the proxy looks the
/// names up, and what it reaches is its own to say.
#[derive(Debug, Clone)]
struct Hosts {
    is_local: fn(IpAddr) -> bool,
    /// Whether the page came from a local address: its last look-up's, after redirects.
    page_is_local: Arc<AtomicBool>,
    /// Whether the look-ups are the pictures', not the page's.
    pictures: bool,
}

impl Resolver for Hosts {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = DefaultResolver::default().resolve(uri, config, timeout)?;
        if config.proxy().is_some_and(|proxy| proxy.uri() == uri) {
            return Ok(found);
        }
        if !self.pictures {
            self.page_is_local.store(found.iter().all(|at| (self.is_local)(at.ip())), Ordering::Relaxed);
        } else if !self.page_is_local.load(Ordering::Relaxed) && found.iter().any(|at| (self.is_local)(at.ip())) {
            return Err(ureq::Error::Other("the page is not on the local network, and this address is".into()));
        }
        Ok(found)
    }
}

/// Fetches [url] and writes it as a new note in [folder], named after the
/// page or [title]. [agent] names the program to the server.
pub fn clip(root: &Path, url: &str, folder: &str, title: Option<&str>, agent: &str) -> Result<Clip, String> {
    clip_with(root, url, folder, title, agent, is_local)
}

/// `clip`, with what a local address is: a test has only this computer's.
fn clip_with(root: &Path, url: &str, folder: &str, title: Option<&str>, agent: &str, is_local: fn(IpAddr) -> bool) -> Result<Clip, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(format!("{url} is not a web address (http:// or https://)"));
    }
    let config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_mins(1))).user_agent(agent).build();
    let hosts = Hosts { is_local, page_is_local: Arc::default(), pictures: false };
    let page = ureq::Agent::with_parts(config.clone(), DefaultConnector::default(), hosts.clone());
    // An agent of its own, so no connection of the page's is used again without a look-up.
    let pictures = ureq::Agent::with_parts(config, DefaultConnector::default(), Hosts { pictures: true, ..hosts });
    let (bytes, media, at) = fetch(&page, url, PAGE_LIMIT)?;
    if let Some(media) = &media {
        let kind = media.split(';').next().unwrap_or("").trim().to_lowercase();
        if !kind.is_empty() && kind != "text/html" && kind != "application/xhtml+xml" {
            return Err(format!("{url} is not a web page ({kind})"));
        }
    }
    let html = String::from_utf8_lossy(&bytes);
    // Addresses on the page are read against where the redirects ended; the
    // note keeps the address given.
    let mut clipping = WebClip::extract(&html, &at);
    if let Some(title) = title.map(str::trim).filter(|t| !t.is_empty()) {
        clipping.title = title.to_string();
    }
    let picture = |address: &str| fetch(&pictures, address, PICTURE_LIMIT).map(|(bytes, media, _)| (bytes, media));
    let saved = WebClip::save_clipping(root, url, clipping, folder, Day::today(), picture)?;
    Ok(Clip { path: saved.path, skipped: saved.skipped })
}

/// The body of [url], its media type, and the address it came from after redirects.
fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<(Vec<u8>, Option<String>, String), String> {
    let mut response = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let media = response.headers().get("content-type").and_then(|v| v.to_str().ok()).map(String::from);
    let at = response.get_uri().to_string();
    let bytes = response.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("{url}: {e}"))?;
    Ok((bytes, media, at))
}

/// What a web address answers: a status, or why nothing answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Status(u16),
    Unreachable(String),
}

fn probe_agent(agent: &str) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .timeout_connect(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .user_agent(agent)
        .build()
        .into()
}

/// [ask] on each of [items], [threads] at a time: the time goes in waiting.
fn each<T: Sync, R: Send>(items: &[T], threads: usize, ask: impl Fn(&T) -> R + Sync + Send) -> Vec<R> {
    use rayon::prelude::*;
    match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(pool) => pool.install(|| items.par_iter().map(&ask).collect()),
        Err(_) => items.iter().map(ask).collect(),
    }
}

/// What each of [urls] answers: a HEAD, and a GET when the HEAD's answer is
/// not a yes, as many servers will not say to a HEAD what they say to a
/// GET. The bodies are not read.
pub fn answers(urls: &[String], agent: &str) -> Vec<Answer> {
    let agent = probe_agent(agent);
    each(urls, 32, |url| match agent.head(url).call() {
        Ok(response) if response.status().as_u16() < 400 => Answer::Status(response.status().as_u16()),
        Ok(_) => match agent.get(url).call() {
            Ok(response) => Answer::Status(response.status().as_u16()),
            Err(error) => Answer::Unreachable(error.to_string()),
        },
        Err(error) => Answer::Unreachable(error.to_string()),
    })
}

/// What GitHub's API says of each `owner/repo` in [repos] to [token]: 404
/// when it is not there or [token] cannot see it, 200 for a public one, 403
/// for a private one [token] can see.
pub fn github_repos(repos: &[String], token: &str, agent: &str) -> Vec<Answer> {
    let agent = probe_agent(agent);
    each(repos, 32, |repo| {
        let call = agent
            .get(&format!("https://api.github.com/repos/{repo}"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .call();
        match call {
            Ok(mut response) if response.status().as_u16() == 200 => {
                let body = response.body_mut().with_config().limit(1024 * 1024).read_to_string().unwrap_or_default();
                let private = serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|v| v["private"].as_bool()).unwrap_or(false);
                Answer::Status(if private { 403 } else { 200 })
            }
            Ok(response) => Answer::Status(response.status().as_u16()),
            Err(error) => Answer::Unreachable(error.to_string()),
        }
    })
}

/// The Wayback Machine's copy of each of [urls] closest to now, over https,
/// or `None` when it has none. Two at a time, and a 429 waits as long as
/// it asks (`Retry-After`, else a few seconds, longer each time) and asks
/// again: archive.org turns a crowd away.
pub fn archived(urls: &[String], agent: &str) -> Vec<Option<String>> {
    let agent = probe_agent(agent);
    each(urls, 2, |url| {
        for attempt in 1..=5 {
            let mut response = agent.get("https://archive.org/wayback/available").query("url", url).call().ok()?;
            match response.status().as_u16() {
                200 => {
                    let body = response.body_mut().with_config().limit(1024 * 1024).read_to_string().ok()?;
                    return snapshot(&body);
                }
                429 | 503 => {
                    let asked = response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse::<u64>().ok());
                    std::thread::sleep(Duration::from_secs(asked.unwrap_or(5 * attempt).min(60)));
                }
                _ => return None,
            }
        }
        None
    })
}

/// The snapshot in an answer of archive.org's availability API, over https.
fn snapshot(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let closest = &value["archived_snapshots"]["closest"];
    if closest["available"].as_bool() != Some(true) || closest["status"].as_str().is_some_and(|s| s != "200") {
        return None;
    }
    let url = closest["url"].as_str()?;
    Some(url.strip_prefix("http://").map_or_else(|| url.to_string(), |rest| format!("https://{rest}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers each request on 127.0.0.1 with [answer] of its path, until the
    /// test ends; the port.
    fn serve(answer: impl Fn(&str, u16) -> String + Send + 'static) -> u16 {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
                let head: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
                let path = head.first().and_then(|line| line.split(' ').nth(1)).unwrap_or("/").to_string();
                let _ = stream.write_all(answer(&path, port).as_bytes());
            }
        });
        port
    }

    fn ok(media: &str, body: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    /// A page with a picture beside it, one on another host and one that
    /// redirects there.
    fn site() -> u16 {
        serve(|path, port| match path {
            "/page" => ok(
                "text/html",
                &format!(
                    "<html><head><title>Kites</title></head><body><article><p>A kite <img src=\"/a.png\"> \
                     <img src=\"http://[::1]:{port}/b.png\"> <img src=\"/away.png\"></p></article></body></html>"
                ),
            ),
            "/away.png" => {
                format!("HTTP/1.1 302 Found\r\nLocation: http://[::1]:{port}/c.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            }
            _ => ok("image/png", "png"),
        })
    }

    #[test]
    fn a_page_reaches_no_picture_of_the_local_network() {
        let root = tempfile::tempdir().unwrap();
        let port = site();
        let url = format!("http://127.0.0.1:{port}/page");
        // Here 127.0.0.1 is the web, and ::1 is the local network.
        let clip = clip_with(root.path(), &url, "", None, "test", |ip| ip.is_ipv6()).unwrap();
        let skipped: Vec<&str> = clip.skipped.iter().map(|(address, _)| address.as_str()).collect();
        assert_eq!(skipped, [format!("http://[::1]:{port}/b.png"), format!("http://127.0.0.1:{port}/away.png")]);
        assert!(clip.skipped.iter().all(|(_, why)| why.contains("local network")), "{:?}", clip.skipped);
        assert!(root.path().join("Kites.png").exists());
    }

    #[test]
    fn a_page_of_the_local_network_gets_its_pictures() {
        let root = tempfile::tempdir().unwrap();
        let clip = clip(root.path(), &format!("http://127.0.0.1:{}/page", site()), "", None, "test").unwrap();
        assert!(clip.skipped.iter().all(|(_, why)| !why.contains("local network")), "{:?}", clip.skipped);
        assert!(root.path().join("Kites.png").exists());
    }

    #[test]
    fn a_local_address_is_known() {
        for local in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.100.1.1",
            "0.0.0.0",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(is_local(local.parse().unwrap()), "{local}");
        }
        for public in ["1.1.1.1", "100.128.0.1", "172.32.0.1", "2606:4700::1111", "::ffff:1.1.1.1"] {
            assert!(!is_local(public.parse().unwrap()), "{public}");
        }
    }

    #[test]
    fn a_snapshot_is_read_from_the_wayback_machines_answer() {
        let found = r#"{"url":"x.io/p","archived_snapshots":{"closest":{"status":"200","available":true,"url":"http://web.archive.org/web/20200101000000/https://x.io/p","timestamp":"20200101000000"}}}"#;
        assert_eq!(snapshot(found).as_deref(), Some("https://web.archive.org/web/20200101000000/https://x.io/p"));
        assert_eq!(snapshot(r#"{"url":"x.io/p","archived_snapshots":{}}"#), None);
        let missing = r#"{"archived_snapshots":{"closest":{"status":"404","available":true,"url":"http://web.archive.org/web/1/x"}}}"#;
        assert_eq!(snapshot(missing), None);
    }
}
