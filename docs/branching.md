# Branch tartibi

| Branch | Vazifasi |
|---|---|
| `main` | Production — faqat tekshirilgan, barqaror kod. To'g'ridan-to'g'ri push qilinmaydi, `develop` dan PR orqali. |
| `develop` | Development — barcha tayyor funksiyalar shu yerda yig'iladi. |
| `feature/<nom>`, `fix/<nom>` | Ish branch'lari: `develop` dan ochiladi, PR orqali `develop` ga qaytadi. |

Oqim: `feature/*` → PR → `develop` → (sinov) → PR → `main`. Har bir PR da CI (`.github/workflows/ci.yml`) o'tishi kerak.
Hotfix: `main` dan `fix/*` oching, `main` ga PR, keyin `develop` ga ham qo'shing.
Commit xabari: `feat(...)`, `fix(...)`, `test`, `docs`, `chore` (o'zbekcha tavsif).
