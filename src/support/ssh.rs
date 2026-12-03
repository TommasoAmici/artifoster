use ssh_key::{HashAlg, PublicKey, SshSig};

pub const LOGIN_NAMESPACE: &str = "artifoster-login@v1";
pub const LINK_NAMESPACE: &str = "artifoster-key-link@v1";

pub struct ParsedKey {
    pub public_key: String,
    pub fingerprint: String,
    pub label: String,
    pub algorithm: String,
}

pub fn parse_public_key(raw: &str) -> Option<ParsedKey> {
    let mut key = PublicKey::from_openssh(raw.trim()).ok()?;
    let label = key.comment().trim().to_owned();
    let algorithm = key.algorithm().as_str().to_owned();
    let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();

    key.set_comment("");

    Some(ParsedKey {
        public_key: key.to_openssh().ok()?,
        fingerprint,
        label: sanitize_label(&label),
        algorithm,
    })
}

pub fn verify(public_key: &str, namespace: &str, message: &str, signature: &str) -> bool {
    let Ok(key) = PublicKey::from_openssh(public_key) else {
        return false;
    };
    let Ok(signature) = SshSig::from_pem(signature.trim().as_bytes()) else {
        return false;
    };

    key.verify(namespace, message.as_bytes(), &signature).is_ok()
}

fn sanitize_label(label: &str) -> String {
    let label = label
        .chars()
        .filter(|character| !character.is_control())
        .take(60)
        .collect::<String>()
        .trim()
        .to_owned();

    if label.is_empty() { "SSH key".to_owned() } else { label }
}
