use phoenix_host::AppHost;

use crate::state::{Prefs, SettingsState};

pub trait SettingsHost: AppHost<Prefs = Prefs, Settings = SettingsState> {}

impl<T: AppHost<Prefs = Prefs, Settings = SettingsState>> SettingsHost for T {}
