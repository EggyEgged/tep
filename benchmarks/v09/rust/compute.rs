//! Workload IDs and the input domain are defined in harness/compute.py.
//! The common harness uses a 64-bit usize ABI.
unsafe extern "C" {
    fn observe(p: *const u8, length: usize);
}

fn publish(bytes: &[u8]) {
    if !bytes.is_empty() {
        // SAFETY: The harness consumes only initialized bytes and retains no pointer.
        unsafe { observe(bytes.as_ptr(), bytes.len()) };
    }
}

fn bits(x: f64) -> usize {
    x.to_bits() as usize
}

fn sample(i: usize, seed: usize) -> usize {
    ((i * 1103515245 + seed * 12345) >> 11) & 65535
}

fn doubles(n: usize, seed: usize) -> Vec<f64> {
    (0..n).map(|i| sample(i, seed) as f64).collect()
}

fn vectors(which: usize, n: usize, seed: usize) -> usize {
    let mut a = doubles(n, seed);
    let b = doubles(n, seed + 1);
    let mut total = 0.0;
    if which == 2 {
        for (x, y) in a.iter_mut().zip(&b) {
            *x += *y;
        }
        if n > 0 {
            // SAFETY: f64 contains no padding, and all n entries are initialized.
            unsafe { observe(a.as_ptr().cast(), n * 8) };
        }
        for x in &a {
            total += x;
        }
    } else {
        for (x, y) in a.iter().zip(&b) {
            total += x * y;
        }
    }
    bits(total)
}

fn matrix(n: usize, seed: usize, transpose: bool) -> usize {
    let a = doubles(n * n, seed);
    let mut b = doubles(n * n, seed + 1);
    if transpose {
        for i in 0..n {
            for j in 0..i {
                b.swap(i * n + j, j * n + i);
            }
        }
    }
    let mut total = 0.0;
    for i in 0..n {
        let row = &a[i * n..(i + 1) * n];
        for j in 0..n {
            let mut cell = 0.0;
            if transpose {
                let column = &b[j * n..(j + 1) * n];
                for (x, y) in row.iter().zip(column) {
                    cell += x * y;
                }
            } else {
                for (k, x) in row.iter().enumerate() {
                    cell += x * b[k * n + j];
                }
            }
            total += cell;
        }
    }
    bits(total)
}

fn escape(cx: f64, cy: f64) -> usize {
    let (mut x, mut y) = (0.0, 0.0);
    for i in 0..48 {
        let xx = x * x;
        let yy = y * y;
        if xx + yy > 4.0 {
            return i;
        }
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
    }
    48
}

fn simd(n: usize, seed: usize) -> usize {
    // Four packed lanes, with a one-lane rotation between updates.
    let mut v = [seed as u32, 13, 31, 47];
    for _ in 0..n {
        v = std::array::from_fn(|i| v[i].wrapping_mul(v[i]).wrapping_add(v[(i + 1) % 4]));
    }
    v.into_iter().fold(0u32, u32::wrapping_add) as usize
}

fn numeric(which: usize, n: usize, seed: usize) -> usize {
    match which {
        0 => {
            let mut x = seed;
            for _ in 0..n {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                x ^= x >> 27;
            }
            x
        }
        1 => {
            let mut x = seed as f64 / 65536.0;
            for _ in 0..n {
                x = 3.875 * x * (1.0 - x);
            }
            bits(x)
        }
        2 | 3 => vectors(which, n, seed),
        4 | 32 => matrix(n, seed, which == 32),
        5 => (0..n)
            .map(|i| sample(i, seed))
            .fold(0usize, usize::wrapping_add),
        6 => {
            if n == 0 {
                return 0;
            }
            let dx = (1.0 + seed as f64 / 65536.0) / n as f64;
            let mut area = 0.0;
            for i in 0..n {
                let x = (i as f64 + 0.5) * dx;
                area += 4.0 / (1.0 + x * x);
            }
            bits(area * dx)
        }
        7 => {
            let mut total = 0.0;
            for i in 0..n {
                let x = sample(i, seed) as f64 / 65536.0;
                total += (((x - 2.0) * x + 3.0) * x - 4.0) * x + 5.0;
            }
            bits(total)
        }
        8 => {
            let mut hits = 0;
            for j in 0..n {
                let y = j as f64 * 2.5 / n as f64 - 1.25;
                for i in 0..n {
                    let x = (i as f64 + seed as f64 / 65536.0) * 3.0 / n as f64 - 2.0;
                    hits += escape(x, y);
                }
            }
            hits
        }
        9 => {
            let mut position = seed as f64 / 65536.0;
            let mut velocity = 0.0;
            for _ in 0..n {
                velocity -= position * 0.001;
                position += velocity * 0.001;
            }
            bits(position) ^ bits(velocity)
        }
        _ => simd(n, seed),
    }
}

