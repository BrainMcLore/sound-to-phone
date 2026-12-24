//! `key=value` lines in %LOCALAPPDATA%\SoundToPhone\settings.txt

use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct Settings(BTreeMap<String, String>);

fn file() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("SoundToPhone").join("settings.txt")
}

fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

impl Settings {
    pub fn load() -> Self {
        Self(parse(&std::fs::read_to_string(file()).unwrap_or_default()))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: &str, value: &str) {
        self.0.insert(key.into(), value.into());
        let text: String = self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        // Losing preferences is not worth interrupting the sound.
        let _ = std::fs::create_dir_all(file().parent().expect("has a folder"));
        let _ = std::fs::write(file(), text);
    }
}
