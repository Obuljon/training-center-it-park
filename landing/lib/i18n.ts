export const LANGS = ["uz", "ru", "en"] as const
export type Lang = (typeof LANGS)[number]
export const isLang = (s: string): s is Lang => (LANGS as readonly string[]).includes(s)

const uz = {
  langName: "O'zbekcha",
  meta: {
    title: "IT Park o'quv markazi — dasturlash kurslari",
    description: "Frontend, backend va boshqa IT kurslar. Amaliy darslar, tajribali ustozlar, ota-onalar uchun davomat nazorati.",
  },
  brand: "o'quv markazi",
  nav: { courses: "Kurslar", teachers: "Ustozlar", why: "Afzalliklar", apply: "Kursga yozilish" },
  hero: {
    badge: "Qabul ochiq",
    title1: "Dasturlashni amalda o'rganing —",
    title2: "IT Park",
    title3: "da",
    text: "Kichik guruhlar, real loyihalar va tajribali ustozlar. Ota-onalar farzandining davomati haqida Telegram orqali darhol xabar oladi.",
    ctaCourses: "Kurslarni ko'rish",
    ctaConsult: "Bepul maslahat",
  },
  stats: [
    ["12–15", "o'quvchi guruhda"],
    ["COURSES", "yo'nalish"],
    ["Telegram", "ota-onaga xabar"],
    ["80%", "amaliyot"],
  ],
  why: {
    title: "Nega aynan biz",
    items: [
      ["Real loyihalar", "Har bir modul oxirida portfolioga qo'shiladigan ishlaydigan loyiha qilasiz."],
      ["Ota-ona nazorati", "Darsga kelmasa — ota-onaga Telegram orqali matn va ovozli xabar avtomatik boradi."],
      ["IT Park ekotizimi", "Rezidentlar, tadbirlar va stajirovka imkoniyatlariga yaqin bo'lasiz."],
      ["Kichik guruhlar", "Ustoz har bir o'quvchiga vaqt ajrata oladi — 15 kishidan oshmaydi."],
    ],
  },
  courses: {
    title: "Kurslar",
    empty: "Kurslar tez orada e'lon qilinadi.",
    lessons: (n: number) => `${n} dars`,
    perMonth: "oyiga",
    start: (d: string) => `Start: ${d}`,
    more: "Batafsil",
  },
  levels: { beginner: "Boshlang'ich", intermediate: "O'rta", advanced: "Yuqori" } as Record<string, string>,
  teachers: { title: "Ustozlarimiz" },
  apply: {
    title: "Kursga yoziling",
    text: "Ariza qoldiring — menejerimiz qo'ng'iroq qilib, sizga mos guruh va bepul sinov darsini taklif qiladi.",
  },
  form: {
    name: "Ismingiz",
    phone: "Telefon raqam",
    course: "Qaysi kurs qiziqtiradi?",
    captcha: "5 ta belgi",
    refresh: "Boshqa rasm",
    submit: "Ariza qoldirish",
    sending: "Yuborilmoqda...",
    done: "Arizangiz qabul qilindi ✓",
    error: "Xatolik yuz berdi",
    network: "Internet aloqasini tekshiring",
  },
  course: {
    syllabus: "Dastur",
    groups: "Yaqin guruhlar",
    noGroups: "Yangi guruh ochilishi bilan xabar beramiz — ariza qoldiring.",
    seats: (n: number) => (n > 0 ? `${n} ta joy bor` : "Joy qolmadi"),
    start: "Start",
    teacher: "Ustoz",
    notFound: "Kurs topilmadi",
  },
  days: ["", "Du", "Se", "Ch", "Pa", "Ju", "Sh", "Ya"],
  months: ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"],
  date: (d: number, m: string) => `${d}-${m}`,
  footer: { address: "Xonqa, Xorazm viloyati", rights: "IT Park o'quv markazi" },
  theme: { light: "Yorug' rejim", dark: "Qorong'i rejim" },
}

export type Dict = typeof uz

