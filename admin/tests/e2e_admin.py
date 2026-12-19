"""Admin panel E2E (Playwright): adminlarni boshqarish (CRUD) va har rol dashboard'i — uz/ru/en, yorug'/qorong'i, 375px.

Smoke'dan keyin (bo'sh bazada `backend/scripts/smoke.sh` ishlatilgan) ishga tushiriladi:

    python admin/tests/e2e_admin.py --db "$SMOKE_DB_URL" [--web http://localhost:5173] [--shots /tmp/shots]

Captcha rasmini o'qib bo'lmaydi, shuning uchun TEST javobni bazadan oladi (faqat lokal sinov bazasi uchun).
Smoke yaratgan hisoblar: owner obiljon, admin admin.aka, menejer manager.opa, o'qituvchi +998901000003, o'quvchi +998935554433.
"""

import argparse
import json
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

from playwright.sync_api import Page, expect, sync_playwright

ACCOUNTS = {
    "owner": ("obiljon", "Yangi2026parol"),
    "admin": ("admin.aka", "Admin2026doimiy"),
    "manager": ("manager.opa", "Menejer2026doimiy"),
    "teacher": ("+998901000003", "Ustoz2026doimiy"),
    "student": ("+998935554433", "Talaba2026doimiy"),
}
# Har rol dashboard'ida albatta bo'ladigan sarlavha (dashboard.* kalitlari)
MARKERS = {
    "owner": {"uz": "Haftalik davomat", "ru": "Посещаемость за неделю", "en": "Attendance this week"},
    "admin": {"uz": "Haftalik davomat", "ru": "Посещаемость за неделю", "en": "Attendance this week"},
    "manager": {"uz": "Yo'qlamasi qilinmagan darslar", "ru": "Уроки без отметки", "en": "Lessons missing attendance"},
    "teacher": {"uz": "Guruhlarim", "ru": "Мои группы", "en": "My groups"},
    "student": {"uz": "Keyingi darslar", "ru": "Ближайшие уроки", "en": "Upcoming lessons"},
}

failures: list[str] = []


def check(cond: bool, msg: str) -> None:
    print(("  ok  " if cond else "  XATO ") + msg)
    if not cond:
        failures.append(msg)


def psql(db: str, sql: str) -> str:
    return subprocess.run(["psql", db, "-Atqc", sql], capture_output=True, text=True, check=True).stdout.strip()


def api_login(api: str, db: str, login: str, password: str) -> dict:
    cid = json.load(urllib.request.urlopen(f"{api}/api/captcha"))["id"]
    ans = psql(db, f"select answer from captchas where id = '{cid}'")
    req = urllib.request.Request(
        f"{api}/api/auth/login",
        data=json.dumps({"login": login, "password": password, "captcha_id": cid, "captcha": ans}).encode(),
        headers={"Content-Type": "application/json"},
    )
    return json.load(urllib.request.urlopen(req))


def no_overflow(page: Page) -> bool:
    return page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1")


def ui_login(page: Page, web: str, db: str, login: str, password: str) -> None:
    # Dev rejimda (React StrictMode) captcha ikki marta so'raladi — sahifadagi rasmga mosini olamiz
    seen: dict[str, str] = {}
    page.on("response", lambda r: r.url.endswith("/api/captcha") and seen.update({r.json()["image"]: r.json()["id"]}))
    page.goto(f"{web}/login")
    page.wait_for_load_state("networkidle")
    cid = seen[page.locator("img[src^='data:image']").first.get_attribute("src")]
    page.fill("#login", login)
    page.fill("#password", password)
    page.fill("#captcha", psql(db, f"select answer from captchas where id = '{cid}'"))
    page.locator("button[type=submit]").click()
    page.wait_for_url(f"{web}/")


def sidebar_item(page: Page, name: str):
    return page.locator("[data-sidebar=menu-button]", has_text=re.compile(f"^{name}$"))


