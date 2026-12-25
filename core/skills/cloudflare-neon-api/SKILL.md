---
name: cloudflare-neon-api
description: >-
  Làm web full-stack trên Cloudflare Pages/Workers với Neon Postgres: API, đăng nhập, phiên, giới hạn thử sai, đặt chỗ không trùng, phân trang, tìm kiếm không dấu, upload thẳng, test và deploy. Dùng khi project có @neondatabase/serverless hoặc wrangler.
---

# Web full-stack trên Cloudflare + Neon

Project đã có cách làm riêng và đang chạy tốt thì giữ nguyên, chỉ lấy phần còn thiếu.

## 1. Một bộ xử lý API cho mọi môi trường

Viết API thành một hàm thuần `(Request, env) => Response`, rồi bọc mỏng cho từng nơi chạy. Dev, test và production dùng chung một mã.

```text
api/handler.js             logic; không biết đang chạy ở đâu
functions/api/[[route]].js export const onRequest = (c) => handleApi(c.request, c.env)
vite.config.js             plugin dưới đây, chỉ dùng khi dev
```

```js
// file: dev-api.js
/** Plugin Vite: phục vụ `prefix` bằng đúng bộ xử lý của production. */
export function devApi(prefix, handler, env = process.env) {
  return {
    name: 'dev-api',
    configureServer(server) {
      server.middlewares.use(prefix, async (req, res, next) => {
        try {
          const chunks = []
          for await (const c of req) chunks.push(c)
          const headers = new Headers()
          for (const [k, v] of Object.entries(req.headers)) if (v !== undefined) headers.set(k, Array.isArray(v) ? v.join(', ') : v)
          const body = ['GET', 'HEAD'].includes(req.method) || !chunks.length ? undefined : Buffer.concat(chunks)
          const out = await handler(new Request(`http://${req.headers.host}${req.originalUrl}`, { method: req.method, headers, body }), env)
          res.statusCode = out.status
          out.headers.forEach((v, k) => { if (k !== 'set-cookie') res.setHeader(k, v) })
          const cookies = out.headers.getSetCookie() // forEach với setHeader sẽ làm mất cookie khi có từ hai cái
          if (cookies.length) res.setHeader('set-cookie', cookies)
          res.end(Buffer.from(await out.arrayBuffer()))
        } catch (e) { next(e) }
      })
    },
  }
}
```

Biến bí mật nằm trong `.env.local` (không commit) và trong cấu hình Cloudflare. Biến `VITE_*` bị nhúng vào mã trình duyệt, nên không bao giờ đặt bí mật ở đó.

## 2. Luật cho mọi endpoint

- Kiểm tra tham số trước khi mở kết nối database. Giới hạn độ dài mọi trường, `limit` và kích thước body.
- Mọi chuỗi từ người dùng (body, query, cursor đã giải mã) qua `text()` dưới đây trước khi vào SQL. Postgres không nhận ký tự NUL: gửi `"a\u0000b"` là câu lệnh lỗi và API trả 500.
- Truy vấn luôn dùng tham số `$1`; tên bảng và cột chỉ lấy từ hằng số trong mã.
- Lọc theo người dùng **ngay trong câu SQL** (`WHERE id = $1 AND user_id = $2`). Của người khác thì trả 404, không trả 403, để không lộ là có tồn tại.
- Giá tiền, quyền, id người dùng tính ở server; không tin số do trình duyệt gửi.
- Lỗi trả mã ngắn cố định (`{ "error": "slot_taken" }`); chi tiết chỉ ghi vào log.
- Không để endpoint thử nghiệm (xóa hết dữ liệu, đăng nhập demo, nạp dữ liệu mẫu) mở trên production. Cần thì chặn bằng quyền admin **và** một biến môi trường không đặt ở production.
- Dữ liệu cá nhân, phiên: `cache-control: no-store`.

```js
// file: text.js
/** Trả lại chuỗi hợp lệ, hoặc null thì trả 400. So với `null`, vì chuỗi rỗng có thể hợp lệ khi `min` = 0. */
export const text = (v, max, min = 1) =>
  typeof v === 'string' && v.length >= min && v.length <= max && !v.includes('\0') ? v : null
