import { useEffect, useState } from "react"
import { Copy, Minus, Square, X } from "lucide-react"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { Button } from "@/components/ui/button"

const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

export function TitleBar() {
  const [maximized, setMaximized] = useState(false)

  useEffect(() => {
    if (!inTauri) return
    const appWindow = getCurrentWindow()
    let unlisten: (() => void) | undefined
    let cancelled = false

    const sync = () => {
      appWindow
        .isMaximized()
        .then((value) => {
          if (!cancelled) setMaximized(value)
        })
        .catch(() => {})
    }
    void sync()
    appWindow
      .onResized(() => void sync())
      .then((fn) => {
        if (cancelled) fn()
        else unlisten = fn
      })
      .catch(() => {})

    return () => {
      cancelled = true
      unlisten?.()
    }
  }, [])

  function toggleMaximize() {
    if (!inTauri) return
    void getCurrentWindow().toggleMaximize()
  }

  return (
    <div
      data-tauri-drag-region
      className="flex h-10 shrink-0 items-center gap-2 border-b bg-background px-2 select-none"
    >
      <img
        data-tauri-drag-region
        src="/icon.png"
        alt=""
        draggable={false}
        className="size-5 rounded"
      />
      <span
        data-tauri-drag-region
        className="text-xs font-medium text-muted-foreground"
      >
        微软邮箱群发器
      </span>

      <div className="ml-auto flex items-center gap-0.5">
        {inTauri ? (
          <>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="最小化"
              onClick={() => void getCurrentWindow().minimize()}
            >
              <Minus />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={maximized ? "还原窗口" : "最大化"}
              onClick={toggleMaximize}
            >
              {maximized ? (
                <Copy className="size-3.5" />
              ) : (
                <Square className="size-3.5" />
              )}
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="关闭到托盘"
              className="hover:bg-destructive/10 hover:text-destructive"
              onClick={() => void getCurrentWindow().close()}
            >
              <X />
            </Button>
          </>
        ) : (
          <span className="px-2 text-[10px] text-muted-foreground">
            浏览器预览
          </span>
        )}
      </div>
    </div>
  )
}
