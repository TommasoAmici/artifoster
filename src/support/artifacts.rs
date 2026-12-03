use std::sync::OnceLock;

use laravel::prelude::Dates;
use laravel::time::Timestamp;
use sqids::Sqids;

const SQIDS_ALPHABET: &str = "To2QeszH7ACUil0hBKFDfL1k8O9NVGn3mqXjgutPSRMcr6WyvxaZEYp5Idbw4J";
const SQIDS_MIN_LENGTH: u8 = 6;

fn sqids() -> &'static Sqids {
    static SQIDS: OnceLock<Sqids> = OnceLock::new();

    SQIDS.get_or_init(|| {
        Sqids::builder()
            .alphabet(SQIDS_ALPHABET.chars().collect())
            .min_length(SQIDS_MIN_LENGTH)
            .build()
            .expect("the artifact sqid alphabet is valid")
    })
}

/// A random identifier that cannot be derived from the artifact's sequential id.
pub fn generate_public_id() -> String {
    laravel::str::random(22)
}

pub fn encode_sqid(id: u64) -> String {
    sqids().encode(&[id]).expect("a single number always has a sqid")
}

pub fn decode_sqid(raw: &str) -> Option<u64> {
    let ids = sqids().decode(raw);

    match ids.as_slice() {
        [id] if *id > 0 && sqids().encode(&ids).ok().as_deref() == Some(raw) => Some(*id),
        _ => None,
    }
}

/// Normalizes a file path inside an artifact, rejecting anything that could
/// escape the artifact's directory or confuse the browser.
pub fn normalize_path(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.starts_with('/') || raw.contains('\\') || raw.contains('\0') {
        return None;
    }

    let mut segments = Vec::new();

    for segment in raw.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." || segment.len() > 255 {
            return None;
        }

        if segment.chars().any(char::is_control) {
            return None;
        }

        segments.push(segment);
    }

    let path = segments.join("/");

    (path.len() <= 500).then_some(path)
}

pub fn normalize_slug(raw: &str) -> Option<String> {
    let slug = raw.trim().to_lowercase();

    if slug.is_empty() || slug.len() > 64 {
        return None;
    }

    let valid = slug
        .chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--");

    valid.then_some(slug)
}

pub fn slug_from_title(title: &str) -> String {
    use laravel::str::Str;

    let slug = title.slug();

    if slug.is_empty() {
        "artifact".to_owned()
    } else {
        slug.chars().take(60).collect::<String>().trim_matches('-').to_owned()
    }
}

pub fn grant_url(sqid: &str) -> laravel::Result<String> {
    grant_url_for(sqid, None)
}

pub fn grant_url_for(sqid: &str, next: Option<&str>) -> laravel::Result<String> {
    use laravel::time::ToSpan;
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

    let expires = laravel::now().plus(15.minutes()).timestamp().as_second();
    let value = laravel::crypt::encrypt_string(&format!("{sqid}:{expires}"))?;
    let encoded = utf8_percent_encode(&value, NON_ALPHANUMERIC);
    let config = laravel::config();
    let artifacts = config.section::<crate::config::Artifacts>();
    let mut url = format!("{}/_grant/{sqid}?grant={encoded}", artifacts.origin());

    if let Some(next) = next {
        let next = utf8_percent_encode(next, NON_ALPHANUMERIC);
        url.push_str(&format!("&next={next}"));
    }

    Ok(url)
}

pub fn access_cookie_value(sqid: &str) -> laravel::Result<String> {
    use laravel::time::ToSpan;

    let expires = laravel::now().plus(12.hours()).timestamp().as_second();

    laravel::crypt::encrypt_string(&format!("{sqid}:{expires}"))
}

pub fn share_access_cookie_value(sqid: &str, share_id: u64, expires: Timestamp) -> laravel::Result<String> {
    laravel::crypt::encrypt_string(&format!("share:{share_id}:{sqid}:{}", expires.as_second()))
}

pub fn grant_is_valid(sqid: &str, grant: &str) -> bool {
    let Ok(value) = laravel::crypt::decrypt_string(grant) else {
        return false;
    };

    let Some((granted_sqid, expires)) = value.split_once(':') else {
        return false;
    };

    let Ok(expires) = expires.parse::<i64>() else {
        return false;
    };

    granted_sqid == sqid && laravel::now().timestamp().as_second() <= expires
}

pub fn access_cookie_is_valid(sqid: &str, value: &str) -> bool {
    grant_is_valid(sqid, value)
}

pub fn access_cookie_share_id(sqid: &str, value: &str) -> Option<u64> {
    let value = laravel::crypt::decrypt_string(value).ok()?;
    let mut parts = value.split(':');

    if parts.next()? != "share" {
        return None;
    }

    let share_id = parts.next()?.parse::<u64>().ok()?;
    let granted_sqid = parts.next()?;
    let expires = parts.next()?.parse::<i64>().ok()?;

    if parts.next().is_some() {
        return None;
    }

    (granted_sqid == sqid && laravel::now().timestamp().as_second() <= expires).then_some(share_id)
}

pub fn share_url(token: &str) -> String {
    let config = laravel::config();
    let artifacts = config.section::<crate::config::Artifacts>();

    format!("{}/_share/{token}", artifacts.origin())
}

pub fn content_type_for(path: &str) -> String {
    let guessed = mime_guess::from_path(path).first_or_octet_stream();
    let essence = guessed.essence_str();

    let textual = essence.starts_with("text/")
        || matches!(
            essence,
            "application/javascript" | "application/json" | "application/xml" | "image/svg+xml"
        );

    if textual {
        format!("{essence}; charset=utf-8")
    } else {
        essence.to_owned()
    }
}
