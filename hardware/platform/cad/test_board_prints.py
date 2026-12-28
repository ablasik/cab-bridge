"""The public desk must show the current board prints. No SolidCraft installation required."""
import json
from pathlib import Path
import unittest
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[1]


def prints(archive, document):
    return {c['id']: archive.read(c['image_blob']) for c in document['canvases'] if c['visible']}


class BoardPrints(unittest.TestCase):
    def test_public_desk_matches_part_files(self):
        with ZipFile(ROOT / 'dragonbridge-desk-public.sc') as desk:
            model = json.loads(desk.read('document.json'))
            self.assertNotIn('c0/canvases', model['visibility'].get('hidden_folders', []))
            images = prints(desk, model)
            links = {item['path']: item for item in model['links'].values()}
            for name in ('main-board', 'lever-board', 'panel-board', 'button-board', 'knob-board', 'pico-2-w'):
                with self.subTest(board=name):
                    path = f'part-files/{name}.sc'
                    mapping = dict(links[path]['canvases'])
                    with ZipFile(ROOT / path) as part:
                        sides = prints(part, json.loads(part.read('document.json')))
                    self.assertEqual(len(sides), 2)
                    self.assertEqual(mapping.keys(), sides.keys())
                    for source, target in mapping.items():
                        # Avoid producing a diff of two multi-megabyte PNG files.
                        self.assertTrue(images[target] == sides[source], f'{name} canvas {source} is stale, run publish.py')


if __name__ == '__main__':
    unittest.main()
