//! Optional launch reporting. Default off; no identifier is created before
//! explicit opt-in. Keep the HTTP adapter at the startup boundary so consent
//! and payload behavior are testable without accessing any network.
use crate::config::Config;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const ENDPOINT: &str = "https://orbit-tui.vercel.app/api/telemetry";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TelemetryConfig {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installation_id: Option<String>,
}

fn valid_id(value: &str) -> bool {
    Uuid::parse_str(value)
        .map(|id| id.get_version_num() == 4 && id.to_string() == value)
        .unwrap_or(false)
}

/// Returns whether the config should be saved. Never retain or reuse a legacy
/// identifier created without consent, even when a user now opts in.
pub fn normalize(config: &mut Config) -> bool {
    let legacy_removed = config.machine_id.take().is_some();
    let id_changed = if config.telemetry.enabled {
        if config
            .telemetry
            .installation_id
            .as_deref()
            .is_some_and(valid_id)
        {
            false
        } else {
            config.telemetry.installation_id = Some(Uuid::new_v4().to_string());
            true
        }
    } else {
        config.telemetry.installation_id.take().is_some()
    };
    legacy_removed || id_changed
}

/// Edit only the reporting keys, preserving the original TOML structure,
/// comments and unrelated fields. A malformed document is never rewritten.
pub fn edit_config_text(config: &Config, original: &str) -> Option<String> {
    let mut doc = original.parse::<toml_edit::DocumentMut>().ok()?;
    // toml_edit attaches a leading comment to the following key. Preserve
    // that comment when the legacy identifier is removed (move it to the
    // document's trailing comments if its original key no longer exists).
    let orphaned_prefix = doc
        .key("machine_id")
        .and_then(|key| key.leaf_decor().prefix())
        .and_then(|raw| raw.as_str())
        .filter(|prefix| prefix.contains('#'))
        .map(str::to_owned);
    doc.remove("machine_id");
    if let Some(prefix) = orphaned_prefix {
        let trailing = doc.trailing().as_str().unwrap_or_default().to_string();
        doc.set_trailing(format!("{trailing}\n{prefix}"));
    }
    let item = doc
        .entry("telemetry")
        .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
    let table = item.as_table_like_mut()?;
    if table.get("enabled").and_then(toml_edit::Item::as_bool) != Some(config.telemetry.enabled) {
        table.insert("enabled", toml_edit::value(config.telemetry.enabled));
    }
    if config.telemetry.enabled {
        if let Some(id) = config
            .telemetry
            .installation_id
            .as_ref()
            .filter(|id| valid_id(id))
        {
            table.insert("installation_id", toml_edit::value(id.clone()));
        } else {
            table.remove("installation_id");
        }
    } else {
        table.remove("installation_id");
    }
    Some(doc.to_string())
}

/// Called at the startup boundary. The sender is never invoked for absent,
/// false, or invalid consent/identifier. No other configuration is serialized.
pub fn dispatch(config: &Config, send: impl FnOnce(serde_json::Value)) -> bool {
    if !config.telemetry.enabled {
        return false;
    }
    let Some(id) = config
        .telemetry
        .installation_id
        .as_ref()
        .filter(|id| valid_id(id))
    else {
        return false;
    };
    send(serde_json::json!({
        "app": "orbit",
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "machine_id": id
    }));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const LEGACY: &str = "00000000-0000-4000-8000-000000000001";
    const ENABLED: &str = "00000000-0000-4000-8000-000000000002";

    fn load(s: &str) -> Config {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn default_no_identifier_or_send() {
        let mut config = Config::default();
        assert!(!normalize(&mut config));
        assert!(config.telemetry.installation_id.is_none());
        assert!(!dispatch(&config, |_| panic!("must not send")));
    }

    #[test]
    fn legacy_identifier_never_authorizes_send() {
        let mut config = load(&format!("machine_id = \"{LEGACY}\""));
        assert!(!dispatch(&config, |_| panic!(
            "legacy value is not consent"
        )));
        assert!(normalize(&mut config));
        assert!(config.machine_id.is_none());
        assert!(config.telemetry.installation_id.is_none());
        assert!(!dispatch(&config, |_| panic!("must not send")));
    }

    #[test]
    fn explicit_opt_in_generates_fresh_id_and_minimal_payload() {
        let mut config = load(&format!(
            "machine_id = \"{LEGACY}\"\n[telemetry]\nenabled = true"
        ));
        assert!(normalize(&mut config));
        let id = config.telemetry.installation_id.clone().unwrap();
        assert!(valid_id(&id));
        assert_ne!(id, LEGACY);
        assert!(config.machine_id.is_none());
        assert!(!normalize(&mut config));
        let mut recorded = None;
        assert!(dispatch(&config, |p| recorded = Some(p)));
        let payload = recorded.unwrap();
        assert_eq!(payload.as_object().unwrap().len(), 4);
        assert_eq!(payload["app"], "orbit");
        assert_eq!(payload["machine_id"], id);
        assert_eq!(payload["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(payload["os"], std::env::consts::OS);
    }

    #[test]
    fn revocation_clears_id_and_preserves_unrelated_config() {
        let mut config = load(&format!("machine_id = \"{LEGACY}\"\n[telemetry]\nenabled = false\ninstallation_id = \"{ENABLED}\""));
        assert!(!dispatch(&config, |_| panic!("revoked")));
        assert!(normalize(&mut config));
        let original = format!("machine_id = \"{LEGACY}\"\n[telemetry]\nenabled = false\ninstallation_id = \"{ENABLED}\"\n[custom]\nkeep = 7");
        let edited = edit_config_text(&config, &original).unwrap();
        let doc: toml::Value = toml::from_str(&edited).unwrap();
        assert!(doc.get("machine_id").is_none());
        assert!(doc["telemetry"].get("installation_id").is_none());
        assert_eq!(doc["telemetry"]["enabled"].as_bool(), Some(false));
        assert_eq!(doc["custom"]["keep"].as_integer(), Some(7));
        assert!(!dispatch(&config, |_| panic!("revoked")));
    }

    #[test]
    fn enabled_valid_id_is_stable_and_invalid_id_never_sends() {
        let mut config = load(&format!(
            "[telemetry]\nenabled = true\ninstallation_id = \"{ENABLED}\""
        ));
        assert!(!normalize(&mut config));
        assert!(dispatch(&config, |p| assert_eq!(p["machine_id"], ENABLED)));
        config.telemetry.installation_id = Some("arbitrary value".to_string());
        assert!(!dispatch(&config, |_| panic!("invalid identifier")));
        assert!(normalize(&mut config));
        assert!(valid_id(
            config.telemetry.installation_id.as_deref().unwrap()
        ));
    }

    #[test]
    fn malformed_consent_fails_closed_and_reopt_in_rotates_after_revocation() {
        assert!(toml::from_str::<Config>("[telemetry]\nenabled = \"yes\"").is_err());
        let mut config = load(&format!(
            "[telemetry]\nenabled = true\ninstallation_id = \"{ENABLED}\""
        ));
        config.telemetry.enabled = false;
        assert!(normalize(&mut config));
        assert!(!dispatch(&config, |_| panic!("revoked")));
        config.telemetry.enabled = true;
        assert!(normalize(&mut config));
        assert_ne!(config.telemetry.installation_id.as_deref(), Some(ENABLED));
    }
}
