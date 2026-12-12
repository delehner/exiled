//! Game icons for the overlay: `get_icon` answers with a `data:` URL of an image on GGG's
//! CDN, from the app's icon cache (`crates/icons`). The frontend calls it only for the
//! views that show an icon, one at a time, and falls back to its own glyph on any error.
//! Only the icon's URL leaves the app, in a plain GET to the CDN it names.

use std::sync::Arc;

#[tauri::command]
pub async fn get_icon(
    cache: tauri::State<'_, Arc<icons::IconCache>>,
    url: String,
) -> Result<String, String> {
    let cache = cache.inner().clone();
    cache.get(&url).await.map_err(|e| e.to_string())
}
