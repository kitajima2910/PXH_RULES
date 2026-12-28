// Do `pxh engine` ghi ra cạnh measure-game.mjs và chạy: mở trang ở ba cỡ màn hình, tìm lỗi nhìn thấy được.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SIZES = [[375, 812], [768, 1024], [1280, 800]]
const wait = (ms) => new Promise((r) => setTimeout(r, ms))

/** Chạy trong trang: cuộn hết để hiện các phần chờ cuộn tới, rồi về đầu trang. */
async function reveal() {
  const max = Math.min(document.documentElement.scrollHeight, 15000)
  for (let y = 0; y < max; y += 500) { scrollTo(0, y); await new Promise((r) => setTimeout(r, 50)) }
  scrollTo(0, 0)
  await new Promise((r) => setTimeout(r, 400))
}

/** Chạy trong trang: chữ và hình bị tràn hoặc bị cắt ở bề rộng W. */
function layout(W) {
  const name = (e) => {
    const cls = typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/)[0] : ''
    const text = (e.innerText || e.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 25)
    return e.tagName.toLowerCase() + (e.id ? '#' + e.id : cls) + (text ? ` "${text}"` : '')
  }
  const shown = (e) => { const s = getComputedStyle(e); return s.visibility !== 'hidden' && +s.opacity > 0.05 }
  /** Khung gần nhất cắt hoặc cuộn ngang phần thừa. */
  const frame = (e) => { for (let p = e.parentElement; p && p !== document.body && p !== document.documentElement; p = p.parentElement) if (getComputedStyle(p).overflowX !== 'visible') return p }
  const out = { over: Math.max(0, document.documentElement.scrollWidth - W), wide: [], cut: [] }
  for (const e of document.querySelectorAll('body *')) {
    if (e.closest('svg') && e.tagName !== 'svg') continue
    const r = e.getBoundingClientRect()
    if (r.width < 2 || r.height < 2 || !shown(e) || e.closest('[aria-hidden=true]')) continue
    const own = [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim())
    const picture = /^(svg|canvas|img|table|input|button)$/i.test(e.tagName)
    if (!own && !picture) continue
    const f = frame(e)
    // Nằm hẳn bên ngoài là menu trượt đang đóng.
    if (!f && r.right > W + 4 && r.left < W && getComputedStyle(e).position !== 'fixed') out.wide.push(name(e))
    if (/^(svg|canvas)$/i.test(e.tagName) && r.width > 120 && f && /hidden|clip/.test(getComputedStyle(f).overflowX)) {
      const b = f.getBoundingClientRect()
      if (r.right > b.right + 6 || r.left < b.left - 6) out.cut.push(name(f) + ` cắt mất ${Math.round(Math.max(r.right - b.right, b.left - r.left))}px của ${e.tagName.toLowerCase()}`)
    }
    if (e.tagName === 'svg' && r.width > 120 && getComputedStyle(e).overflow !== 'visible') {
      for (const t of e.querySelectorAll('text')) {
        const b = t.getBoundingClientRect()
        const lost = Math.max(b.right - r.right, r.left - b.left, b.bottom - r.bottom - 2, r.top - b.top - 2)
        if (b.width && shown(t) && lost > 3) { out.cut.push(`chữ "${t.textContent.trim().slice(0, 25)}" trong ${name(e).split(' "')[0]}`); break }
      }
    }
  }
  // Biểu đồ dạng cột nằm trong khung cuộn: ở màn hình máy tính phải thấy hết mà không cần cuộn. Bảng và dãy ảnh trượt thì được.
  if (W >= 1200) for (const e of document.querySelectorAll('body *')) {
    if (e.scrollWidth <= e.clientWidth + 8 || e.clientWidth < 250 || !/auto|scroll/.test(getComputedStyle(e).overflowX) || e.querySelector('table') || !shown(e)) continue
    const bars = [e, ...e.querySelectorAll('*')].some((x) => x.children.length >= 10 && !x.closest('svg'))
    if (bars || e.querySelector('svg,canvas') && !e.querySelector('img,p')) out.cut.push(`${name(e).split(' "')[0]} rộng ${e.scrollWidth}px trong khung ${e.clientWidth}px nên phải cuộn ngang mới xem hết; cho các cột tự co theo khung`)
  }
  return { over: out.over, wide: [...new Set(out.wide)].slice(0, 4), cut: [...new Set(out.cut)].slice(0, 4) }
}

