use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub display: Display,
    pub network: Network,
    pub style: Style,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub icons: bool,
    pub colors: bool,
    pub cpu: Threshold,
    pub memory: Threshold,
    pub swap: Threshold,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            icons: false,
            colors: false,
            cpu: Threshold {
                yellow: 70.0,
                red: 90.0,
            },
            memory: Threshold {
                yellow: 80.0,
                red: 90.0,
            },
            swap: Threshold {
                yellow: 1.0,
                red: 4.0,
            },
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Threshold {
    pub yellow: f64,
    pub red: f64,
}

impl Threshold {
    pub fn validate(&self, maximum: Option<f64>) -> Result<(), String> {
        if !self.yellow.is_finite()
            || !self.red.is_finite()
            || self.yellow < 0.0
            || self.yellow >= self.red
            || maximum.is_some_and(|maximum| self.red > maximum)
        {
            return Err(format!(
                "thresholds must be finite, nonnegative, yellow < red{}",
                if maximum.is_some() {
                    ", and at most 100%"
                } else {
                    ""
                }
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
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

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    pub mode: NetworkMode,
    pub interface: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    #[default]
    Auto,
    Manual,
}

impl Config {
    pub fn new_configuration() -> Self {
        let mut config = Self::default();
        config.display.swap = true;
        config.display.network = true;
        config.style.colors = true;
        config
    }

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
        for (name, threshold, maximum) in [
            ("CPU", &self.style.cpu, Some(100.0)),
            ("MEM", &self.style.memory, Some(100.0)),
            ("SWP", &self.style.swap, None),
        ] {
            threshold
                .validate(maximum)
                .map_err(|error| format!("{name} {error}"))?;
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

pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    config.validate()?;
    let text = toml::to_string_pretty(config).map_err(|error| error.to_string())?;
    let parent = path.parent().ok_or("configuration path has no parent")?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let temporary = parent.join(format!(
        ".sysline-{}-{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| error.to_string())?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result.map_err(|error: std::io::Error| format!("{}: {error}", path.display()))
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

    #[test]
    fn style_is_opt_in_and_missing_thresholds_keep_the_metric_defaults() {
        let legacy = Config::default();
        assert!(!legacy.style.icons && !legacy.style.colors);
        let config = Config::parse("[style]\nicons=true\ncolors=true\n").unwrap();
        assert!(config.style.icons && config.style.colors);
        assert_eq!(
            config.style.cpu,
            super::Threshold {
                yellow: 70.0,
                red: 90.0
            }
        );
        assert_eq!(
            config.style.memory,
            super::Threshold {
                yellow: 80.0,
                red: 90.0
            }
        );
        assert_eq!(
            config.style.swap,
            super::Threshold {
                yellow: 1.0,
                red: 4.0
            }
        );
    }

    #[test]
    fn style_thresholds_reject_reversed_out_of_range_and_nonfinite_values() {
        for (metric, yellow, red) in [
            ("cpu", "90", "70"),
            ("memory", "90", "90"),
            ("cpu", "-1", "90"),
            ("memory", "80", "101"),
            ("swap", "-1", "4"),
            ("swap", "1", "inf"),
            ("swap", "nan", "4"),
        ] {
            let text = format!("[style.{metric}]\nyellow={yellow}\nred={red}\n");
            assert!(Config::parse(&text).is_err(), "accepted {text:?}");
        }
        Config::parse("[style.cpu]\nyellow=0\nred=100\n[style.swap]\nyellow=0\nred=12.5\n")
            .unwrap();
    }

    #[test]
    fn saved_configuration_roundtrips_and_failed_updates_preserve_the_destination() {
        let root = std::env::temp_dir().join(format!(
            "sysline-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = root.join("sysline/config.toml");
        let mut config = Config::default();
        super::save(&path, &config).unwrap();
        config.display.swap = true;
        config.style.icons = true;
        super::save(&path, &config).unwrap();
        assert_eq!(super::read(&path).unwrap(), Some(config.clone()));
        let previous = std::fs::read(&path).unwrap();
        config.style.cpu.red = config.style.cpu.yellow;
        assert!(super::save(&path, &config).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), previous);
        config.style.cpu.red = 90.0;
        let directory = root.join("blocked");
        std::fs::create_dir(&directory).unwrap();
        std::fs::write(directory.join("original"), "unchanged").unwrap();
        assert!(super::save(&directory, &config).is_err());
        assert_eq!(
            std::fs::read_to_string(directory.join("original")).unwrap(),
            "unchanged"
        );
        assert!(!std::fs::read_dir(&root).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        }));
        std::fs::remove_dir_all(root).unwrap();
    }
}
