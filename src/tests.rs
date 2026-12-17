use super::*;
const CONFIG: &str = include_str!("../Scorebridge.example.toml");
const INDEX: &[u8] = br#"{"version":1,"songs":[{"path":"sub/one.mp3","artists":["Duo"]},{"path":"two.flac","favorite":true,"genres":["Synth"]}],"playlists":[{"name":"Night","tracks":[1,0,1]}]}"#;
fn parse(c: &str) -> Routes {
    Routes::parse(Path::new("demo"), c, INDEX).unwrap()
}

#[test]
fn now_playing_follows_stream_and_station() {
    let mut index: serde_json::Value = serde_json::from_slice(INDEX).unwrap();
    index["songs"][1]["title"] = "Skyline".into();
    index["songs"][1]["artist"] = "The Example".into();
    index["playlists"][0]["display_name"] = "Night Drive".into();
    let cfg = format!("{CONFIG}\nradio_2 = 'playlist:Night'\n[labels]\nfavorites='Favoriten'\nshuffle='Alle Songs'");
    let mut r = Routes::parse(
        Path::new("demo"),
        &cfg,
        &serde_json::to_vec(&index).unwrap(),
    )
    .unwrap();
    r.shuffle(271);
    assert_eq!(r.labels[0], "Favoriten");
    assert_eq!(r.labels[1], "Night Drive");
    assert_eq!(r.labels[21], "Alle Songs");
    let active = playing([Some(21), Some(1)], [Some(0), Some(1)], [true, true]);
    assert_eq!(active[21], Some(0));
    let t = r.metadata(active[1].unwrap());
    assert_eq!(
        (t.title.as_str(), t.artist.as_str()),
        ("Skyline", "The Example")
    );
    let inactive = playing([Some(21), None], [Some(1), Some(1)], [false, true]);
    assert!(inactive.iter().all(Option::is_none));
}
#[test]
fn tag_fallback_and_safe_labels() {
    let r = parse(CONFIG);
    assert_eq!(r.metadata(0).artist, "Duo");
    assert_eq!(r.metadata(0).title, "one");
    assert_eq!(plain("  <hey>\n~r~a\0 b "), "(hey) -r-a b");
    assert_eq!(r.labels[1], "All songs");
}
#[test]
fn defaults_and_exceptions() {
    let r = parse(&format!("{CONFIG}\nradio_2 = 'playlist:Night'\nradio_3 = 'genre:Synth'\nradio_4 = 'original'\nradio_5 = 'artist:Duo'"));
    assert_eq!(r.by_station[0], [1]);
    assert_eq!(r.by_station[1], [1, 0, 1]);
    assert_eq!(r.by_station[2], [1]);
    assert!(!r.enabled(3, false));
    assert_eq!(r.by_station[4], [0]);
    assert_eq!(r.by_station[21], [0, 1]);
    assert!(!r.enabled(21, true));
    assert!(!r.enabled(22, false));
    assert!(r.files[0].ends_with("Music/sub/one.mp3"));
    assert_eq!(r.volume, 0.8);
}
#[test]
fn explicit_routes_only_and_missing_list() {
    let cfg = CONFIG.replace("= true", "= false");
    let r = parse(&format!("{cfg}\nradio_2 = 'playlist:Absent'"));
    assert!(r.enabled(0, false));
    assert!(!r.enabled(1, false));
    assert!(!r.enabled(2, false));
}
#[test]
fn retune_and_off() {
    let mut r = parse(CONFIG);
    r.shuffle(1337);
    let mut ch = Channel::default();
    assert_eq!(ch.step(None, &r, false, false), Change::Keep);
    assert_eq!(ch.step(Some(0), &r, false, false), Change::Play(1));
    assert_eq!(ch.step(Some(0), &r, false, false), Change::Keep);
    assert_eq!(
        ch.step(Some(1), &r, false, false),
        Change::Play(r.by_station[1][0])
    );
    assert_eq!(
        ch.step(Some(1), &r, true, false),
        Change::Play(r.by_station[1][1])
    );
    assert_eq!(ch.step(None, &r, false, false), Change::Release);
}
#[test]
fn unavailable_media_yields_until_retune() {
    let r = parse(CONFIG);
    let mut ch = Channel::default();
    assert_eq!(ch.step(Some(0), &r, false, false), Change::Play(1));
    assert_eq!(ch.step(Some(0), &r, true, true), Change::Release);
    assert_eq!(ch.step(Some(0), &r, false, false), Change::Keep);
    assert_eq!(ch.step(None, &r, false, false), Change::Release);
    assert_eq!(ch.step(Some(0), &r, false, false), Change::Play(1));
}
#[test]
fn safe_paths_and_formats() {
    for key in [
        "C:/x.mp3",
        "/root.mp3",
        "a/../b.mp3",
        "../x.mp3",
        "a\\b.mp3",
        "//nas/x.mp3",
        "CON.wav",
        "a\0b.mp3",
        "file.dll",
    ] {
        assert!(song_path(Path::new("."), 12, key).is_none());
    }
    assert!(song_path(Path::new("."), 12, "a?/x.mp3")
        .unwrap()
        .ends_with("Special/000012.mp3"));
}
#[test]
fn invalid_settings_fail_closed() {
    for key in [
        "radio_0 = 'shuffle'",
        "radio_23 = 'shuffle'",
        "radio_2 = 'mistake'",
        "other = 'shuffle'",
    ] {
        assert!(Routes::parse(Path::new("."), &format!("{CONFIG}\n{key}"), INDEX).is_none());
    }
    assert!(Routes::parse(Path::new("."), CONFIG, b"{}").is_none());
}
#[test]
fn channel_isolation() {
    let r = parse(CONFIG);
    let mut a = Channel::default();
    let mut b = Channel::default();
    a.step(Some(0), &r, false, false);
    b.step(Some(1), &r, false, false);
    assert_eq!(a.step(None, &r, false, false), Change::Release);
    assert_eq!(b.step(Some(1), &r, true, false), Change::Play(1));
}
#[test]
fn decoder_produces_audio() {
    use radio_core::decoder::AudioPipeline;
    use std::{io::Write, time::Duration};
    let f = std::env::temp_dir().join(format!("sb-check-{}.wav", std::process::id()));
    let mut file = std::fs::File::create_new(&f).unwrap();
    file.write_all(b"RIFF").unwrap();
    file.write_all(&192036u32.to_le_bytes()).unwrap();
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data")
        .unwrap();
    file.write_all(&192000u32.to_le_bytes()).unwrap();
    let mut pcm = Vec::new();
    for i in 0..48000 {
        let s = ((i as f32 * 0.057596).sin() * 9000.) as i16;
        pcm.extend(s.to_le_bytes());
        pcm.extend(s.to_le_bytes());
    }
    file.write_all(&pcm).unwrap();
    drop(file);
    let (pipe, mut rx) = AudioPipeline::spawn();
    pipe.load_track(Some(f.clone()));
    let mut buf = [0i16; 512];
    let mut good = 0;
    for _ in 0..250 {
        std::thread::sleep(Duration::from_millis(4));
        if rx.read_pcm_i16_stereo(&mut buf) == 512 && buf.iter().any(|&v| v.abs() > 1000) {
            good += 1;
            if good >= 3 {
                break;
            }
        }
    }
    drop(pipe);
    std::fs::remove_file(f).unwrap();
    assert_eq!(good, 3);
}
