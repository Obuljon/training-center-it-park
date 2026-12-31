import { useQueryClient } from "@tanstack/react-query"
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react"

import { api } from "@/lib/api"

/** Serverdan keladigan hodisalar (backend `modules/agent.rs` sarlavhasiga qarang). Har birida `conversation` va `agent` bor. */
export type AgentEvent = { conversation?: string | null; agent?: string | null } & (
  | { type: "sync"; runs: { conversation: string; agent: string; pending: AgentEvent | null }[] }
  | { type: "conversation"; id: string }
  | { type: "assistant"; text: string }
  | { type: "tool"; id: string; name: string; args: Record<string, unknown> }
  | { type: "tool_result"; id: string; name: string; ok: boolean; result: string }
  | { type: "ask"; id: string; question: string; choices: string[] }
  | { type: "confirm"; id: string; tool: string; args: Record<string, unknown>; labels: Record<string, unknown> }
  | { type: "credentials"; login: string; password: string }
  | { type: "done"; cancelled?: boolean }
  | { type: "error"; code: string; detail?: string | null }
  | { type: "notification"; id: number; kind: string; text: string }
)

export type Conn = "connecting" | "open" | "closed"
type Listener = (ev: AgentEvent) => void

type Link = {
  conn: Conn
  send: (obj: Record<string, unknown>) => void
  subscribe: (l: Listener) => () => void
}

const Ctx = createContext<Link>({ conn: "closed", send: () => {}, subscribe: () => () => {} })
export const useAgentLink = () => useContext(Ctx)

function wsUrl(ticket: string) {
  const u = new URL(api.defaults.baseURL ?? "/api", window.location.href)
  u.protocol = u.protocol === "https:" ? "wss:" : "ws:"
  u.pathname = `${u.pathname.replace(/\/$/, "")}/agent/ws`
  u.search = new URLSearchParams({ ticket }).toString()
  return u.toString()
}

/**
 * Butun panel uchun bitta WebSocket (owner va admin): agentlar fonda ishlaydi, shuning uchun ulanish sahifaga emas, layout'ga bog'liq.
 * Uzilsa o'zi qayta ulanadi (1 s dan 15 s gacha kutib). Hodisalar qo'ng'iroqcha va chat sahifasiga tarqatiladi.
 */
export function AgentLinkProvider({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  const qc = useQueryClient()
  const [conn, setConn] = useState<Conn>("closed")
  const wsRef = useRef<WebSocket | null>(null)
  const listeners = useRef(new Set<Listener>())

  useEffect(() => {
    if (!enabled) return
    let alive = true
    let attempt = 0
    let timer: ReturnType<typeof setTimeout> | undefined

    const connect = async () => {
      setConn("connecting")
      try {
        const { ticket } = await api.post<{ ticket: string }>("/agent/ticket").then((r) => r.data)
        if (!alive) return
        const ws = new WebSocket(wsUrl(ticket))
        wsRef.current = ws
        ws.onmessage = (m) => {
          let ev: AgentEvent
          try {
            ev = JSON.parse(m.data as string) as AgentEvent
          } catch {
            return
          }
          if (ev.type === "sync") {
            attempt = 0
            setConn("open")
            void qc.invalidateQueries({ queryKey: ["agent-notifications"] })
          }
          if (ev.type === "notification") void qc.invalidateQueries({ queryKey: ["agent-notifications"] })
          listeners.current.forEach((l) => l(ev))
        }
        ws.onclose = () => {
          if (wsRef.current === ws) wsRef.current = null
          retry()
        }
      } catch {
        retry()
      }
    }
    const retry = () => {
      if (!alive) return
      setConn("closed")
      timer = setTimeout(() => void connect(), Math.min(15000, 1000 * 2 ** attempt++))
    }

    void connect()
    return () => {
      alive = false
      clearTimeout(timer)
      wsRef.current?.close()
      wsRef.current = null
      setConn("closed")
    }
  }, [enabled, qc])

  const send = useCallback((obj: Record<string, unknown>) => wsRef.current?.send(JSON.stringify(obj)), [])
  const subscribe = useCallback((l: Listener) => {
    listeners.current.add(l)
    return () => {
      listeners.current.delete(l)
    }
  }, [])
  const value = useMemo(() => ({ conn, send, subscribe }), [conn, send, subscribe])
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>
}
