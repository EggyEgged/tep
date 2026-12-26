import unittest
from publish import decide, RIVALS


def sample(low, high):
    return {key + '_ci': [low, high] for key in ['time', 'rss', 'heap']}


class ResultRules(unittest.TestCase):
    def setUp(self):
        self.data = dict(tep=sample(1, 2), gcc=sample(3, 5), clang=sample(4, 6), rust=sample(3, 7))

    def check(self, metric, expected):
        self.assertEqual(decide(self.data, RIVALS['best'], metric), expected)

    def test_joint(self):
        self.check('joint', 'win')
        self.data['rust']['heap_ci'] = [2, 4]
        self.check('joint', 'open')
        self.data['clang']['rss_ci'] = [0, 0]
        self.check('joint', 'loss')
        del self.data['gcc']
        self.check('joint', 'n/a')

    def test_ties(self):
        self.data['tep'] = self.data['gcc'] = sample(0, 0)
        self.check('heap', 'tie')
        self.check('time', 'open')
        self.check('joint', 'open')

    def test_different_fastest_controls(self):
        self.data['rust']['time_ci'] = [0, 7]
        self.check('time', 'open')
        self.data['gcc']['time_ci'] = [0, .5]
        self.check('time', 'loss')
