use crate::error::AppError;
const SERVICE: &str = "app.afterbattle.desktop.wargaming";
const USER: &str = "standalone-application-id";
fn entry() -> Result<keyring::Entry, AppError> {
    keyring::Entry::new(SERVICE, USER).map_err(|_| AppError::Credential)
}
fn validate(value: &str) -> Result<&str, AppError> {
    let v = value.trim();
    if !(8..=128).contains(&v.len())
        || !v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::InvalidWgApplicationId);
    }
    Ok(v)
}
pub fn store(value: &str) -> Result<(), AppError> {
    entry()?
        .set_password(validate(value)?)
        .map_err(|_| AppError::Credential)
}
pub fn has() -> bool {
    entry()
        .and_then(|e| e.get_password().map_err(|_| AppError::Credential))
        .is_ok_and(|v| validate(&v).is_ok())
}
pub fn remove() -> Result<(), AppError> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(AppError::Credential),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_standalone_id() {
        assert!(validate("0123456789abcdef0123456789abcdef").is_ok());
        assert!(validate("token with spaces").is_err());
        assert!(validate("short").is_err());
    }
}
