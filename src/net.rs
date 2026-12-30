//! How kessler goes out to the network: through curl, always the same way.
//!
//! Many of the addresses it asks come from elsewhere — a podcast's feed, a
//! station directory, a search answer — and are handed to curl as an
//! argument. Two things keep such an address from being more than an
//! address:
//!
//! - Only `http` and `https`, also where a server redirects. curl reads
//!   `file://` too, and a feed naming a picture `file:///…` would otherwise
//!   have a file of this machine read in as if it were that picture.
//! - The address after `--`, so one beginning with a dash is not taken as one
//!   of curl's own options (`-o…` would write the answer wherever it said).
//!
//! Certificates are checked as curl checks them by default; nothing here
//! turns that off.

use std::process::Command;

/// curl, held to `http` and `https`, before and after any redirect. The
/// address is added with [`address`], last.
pub fn curl() -> Command {
    let mut command = Command::new("curl");
    command.args(["--proto", "=http,https", "--proto-redir", "=http,https"]);
    command
}

/// The address, after the end of the options — the last argument.
pub fn address<'a>(command: &'a mut Command, url: &str) -> &'a mut Command {
    command.arg("--").arg(url)
}

/// Names that only mean something at home: this machine itself, the home
/// network's own names, the boxes routers answer to.
const HOME_NAMES: [&str; 10] = ["localhost", "localdomain", "local", "lan", "home", "home.arpa", "internal", "intranet", "fritz.box", "speedport.ip"];

/// Whether an address points into the home network — or could, as far as
/// the address alone tells: this machine itself, a private or link-local
/// number, a name without a dot, a name only a home router answers to.
/// Numbers written in odd forms (a single decimal, hex, octal, too few
/// parts) count as home, as some resolvers read them so. What a public name
/// resolves to is not looked up.
pub fn in_home_network(url: &str) -> bool {
    let Some(host) = host(url) else { return true };
    let mut host = host.to_ascii_lowercase();
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return home_ipv6(inner);
    }
    while host.ends_with('.') {
        host.pop();
    }
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c) || !c.is_ascii()) {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return true;
    }
    if HOME_NAMES.iter().any(|name| host == *name || host.ends_with(&format!(".{name}"))) {
        return true;
    }
    let last = labels[labels.len() - 1];
    if !(last.chars().all(|c| c.is_ascii_hexdigit() || c == 'x') && last.chars().any(|c| c.is_ascii_digit())) {
        return false;
    }
    plain_ipv4(&labels).is_none_or(home_ipv4)
}

/// Whether `url`, named by something read at `origin` — a picture in a
/// feed, an icon on a station's page, an episode's file — may be fetched
/// without anybody asking for it: anywhere on the web, and into the home
/// network only where `origin` is there too. A feed or a page on the web
/// could otherwise have this machine call on the router or another box at
/// home each time it is read.
pub fn reachable_from(origin: &str, url: &str) -> bool {
    !in_home_network(url) || in_home_network(origin)
}

/// The host of an address: between `//` and the path, without who logs in
/// and without the port. `None` where there is no `//`.
fn host(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("//")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if host.starts_with('[') {
        return Some(host.find(']').map_or(host, |at| &host[..=at]));
    }
    Some(host.rsplit_once(':').map_or(host, |(h, _)| h))
}

