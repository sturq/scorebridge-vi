# Scorebridge VI

[![GTA VI radio wheel: Night Drive, Monkeys Spinning Monkeys, Kevin MacLeod](docs/monkeys-spinning-monkeys-detail.jpg)](docs/monkeys-spinning-monkeys.jpg)

**Keep the radio wheel. Bring your own tracks.** Scorebridge VI maps the existing music stations in GTA VI to local songs. Tune in with the game's controls, switch stations or turn the radio off. No F9 window, trainer, external player or streaming account.

[**0.2.0 preview · Now Playing**](https://github.com/sturq/scorebridge-vi/releases/tag/v0.2.0) · [Stable download](https://github.com/sturq/scorebridge-vi/releases/latest) · [Install](#install) · [Station settings](#station-settings) · [Build](#build)

## Now playing on the wheel

**Version 0.2.0** shows the collection, song title and artist below the selected station. The screenshots here show three published songs in the native radio wheel. Click any close-up to see the full game window.

| Coast Road | City Lights |
|:---:|:---:|
| [![V-Rock selected: Sneaky Snitch by Kevin MacLeod](docs/sneaky-snitch-detail.jpg)](docs/sneaky-snitch.jpg) | [![VCRR selected: Carefree by Kevin MacLeod](docs/carefree-detail.jpg)](docs/carefree.jpg) |
| **Sneaky Snitch** · Kevin MacLeod | **Carefree** · Kevin MacLeod |

**Where do the names come from?** The three MP3s had numbered filenames. Their index contained only the paths and playlist assignments, with no song titles or artists. Scorebridge read both fields from the embedded ID3 tags. The first line is the collection name you choose.

| Turn the radio off | Close the wheel |
|:---:|:---:|
| [![Coast Road remains selected, with OFF in place of the song and artist](docs/radio-off.jpg)](docs/radio-off.jpg) | [![Back in the pickup without a separate player window](docs/drive.jpg)](docs/drive.jpg) |
| The title and artist clear. The selected collection stays visible. | No extra player window or hotkey. |

These are offline story-mode captures, cropped and resized without adding text. The Radio Off and driving views come from earlier checks. The [0.1.0 wheel](docs/wheel.jpg) shows the original game metadata for comparison.

<details>
<summary>What the two game tests demonstrate</summary>

In 0.1.0 the stereo recording contained an alternating 661/997 Hz signal with the radio on, including after retuning, and no such signal with the radio off. The 0.2.0 preview adds a visual check: the wheel displayed the correct ID3 metadata on three stations. In the separate switch-off test the song and artist cleared on Radio Off. The stereo recording belongs to 0.1.0.

</details>

## What changes

The plug-in uses the game's radio mixer, not a second audio output. A music station can play your whole library, favorites, a playlist, a genre, an album or an artist. Up to eight active radio channels have independent decoders. Station logos and positions stay the same. In 0.2.0 a mapped station shows its collection label instead of the original station name. If the game display is unavailable, the original HUD remains in place. The animated illustrations show the idea, not a replacement dashboard.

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

![Illustrated dashboard at sunset, switching between two personal music collections](docs/hero.gif)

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
             "title": "Skyline", "artist": "Pacific Lines",
             "genres": ["Synth"], "album": "Night Lights", "artists": ["Pacific Lines"]}],
  "playlists": [{"name": "Night Drive", "display_name": "After Hours", "tracks": [0]}]
}
```

`title` and `artist` are optional. If `artist` is absent, the plug-in first joins the `artists` list. For missing display fields it reads tags when the song plays. With no title tag it uses the file name without the extension. The folder indexer does not need to read tags up front.

To show a shorter collection name, use the playlist's `display_name` or add a `[labels]` table to `Scorebridge.toml`. A configured label takes precedence. The selector still refers to the **original** playlist name:

```toml
[labels]
favorites = "Starred"
"playlist:Night Drive" = "After Hours"
```

### Diagnostics and removal

`%TEMP%/ScorebridgeVI.log` records startup stages, native table numbers and delivered PCM blocks, not song names or paths. If a folder is unavailable, retune after restoring access. To uninstall, close the game and move **only** `ScorebridgeVI.dll` outside the loader directory. Your music, saves and other mods can stay in place.

## Build

Use Rust 1.94, Python 3.11+, MinGW-w64 and the Windows GNU Rust target. Start from a clean checkout. Download the pinned [upstream source archive](https://github.com/THEO1761/gta6-custom-radio/archive/1e8f1c8a11232379428bf525329f16b32dc57571.tar.gz). `prepare.py` verifies the selected source files before adapting the mixer, station display slots and playback detection. It does not execute upstream installers.

```sh
python3 -I prepare.py /path/to/upstream.tar.gz
cargo fetch --locked
cargo test --frozen -p scorebridge-vi --lib
cargo build --frozen -p scorebridge-vi --release --target x86_64-pc-windows-gnu
cp target/x86_64-pc-windows-gnu/release/scorebridge_vi.dll ScorebridgeVI.dll
```

## Credits

Music shown in the wheel: [Monkeys Spinning Monkeys](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1400011), [Sneaky Snitch](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100772) and [Carefree](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1400037) by Kevin MacLeod ([incompetech.com](https://incompetech.com/)), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The recordings were not modified and are not included.

Based on the audio and station libraries of [THEO1761/GTA6 Custom Radio](https://github.com/THEO1761/gta6-custom-radio/tree/v0.1.0). Thanks to the upstream contributors. [MIT license](LICENSE) · [Notices](NOTICE)

Independent fan project. No game files, commercial tracks or credentials are distributed.
