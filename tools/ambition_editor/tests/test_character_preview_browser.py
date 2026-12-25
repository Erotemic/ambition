"""Browser regression for a long roster. Optional: Chromium + Playwright."""
from pathlib import Path
import base64
import io
import json
import shutil
import sys

import pytest
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import catalog_page, page as inspector_page


def test_lineage_count_deduplicates_ancestors_and_split_origins(tmp_path):
    key = 'game:child'
    catalog = {'inventory': {'identities': {key: {'key': key, 'catalog': {}, 'units': [], 'coverage': [], 'lineages': ['child']}}},
               'lineages': {'child': {'continues': 'parent', 'eras': [
                                {'commit': '123456789abc0000', 'ids': ['same'],
                                 'revisions': [{'commit': '9876543210ab', 'ids': ['same']}]}]},
                            'parent': {'split_from': ['origin'], 'tracks': [{'track': 'same', 'variations': [{'commit': '123456789abc9999'}]}]},
                            'origin': {'eras': [{'commit': 'abcdefabcdef', 'ids': ['old']}]}}}
    catalog_page.write(tmp_path, catalog)
    core = catalog_page.read_index(tmp_path / catalog_page.INDEX)
    chunk = (tmp_path / catalog_page.CHUNKS / (core['chunks']['characters'] + '.js')).read_text()
    roster = json.loads(chunk.split(',', 1)[1].removesuffix(');\n'))
    assert core['character_history_counts'] is True
    assert roster['identities'][key]['history_count'] == 3


def test_roster_preview_working_set(tmp_path):
    playwright = pytest.importorskip('playwright.sync_api')
    chromium = shutil.which('chromium') or shutil.which('chromium-browser')
    if not chromium:
        pytest.skip('Chromium not installed')
    inspector_page.copy(tmp_path)
    # Real app, real card layout, real IntersectionObserver. The roster data is
    # deliberately synthetic; this test does not assert process RSS or GPU usage.
    C = {'counts': {'assets': 0, 'files': 0, 'findings': 0}, 'inventory': {'profile': {'state': 'available'}},
         'chunks': {'characters': 'roster', 'review-summary': 'reviews', 'lineages': 'lineages', 'findings': 'findings'}, 'character_history_counts': True,
         'attention': {}, 'attention_reviews': {}, 'item_labels': {}, 'polish_threshold': 6,
         'families': {'libraries': []}, 'unit_status': {}, 'categories': {}, 'coverage': {}}
    image = io.BytesIO()
    Image.new('RGBA', (192, 192), (60, 90, 120, 255)).save(image, 'WEBP')
    cover = 'data:image/webp;base64,' + base64.b64encode(image.getvalue()).decode()
    identities, groups = {}, []
    for i in range(480):
        key = f'game:actor{i:04d}'
        variant = key + '_variant'
        for name, parent in [(key, None), (variant, key)]:
            identities[name] = {'key': name, 'id': name, 'display': name, 'catalog': {'tags': []}, 'units': [],
                                'relations': {'form_of': parent}, 'lineages': [], 'history_count': 0,
                                'cover': cover + '#' + name, 'art_families': [], 'coverage_gaps': [], 'needs_art': False}
        groups.append({'root': key, 'members': [key, variant]})
    chunks = {'roster': ['characters', {'identities': identities, 'character_groups': groups, 'lineages': {}}],
              'reviews': ['review-summary', {'latest': {}, 'backlog': {}, 'polish_threshold': 6}],
              'lineages': ['lineages', {}], 'findings': ['findings', []]}
    # Inline the real scripts and substitute only the chunk transport. This
    # exercises the actual DOM and view lifecycle without a local HTTP server.
    init = 'window.ART_CATALOG = ' + json.dumps(C) + ';'
    init += 'const fixtureChunks = ' + json.dumps(chunks) + ';'
    init += r"""
        window.loadedChunks = [];
        const append = document.head.append.bind(document.head);
        document.head.append = function (script) {
            const match = script.getAttribute('src')?.match(/^catalog-data\/([^/]+)\.js$/);
            if (!match) return append(script);
            const [name, value] = fixtureChunks[match[1]];
            window.loadedChunks.push(name);
            queueMicrotask(() => { window.ArtCatalog.receive(name, value); script.onload(); });
        };
        location.hash = '#characters';
    """
    html = (tmp_path / 'index.html').read_text().replace('<link rel="stylesheet" href="app.css">', '<style>' + (tmp_path / 'app.css').read_text() + '</style>')
    html = html.replace('<script src="catalog-index.js"></script>', '<script>' + init + '</script>')
    for script in tmp_path.glob('*.js'):
        html = html.replace(f'<script src="{script.name}"></script>', '<script>' + script.read_text() + '</script>')
    _exercise_roster(playwright, chromium, html)


def _exercise_roster(playwright, chromium, html):
    with playwright.sync_playwright() as p:
        browser = p.chromium.launch(executable_path=chromium, args=['--no-sandbox'])
        try:
            tab = browser.new_page(viewport={'width': 1280, 'height': 800})
            errors = []
            tab.on('pageerror', lambda e: errors.append(str(e)))
            tab.set_content(html)
            tab.wait_for_function('document.querySelectorAll(".character-card").length === 960')
            tab.wait_for_function('document.querySelector(".character-preview img")?.naturalWidth === 192')
            assert tab.locator('.character-preview img').count() <= 96
            assert tab.locator('.character-variants:not([open]) img').count() == 0
            assert 'lineages' not in tab.evaluate('window.loadedChunks')
            tab.locator('.character-variants summary').first.click()
            tab.wait_for_function('document.querySelector(".character-variants[open] img") !== null')
            tab.locator('.character-variants summary').first.click()
            tab.wait_for_function('document.querySelector(".character-variants:not([open]) img") === null')
            first = tab.locator('.character-group').first.locator('.character-preview').first
            for fraction in (0.25, 0.5, 0.75, 1.0):
                tab.evaluate('(f) => window.scrollTo(0, (document.documentElement.scrollHeight - innerHeight) * f)', fraction)
                tab.wait_for_function('document.querySelectorAll(".character-preview img").length > 0 && !document.querySelector(".character-group:first-child .character-preview img")')
                tab.wait_for_timeout(150)
                assert tab.locator('.character-preview img').count() <= 96
                assert first.locator('img').count() == 0
            tab.evaluate('window.scrollTo(0, 0)')
            tab.wait_for_function('document.querySelector(".character-group:first-child .character-preview img") !== null')
            tab.locator('#card-previews').uncheck()
            tab.wait_for_function('document.querySelectorAll(".character-preview img").length === 0')
            tab.locator('#card-previews').check()
            tab.wait_for_function('document.querySelector(".character-preview img") !== null')
            tab.locator('#q').fill('actor0042')
            tab.wait_for_function('document.querySelectorAll(".character-group").length === 1')
            tab.wait_for_function('document.querySelector(".character-preview img") !== null')
            tab.evaluate('location.hash = "#findings"')
            tab.wait_for_function('document.querySelectorAll(".character-preview").length === 0')
            assert not errors, errors
        finally:
            browser.close()
