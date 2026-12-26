import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { PencilIcon, PlusIcon, SettingsIcon, Trash2Icon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import { LabelInfo } from "@/components/info-hint"
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle } from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Textarea } from "@/components/ui/textarea"
import { useT } from "@/i18n"
import { api, errorMessage, type AgentInfo, type AgentInput, type ApiKey } from "@/lib/api"

/** Backend `ALL_TOOLS` bilan bir xil tartibda */
export const AGENT_TOOLS = ["get_dashboard", "find_students", "list_groups", "list_debtors", "get_student_billing", "list_leads", "get_attendance_summary", "get_student_attendance", "enroll_students", "record_payment"] as const
const WRITE_TOOLS = ["enroll_students", "record_payment"]
const DEFAULT_KEY = "__default"

type Draft = AgentInput & { id?: string }
const EMPTY: Draft = { name: "", instructions: "", api_key_id: null, tools: ["get_dashboard", "find_students", "list_groups"] }

/** Agentlarni yaratish, tahrirlash va o'chirish oynasi */
export function AgentsManager({ agents, onCreated }: { agents: AgentInfo[]; onCreated?: (id: string) => void }) {
  const t = useT()
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [draft, setDraft] = useState<Draft | null>(null)
  const [removing, setRemoving] = useState<AgentInfo | null>(null)
  const keys = useQuery({ queryKey: ["api-keys"], queryFn: () => api.get<ApiKey[]>("/api-keys").then((r) => r.data), enabled: open })

  const refresh = () => qc.invalidateQueries({ queryKey: ["agents"] })
  const save = useMutation({
    mutationFn: (d: Draft) => {
      const { id, ...body } = d
      return id ? api.patch<AgentInfo>(`/agents/${id}`, body).then((r) => r.data) : api.post<AgentInfo>("/agents", body).then((r) => r.data)
    },
    onSuccess: (a, d) => {
      void refresh()
      setDraft(null)
      toast.success(t.agent.manage.saved)
      if (!d.id) onCreated?.(a.id)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })
  const remove = useMutation({
    mutationFn: (id: string) => api.delete(`/agents/${id}`),
    onSuccess: () => {
      void refresh()
      void qc.invalidateQueries({ queryKey: ["agent-notifications"] })
      setRemoving(null)
    },
    onError: (e) => toast.error(errorMessage(e)),
  })

  const toggleTool = (tool: string, on: boolean) =>
    setDraft((d) => d && { ...d, tools: on ? [...d.tools, tool] : d.tools.filter((x) => x !== tool) })

  return (
    <>
      <Dialog open={open} onOpenChange={(o) => { setOpen(o); if (!o) setDraft(null) }}>
        <DialogTrigger asChild>
          <Button type="button" variant="outline" size="sm">
            <SettingsIcon data-icon="inline-start" />
            {t.agent.manage.open}
          </Button>
        </DialogTrigger>
        <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-xl">
          <DialogHeader>
            <DialogTitle>{draft ? (draft.id ? t.agent.manage.edit : t.agent.manage.create) : t.agent.manage.title}</DialogTitle>
            <DialogDescription>{t.agent.manage.desc}</DialogDescription>
          </DialogHeader>

          {draft ? (
            <form
              onSubmit={(e) => {
                e.preventDefault()
                save.mutate({ ...draft, name: draft.name.trim() })
              }}
            >
              <FieldGroup>
                <Field>
                  <LabelInfo htmlFor="agent-name" help={t.help.agentName}>{t.agent.manage.name}</LabelInfo>
                  <Input id="agent-name" value={draft.name} maxLength={40} required onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
                </Field>
                <Field>
                  <LabelInfo htmlFor="agent-instr" help={t.help.agentInstructions}>{t.agent.manage.instructions}</LabelInfo>
                  <Textarea id="agent-instr" rows={4} maxLength={2000} value={draft.instructions} placeholder={t.agent.manage.instructionsHint} onChange={(e) => setDraft({ ...draft, instructions: e.target.value })} />
                </Field>
                <Field>
                  <LabelInfo htmlFor="agent-key" help={t.help.agentKey}>{t.agent.manage.key}</LabelInfo>
                  <Select value={draft.api_key_id ?? DEFAULT_KEY} onValueChange={(v) => setDraft({ ...draft, api_key_id: v === DEFAULT_KEY ? null : v })}>
                    <SelectTrigger id="agent-key"><SelectValue /></SelectTrigger>
                    <SelectContent>
                      <SelectGroup>
                        <SelectItem value={DEFAULT_KEY}>{t.agent.manage.keyDefault}</SelectItem>
                        {keys.data?.map((k) => (
                          <SelectItem key={k.id} value={k.id}>{`${k.label} · ${k.provider}${k.model ? ` · ${k.model}` : ""}`}</SelectItem>
                        ))}
                      </SelectGroup>
                    </SelectContent>
                  </Select>
                </Field>
                <Field>
                  <LabelInfo help={t.help.agentTools}>{t.agent.manage.tools}</LabelInfo>
                  <div className="flex flex-col rounded-lg border">
                    {AGENT_TOOLS.map((tool) => (
                      <Field key={tool} orientation="horizontal" className="border-b px-3 py-2 last:border-0">
                        <Checkbox id={`tool-${tool}`} checked={draft.tools.includes(tool)} onCheckedChange={(c) => toggleTool(tool, c === true)} />
                        <FieldLabel htmlFor={`tool-${tool}`} className="font-normal">
                          {t.agent.tools[tool]}
                          {WRITE_TOOLS.includes(tool) && <Badge variant="secondary">{t.agent.manage.needsConfirm}</Badge>}
                        </FieldLabel>
                      </Field>
                    ))}
                  </div>
                </Field>
              </FieldGroup>
              <DialogFooter className="mt-4">
                <Button type="button" variant="outline" onClick={() => setDraft(null)}>{t.common.cancel}</Button>
                <Button type="submit" disabled={!draft.name.trim() || save.isPending}>{t.common.save}</Button>
              </DialogFooter>
            </form>
          ) : (
            <div className="flex flex-col gap-3">
              <ul className="flex flex-col rounded-lg border">
                {agents.map((a) => (
                  <li key={a.id} className="flex items-center gap-2 border-b px-3 py-2 last:border-0">
                    <div className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-sm font-medium">{a.name}</span>
                      <span className="truncate text-xs text-muted-foreground">
                        {a.ready ? (a.key_label ?? "") : a.unsupported ? t.agent.unsupportedShort : t.agent.notReadyShort}
                        {" · "}
                        {t.agent.manage.toolCount(a.tools.length)}
                      </span>
                    </div>
                    <Button type="button" variant="ghost" size="icon" aria-label={t.common.edit} onClick={() => setDraft({ id: a.id, name: a.name, instructions: a.instructions, api_key_id: a.api_key_id, tools: a.tools })}>
                      <PencilIcon />
                    </Button>
                    <Button type="button" variant="ghost" size="icon" aria-label={t.common.delete} onClick={() => setRemoving(a)}>
                      <Trash2Icon />
                    </Button>
                  </li>
                ))}
              </ul>
              <Button type="button" className="w-fit" onClick={() => setDraft(EMPTY)}>
                <PlusIcon data-icon="inline-start" />
                {t.agent.manage.create}
              </Button>
            </div>
          )}
        </DialogContent>
      </Dialog>

      <AlertDialog open={!!removing} onOpenChange={(o) => !o && setRemoving(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.agent.manage.removeTitle(removing?.name ?? "")}</AlertDialogTitle>
            <AlertDialogDescription>{t.agent.manage.removeDesc}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={() => removing && remove.mutate(removing.id)}>{t.common.delete}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
