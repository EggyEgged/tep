const assert = require('node:assert/strict');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');

(async () => {
  const browser = await chromium.launch({executablePath: process.env.BROWSER, headless: true});
  try {
    const page = await browser.newPage({offline: true, viewport: {width: 1370, height: 880}});
    const errors = [];
    page.on('pageerror', err => errors.push(err));
    await page.goto(pathToFileURL(process.argv[2]).href);
    const rows = page.locator('#list tr');
    assert.equal(await rows.count(), 516);
    assert.equal(await page.locator('.bar').count(), 10);
    assert.match(await page.innerText('#detail'), /async_spawn_yield/);
    await page.fill('#query', 'csv_roundtrip');
    assert.equal(await rows.count(), 6);
    await page.selectOption('#profile', 'native');
    assert.equal(await rows.count(), 3);
    await rows.last().click();
    assert.match(await page.innerText('#detail'), /N = 512/);
    await page.selectOption('#rival', 'best');
    for (const metric of ['heap', 'traffic', 'rss', 'efficient', 'bounded', 'resident', 'joint', 'time']) {
      await page.selectOption('#metric', metric);
      assert.equal(await rows.count(), 3);
    }
    await page.selectOption('#field', 'p95');
    await page.fill('#query', '');
    await page.selectOption('#profile', '');
    await page.click('[data-sort=ratio]');
    for (const [group, n] of [['replay',516], ['workers',16], ['heldout',8], ['taskapi',2], ['taskapi-native',2]]) {
      await page.selectOption('#group', group);
      assert.equal(await rows.count(), n);
    }
    for (const group of ['loopback','net-replay','scheduler','budget','budget-replay','scaling']) {
      await page.selectOption('#group', group);
      assert.ok(await rows.count() > 0);
    }
    await page.selectOption('#group','budget');
    for (const metric of ['rate','per_cpu','per_mib','p99_us']) {
      await page.selectOption('#metric',metric);
      assert.equal(await rows.count(),4);
    }
    await page.selectOption('#metric','time');
    await page.selectOption('#group','taskapi');
    await page.selectOption('#rival', 'tep08');
    await page.selectOption('#decision', 'n/a');
    assert.equal(await rows.count(), 2);
    await page.selectOption('#decision', '');
    await page.locator('#detail summary').click();
    assert.match(await page.innerText('#detail'), /RSS · KiB/);
    await page.setViewportSize({width: 375, height: 800});
    assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
    await page.fill('#query', 'unmatched');
    assert.equal(await rows.count(), 0);
    assert.deepEqual(errors, []);
    console.log('Offline dashboard navigation, comparisons and mobile width passed');
  } finally {
    await browser.close();
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
