use config::{Config, File};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io};
use strum::{Display, EnumString};

/// Type representing all possible error variations in `config_loader` module.
#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    #[error(transparent)]
    Config(#[from] config::ConfigError),

    #[error(transparent)]
    Toml(#[from] toml::ser::Error),

    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Type representing all possible theme options for the application.
#[derive(Deserialize, Serialize, Clone, Display, EnumString)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Warm,
    Dark,
}

/// Representation of the application settings.
#[derive(Deserialize, Serialize, Clone)]
pub struct Settings {
    pub directories: Vec<String>,
    pub thumbnails_dir: Option<String>,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            directories: Vec::new(),
            thumbnails_dir: None,
            theme: Theme::Light,
        }
    }
}

impl Settings {
    const CONFIG_PATH: &'static str = "config/config.toml";

    /// Creates new settings object. First attempts to load config from the existing file,
    /// if it fails then creates new config file with the default values.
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
            .set_default("directories", default_settings.directories)?
            .set_default("thumbnails_dir", default_settings.thumbnails_dir)?
            .set_default("theme", default_settings.theme.to_string())?
            .add_source(File::with_name(Self::CONFIG_PATH))
            .build()?
            .try_deserialize()?;

        Ok(settings)
    }

    /// Saves changes to the settings into the config file.
    pub fn save(&self) -> Result<(), ConfigError> {
        let toml_content = toml::to_string_pretty(self)?;
        fs::write(Self::CONFIG_PATH, toml_content)?;
        Ok(())
    }
}
