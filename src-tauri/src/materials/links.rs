use super::{MaterialError, MAX_URL_LEN};

/// A link is accepted only if it is a well-formed http(s) URL with a host and no spaces or control
/// characters. Returns the trimmed text the user typed.
pub fn validate_url(raw: &str) -> Result<String, MaterialError> {
    let s = raw.trim();
    if s.is_empty() || s.len() > MAX_URL_LEN || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(MaterialError::InvalidUrl);
    }
    // "https:example.com" parses, but is not what the user means — require the full scheme prefix
    let lower = s.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(MaterialError::InvalidUrl);
    }
    // "http:///x" is normalised by the parser to http://x/ — but it is a typo, not a link
    let after_scheme = s.split_once("://").map_or("", |(_, rest)| rest);
    if after_scheme.is_empty() || after_scheme.starts_with(['/', '?', '#']) {
        return Err(MaterialError::InvalidUrl);
    }
    let url = url::Url::parse(s).map_err(|_| MaterialError::InvalidUrl)?;
    let ok = matches!(url.scheme(), "http" | "https") && url.host_str().is_some_and(|h| !h.is_empty());
    if !ok {
        return Err(MaterialError::InvalidUrl);
    }
    Ok(s.to_string())
}

/// Title to suggest for a link: its host without «www.».
pub fn default_title(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_else(|| url.to_string())
}
