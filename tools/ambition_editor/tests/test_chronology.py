"""Character dates keep catalog age separate from art generation."""
import os
import subprocess

from asset_index.chronology import CatalogEntry, attach, attach_asset_dates, catalog_ids, first_added


def _git(repo, *args, date=None):
    env = dict(os.environ)
    if date:
        env.update(GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date)
    return subprocess.run(['git', '-C', str(repo), *args], env=env, check=True, capture_output=True)


def _init(repo):
    repo.mkdir(exist_ok=True)
    _git(repo, 'init')
    _git(repo, 'config', 'user.name', 'Inspector Test')
    _git(repo, 'config', 'user.email', 'inspector@example.com')


def test_catalog_keys_ignore_profiles_comments_and_nested_data():
    assert catalog_ids('''(
        profiles: {"profile": ()},
        // characters: {"comment": ()}
        characters: {"old": (barks: {"nested": ["characters: {"]}),
                     /* "comment": () */ "new": ()},
    )''') == {'old', 'new'}
    assert catalog_ids('{"boss": (id: "other", nested: {"inside": ()})}', field=None) == {'boss'}


def test_added_dates_survive_catalog_move_edit_and_readdition(tmp_path):
    def git(*args, date=None):
        return _git(tmp_path, *args, date=date)
    _init(tmp_path)
    path = tmp_path / 'old.ron'
    path.write_text('(characters: {"old": ()})')
    git('add', '.')
    git('commit', '-m', 'Add old', date='2020-01-01T00:00:00+00:00')
    git('mv', 'old.ron', 'catalog.ron')
    git('commit', '-m', 'Move catalog', date='2021-01-01T00:00:00+00:00')
    path = tmp_path / 'catalog.ron'
    path.write_text('(characters: {"new": ()})')
    git('add', '.')
    git('commit', '-m', 'Replace old', date='2022-01-01T00:00:00+00:00')
    path.write_text('(characters: {"old": (), "new": ()})')
    git('add', '.')
    git('commit', '-m', 'Restore old', date='2023-01-01T00:00:00+00:00')
    path.write_text('(characters: {"old": (), "new": (), "uncommitted": ()})')
    assert {key: entry.date for key, entry in first_added(path).items()} == {
        'old': '2020-01-01T00:00:00+00:00', 'new': '2022-01-01T00:00:00+00:00',
    }


def test_import_dates_follow_the_archived_commit_across_catalog_renames(tmp_path):
    archive, active = tmp_path / 'archive', tmp_path / 'active'
    _init(archive)
    _init(active)

    def commit(repo, message, date):
        _git(repo, 'add', '.')
        _git(repo, 'commit', '-m', message, date=date)
        return _git(repo, 'rev-parse', 'HEAD').stdout.decode().strip()

    old_date = '2026-05-24T17:35:49+00:00'
    (archive / 'old.ron').write_text('(characters: {"alice": ()})')
    first = commit(archive, 'Add Alice', old_date)
    _git(archive, 'mv', 'old.ron', 'catalog.ron')
    predecessor = commit(archive, 'Move catalog', '2026-09-05T23:00:00+00:00')
    (archive / 'catalog.ron').write_text('(characters: {"alice": (), "new": ()})')
    commit(archive, 'An unrelated continuation', '2026-09-10T00:00:00+00:00')

    copied = active / 'catalog.ron'
    copied.write_text('(characters: {"alice": (), "untraced": ()})')
    copied_date = '2026-09-06T03:15:21+00:00'
    imported = commit(active, f'Start epoch 1\n\nGit-Epoch-Predecessor: {predecessor}', copied_date)
    copied.write_text('(characters: {"alice": (), "untraced": (), "new": ()})')
    new_date = '2026-09-12T00:00:00+00:00'
    new = commit(active, 'Add new character', new_date)

    assert first_added(copied)['alice'] == CatalogEntry(copied_date, imported, 'epoch-snapshot')
    assert first_added(copied, archive=archive) == {
        'alice': CatalogEntry(old_date, first, 'catalog-entry'),
        'untraced': CatalogEntry(copied_date, imported, 'epoch-snapshot'),
        'new': CatalogEntry(new_date, new, 'catalog-entry'),
    }


def test_generation_uses_latest_render_receipt_and_leaves_missing_dates_unknown(tmp_path):
    report = {'identities': {'game:old': {'id': 'old', 'units': ['body', 'portrait', 'converted']},
                             'game:missing': {'id': 'missing', 'units': []}},
              'units': {name: {'receipt': {'basis': basis, 'written_at': date}} for name, basis, date in [
                  ('body', 'rendered', '2026-01-01T12:00:00+02:00'),
                  ('portrait', 'rendered', '2026-01-01T11:00:00+00:00'),
                  ('converted', 'converted', '2026-02-01T00:00:00+00:00')]}}
    attach(report, {'pack_root': str(tmp_path)}, tmp_path)
    assert report['identities']['game:old']['generated_at'] == '2026-01-01T11:00:00+00:00'
    assert report['identities']['game:old']['added_at'] is None
    assert report['identities']['game:missing']['generated_at'] is None


def test_image_modification_uses_receipt_until_the_image_changes():
    full = {'tier': 'full', 'mtime': 500, 'provenance': {'confidence': 'verified'}}
    half = {'tier': 'half', 'mtime': 600, 'provenance': {'derived_from': 'full'}}
    asset = {'generator': 'scene', 'products': ['full', 'half']}
    catalog = {'products': {'full': full, 'half': half}, 'assets': {'scene': asset},
               'generators': {'scene': {'written_at': '1970-01-01T00:05:00+00:00', 'basis': 'rendered'}}}

    attach_asset_dates(catalog)
    assert asset['modified'] == {'at': 300, 'source': 'Render receipt'}

    full['provenance'] = {'confidence': 'declared', 'stale_record': True}
    attach_asset_dates(catalog)
    assert asset['modified'] == {'at': 500, 'source': 'Image file date'}


def test_character_modification_uses_its_indexed_art_without_the_content_export():
    actor = {'added_at': '2025-01-01T00:00:00+00:00'}
    catalog = {
        'products': {'sheet': {'tier': 'full', 'mtime': 500, 'provenance': {}}},
        'assets': {'art': {'products': ['sheet'], 'identities': ['game:actor']}},
        'generators': {},
        'inventory': {'identities': {'game:actor': actor}},
    }

    attach_asset_dates(catalog)
    assert actor['modified'] == {'at': 500, 'source': 'Image file date'}


def test_published_image_date_is_an_explicit_fallback(tmp_path):
    image = tmp_path / 'sheet.webp'
    image.write_bytes(b'fixture')
    os.utime(image, (1609459200, 1609459200))
    report = {'identities': {'game:old': {'id': 'old', 'units': ['body']}},
              'units': {'body': {'required_paths': {'sheet.webp': 'sheet.webp', 'missing.png': 'missing.png'}}}}
    attach(report, {'pack_root': str(tmp_path)}, tmp_path)
    actor = report['identities']['game:old']
    assert actor['generated_at'] == '2021-01-01T00:00:00+00:00'
    assert actor['generated_at_evidence'] == 'file-mtime'
