//! Ordinary DLL plug-in loaded by the game's mod loader. No controller proxy.
use super::{Change, Channel, Routes};
use game_hooks::{
    audio_hook::RadioAudioHook,
    is_talk_station_hash,
    sigscan::find_game_module,
    stations::{ActivatedSlot, ActivatedSlots, HookStatus, StationTableHook},
    HudMetadataHook, StockSkipController, CUSTOM_ARTIST_HASHES, CUSTOM_TITLE_HASHES,
};
use radio_core::decoder::{AudioConsumer, AudioPipeline};
use std::{
    ffi::{c_void, OsString},
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    thread::sleep,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HMODULE},
    System::{
        LibraryLoader::GetModuleFileNameW, SystemServices::DLL_PROCESS_ATTACH,
        Threading::CreateThread,
    },
};

const CHANNELS: usize = 8;

fn bounded(file: PathBuf, max: u64) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    File::open(file)
        .ok()?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > max {
        None
    } else {
        Some(bytes)
    }
}

fn run(module: HMODULE) -> Option<()> {
    let process = std::env::current_exe().ok()?;
    if !process
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("larp.exe")
    {
        return None;
    }
    let mut path = vec![0u16; 32768];
    let count =
        unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    if count == 0 || count == path.len() {
        return None;
    }
    let dll = PathBuf::from(OsString::from_wide(&path[..count]));
    let root = dll.parent()?.join("Scorebridge");
    let mut log = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(std::env::temp_dir().join("ScorebridgeVI.log"))
        .ok();
    macro_rules! note { ($($arg:tt)*) => { if let Some(f) = log.as_mut() { let _ = writeln!(f, $($arg)*); } }; }
    note!(
        "Scorebridge VI {}: loading settings",
        env!("CARGO_PKG_VERSION")
    );
    let config = bounded(root.join("Scorebridge.toml"), 65536)?;
    let index = bounded(root.join("Library.json"), 128 << 20)?;
    let mut routes = Routes::parse(&root, std::str::from_utf8(&config).ok()?, &index)?;
    drop(index);
    routes.shuffle(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos() as u64,
    );
    if !routes.by_station.iter().any(|v| !v.is_empty()) {
        return None;
    }
    note!("Index ready, waiting for radio");
    let mut matched = false;
    let (module, resolved) = (0..180)
        .find_map(|_| {
            sleep(Duration::from_secs(1));
            let game = find_game_module()?;
            matched = true;
            match StationTableHook::probe_module(&game) {
                HookStatus::Active(globals) => Some((game, globals)),
                _ => None,
            }
        })
        .or_else(|| {
            note!("No compatible game module (found candidate: {matched})");
            None
        })?;
    note!("Game ready, waiting for native station table");
    // Cold shader compilation and the account picker can hold startup for minutes.
    // Waiting here costs only two read-only snapshots per second, never blocks the game.
    let (stations, mixer) = (0..3600).find_map(|_| {
        sleep(Duration::from_secs(1));
        let stations = StationTableHook::snapshot_stations(&resolved)?;
        let mixer = StationTableHook::snapshot_submix_indices(&resolved)?;
        if stations.num_stations < super::STATIONS as i32
            || !mixer.slots.iter().any(|s| s.radio_s >= 0)
        {
            return None;
        }
        Some((stations, mixer))
    })?;
    // These are read-only descriptors for the poller. Never call activate/restore:
    // the stock station table, order, DJ and transport remain game-owned.
    let watched = ActivatedSlots {
        mgr_ptr: stations.mgr_ptr,
        orig_num_visible: stations.num_visible,
        unlocked_hidden: None,
        slots: stations
            .stations
            .iter()
            .filter(|s| {
                s.name_hash != 0 && routes.enabled(s.idx, is_talk_station_hash(s.name_hash))
            })
            .map(|s| ActivatedSlot {
                custom_slot_idx: s.idx,
                station_index: s.idx,
                station_ptr: s.station_ptr,
                settings_ptr: s.settings_ptr,
                name_hash: s.name_hash,
                orig_flags: s.flags,
                orig_wheel_order: s.wheel_order,
            })
            .collect(),
    };
    if watched.slots.is_empty() {
        return None;
    }
    let slots: Vec<_> = mixer
        .slots
        .iter()
        .filter(|s| s.radio_s >= 0)
        .map(|s| (s.slot, s.radio_dj_sc, s.radio_dsp, s.radio_m, s.radio_s))
        .collect();
    let mut consumers: [Option<AudioConsumer>; CHANNELS] = std::array::from_fn(|_| None);
    let pipes: [AudioPipeline; CHANNELS] = std::array::from_fn(|i| {
        let (p, c) = AudioPipeline::spawn();
        p.set_volume(routes.volume);
        consumers[i] = Some(c);
        p
    });
    let hook = RadioAudioHook::install(&module, &slots, consumers)
        .ok()
        .or_else(|| {
            note!("Mixer unavailable; leaving audio to game");
            None
        })?;
    // Match each native station's own track. Never use the first active channel:
    // a radio on the street and the current car can both be active.
    let display = StockSkipController::install(module.base, module.image_size)
        .ok()
        .and_then(|tracks| {
            let hud = HudMetadataHook::install(module.base, module.image_size).ok()?;
            if !hud.has_inner_track_hash_hooks() {
                return None;
            }
            let entries = StationTableHook::snapshot_station_ui_entries(watched.mgr_ptr);
            let report = hud.configure_station_ui_entries(&entries);
            note!(
                "Display ready: {} stations, {:?}",
                watched.slots.len(),
                report.detected_name_field
            );
            for station in &watched.slots {
                let id = station.station_index;
                hud.bind_slot_hashes(
                    id,
                    station.name_hash,
                    Some(CUSTOM_TITLE_HASHES[id]),
                    Some(CUSTOM_ARTIST_HASHES[id]),
                );
                hud.update_slot_display(id, &routes.labels[id], &Default::default(), None);
            }
            Some((hud, tracks))
        });
    if display.is_none() {
        note!("Native display unavailable; keeping original HUD");
    }
    let mut queued = [None; CHANNELS];
    let mut shown = [None; super::STATIONS];
    let poller = StationTableHook::new(Some(resolved.clone()));
    let mut channels: [Channel; CHANNELS] = std::array::from_fn(|_| Channel::default());
    let mut mapping = [None; CHANNELS];
    let mut previous = [None; CHANNELS];
    let mut ticks = 0u64;
    let mut last_frames = 0;
    note!(
        "Radio ready: {} stations, {} channels",
        watched.slots.len(),
        slots.len()
    );
    loop {
        if ticks % 40 == 0 {
            if !StationTableHook::snapshot_stations(&resolved)
                .is_some_and(|s| s.mgr_ptr == watched.mgr_ptr)
                || !StationTableHook::snapshot_submix_indices(&resolved)
                    .is_some_and(|m| m.mixer_ptr == mixer.mixer_ptr)
            {
                hook.update_hw_slot_mapping([None; CHANNELS]);
                note!("Mixer changed; leaving audio to game");
                return None;
            }
        }
        let tuned = poller.poll_active_hardware_slots(watched.mgr_ptr, &watched);
        if tuned != previous {
            for i in 0..CHANNELS {
                if tuned[i] != previous[i] {
                    mapping[i] = None;
                }
            }
            hook.update_hw_slot_mapping(mapping);
            note!("Tuned (1-based): {:?}", tuned.map(|v| v.map(|i| i + 1)));
            previous = tuned;
        }
        for (i, p) in pipes.iter().enumerate() {
            let ended = p.take_track_ended();
            match channels[i].step(
                tuned[i],
                &routes,
                ended,
                ended && p.last_decode_error().is_some(),
            ) {
                Change::Keep => (),
                Change::Release => {
                    mapping[i] = None;
                    hook.update_hw_slot_mapping(mapping);
                    queued[i] = None;
                    p.load_track(None);
                }
                Change::Play(id) => {
                    queued[i] = Some(id);
                    p.load_track(Some(routes.files[id].clone()));
                    mapping[i] = Some(i);
                    hook.update_hw_slot_mapping(mapping);
                }
            }
        }
        if let Some((hud, tracks)) = &display {
            let now = super::playing(
                tuned,
                queued,
                std::array::from_fn(|i| pipes[i].playback_started()),
            );
            for station in &watched.slots {
                let id = station.station_index;
                if now[id] != shown[id] {
                    hud.set_slot_track_ptr(id, None);
                    let metadata = now[id]
                        .map(|song| routes.metadata(song))
                        .unwrap_or_default();
                    hud.update_slot_display(id, &routes.labels[id], &metadata, None);
                    shown[id] = now[id];
                }
                // The native song can advance independently of our local decoder.
                if now[id].is_some() && ticks % 4 == 0 {
                    hud.set_slot_track_ptr(id, tracks.current_track_ptr(station.station_ptr));
                }
            }
        }
        if ticks % 200 == 0 {
            let frames = hook.injected_frame_count();
            if frames != last_frames {
                note!("PCM frames: {frames}");
                last_frames = frames;
            }
        }
        ticks = ticks.wrapping_add(1);
        sleep(Duration::from_millis(25));
    }
}

unsafe extern "system" fn worker(arg: *mut c_void) -> u32 {
    let _ = std::panic::catch_unwind(|| run(arg));
    0
}

#[no_mangle]
unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // The loader holds the module for the session. No file or mixer work under its lock.
        let handle = CreateThread(
            std::ptr::null(),
            0,
            Some(worker),
            module,
            0,
            std::ptr::null_mut(),
        );
        if !handle.is_null() {
            CloseHandle(handle);
        }
    }
    1
}
