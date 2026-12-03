use laravel::prelude::Dates;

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

pub fn grant_url(slug: &str) -> laravel::Result<String> {
    use laravel::time::ToSpan;
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

    let expires = laravel::now().plus(15.minutes()).timestamp().as_second();
    let value = laravel::crypt::encrypt_string(&format!("{slug}:{expires}"))?;
    let encoded = utf8_percent_encode(&value, NON_ALPHANUMERIC);
    let config = laravel::config();
    let artifacts = config.section::<crate::config::Artifacts>();

    Ok(format!("{}/_grant/{slug}?grant={encoded}", artifacts.origin()))
}

pub fn access_cookie_value(slug: &str) -> laravel::Result<String> {
    use laravel::time::ToSpan;

    let expires = laravel::now().plus(12.hours()).timestamp().as_second();

    laravel::crypt::encrypt_string(&format!("{slug}:{expires}"))
}

pub fn grant_is_valid(slug: &str, grant: &str) -> bool {
    let Ok(value) = laravel::crypt::decrypt_string(grant) else {
        return false;
    };

    let Some((granted_slug, expires)) = value.split_once(':') else {
        return false;
    };

    let Ok(expires) = expires.parse::<i64>() else {
        return false;
    };

    granted_slug == slug && laravel::now().timestamp().as_second() <= expires
}

pub fn access_cookie_is_valid(slug: &str, value: &str) -> bool {
    grant_is_valid(slug, value)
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
