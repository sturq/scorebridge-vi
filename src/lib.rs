//! Scorebridge VI: route the game's existing music stations to an offline index.
#[cfg(windows)]
mod native;

use radio_core::metadata::{read_track_meta, TrackMeta};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const STATIONS: usize = 22;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    replace_all_music: bool,
    default: String,
    #[serde(default)]
    stations: BTreeMap<String, String>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    #[serde(default = "normal_volume")]
    volume: f32,
}
fn normal_volume() -> f32 {
    0.8
}

#[derive(Deserialize)]
struct Record {
    path: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    favorite: bool,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    artists: Vec<String>,
    #[serde(default)]
    album: String,
}
#[derive(Deserialize)]
struct Playlist {
    name: String,
    #[serde(default)]
    display_name: String,
    tracks: Vec<usize>,
}
#[derive(Deserialize)]
struct Library {
    version: u8,
    songs: Vec<Record>,
    #[serde(default)]
    playlists: Vec<Playlist>,
}

fn song_path(root: &Path, index: usize, raw: &str) -> Option<PathBuf> {
    if raw.contains(['\\', ':', '\0']) || raw.split('/').any(|p| matches!(p, "" | "." | "..")) {
        return None;
    }
    let ext = Path::new(raw).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(
        ext.as_str(),
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "aac" | "m4a"
    ) {
        return None;
    }
    for part in raw.split('/') {
        let stem = part.split('.').next()?.trim().to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
        {
            return None;
        }
        if part.ends_with(['.', ' ']) || part.contains(['?', '*', '"', '<', '>', '|']) {
            return Some(root.join("Special").join(format!("{index:06}.{ext}")));
        }
    }
    Some(root.join("Music").join(raw))
}

