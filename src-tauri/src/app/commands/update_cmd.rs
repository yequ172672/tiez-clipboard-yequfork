use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseBuildInfo {
    pub channel: String,
    pub portable: bool,
}

#[tauri::command]
pub fn get_release_build_info() -> ReleaseBuildInfo {
    let configured_channel = option_env!("TIEZ_RELEASE_CHANNEL").unwrap_or("stable");
    let channel = match configured_channel {
        "beta" => "beta",
        _ => "stable",
    };

    ReleaseBuildInfo {
        channel: channel.to_string(),
        portable: cfg!(feature = "portable"),
    }
}

/// Same shape as the updater plugin's own check result, so the frontend can
/// wrap it in `new Update(...)` and download/install it the usual way.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetaUpdateMetadata {
    rid: tauri::ResourceId,
    current_version: String,
    version: String,
    date: Option<String>,
    body: Option<String>,
    raw_json: serde_json::Value,
}

const STABLE_UPDATER_ASSET: &str = "/releases/latest/download/latest.json";
const BETA_UPDATER_ASSET: &str = "/releases/download/tiez-beta/latest.json";

fn beta_endpoint(endpoint: &str) -> String {
    endpoint.replace(STABLE_UPDATER_ASSET, BETA_UPDATER_ASSET)
}

#[tauri::command]
pub async fn check_beta_update(
    webview: tauri::Webview,
    include_stable: bool,
) -> Result<Option<BetaUpdateMetadata>, String> {
    use tauri::Manager;
    use tauri_plugin_updater::UpdaterExt;

    let endpoint = webview
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("endpoints"))
        .and_then(|endpoints| endpoints.get(0))
        .and_then(|endpoint| endpoint.as_str())
        .ok_or_else(|| "no update endpoint configured".to_string())?;
    let url = tauri::Url::parse(&beta_endpoint(endpoint)).map_err(|e| e.to_string())?;
    let mut endpoints = vec![url];
    if include_stable {
        endpoints.push(tauri::Url::parse(endpoint).map_err(|e| e.to_string())?);
    }
    let update = webview
        .updater_builder()
        .endpoints(endpoints)
        .map_err(|e| e.to_string())?
        .header("Cache-Control", "no-cache")
        .map_err(|e| e.to_string())?
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;

    let Some(update) = update else { return Ok(None) };
    // SemVer pre-releases carry a "-" (1.0.0-beta.5).
    if !include_stable && !update.version.contains('-') {
        return Ok(None);
    }
    Ok(Some(BetaUpdateMetadata {
        current_version: update.current_version.clone(),
        version: update.version.clone(),
        date: None,
        body: update.body.clone(),
        raw_json: update.raw_json.clone(),
        rid: webview.resources_table().add(update),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beta_endpoint_uses_the_fork_beta_asset() {
        let root = "https://github.com/yequ172672/tiez-clipboard-yequfork";
        assert_eq!(beta_endpoint(&format!("{root}{STABLE_UPDATER_ASSET}")),
            format!("{root}{BETA_UPDATER_ASSET}"));
    }
}
