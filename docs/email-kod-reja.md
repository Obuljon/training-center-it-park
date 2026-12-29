# Reja: emailga kelgan kod bilan ikki bosqichli kirish

Holat: **amalga oshirilgan** (2026-12-29), «30 kun ishonch» bundan mustasno.

Owner emailiga ham, zaxira kodlariga ham kira olmasa, serverda (`backend/` papkasida):
`cargo run -p api -- reset-2fa <login>` (yig'ilgan binarda `api reset-2fa <login>`).

`scripts/smoke.sh` SMTP sozlanmagan API uchun mo'ljallangan (aks holda xodimlardan email so'raladi).

## Maqsad

Login va paroldan keyin emailga kelgan 6 xonali kod so'raladi. **Barcha rollar** uchun: owner, admin,
menejer, o'qituvchi, o'quvchi.

## Kimga majburiy (qaror qilindi)

- **Majburiy:** xodimlar — owner, admin, menejer (kodda `STAFF`).
- **Ixtiyoriy:** o'qituvchi va o'quvchi (Profildan o'zi yoqadi).
- Emaili tasdiqlanmagan xodim parol bilan kirgach, faqat email ulash sahifasini ko'radi (parolni majburiy almashtirishga o'xshash).
- SMTP sozlanmagan bo'lsa, majburiylik ishlamaydi, aks holda xodimlar tizimga kira olmay qoladi.

## Yoqish

1. Foydalanuvchi parol bilan kiradi, Gmail manzilini yozib «Tasdiqlash»ni bosadi (qayta parol so'ralmaydi).
2. Manzilga kod boradi. Kod to'g'ri kiritilgandagina himoya yoqiladi.
3. 8–10 ta bir martalik zaxira kod bir marta ko'rsatiladi.

## Kirish

1. Login + parol + captcha.
2. Tasdiqlangan email bo'lsa, token berilmaydi: "Kodni kiriting" sahifasi ochiladi (manzil yashirilgan: `ab***@gmail.com`).
3. To'g'ri kod kiritilsa, sessiya ochiladi.

## Qoidalar

- Kod 6 xonali, **5 daqiqa** amal qiladi, bir martalik, bazada faqat xeshi saqlanadi.
- 5 marta xato kiritilsa, kod bekor bo'ladi.
- Qayta yuborish 60 soniyadan keyin. Soatlik yuborish limiti bo'ladi.
- Email almashtirish yoki himoyani o'chirish: eski pochtaga kelgan kod (parol so'ralmaydi).
- Kodni tekshirishgacha bo'lgan vaqtinchalik belgi hech bir API'ga kirish huquqini bermaydi.

## Tiklash

- Avval zaxira kod.
- Zaxira kod ham bo'lmasa, foydalanuvchini boshqara oladigan rahbar himoyani o'chiradi (mavjud `can_manage` qoidasi, audit'ga yoziladi).
- Owner uchun faqat serverda buyruq orqali.

## Texnik

- Yuborish: Gmail SMTP (`lettre`), alohida yuboruvchi pochta va App Password, `backend/.env` da.
  Keyinchalik Yandex yoki boshqa SMTP'ga almashtirsa bo'ladi.
- Baza: yangi migratsiya (tasdiqlangan email, kodlar, zaxira kodlar).
- Panel: kod sahifasi, Profilda sozlama; matnlar uz/ru/en va (i) yordam.
- Xatlar foydalanuvchi tilida.
- SMTP sozlanmagan bo'lsa, himoyani yoqib bo'lmaydi.

## Hal qilinishi kerak bo'lgan savollar

| Savol | Taklif |
|---|---|
| Har kirishda kod so'ralsinmi? | "Bu qurilmaga 30 kun ishonish" tanlovi: o'qituvchi dars vaqtida yo'qlamadan kechikmasin |
| Yuborish limiti | Oddiy Gmail kuniga bir necha yuz xat bilan cheklaydi; foydalanuvchi ko'paysa, alohida pochta xizmati kerak |

## Keyingi bosqich (ixtiyoriy)

Owner uchun passkey (WebAuthn): soxta saytga qarshi kuchliroq himoya, doimiy domen kerak.
