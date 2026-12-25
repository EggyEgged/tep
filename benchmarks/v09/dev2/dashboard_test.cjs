// Local-only smoke test. Point BROWSER at an installed Chromium-based browser.
const assert = require("node:assert/strict");
const {pathToFileURL} = require("node:url");
const {chromium} = require("playwright-core");

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.BROWSER,
    headless: true,
    args: ["--disable-dev-shm-usage"],
  });
  try {
    const page = await browser.newPage({viewport: {width: 1366, height: 850}, offline: true});
    const errors = [];
    page.on("pageerror", error => errors.push(error));
    await page.goto(pathToFileURL(process.argv[2]).href);
    const items = page.locator("#list tr");
    assert.equal(await page.locator("#cards button").count(), 4);
    assert.ok(await items.count() > 50);
    await page.fill("#search", "records");
    await page.selectOption("#against", "history");
    assert.equal(await items.count(), 18);
    await page.selectOption("#status", "faster");
    assert.ok(await items.count() > 0);
    await page.locator("#list button").last().click();
    assert.match(await page.innerText("#detail"), /dev.1/);
    await page.click('[data-view="goals"]');
    assert.equal(await items.count(), 7);
    await page.click('[data-view="workers"]');
    assert.equal(await page.locator("#detail .bar").count(), 5);
    await page.selectOption("#measure", "peak_kib");
    assert.match(await page.innerText("#detail"), /MiB/i);
    await page.click('[data-view="trace"]');
    await page.selectOption("#action", "unchanged");
    assert.match(await page.innerText("#notes"), /1 \/ 1 hits/);
    await page.click('[data-view="resources"]');
    await page.selectOption("#action", "check1024");
    assert.match(await page.innerText("#timeline"), /syscalls/);
    await page.click('[data-view="explore"]');
    await page.selectOption("#boundary", "direct");
    await page.selectOption("#against", "rival");
    await page.fill("#search", "hello");
    assert.ok(await items.count() > 0);
    await page.selectOption("#measure", "cpu_ns");
    assert.match(await page.innerText("#detail"), /GCC/);
    await page.setViewportSize({width: 390, height: 844});
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390);
    await page.locator("#cards button").last().click();
    assert.match(await page.innerText("#detail"), /editor/);
    assert.deepEqual(errors, []);
    console.log("Offline compiler dashboard passed desktop and narrow-screen controls");
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
