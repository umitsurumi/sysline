use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub display: Display,
    pub network: Network,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Display {
    pub cpu: bool,
    pub memory: bool,
    pub swap: bool,
    pub network: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            cpu: true,
            memory: true,
            swap: false,
            network: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    pub mode: NetworkMode,
    pub interface: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    #[default]
    Auto,
    Manual,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(self.display.cpu || self.display.memory || self.display.swap || self.display.network) {
            return Err("at least one metric must be enabled".to_string());
        }
        if self.network.mode == NetworkMode::Manual
            && self
                .network
                .interface
                .as_deref()
                .is_none_or(|name| name.trim().is_empty() || name.contains('\0'))
        {
            return Err("manual network mode requires an interface name".to_string());
        }
        Ok(())
    }
}

pub fn path() -> Result<PathBuf, String> {
    if let Some(base) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        let base = PathBuf::from(base);
        if !base.is_absolute() {
            return Err("XDG_CONFIG_HOME must be an absolute path".to_string());
        }
        return Ok(base.join("sysline/config.toml"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/sysline/config.toml"))
        .ok_or_else(|| "HOME is not set; cannot locate configuration".to_string())
}

pub fn read(path: &Path) -> Result<Option<Config>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Config::parse(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Display};

    #[test]
    fn reads_metric_switches_with_legacy_defaults_for_omitted_fields() {
        let config = Config::parse("[display]\ncpu = false\nswap = true\n").unwrap();
        assert_eq!(
            config.display,
            Display {
                cpu: false,
                memory: true,
                swap: true,
                network: false,
            }
        );
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(!Config::default().display.swap);
        assert!(!Config::default().display.network);
    }

    #[test]
    fn rejects_an_empty_status_line_and_unknown_or_wrongly_typed_settings() {
        for text in [
            "[display]\ncpu = false\nmemory = false\nswap = false\n",
            "[display]\nmemroy = true\n",
            "[display]\nswap = 'yes'\n",
            "unrecognized = true\n",
            "[display\n",
        ] {
            assert!(Config::parse(text).is_err(), "accepted {text:?}");
        }
    }

    #[test]
    fn network_can_be_the_only_metric_and_manual_mode_requires_one_name() {
        let prefix = "[display]\ncpu=false\nmemory=false\nnetwork=true\n";
        let auto = Config::parse(prefix).unwrap();
        assert_eq!(auto.network.mode, super::NetworkMode::Auto);
        let manual = Config::parse(&format!(
            "{prefix}[network]\nmode='manual'\ninterface='en0'\n"
        ))
        .unwrap();
        assert_eq!(manual.network.interface.as_deref(), Some("en0"));
        for network in [
            "mode='manual'",
            "mode='manual'\ninterface=' '",
            "mode='other'",
            "mode='manual'\ninterface=['en0','en1']",
        ] {
            assert!(Config::parse(&format!("{prefix}[network]\n{network}\n")).is_err());
        }
    }
}