const ru: Dict = {
  langName: "Русский",
  meta: {
    title: "Учебный центр IT Park — курсы программирования",
    description: "Frontend, backend и другие IT-курсы. Практические занятия, опытные преподаватели, контроль посещаемости для родителей.",
  },
  brand: "учебный центр",
  nav: { courses: "Курсы", teachers: "Преподаватели", why: "Преимущества", apply: "Записаться" },
  hero: {
    badge: "Идёт набор",
    title1: "Изучайте программирование на практике —",
    title2: "в IT Park",
    title3: "",
    text: "Небольшие группы, реальные проекты и опытные преподаватели. Родители сразу получают сообщение в Telegram о посещаемости ребёнка.",
    ctaCourses: "Смотреть курсы",
    ctaConsult: "Бесплатная консультация",
  },
  stats: [
    ["12–15", "учеников в группе"],
    ["COURSES", "направлений"],
    ["Telegram", "сообщения родителям"],
    ["80%", "практики"],
  ],
  why: {
    title: "Почему мы",
    items: [
      ["Реальные проекты", "В конце каждого модуля — рабочий проект в ваше портфолио."],
      ["Контроль для родителей", "При пропуске родителю автоматически приходит текстовое и голосовое сообщение в Telegram."],
      ["Экосистема IT Park", "Рядом резиденты, мероприятия и возможности стажировки."],
      ["Небольшие группы", "Не больше 15 человек — преподаватель уделяет время каждому."],
    ],
  },
  courses: {
    title: "Курсы",
    empty: "Курсы скоро будут объявлены.",
    lessons: (n: number) => `${n} занятий`,
    perMonth: "в месяц",
    start: (d: string) => `Старт: ${d}`,
    more: "Подробнее",
  },
  levels: { beginner: "Начальный", intermediate: "Средний", advanced: "Продвинутый" },
  teachers: { title: "Наши преподаватели" },
  apply: {
    title: "Запишитесь на курс",
    text: "Оставьте заявку — менеджер перезвонит, подберёт подходящую группу и пригласит на бесплатное пробное занятие.",
  },
  form: {
    name: "Ваше имя",
    phone: "Номер телефона",
    course: "Какой курс интересует?",
    captcha: "5 символов",
    refresh: "Другая картинка",
    submit: "Оставить заявку",
    sending: "Отправка...",
    done: "Заявка принята ✓",
    error: "Произошла ошибка",
    network: "Проверьте подключение к интернету",
  },
  course: {
    syllabus: "Программа",
    groups: "Ближайшие группы",
    noGroups: "Сообщим, как только откроется новая группа — оставьте заявку.",
    seats: (n: number) => (n > 0 ? `Осталось мест: ${n}` : "Мест нет"),
    start: "Старт",
    teacher: "Преподаватель",
    notFound: "Курс не найден",
  },
  days: ["", "Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
  months: ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"],
  date: (d: number, m: string) => `${d} ${m}`,
  footer: { address: "Ханка, Хорезмская область", rights: "Учебный центр IT Park" },
  theme: { light: "Светлый режим", dark: "Тёмный режим" },
}

const en: Dict = {
  langName: "English",
  meta: {
    title: "IT Park Training Center — programming courses",
    description: "Frontend, backend and other IT courses. Hands-on lessons, experienced teachers, attendance tracking for parents.",
  },
  brand: "training center",
  nav: { courses: "Courses", teachers: "Teachers", why: "Why us", apply: "Apply" },
  hero: {
    badge: "Enrollment open",
    title1: "Learn programming by doing —",
    title2: "at IT Park",
    title3: "",
    text: "Small groups, real projects and experienced teachers. Parents get an instant Telegram message about their child's attendance.",
    ctaCourses: "View courses",
    ctaConsult: "Free consultation",
  },
  stats: [
    ["12–15", "students per group"],
    ["COURSES", "programs"],
    ["Telegram", "parent messages"],
    ["80%", "practice"],
  ],
  why: {
    title: "Why us",
    items: [
      ["Real projects", "Every module ends with a working project for your portfolio."],
      ["Parent control", "If a student misses a lesson, the parent automatically gets a text and voice message on Telegram."],
      ["IT Park ecosystem", "Close to residents, events and internship opportunities."],
      ["Small groups", "No more than 15 people — the teacher has time for everyone."],
    ],
  },
  courses: {
    title: "Courses",
    empty: "Courses will be announced soon.",
    lessons: (n: number) => `${n} lessons`,
    perMonth: "per month",
    start: (d: string) => `Starts: ${d}`,
    more: "Details",
  },
  levels: { beginner: "Beginner", intermediate: "Intermediate", advanced: "Advanced" },
  teachers: { title: "Our teachers" },
  apply: {
    title: "Apply for a course",
    text: "Leave an application — our manager will call you, suggest a suitable group and invite you to a free trial lesson.",
  },
  form: {
    name: "Your name",
    phone: "Phone number",
    course: "Which course are you interested in?",
    captcha: "5 characters",
    refresh: "Another image",
    submit: "Apply",
    sending: "Sending...",
    done: "Application received ✓",
    error: "Something went wrong",
    network: "Check your internet connection",
  },
  course: {
    syllabus: "Syllabus",
    groups: "Upcoming groups",
    noGroups: "We'll let you know when a new group opens — leave an application.",
    seats: (n: number) => (n > 0 ? `${n} seats left` : "No seats left"),
    start: "Start",
    teacher: "Teacher",
    notFound: "Course not found",
  },
  days: ["", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
  months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
  date: (d: number, m: string) => `${m} ${d}`,
  footer: { address: "Khanka, Khorezm region", rights: "IT Park Training Center" },
  theme: { light: "Light mode", dark: "Dark mode" },
}

export const DICTS: Record<Lang, Dict> = { uz, ru, en }

export function fmtDate(t: Dict, iso: string) {
  const [, m, d] = iso.split("-").map(Number)
  return t.date(d, t.months[m - 1])
}
export const money = (lang: Lang, n: number) =>
  `${new Intl.NumberFormat(lang === "en" ? "en-US" : "ru-RU").format(n)} ${lang === "en" ? "UZS" : lang === "ru" ? "сум" : "so'm"}`
