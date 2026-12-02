use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Admin {
    /// Where operational alerts, such as failed price imports, are sent.
    #[env("ADMIN_EMAIL")]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}
