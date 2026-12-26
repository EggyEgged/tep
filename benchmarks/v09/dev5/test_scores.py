"""Classification tests. Time and RSS overlap can never establish equality."""
import unittest

from scores import decide, RIVALS, RSS_MARGIN, summarize_rows


def sample(lo, hi):
    return {key + '_ci': [lo, hi] for key in ('time', 'rss', 'heap')}


class Scores(unittest.TestCase):
    def setUp(self):
        self.data = dict(tep=sample(1, 2), gcc=sample(3, 5), clang=sample(4, 6), rust=sample(3, 7))

    def check(self, metric, expected):
        self.assertEqual(decide(self.data, RIVALS['best'], metric), expected)

    def test_zero_heap(self):
        self.data['tep']['heap_ci'] = self.data['rust']['heap_ci'] = [0, 0]
        self.check('heap', 'tie')
        self.check('joint', 'open')
        self.check('efficient', 'win')
        self.check('bounded', 'win')
        self.data['rust']['heap_ci'] = [0, 1]
        self.check('heap', 'open')
        self.check('efficient', 'open')

    def test_predeclared_boundary(self):
        self.assertEqual(RSS_MARGIN, 64)
        self.data['tep']['rss_ci'] = [50, 67]
        self.check('joint', 'loss')
        self.check('bounded', 'win')
        self.data['tep']['rss_ci'] = [50, 68]
        self.check('bounded', 'open')
        self.data['tep']['rss_ci'] = [70, 75]
        self.check('bounded', 'loss')
        self.check('efficient', 'win')

    def test_missing(self):
        self.data['tep']['time_ci'] = [10, 20]
        del self.data['rust']['heap_ci']
        for metric in ('bounded', 'efficient', 'joint'):
            self.check(metric, 'n/a')

    def test_different_controls(self):
        self.check('joint', 'win')
        self.data['rust']['time_ci'] = [2, 3]
        self.check('time', 'open')
        self.check('efficient', 'open')
        self.data['clang']['rss_ci'] = [0, 0]
        self.check('joint', 'loss')
        self.data['gcc']['time_ci'] = self.data['tep']['time_ci'] = [1, 1]
        self.check('time', 'open')

    def test_missing_or_partial_census(self):
        s = dict(ns=[1]*20, rss_kib=[0]*20, peak_kib=[20]*20, stripped_bytes=88,
                 heap=[dict(unknown_frees=1, peak_live=10, bytes=12, calls=2)])
        row = dict(name='example', profile='native', group='apps', n=1, results={'tep': s})
        result = next(summarize_rows(dict(rows=[row])))['results']['tep']
        self.assertNotIn('rss', result)
        self.assertNotIn('heap', result)
        self.assertNotIn('instructions', result)
