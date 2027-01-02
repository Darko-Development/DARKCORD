//! Lightweight view-model for rendering the Darkcord Plugins panel in
//! `phoenix-settings-ui` without pulling GPUI into `phoenix-darkcord`.

use crate::manifest::{DARKCORD_PLUGIN_CATALOG, PluginStatus};
use crate::{DarkcordHost, PluginManifestEntry};

#[derive(Debug, Clone)]
pub struct PluginRow {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub enabled: bool,
    pub status: PluginStatus,
}

#[derive(Debug, Clone, Copy)]
pub struct CatalogSummary {
    pub total: usize,
    pub ported: usize,
    pub compatible: usize,
    pub needs_hook: usize,
    pub incompatible: usize,
}

pub fn summary() -> CatalogSummary {
    let mut ported = 0;
    let mut compatible = 0;
    let mut needs_hook = 0;
    let mut incompatible = 0;
    for entry in DARKCORD_PLUGIN_CATALOG {
        match entry.status {
            PluginStatus::Ported => ported += 1,
            PluginStatus::Compatible => compatible += 1,
            PluginStatus::NeedsHook => needs_hook += 1,
            PluginStatus::Incompatible => incompatible += 1,
        }
    }
    CatalogSummary {
        total: DARKCORD_PLUGIN_CATALOG.len(),
        ported,
        compatible,
        needs_hook,
        incompatible,
    }
}

pub fn rows(host: &DarkcordHost, query: &str) -> Vec<PluginRow> {
    let q = query.trim().to_ascii_lowercase();
    host.plugins()
        .iter()
        .filter(|p| {
            q.is_empty()
                || p.id().to_ascii_lowercase().contains(&q)
                || p.name().to_ascii_lowercase().contains(&q)
                || p.description().to_ascii_lowercase().contains(&q)
        })
        .map(|p| PluginRow {
            id: p.id(),
            name: p.name(),
            description: p.description(),
            enabled: host.config().is_enabled(p.id()),
            status: PluginStatus::Ported,
        })
        .collect()
}

pub fn search_catalog(query: &str, filter: Option<PluginStatus>) -> Vec<&'static PluginManifestEntry> {
    let q = query.trim().to_ascii_lowercase();
    DARKCORD_PLUGIN_CATALOG
        .iter()
        .filter(|e| filter.is_none_or(|f| e.status == f))
        .filter(|e| {
            q.is_empty()
                || e.id.to_ascii_lowercase().contains(&q)
                || e.description.to_ascii_lowercase().contains(&q)
        })
        .collect()
}
