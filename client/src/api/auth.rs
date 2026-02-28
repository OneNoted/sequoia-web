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
pub fn login_url() -> &'static str {
    "/api/auth/discord"
}
