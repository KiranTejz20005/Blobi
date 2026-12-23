/**
 * `window.bridge` for the Tauri build.
 *
 * Electron's preload (main/preload.ts) already provides `window.bridge`; under Tauri nothing does,
 * so this installs the same four functions on top of Tauri's invoke/listen. Channel names and
 * payloads are identical to the Electron IPC, so no component changes.
 *   send(channel, value)     -> fire and forget
 *   invoke(channel, ...args) -> Promise of the handler's result
 *   on(channel, cb)          -> unsubscribe function (events arrive as an args array)
 *   pathOf(file)             -> real path of a dropped file
 */

type Tauri = { invoke: (cmd: string, args?: unknown) => Promise<unknown> }

const droppedPaths = new WeakMap<File, string>()

export function installBridge() {
  if (typeof window === 'undefined' || (window as any).bridge) return
  if (!('__TAURI_INTERNALS__' in window)) return

  const api = import('@tauri-apps/api/core')
  const events = import('@tauri-apps/api/event')
  const invokeRaw: Tauri['invoke'] = (cmd, args) => api.then((m) => m.invoke(cmd, args as never))

  const bridge = {
    send(channel: string, value?: unknown) {
      void invokeRaw('ipc_send', { channel, args: value === undefined ? [] : [value] }).catch(() => {})
    },
    invoke<T>(channel: string, ...args: unknown[]): Promise<T> {
      return invokeRaw('ipc', { channel, args }) as Promise<T>
    },
    on<T>(channel: string, callback: (...args: T[]) => void) {
      let off: (() => void) | null = null
      let cancelled = false
      void events.then((m) =>
        m.listen<T[]>(channel, (e) => callback(...(Array.isArray(e.payload) ? e.payload : [e.payload as T]))).then((un) => {
          if (cancelled) un()
          else off = un
        }),
      )
      return () => {
        cancelled = true
        off?.()
      }
    },
    pathOf(file: File) {
      return droppedPaths.get(file) ?? ''
    },
  }
  ;(window as any).bridge = bridge

  // Tauri swallows HTML5 file drops on Windows and reports real paths instead. Re-create the drop
  // for the page (a File per path, remembered for pathOf) so existing onDrop handlers keep working.
  void Promise.all([import('@tauri-apps/api/webview'), events]).then(([wv]) => {
    const at = (pos: { x: number; y: number }) => {
      const r = window.devicePixelRatio || 1
      const x = pos.x / r
      const y = pos.y / r
      return { x, y, el: document.elementFromPoint(x, y) ?? document.body }
    }
    const fire = (type: string, p: { x: number; y: number }, files: File[]) => {
      const { x, y, el } = at(p)
      const dt = new DataTransfer()
      files.forEach((f) => dt.items.add(f))
      el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, dataTransfer: dt }))
    }
    void wv.getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload
      if (p.type === 'leave') return fire('dragleave', { x: -1, y: -1 }, [])
      const files = ('paths' in p ? p.paths : []).map((path) => {
        const f = new File([], path.split(/[\/]/).pop() || path)
        droppedPaths.set(f, path)
        return f
      })
      fire(p.type === 'enter' ? 'dragenter' : p.type === 'over' ? 'dragover' : 'drop', p.position, files)
    })
  })
}
