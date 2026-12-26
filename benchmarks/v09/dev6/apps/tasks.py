"""Closed-loop SQLite API application, with four clients in separate processes."""
import argparse
import concurrent.futures
import ctypes as ct
import datetime as dt
import fcntl
import gzip
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import random
import select
import signal
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]/'harness'))
from build import ROOT, digest
from measure import ordered

LAB = ROOT / 'target/dev6'
LANGS = ('tep', 'dev5', 'gcc', 'clang', 'rust')


def request(port, method, path, status, body=None):
    connection = HTTPConnection('127.0.0.1', port, timeout=5)
    try:
        start = time.perf_counter_ns()
        connection.request(method,path,body,{'Connection':'close', 'Content-Type':'application/json'})
        reply = connection.getresponse()
        raw = reply.read()
        elapsed = time.perf_counter_ns()-start
        assert reply.status == status and reply.will_close, (reply.status,raw)
        assert int(reply.getheader('Content-Length')) == len(raw)
        assert reply.getheader('Content-Type').startswith('application/json')
        return json.loads(raw),elapsed
    finally:
        connection.close()


def lane(port, lane_id, pairs, trial, cpu):
    os.sched_setaffinity(0,[cpu])
    cpu_start = time.process_time_ns()
    latency, ids = [], []
    for i in range(pairs):
        title = f'task {trial} / {i} "λ" {lane_id}'
        record, ns = request(port,'POST','/tasks',201,json.dumps({'title':title},ensure_ascii=False).encode())
        latency.append(ns)
        key = record['id']
        ids.append(key)
        dt.datetime.fromisoformat(record['created_at'])
        assert record == dict(id=key,title=title,status='open',description='',priority='medium',
                              due_date=None,created_at=record['created_at'],updated_at=record['created_at'])
        restored, ns = request(port,'GET',f'/tasks/{key}',200)
        assert record == restored
        latency.append(ns)
    return latency, ids, time.process_time_ns()-cpu_start


def native_lane(port, lane_id, pairs, trial, cpu, library):
    os.sched_setaffinity(0,[cpu])
    start = time.process_time_ns()
    load = ct.CDLL(str(library)).run_lane
    load.argtypes = [ct.c_int]*4 + [ct.POINTER(ct.c_uint64),ct.POINTER(ct.c_int)]
    load.restype = None
    ns = (ct.c_uint64*(2*pairs))()
    ids = (ct.c_int*pairs)()
    load(port, lane_id, pairs, trial, ns, ids)
    return list(ns), list(ids), time.process_time_ns()-start


def batch(pool, directory, k, trial, pairs, lanes, native):
    n = 2*lanes*pairs
    exe = directory/k
    args = ([exe,'--host','127.0.0.1','--port','0','--max-requests',str(n+2),'--db',':memory:']
            if k in ('tep','dev5') else [exe,str(n+2)])
    env = {key:v for key,v in os.environ.items() if not key.startswith('TASKAPI_')}
    env['TASKAPI_LOG_LEVEL'] = 'error'
    with tempfile.TemporaryFile() as log:
        start = time.perf_counter_ns()
        # A small wait4 parent avoids inheriting Python's high-water RSS.
        proc = subprocess.Popen([directory/'launch', *args],stdout=subprocess.PIPE,stderr=log,
                                cwd=directory,env=env,start_new_session=True)
        try:
            assert select.select([proc.stdout],[],[],10)[0]
            url = proc.stdout.readline()
            assert url.startswith(b'http://127.0.0.1:'),url
            port = int(url.rsplit(b':',1)[1].strip().rstrip(b'/'))
            ready = time.perf_counter_ns()
            # Warm up both dispatch paths, check failures before timing writes.
            assert request(port,'GET','/tasks/1',404)[0] == {'code':404,'error':'task not found'}
            assert request(port,'POST','/tasks',400,b'{"title":""}')[0] == {
                'code':400,'error':'title must not be empty'}
            begin = time.perf_counter_ns()
            if native:
                futures = [pool.submit(native_lane,port,i,pairs,trial,8+i,directory/'load.so')
                           for i in range(lanes)]
            else:
                futures = [pool.submit(lane,port,i,pairs,trial,8+i) for i in range(lanes)]
            rows = [f.result(30) for f in futures]
            duration = time.perf_counter_ns()-begin
            assert sorted(k for _,ids,_ in rows for k in ids)==list(range(1,n//2+1))
            # wait4 covers the whole server lifetime, including warmups.
            assert select.select([proc.stdout],[],[],10)[0]
            assert proc.wait(10) == 0
            log.seek(0)
            wall,peak,user,system,voluntary,preemptions = map(int,log.read().split())
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid,signal.SIGKILL)
                proc.wait()
            proc.stdout.close()
    return dict(lang=k,trial=trial,lanes=lanes,offered=n,completed=n,failed=0,dropped=0,timed_out=0,
                latency_ns=[v for row,_,_ in rows for v in row],duration_ns=duration,
                startup_ns=ready-start,wall_ns=wall,
                client_cpu_ns=sum(r[-1] for r in rows),server_cpu_s=(user+system)/1e6,
                server_peak_kib=peak,voluntary_switches=voluntary,
                preemptions=preemptions)


if __name__=='__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--dir',type=Path,default=LAB/'taskapi')
    p.add_argument('--out',type=Path,default=LAB/'taskapi.json.gz')
    p.add_argument('--trials',type=int,default=20)
    p.add_argument('--pairs',type=int,default=48)
    p.add_argument('--native-client',action='store_true')
    args = p.parse_args()
    directory = args.dir.resolve()
    results = dict(order_seed=211284,builds={k:digest(directory/k) for k in LANGS},rows=[])
    rng = random.Random(results['order_seed'])
    os.sched_setaffinity(0,[0,2,4,6])
    with (LAB/'measure.lock').open('a') as lock, concurrent.futures.ProcessPoolExecutor(4) as pool:
        fcntl.flock(lock,fcntl.LOCK_EX)
        subprocess.run(['clang','-O2',HERE/'launch.c','-o',directory/'launch'],check=True)
        results['launcher_sha256'] = digest(directory/'launch')
        if args.native_client:
            subprocess.run(['clang','-O3','-shared','-fPIC','-Wall','-Wextra','-Werror',
                            HERE/'task_load.c','-lyyjson','-o',directory/'load.so'],check=True)
            results['client_sha256'] = digest(directory/'load.so')
        for lanes in (1,4):
            for trial,k in ordered(LANGS,args.trials+1,rng):
                item = batch(pool,directory,k,trial,args.pairs,lanes,args.native_client)
                if trial:
                    results['rows'].append(item)
            print(lanes,{k: round(statistics.median(1e9*r['completed']/r['duration_ns'] for r in
                  results['rows'] if r['lang']==k and r['lanes']==lanes)) for k in LANGS},flush=True)
    args.out.write_bytes(gzip.compress(json.dumps(results).encode(),mtime=0))
