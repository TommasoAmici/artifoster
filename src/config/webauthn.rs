use laravel::config::Section;
use url::Url;
use webauthn_rs::Webauthn;
use webauthn_rs::WebauthnBuilder;

#[derive(Debug, Clone, Section)]
pub struct WebauthnSettingsSection {
    #[env("WEBAUTHN_RP_ID")]
    pub rp_id: Option<String>,
    #[env("WEBAUTHN_RP_ORIGIN")]
    pub origin: Option<String>,
    #[env("WEBAUTHN_RP_NAME")]
    pub name: Option<String>,
}

pub struct WebauthnSettings {
    pub rp_id: String,
    pub origin: Url,
    pub name: String,
}

impl WebauthnSettings {
    pub fn load() -> Option<Self> {
        let config = laravel::config();
        let section = config.section::<WebauthnSettingsSection>();

        let origin = section.origin.as_deref().unwrap_or(&config.app.url);
        let origin = Url::parse(origin).ok()?;
        let rp_id = section.rp_id.clone().or_else(|| origin.host_str().map(str::to_owned))?;
        let name = section.name.clone().unwrap_or_else(|| config.app.name.clone());

        Some(Self { rp_id, origin, name })
    }

    pub fn webauthn(&self) -> Option<Webauthn> {
        WebauthnBuilder::new(&self.rp_id, &self.origin)
            .ok()?
            .rp_name(&self.name)
            .build()
            .ok()
    }
}
