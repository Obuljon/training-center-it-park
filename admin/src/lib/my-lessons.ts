import type { Dict } from "@/i18n"
import { api, type MyGroup, type MyLesson } from "@/lib/api"

export const myLessonsQuery = {
  queryKey: ["my-lessons"],
  queryFn: () => api.get<MyGroup[]>("/my/lessons").then((r) => r.data),
}

export const lessonTitle = (t: Dict, l: MyLesson) => `${t.studentAudio.lesson(l.lesson_no)}${l.title ? `. ${l.title}` : ""}`
