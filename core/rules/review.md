# PXH-HMC Independent Review Rules

- Kiểm tra đủ 5 khía cạnh: Correctness, Security, Performance, Maintainability, Regression.
- Ưu tiên reviewer độc lập / Agent khác nếu môi trường hỗ trợ; nếu chỉ có 1 Agent thì thực hiện Structured Self-Review và nêu rõ giới hạn.
- Phân loại findings theo severity (`Critical`, `High`, `Medium`, `Low`); chỉ kết luận pass khi `Critical`/`High` đã được xử lý hoặc giải trình rõ.
