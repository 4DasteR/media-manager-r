use config::{Config, File};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io};
use strum::{Display, EnumString};

#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    #[error(transparent)]
    Config(#[from] config::ConfigError),

    #[error(transparent)]
    Toml(#[from] toml::ser::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Deserialize, Serialize, Clone, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Warm,
    Dark,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Settings {
    pub directories: Vec<String>,
    pub page_size: u64,
    pub thumbnails_dir: Option<String>,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            directories: Vec::new(),
            page_size: 12,
            thumbnails_dir: None,
            theme: Theme::Light,
        }
    }
}

impl Settings {
    const CONFIG_PATH: &'static str = "config/config.toml";

    pub fn new() -> Result<Self, ConfigError> {
        let config_path = Path::new(Self::CONFIG_PATH);
        let default_settings = Settings::default();

        if !config_path.exists() {
            if let Some(parent) = config_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let toml_content = toml::to_string_pretty(&default_settings)?;
            fs::write(config_path, toml_content)?;

            return Ok(default_settings);
        }

        let settings = Config::builder()
            .set_default("page_size", default_settings.page_size)?
            .set_default("directories", default_settings.directories)?
            .set_default("thumbnails_dir", default_settings.thumbnails_dir)?
            .set_default("theme", default_settings.theme.to_string())?
            .add_source(File::with_name(Self::CONFIG_PATH))
            .build()?
            .try_deserialize()?;

        Ok(settings)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let toml_content = toml::to_string_pretty(self)?;
        fs::write(Self::CONFIG_PATH, toml_content)?;
        Ok(())
    }
}
