# PXH-HMC Android Rules

- Kiểm tra `AndroidManifest.xml`, `build.gradle` / `build.gradle.kts` và SDK target thực tế trước khi sửa.
- Ưu tiên dùng capability `android` (`android` CLI, `adb`, Compose Preview) nếu khả dụng; nếu không, nêu rõ giới hạn build/device.
