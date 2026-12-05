# mail-sending 前端

React 19 + TypeScript + Vite 8 + Tailwind CSS v4 + shadcn/ui。

```powershell
npm install
npm run dev     # http://localhost:1420，/api 代理到 127.0.0.1:17321
npm run build   # 产出 dist/，由 Tauri 作为 frontendDist 嵌入
```

- 控件统一使用 `src/components/ui/` 里的 shadcn 组件，不写原生控件。
- API 客户端在 `src/lib/api.ts`；开发期走 Vite 代理，生产期直连 `http://127.0.0.1:17321`。
- 后端 API 由仓库根目录的 `src-tauri` 提供，运行 `cargo run` 或 `MAILER_NO_WINDOW=1 cargo run`。