fn words(n: usize, seed: usize) -> Vec<usize> {
    (0..n).map(|i| sample(i, seed)).collect()
}

fn weighted(a: &[usize]) -> usize {
    a.iter().enumerate().map(|(i, x)| (i + 1) * x).sum()
}

fn sift(a: &mut [usize], mut root: usize) {
    while 2 * root + 1 < a.len() {
        let mut child = 2 * root + 1;
        if child + 1 < a.len() && a[child] < a[child + 1] {
            child += 1;
        }
        if a[root] >= a[child] {
            return;
        }
        a.swap(root, child);
        root = child;
    }
}

fn heapsort(n: usize, seed: usize) -> usize {
    let mut a = words(n, seed);
    for i in (0..n / 2).rev() {
        sift(&mut a, i);
    }
    for end in (1..n).rev() {
        a.swap(0, end);
        sift(&mut a[..end], 0);
    }
    weighted(&a)
}

fn search(which: usize, n: usize, seed: usize) -> usize {
    let a: Vec<_> = (0..n).map(|i| 2 * i).collect();
    let mut hits = 0;
    for q in 0..64 {
        let mut key = sample(q, seed) % (2 * n + 1);
        if which == 31 {
            key |= 1;
        }
        if which == 12 {
            let mut lo = 0;
            let mut hi = n;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                if a[mid] < key {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            if lo < n && a[lo] == key {
                hits += lo + 1;
            }
        } else if let Some(i) = a.iter().position(|x| *x == key) {
            hits += i + 1;
        }
    }
    hits
}

fn bfs(n: usize, seed: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let mut dist = vec![n; n];
    let mut queue = Vec::with_capacity(n);
    queue.push(0);
    dist[0] = 0;
    let mut head = 0;
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        for v in [(u + 1) % n, sample(u, seed) % n] {
            if dist[v] == n {
                dist[v] = dist[u] + 1;
                queue.push(v);
            }
        }
    }
    weighted(&dist)
}

fn shortest(n: usize, seed: usize) -> usize {
    let mut d = Vec::with_capacity(n + 1);
    d.push(0);
    for i in 1..=n {
        let mut best = d[i - 1] + 1 + sample(i, seed) % 11;
        if i >= 5 {
            best = best.min(d[i - 5] + 1 + sample(i, seed + 1) % 23);
        }
        d.push(best);
    }
    d[n]
}

fn visit(a: &[usize], i: usize, depth: usize) -> usize {
    if i >= a.len() {
        return 0;
    }
    a[i] * depth + visit(a, i * 2 + 1, depth + 1) + visit(a, i * 2 + 2, depth + 1)
}

fn text(n: usize, seed: usize) -> Vec<u8> {
    (0..n)
        .map(|i| 97 + (sample(i * i, seed) % 4) as u8)
        .collect()
}

fn edit_distance(n: usize, seed: usize) -> usize {
    let a = text(n, seed);
    let b = text(n, seed + 113);
    let mut row: Vec<_> = (0..=n).collect();
    for i in 1..=n {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=n {
            let old = row[j];
            let cost = prev + usize::from(a[i - 1] != b[j - 1]);
            row[j] = cost.min(old + 1).min(row[j - 1] + 1);
            prev = old;
        }
    }
    row[n]
}

