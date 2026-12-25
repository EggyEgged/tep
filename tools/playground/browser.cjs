// From the repository root with playwright-core available and CHROMIUM set.
const {chromium} = require("playwright-core")
const {spawn} = require("node:child_process")
const {once} = require("node:events")
const assert = require("node:assert/strict")

async function test() {
    const server = spawn(process.env.TEP || "target/release/tep", ["playground"],
                         {stdio: ["ignore", "pipe", "inherit"]})
    let browser
    try {
        const url = (await once(server.stdout, "data", {signal: AbortSignal.timeout(10000)}))[0].toString().trim()
        assert.match(url, /^http:\/\/127\.0\.0\.1:/)
        browser = await chromium.launch({executablePath: process.env.CHROMIUM, headless: true})
        const page = await browser.newPage()
        const errors = []
        page.on("pageerror", error => errors.push(error.message))
        page.on("response", response => {
            if (!response.ok() || new URL(response.url()).origin !== new URL(url).origin) errors.push(response.url())
        })
        await page.goto(url)
        async function click(id) {
            await page.click("#" + id)
            await page.waitForFunction(() => !document.getElementById("run").disabled)
        }
        for (const [name, line] of [["Squares", "5 squared is 25"], ["Ownership", "Hello, tep!"],
                                     ["Pattern matching", "42"]]) {
            await page.selectOption("#examples", name)
            await click("run")
            assert.equal(await page.textContent("#status"), "Exit 0", await page.textContent("#diagnostics"))
            assert.ok((await page.textContent("#stdout")).includes(line))
        }
        await page.fill("#source", "fn main():\n    let n=4\n    print(n)")
        await click("format")
        const formatted = await page.inputValue("#source")
        assert.ok(formatted.includes("n = 4"))
        page.once("dialog", dialog => dialog.accept("example"))
        await page.click("#save")
        await page.reload()
        await page.selectOption("#examples", "Saved · example")
        assert.equal(await page.inputValue("#source"), formatted)
        await page.setViewportSize({width: 390, height: 840})
        await page.click("#theme")
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth))
        await page.fill("#source", "fn main():\n    print(unbound)")
        await click("run")
        assert.ok((await page.textContent("#diagnostics")).includes("unbound"))
        assert.deepEqual(errors, [])
        console.log("Browser examples, output, formatting, storage, mobile layout and diagnostics passed")
    } finally {
        server.kill()
        if (browser) await browser.close()
    }
}
test().catch(error => { console.error(error); process.exitCode = 1 })
