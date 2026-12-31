import { useQuery } from "@tanstack/react-query"
import { SparklesIcon } from "lucide-react"
import { useState } from "react"

import { InfoHint } from "@/components/info-hint"
import { EmptyState, TableSkeleton } from "@/components/page"
import { Badge } from "@/components/ui/badge"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { useT } from "@/i18n"
import { api, type ChatInterests } from "@/lib/api"

const DAYS = ["7", "30", "90"] as const

/** Chatbot (agent) suhbat davomida aniqlagan qiziqishlar: qaysi kurs va yo'nalishlarga talab ko'p */
export function ChatInterestsTab() {
  const t = useT()
  const c = t.chatbot.interests
  const [days, setDays] = useState<string>("30")
  const { data, isLoading } = useQuery({
    queryKey: ["chat-interests", days],
    queryFn: () => api.get<ChatInterests>("/chat/interests", { params: { days } }).then((r) => r.data),
  })
  if (isLoading || !data) return <TableSkeleton rows={5} />

  const share = data.sessions > 0 ? Math.round((data.sessions_with_interest * 100) / data.sessions) : 0
  const maxCourse = Math.max(1, ...data.courses.map((x) => x.sessions))
  const maxTopic = Math.max(1, ...data.topics.map((x) => x.sessions))

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <ToggleGroup type="single" variant="outline" size="sm" value={days} onValueChange={(v) => v && setDays(v)} aria-label={c.period}>
          {DAYS.map((d) => (
            <ToggleGroupItem key={d} value={d}>
              {c.days(Number(d))}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <span className="text-sm text-muted-foreground">{c.coverage(data.sessions_with_interest, data.sessions, share)}</span>
        <InfoHint help={t.help.chatInterests} side="left" />
      </div>

      {data.sessions_with_interest === 0 ? (
        <EmptyState icon={<SparklesIcon />} title={c.emptyTitle} description={c.emptyDesc} />
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          <Card className="pb-0">
            <CardHeader>
              <CardTitle>{c.coursesTitle}</CardTitle>
              <CardDescription>{c.coursesDesc}</CardDescription>
            </CardHeader>
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{c.course}</TableHead>
                    <TableHead className="text-right">{c.visitors}</TableHead>
                    <TableHead className="text-right">{c.strong}</TableHead>
                    <TableHead className="text-right">{c.leads}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {data.courses.map((x) => (
                    <TableRow key={x.course_id}>
                      <TableCell>
                        <div className="flex flex-col gap-1">
                          <span className="font-medium">{x.name}</span>
                          <Bar value={x.sessions} max={maxCourse} />
                        </div>
                      </TableCell>
                      <TableCell className="text-right tabular-nums">{x.sessions}</TableCell>
                      <TableCell className="text-right tabular-nums">{x.strong}</TableCell>
                      <TableCell className="text-right tabular-nums">{x.leads}</TableCell>
                    </TableRow>
                  ))}
                  {data.courses.length === 0 && (
                    <TableRow>
                      <TableCell colSpan={4} className="text-center text-muted-foreground">
                        {c.noCourses}
                      </TableCell>
                    </TableRow>
                  )}
                </TableBody>
              </Table>
            </CardContent>
          </Card>

          <Card className="pb-0">
            <CardHeader>
              <CardTitle>{c.topicsTitle}</CardTitle>
              <CardDescription>{c.topicsDesc}</CardDescription>
              <CardAction>
                <InfoHint help={t.help.chatTopics} side="left" />
              </CardAction>
            </CardHeader>
            <CardContent className="px-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{c.topic}</TableHead>
                    <TableHead className="text-right">{c.visitors}</TableHead>
                    <TableHead className="text-right">{c.strong}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {data.topics.map((x) => (
                    <TableRow key={x.topic}>
                      <TableCell>
                        <div className="flex flex-col gap-1">
                          <span className="flex items-center gap-2 font-medium">
                            {x.topic}
                            {!x.covered && <Badge variant="secondary">{c.noCourse}</Badge>}
                          </span>
                          <Bar value={x.sessions} max={maxTopic} />
                        </div>
                      </TableCell>
                      <TableCell className="text-right tabular-nums">{x.sessions}</TableCell>
                      <TableCell className="text-right tabular-nums">{x.strong}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>

          <Tally title={c.goalsTitle} rows={data.goals} label={(k) => c.goals[k] ?? k} />
          <Tally title={c.levelsTitle} rows={data.levels} label={(k) => c.levels[k] ?? k} />
          <Tally title={c.districtsTitle} rows={data.districts} label={(k) => k} />
        </div>
      )}
    </div>
  )
}

function Bar({ value, max }: { value: number; max: number }) {
  return (
    <div className="h-1.5 w-full rounded-full bg-muted" aria-hidden>
      <div className="h-full rounded-full bg-primary" style={{ width: `${Math.max(4, (value * 100) / max)}%` }} />
    </div>
  )
}

function Tally({ title, rows, label }: { title: string; rows: { key: string; sessions: number }[]; label: (k: string) => string }) {
  if (rows.length === 0) return null
  const max = Math.max(1, ...rows.map((r) => r.sessions))
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {rows.map((r) => (
          <div key={r.key} className="flex flex-col gap-1">
            <div className="flex items-center justify-between text-sm">
              <span>{label(r.key)}</span>
              <span className="tabular-nums text-muted-foreground">{r.sessions}</span>
            </div>
            <Bar value={r.sessions} max={max} />
          </div>
        ))}
      </CardContent>
    </Card>
  )
}
