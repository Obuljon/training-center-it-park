"""Landing'ni Playwright bilan tekshirish (API + landing ishlab turgan bo'lishi kerak).

    python landing/tests/e2e_landing.py --out ./screens [--base http://localhost:3000] [--chrome]

Tekshiradi:
  - /uz, /ru, /en ochiladi, <html lang> to'g'ri, asosiy bo'limlar bor;
  - chat ochiladi, tez savolga javob keladi, Esc yopadi va fokus tugmaga qaytadi;
  - chat ichidagi ariza captcha bilan saqlanadi (captcha javobi test uchun bazadan olinadi: DATABASE_URL);
  - skrinshotlar: har til × light/dark × desktop (1440) / mobil (375).
"""

import argparse
import os
import random
import re
import subprocess
import sys
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[2]


def db_url() -> str:
    url = os.environ.get("DATABASE_URL")
    if url:
        return url
    for line in (ROOT / "backend" / ".env").read_text().splitlines():
        if line.startswith("DATABASE_URL="):
            return line.split("=", 1)[1].strip().strip('"')
    sys.exit("DATABASE_URL topilmadi")


def captcha_answer(captcha_id: str) -> str:
    out = subprocess.run(
        ["psql", db_url(), "-Atqc", f"select answer from captchas where id = '{captcha_id}'"],
        capture_output=True, text=True, check=True,
    )
    return out.stdout.strip()


QUICK = {"uz": "Qaysi kurslar bor?", "ru": "Какие есть курсы?", "en": "What courses are there?"}
OPEN = {"uz": "Savol berish", "ru": "Задать вопрос", "en": "Ask a question"}
LEAD = {"uz": "Ariza qoldirish", "ru": "Оставить заявку", "en": "Apply now"}
DONE = {"uz": "Arizangiz qabul qilindi", "ru": "Заявка принята", "en": "request was received"}


def check_page(page, base: str, lang: str):
    page.goto(f"{base}/{lang}", wait_until="networkidle")
    assert page.locator("html").get_attribute("lang") == lang
    for sid in ["about", "courses", "groups", "process", "apply"]:
        expect(page.locator(f"section#{sid}")).to_be_attached()
    expect(page.locator('script[type="application/ld+json"]').first).to_be_attached()
    hreflangs = page.locator('link[rel="alternate"][hreflang]').evaluate_all("els => els.map(e => e.hreflang)")
    assert {"uz", "ru", "en", "x-default"} <= set(hreflangs), hreflangs
    print(f"  /{lang}: bo'limlar, JSON-LD, hreflang — OK")


def check_chat(page, base: str, lang: str):
    page.goto(f"{base}/{lang}", wait_until="networkidle")
    page.evaluate("sessionStorage.clear()")
    page.reload(wait_until="networkidle")
    launcher = page.get_by_role("button", name=OPEN[lang])
    launcher.click()
    dialog = page.get_by_role("dialog")
    expect(dialog).to_be_visible()
    # Tez savol → javob
    dialog.get_by_role("button", name=QUICK[lang]).click()
    bot = dialog.locator('[data-msg="assistant"]')
    expect(bot).to_have_count(2, timeout=10_000)
    print(f"  chat /{lang}: tez savolga javob — {bot.nth(1).inner_text()[:70]!r}")
    # Esc yopadi, fokus tugmaga qaytadi
    page.keyboard.press("Escape")
    expect(dialog).to_be_hidden()
    expect(launcher).to_be_focused()
    # Qayta ochilganda suhbat saqlangan (sessionStorage)
    launcher.click()
    expect(page.get_by_role("dialog").locator("[data-msg]")).to_have_count(3)
    print(f"  chat /{lang}: Esc, fokus qaytishi, sessionStorage — OK")


def check_chat_lead(page, base: str, lang: str, shots: Path | None):
    dialog = page.get_by_role("dialog")
    dialog.get_by_role("button", name=LEAD[lang]).click()
    form = dialog.locator("form").filter(has=page.locator('input[name="full_name"]'))
    expect(form).to_be_visible(timeout=10_000)
    form.locator('input[name="full_name"]').fill("Playwright Mehmon")
    # Har safar boshqa raqam: bitta raqamdan 10 daqiqada 3 tadan ortiq ariza qabul qilinmaydi
    form.locator('input[name="phone"]').fill(f"+998 99 {random.randint(1000000, 9999999)}")
    img = form.locator("img")
    expect(img).to_be_visible()
    # Formadagi captcha id'si — so'nggi /api/captcha javobidan (init skript yozib boradi)
    # Dev rejimda (StrictMode) captcha ikki marta so'raladi — so'rovlar tugashini kutib, ekrandagi rasmga mos id'ni olamiz
    page.wait_for_load_state("networkidle")
    src = img.get_attribute("src")
    page.wait_for_function("src => window.__captchas && window.__captchas[src]", arg=src)
    cid = page.evaluate("src => window.__captchas[src]", src)
    if not cid:
        sys.exit("captcha id topilmadi")
    form.locator('input[autocomplete="off"]:not([name])').first.fill(captcha_answer(cid))
    if shots:
        page.screenshot(path=str(shots / f"chat-lead-form-{lang}.png"))
    form.get_by_role("button", name=re.compile(".")).last.click()
    expect(dialog.get_by_text(DONE[lang])).to_be_visible(timeout=10_000)
    print(f"  chat /{lang}: ariza captcha bilan saqlandi — OK")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://localhost:3000")
    ap.add_argument("--out", default="screens")
    ap.add_argument("--chrome", action="store_true", help="tizimdagi Google Chrome'dan foydalanish")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True, channel="chrome" if a.chrome else None)
        # Captcha id'sini kuzatish uchun: har /api/captcha javobi window.__captchas[rasm] = id
        init = """
        const f = window.fetch;
        window.fetch = async (...args) => {
          const r = await f(...args);
          try {
            if (String(args[0]).endsWith('/api/captcha'))
              r.clone().json().then(j => { window.__lastCaptchaId = j.id; (window.__captchas ||= {})[j.image] = j.id })
          } catch (e) {}
          return r;
        };
        """
        for lang in ["uz", "ru", "en"]:
            ctx = browser.new_context(viewport={"width": 1440, "height": 900})
            ctx.add_init_script(init)
            page = ctx.new_page()
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            check_page(page, a.base, lang)
            check_chat(page, a.base, lang)
            check_chat_lead(page, a.base, lang, out if lang == "uz" else None)
            assert not errors, errors
            ctx.close()

        print("skrinshotlar:")
        for lang in ["uz", "ru", "en"]:
            for theme in ["light", "dark"]:
                for name, vp in [("desktop", {"width": 1440, "height": 900}), ("mobile", {"width": 375, "height": 812})]:
                    ctx = browser.new_context(viewport=vp, device_scale_factor=1, color_scheme=theme)
                    ctx.add_init_script(f"localStorage.setItem('tc_theme', '{theme}')")
                    page = ctx.new_page()
                    page.goto(f"{a.base}/{lang}", wait_until="networkidle")
                    path = out / f"{lang}-{theme}-{name}.png"
                    page.screenshot(path=str(path), full_page=True)
                    if name == "mobile" and lang == "uz":
                        page.get_by_role("button", name=OPEN[lang]).click()
                        page.get_by_role("dialog").get_by_role("button", name=QUICK[lang]).click()
                        page.wait_for_timeout(1500)
                        page.screenshot(path=str(out / f"chat-{theme}-mobile.png"))
                    ctx.close()
                    print(f"  {path}")
        browser.close()
    print("E2E OK")


if __name__ == "__main__":
    main()
