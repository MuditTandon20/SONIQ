use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// Handled by the keyboard hook in hotkey.rs; every other shortcut needs a modifier.
pub const CAPS_LOCK: &str = "CapsLock";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub model: String,
    pub compute_type: String,
    pub language: String,
    pub microphone: String,
    pub shortcut: String,
    pub mode: String,
    pub remove_fillers: bool,
    pub auto_insert: bool,
    pub show_bar: bool,
    pub vad: bool,
    pub live_preview: bool,
    pub terminology: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            model: "hinglish-swift".into(),
            compute_type: "int8".into(),
            // One Hinglish model understands English, Hindi and the mix of both.
            language: "hinglish".into(),
            microphone: String::new(),
            shortcut: CAPS_LOCK.into(),
            mode: "verbatim".into(),
            remove_fillers: false,
            auto_insert: true,
            show_bar: true,
            vad: true,
            live_preview: false,
            terminology: String::new(),
        }
    }
}

impl Settings {
    /// The worker receives no language when Whisper should detect it.
    pub fn requested_language(&self) -> Option<&str> {
        (self.language != "auto").then_some(self.language.as_str())
    }

    /// General Whisper writes Hindi in its own script, so Hindi and Hinglish need a
    /// model trained to write English letters. Those models ignore other languages.
    fn model_fits_language(&self) -> bool {
        self.model.starts_with("hinglish-") == ["hi", "hinglish"].contains(&self.language.as_str())
    }

    /// Earlier versions saved any model with any language.
    fn repair_old_pairing(&mut self) {
        if self.model_fits_language() {
            return;
        }
        if self.model.starts_with("hinglish-") {
            self.language = "hinglish".into();
        } else {
            self.model = "hinglish-swift".into();
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if ![
            "tiny",
            "base",
            "small",
            "hinglish-swift",
            "hinglish-apex",
            "hinglish-prime",
        ]
        .contains(&self.model.as_str())
            || !["int8", "float32"].contains(&self.compute_type.as_str())
            || !["auto", "en", "hi", "hinglish"].contains(&self.language.as_str())
            || !["verbatim", "clean", "paragraphs"].contains(&self.mode.as_str())
        {
            return Err("Invalid model, precision, language or writing mode.".into());
        }
        if !self.model_fits_language() {
            return Err(
                "Hindi and Hinglish need a Hinglish model; other languages cannot use one.".into(),
            );
        }
        if self.microphone.len() > 512 || self.shortcut.len() > 80 || self.terminology.len() > 2000
        {
            return Err("Setting exceeds its size limit.".into());
        }
        if self.shortcut != CAPS_LOCK
            && (self.shortcut.split('+').count() < 2 || self.shortcut.contains("Escape"))
        {
            return Err("Use CapsLock, or a shortcut with a modifier such as Ctrl+Space.".into());
        }
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut settings: Self =
            serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| {
                format!(
                    "Settings are invalid. Restore or remove {}: {e}",
                    path.display()
                )
            })?;
        settings.repair_old_pairing();
        settings.validate()?;
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        self.validate()?;
        let directory = path.parent().ok_or("Settings directory missing")?;
        fs::create_dir_all(directory).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_is_caps_lock_and_existing_preferences_are_preserved() {
        assert_eq!(Settings::default().shortcut, CAPS_LOCK);
        assert!(Settings::default().validate().is_ok());
        for shortcut in ["A", "Escape", "Ctrl+Escape"] {
            let settings = Settings {
                shortcut: shortcut.into(),
                ..Settings::default()
            };
            assert!(settings.validate().is_err());
        }
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let settings = Settings {
            shortcut: "Ctrl+Shift+Space".into(),
            microphone: "Headset".into(),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        let saved = Settings::read(&path).unwrap();
        assert_eq!(saved.shortcut, "Ctrl+Shift+Space");
        assert_eq!(saved.microphone, "Headset");
    }
    #[test]
    fn atomic_settings_replace_and_validation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let mut settings = Settings::default();
        settings.save(&path).unwrap();
        settings.model = "tiny".into();
        settings.language = "en".into();
        settings.save(&path).unwrap();
        assert_eq!(Settings::read(&path).unwrap().model, "tiny");
        settings.model = "hinglish-prime".into();
        settings.language = "hi".into();
        settings.save(&path).unwrap();
        assert_eq!(Settings::read(&path).unwrap().model, "hinglish-prime");
        settings.model = "unknown".into();
        assert!(settings.save(&path).is_err());
        assert_eq!(Settings::read(&path).unwrap().model, "hinglish-prime");
    }
    #[test]
    fn automatic_language_is_omitted_and_explicit_modes_are_forwarded() {
        let mut settings = Settings {
            language: "auto".into(),
            ..Settings::default()
        };
        assert_eq!(settings.requested_language(), None);
        settings.language = "hinglish".into();
        assert_eq!(settings.requested_language(), Some("hinglish"));
    }
    #[test]
    fn hindi_and_hinglish_only_pair_with_a_hinglish_model() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        for (model, language, repaired_model, repaired_language) in [
            ("small", "hi", "hinglish-swift", "hi"),
            ("base", "hinglish", "hinglish-swift", "hinglish"),
            ("hinglish-prime", "auto", "hinglish-prime", "hinglish"),
            ("hinglish-prime", "hi", "hinglish-prime", "hi"),
            ("base", "en", "base", "en"),
            ("small", "auto", "small", "auto"),
        ] {
            let saved = Settings {
                model: model.into(),
                language: language.into(),
                ..Settings::default()
            };
            let unchanged = (model, language) == (repaired_model, repaired_language);
            assert_eq!(saved.validate().is_ok(), unchanged);
            fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
            let read = Settings::read(&path).unwrap();
            assert_eq!(read.model, repaired_model);
            assert_eq!(read.language, repaired_language);
        }
    }
    #[test]
    fn corrupt_settings_are_reported() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        fs::write(&path, "{").unwrap();
        assert!(Settings::read(&path).is_err());
    }
}
