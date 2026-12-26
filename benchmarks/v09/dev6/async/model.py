"""Small exhaustive state models for the async publication protocols.

These enumerate linearization orders, including a stale join state load unless
the exchange forces visibility. They do not model compiler or hardware memory
models, allocator reuse or the complete runtime.
"""
from itertools import permutations


def joins():
    # (P)ublish DONE then e(X)change and (W)ake. (R)egister by exchange,
    # (L)oad DONE again, then (D)rop. Assume a stale first poll load and
    # an existing registration. A fresh first observation needs no exchange.
    paths = 0
    for order in permutations('PXWRLD'):
        i = order.index
        if not (i('P') < i('X') < i('W') and i('R') < i('L') < i('D')):
            continue
        # If X precedes R, R reads X's release and has to see published
        # state. Otherwise a concurrent L may still observe pending.
        visible = [True] if i('X') < i('R') else [False, True] if i('P') < i('L') else [False]
        for ready in visible:
            slot = 1
            released = []
            for action in order:
                if action == 'X':
                    taken, slot = slot, None
                if action == 'R':
                    released.append(slot)
                    slot = 2
                if action == 'W':
                    released.append(taken)
                if action == 'D':
                    if not ready and i('D') < i('W'):
                        # A pending consumer can also abandon its join.
                        abandoned = True
                    else:
                        abandoned = False
                    released.append(slot)
                    slot = None
            assert sorted(x for x in released if x) == [1, 2]
            assert ready or abandoned or taken == 2
            paths += 1
    return paths


def queue():
    # A worker returns Pending. A remote notification can run on either
    # side of this transition. It never enqueues while POLLING is true.
    paths = 0
    for cancel in (False, True):
        for yielded in (False, True):
            for order in permutations('PAB' + ('C' if cancel else '')):
                polling, notified, cancelled, cleaned = True, False, False, False
                queued = 0
                for action in order:
                    if action == 'P':
                        polling = False
                        if cancelled:
                            cleaned = True
                        elif notified or yielded:
                            queued += 1
                    elif action == 'C':
                        cancelled = True
                        if not polling and not queued:
                            queued += 1
                    elif not cancelled:
                        if polling:
                            notified = True
                        elif not queued:
                            queued += 1
                    assert queued <= 1
                    assert not (queued and (polling or cleaned))
                assert queued or (cancel and cleaned)
                paths += 1
    return paths


def registry():
    # Winning publication installs either the terminal sentinel or a
    # registry. Registration and detach serialize under the registry mutex.
    paths = 0
    for order in permutations('CLAWRD'):
        i = order.index
        if not (i('C') < i('L') and i('A') < i('W') and i('R') < i('D')):
            continue
        target = None
        cancelled = False
        enrolled, signalled = set(), set()
        for action in order:
            if action in 'CAR' and not target:
                target = 'terminal' if action == 'C' else 'list'
            if action == 'L':
                cancelled = True
                signalled.update(enrolled)
                enrolled.clear()
            if action in 'WD':
                if target == 'terminal' or cancelled:
                    signalled.add(action)
                else:
                    enrolled.add(action)
        assert signalled == {'W', 'D'} and not enrolled
        paths += 1
    return paths


if __name__ == '__main__':
    print(f'{joins()} join paths, {queue()} pending transitions, {registry()} registry orders')
