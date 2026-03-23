use gloo_net::http::Request;
use sequoia_home_shared::UserInfo;

/// Fetch the currently authenticated user, or None if not logged in.
pub async fn get_current_user() -> Result<Option<UserInfo>, String> {
    let resp = Request::get("/api/auth/me")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status() == 401 {
        return Ok(None);
    }

    if !resp.ok() {
        return Err(format!("Auth check failed: {}", resp.status()));
    }

    let user = resp.json::<UserInfo>().await.map_err(|e| e.to_string())?;
    Ok(Some(user))
}

/// Log out the current user.
pub async fn logout() -> Result<(), String> {
    Request::post("/api/auth/logout")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Returns the URL to initiate Discord OAuth login.
pub fn login_url() -> String {
    // In local dev, avoid Trunk's /api proxy for OAuth redirects.
    // Trunk can follow upstream redirects server-side, which breaks Discord auth.
    if cfg!(debug_assertions) {
        if let Some(window) = web_sys::window() {
            let location = window.location();
            let host = location
                .hostname()
                .ok()
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| "127.0.0.1".to_string());
            let port = location.port().unwrap_or_default();

            if port == "5000" {
                return format!("http://{host}:3001/api/auth/discord");
            }
        }
    }

    "/api/auth/discord".to_string()
}
