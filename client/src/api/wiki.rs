use gloo_net::http::Request;
use sequoia_home_shared::{
    CreateArticleRequest, UpdateArticleRequest, WikiArticleDetail, WikiArticleSummary, WikiRevision,
};
use serde::Deserialize;

/// Fetch article list, optionally filtered by category.
pub async fn fetch_articles(category: Option<String>) -> Result<Vec<WikiArticleSummary>, String> {
    let url = build_articles_url(category.as_deref());

    let resp = Request::get(&url).send().await.map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch articles: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

fn build_articles_url(category: Option<&str>) -> String {
    match category {
        Some(cat) => format!("/api/guides/articles?category={cat}"),
        None => "/api/guides/articles".to_string(),
    }
}

/// Fetch a single article by slug.
pub async fn fetch_article(slug: &str) -> Result<WikiArticleDetail, String> {
    let resp = Request::get(&format!("/api/guides/articles/{slug}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status() == 404 {
        return Err("Article not found".to_string());
    }

    if !resp.ok() {
        return Err(format!("Failed to fetch article: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

/// Create a new article.
pub async fn create_article(req: &CreateArticleRequest) -> Result<WikiArticleDetail, String> {
    let resp = Request::post("/api/guides/articles")
        .json(req)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to create article: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

/// Update an existing article.
pub async fn update_article(
    slug: &str,
    req: &UpdateArticleRequest,
) -> Result<WikiArticleDetail, String> {
    let resp = Request::put(&format!("/api/guides/articles/{slug}"))
        .json(req)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to update article: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct UploadResponse {
    url: String,
}

/// Upload an image file and return its URL.
pub async fn upload_image(file: web_sys::File) -> Result<String, String> {
    let form_data =
        web_sys::FormData::new().map_err(|_| "Failed to create FormData".to_string())?;
    form_data
        .append_with_blob_and_filename("file", &file, &file.name())
        .map_err(|_| "Failed to append file".to_string())?;

    let resp = Request::post("/api/guides/upload")
        .body(form_data)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;

    match resp.status() {
        413 => Err("Image too large (max 5 MB)".to_string()),
        415 => Err("Unsupported file type (use JPEG, PNG, GIF, or WebP)".to_string()),
        403 => Err("No permission to upload".to_string()),
        s if s >= 400 => Err(format!("Upload failed: {s}")),
        _ => {
            let body: UploadResponse = resp.json().await.map_err(|e| e.to_string())?;
            Ok(body.url)
        }
    }
}

/// Fetch revision history for an article.
pub async fn fetch_revisions(slug: &str) -> Result<Vec<WikiRevision>, String> {
    let resp = Request::get(&format!("/api/guides/articles/{slug}/revisions"))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch revisions: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::build_articles_url;

    #[test]
    fn build_articles_url_without_category_uses_base_route() {
        assert_eq!(build_articles_url(None), "/api/guides/articles");
    }

    #[test]
    fn build_articles_url_with_category_adds_query_param() {
        assert_eq!(
            build_articles_url(Some("guides")),
            "/api/guides/articles?category=guides"
        );
    }
}
