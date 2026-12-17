use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Trigger {
    #[default]
    AltTab,
    Always,
}
#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct Config {
    pub color: String,
    pub width: i32,
    pub glow: bool,
    pub radius: i32,
    pub opacity: i32,
    pub fade_in: i32,
    pub hold: i32,
    pub fade_out: i32,
    pub corner: i32,
    pub trigger: Trigger,
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            color: "#009DFF".into(),
            width: 5,
            glow: true,
            radius: 10,
            opacity: 90,
            fade_in: 30,
            hold: 70,
            fade_out: 500,
            corner: 0,
            trigger: Trigger::AltTab,
            theme: Theme::System,
        }
    }
}

pub fn parse_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

impl Config {
    pub fn rgb(&self) -> [u8; 3] {
        parse_rgb(&self.color).unwrap_or([0, 157, 255])
    }
    pub fn parse(text: &str) -> Option<Self> {
        if text.trim().is_empty() {
            return None;
        }
        let mut c: Self = toml::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        c.width = c.width.clamp(1, 20);
        c.radius = c.radius.clamp(0, 40);
        c.opacity = c.opacity.clamp(10, 100);
        c.fade_in = c.fade_in.clamp(0, 500);
        c.hold = c.hold.clamp(0, 1000);
        c.fade_out = c.fade_out.clamp(50, 2000);
        c.corner = c.corner.clamp(0, 64);
        let [r, g, b] = c.rgb();
        c.color = format!("#{r:02X}{g:02X}{b:02X}");
        Some(c)
    }
    pub fn load() -> io::Result<Self> {
        match fs::read_to_string(folder()?.join("config.toml")) {
            Ok(s) => Self::parse(&s).ok_or_else(|| io::Error::other("配置格式错误")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let dir = folder()?;
        let tmp = dir.join(format!("config.{}.tmp", std::process::id()));
        let data = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(&tmp, data)
            .and_then(|_| fs::rename(&tmp, dir.join("config.toml")))
            .inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
    }
}

pub fn folder() -> io::Result<PathBuf> {
    let dir = PathBuf::from(
        std::env::var_os("APPDATA").ok_or_else(|| io::Error::other("找不到 APPDATA"))?,
    )
    .join("FocusPulse");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_settings() {
        let c = Config::parse("curve='EaseOut'\nwidth=7").unwrap();
        assert_eq!(c.trigger, Trigger::AltTab);
        assert_eq!((c.corner, c.width), (0, 7));
        let c = Config::parse("trigger='Always'\ncorner=80").unwrap();
        assert_eq!((c.trigger, c.corner), (Trigger::Always, 64));
        assert!(!toml::to_string(&c).unwrap().contains("curve"));
    }
    #[test]
    fn sanitize() {
        let c = Config::parse("color='中文'\nwidth=999\nfade_out=-5").unwrap();
        assert_eq!((c.rgb(), c.width, c.fade_out), ([0, 157, 255], 20, 50));
        assert!(Config::parse("[").is_none());
        assert_eq!(
            Some(Config::default()),
            Config::parse(&toml::to_string(&Config::default()).unwrap())
        );
    }
}
