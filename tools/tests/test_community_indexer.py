"""Pure functions of tools/assets/index_community_mods.py for the challenges index, the createdAt
date windows and the retention (the signing / mods tests are tools/assets/test_index_community_mods.py)."""
import datetime
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

INDEXER = Path(__file__).resolve().parents[1] / 'assets' / 'index_community_mods.py'
if not INDEXER.exists():
    # The indexer is maintainer-run and not in every checkout (tools/indexer/README.md).
    raise SystemExit(f'SKIP: {INDEXER} is not in this checkout')
spec = importlib.util.spec_from_file_location('index_community_mods', INDEXER)
ix = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ix)

UTC = datetime.timezone.utc
NOW = datetime.datetime(2026, 12, 7, 15, 30, tzinfo=UTC)


def challenge(code, plays=10, upvotes=2, created='2026-12-01T10:00:00Z', **extra):
    d = {'id': code, 'owner': 'secret-owner', 'challengeName': 'Hard \x00Run', 'contentType': 'challenge', 'createdAt': created,
         'gameVersion': '58.1', 'isDeleted': False, 'map': 'Cubism', 'curations': ['secret-c'],
         'properties': {'startRound': 3, 'endRound': 40, 'isExtreme': True},
         'rawAccolades': {'Fun_qt': 4, 'Fun_ts': 99, 'Awesomer_qt': 9, 'Cool_qt': 4, 'Zed_qt': 1, 'None_qt': 0},
         'stats': {'plays': plays, 'upvotes': upvotes, 'wins': 5, 'losses': 6, 'playsUnique': 7, 'restarts': 8}}
    d.update(extra)
    return d


class Query(unittest.TestCase):
    def test_query_has_no_range_and_sorts_are_the_three_list_sorts(self):
        d = json.loads(ix.search_data('createdAt', 100, 0))
        self.assertEqual(d['query']['bool']['must'], [{'term': {'isDeleted': {'value': False}}}])
        self.assertEqual([k for k, _, _ in ix.SORTS], ['upvotes', 'plays', 'newest'])


