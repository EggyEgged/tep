// Run against a full sweep with BROWSER set to a local Chromium executable.
const assert = require('node:assert/strict');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright-core');

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.BROWSER,
    headless: true,
    args: ['--disable-dev-shm-usage'],
  });
  try {
    const page = await browser.newPage({viewport: {width: 1366, height: 850}, offline: true});
    const errors = [];
    page.on('pageerror', e => errors.push(e));
    await page.goto(pathToFileURL(process.argv[2]).href);
    const rows = page.locator('#list tr');
    assert.equal(await rows.count(), 516);
    assert.equal(await page.locator('#bars .bar').count(), 7);
    const history = page.locator('a[href="first.html"]');
    if (await history.count()) {
      await history.click();
      await page.waitForURL('**/first.html');
      await page.locator('a[href="FIRST.md"]').waitFor();
      assert.equal(await rows.count(), 516);
      assert.equal(await page.locator('a[href="FIRST.md"]').count(), 1);
      await page.click('a[href="index.html"]');
      await page.waitForURL('**/index.html');
      await page.locator('a[href="REPORT.md"]').waitFor();
      assert.equal(await page.locator('a[href="REPORT.md"]').count(), 1);
    }
    await page.click('[data-search="vector_add"]');
    assert.equal(await rows.count(), 6);
    await page.selectOption('#profile', 'native');
    assert.equal(await rows.count(), 3);
    assert.match(await page.innerText('#model'), /partial budget/);
    for (const name of ['GCC', 'Clang', 'Rust', 'previous', 'dev1', 'dev2']) {
      await page.selectOption('#rival', name);
      assert.equal(await rows.count(), 3);
      assert.equal(await page.locator('.pairs b').count(), 8);
    }
    await page.selectOption('#metric', 'stripped_bytes');
    assert.match(await page.innerText('#note'), /dev.2/);
    await page.locator('#scale button').last().click();
    assert.match(await page.innerText('#detail'), /16,384/);
    await page.click('[data-filter="time"]');
    assert.equal(await rows.count(), Number(await page.locator('#cards strong').last().innerText()));
    await page.click('[data-search=""]');
    await page.selectOption('#run', 'library');
    assert.equal(await rows.count(), 186);
    await page.click('#jumpCode');
    await page.selectOption('#operation', 'vector_add');
    await page.selectOption('#reference', 'clang');
    assert.match(await page.innerText('#panes'), /addpd/);
    assert.match(await page.innerText('#panes'), /Clang/i);
    await page.selectOption('#isa', 'native');
    await page.selectOption('#operation', 'simd_u32x4');
    assert.match(await page.innerText('#panes'), /vpmulld/);
    await page.setViewportSize({width: 390, height: 844});
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390);
    await page.fill('#search', 'no matches');
    assert.equal(await rows.count(), 0);
    assert.match(await page.innerText('#detail'), /No matches/);
    assert.deepEqual(errors, []);
    console.log('Offline dashboard passed desktop and mobile controls');
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
