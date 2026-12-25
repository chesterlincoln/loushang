// Drive the public browser interface. Use an isolated Chrome profile and the offline sample.
const { chromium } = require('playwright-core')
const { spawn, execFileSync } = require('node:child_process')
const fs = require('node:fs')
const { join, resolve } = require('node:path')
const { once } = require('node:events')
const assert = require('node:assert/strict')
const bin = resolve(process.argv[2] || 'target/debug/loushang')
const dir = fs.mkdtempSync('/tmp/loushang-web-')
const root = join(dir, 'project')
console.log('Evidence', dir)
execFileSync(bin, ['sample', '--root', root])
const source = () => fs.readFileSync(join(root, 'addition.py'), 'utf8')
const original = source()
let child, browser, page
async function start() {
  child = spawn(
    bin,
    ['web', '--root', root, '--state', join(dir, 'state'), '--exercise'],
    { stdio: ['ignore', 'pipe', 'inherit'] },
  )
  const [first] = await once(
    require('node:readline').createInterface({ input: child.stdout }),
    'line',
  )
  page = await browser.newPage({
    viewport: { width: 1220, height: 830 },
    locale: 'zh-CN',
  })
  page.setDefaultTimeout(7000)
  page.on('pageerror', (e) => console.error(e.message))
  page.on('response', (r) => {
    if (r.status() >= 400) console.log(new URL(r.url()).pathname, r.status())
  })
  await page.goto(first.trim())
  await page.getByText('本地练习', { exact: false }).first().waitFor()
  assert.equal(new URL(page.url()).hash, '')
}
async function shutdown() {
  if (child && child.exitCode === null) {
    const exit = once(child, 'exit')
    child.kill('SIGINT')
    await exit
  }
}
const input = () => page.getByRole('textbox')
const button = (name) => page.getByRole('button', { name, exact: true })
const click = (name) => button(name).click()
const shot = (name) => page.screenshot({ path: join(dir, name + '.png') })
const text = (s) => page.getByText(s, { exact: false }).last().waitFor()
async function send(s) {
  await input().fill(s)
  await page.keyboard.press('Control+Enter')
}
async function test() {
  browser = await chromium.launch({
    executablePath: process.env.CHROME || '/usr/bin/google-chrome-stable',
    chromiumSandbox: true,
  })
  await start()
  await shot('intro')
  const scale = await page.context().newCDPSession(page)
  await scale.send('Emulation.setPageScaleFactor', { pageScaleFactor: 1.3 })
  assert.ok(await page.evaluate(() => visualViewport.scale > 1.2))
  await scale.send('Emulation.setPageScaleFactor', { pageScaleFactor: 1 })
  await page.emulateMedia({ colorScheme: 'dark' })
  await shot('dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await send('慢响应')
  await button('停止').waitFor()
  await page.keyboard.press('Escape')
  await text('已停止')
  await send('断线恢复')
  await button('批准').waitFor()
  await shutdown()
  await text('连接中断')
  await page.close()
  await start()
  let dropped = false
  await page.route('**/v1/rpc', async (route) => {
    if (!dropped && route.request().postDataJSON().op === 'send') {
      const reply = await route.fetch({ maxRedirects: 0 })
      assert.equal(reply.status(), 200)
      dropped = true
      await route.abort()
    } else await route.continue()
  })
  await send(
    '修复加法，拒绝后再申请一次。' +
      '检查输出'.repeat(85) +
      ' <img onerror=throw>',
  )
  await text('操作结果不明')
  await button('批准').waitFor()
  assert.ok(dropped)
  await page.unroute('**/v1/rpc')
  assert.equal(await page.locator('article.user').count(), 3)
  assert.equal(await page.locator('img').count(), 0)
  await page.context().setOffline(true)
  await text('连接中断')
  assert.equal(await button('批准').isEnabled(), false)
  await page.context().setOffline(false)
  await button('批准').click()
  await text('AssertionError')
  await text('只替换 addition.py')
  await page.locator('#allow:enabled').waitFor()
  await shot('review')
  await page.setViewportSize({ width: 340, height: 650 })
  await shot('narrow')
  assert.ok(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  )
  await button('拒绝').dblclick()
  await text('已拒绝')
  await button('批准').waitFor()
  assert.equal(source(), original)
  await page.setViewportSize({ width: 1220, height: 830 })
  await page.keyboard.press('Tab')
  assert.ok(await page.evaluate(() => document.activeElement !== document.body))
  await click('批准')
  await text('已写入')
  await button('批准').waitFor()
  await click('批准')
  await text('修复已验证')
  await text('2 checks passed')
  await page.waitForTimeout(300)
  assert.equal(await input().inputValue(), '')
  await shot('verified')
  assert.equal(source(), original.replace('a - b', 'a + b'))
  await page.mouse.move(650, 390)
  await page.mouse.wheel(0, -900)
  await button('回到最新').click()
  await shutdown()
  await page.close()
  await start()
  await text('修复已验证')
  await shot('reopen')
  await page.reload()
  await text('链接已用')
  assert.equal(await input().isEnabled(), false)
  execFileSync('python3', [join(__dirname, 'check.py'), root], {
    stdio: 'inherit',
  })
  console.log('PASS web')
}
test()
  .catch(async (e) => {
    if (page && !page.isClosed()) await shot('failure')
    console.error(e.message)
    process.exitCode = 1
  })
  .finally(async () => {
    await shutdown()
    await browser?.close()
  })
