"""Index local music without uploading or modifying any track. Python 3.11+."""
import argparse
import json
from pathlib import Path


FORMATS = {'.mp3', '.flac', '.ogg', '.opus', '.wav', '.aac', '.m4a'}


def make_index(music):
    if not music.is_dir() or music.is_symlink():
        raise ValueError('Music must be a regular directory')
    songs = []
    groups = {}
    for path in sorted(music.rglob('*')):
        if path.suffix.lower() not in FORMATS or not path.is_file() or path.is_symlink():
            continue
        if not path.resolve().is_relative_to(music.resolve()):
            continue
        rel = path.relative_to(music)
        if any(c in rel.as_posix() for c in '\\:?*"<>|') or any(part.endswith(('.', ' ')) for part in rel.parts):
            raise ValueError('Rename Windows-incompatible files before indexing')
        group = rel.parts[0] if len(rel.parts) > 1 else 'Singles'
        groups.setdefault(group, []).append(len(songs))
        songs.append({'path': rel.as_posix(), 'favorite': group.casefold() == 'favorites'})
    if not 0 < len(songs) <= 250000:
        raise ValueError('Expected 1 to 250,000 supported songs')
    return {'version': 1, 'songs': songs,
            'playlists': [{'name': name, 'tracks': tracks} for name, tracks in groups.items()]}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path, help='Scorebridge directory containing Music/')
    args = parser.parse_args()
    data = make_index(args.folder / 'Music')
    out = args.folder / 'Library.json'
    with out.open('x', encoding='utf-8') as f:
        json.dump(data, f, ensure_ascii=False)
    print(f"Indexed {len(data['songs'])} tracks. Keep Library.json private.")