// Catalog text is plain text, never Scaleform markup or GTA control codes.
fn plain(s: &str) -> String {
    s.chars()
        .take(256)
        .map(|c| match c {
            '<' => '(',
            '>' => ')',
            '~' => '-',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

struct Routes {
    files: Vec<PathBuf>,
    info: Vec<TrackMeta>,
    labels: [String; STATIONS],
    by_station: [Vec<usize>; STATIONS],
    volume: f32,
}
impl Routes {
    fn parse(root: &Path, config: &str, data: &[u8]) -> Option<Self> {
        let cfg: Settings = toml::from_str(config.trim_start_matches('\u{feff}')).ok()?;
        let lib: Library = serde_json::from_slice(data).ok()?;
        if lib.version != 1
            || lib.songs.is_empty()
            || lib.songs.len() > 250_000
            || !(0.01..=1.0).contains(&cfg.volume)
        {
            return None;
        }
        for key in cfg.stations.keys() {
            let n: usize = key.strip_prefix("radio_")?.parse().ok()?;
            if !(1..=STATIONS).contains(&n) || key != &format!("radio_{n}") {
                return None;
            }
        }
        let files = lib
            .songs
            .iter()
            .enumerate()
            .map(|(i, s)| song_path(root, i, &s.path))
            .collect::<Option<Vec<_>>>()?;
        let mut labels: [String; STATIONS] = std::array::from_fn(|_| String::new());
        let mut by_station = std::array::from_fn(|_| Vec::new());
        for (i, dst) in by_station.iter_mut().enumerate() {
            let choice = cfg
                .stations
                .get(&format!("radio_{}", i + 1))
                .map(String::as_str)
                .unwrap_or(if cfg.replace_all_music {
                    &cfg.default
                } else {
                    "original"
                });
            if choice == "original" {
                continue;
            }
            let fallback = match choice {
                "shuffle" => "All songs",
                "favorites" => "Favorites",
                _ => choice.split_once(':')?.1,
            };
            labels[i] = plain(cfg.labels.get(choice).map_or(fallback, String::as_str));
            if labels[i].is_empty() {
                labels[i] = plain(fallback);
            }
            if let Some(name) = choice.strip_prefix("playlist:") {
                let mut lists = lib
                    .playlists
                    .iter()
                    .filter(|l| !name.is_empty() && l.name == name);
                if let Some(list) = lists.next() {
                    if lists.next().is_some()
                        || list.tracks.len() > 250_000
                        || list.tracks.iter().any(|&k| k >= files.len())
                    {
                        return None;
                    }
                    let label = plain(&list.display_name);
                    if !label.is_empty() && !cfg.labels.contains_key(choice) {
                        labels[i] = label;
                    }
                    dst.clone_from(&list.tracks);
                }
                continue;
            }
            let (kind, name) = choice.split_once(':').unwrap_or((choice, ""));
            for (id, song) in lib.songs.iter().enumerate() {
                let keep = match kind {
                    "shuffle" if choice == kind => true,
                    "favorites" if choice == kind => song.favorite,
                    "artist" if !name.is_empty() => song.artists.iter().any(|s| s == name),
                    "genre" if !name.is_empty() => song.genres.iter().any(|s| s == name),
                    "album" if !name.is_empty() => song.album == name,
                    _ => return None,
                };
                if keep {
                    dst.push(id);
                }
            }
        }
        let info = lib
            .songs
            .into_iter()
            .map(|song| {
                let artist = if song.artist.trim().is_empty() {
                    song.artists.join(", ")
                } else {
                    song.artist
                };
                TrackMeta {
                    title: plain(&song.title),
                    artist: plain(&artist),
                }
            })
            .collect();
        Some(Self {
            files,
            labels,
            info,
            by_station,
            volume: cfg.volume,
        })
    }
    fn metadata(&self, id: usize) -> TrackMeta {
        let mut meta = self.info[id].clone();
        if meta.title.is_empty() || meta.artist.is_empty() {
            let tags = read_track_meta(&self.files[id]);
            if meta.title.is_empty() {
                meta.title = plain(&tags.title);
            }
            if meta.artist.is_empty() {
                meta.artist = plain(&tags.artist);
            }
        }
        meta
    }
    fn enabled(&self, index: usize, talk: bool) -> bool {
        !talk && self.by_station.get(index).is_some_and(|v| !v.is_empty())
    }
    fn shuffle(&mut self, seed: u64) {
        let mut x = seed | 1;
        for list in &mut self.by_station {
            for i in (1..list.len()).rev() {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                list.swap(i, x as usize % (i + 1));
            }
        }
    }
}

// A source becomes visible only after its new generation has reached the mixer.
fn playing<const N: usize>(
    tuned: [Option<usize>; N],
    queued: [Option<usize>; N],
    delivered: [bool; N],
) -> [Option<usize>; STATIONS] {
    let mut tracks = [None; STATIONS];
    for i in 0..N {
        if let (Some(station), Some(id), true) = (tuned[i], queued[i], delivered[i]) {
            if let Some(slot) = tracks.get_mut(station) {
                slot.get_or_insert(id);
            }
        }
    }
    tracks
}

#[derive(Default)]
struct Channel {
    station: Option<usize>,
    next: usize,
    failures: usize,
}
#[derive(PartialEq, Debug)]
enum Change {
    Keep,
    Release,
    Play(usize),
}
impl Channel {
    fn step(
        &mut self,
        station: Option<usize>,
        routes: &Routes,
        ended: bool,
        failed: bool,
    ) -> Change {
        let current = station.filter(|&n| routes.enabled(n, false));
        if self.station != current {
            *self = Self {
                station: current,
                ..Self::default()
            };
            if current.is_none() {
                return Change::Release;
            }
        } else if !ended || self.station.is_none() {
            return Change::Keep;
        } else if failed {
            self.failures += 1;
        } else {
            self.failures = 0;
        }
        let songs = &routes.by_station[current.unwrap()];
        // Stop retrying an empty/unmounted share until the next retune.
        if self.failures >= songs.len().min(4) {
            return Change::Release;
        }
        let id = songs[self.next];
        self.next = (self.next + 1) % songs.len();
        Change::Play(id)
    }
}

#[cfg(test)]
mod tests;
