#!/usr/bin/env python3
"""Check latency distributions and score all loopback trials, including drops."""
import argparse
from collections import defaultdict
import gzip
import json
import math
from pathlib import Path
from statistics import median
import struct

from bench import HERE, LANGS, PRIMARY, REPLAY, WORK, digest
from budget import CONFIG


def verify(meta,path):
    assert meta['latencies_sha256'] == digest(path)
    for name,checksum in meta["sources"].items():
        assert digest(HERE/name) == checksum, name
    seen = set()
    with gzip.open(path,"rb") as handle:
        for row in meta["rows"]:
            key = tuple(row[k] for k in ("phase","workload","mode","rate","lang","trial"))
            assert key not in seen
            seen.add(key)
            assert row["offered"] == sum(row[k] for k in ("completed","failed","dropped","timed_out"))
            n = row["completed"]
            assert handle.tell() == row["latency_offset"]
            lat = sorted(struct.unpack(f"<{n}Q",handle.read(n*8)))
            for tag,q in (("p50_us",500),("p95_us",950),("p99_us",990),("p999_us",999)):
                expected = lat[(n*q+999)//1000-1]/1000 if n else 0
                assert math.isclose(expected,row[tag],abs_tol=.00051)
            assert math.isclose(row["rps"],n/row["elapsed_s"],abs_tol=.001)
            assert row["server_cpu_s"] > 0 and row["elapsed_s"] > 0
            assert row["lanes"] == 8 and row["rss_kib"] > 0
        assert not handle.read(1)
    return len(seen)


def summarize(meta):
    data = defaultdict(list)
    for row in meta["rows"]:
        data[(row["phase"],row["workload"],row["mode"],row["rate"],row["lang"])].append(row)
    stats = {}
    for (phase,work,mode,rate,lang), rows in data.items():
        rows.sort(key=lambda r:r["trial"])
        assert [r["trial"] for r in rows] == list(range(len(rows)))
        status = "eligible"
        if any(r["completed"] != r["offered"] for r in rows):
            status = "incomplete"
        elif any(r["client_cpu_s"]/r["elapsed_s"] > meta["max_client_cpu_fraction"] for r in rows):
            status = "client limit"
        s = dict(phase=phase,workload=work,mode=mode,rate=rate,lang=lang,trials=len(rows),status=status)
        for col in ("p50_us","p95_us","p99_us","p999_us","rps","rss_kib","ready_ms","server_cpu_s"):
            s[col] = median(r[col] for r in rows)
        for col in ("completed","offered","dropped","failed","timed_out"):
            s[col] = sum(r[col] for r in rows)
        s["max_client_cpu"] = max(r["client_cpu_s"]/r["elapsed_s"] for r in rows)
        s["budget"] = status == "eligible" and all(r["p99_us"] <= meta["p99_budget_us"] for r in rows)
        s["per_core"] = median(r["completed"]/r["server_cpu_s"] for r in rows)
        s["per_mib"] = median(r["rps"]*1024/r["rss_kib"] for r in rows)
        stats[(phase,work,mode,rate,lang)] = s
    low_load = "study" in meta
    for phase,configs in (("primary",PRIMARY),("replay",REPLAY)):
        for work in WORK:
            for mode,offered,rate,batch in ([CONFIG] if low_load else configs):
                counts = {len(data[phase,work,mode,rate,lang]) for lang in LANGS}
                assert len(counts)==1 and 0 not in counts
                for lang in LANGS:
                    assert all(r["offered"]==offered and r["batch"]==batch
                               for r in data[phase,work,mode,rate,lang])
    return stats,data


def compare(stats,data,work,mode,rate,rival):
    # 9 independent paired blocks. The interval between ranks 2 and 8 has
    # exact coverage 1 - 2*(1+9)/2^9 for a continuous population median.
    ratios = {}
    within_budget = True
    for phase, trials in (("primary",15 if rate == 1000 else 9),("replay",5)):
        key = (phase,work,mode,rate)
        keys = [(*key,lang) for lang in ("tep",rival)]
        if any(stats[k]["status"] != "eligible" for k in keys):
            return "limited"
        if mode != "fixed" and any(not stats[k]["budget"] for k in keys):
            within_budget = False
        a,b = (data[k] for k in keys)
        if len(a)!=trials:
            return "unresolved"
        if mode=="fixed":
            ratios[phase] = [x["rps"]/y["rps"] for x,y in zip(a,b,strict=True)]
        else:
            ratios[phase] = [y["p99_us"]/x["p99_us"] for x,y in zip(a,b,strict=True)]
    series = sorted(ratios["primary"])
    rank = 4 if rate == 1000 else 2
    low,high = series[rank-1],series[-rank]
    if not within_budget:
        decision = "over budget"
    elif low > 1 and min(ratios["replay"]) > 1:
        decision = "win"
    elif high < 1 and max(ratios["replay"]) < 1:
        decision = "loss"
    else:
        decision = "unresolved"
    return f"{decision} {median(series):.3f}× [{low:.3f}, {high:.3f}]"


def report(meta,stats,data):
    out = ["# Linux loopback application ledger", "",
           "The same eight lanes run against each single-threaded server. Every reply is checked byte for byte. "
           "These primary medians include incomplete and client-limited cells. Only eligible cells enter the comparisons below. "
           "See [method and scope](../../../../docs/performance/NETWORKING.md).", ""]
    for title,mode,rate in [("Fixed-work throughput","fixed",0),("p99 latency at 10,000 offers/s","sustained",10000)]:
        out += ["## "+title,"",
                "Ratios above one favor tep. Brackets give pointwise 96.1% intervals for the paired median. "
                "A decision also requires five replay blocks in the same direction. Limited cells had "
                "one or more incomplete trials or a client above 85% CPU in either phase.", "",
                "| Service | dev.5 | GCC | Clang | Rust |","|---|---|---|---|---|"]
        for work in WORK:
            comparisons = [compare(stats,data,work,mode,rate,r) for r in LANGS if r!="tep"]
            out.append("| "+" | ".join([work,*comparisons])+" |")
        out.append("")
    out += ["## Sustained rate within a 2 ms p99 budget", "",
            "Highest tested offers/s with full completion and all primary trials within budget and client limit. "
            "A dash indicates no qualifying rate. Values are lower bounds on sustainable rate over these short windows. "
            "Only the 10,000/s point has a replay.", "",
            "| Service | dev.5 | tep | GCC | Clang | Rust |","|---|---:|---:|---:|---:|---:|"]
    for work in WORK:
        rates = []
        for lang in LANGS:
            values = [r["rate"] for r in stats.values() if r["workload"]==work and r["lang"]==lang
                      and r["phase"]=="primary" and r["mode"]=="sustained" and r["budget"]]
            rates.append(str(max(values,default="—")))
        out.append("| "+" | ".join([work,*rates])+" |")
    out += ["","## Efficiency for fixed work", "",
            "Core rates divide operations by server CPU seconds. Memory rates divide wall throughput by "
            "server resident MiB after the trial. The client runs separately. These are descriptive medians.", "",
            "| Service | Build | Ops/s | Ops/CPU s | Ops/s/MiB | RSS KiB | Status |",
            "|---|---|---:|---:|---:|---:|---|"]
    for work in WORK:
        for lang in LANGS:
            r=stats["primary",work,"fixed",0,lang]
            out.append(f"| {work} | {lang} | {r['rps']:,.0f} | {r['per_core']:,.0f} | {r['per_mib']:,.0f} | {r['rss_kib']:,.0f} | {r['status']} |")
    for phase,configs in (("primary",PRIMARY),("replay",REPLAY)):
        out += ["",f"## All {phase} cells", "",
                "Rates and latency quantiles (µs) are medians over trials. Counts are totals. "
                "Tail values describe completed requests only. CPU is the maximum client CPU fraction.", "",
                "| Service | Mode | Build | Offered | Done | Dropped | Failed | Timeout | Ops/s | p50 | p95 | p99 | p99.9 | CPU | Status |",
                "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
        for work in WORK:
            for mode,_,rate,_ in configs:
                for lang in LANGS:
                    r=stats[phase,work,mode,rate,lang]
                    label=mode + (f" {rate//1000}k" if rate else "")
                    out.append(f"| {work} | {label} | {lang} | {r['offered']} | {r['completed']} | {r['dropped']} | "
                               f"{r['failed']} | {r['timed_out']} | {r['rps']:,.0f} | {r['p50_us']:.1f} | {r['p95_us']:.1f} | "
                               f"{r['p99_us']:.1f} | {r['p999_us']:.1f} | {r['max_client_cpu']:.1%} | {r['status']} |")
    return "\n".join(out)+"\n"


def low_load_report(stats,data):
    out = ["# Low-load follow-up at 1,000 offers/s","",
           "This follow-up used the same binaries after the primary sweep found no rate with complete delivery across every trial. "
           "The client offered 200 requests over 200 ms in each of 15 randomized blocks and 5 independent replays. "
           "Each service used the same eight lanes as the original experiment.","",
           "## Paired p99 latency","","Ratios divide rival p99 by tep p99. Brackets give a 96.5% pointwise median interval "
           "from primary ranks 4 and 12. A win or loss requires all five replay ratios on the same side of one, "
           "full completion, p99 within 2 ms and no trial above the 85% client CPU limit. "
           "Over budget means at least one trial of either build missed the latency gate. "
           "These short trials have only two events above the empirical p99 rank. "
           "They do not establish long-run service levels.","",
           "| Service | dev.5 | GCC | Clang | Rust |","|---|---|---|---|---|"]
    for work in WORK:
        decisions = [compare(stats,data,work,"sustained",1000,r) for r in LANGS if r!="tep"]
        out.append("| "+" | ".join([work,*decisions])+" |")
    out += ["", "## Matched-load efficiency", "",
            "Times are microseconds. The budget column requires every trial in the phase to meet a 2 ms p99, "
            "complete every offered operation and remain below the client CPU cap. Core rates divide completions "
            "by server CPU seconds. Memory rates use resident MiB after the trial. These are descriptive medians.",
            "", "| Service | Build | Phase | Done / offered | p50 | p95 | p99 | p99.9 | Ops/CPU s | Ops/s/MiB | RSS KiB | Budget |",
            "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
    for work in WORK:
        for lang in LANGS:
            for phase in ("primary","replay"):
                r=stats[phase,work,"sustained",1000,lang]
                budget = "met" if r["budget"] else ("exceeded" if r["status"]=="eligible" else r["status"])
                out.append(f"| {work} | {lang} | {phase} | {r['completed']} / {r['offered']} | "
                           f"{r['p50_us']:.1f} | {r['p95_us']:.1f} | {r['p99_us']:.1f} | {r['p999_us']:.1f} | "
                           f"{r['per_core']:,.0f} | {r['per_mib']:,.0f} | {r['rss_kib']:,.0f} | {budget} |")
    return "\n".join(out)+"\n"


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",nargs="?",type=Path,default=HERE)
    folder=parser.parse_args().directory
    meta=json.loads((folder/"results.json").read_text())
    print("verified trials",verify(meta,folder/"latencies.ns.gz"))
    stats,data=summarize(meta)
    (folder/"REPORT.md").write_text(report(meta,stats,data))
    if (folder/"budget.json").is_file():
        budget=json.loads((folder/"budget.json").read_text())
        assert budget["builds"] == meta["builds"]
        print("verified follow-up trials",verify(budget,folder/"budget.ns.gz"))
        stats,data=summarize(budget)
        (folder/"BUDGET.md").write_text(low_load_report(stats,data))
