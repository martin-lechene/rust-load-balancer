use http::header::{HeaderMap, HeaderName, HeaderValue};

/// Whether this header should be dropped before forwarding to an upstream.
#[must_use]
pub fn header_should_strip(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "host"
            | "connection"
            | "transfer-encoding"
            | "proxy-connection"
            | "te"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "trailer"
    )
}

/// Append client IP to `X-Forwarded-For` if present, else set to `client_ip`.
#[must_use]
pub fn x_forwarded_for_value(headers: &HeaderMap, client_ip: &str) -> HeaderValue {
    let chain = if let Some(existing) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
    {
        format!("{existing}, {client_ip}")
    } else {
        client_ip.to_string()
    };
    HeaderValue::try_from(chain).unwrap_or_else(|_| HeaderValue::from_static("unknown"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xff_appends() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", HeaderValue::from_static("10.0.0.1"));
        let v = x_forwarded_for_value(&h, "192.168.1.2");
        assert_eq!(v.to_str().unwrap(), "10.0.0.1, 192.168.1.2");
    }

    #[test]
    fn xff_new() {
        let h = HeaderMap::new();
        let v = x_forwarded_for_value(&h, "203.0.113.1");
        assert_eq!(v.to_str().unwrap(), "203.0.113.1");
    }
}
