"""Regression tests for strict comparisons, the budget gate and missing samples."""
import unittest

from supplement import LANGS, entry, measures, rank, value_decision
from scores import decide


def sample(t, heap, rss):
    return dict(time_ci=t, heap_ci=heap, rss_ci=rss)


class Decisions(unittest.TestCase):
    def setUp(self):
        self.values = dict(tep=sample([1,2],[0,0],[110,120]),
                           gcc=sample([3,4],[0,0],[100,105]),
                           rust=sample([4,5],[16,16],[130,140]))

    def test_tied_heap_and_margin_are_not_strict(self):
        for k in ('time','efficient','bounded'):
            self.assertEqual(decide(self.values,['gcc','rust'],k),'win')
        self.assertEqual(decide(self.values,['gcc','rust'],'joint'),'loss')
        self.assertEqual(decide(self.values,['rust'],'joint'),'win')
        self.assertEqual(decide(self.values,['gcc'],'resident'),'loss')
        self.assertEqual(decide(self.values,['rust'],'resident'),'win')
        self.values['tep']['rss_ci'] = [110,165]
        self.assertEqual(decide(self.values,['gcc'],'bounded'),'open')
        self.values['tep']['rss_ci'] = [170,180]
        self.assertEqual(decide(self.values,['gcc'],'bounded'),'loss')

    def test_touched_endpoints_and_missing_rivals(self):
        self.values['gcc']['time_ci'] = [2,4]
        self.assertEqual(decide(self.values,['gcc','rust'],'time'),'open')
        self.assertEqual(decide(self.values,['gcc'],'heap'),'tie')
        self.assertEqual(decide(self.values,['clang'],'joint'),'n/a')
        self.values['tep']['heap_ci'] = [0,1]
        self.assertEqual(decide(self.values,['gcc'],'heap'),'open')

    def test_rate_and_matched_latency_directions(self):
        data = {k:dict(rate_ci=[i,i],p99_us_ci=[i,i]) for i,k in enumerate(LANGS,1)}
        self.assertEqual(value_decision(data,['gcc','rust'],'rate'),'loss')
        self.assertEqual(value_decision(data,['gcc','rust'],'p99_us'),'win')
        self.assertEqual(value_decision(data,['tep08'],'rate'),'n/a')
        record = entry('taskapi-native','SQLite',1,data,'')
        self.assertEqual(record['scores']['best']['p99_us'],'n/a')

    def test_no_award_with_missing_intervals(self):
        data = {k: measures([i]*20,[32]*20,1) for i,k in enumerate(LANGS,1)}
        row = entry('workers','a',1,data,'')
        self.assertEqual(rank(row,'rate'),'tep')
        del data['rust']['rate_ci']
        self.assertEqual(rank(row,'rate'),'n/a')
        data = {k: measures([i]*5,[32]*5,1) for i,k in enumerate(LANGS,1)}
        row = entry('net-replay','b',1,data,'')
        self.assertEqual(rank(row,'rate'),'n/a')
        self.assertNotIn('rate_ci', data['tep'])
        self.assertEqual(row['scores']['best']['time'],'n/a')


if __name__ == '__main__':
    unittest.main()
