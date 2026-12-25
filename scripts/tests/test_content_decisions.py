import json
from pathlib import Path
import tempfile
import unittest

from scripts import content_decisions as cd


class ContentDecisions(unittest.TestCase):
    def test_registry_and_specific_scope(self):
        entries = cd.load()
        found = {e['id']: e['status'] for e in cd.related(entries, 'fantasy.barrows.bob')}
        self.assertEqual(found['fantasy.barrows.bob.joke'], 'protected')
        self.assertEqual(found['fantasy.barrows.bob.confinement'], 'delegated')
        self.assertEqual(found['game.treasure_chests.placements_contents'], 'placeholder')
        self.assertNotIn('fantasy.hobford.mayor.species', found)

    def test_scope_ancestors_are_included(self):
        entries = cd.load()
        self.assertIn('fantasy.barrows.bob.joke', {e['id'] for e in cd.related(entries, 'fantasy.barrows.bob.joke.delivery')})
        self.assertNotIn('fantasy.barrows.bob.joke', {e['id'] for e in cd.related(entries, 'fantasy.barrows.bobby')})

    def test_invalid_metadata_is_refused(self):
        data = json.loads(cd.REGISTRY.read_text())
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / 'registry.json'
            for invalid in ('duplicate', 'status', 'path', 'default'):
                candidate = json.loads(json.dumps(data))
                if invalid == 'duplicate':
                    candidate['decisions'].append(candidate['decisions'][0])
                elif invalid == 'status':
                    candidate['decisions'][0]['status'] = 'approved_by_agent'
                elif invalid == 'path':
                    candidate['decisions'][0]['locations'] = ['../private']
                else:
                    candidate['default_status'] = 'protected'
                path.write_text(json.dumps(candidate))
                with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                    cd.load(path)


if __name__ == '__main__':
    unittest.main()
