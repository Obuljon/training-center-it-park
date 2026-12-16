import type { Lang } from "@/lib/i18n"

import { en } from "./en"
import { ru } from "./ru"
import { uz, type Content } from "./uz"

export type { Content }

const CONTENT: Record<Lang, Content> = { uz, ru, en }

export const getContent = (lang: Lang): Content => CONTENT[lang]
