"""Separately linked, untimed CLI ownership probes. Do not use these images for RSS."""
import argparse
import fcntl
import gzip
import json
import os
from pathlib import Path
import subprocess as sp

from run import HERE, LAB, ROOT, LANGS, CASES, digest, fixture

WRAPS = ('-Wl,--wrap=main,--wrap=malloc,--wrap=calloc,--wrap=realloc,--wrap=posix_memalign,'
         '--wrap=free,--wrap=memcpy,--wrap=memmove,--wrap=asprintf,--wrap=__getdelim')
FIELDS = ('allocations bytes peak_live retained_live peak_usable max_slack reallocations '
          'moved_payload copy_calls_bytes sampled_stack unknown_frees arena retained_arena '
          'mmap non_top_free').split()
FLAGS = '-O3 -ffp-contract=off -ffunction-sections -fdata-sections -pthread'.split()


def build(dest):
    probe = dest/'census.o'
    sp.run(['clang','-O2','-Wall','-Wextra','-Werror','-Wno-return-type','-c',
            HERE/'census.c','-o',probe],check=True)
    for k in ('tep','dev5'):
        root = ROOT if k=='tep' else LAB/'base'
        driver = root/'target/release/tep'
        host = dest/(k+'-host.o')
        sp.run(['clang',*FLAGS,'-c',root/'runtime/host.c','-o',host],check=True)
        for label, args in [(k, [HERE/'work.tep']),
                           (k+'-encoder',['--manifest-path',LAB/'encode'/k/'tep.toml','--frozen'])]:
            ir = dest/(label+'.ll')
            with ir.open('wb') as output:
                sp.run([driver,'build','--release','--emit','ir',*args],stdout=output,check=True)
            sp.run(['opt','-passes=verify','-disable-output',ir],check=True)
            sp.run(['clang',*FLAGS,ir,host,probe,'-Wl,--gc-sections',WRAPS,'-lm','-ldl',
                    '-lsqlite3','-o',dest/label],check=True)
    flags = sp.check_output(['pkg-config','--libs','--cflags','glib-2.0','yyjson'],text=True).split()
    for cc in ('gcc','clang'):
        sp.run([cc,'-O3','-std=c11','-pthread',HERE/'work.c',probe,*flags,WRAPS,
                '-o',dest/cc],check=True)
    sp.run(['cargo','rustc','--release','--frozen','--manifest-path',HERE/'Cargo.toml',
            '--target-dir',dest/'cargo','--','-C',f'link-arg={probe}','-C',f'link-arg={WRAPS}'],
           check=True)
    (dest/'rust').write_bytes((dest/'cargo/release/worker-control').read_bytes())
    (dest/'rust').chmod(0o755)


def observe(exe, args, want, rounds=3):
    readings = []
    for _ in range(rounds):
        # argv[0] is charged to programs that enumerate arguments. Use the same
        # bytes for all executables to avoid a one-byte bias between labels.
        out = sp.check_output(['app',*map(str,args)],executable=exe,cwd=exe.parent,timeout=60)
        value, usage = out.splitlines()
        assert int(value)==want,(exe,args,value,want)
        readings.append(dict(zip(FIELDS,map(int,usage.split()),strict=True)))
    return readings


def collect(dest, apps, repeat=False):
    report = dict(builds={k:digest(dest/k) for k in (*LANGS,'tep-encoder','dev5-encoder')},rows=[])
    for run in ('workers','heldout'):
        data = json.load(gzip.open(apps/(run+'.json.gz')))
        for r in data['rows']:
            name, n, lanes = r['name'],r['n'],r['lanes']
            mode = CASES.index(name)
            scale = n//(4096,4096,8192,8192,8192,16384,2048,8192)[mode]
            want = fixture(dest,mode,n,lanes,data['seed'] + mode*1000 + scale)
            assert want == r['checksum']
            if 'inputs' in r:
                assert [digest(dest/f'shard-{i}') for i in range(lanes)] == r['inputs']
            if repeat:
                samples = {k:[] for k in ('tep','dev5')}
                for trial in range(100):
                    for k in (reversed(samples) if trial % 2 else samples):
                        samples[k] += observe(dest/k,(mode,lanes,n),want,1)
            else:
                samples = {k:observe(dest/k,(mode,lanes,n),want) for k in LANGS}
            report['rows'].append(dict(group=run,name=name,n=n*lanes,samples=samples))
            if not repeat and run=='workers' and name=='mixed_io' and scale==4:
                report['recheck'] = {k:observe(dest/k,(mode,lanes,n),want,100) for k in ('dev5','tep')}
            print(run, name, n, samples['tep'][0]['allocations'],flush=True)
    if repeat:
        return report
    report['encoder'] = {}
    for n in (1, 4096):
        want = int(sp.check_output([LAB/'encode/dev5/test',str(n)]))
        report['encoder'][n] = {k:observe(dest/(k+'-encoder'),(n,),want) for k in ('dev5','tep')}
    return report


if __name__=='__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--apps',default='application-run')
    parser.add_argument('--reuse',action='store_true',help='reuse the compiled census probes')
    parser.add_argument('--repeat',action='store_true',help='extend all worker probes to 100 per revision')
    args = parser.parse_args()
    apps = LAB/args.apps
    with (LAB/'measure.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        dest = apps/'census'
        dest.mkdir(exist_ok=True)
        os.sched_setaffinity(0,[0,2,4,6])
        if not args.reuse:
            build(dest)
        data = collect(dest,apps,args.repeat)
        name = 'app-recheck.json.gz' if args.repeat else 'app-heap.json.gz'
        (apps/name).write_bytes(gzip.compress(json.dumps(data).encode(),mtime=0))
