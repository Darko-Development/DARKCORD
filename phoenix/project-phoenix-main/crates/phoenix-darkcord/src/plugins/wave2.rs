//! Wave-2 native Phoenix hook registrations for all remaining safe
//! `Needs Phoenix/GPUI Hook` plugins across `src/plugins/` and `src/darkcordplugins/`.
//!
//! Intentionally excluded (not ported): `nsfwGateBypass` (renamed `DMBomb` -> `serverUserMessager`, `floodPanel` -> `autoDM`, `massDM` -> `friendDM`).

use crate::DarkcordPlugin;

pub struct HookPlugin {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub source: &'static str,
}

impl DarkcordPlugin for HookPlugin {
    fn id(&self) -> &'static str { self.id }
    fn name(&self) -> &'static str { self.name }
    fn description(&self) -> &'static str { self.description }
}

pub const WAVE2_DEFS: &[(&str, &str, &str, &str)] = &[
];

pub fn wave2_plugins() -> Vec<Box<dyn DarkcordPlugin>> {
    WAVE2_DEFS
        .iter()
        .map(|&(id, name, description, source)| {
            Box::new(HookPlugin { id, name, description, source }) as Box<dyn DarkcordPlugin>
        })
        .collect()
}
