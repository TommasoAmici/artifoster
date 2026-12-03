use laravel::config::Section;

/// Settings for the origin that serves published artifacts.
///
/// Artifacts must run on their own origin so their JavaScript cannot reach the
/// console's session or CSRF token. In development the default is the same server
/// reached through `127.0.0.1` while the console uses `localhost`.
#[derive(Debug, Clone, Section)]
pub struct Artifacts {
    #[env("ARTIFACTS_URL", default = "http://127.0.0.1:8000")]
    pub url: String,

    /// The largest single artifact, in bytes, measured across every file.
    #[env("ARTIFACTS_MAX_BYTES", default = 5_242_880)]
    pub max_bytes: usize,

    /// The largest number of files an artifact may contain.
    #[env("ARTIFACTS_MAX_FILES", default = 200)]
    pub max_files: usize,
}

impl Artifacts {
    pub fn origin(&self) -> &str {
        self.url.trim_end_matches('/')
    }

    pub fn host(&self) -> &str {
        let authority = self
            .origin()
            .split_once("://")
            .map_or(self.origin(), |(_, rest)| rest)
            .split('/')
            .next()
            .unwrap_or_default();

        hostname(authority)
    }

    pub fn is_secure(&self) -> bool {
        self.origin().starts_with("https://")
    }
}

/// The host without its port, so a request to `localhost` and a URL written as
/// `localhost:8000` describe the same host.
pub fn hostname(authority: &str) -> &str {
    match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|character| character.is_ascii_digit()) => host,
        _ => authority,
    }
}