def admins_kpi(page: Page, web: str, db: str, label: str) -> None:
    """Owner dashboard'idagi 'Adminlar' kartasi bazadagi faol/jami bilan bir xil"""
    active = psql(db, "select count(*) from persons where role = 'admin' and status = 'active' and deleted_at is null")
    total = psql(db, "select count(*) from persons where role = 'admin' and deleted_at is null")
    page.goto(f"{web}/")
    card = page.locator("main").get_by_role("link").filter(has_text=re.compile(r"^Adminlar"))
    expect(card).to_be_visible()
    expect(card).to_contain_text(re.compile(rf"{active}\s*/\s*{total}"))
    check(True, f"{label}: dashboard'da 'Adminlar' {active}/{total}")


def crud(page: Page, web: str, db: str, shots: Path | None) -> None:
    print("Admin CRUD (owner, uz):")
    ui_login(page, web, db, *ACCOUNTS["owner"])

    # Ko'zga ko'rinarlilik: dashboard KPI → sahifa, default tab, sidebar bandi
    admins_kpi(page, web, db, "boshida")
    if shots:
        page.wait_for_timeout(1500)
        page.screenshot(path=str(shots / "owner-dashboard-admins.png"), full_page=True)
    page.locator("main").get_by_role("link").filter(has_text=re.compile(r"^Adminlar")).click()
    page.wait_for_url(re.compile(r"/staff\?role=admin"))
    expect(page.get_by_role("tab", name="Adminlar")).to_have_attribute("data-state", "active")
    check(True, "KPI bosilganda /staff?role=admin ochildi")
    page.goto(f"{web}/staff")
    expect(page.get_by_role("tab", name="Adminlar")).to_have_attribute("data-state", "active")
    check(True, "owner uchun default tab — Adminlar")
    expect(sidebar_item(page, "Adminlar")).to_have_attribute("data-active", "true")
    check(sidebar_item(page, "Xodimlar").get_attribute("data-active") != "true", "sidebar: Adminlar yonadi, Xodimlar emas")
    page.get_by_role("tab", name="O'qituvchilar").click()
    expect(sidebar_item(page, "Xodimlar")).to_have_attribute("data-active", "true")
    check(sidebar_item(page, "Adminlar").get_attribute("data-active") != "true", "boshqa tabda Xodimlar yonadi")
    sidebar_item(page, "Adminlar").click()
    page.wait_for_url(re.compile(r"/staff\?role=admin"))
    expect(page.get_by_role("tab", name="Adminlar")).to_have_attribute("data-state", "active")
    check(True, "sidebar 'Adminlar' → /staff?role=admin")
    if shots:
        page.screenshot(path=str(shots / "owner-staff-admins.png"), full_page=True)

    name = f"Sinov Admin {int(time.time()) % 100000}"
    login = f"sinov.{int(time.time()) % 100000}"
    page.get_by_role("button", name="Xodim qo'shish", exact=True).click()
    sheet = page.get_by_role("dialog")
    # Bo'sh forma — mijoz tomonidagi xatolar
    sheet.locator("#s-phone").fill("")
    sheet.get_by_role("button", name="Qo'shish", exact=True).click()
    expect(sheet.get_by_text("Ism kamida 2 harf")).to_be_visible()
    expect(sheet.get_by_text("Login kiriting")).to_be_visible()
    sheet.locator("#s-name").fill(name)
    sheet.locator("#s-phone").fill(f"+998 91 {int(time.time()) % 1000:03d} 77 66")
    sheet.locator("#s-login").fill(login)
    temp = sheet.locator("#s-pass").input_value()
    check(len(temp) == 10, "vaqtinchalik parol avtomatik yaratildi")
    sheet.get_by_role("radio", name="Русский").click()
    sheet.get_by_role("button", name="Qo'shish", exact=True).click()
    expect(page.get_by_text("Admin qo'shildi")).to_be_visible()
    check(psql(db, f"select role from persons where username = '{login}'") == "admin", "bazada admin yaratildi")
    admins_kpi(page, web, db, "qo'shilgandan keyin")
    page.goto(f"{web}/staff")

    page.get_by_role("searchbox").fill(login[-5:])
    row_link = page.get_by_role("link", name=name)
    expect(row_link).to_be_visible()
    check(page.get_by_text("Parolni almashtirishi kerak").first.is_visible(), "ro'yxatda 'parolni almashtirishi kerak' belgisi")
    row_link.click()
    expect(page.get_by_role("heading", name=name)).to_be_visible()
    if shots:
        page.screenshot(path=str(shots / "staff-detail.png"), full_page=True)

    # Tahrirlash
    page.get_by_role("button", name="Tahrirlash", exact=True).click()
    page.get_by_role("dialog").locator("#s-name").fill(name + " Aka")
    page.get_by_role("dialog").get_by_role("button", name="Saqlash", exact=True).click()
    expect(page.get_by_role("heading", name=name + " Aka")).to_be_visible()
    expect(page.get_by_text("F.I.Sh.:").first).to_be_visible()  # audit: eski → yangi
    name += " Aka"

    # Nofaol → faol
    page.get_by_role("button", name="Nofaol qilish", exact=True).click()
    page.get_by_role("alertdialog").get_by_role("button", name="Nofaol qilish", exact=True).click()
    expect(page.get_by_role("button", name="Faollashtirish", exact=True)).to_be_visible()
    check(psql(db, f"select status from persons where username = '{login}'") == "inactive", "bazada nofaol")
    page.get_by_role("button", name="Faollashtirish", exact=True).click()
    expect(page.get_by_role("button", name="Nofaol qilish", exact=True)).to_be_visible()

    # Parolni tiklash — bir marta ko'rsatiladi
    page.get_by_role("button", name="Parolni tiklash", exact=True).click()
    page.get_by_role("alertdialog").get_by_role("button", name="Parolni tiklash", exact=True).click()
    shown = page.get_by_role("dialog").get_by_role("textbox").input_value()
    check(len(shown) == 10 and shown != temp, "yangi vaqtinchalik parol ko'rsatildi")
    page.get_by_role("dialog").get_by_role("button", name="Yopish", exact=True).first.click()

    # O'chirish: ism bilan tasdiqlash
    page.get_by_role("button", name="O'chirish", exact=True).click()
    dlg = page.get_by_role("alertdialog")
    delete_btn = dlg.get_by_role("button", name="O'chirish", exact=True)
    expect(delete_btn).to_be_disabled()
    dlg.locator("#confirm-name").fill(name)
    expect(delete_btn).to_be_enabled()
    delete_btn.click()
    page.wait_for_url(re.compile(r"/staff\?"))
    check(psql(db, f"select deleted_at is not null from persons where username = '{login}'") == "t", "bazada o'chirilgan (soft delete)")
    check(psql(db, "select count(*) from audit_log where payload::text like '%" + shown + "%'") == "0", "auditda parol yo'q")
    admins_kpi(page, web, db, "o'chirilgandan keyin")

    # Menejer adminlar bo'limini ko'rmaydi
    page.evaluate("localStorage.clear()")


