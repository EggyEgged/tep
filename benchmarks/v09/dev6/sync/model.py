"""Finite-state checks for the channel notification and handle protocols.

A transition models one section under the channel mutex, one state exchange,
or one section under the stack waiter's mutex. These checks do not attempt
to model compiler motion, weak memory, pthread internals or OS scheduling.
"""
from collections import deque


def ring(capacity, clients):
    # Queue length, sleeping senders, signalled senders not yet reacquired,
    # sleeping receivers, signalled receivers not yet reacquired.
    pending = deque([(0, 0, 0, 0, 0)])
    seen = set()
    while pending:
        state = pending.popleft()
        if state in seen:
            continue
        seen.add(state)
        n, ss, sa, rs, ra = state
        assert 0 <= n <= capacity
        assert 0 <= ss + sa <= clients and 0 <= rs + ra <= clients
        # No available unit may need an additional sleeping waiter.
        assert not ss or capacity - n <= sa
        assert not rs or n <= ra
        for sending in (True, False):
            space = capacity - n if sending else n
            sleeping, signalled, other, awake = (ss, sa, rs, ra) if sending else (rs, ra, ss, sa)

            def step(delta, s, a, k=0):
                lanes = (s, a, other - k, awake + k)
                if not sending:
                    lanes = lanes[2:] + lanes[:2]
                pending.append((n + (delta if sending else -delta), *lanes))

            if sleeping:
                step(0, sleeping - 1, signalled + 1)  # spurious wake
            for woken in (True, False):
                if (not signalled if woken else signalled + sleeping == clients):
                    continue
                active = signalled - int(woken)
                if not space:
                    step(0, sleeping + 1, active)  # new wait or go back to sleep
                    step(0, sleeping, active)      # timeout / try failure
                else:
                    available = capacity - space + 1
                    signal = int(other > 0 and available <= other + awake)
                    step(1, sleeping, active, signal)
    return len(seen)


def pool(join):
    # owner position, worker position, task state, number of destructions
    pending = deque([("start", "publish", "null", 0)])
    seen = set()
    while pending:
        state = pending.popleft()
        if state in seen:
            continue
        seen.add(state)
        owner, worker, task, freed = state
        if owner == worker == "returned":
            assert freed == 1
            continue
        assert not freed
        progressed = False
        if worker == "publish":
            if task == "waiter":
                pending.append((owner, "signal", "finished", 0))
            else:
                pending.append((owner, "returned", "finished", int(task == "dropped")))
            progressed = True
        if worker == "signal":
            assert owner in ("install", "waiting")
            pending.append(("notified", "returned", task, 0))
            progressed = True
        if owner == "start" and not join:
            pending.append(("returned", worker, "dropped", int(task == "finished")))
            progressed = True
        elif owner == "start":
            pending.append(("returned", worker, task, 1) if task == "finished"
                           else ("register", worker, task, 0))
            progressed = True
        elif owner == "register":
            pending.append(("returned", worker, task, 1) if task == "finished"
                           else ("install", worker, "waiter", 0))
            progressed = True
        elif owner == "install":
            pending.append(("waiting", worker, task, 0))
            progressed = True
        elif owner == "notified":
            assert worker == "returned"
            pending.append(("returned", worker, task, 1))
            progressed = True
        assert progressed
    return len(seen)


if __name__ == "__main__":
    print("channel states", sum(ring(cap, p) for cap in range(1, 9) for p in range(1, 5)))
    print("handle states", pool(True) + pool(False))
