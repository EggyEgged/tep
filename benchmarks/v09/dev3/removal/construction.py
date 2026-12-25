"""Independent expected output for the two fixed-width records."""
CASES = [("literal", 0, 1024, "A"), ("clone", 1, 1024, "A")]


def expected(which, n, seed):
    if which == 0:
        return sum((i, seed, i + seed, i ^ seed, 7, 11, 13, 17)[i % 8] for i in range(n))
    parts = ["é".encode(), b"record", "λ,🐍,水".encode()]
    return sum(len(part) + part[0] for part in (parts[(i + seed) % 3] for i in range(n)))
