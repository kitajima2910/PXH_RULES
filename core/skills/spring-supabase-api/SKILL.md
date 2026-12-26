---
name: spring-supabase-api
description: >-
  Làm REST API Spring Boot dùng Supabase Auth (JWT) và Supabase Postgres: phân tầng, bảo mật, CORS, Flyway, RLS, test và deploy Docker gói miễn phí. Dùng khi project có spring-boot trong pom.xml hoặc build.gradle.
---

# REST API Spring Boot + Supabase

Đây là mẫu cho API có người dùng đăng nhập. Project không dùng Supabase thì vẫn áp dụng mục 1, 3, 5, 6.

## 1. Phân tầng

`Controller → Service → Repository`. Controller chỉ nhận và trả; luật nằm ở Service; không trả entity ra ngoài, luôn qua DTO (record).

| Việc | Trả về |
|---|---|
| Tạo | 201 kèm header `Location` |
| Xóa | 204 |
| Dữ liệu sai | 400, `ProblemDetail` |
| Thiếu hoặc sai token | 401, cũng `ProblemDetail` |
| Không có, hoặc của người khác | 404 (không 403, để không lộ là có tồn tại) |

- Mọi truy vấn lọc theo `user_id` lấy từ `sub` của token, không nhận từ body hay URL.
- `PATCH`: phân biệt "không gửi" với "gửi null để xóa giá trị". Dùng cờ rõ ràng (`clearDueDate`) hoặc `JsonNode`; nếu không, người dùng không bao giờ bỏ được hạn.
- `sort` chỉ nhận tên cột trong danh sách cho phép; tên lạ trả 400, không để thành lỗi 500.
- Tìm bằng `LIKE`: escape `\`, `%` và `_` trong chữ người dùng gõ.
- Trả danh sách kèm phần con: lấy con bằng một truy vấn `IN (...)` cho cả trang, tránh N+1. Đặt `spring.jpa.open-in-view=false` để lộ lỗi này sớm.
- Giới hạn số bản ghi mỗi người dùng và `max-page-size`.
- Mọi chuỗi từ người dùng (body, query) qua `Text.of()` trước khi vào SQL. Postgres không nhận ký tự NUL: gửi `"a\u0000b"` là câu lệnh lỗi và API trả 500; `@NotBlank` và `@Size` không chặn được. `@ControllerAdvice` đổi `IllegalArgumentException` này thành 400.

```java
// file: Text.java
public final class Text {
    private Text() {}

    /** Trả lại chuỗi hợp lệ, không thì ném lỗi để trả 400. */
    public static String of(String v, int min, int max) {
        if (v == null || v.length() < min || v.length() > max || v.indexOf('\0') >= 0)
            throw new IllegalArgumentException("invalid_text");
        return v;
    }
}
```

**Giới hạn số lần thử** (nhập mã quà, mã mời; đăng nhập đã có Supabase Auth lo): dùng câu `hit.sql` trong skill `cloudflare-neon-api`, cũng là Postgres.

- Tăng bộ đếm TRƯỚC khi tìm mã, rồi xét con số câu lệnh trả về. Đọc trước, sai mới tăng thì nhiều request gửi cùng lúc đều lọt.
- Chỉ tính lần sai: mã có thật thì trừ lại lượt vừa tăng, nếu không khách nhập nhiều mã đúng sẽ bị chặn nhầm.
- Tăng bộ đếm trong giao dịch riêng, xong mới mở `@Transactional` của việc chính. Để chung thì lúc ném lỗi "mã sai", rollback xóa luôn lần đếm và giới hạn không bao giờ tới.

## 2. Kiểm tra token Supabase

Resource Server mặc định chỉ nhận RS256, còn khóa mới của Supabase là ES256: thiếu cấu hình này thì mọi token đều bị 401. Kiểm chữ ký thôi chưa đủ, phải kiểm cả issuer và audience.

```java
// file: SupabaseJwt.java
import java.util.List;
import org.springframework.security.oauth2.core.DelegatingOAuth2TokenValidator;
import org.springframework.security.oauth2.core.OAuth2TokenValidator;
import org.springframework.security.oauth2.jose.jws.SignatureAlgorithm;
import org.springframework.security.oauth2.jwt.Jwt;
import org.springframework.security.oauth2.jwt.JwtClaimValidator;
import org.springframework.security.oauth2.jwt.JwtDecoder;
import org.springframework.security.oauth2.jwt.JwtValidators;
import org.springframework.security.oauth2.jwt.NimbusJwtDecoder;

public final class SupabaseJwt {
    private SupabaseJwt() {}

