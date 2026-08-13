use url::Url;

use crate::{error::AppError, models::ProfileConfig};

const DEFAULT_POLLING_SECONDS: u32 = 30;
const DEFAULT_INACTIVITY_MINUTES: u32 = 60;

pub fn parse_profile_url(input: &str, language: &str) -> Result<ProfileConfig, AppError> {
    let url = Url::parse(input.trim())
        .map_err(|_| AppError::InvalidProfile("URL is malformed".to_owned()))?;

    if url.scheme() != "https" {
        return Err(AppError::InvalidProfile(
            "profile URL must use HTTPS".to_owned(),
        ));
    }

    let host = url
        .host_str()
        .ok_or_else(|| AppError::InvalidProfile("profile URL has no host".to_owned()))?;
    if host != "tomato.gg" && host != "www.tomato.gg" {
        return Err(AppError::InvalidProfile(
            "profile URL must point to tomato.gg".to_owned(),
        ));
    }

    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError::InvalidProfile(
            "profile URL cannot contain a query or fragment".to_owned(),
        ));
    }

    let segments = url
        .path_segments()
        .ok_or_else(|| AppError::InvalidProfile("profile URL has no path".to_owned()))?
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();

    if segments.len() != 3 || segments[0] != "stats" {
        return Err(AppError::InvalidProfile(
            "expected a Tomato.gg player profile URL".to_owned(),
        ));
    }

    let player_segment = segments[1];
    let separator = player_segment.rfind('-').ok_or_else(|| {
        AppError::InvalidProfile("profile does not contain an account ID".to_owned())
    })?;
    let nickname = &player_segment[..separator];
    let account_id = player_segment[separator + 1..]
        .parse::<i64>()
        .map_err(|_| AppError::InvalidProfile("account ID is invalid".to_owned()))?;

    if nickname.is_empty()
        || nickname.len() > 32
        || !nickname
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return Err(AppError::InvalidProfile(
            "nickname contains unsupported characters".to_owned(),
        ));
    }

    if account_id <= 0 {
        return Err(AppError::InvalidProfile(
            "account ID must be positive".to_owned(),
        ));
    }

    let region = segments[2].to_ascii_uppercase();
    if !matches!(region.as_str(), "EU" | "NA" | "ASIA") {
        return Err(AppError::InvalidProfile(
            "unsupported server region".to_owned(),
        ));
    }

    let language = match language {
        "pl" => "pl",
        _ => "en",
    };

    Ok(ProfileConfig {
        profile_url: format!("https://tomato.gg/stats/{player_segment}/{region}"),
        nickname: nickname.to_owned(),
        account_id,
        region,
        language: language.to_owned(),
        polling_seconds: DEFAULT_POLLING_SECONDS,
        inactivity_minutes: DEFAULT_INACTIVITY_MINUTES,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_profile() {
        let profile =
            parse_profile_url("https://tomato.gg/stats/SamplePlayer-123456789/EU", "pl").unwrap();
        assert_eq!(profile.nickname, "SamplePlayer");
        assert_eq!(profile.account_id, 123_456_789);
        assert_eq!(profile.region, "EU");
        assert_eq!(profile.language, "pl");
    }

    #[test]
    fn rejects_untrusted_hosts_and_non_https_urls() {
        assert!(parse_profile_url("https://evil.example/stats/SamplePlayer-1/EU", "en").is_err());
        assert!(parse_profile_url("http://tomato.gg/stats/SamplePlayer-1/EU", "en").is_err());
    }

    #[test]
    fn rejects_ambiguous_profile_urls() {
        assert!(
            parse_profile_url("https://tomato.gg/stats/SamplePlayer-1/EU?next=x", "en").is_err()
        );
        assert!(parse_profile_url("https://tomato.gg/stats/name-with-dash-1/EU", "en").is_err());
    }
}