/// The four bytes of an address written the plain way, `a.b.c.d`, each
/// part without a leading zero.
fn plain_ipv4(labels: &[&str]) -> Option<[u8; 4]> {
    if labels.len() != 4 {
        return None;
    }
    let mut bytes = [0; 4];
    for (byte, part) in bytes.iter_mut().zip(labels) {
        if part.is_empty() || part.len() > 3 || !part.chars().all(|c| c.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *byte = part.parse().ok()?;
    }
    Some(bytes)
}

fn home_ipv4(b: [u8; 4]) -> bool {
    match (b[0], b[1]) {
        (0 | 10 | 127, _) => true,
        (100, 64..=127) => true,
        (169, 254) => true,
        (172, 16..=31) => true,
        (192, 168) => true,
        (198, 18..=19) => true,
        (224.., _) => true,
        _ => b[0] == 192 && b[1] == 0 && (b[2] == 0 || b[2] == 2),
    }
}

fn home_ipv6(host: &str) -> bool {
    let Ok(address) = host.parse::<std::net::Ipv6Addr>() else { return true };
    let b = address.octets();
    let four = || [b[12], b[13], b[14], b[15]];
    if b[..15].iter().all(|&x| x == 0) {
        return true;
    }
    if b[0] == 0xfe && b[1] & 0xc0 == 0x80 {
        return true;
    }
    if b[0] & 0xfe == 0xfc || b[0] == 0xff {
        return true;
    }
    if b[..10].iter().all(|&x| x == 0) && ((b[10] == 0xff && b[11] == 0xff) || (b[10] == 0 && b[11] == 0)) {
        return home_ipv4(four());
    }
    if b[..12] == [0x00, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0] {
        return home_ipv4(four());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &Command) -> Vec<String> {
        command.get_args().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn an_address_is_never_an_option() {
        let mut command = curl();
        address(&mut command, "-o/tmp/somewhere");
        let args = args(&command);
        assert_eq!(&args[args.len() - 2..], ["--", "-o/tmp/somewhere"]);
        assert!(args.windows(2).any(|w| w == ["--proto", "=http,https"]));
        assert!(args.windows(2).any(|w| w == ["--proto-redir", "=http,https"]));
    }

    #[test]
    fn home() {
        for address in [
            "http://localhost/feed",
            "http://LOCALHOST./x",
            "http://app.localhost/x",
            "http://127.0.0.1/x",
            "http://127.0.0.1:8080/x",
            "http://user:pw@192.168.0.1/x",
            "http://10.0.0.1/x",
            "http://172.16.0.1/x",
            "http://172.31.255.255/x",
            "http://192.168.178.1/cgi-bin/x?y=1",
            "http://192.168.178.1?y=1",
            "http://169.254.1.1/x",
            "http://100.64.0.1/x",
            "http://0.0.0.0/x",
            "http://224.0.0.1/x",
            "http://255.255.255.255/x",
            "http://fritz.box/x",
            "http://FRITZ.BOX/x",
            "http://nas.local/x",
            "http://router.lan/x",
            "http://speedport.ip/x",
            "http://box.home.arpa/x",
            "http://router/x",
            "http://router:8000/x",
            "http:///x",
            "http://%31%32%37.0.0.1/x",
            "http://3232235521/x",
            "http://0xc0a80001/x",
            "http://0300.0250.0.1/x",
            "http://192.168.1/x",
            "http://[::1]/x",
            "http://[::1]:8000/x",
            "http://[::]/x",
            "http://[fe80::1]/x",
            "http://[fe80::1%25en0]/x",
            "http://[fd00::1]/x",
            "http://[::ffff:192.168.0.1]/x",
            "http://[64:ff9b::a00:1]/x",
        ] {
            assert!(in_home_network(address), "{address}");
        }
    }

    #[test]
    fn what_a_web_page_names_at_home_is_not_fetched() {
        assert!(reachable_from("https://feeds.example.org/a.xml", "https://cdn.example.org/a.jpg"));
        assert!(!reachable_from("https://feeds.example.org/a.xml", "http://192.168.178.1/a.jpg"));
        assert!(!reachable_from("https://feeds.example.org/a.xml", "http://fritz.box/a.jpg"));
        assert!(reachable_from("http://nas.local/feed.xml", "http://nas.local/a.jpg"));
        assert!(reachable_from("http://192.168.1.4:8000/live", "http://192.168.1.4:8000/logo.png"));
    }

    #[test]
    fn web() {
        for address in [
            "https://feeds.example.org/podcast.xml",
            "http://radio.example.de:8000/stream",
            "https://8.8.8.8/x",
            "http://172.32.0.1/x",
            "http://192.169.0.1/x",
            "http://100.128.0.1/x",
            "https://[2001:4860:4860::8888]/x",
            "http://[::ffff:8.8.8.8]/x",
            "https://xn--mnchen-3ya.de/x",
            "https://1live.de/x",
            "https://local.example.com/x",
            "https://example.cafe/x",
            "https://user@example.org/x",
        ] {
            assert!(!in_home_network(address), "{address}");
        }
    }
}