```

## 3. Đăng nhập và phiên

- Tạo token 32 byte ngẫu nhiên; database chỉ lưu SHA-256 của token, kèm hạn dùng.
- Đặt phiên trong cookie `HttpOnly; Secure; SameSite=Strict`, giới hạn `Path` vào API. Không để token trong `localStorage`: một lỗi XSS là mất tài khoản.
- Request ghi dữ liệu phải có `Content-Type: application/json` và `Origin` cùng host.
- Tên đăng nhập không tồn tại vẫn phải chạy một lần so mật khẩu với hash giả, để thời gian trả lời không lộ tài khoản nào có thật.
- Đổi mật khẩu thì xóa mọi phiên khác của tài khoản đó.
- Muốn giao diện biết "đã đăng nhập": dùng thêm cookie báo hiệu không chứa bí mật, hoặc gọi API; không bỏ `HttpOnly`.

**Chi phí băm mật khẩu:** Workers từ chối PBKDF2 trên 100.000 vòng. Đo trên Worker thật (12/2026, 30 lượt): 100.000 vòng tốn trung vị 21 ms, cao nhất 49 ms CPU, vượt mức 10 ms mỗi request của gói miễn phí. Không giảm số vòng cho vừa. Chọn một: gói trả phí, dịch vụ đăng nhập có sẵn, hoặc băm bằng `pgcrypto` trong database (bcrypt chỉ dùng 72 byte đầu của mật khẩu). Đo lại trước khi chốt bảng `users`.

## 4. Giới hạn số lần thử

Một câu lệnh, đúng cả khi nhiều request tới cùng lúc. `$2` là độ dài cửa sổ tính bằng giây.

```sql
-- file: hit.sql
INSERT INTO rate_limits AS r (key, window_start, hits) VALUES ($1, now(), 1)
ON CONFLICT (key) DO UPDATE SET
  hits = CASE WHEN r.window_start < now() - make_interval(secs => $2) THEN 1 ELSE r.hits + 1 END,
  window_start = CASE WHEN r.window_start < now() - make_interval(secs => $2) THEN now() ELSE r.window_start END
RETURNING hits
```

**Tăng bộ đếm TRƯỚC khi so mật khẩu, rồi xét con số câu lệnh trả về.** Đọc bộ đếm, so mật khẩu, sai mới tăng là SAI dù câu SQL đúng: 60 lần đoán gửi cùng lúc đều đọc thấy 0 và đều lọt.

```js
// file: login-limit.js
/** `check` so mật khẩu, trả true khi đúng. Kết quả: 'ok' | 'wrong' (401) | 'limited' (429). */
export async function limitedLogin(db, ip, check) {
  const hit = async (key) => (await db.query(HIT_SQL, [key, 900])).rows[0].hits // HIT_SQL = hit.sql
  if ((await hit(`try:${ip}`)) > 30) return 'limited' // mọi lần thử, kể cả đúng
  const fails = [[`fail:${ip}`, 10], ['fail:all', 1000]] // giữ chỗ trước như một lần sai
  for (const [key, max] of fails) if ((await hit(key)) > max) return 'limited'
  if (!(await check())) return 'wrong'
  // Đúng thì trả lại lượt vừa giữ. Không xóa cả bộ đếm: kẻ dò sẽ xóa được bằng tài khoản của chính họ.
  for (const [key] of fails) await db.query('UPDATE rate_limits SET hits = hits - 1 WHERE key = $1 AND hits > 0', [key])
  return 'ok'
}
```

Ba bộ đếm: mọi lần thử theo IP (`CF-Connecting-IP`), lần sai theo IP, lần sai toàn hệ thống (chặn kẻ đổi IP liên tục; chỉnh số theo lượng người dùng thật). Chỉ khóa theo tên đăng nhập thì người khác khóa được tài khoản của nạn nhân. Đăng ký cũng phải giới hạn.

**Nhập mã (quà tặng, giảm giá, mời): chỉ tính lần sai.** Bộ đếm "mọi lần thử" ở trên chỉ dành cho đăng nhập; đem dùng cho nhập mã là chặn nhầm khách có nhiều mã thật. Vẫn giữ chỗ trước, mã có thật thì trả lại:

```js
// file: code-limit.js
/** `find` trả null khi mã không tồn tại. `key` theo người dùng, vd. `code:${userId}`. */
export async function limitedCode(db, key, find, max = 10) {
  if ((await db.query(HIT_SQL, [key, 900])).rows[0].hits > max) return { limited: true } // 429
  const found = await find()
  if (found) await db.query('UPDATE rate_limits SET hits = hits - 1 WHERE key = $1 AND hits > 0', [key])
  return { limited: false, found } // found = null: 404
}
```

Mã có thật nhưng hết hạn, hết lượt hay đã dùng không phải là dò mã: trả lại lượt như mã đúng. Mã xác thực (OTP) thì khác: mỗi mã chỉ cho sai vài lần rồi hủy mã.

## 5. Đặt chỗ, giữ hàng: không trùng

Để ràng buộc duy nhất của database quyết định; "SELECT xem còn trống rồi INSERT" sẽ trùng khi hai người bấm cùng lúc. Ghi đơn và các chỗ trong **một câu lệnh**: hỏng một chỗ là hủy hết, không cần mở transaction qua WebSocket.

```sql
-- file: book.sql
WITH b AS (INSERT INTO bookings (user_id) VALUES ($1) RETURNING id)
INSERT INTO booking_slots (court_id, day, slot, booking_id)
SELECT $2, $3::date, s, b.id FROM b, unnest($4::text[]) AS s
RETURNING booking_id
```

- `booking_slots` có `PRIMARY KEY (court_id, day, slot)`. Lỗi `23505` **và** `constraint = 'booking_slots_pkey'` mới là "đã có người đặt"; `23505` ở khóa khác là lỗi khác.
- Id đơn dùng `uuid`. Mã ngẫu nhiên vài chữ số sẽ trùng sau vài chục đơn và bị báo nhầm là hết chỗ.
- Server kiểm tra ngày không ở quá khứ và giờ nằm trong danh sách cho phép.
- Hủy đơn cũng một câu lệnh, để không còn cảnh đơn đã hủy mà chỗ vẫn bị giữ:

```sql
-- file: cancel.sql
WITH c AS (UPDATE bookings SET status = 'cancelled' WHERE id = $1 AND user_id = $2 AND status = 'confirmed' RETURNING id),
d AS (DELETE FROM booking_slots WHERE booking_id IN (SELECT id FROM c))
SELECT id FROM c
```

## 6. Danh sách và tìm kiếm

**Phân trang theo con trỏ**, không dùng `OFFSET` (chậm dần, và lặp mục khi có dữ liệu mới). Lấy thời gian dạng chữ của Postgres: `Date` của JavaScript làm mất phần micro giây nên sót dòng.

```sql
-- file: page.sql
SELECT id, created_at::text AS at FROM items
WHERE ($1::timestamptz IS NULL OR (created_at, id) < ($1::timestamptz, $2::int))
ORDER BY created_at DESC, id DESC LIMIT $3
```

**Tìm tiếng Việt không dấu** ("duong" ra "Đường"). `unaccent()` không `IMMUTABLE` nên phải bọc lại mới tạo được chỉ mục.

```sql
-- file: search.sql
CREATE EXTENSION IF NOT EXISTS unaccent;
CREATE OR REPLACE FUNCTION f_unaccent(text) RETURNS text LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$ SELECT public.unaccent('public.unaccent'::regdictionary, $1) $$;
CREATE INDEX IF NOT EXISTS items_search ON items USING GIN (to_tsvector('simple', f_unaccent(title)));
-- truy vấn: WHERE to_tsvector('simple', f_unaccent(title)) @@ to_tsquery('simple', $1)
```

```js
// file: to-query.js
/** Chữ người dùng gõ -> tsquery theo tiền tố; null khi không còn chữ nào (đừng truy vấn). */
export const toQuery = (raw) => raw.normalize('NFD').replace(/\p{M}/gu, '').replace(/[đĐ]/g, 'd').toLowerCase()
  .split(/[^\p{L}\p{N}]+/u).filter(Boolean).slice(0, 8).map((t) => `${t}:*`).join(' & ') || null