def dashboards(browser, web: str, api: str, db: str, shots: Path | None) -> None:
    print("Dashboard'lar:")
    sessions = {role: api_login(api, db, *acc) for role, acc in ACCOUNTS.items()}
    for role, sess in sessions.items():
        for lang in ("uz", "ru", "en"):
            for theme in ("light", "dark"):
                for width in (375, 1280):
                    ctx = browser.new_context(viewport={"width": width, "height": 900}, color_scheme=theme)
                    errors: list[str] = []
                    ctx.add_init_script(
                        f"""localStorage.setItem('tc_token', {json.dumps(sess['token'])});
                        localStorage.setItem('tc_user', {json.dumps(json.dumps(sess['user']))});
                        localStorage.setItem('tc_lang', '{lang}');
                        localStorage.setItem('tc_theme', '{theme}');"""
                    )
                    page = ctx.new_page()
                    page.on("console", lambda m: m.type == "error" and errors.append(m.text))
                    page.on("pageerror", lambda e: errors.append(str(e)))
                    page.goto(f"{web}/")
                    marker = MARKERS[role][lang]
                    try:
                        expect(page.get_by_text(marker).first).to_be_visible(timeout=10_000)
                        ok = True
                    except AssertionError:
                        ok = False
                    body = page.inner_text("body")
                    label = f"{role}/{lang}/{theme}/{width}"
                    check(ok, f"{label}: '{marker}' ko'rindi")
                    check("undefined" not in body and "NaN" not in body, f"{label}: undefined/NaN yo'q")
                    check(no_overflow(page), f"{label}: gorizontal siljish yo'q")
                    check(not errors, f"{label}: konsolda xato yo'q {errors[:2]}")
                    if shots and (lang == "uz" or role == "owner"):
                        page.wait_for_timeout(1500)  # recharts animatsiyasi tugasin
                        page.screenshot(path=str(shots / f"dash-{role}-{lang}-{theme}-{width}.png"), full_page=True)
                    ctx.close()
    # Ruxsatlar: menejer va o'qituvchi admin tabini ko'rmaydi; o'qituvchi uchun "Yo'qlama qilish" tugmasi
    ctx = browser.new_context()
    ctx.add_init_script(
        f"""localStorage.setItem('tc_token', {json.dumps(sessions['manager']['token'])});
        localStorage.setItem('tc_user', {json.dumps(json.dumps(sessions['manager']['user']))});
        localStorage.setItem('tc_lang', 'uz');"""
    )
    page = ctx.new_page()
    page.goto(f"{web}/staff?role=admin")
    expect(page.get_by_role("tab", name="O'qituvchilar")).to_be_visible()
    check(page.get_by_role("tab", name="Adminlar").count() == 0, "menejerda 'Adminlar' tabi yo'q")
    ctx.close()

    # Default tab — har rolning eng yuqori boshqaradigan roli; "Adminlar" bandi va KPI faqat owner'da
    defaults = {"owner": "Adminlar", "admin": "Managerlar", "manager": "O'qituvchilar"}
    for role, tab in defaults.items():
        ctx = browser.new_context(viewport={"width": 1280, "height": 900})
        ctx.add_init_script(
            f"""localStorage.setItem('tc_token', {json.dumps(sessions[role]['token'])});
            localStorage.setItem('tc_user', {json.dumps(json.dumps(sessions[role]['user']))});
            localStorage.setItem('tc_lang', 'uz');"""
        )
        page = ctx.new_page()
        page.goto(f"{web}/staff")
        expect(page.get_by_role("tab", name=tab)).to_have_attribute("data-state", "active")
        check(True, f"{role}: /staff default tab — {tab}")
        has_item = sidebar_item(page, "Adminlar").count() > 0
        check(has_item == (role == "owner"), f"{role}: sidebar 'Adminlar' bandi {'bor' if role == 'owner' else 'yoq'}")
        page.goto(f"{web}/")
        expect(page.get_by_text("Haftalik davomat").or_(page.get_by_text("Yo'qlamasi qilinmagan darslar")).first).to_be_visible()
        has_kpi = page.locator("main").get_by_role("link").filter(has_text=re.compile(r"^Adminlar")).count() > 0
        check(has_kpi == (role == "owner"), f"{role}: 'Adminlar' KPI {'bor' if role == 'owner' else 'yoq'}")
        ctx.close()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--web", default="http://localhost:5173")
    ap.add_argument("--api", default="http://localhost:8080")
    ap.add_argument("--db", required=True, help="smoke bazasi (captcha javobi uchun)")
    ap.add_argument("--shots", type=Path)
    a = ap.parse_args()
    if a.shots:
        a.shots.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": 1280, "height": 900})
        crud(page, a.web, a.db, a.shots)
        page.close()
        dashboards(browser, a.web, a.api, a.db, a.shots)
        browser.close()
    print(f"\n{'HAMMASI OK' if not failures else f'{len(failures)} ta XATO'}")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