class Lists(unittest.TestCase):
    def fake(self, n):
        calls = []

        def search(field, limit, offset):
            calls.append((field, limit, offset))
            recs = [{'id': chr(65 + i // 26 % 26) + chr(65 + i % 26) + 'MODXX', 'name': f'm{i}', 'plays': i, 'upvotes': n - i} for i in range(offset, min(n, offset + limit))]
            return n, recs, len(recs)
        return search, calls

    def test_each_sort_is_rebuilt_to_the_limit_paced_and_unlisted_records_dropped(self):
        search, calls = self.fake(500)
        state = ix.load_state('/nonexistent')
        ix.merge_records(state, [{'id': 'OLDGONE', 'name': 'x', 'plays': 1, 'upvotes': 1}], 't')
        slept = []
        read = ix.run(state, search, limit=250, page_size=100, gap=1, sleep=slept.append, clock=lambda: 0.0, log=lambda s: None)
        self.assertEqual(calls[:3], [('stats.upvotes', 100, 0), ('stats.upvotes', 100, 100), ('stats.upvotes', 50, 200)])
        self.assertEqual(len(calls), 9)
        self.assertEqual(slept, [ix.PAGE_GAP] * 8)
        self.assertEqual({k: len(v) for k, v in state['lists'].items()}, {'upvotes': 250, 'plays': 250, 'newest': 250})
        self.assertNotIn('OLDGONE', state['mods'])
        self.assertEqual(read, 750)
        self.assertEqual(state['building'], {})

    def test_an_error_keeps_the_partial_list_and_the_next_run_resumes(self):
        search, calls = self.fake(500)
        state = ix.load_state('/nonexistent')
        pages = [0]

        def flaky(field, limit, offset):
            pages[0] += 1
            if pages[0] == 3:
                raise ix.StopRun('Rate limited')
            return search(field, limit, offset)
        with self.assertRaises(ix.StopRun):
            ix.run(state, flaky, limit=250, page_size=100, gap=1, sleep=lambda s: None, clock=lambda: 0.0, log=lambda s: None)
        self.assertEqual((len(state['building']['upvotes']['ids']), state['building']['upvotes']['offset']), (200, 200))
        calls.clear()
        ix.run(state, search, limit=250, page_size=100, gap=1, sleep=lambda s: None, clock=lambda: 0.0, log=lambda s: None)
        self.assertEqual(calls[0], ('stats.upvotes', 50, 200))

    def test_chunks_of_96_with_records_inline_and_only_changes_written(self):
        search, _ = self.fake(300)
        state = ix.load_state('/nonexistent')
        ix.run(state, search, limit=200, page_size=100, gap=1, sleep=lambda s: None, clock=lambda: 0.0, log=lambda s: None)
        with tempfile.TemporaryDirectory() as d:
            files, written = ix.chunk_files(state, d)
            self.assertEqual((files, written), (10, 10))
            c = json.loads((Path(d) / 'mods' / 'upvotes' / '0.json').read_text('utf8'))
            self.assertEqual((c['index'], c['sort'], c['n'], len(c['items'])), ('mods', 'upvotes', 0, 96))
            self.assertEqual(c['items'][0], {'id': 'AAMODXX', 'name': 'm0', 'plays': 0, 'upvotes': 300})
            self.assertEqual(len(json.loads((Path(d) / 'mods' / 'plays' / '2.json').read_text('utf8'))['items']), 200 - 192)
            meta = json.loads((Path(d) / 'mods' / 'meta.json').read_text('utf8'))
            self.assertEqual(meta['sorts']['newest'], {'count': 200, 'chunks': 3})
            self.assertEqual((meta['chunk_size'], meta['total']), (96, 300))
            self.assertEqual(ix.chunk_files(state, d), (10, 0))
            state['mods']['AAMODXX']['plays'] = 7
            self.assertEqual(ix.chunk_files(state, d)[1], 3)  # in upvotes/0, plays/0 and newest/0
            (Path(d) / 'mods' / 'plays' / '9.json').write_text('{}', 'utf8')
            ix.chunk_files(state, d)
            self.assertFalse((Path(d) / 'mods' / 'plays' / '9.json').exists())


class Challenges(unittest.TestCase):
    def setUp(self):
        self.old = ix.INDEX
        ix.INDEX = 'challenges'

    def tearDown(self):
        ix.INDEX = self.old

    def test_public_record(self):
        r = ix.challenge_record({'ID': 'ABCDEFG', 'Document': challenge('ABCDEFG', plays=120, upvotes=30)})
        self.assertEqual(r, {'id': 'ABCDEFG', 'name': 'Hard Run', 'map': 'Cubism', 'created': '2026-12-01T10:00:00Z', 'plays': 120, 'upvotes': 30})
        self.assertNotIn('secret', json.dumps(r))
        self.assertIsNone(ix.challenge_record(challenge('GONEXXX', isDeleted=True)))
        self.assertIsNone(ix.challenge_record(challenge('bad id!')))

    def test_page_and_chunks_are_minimal_and_public(self):
        total, recs, n = ix.parse_page(json.dumps({'total': 10000, 'results': [challenge('AAAAAAA', plays=5), challenge('BBBBBBB', plays=50), challenge('CCCCCCC', isDeleted=True)]}))
        self.assertEqual((total, n, len(recs)), (10000, 3, 2))
        state = ix.load_state('/nonexistent')
        ix.merge_records(state, recs, 't')
        state['lists'] = {'plays': ['BBBBBBB', 'AAAAAAA'], 'upvotes': ['AAAAAAA']}
        with tempfile.TemporaryDirectory() as d:
            ix.chunk_files(state, d)
            text = (Path(d) / 'challenges' / 'plays' / '0.json').read_text('utf8')
            items = json.loads(text)['items']
            self.assertEqual([i['id'] for i in items], ['BBBBBBB', 'AAAAAAA'])
            self.assertEqual(set(items[0]), {'id', 'name', 'map', 'created', 'plays', 'upvotes'})
            self.assertNotIn('secret', text)
            self.assertNotIn('seen', text)



class Maps(unittest.TestCase):
    """--index maps: the same search, records of id / name / created / plays / upvotes."""
    def setUp(self):
        self.old = ix.INDEX
        ix.INDEX = 'maps'

    def tearDown(self):
        ix.INDEX = self.old

    def test_map_record_and_chunks(self):
        m = challenge('ZMYWROV', plays=40, upvotes=12, contentType='map')
        del m['challengeName']
        m['mapName'] = 'Pond \x00Park'
        r = ix.record_of({'ID': 'ZMYWROV', 'Document': m})
        self.assertEqual(r, {'id': 'ZMYWROV', 'name': 'Pond Park', 'created': '2026-12-01T10:00:00Z', 'plays': 40, 'upvotes': 12})
        self.assertNotIn('secret', json.dumps(r))
        # The name key isn't probed yet: contentName / name are tried too, else "Map <code>".
        m2 = challenge('ZFUYDAD'); del m2['challengeName']
        self.assertEqual(ix.record_of(m2)['name'], 'Map ZFUYDAD')
        m2['contentName'] = 'Forest'
        self.assertEqual(ix.record_of(m2)['name'], 'Forest')
        self.assertIsNone(ix.record_of(challenge('ZGONEXX', isDeleted=True)))
        state = ix.load_state('/nonexistent')
        ix.merge_records(state, [r], 't')
        state['lists'] = {'plays': ['ZMYWROV']}
        with tempfile.TemporaryDirectory() as d:
            ix.chunk_files(state, d)
            text = (Path(d) / 'maps' / 'plays' / '0.json').read_text('utf8')
            self.assertEqual(json.loads(text)['index'], 'maps')
            self.assertEqual(set(json.loads(text)['items'][0]), {'id', 'name', 'created', 'plays', 'upvotes'})
            self.assertNotIn('secret', text)
        self.assertIn('"index": "maps"', ix.search_data(ix.SORTS[0][2], 1, 0, 0).replace('":"', '": "'))


if __name__ == '__main__':
    unittest.main()