fn block(capacity: usize, value: usize) -> Vec<u8> {
    let mut a = Vec::with_capacity(capacity);
    a.push(value as u8);
    publish(&a);
    a
}

fn arena(n: usize, seed: usize) -> usize {
    // The 16-byte stride and u64-backed storage guarantee 8-byte alignment.
    let mut a = Vec::<[u64; 2]>::with_capacity(n);
    for i in 0..n {
        a.push([u64::from(sample(i, seed) as u8).to_le(), 0]);
    }
    // SAFETY: the initialized entries consist of two u64s with no padding.
    let data = unsafe { std::slice::from_raw_parts(a.as_ptr().cast::<u8>(), n * 16) };
    data.iter().map(|x| usize::from(*x)).sum()
}

fn transfer(n: usize, seed: usize, copying: bool) -> usize {
    if n == 0 {
        return 0;
    }
    // Keep the output initially uninitialized, just as in tep and C.
    let mut out = Vec::<u8>::with_capacity(n);
    let mut sum = 0;
    if copying {
        let src = vec![seed as u8; n];
        publish(&src);
        for i in 0..8 {
            out.clear();
            out.extend_from_slice(&src);
            publish(&out);
            sum += usize::from(out[i % n]);
        }
    } else {
        for i in 0..8 {
            out.clear();
            out.resize(n, (seed + i) as u8);
            publish(&out);
            sum += usize::from(out[i % n]);
        }
    }
    sum
}

fn access_pattern(which: usize, n: usize, seed: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let mut links: Vec<_> = (0..n).collect();
    let mut state = seed;
    for end in (1..n).rev() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        links.swap(end, state % end);
    }
    let mut sum = 0usize;
    let mut p = seed % n;
    for scan in 0..16 {
        for i in 0..n {
            p = match which {
                26 => links[i],
                27 => links[links[i]],
                _ => links[p],
            };
            sum = sum.wrapping_add((scan * n + i + 1).wrapping_mul(p));
        }
    }
    sum
}

fn histogram(n: usize, seed: usize) -> usize {
    let mut bins = [0u8; 256];
    for i in 0..n {
        let index = sample(i, seed) & 255;
        bins[index] = bins[index].wrapping_add(1);
    }
    publish(&bins);
    bins.iter()
        .enumerate()
        .map(|(i, x)| (i + 1) * usize::from(*x))
        .sum()
}

fn churn(n: usize, seed: usize) -> usize {
    let mut blocks: Vec<_> = (0..n)
        .map(|i| block(32 + sample(i, seed) % 480, sample(i, seed)))
        .collect();
    for i in (0..n).step_by(2) {
        blocks[i] = block(512 + sample(i, seed) % 512, sample(i, seed + 1));
    }
    blocks.iter().map(|b| usize::from(b[0])).sum()
}

#[unsafe(no_mangle)]
pub extern "C" fn compute(which: usize, n: usize, seed: usize) -> usize {
    match which {
        0..=10 | 32 => numeric(which, n, seed),
        11 => heapsort(n, seed),
        12 | 13 | 31 => search(which, n, seed),
        14 => bfs(n, seed),
        15 => shortest(n, seed),
        16 => visit(&words(n, seed), 0, 1),
        17 => text(n, seed).windows(4).filter(|w| *w == b"abcd").count(),
        18 => edit_distance(n, seed),
        19 => {
            let mut a = words(n, seed);
            a.retain(|x| *x < 32768);
            weighted(&a)
        }
        20 | 21 => {
            let size = if which == 20 { 32 } else { 262144 };
            (0..n)
                .map(|i| usize::from(block(size, sample(i, seed))[0]))
                .sum()
        }
        22 => {
            let mut a = Vec::new();
            for i in 0..n {
                a.push(sample(i, seed) as u8);
            }
            publish(&a);
            a.iter().map(|x| usize::from(*x)).sum()
        }
        23 => arena(n, seed),
        24 | 25 => transfer(n, seed, which == 24),
        26..=28 => access_pattern(which, n, seed),
        29 => histogram(n, seed),
        30 => churn(n, seed),
        _ => std::process::abort(),
    }
}