/** Chạy trong trang: chữ khó đọc trên nền đặc. Nền ảnh, nền chuyển màu và nền trong suốt thì bỏ qua. */
function contrast() {
  const c = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  const rgb = (s) => { c.clearRect(0, 0, 1, 1); c.fillStyle = s; c.fillRect(0, 0, 1, 1); return [...c.getImageData(0, 0, 1, 1).data] }
  const light = (v) => { const [r, g, b] = v.map((x) => { x /= 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4 }); return 0.2126 * r + 0.7152 * g + 0.0722 * b }
  const bad = new Map()
  for (const e of document.querySelectorAll('body *')) {
    if (e.closest('svg,[aria-hidden=true],[disabled],option') || ![...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) continue
    const r = e.getBoundingClientRect(), s = getComputedStyle(e)
    if (r.width < 2 || r.height < 2 || s.visibility === 'hidden') continue
    let bg, skip = false
    for (let p = e; p && !bg; p = p.parentElement) {
      const g = getComputedStyle(p)
      if (+g.opacity < 1 || g.backgroundImage !== 'none' || /fixed|absolute|sticky/.test(g.position) && p !== e && rgb(g.backgroundColor)[3] < 255) { skip = true; break }
      const k = rgb(g.backgroundColor)
      if (k[3] === 255) bg = k
      else if (k[3] > 0) { skip = true; break }
    }
    const fg = rgb(s.color)
    if (skip || fg[3] < 255) continue
    const a = light(fg.slice(0, 3)), b = light((bg ?? [255, 255, 255]).slice(0, 3)), ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
    const size = parseFloat(s.fontSize), big = size >= 24 || size >= 18.66 && +s.fontWeight >= 700, least = big ? 3 : 4.5
    // 4,46 không phải là lỗi nhìn thấy được.
    if (ratio >= least - 0.1) continue
    const hex = (v) => '#' + v.slice(0, 3).map((x) => x.toString(16).padStart(2, '0')).join('')
    const key = `chữ ${hex(fg)} trên nền ${hex(bg ?? [255, 255, 255])}: ${ratio.toFixed(1)}:1, cần ${least}:1`
    if (!bad.has(key)) bad.set(key, `${key} (ví dụ "${e.innerText.trim().replace(/\s+/g, ' ').slice(0, 25)}")`)
  }
  return [...bad.values()]
}

const VN = 'àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ'

/** Chạy trong trang: với mỗi kiểu chữ có tiếng Việt, đặt một mẫu chữ thường và một mẫu đúng các chữ có dấu đang dùng. */
function samples(vn) {
  const all = new Set(vn + vn.toUpperCase()), kinds = new Map()
  for (const e of document.querySelectorAll('body *')) {
    if (e.closest('svg,script,style,option')) continue
    const text = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join('').normalize('NFC')
    const s = getComputedStyle(e), marks = [...(s.textTransform === 'uppercase' ? text.toUpperCase() : text)].filter((c) => all.has(c))
    if (!marks.length || !e.getBoundingClientRect().width) continue
    const key = [s.fontFamily, s.fontWeight, s.fontStyle].join('|')
    const k = kinds.get(key) ?? { s: [s.fontFamily, s.fontWeight, s.fontStyle], marks: new Set(), say: text.trim().slice(0, 30) }
    for (const c of marks) k.marks.add(c)
    kinds.set(key, k)
  }
  const box = document.createElement('div')
  box.id = 'pxh-mau'
  box.style.cssText = 'position:absolute;left:0;top:0;width:900px;font-size:20px;z-index:-1'
  const list = [...kinds.values()].slice(0, 20)
  for (const k of list) for (const t of ['aeiouhntcmg', [...k.marks].join('')]) {
    const i = document.createElement('div')
    i.textContent = t
    i.style.cssText = 'text-transform:none;letter-spacing:normal'
    ;[i.style.fontFamily, i.style.fontWeight, i.style.fontStyle] = k.s
    box.append(i)
  }
  document.body.append(box)
  return list.map((k) => ({ family: k.s[0], say: k.say }))
}

export async function checkPage({ send, on, js, url, dir, step }) {
  const errors = new Set(), call = (f, arg) => js(`(${f})(${JSON.stringify(arg) ?? ''})`)
  const problems = [], shots = []
  let quiet = 0, contrasts = []
  on['Network.requestWillBeSent'] = on['Network.loadingFinished'] = () => { quiet = Date.now() }
  on['Runtime.exceptionThrown'] = ({ exceptionDetails: e }) => errors.add((e.exception?.description ?? e.text).split('\n')[0])
  // Chuyển động làm phần tử mờ hoặc lệch đúng lúc đo.
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] })
  for (const [width, height] of SIZES) {
    step(`mở trang ở ${width}px`)
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false })
    quiet = Date.now()
    const nav = await send('Page.navigate', { url })
    if (nav.errorText) throw Error(`không mở được ${url}: ${nav.errorText}`)
    const end = Date.now() + 12000
    do await wait(150); while (Date.now() < end && (Date.now() - quiet < 900 || await js('document.readyState') !== 'complete'))
    await js('document.fonts.ready.then(() => 1)')
    await call(reveal)
    const at = `Ở ${width}px`
    if (!(await js(`document.body.innerText.trim().length > 20 || !!document.querySelector('canvas,svg,img')`))) { problems.push(`${at}: trang trống`); continue }
    const l = await call(layout, width)
    if (l.over > 1 || l.wide.length) problems.push(`${at}: ${l.over > 1 ? `trang tràn ngang ${l.over}px` : 'nội dung bị cắt ở mép phải'}${l.wide.length ? '; phần thò ra: ' + l.wide.join(', ') : ''}. Thường do cột lưới không co được: dùng \`minmax(0, 1fr)\` hoặc \`min-width: 0\`, và đặt bảng rộng trong khung \`overflow-x: auto\``)
    if (l.cut.length) problems.push(`${at}: hình bị cắt: ${l.cut.join('; ')}`)
    for (const c of await call(contrast)) if (!contrasts.includes(c)) contrasts.push(c)
    const full = Math.min(await js('document.documentElement.scrollHeight'), 6000)
    const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width, height: Math.max(full, height), scale: 1 } })
    writeFileSync(join(dir, `trang-${width}.png`), Buffer.from(data, 'base64'))
    shots.push(`trang-${width}.png`)
  }
  step('kiểm font')
  if (!(await js(`!!document.querySelector('meta[name=viewport]')`))) problems.push('thiếu `<meta name="viewport" content="width=device-width, initial-scale=1">`: trên điện thoại thật trang bị thu nhỏ')
  await send('DOM.enable')
  await send('CSS.enable')
  const kinds = await call(samples, VN)
  await js('document.fonts.ready.then(() => new Promise((r) => setTimeout(r, 700)))')
  const { root } = await send('DOM.getDocument', { depth: 0 })
  const { nodeIds } = await send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: '#pxh-mau > div' })
  const fonts = async (nodeId) => (await send('CSS.getPlatformFontsForNode', { nodeId })).fonts.map((f) => f.familyName)
  const missing = new Map()
  for (let i = 0; i < kinds.length; i++) {
    const base = await fonts(nodeIds[i * 2]), marks = await fonts(nodeIds[i * 2 + 1])
    const strange = marks.filter((f) => !base.includes(f))
    if (strange.length) missing.set(base.join('+'), `font "${base.join('+')}" thiếu dấu tiếng Việt, trình duyệt lấy "${strange.join('+')}" chắp vào (ví dụ "${kinds[i].say}"; khai báo ${kinds[i].family.slice(0, 60)}). Đổi sang font đủ dấu, ví dụ Be Vietnam Pro, Lora, Playfair Display, hoặc Cambria, Segoe UI có sẵn trong Windows`)
  }
  problems.push(...missing.values())
  if (contrasts.length) problems.push('chữ khó đọc: ' + contrasts.slice(0, 6).join('; ') + (contrasts.length > 6 ? `; và ${contrasts.length - 6} cặp màu nữa` : ''))
  problems.push(...[...errors].slice(0, 4).map((e) => 'lỗi JavaScript khi mở trang: ' + e))
  return { url, problems, shots }
}
