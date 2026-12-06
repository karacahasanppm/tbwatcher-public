//! Item catalog via Steam's live market search (DESIGN.md §10). v1 searches Steam's index for
//! discovery rather than enumerating every listing: live search is lighter and politer, and full
//! offline enumeration is deferred. The seam stays so a cached/enumerated provider can replace it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::market::{MarketError, SteamClient, APPID};

/// One marketable item, as the UI and the persisted watchlist need it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub market_hash_name: String,
    pub name: String,
    pub icon_url: String,
    pub item_type: String,
    pub name_color: Option<String>,
}

pub struct SteamCatalog {
    steam: Arc<SteamClient>,
}

impl SteamCatalog {
    pub fn new(steam: Arc<SteamClient>) -> Self {
        Self { steam }
    }

    /// Steam's redesigned market (Nov 2026) dropped `search/render` for this query action — the same
    /// call its own search box makes: the search as JSON in `qp`, the reply wrapped in `data`.
    pub async fn search(&self, query: &str, count: u32) -> Result<Vec<CatalogItem>, MarketError> {
        let qp = serde_json::json!([{
            "appid": APPID.parse::<u32>().expect("APPID is numeric"),
            "filters": {},
            "price": { "eCurrency": 1 },
            "accessoryFilters": {},
            "strQuery": query,
            "sort": 5, // trending, Steam's default
            "direction": 2,
            "start": 0,
            "count": count,
        }])
        .to_string();
        let req = self
            .steam
            .get("https://steamcommunity.com/market/actions")
            .header("x-valve-request-type", "queryAction")
            .query(&[("q", "Search"), ("qp", qp.as_str())]);
        let resp: SearchResponse = self.steam.send_json(req).await?;
        Ok(resp
            .data
            .results
            .into_iter()
            .map(|r| r.asset_description.into())
            .collect())
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    data: SearchData,
}

#[derive(Deserialize)]
struct SearchData {
    results: Vec<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    asset_description: AssetDescription,
}

#[derive(Deserialize)]
struct AssetDescription {
    name: String,
    icon_url: String,
    #[serde(rename = "type")]
    item_type: String,
    name_color: Option<String>,
    market_hash_name: String,
}

impl From<AssetDescription> for CatalogItem {
    fn from(a: AssetDescription) -> Self {
        CatalogItem {
            market_hash_name: a.market_hash_name,
            name: a.name,
            icon_url: a.icon_url,
            item_type: a.item_type,
            name_color: a.name_color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_recorded_search_into_catalog_items() {
        let resp: SearchResponse =
            serde_json::from_str(include_str!("../../fixtures/search-soulstone.json"))
                .expect("fixture should parse");
        let items: Vec<CatalogItem> = resp
            .data
            .results
            .into_iter()
            .map(|r| r.asset_description.into())
            .collect();

        assert_eq!(items.len(), 7);
        assert!(items
            .iter()
            .any(|i| i.market_hash_name == "Soulstone - Torment"));
        assert_eq!(items[0].item_type, "Soulstone");
    }
}
