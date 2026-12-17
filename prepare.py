"""Materialize the pinned MIT dependency from a local GitHub source archive."""
from pathlib import Path, PurePosixPath
import hashlib
import sys
import tarfile

REV = '1e8f1c8a11232379428bf525329f16b32dc57571'
DIGEST = 'bd1af05d95145f5b95cd9a4607db910d4800888ec2614c6c9bbb01a408ebefb2'
ROOT = Path(__file__).resolve().parent


def selected(path):
    if str(path) in ('LICENSE', 'Cargo.lock'):
        return True
    parts = path.parts
    return (len(parts) >= 3 and parts[0] == 'crates'
            and parts[1] in ('radio-core', 'game-hooks', 'input-mapper')
            and (path.name == 'Cargo.toml' or 'src' in parts))


def read_sources(archive):
    files = {}
    with tarfile.open(archive, 'r:gz') as tar:
        for entry in tar:
            if entry.isdir():
                continue
            key = PurePosixPath(*PurePosixPath(entry.name).parts[1:])
            if not selected(key):
                continue
            if (not entry.isfile() or entry.size > 300000 or len(files) >= 23
                    or '..' in key.parts or key.is_absolute() or str(key) in files):
                raise ValueError('Unexpected archive entry')
            files[str(key)] = tar.extractfile(entry).read()
    digest = hashlib.sha256()
    for key, data in sorted(files.items()):
        digest.update(key.encode() + b'\0' + hashlib.sha256(data).digest())
    if digest.hexdigest() != DIGEST:
        raise ValueError('Dependency mismatch; expected THEO1761/gta6-custom-radio at ' + REV)
    return files


def adapt_mixer(text):
    # Use one consumer per existing hardware channel instead of two extra wheel slots.
    # On a decoder underrun leave the stock frame intact, including the mono path.
    changes = [
        ('[Option<AudioConsumer>; 2]', '[Option<AudioConsumer>; SUBMIX_SLOT_COUNT]', 3),
        ('[None, None]', '[const { None }; SUBMIX_SLOT_COUNT]', 2),
        ('Some(idx) if *idx < 2 =>', 'Some(idx) if *idx < SUBMIX_SLOT_COUNT =>', 1),
        ('out of range (`>= 2`)', 'out of range (`>= 8`)', 1),
        ('static INJECTED_FRAMES:', 'static DELIVERED: [AtomicBool; SUBMIX_SLOT_COUNT] = [const { AtomicBool::new(false) }; SUBMIX_SLOT_COUNT];\nstatic INJECTED_FRAMES:', 1),
        ('let _read = consumer.read_pcm_i16_stereo(&mut buf);',
         'let ready = consumer.read_pcm_i16_stereo(&mut buf) == buf.len();\n    DELIVERED[slot].store(ready, Ordering::Release);\n    if !ready { return false; }', 1),
        ('if find_active_custom_for_submix(&RADIO_M_IDS, submix_id).is_some() {',
         'if let Some(source) = find_active_custom_for_submix(&RADIO_M_IDS, submix_id) {\n        if !DELIVERED[source].swap(false, Ordering::AcqRel) { return; }', 1),
    ]
    for old, new, count in changes:
        if text.count(old) != count:
            raise ValueError('Wrong mixer source: ' + old)
        text = text.replace(old, new)
    return text


def adapt_hud(text):
    # The upstream project adds two stations. Here the displayed metadata belongs
    # to the 22 existing station IDs, not to decoder channels or tap order.
    slots = range(22)
    def array(values):
        return '[' + ', '.join(values) + ']'
    changes = [
        ('const MAX_CUSTOM_SLOTS: usize = 2;', 'const MAX_CUSTOM_SLOTS: usize = 22;', 1),
        ('[0xC057_C001_0000_0000, 0xC057_C002_0000_0000]',
         array(f'0x{0xC057C001 + i:X}_0000_0000' for i in slots), 1),
        ('[c"CRADIO_STN_0", c"CRADIO_STN_1"]',
         array(f'c"CRADIO_STN_{i}"' for i in slots), 1),
        ('[joaat_lower("CRADIO_STN_0"), joaat_lower("CRADIO_STN_1")]',
         array(f'joaat_lower("CRADIO_STN_{i}")' for i in slots), 1),
        ('[None, None]', '[const { None }; MAX_CUSTOM_SLOTS]', 4),
        ('[AtomicUsize::new(0), AtomicUsize::new(0)]',
         '[const { AtomicUsize::new(0) }; MAX_CUSTOM_SLOTS]', 1),
        ('::new() }; 2];', '::new() }; MAX_CUSTOM_SLOTS];', 2),
    ]
    for suffix in ('000', '100', '300'):
        changes.append((f'[0xC057_1{suffix}, 0xC057_2{suffix}]',
                        array(f'0x{0xC0570 + n + 1:X}{suffix}' for n in slots), 1))
    for old, new, count in changes:
        if text.count(old) != count:
            raise ValueError('Wrong display source: ' + old)
        text = text.replace(old, new)
    return text


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('Usage: python3 -I prepare.py PATH-TO-UPSTREAM.tar.gz')
    files = read_sources(sys.argv[1])
    audio = 'crates/game-hooks/src/audio_hook.rs'
    files[audio] = adapt_mixer(files[audio].decode()).encode()
    hud = 'crates/game-hooks/src/hud_hook.rs'
    files[hud] = adapt_hud(files[hud].decode()).encode()
    decoder = 'crates/radio-core/src/decoder.rs'
    source = files[decoder].decode()
    if source.count('impl AudioPipeline {') != 1:
        raise ValueError('Wrong decoder source')
    files[decoder] = source.replace('impl AudioPipeline {', '''impl AudioPipeline {
    /// A queued file or the previous song's fade is not proof of playback.
    pub fn playback_started(&self) -> bool {
        let current = self.shared.current_gen.load(Ordering::Acquire);
        current != 0 && self.shared.acknowledged_gen.load(Ordering::Acquire) == current
            && self.shared.consumer_popped.load(Ordering::Acquire)
                > self.shared.discard_until.load(Ordering::Acquire)
    }
''').encode()
    dest = ROOT / 'deps'
    dest.mkdir()
    for key, data in files.items():
        path = dest / key
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as out:
            out.write(data)
    if not (ROOT / 'Cargo.lock').exists():
        (ROOT / 'Cargo.lock').open('xb').write(files['Cargo.lock'])
    print('Verified and prepared GTA6 Custom Radio', REV)