    /** issuer: https://<ref>.supabase.co/auth/v1 ; jwksUri: issuer + "/.well-known/jwks.json" */
    public static JwtDecoder decoder(String jwksUri, String issuer) {
        NimbusJwtDecoder d = NimbusJwtDecoder.withJwkSetUri(jwksUri)
                .jwsAlgorithm(SignatureAlgorithm.ES256)
                .jwsAlgorithm(SignatureAlgorithm.RS256)
                .build();
        d.setJwtValidator(validator(issuer));
        return d;
    }

    public static OAuth2TokenValidator<Jwt> validator(String issuer) {
        return new DelegatingOAuth2TokenValidator<>(
                JwtValidators.createDefaultWithIssuer(issuer),
                new JwtClaimValidator<List<String>>("aud", aud -> aud != null && aud.contains("authenticated")));
    }
}
```

Khai báo `decoder(...)` thành `@Bean JwtDecoder`. API không trạng thái dùng Bearer token: `SessionCreationPolicy.STATELESS`, tắt CSRF, chỉ mở `/actuator/health`. Lỗi 401/403 do Security trả không đi qua `@ControllerAdvice`, nên phải tự đặt `authenticationEntryPoint` và `accessDeniedHandler` để ra cùng định dạng.

CORS: chỉ origin của frontend, lấy từ biến môi trường, không có dấu `/` cuối và không có đường dẫn. Thêm `Location` vào exposed headers.

## 3. Cấu hình không tự rơi về giá trị giả

Profile `prod` khai báo `${BIEN}` **không có** giá trị mặc định: thiếu biến thì ứng dụng dừng ngay lúc khởi động. Có mặc định thì nó âm thầm chạy với database trong bộ nhớ và mất dữ liệu người dùng.

## 4. Supabase Postgres

- Kết nối trực tiếp chỉ có IPv6; host không hỗ trợ thì dùng **Session pooler** (cổng 5432). Transaction pooler (6543) làm hỏng prepared statement của JDBC. Đặt Hikari `maximum-pool-size` khoảng 5.
- Flyway quản lý cấu trúc bảng, Hibernate chỉ `validate`. Bảng đã được tạo tay trước đó: `baseline-on-migrate=true` với đúng `baseline-version`.
- Lưu thời gian UTC (`Instant`); "hôm nay" theo giờ người dùng thì để client gửi ngày lên.
- Bật RLS cho **mọi** bảng trong `public`, kể cả `flyway_schema_history`: khóa công khai của Supabase đọc được thẳng bảng nào chưa bật, dù API Java có kiểm quyền kỹ đến đâu.

```sql
-- file: rls.sql
ALTER TABLE public.todos ENABLE ROW LEVEL SECURITY;
CREATE POLICY todos_owner ON public.todos FOR ALL TO authenticated
  USING (user_id = (SELECT auth.uid())) WITH CHECK (user_id = (SELECT auth.uid()));
ALTER TABLE public.todos ADD CONSTRAINT todos_user_fk
  FOREIGN KEY (user_id) REFERENCES auth.users (id) ON DELETE CASCADE;
ALTER TABLE public.flyway_schema_history ENABLE ROW LEVEL SECURITY;
```

`(SELECT auth.uid())` chạy một lần cho cả truy vấn, không phải một lần mỗi dòng. Sau mỗi migration thêm bảng, xem lại mục Advisors của Supabase.

## 5. Kiểm thử

- MockMvc + H2: 401 khi thiếu token; CRUD; người B đọc/sửa/xóa của người A đều 404; dữ liệu sai 400, gồm chuỗi có `\u0000`; nhập 30 mã đúng liên tiếp không bị chặn; CORS; `sort` lạ. H2 không giống hẳn Postgres: SQL riêng của Postgres phải thử trên database thật.
- Test riêng bộ kiểm token: sai issuer, sai audience, hết hạn.
- Một script E2E chạy luồng thật (đăng ký hai người → token → API → Postgres), dùng email của chính bạn dạng `ten+e2e-a@...` và in ra tài khoản cần xóa.

## 6. Deploy container gói miễn phí

- Dockerfile hai tầng, chạy bằng user thường. JDK trong Dockerfile khớp `java.version`. Repo làm trên Windows: đặt `mvnw text eol=lf` trong `.gitattributes`, nếu không build Linux báo không tìm thấy `mvnw`.
- Máy 512 MB: `-XX:MaxRAMPercentage=65 -XX:+UseSerialGC`; nghe ở cổng `${PORT:8080}`.
- Dịch vụ miễn phí thường ngủ khi rảnh, request đầu mất 30–60 giây: giao diện phải có trạng thái chờ và nút thử lại. Kiểm tra hạn mức hiện tại trước khi chọn.
- Thứ tự: backend → lấy URL → frontend → quay lại đặt CORS và Redirect URLs của Supabase.
- Trước khi có người dùng thật: bật xác nhận email và SMTP riêng (SMTP mặc định chỉ gửi được vài thư mỗi giờ), bật chặn mật khẩu đã lộ.
