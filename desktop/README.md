# Image Intelligence Desktop

Frontend Vue/TypeScript và backend Tauri 2 dùng engine Rust tại root repository.

Chuẩn bị môi trường và ba model theo [README gốc](../README.md). Trong PowerShell, từ `desktop/`:

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

Tauri chạy Vite ở cổng 1420; `npm.cmd run dev` chỉ chạy frontend, không có backend native.

- [Hướng dẫn Desktop](../docs/guides/DESKTOP.md).
- [Library và storage](../docs/storage/LIBRARY.md), [face cache](../docs/storage/FACE_CACHE.md).
- [Testing và native smoke với data root riêng](../docs/development/TESTING.md).
- [Implementation status](../docs/development/IMPLEMENTATION_STATUS.md), [giới hạn packaging](../docs/architecture/PROJECT_FLOW.md#tài-nguyên-và-packaging).

Không coi frontend/backend build thành công là bằng chứng bộ cài kèm model chạy được trên máy sạch.
