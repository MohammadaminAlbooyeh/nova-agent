//! Which URLs and IP addresses an agent-chosen request may reach.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use reqwest::Url;

/// True only for addresses on the public internet.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local() // includes the cloud metadata address
        || ip.is_documentation()
        || ip.is_multicast()
        || a >= 240 // reserved and broadcast
        || (a == 100 && (64..128).contains(&b)) // carrier-grade NAT
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (18..20).contains(&b)))
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let embedded_v4 = || {
        let [.., a, b, c, d] = ip.octets();
        Ipv4Addr::new(a, b, c, d)
    };
    // IPv4-mapped (::ffff:0:0/96) and NAT64 (64:ff9b::/96): judge the IPv4 address.
    if s[..6] == [0, 0, 0, 0, 0, 0xffff] || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(embedded_v4());
    }
    // Otherwise only global unicast, minus tunnelling and documentation ranges.
    (s[0] & 0xe000) == 0x2000
        && !(s[0] == 0x2001 && s[1] < 0x0200) // Teredo and other protocol assignments
        && !(s[0] == 0x2001 && s[1] == 0x0db8)
        && s[0] != 0x2002 // 6to4
        && !(s[0] == 0x3fff && s[1] < 0x1000)
}

/// Check the parts of a URL that are known before DNS resolution.
///
/// Host names are checked again by the resolver; IP literals never reach it,
/// so they are checked here.
pub fn check_url(url: &str, allow_private: bool) -> Result<Url, String> {
    let url = Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https URLs are allowed".into());
    }
    let host = url.host_str().ok_or("URL has no host")?;
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = literal.parse::<IpAddr>() {
        if !allow_private && !is_public(ip) {
            return Err(format!("{ip} is not a public address"));
        }
    }
    Ok(url)
}

/// Whether the host of `url` is one of `allowed` or a subdomain of one.
///
/// The host is taken from the same URL parser the HTTP client uses, so the
/// policy and the request always agree on where a URL points. Port, user info
/// and letter case do not matter. Anything that is not a valid http(s) URL
/// with a host is refused.
pub fn host_allowed(url: &str, allowed: &[String]) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.');
    allowed.iter().any(|entry| {
        let entry = entry.trim().trim_end_matches('.').to_ascii_lowercase();
        !entry.is_empty()
            && (host == entry
                || host
                    .strip_suffix(entry.as_str())
                    .is_some_and(|rest| rest.ends_with('.')))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_urls_are_rejected() {
        for url in [
            "http://127.0.0.1/",
            "http://127.1/",
            "http://2130706433/",
            "http://0x7f000001/",
            "http://0.0.0.0/",
            "http://10.0.0.5/",
            "http://172.16.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://100.100.100.200/",
            "http://[::1]/",
            "http://[::]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[64:ff9b::a9fe:a9fe]/",
            "http://[fd00:ec2::254]/",
            "http://[fe80::1]/",
            "http://[2002:7f00:1::]/",
            "file:///etc/passwd",
            "ftp://example.com/",
            "not a url",
        ] {
            assert!(check_url(url, false).is_err(), "{url}");
        }
    }

    #[test]
    fn public_urls_are_allowed() {
        for url in [
            "https://example.com/a?b=1",
            "http://8.8.8.8/",
            "https://[2606:4700:4700::1111]/",
        ] {
            assert!(check_url(url, false).is_ok(), "{url}");
        }
    }

    #[test]
    fn private_addresses_can_be_opted_into() {
        assert!(check_url("http://127.0.0.1/", true).is_ok());
        assert!(check_url("file:///etc/passwd", true).is_err());
    }

    fn list(domains: &[&str]) -> Vec<String> {
        domains.iter().map(|d| d.to_string()).collect()
    }

    #[test]
    fn host_allowed_matches_domain_and_subdomains() {
        let allowed = list(&["example.com"]);
        for url in [
            "https://example.com/",
            "https://EXAMPLE.com/a",
            "https://example.com:8443/a",
            "https://www.example.com/",
            "https://a.b.example.com/",
            "https://example.com./",
            "http://user:pw@example.com/",
        ] {
            assert!(host_allowed(url, &allowed), "{url}");
        }
    }

    #[test]
    fn host_allowed_rejects_lookalikes() {
        let allowed = list(&["example.com"]);
        for url in [
            "https://evilexample.com/",
            "https://example.com.evil.com/",
            "https://evil.com/?u=example.com",
            "https://evil.com/@example.com",
            "https://example.com@evil.com/",
            "https://evil.com#@example.com",
            "ftp://example.com/",
            "file:///example.com",
            "example.com",
            "",
        ] {
            assert!(!host_allowed(url, &allowed), "{url}");
        }
        assert!(!host_allowed("https://example.com/", &[]));
        assert!(!host_allowed("https://example.com/", &list(&[""])));
    }
}
