use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The OAuth providers the login page offers.
#[derive(Debug, Clone, Section)]
pub struct Social {
    #[env("GITHUB_CLIENT_ID")]
    pub github_client_id: Option<String>,
    #[env("GOOGLE_CLIENT_ID")]
    pub google_client_id: Option<String>,
}
