use std::time::Duration;

use chrono::{DateTime, Utc};
use reqwest::{StatusCode, redirect::Policy};
use serde_json::Value;
use url::Url;

use crate::{
    error::AppError,
    models::{Battle, BattleOutcome, DataQuality, SourceKind},
};

const API_BASE: &str = "https://api.tomato.gg/";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const KEYRING_SERVICE: &str = "app.afterbattle.desktop";

#[derive(Debug, Clone)]
pub struct TomatoClient {
    client: reqwest::Client,
}

impl TomatoClient {
    pub fn new() -> Result<Self, AppError> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .user_agent("Afterbattle/0.1 (+https://github.com/afterbattle)")
            .build()?;
        Ok(Self { client })
    }

    pub async fn fetch_battle_page(
        &self,
        account_id: i64,
        api_key: &str,
        page: u32,
        page_size: u32,
    ) -> Result<Vec<Value>, AppError> {
        validate_api_key(api_key)?;
        if account_id <= 0 || page > 1000 {
            return Err(AppError::InvalidApiResponse);
        }

        let mut url = Url::parse(API_BASE).map_err(|_| AppError::InvalidApiResponse)?;
        url.set_path(&format!("api/player/combined-battles/{account_id}"));
        url.query_pairs_mut()
            .append_pair("page", &page.to_string())
            .append_pair("pageSize", &page_size.clamp(1, 10).to_string())
            .append_pair("battleType", "random")
            .append_pair("sortBy", "battle_time")
            .append_pair("sortDirection", "desc");

        let mut response = self
            .client
            .get(url)
            .header("x-api-key", api_key)
            .send()
            .await?;

        match response.status() {
            StatusCode::UNAUTHORIZED => return Err(AppError::Unauthorized),
            StatusCode::FORBIDDEN => return Err(AppError::Forbidden),
            StatusCode::TOO_MANY_REQUESTS => return Err(AppError::RateLimited),
            status if status.is_server_error() => return Err(AppError::ApiUnavailable),
            status if !status.is_success() => return Err(AppError::InvalidApiResponse),
            _ => {}
        }

        if response
            .content_length()
            .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
        {
            return Err(AppError::InvalidApiResponse);
        }

        let mut bytes = Vec::with_capacity(
            response
                .content_length()
                .unwrap_or(0)
                .min(MAX_RESPONSE_BYTES as u64) as usize,
        );
        while let Some(chunk) = response.chunk().await? {
            if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                return Err(AppError::InvalidApiResponse);
            }
            bytes.extend_from_slice(&chunk);
        }
        let payload: Value =
            serde_json::from_slice(&bytes).map_err(|_| AppError::InvalidApiResponse)?;
        let data = payload
            .get("data")
            .and_then(Value::as_array)
            .ok_or(AppError::InvalidApiResponse)?;
        Ok(data.clone())
    }
}

pub fn validate_api_key(api_key: &str) -> Result<(), AppError> {
    let key = api_key.trim();
    if !(8..=512).contains(&key.len())
        || !key.starts_with("tmgg_")
        || !key.chars().all(|character| character.is_ascii_graphic())
        || reqwest::header::HeaderValue::from_str(key).is_err()
    {
        return Err(AppError::InvalidApiKey);
    }
    Ok(())
}

fn credential(account_id: i64) -> Result<keyring::Entry, AppError> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("account-{account_id}"))
        .map_err(|_| AppError::Credential)
}

pub fn store_api_key(account_id: i64, api_key: &str) -> Result<(), AppError> {
    validate_api_key(api_key)?;
    credential(account_id)?
        .set_password(api_key.trim())
        .map_err(|_| AppError::Credential)
}

pub fn load_api_key(account_id: i64) -> Result<String, AppError> {
    credential(account_id)?
        .get_password()
        .map_err(|error| match error {
            keyring::Error::NoEntry => AppError::MissingApiKey,
            _ => AppError::Credential,
        })
}

pub fn has_api_key(account_id: i64) -> bool {
    match load_api_key(account_id) {
        Ok(api_key) if validate_api_key(&api_key).is_ok() => true,
        Ok(_) => {
            // Remove credentials that predate strict Tomato.gg key validation. In particular,
            // never retain a Wargaming OAuth access token in the application's key slot.
            let _ = delete_api_key(account_id);
            false
        }
        Err(_) => false,
    }
}

pub fn delete_api_key(account_id: i64) -> Result<(), AppError> {
    match credential(account_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(AppError::Credential),
    }
}

fn value_for<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| value.get(*key))
}

fn integer(value: &Value, keys: &[&str]) -> Option<i64> {
    value_for(value, keys).and_then(|candidate| {
        candidate
            .as_i64()
            .or_else(|| {
                candidate
                    .as_u64()
                    .and_then(|value| i64::try_from(value).ok())
            })
            .or_else(|| candidate.as_f64().map(|value| value as i64))
            .or_else(|| candidate.as_str()?.parse::<i64>().ok())
    })
}