```

## 7. Upload file

- Trình duyệt gửi thẳng lên dịch vụ lưu file bằng chữ ký ngắn hạn do server cấp (khoảng 10 phút, chỉ khi đã đăng nhập). Khóa bí mật không rời server.
- Ghi database lỗi sau khi upload xong thì file bị mồ côi: xóa lại, hoặc báo mã file để dọn. Xóa bản ghi thì xóa cả file phụ (ảnh bìa, phụ đề).

## 8. Kiểm thử

1. **Hàm thuần** (kiểm tham số, con trỏ, tìm kiếm): test thường, chạy ở mọi nơi.
2. **Tích hợp với database**: chỉ chạy khi có `DATABASE_URL`, trên nhánh thử của Neon; tự tạo dữ liệu có tiền tố riêng và tự xóa, không dựa vào dữ liệu mẫu.
3. **E2E bằng Playwright**: giả lập API trong từng test, nên chạy được trong CI mà không cần bí mật. Kiểm cả 390 px và 1280 px, không cuộn ngang.

Bắt buộc có test cho: không đăng nhập (401), đọc/sửa/xóa của người khác (404), hai người đặt cùng chỗ (một 201, một 409), phiên hết hạn, vượt giới hạn thử khi gửi lần lượt **và khi gửi 60 lần sai cùng lúc** (`Promise.all`: số lần nhận 401 không được vượt giới hạn), nhập 30 mã đúng liên tiếp không bị chặn, chuỗi có `\u0000` trả 400 ở mọi endpoint nhận chuỗi.

## 9. Deploy

- App nằm ở đường dẫn con (`/shop/`): build với `--base=/shop/`; link và ảnh lấy từ `import.meta.env.BASE_URL`. Dùng hash routing thì không cần cấu hình rewrite, nhưng từng trang con sẽ không có ảnh chia sẻ và SEO riêng.
- `_routes.json`: loại file tĩnh (`/assets/*`) khỏi Functions, để không tốn lượt gọi.
- Sau khi build, quét thư mục phát hành: không có sourcemap, `debugger`, biến gỡ lỗi hay khóa bí mật.
- Push lên nhánh chính thường là deploy production ngay: phải được người dùng duyệt. Migration chạy trước và tương thích với bản đang chạy.
- Xong thì kiểm trên địa chỉ thật: trang, một API đọc, đăng nhập, console không lỗi.
