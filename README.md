# Scorebridge VI

![Illustrated dashboard at sunset, switching between two personal music collections](docs/hero.gif)

**Keep the radio wheel. Bring your own tracks.** Scorebridge VI maps the existing music stations in GTA VI to local songs. Tune in with the game's controls, switch stations or turn the radio off. No F9 window, trainer, external player or streaming account.

[Download](https://github.com/sturq/scorebridge-vi/releases/latest) · [Install](#install) · [Station settings](#station-settings) · [Build](#build)

## In the driver's seat

| Choose a station | Back in the car |
|:---:|:---:|
| [![The native radio selector with Emotion 98.3 selected](docs/wheel.jpg)](docs/wheel.jpg) | [![Back in the pickup with no separate player window](docs/drive.jpg)](docs/drive.jpg) |

Both screenshots are from the same offline session. The original HUD still shows the game's track title, not your local file's name. To check the audio separately, I used an alternating 661/997 Hz test track and recorded the game's stereo output. The signal was present with the radio on and absent with it off.

## What changes

The plug-in uses the game's radio mixer, not a second audio output. A music station can play your whole library, favorites, a playlist, a genre, an album or an artist. Up to eight active radio channels have independent decoders. Station names and artwork stay original. The illustrations show the idea, not a replacement dashboard.

The scope is **native radio music**. `replace_all_music` means all eligible music stations. It doesn't intercept the final game mix, story score, menu themes, dialogue or standalone sound effects. A world speaker or earbud has to use the same radio channels to be eligible. Talk stations and Radio Off stay with the game.

## Install

For offline story mode, GTA VI build **1.0.2.1**, **LarpCity 1.3.1 x64** and [VI-DLL-Loader](https://github.com/outcome/VI-DLL-Loader/releases/tag/v0.1.0). Not a console mod.

1. Close the game. Keep a backup of your runner. Use the existing DLL loader; don't overwrite a different loader or install another radio replacement alongside this one.
2. Put `ScorebridgeVI.dll` in `DLL_Loader/dlls/` beside the other plug-ins. Create `Scorebridge/Music/` next to it. Copy `Scorebridge.example.toml` to `Scorebridge/Scorebridge.toml`.
3. Add local tracks you have the right to use. Each top-level folder becomes a playlist, including its subfolders. Use `Favorites` for starred tracks. For example:

```text
DLL_Loader/dlls/
  ScorebridgeVI.dll
  Scorebridge/
    Scorebridge.toml
    Music/
      Favorites/
        Skyline.mp3
      Night Drive/
        Album/
          After Hours.flac
```

4. From `DLL_Loader/dlls/`, run `python3 -I /path/to/index.py Scorebridge` with Python 3.11+. On Windows use `py -3 -I C:\path\to\index.py Scorebridge`. This creates `Scorebridge/Library.json`. Move an old index aside before rebuilding; the indexer refuses to overwrite one.
5. Start a fresh game session. Use the normal radio wheel. No additional key binding is required. Restart the game after changing the settings or index.

The plug-in needs read access only. Keep the index, settings and media private. Do not put links to other directories in the music tree.

## Station settings

```toml
replace_all_music = true
default = "shuffle"
volume = 0.8

[stations]
radio_1 = "favorites"
radio_2 = "playlist:Night Drive"
radio_3 = "original"
```

`radio_1` through `radio_22` refer to **one-based native table entries**, not positions clockwise on the wheel. The game may hide some entries. `false` for `replace_all_music` opts in only the stations you list. `original` leaves a station alone. Volume is a multiplier from 0.01 to 1.0. Collections are shuffled once at startup. An empty selection keeps the original song. The game retains the audio channel when a replacement frame isn't available.

![Illustration of songs moving from a playlist to a station](docs/playlist-to-station.gif)

### Using an existing library index

A version 1 JSON index can also carry `genre:`, `artist:` and `album:` selections. These need metadata; the simple folder indexer does not guess it. Paths are relative to `Music/`. Playlist entries are zero-based song numbers. Names must match exactly.

```json
{
  "version": 1,
  "songs": [{"path": "Favorites/Skyline.mp3", "favorite": true,
             "genres": ["Synth"], "album": "Night Lights", "artists": ["Example"]}],
  "playlists": [{"name": "Night Drive", "tracks": [0]}]
}
```

### Diagnostics and removal

`%TEMP%/ScorebridgeVI.log` records startup stages, native table numbers and delivered PCM blocks, not song names or paths. If a folder is unavailable, retune after restoring access. To uninstall, close the game and move **only** `ScorebridgeVI.dll` outside the loader directory. Your music, saves and other mods can stay in place.

## Build

Use Rust 1.94, Python 3.11+, MinGW-w64 and the Windows GNU Rust target. Start from a clean checkout. Download the pinned [upstream source archive](https://github.com/THEO1761/gta6-custom-radio/archive/1e8f1c8a11232379428bf525329f16b32dc57571.tar.gz). `prepare.py` verifies the selected source files before adapting the mixer for independent radio channels. It does not execute upstream installers.

```sh
python3 -I prepare.py /path/to/upstream.tar.gz
cargo fetch --locked
cargo test --frozen -p scorebridge-vi --lib
cargo build --frozen -p scorebridge-vi --release --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/scorebridge_vi.dll ScorebridgeVI.dll
```

## Credits

Based on the audio and station libraries of [THEO1761/GTA6 Custom Radio](https://github.com/THEO1761/gta6-custom-radio/tree/v0.1.0). Thanks to the upstream contributors. [MIT license](LICENSE) · [Notices](NOTICE)

Independent fan project. No game files, commercial tracks or credentials are distributed.
