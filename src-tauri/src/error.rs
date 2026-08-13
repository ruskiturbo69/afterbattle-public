use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("invalid profile URL: {0}")]
    InvalidProfile(String),
    #[error("application is not configured")]
    NotConfigured,
    #[error("Tomato.gg API key is missing")]
    MissingApiKey,
    #[error("Tomato.gg API key has an invalid format")]
    InvalidApiKey,
    #[error("Tomato.gg rejected the API key")]
    Unauthorized,
    #[error("Tomato.gg rate limit reached")]
    RateLimited,
    #[error("Tomato.gg accepted the key but denied access to this account's battle data")]
    Forbidden,
    #[error("Tomato.gg returned an unexpected response")]
    InvalidApiResponse,
    #[error("Tomato.gg is currently unavailable")]
    ApiUnavailable,
    #[error("no active session")]
    NoActiveSession,
    #[error("session was not found")]
    SessionNotFound,
    #[error("database operation failed")]
    Database(#[from] rusqlite::Error),
    #[error("secure credential storage failed")]
    Credential,
    #[error("local filesystem operation failed")]
    Io(#[from] std::io::Error),
    #[error("the selected directory is not a valid World of Tanks installation")]
    InvalidGameDirectory,
    #[error("the replay is still being written")]
    ReplayIncomplete,
    #[error("the replay format is invalid or unsupported")]
    InvalidReplay,
    #[error("the replay exceeds the 64 MiB safety limit")]
    ReplayTooLarge,
    #[error("the sessionStats log format is unsupported")]
    UnsupportedLogFormat,
    #[error("a log record exceeds the safety limit")]
    LogRecordTooLarge,
    #[error("the local tracker is temporarily unavailable")]
    Tracker,
    #[error("the Wargaming standalone application_id has an invalid format")]
    InvalidWgApplicationId,
    #[error("the local database schema is unsupported or incomplete")]
    UnsupportedDatabaseSchema,
    #[error("the local database failed an integrity check")]
    DatabaseIntegrity,
    #[error("a vehicle challenge is already active")]
    ChallengeAlreadyActive,
    #[error("there is no active vehicle challenge")]
    NoActiveChallenge,
    #[error("the selected vehicle challenge suggestion is no longer current")]
    StaleChallengeSuggestion,
    #[error("the vehicle challenge data is invalid")]
    InvalidChallenge,
    #[error("attempts/conversion window must be 10, 30, or 100")]
    InvalidAttemptsConversionWindow,
    #[error("attempts/conversion report invariants were violated")]
    AttemptsConversionReportInvariant,
    #[error("network request failed")]
    Network(#[from] reqwest::Error),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        let code = match error {
            AppError::InvalidProfile(_) => "invalid_profile",
            AppError::NotConfigured => "not_configured",
            AppError::MissingApiKey => "missing_api_key",
            AppError::InvalidApiKey => "invalid_api_key",
            AppError::Unauthorized => "unauthorized",
            AppError::RateLimited => "rate_limited",
            AppError::Forbidden => "forbidden",
            AppError::InvalidApiResponse => "invalid_api_response",
            AppError::ApiUnavailable => "api_unavailable",
            AppError::NoActiveSession => "no_active_session",
            AppError::SessionNotFound => "session_not_found",
            AppError::Database(_) => "database_error",
            AppError::Credential => "credential_error",
            AppError::Io(_) => "filesystem_error",
            AppError::InvalidGameDirectory => "invalid_game_directory",
            AppError::ReplayIncomplete => "replay_incomplete",
            AppError::InvalidReplay => "invalid_replay",
            AppError::ReplayTooLarge => "replay_too_large",
            AppError::UnsupportedLogFormat => "unsupported_log_format",
            AppError::LogRecordTooLarge => "log_record_too_large",
            AppError::Tracker => "tracker_error",
            AppError::InvalidWgApplicationId => "invalid_wg_application_id",
            AppError::UnsupportedDatabaseSchema => "unsupported_database_schema",
            AppError::DatabaseIntegrity => "database_integrity_error",
            AppError::ChallengeAlreadyActive => "challenge_already_active",
            AppError::NoActiveChallenge => "no_active_challenge",
            AppError::StaleChallengeSuggestion => "stale_suggestion",
            AppError::InvalidChallenge => "invalid_challenge",
            AppError::InvalidAttemptsConversionWindow => "invalid_window",
            AppError::AttemptsConversionReportInvariant => "report_invariant_violation",
            AppError::Network(_) => "network_error",
        };

        Self {
            code,
            message: error.to_string(),
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;