fn number(value: &Value, keys: &[&str]) -> Option<f64> {
    value_for(value, keys).and_then(|candidate| {
        candidate
            .as_f64()
            .or_else(|| candidate.as_str()?.parse::<f64>().ok())
    })
}

fn text(value: &Value, keys: &[&str]) -> Option<String> {
    value_for(value, keys).and_then(|candidate| match candidate {
        Value::String(text) => Some(text.trim().chars().take(128).collect()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    })
}

fn boolean(value: &Value, keys: &[&str]) -> Option<bool> {
    value_for(value, keys).and_then(|candidate| match candidate {
        Value::Bool(value) => Some(*value),
        Value::Number(value) => value.as_i64().map(|value| value != 0),
        Value::String(value) => match value.to_ascii_lowercase().as_str() {
            "true" | "won" | "win" | "1" => Some(true),
            "false" | "lost" | "loss" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    })
}

fn battle_outcome(value: &Value) -> BattleOutcome {
    value_for(value, &["outcome", "result", "won", "win", "victory"]).map_or(
        BattleOutcome::Unknown,
        |candidate| match candidate {
            Value::Bool(true) => BattleOutcome::Victory,
            Value::Number(value) if value.as_i64() == Some(1) => BattleOutcome::Victory,
            Value::String(value) => match value.trim().to_ascii_lowercase().as_str() {
                "victory" | "won" | "win" | "true" | "1" => BattleOutcome::Victory,
                "defeat" | "lost" | "loss" => BattleOutcome::Defeat,
                "draw" => BattleOutcome::Draw,
                _ => BattleOutcome::Unknown,
            },
            _ => BattleOutcome::Unknown,
        },
    )
}

fn timestamp_millis(value: &Value) -> Option<i64> {
    if let Some(timestamp) = integer(value, &["battle_time", "battleTime", "timestamp", "date"]) {
        return Some(if timestamp < 10_000_000_000 {
            timestamp.saturating_mul(1000)
        } else {
            timestamp
        });
    }
    let timestamp = text(value, &["battle_time", "battleTime", "timestamp", "date"])?;
    DateTime::parse_from_rfc3339(&timestamp)
        .ok()
        .map(|value| value.with_timezone(&Utc).timestamp_millis())
}

pub fn is_random_battle(value: &Value) -> bool {
    let Some(kind) = text(
        value,
        &["battle_type", "battleType", "game_mode", "gameMode", "mode"],
    ) else {
        // The API request is already server-filtered to random battles. Some common rows omit the type.
        return true;
    };
    let kind = kind.to_ascii_lowercase();
    if [
        "frontline",
        "onslaught",
        "ranked",
        "clan",
        "stronghold",
        "skirmish",
    ]
    .iter()
    .any(|blocked| kind.contains(blocked))
    {
        return false;
    }
    ["random", "regular", "standard", "encounter", "assault"]
        .iter()
        .any(|allowed| kind.contains(allowed))
}

pub fn normalize_battle(value: &Value) -> Result<Battle, AppError> {
    if !value.is_object() {
        return Err(AppError::InvalidApiResponse);
    }
    let battle_time = timestamp_millis(value).ok_or(AppError::InvalidApiResponse)?;
    let tank_id = integer(value, &["tank_id", "tankId", "vehicle_id", "vehicleId"])
        .ok_or(AppError::InvalidApiResponse)?;
    let arena_id = text(value, &["arena_id", "arenaId", "battle_id", "battleId"])
        .unwrap_or_else(|| format!("fallback-{battle_time}-{tank_id}"));

    let direct_assist = integer(value, &["assist", "assistance", "assisted_damage"]);
    let assist = direct_assist.or_else(|| {
        let components = [
            integer(value, &["tracking_assist", "trackingAssist"]),
            integer(value, &["spotting_assist", "spottingAssist"]),
            integer(value, &["stun_assist", "stunAssist"]),
        ];
        components
            .iter()
            .any(Option::is_some)
            .then(|| components.into_iter().flatten().sum())
    });

    Ok(Battle {
        arena_id,
        arena_unique_id: None,
        battle_time,
        battle_time_source: None,
        vehicle_key: tank_id.to_string(),
        wg_tank_id: Some(tank_id),
        tank_name: text(
            value,
            &["tank_name", "tankName", "vehicle_name", "vehicleName"],
        ),
        map_name: text(value, &["map_name", "mapName", "map", "display_name"]),
        map_key: None,
        battle_type: text(
            value,
            &["battle_type", "battleType", "game_mode", "gameMode", "mode"],
        ),
        gameplay_id: None,
        source_kind: SourceKind::Tomato,
        data_quality: DataQuality::Full,
        parser_version: None,
        feature_schema_version: None,
        game_version: None,
        data_completeness: None,
        replay_source: None,
        parser_error_code: None,
        outcome: battle_outcome(value),
        battle_pace: Default::default(),
        player_team: None,
        winner_team_raw: None,
        damage: integer(value, &["damage", "damage_dealt", "damageDealt"]).map(|v| v.max(0)),
        assist: assist.map(|v| v.max(0)),
        assist_spotting: None,
        assist_tracking: None,
        assist_stun: None,
        blocked: integer(value, &["blocked", "damage_blocked", "damageBlocked"]).map(|v| v.max(0)),
        damage_received: integer(value, &["damage_received", "damageReceived"]).map(|v| v.max(0)),
        frags: integer(value, &["frags", "kills"]).map(|v| v.max(0)),
        spots: integer(value, &["spots", "spotted"]).map(|v| v.max(0)),
        shots: integer(value, &["shots", "shots_fired", "shotsFired"]).map(|v| v.max(0)),
        hits: integer(value, &["hits", "direct_hits", "directHits"]).map(|v| v.max(0)),
        direct_enemy_hits: None,
        direct_team_hits: None,
        penetrations: integer(value, &["penetrations", "piercings", "pens"]).map(|v| v.max(0)),
        piercing_enemy_hits: None,
        explosion_hits: None,
        defense_points: None,
        moving_avg_damage: None,
        damage_rating: None,
        survived: boolean(value, &["survived", "is_survived", "isSurvived"]),
        duration_seconds: integer(value, &["duration", "duration_seconds", "durationSeconds"])
            .map(|value| value.max(0)),
        xp: integer(value, &["xp", "experience"]).map(|value| value.max(0)),
        original_xp: None,
        wn8: number(value, &["wn8", "WN8"]).filter(|value| value.is_finite()),
        wn8_estimated: false,
        wnx: number(value, &["wnx", "WNX"]).filter(|value| value.is_finite()),
        session_id: None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn validates_api_keys_without_exposing_them() {
        let synthetic_key = format!("tmgg_test_{}-safe", "a".repeat(20));
        assert!(validate_api_key(&synthetic_key).is_ok());
        assert!(validate_api_key("wargaming_access_token_123456789").is_err());
        assert!(validate_api_key("short").is_err());
        assert!(validate_api_key("bad key with spaces").is_err());
        assert!(validate_api_key("bad-token\r\ninjected: true").is_err());
    }

    #[test]
    fn normalizes_documented_battle_shape() {
        let payload = json!({
            "arena_id": 123456789,
            "battle_time": 1_748_736_000_000_i64,
            "tank_id": 5137,
            "damage": 3200,
            "frags": 3,
            "won": true,
            "wn8": 2900,
            "tracking_assist": 200,
            "spotting_assist": 300,
            "shots": 12,
            "penetrations": 8,
            "battle_type": "random"
        });
        let battle = normalize_battle(&payload).unwrap();
        assert_eq!(battle.arena_id, "123456789");
        assert_eq!(battle.damage, Some(3200));
        assert_eq!(battle.assist, Some(500));
        assert_eq!(battle.penetrations, Some(8));
        assert_eq!(battle.outcome, BattleOutcome::Victory);
    }

    #[test]
    fn legacy_false_does_not_guess_defeat_and_explicit_results_remain_distinct() {
        let base = json!({
            "arena_id": 123456789,
            "battle_time": 1_748_736_000_000_i64,
            "tank_id": 5137,
            "battle_type": "random"
        });
        let mut ambiguous_false = base.clone();
        ambiguous_false["won"] = json!(false);
        assert_eq!(
            normalize_battle(&ambiguous_false).unwrap().outcome,
            BattleOutcome::Unknown
        );

        let mut defeat = base.clone();
        defeat["result"] = json!("defeat");
        assert_eq!(
            normalize_battle(&defeat).unwrap().outcome,
            BattleOutcome::Defeat
        );

        let mut draw = base;
        draw["result"] = json!("draw");
        assert_eq!(
            normalize_battle(&draw).unwrap().outcome,
            BattleOutcome::Draw
        );
    }

    #[test]
    fn missing_assist_fields_stay_missing() {
        let payload = json!({
            "arena_id": 123456789,
            "battle_time": 1_748_736_000_000_i64,
            "tank_id": 5137,
            "battle_type": "random"
        });

        assert_eq!(normalize_battle(&payload).unwrap().assist, None);
    }

    #[test]
    fn excludes_non_random_modes() {
        assert!(!is_random_battle(&json!({ "battle_type": "Onslaught" })));
        assert!(is_random_battle(
            &json!({ "battle_type": "Random Battles" })
        ));
    }
}
