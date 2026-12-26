use tokio::runtime::Builder;
use tokio::task::yield_now;

async fn ready(x: usize) -> usize {
    (x * 251 + 31) % 65521
}
async fn delayed(x: usize) -> usize {
    yield_now().await;
    (x * 251 + 31) % 65521
}

async fn run_job(id: usize, mode: usize) -> usize {
    if mode == 2 {
        yield_now().await;
        return id;
    }
    let mut x = id;
    for attempt in 0..=id % 3 {
        for _ in 0..1 + (id + attempt) % 4 {
            for _ in 0..if id % 13 == 0 { 512 } else { 64 } {
                x = (x * 251 + 31) % 65521;
            }
            yield_now().await;
        }
    }
    x
}

async fn page(mode: usize, n: usize, base: usize) -> usize {
    let mut sum = 0;
    if mode < 2 {
        let mut x = base;
        for _ in 0..n {
            x = if mode == 0 {
                ready(x).await
            } else {
                delayed(x).await
            };
            sum += x;
        }
    } else {
        let jobs = (base..base + n)
            .map(|id| tokio::spawn(run_job(id, mode)))
            .collect::<Vec<_>>();
        for (i, job) in jobs.into_iter().enumerate() {
            sum += (i + 1) * job.await.unwrap();
        }
    }
    sum
}

#[unsafe(no_mangle)]
pub extern "C" fn scheduler(spec: usize, n: usize, seed: usize) -> usize {
    let workers = (spec / 10) % 100;
    let rt = if workers == 0 {
        Builder::new_current_thread().build()
    } else {
        Builder::new_multi_thread().worker_threads(workers).build()
    }
    .unwrap();
    if spec % 10 == 4 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        return seed;
    }
    (0..spec / 1000)
        .map(|b| rt.block_on(page(spec % 10, n, seed + b)))
        .sum()
}
