import { useQuery } from "@tanstack/react-query"

import { LabelInfo } from "@/components/info-hint"
import { Field } from "@/components/ui/field"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { useT } from "@/i18n"
import { api, type Page, type Person } from "@/lib/api"
import { auth } from "@/lib/auth"

/**
 * Guruhning mas'ul menejeri (faqat owner/admin tanlaydi; menejer yaratgan guruh — avtomatik o'ziniki).
 * Variantlar: o'zim + faol menejerlar. `current` — ro'yxatda bo'lmasa ham ko'rinadigan joriy mas'ul.
 */
export function ManagerSelect({
  value,
  onChange,
  current,
  id = "g-manager",
}: {
  value: string
  onChange: (v: string) => void
  current?: { id: string; name: string }
  id?: string
}) {
  const t = useT()
  const me = auth.getUser()
  const managers = useQuery({
    queryKey: ["persons", "manager", "active", "all"],
    queryFn: () =>
      api
        .get<Page<Person>>("/persons", { params: { role: "manager", status: "active", limit: 200 } })
        .then((r) => r.data.items),
  })
  const options = new Map<string, string>()
  if (me) options.set(me.id, t.groups.managerSelf(me.full_name))
  for (const m of managers.data ?? []) options.set(m.id, m.full_name)
  if (current && !options.has(current.id)) options.set(current.id, current.name)
  return (
    <Field>
      <LabelInfo htmlFor={id} help={t.help.groupManager}>
        {t.groups.manager}
      </LabelInfo>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue placeholder={t.groups.choose} />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {[...options].map(([oid, name]) => (
              <SelectItem key={oid} value={oid}>
                {name}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
    </Field>
  )
}
