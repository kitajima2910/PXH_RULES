// Do `pxh engine` ghi ra cạnh measure-game.mjs và chạy: chơi thử một vòng game, từ màn hình mở đầu tới lúc thắng, thua, chơi lại.
// Game khai báo trạng thái ở <html data-game="mo-dau|choi|thang|thua">; `?bot=thang`, `?bot=thua` thì bot tự bấm phím.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const START = 'chơi|bắt đầu|vào game|vào trận|play|start|begin'
const AGAIN = 'chơi lại|thử lại|ván mới|lại|tiếp|again|retry|restart|replay|try|continue|next'
const END = 45000

/** Chạy trong trang trước mã của game: ghi lại mọi lần đổi trạng thái kèm thời điểm. */
function watch() {
  const log = (window.__pxhLog = [])
  const see = () => { const v = document.documentElement?.dataset.game; if (v && log.at(-1)?.[0] !== v) log.push([v, performance.now()]) }
  const begin = () => { new MutationObserver(see).observe(document.documentElement, { attributes: true, attributeFilter: ['data-game'] }); see() }
  if (document.documentElement) begin()
  else new MutationObserver((_, o) => { if (document.documentElement) { o.disconnect(); begin() } }).observe(document, { childList: true })
}

/** Chạy trong trang: tâm của nút đang thấy có chữ khớp. */
function button(words) {
  const re = new RegExp(words, 'i')
  for (const b of document.querySelectorAll('button, a, [role=button], input[type=button]')) {
    const r = b.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2, text = b.innerText || b.value || b.ariaLabel || ''
    if (r.width && r.height && re.test(text) && !/cách chơi|hướng dẫn|how to/i.test(text) && b.contains(document.elementFromPoint(x, y))) return [x, y]
  }
}

async function play({ send, on, base, dir, bot, step }) {
  const errors = new Set(), problems = []
  on['Runtime.exceptionThrown'] = ({ exceptionDetails: e }) => errors.add((e.exception?.description ?? e.text).split('\n')[0])
  for (const d of ['Inspector', 'Runtime', 'Page']) await send(d + '.enable')
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false })
  await send('Emulation.setFocusEmulationEnabled', { enabled: true })
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `(${watch})()` })
  const js = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.value
  const now = () => js('document.documentElement.dataset.game ?? ""')
  const until = async (states, ms) => { const end = Date.now() + ms; for (;;) { const s = await now(); if (states.includes(s)) return s; if (Date.now() > end) return ''; await wait(100) } }
  const shot = async (name) => writeFileSync(join(dir, name + '.png'), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))
  const click = async ([x, y]) => { for (const [type, buttons] of [['mouseMoved', 0], ['mousePressed', 1], ['mouseReleased', 0]]) await send('Input.dispatchMouseEvent', { type, x, y, button: buttons || type === 'mouseReleased' ? 'left' : 'none', buttons, clickCount: type === 'mouseMoved' ? 0 : 1 }) }
  const press = async (code) => { for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, code, key: code === 'Space' ? ' ' : code, windowsVirtualKeyCode: code === 'Space' ? 32 : 13 }) }
  /**
   * Bấm cho tới khi game sang trạng thái mong đợi. Tìm lại nút nhiều lần: nút có thể hiện sau khi mã nạp xong, và
   * Vite có thể tự tải lại trang ở lần mở đầu. Không có nút thì thử giữa màn hình, Enter, phím cách.
   */
  const go = async (words, states, ms) => {
    const begin = Date.now(), others = [() => click([640, 360]), () => press('Enter'), () => press('Space')]
    for (let i = 0; Date.now() - begin < ms;) {
      const at = await js(`(${button})(${JSON.stringify(words)})`)
      if (at) await click(at)
      else if (Date.now() - begin > ms / 3) await others[i++ % 3]()
      if (await until(states, at ? 2500 : 500)) return true
    }
  }
  const url = new URL(base)
  if (bot) url.searchParams.set('bot', bot)
  const where = bot ? `?bot=${bot}` : 'mở bình thường'
  step(`mở game (${where})`)
  const nav = await send('Page.navigate', { url: url.href })
  if (nav.errorText) throw Error(`không mở được ${url.href}: ${nav.errorText}`)
  const done = () => [...problems, ...[...errors].slice(0, 3).map((e) => `${where}: lỗi JavaScript: ${e}`)]
  const first = await until(['mo-dau', 'choi', 'thang', 'thua'], 20000)
  if (!first) { problems.push(`${where}: game chưa khai báo trạng thái. Đặt \`document.documentElement.dataset.game\` thành \`mo-dau\`, \`choi\`, \`thang\`, \`thua\` mỗi khi đổi màn hình`); return done() }
  if (first !== 'mo-dau') problems.push(`${where}: chưa có màn hình mở đầu, game vào thẳng \`${first}\``)
  else {
    await wait(600)
    await shot('mo-dau')
    step(`bấm bắt đầu (${where})`)
    if (!(await go(START, ['choi', 'thang', 'thua'], 15000))) { problems.push(`${where}: ở màn hình mở đầu, bấm nút bắt đầu, giữa màn hình, Enter hay phím cách đều không vào chơi (\`choi\`)`); return done() }
  }
  if (!bot) return done()
  step(`chờ ${bot} (${where})`)
  const end = await until(['thang', 'thua'], END), name = { thang: 'thắng', thua: 'thua' }
  if (!end) { problems.push(`${where}: sau ${END / 1000} giây vẫn chưa ${name[bot]}. Bot phải chơi xong một ván trong 30 giây; ván dài thì cho bot chơi màn ngắn nhất`); await shot(bot); return done() }
  await wait(500)
  await shot(end)
  if (end !== bot) problems.push(`${where}: kết quả là ${name[end]}, phải là ${name[bot]}`)
  const log = await js('window.__pxhLog'), i = log.findIndex(([s]) => s === end), from = log.slice(0, i).findLast(([s]) => s === 'choi')
  if (!from || log[i][1] - from[1] < 1500) problems.push(`${where}: vào chơi chưa tới 1,5 giây đã ${name[end]}. Bot phải bấm phím qua lớp điều khiển của người chơi, không gán thẳng kết quả`)
  step(`chơi lại (${where})`)
  if (!(await go(AGAIN, ['choi', 'mo-dau'], 9000))) problems.push(`${where}: ${name[end]} xong không chơi lại được bằng nút trên màn hình, Enter hay phím cách`)
  return done()
}

/** Mỗi ván một trình duyệt riêng, chung một server. */
export async function checkLoop({ openBrowser, base, turn, bots, dir, step }) {
  const all = await Promise.all((bots.length ? bots : ['']).map(async (bot, i) => play({ ...(await openBrowser(turn * 10 + i)), base, dir, bot, step })))
  return { url: base, problems: [...new Set(all.flat())] }
}
