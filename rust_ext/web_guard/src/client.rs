//! An HTTP client that only connects to addresses `address` allows.

use std::io::Read;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, USER_AGENT};
use reqwest::{redirect, Method};

use crate::address::{check_url, is_public};

/// Resolves host names and refuses any that point at a non-public address.
/// The connection uses exactly the addresses checked here, so a DNS answer
/// that changes between check and connect (DNS rebinding) has no effect.
struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_string();
            let lookup = host.clone();
            let addrs: Vec<SocketAddr> = tokio::task::spawn_blocking(move || {
                (lookup.as_str(), 0).to_socket_addrs().map(Iterator::collect)
            })
            .await??;
            if let Some(bad) = addrs.iter().find(|a| !is_public(a.ip())) {
                return Err(format!("{host} resolves to non-public address {}", bad.ip()).into());
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout_secs: u64,
    pub max_bytes: u64,
    pub allow_private: bool,
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub enum Error {
    /// The request is not allowed or malformed.
    Rejected(String),
    /// The request was attempted and failed.
    Failed(String),
}

fn describe(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message = format!("{message}: {cause}");
        source = cause.source();
    }
    message
}

pub fn send(request: Request) -> Result<Response, Error> {
    let url = check_url(&request.url, request.allow_private).map_err(Error::Rejected)?;
    let method = Method::from_bytes(request.method.to_uppercase().as_bytes())
        .map_err(|e| Error::Rejected(format!("invalid method: {e}")))?;

    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("nova-agent"));
    for (name, value) in &request.headers {
        let name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|e| Error::Rejected(format!("invalid header name: {e}")))?;
        let value = HeaderValue::from_str(value)
            .map_err(|e| Error::Rejected(format!("invalid header value: {e}")))?;
        headers.insert(name, value);
    }

    let mut builder = Client::builder()
        // Redirects are returned to the caller, so every hop is a new checked call.
        .redirect(redirect::Policy::none())
        // A proxy would resolve names itself and bypass the address check.
        .no_proxy()
        .timeout(Duration::from_secs(request.timeout_secs));
    if !request.allow_private {
        builder = builder.dns_resolver(Arc::new(PublicResolver));
    }
    let client = builder.build().map_err(|e| Error::Failed(describe(&e)))?;

    let mut outgoing = client.request(method, url).headers(headers);
    if let Some(body) = request.body {
        outgoing = outgoing.body(body);
    }
    let response = outgoing.send().map_err(|e| Error::Failed(describe(&e)))?;

    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let mut body = Vec::new();
    response
        .take(request.max_bytes)
        .read_to_end(&mut body)
        .map_err(|e| Error::Failed(describe(&e)))?;

    Ok(Response {
        status,
        headers,
        body,
    })
}
