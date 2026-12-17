import type { ReactNode } from "react"

import { Badge } from "@/components/ui/badge"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Skeleton } from "@/components/ui/skeleton"

export function PageHeader({ title, description, actions }: { title: string; description?: string; actions?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
        {description && <p className="text-sm text-muted-foreground">{description}</p>}
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </div>
  )
}

export function TableSkeleton({ rows = 5 }: { rows?: number }) {
  return (
    <div className="flex flex-col gap-2">
      {Array.from({ length: rows }).map((_, i) => (
        <Skeleton key={i} className="h-10 w-full" />
      ))}
    </div>
  )
}

export function EmptyState({
  icon,
  title,
  description,
  children,
}: {
  icon: ReactNode
  title: string
  description?: string
  children?: ReactNode
}) {
  return (
    <Empty className="border">
      <EmptyHeader>
        <EmptyMedia variant="icon">{icon}</EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        {description && <EmptyDescription>{description}</EmptyDescription>}
      </EmptyHeader>
      {children}
    </Empty>
  )
}

const TONES: Record<string, "default" | "secondary" | "destructive" | "outline"> = {
  active: "default",
  sent: "default",
  present: "default",
  enrolled: "default",
  completed: "secondary",
  finished: "secondary",
  draft: "outline",
  pending: "outline",
  new: "outline",
  processing: "secondary",
  scheduled: "outline",
  failed: "destructive",
  absent: "destructive",
  cancelled: "secondary",
  expired: "outline",
  rejected: "secondary",
  inactive: "secondary",
}

export function StatusBadge({ status, children }: { status: string; children?: ReactNode }) {
  return <Badge variant={TONES[status] ?? "outline"}>{children ?? status}</Badge>
}
