use config::{Config, File};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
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
    #[serde(skip)]
    config_path: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            directories: Vec::new(),
            thumbnails_dir: None,
            theme: Theme::Light,
            config_path: PathBuf::new(),
        }
    }
}

impl Settings {
    // const CONFIG_PATH: &'static str = "config/config.toml";

    /// Creates new settings object. First attempts to load config from the existing file,
    /// if it fails then creates new config file with the default values.
    pub fn new(config_path: &Path) -> Result<Self, ConfigError> {
        let mut default_settings = Settings::default();
        default_settings.config_path = PathBuf::from(config_path);

        if !default_settings.config_path.exists() {
            let toml_content = toml::to_string_pretty(&default_settings)?;
            fs::write(&default_settings.config_path, toml_content)?;

            return Ok(default_settings);
        }

        let settings = Config::builder()
            .set_default("directories", default_settings.directories)?
            .set_default("thumbnails_dir", default_settings.thumbnails_dir)?
            .set_default("theme", default_settings.theme.to_string())?
            .add_source(File::from(default_settings.config_path))
            .build()?
            .try_deserialize()?;

        Ok(settings)
    }

    /// Saves changes to the settings into the config file.
    pub fn save(&self) -> Result<(), ConfigError> {
        let toml_content = toml::to_string_pretty(self)?;
        fs::write(&self.config_path, toml_content)?;
        Ok(())
    }
}
