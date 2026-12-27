import type { Dict } from "@/i18n"

export type ConfirmRequest = { tool: string; args: Record<string, unknown>; labels: Record<string, unknown> }
type Context = ConfirmRequest & { t: Dict; money: (amount: number) => string }

const text = (v: unknown) => String(v ?? "")

/** Tasdiqlash kartasi matni — vosita bo'yicha (backend `Tool::preview` qaytargan nomlar bilan).
 *  Yangi yozuvchi vosita qo'shilsa, shu yerga bitta qator qo'shiladi. */
const MESSAGES: Record<string, (c: Context) => string> = {
  record_payment: ({ t, money, args, labels }) =>
    t.agent.confirm.pay(text(labels.student), money(Number(args.amount ?? 0)), t.agent.methods[text(args.method)] ?? text(args.method)),
  enroll_students: ({ t, labels }) =>
    t.agent.confirm.enroll(((labels.students as string[] | undefined) ?? []).join(", "), text(labels.group)),
  update_lead: ({ t, labels }) =>
    t.agent.confirm.updateLead(text(labels.lead), [t.agent.leadStatus[text(labels.status)], labels.note].filter(Boolean).join(" · ")),
  convert_lead: ({ t, labels }) => t.agent.confirm.convertLead(text(labels.lead)),
  send_debt_reminders: ({ t, labels }) =>
    t.agent.confirm.remind(Number(labels.students ?? 0), Number(labels.messages ?? 0), text(labels.sample)),
  send_case_message: ({ t, labels }) => t.agent.confirm.sendCase(text(labels.student), text(labels.parent), text(labels.text)),
}

export function confirmMessage(request: ConfirmRequest, t: Dict, money: Context["money"]): string {
  return MESSAGES[request.tool]?.({ ...request, t, money }) ?? t.agent.confirm.generic
}
