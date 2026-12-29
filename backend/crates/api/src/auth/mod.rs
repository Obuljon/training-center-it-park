//! Autentifikatsiya va rollar.
//!
//! Hamma foydalanuvchi bitta `persons` jadvalida, faqat `role` farq qiladi.
//! Handler'da `AuthUser` extractor'ini olib, `user.require(&[..])?` bilan tekshiriladi.

use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{extract::FromRequestParts, http::request::Parts};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Role {
    Owner,
    Admin,
    Manager,
    Teacher,
    Student,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Admin => "admin",
            Role::Manager => "manager",
            Role::Teacher => "teacher",
            Role::Student => "student",
        }
    }

    /// Owner tizimda yagona: uni hech kim (o'zi ham) qo'sha olmaydi — faqat API start'da bootstrap qilinadi.
    /// Kim kimni qo'sha oladi:
    /// owner → faqat admin (har admin — alohida biznes egasi), admin → manager/teacher/student,
    /// manager → faqat student (o'qituvchini faqat admin qo'shadi).
    pub fn can_create(&self, target: Role) -> bool {
        match self {
            Role::Owner => target == Role::Admin,
            Role::Admin => matches!(target, Role::Manager | Role::Teacher | Role::Student),
            Role::Manager => target == Role::Student,
            _ => false,
        }
    }

    /// Kim kimni **boshqara** oladi (tahrirlash, nofaol qilish, parolni tiklash, o'chirish).
    /// owner → admin/manager/teacher/student, admin → manager/teacher/student, manager → faqat student.
    /// Bu faqat rol bo'yicha; shuningdek `AuthUser::tenant` — odam faqat o'z tenant'i ichida boshqariladi
    /// (admin faqat o'zi yaratgan menejer va o'qituvchilarni ko'radi). Owner'ni hech kim boshqara olmaydi.
    pub fn can_manage(&self, target: Role) -> bool {
        match self {
            Role::Owner => target != Role::Owner,
            Role::Admin => matches!(target, Role::Manager | Role::Teacher | Role::Student),
            Role::Manager => target == Role::Student,
            _ => false,
        }
    }
}

pub const STAFF: &[Role] = &[Role::Owner, Role::Admin, Role::Manager];

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub role: Role,
    pub exp: i64,
    /// Parolni majburiy yangilash kerak (default owner birinchi kirganda)
    #[serde(default)]
    pub pwc: bool,
    /// `persons.token_version` — parol tiklansa, nofaol yoki o'chirilsa oshadi va eski tokenlar bekor bo'ladi
    #[serde(default)]
    pub ver: i32,
    /// `auth_sessions.id` — qurilma sessiyasi; bekor qilinsa token ishlamaydi
    pub sid: Uuid,
}

/// Email himoyasi majburiy, lekin hali yoqilmagan xodimga ochiq yo'llar
const ALLOWED_BEFORE_EMAIL: &[&str] = &[
    "/api/auth/me", "/api/auth/credentials", "/api/auth/language", "/api/auth/logout",
    "/api/auth/2fa", "/api/auth/2fa/email", "/api/auth/2fa/confirm",
];

/// `pwc` token bilan faqat shu yo'llarga ruxsat bor
const ALLOWED_BEFORE_PASSWORD_CHANGE: &[&str] = &["/api/auth/me", "/api/auth/credentials", "/api/auth/language", "/api/auth/logout"];

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub role: Role,
    /// Qaysi admin (biznes egasi) tenant'iga tegishli. `None` — owner: hamma tenant'ni ko'radi.
    pub tenant: Option<Uuid>,
    /// Joriy qurilma sessiyasi
    pub sid: Uuid,
}

impl AuthUser {
    /// SQL uchun: `($N::uuid IS NULL OR x.tenant_id = $N)` — owner uchun NULL (cheklovsiz)
    pub fn scope(&self) -> Option<Uuid> {
        self.tenant
    }

    pub fn require(&self, allowed: &[Role]) -> Result<(), AppError> {
        if allowed.contains(&self.role) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(state.cfg.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|_| AppError::Unauthorized)?;
        // `nest("/api", ..)` ichida `parts.uri` prefiksiz bo'ladi — asl yo'lni olamiz
        let path = parts
            .extensions
            .get::<axum::extract::OriginalUri>()
            .map(|u| u.0.path().to_owned())
            .unwrap_or_else(|| parts.uri.path().to_owned());
        // Har so'rovda bitta PK so'rovi: o'chirilgan, nofaol yoki tokeni bekor qilingan foydalanuvchi kira olmaydi
        let row: Option<(Role, String, i32, Option<Uuid>, bool)> = sqlx::query_as(
            "SELECT role, status, token_version, tenant_id, two_factor_email IS NOT NULL FROM persons WHERE id = $1 AND deleted_at IS NULL",
        )
        .bind(data.claims.sub)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::Other(e.into()))?;
        let Some((role, status, ver, tenant, two_factor)) = row else {
            return Err(AppError::Unauthorized);
        };
        if status != "active" || ver != data.claims.ver || role != data.claims.role {
            return Err(AppError::Unauthorized);
        }
        let alive = crate::modules::sessions::alive(&state.db, data.claims.sid, data.claims.sub)
            .await
            .map_err(|e| AppError::Other(e.into()))?;
        if !alive {
            return Err(AppError::Unauthorized);
        }
        if data.claims.pwc && !ALLOWED_BEFORE_PASSWORD_CHANGE.contains(&path.as_str()) {
            return Err(AppError::PasswordChangeRequired);
        }
        if !two_factor && state.mail.is_some() && STAFF.contains(&role) && !ALLOWED_BEFORE_EMAIL.contains(&path.as_str()) {
            return Err(AppError::EmailRequired);
        }
        Ok(AuthUser {
            id: data.claims.sub,
            role,
            tenant: if role == Role::Owner { None } else { tenant },
            sid: data.claims.sid,
        })
    }
}

pub fn issue_token(state: &AppState, id: Uuid, role: Role, sid: Uuid, pwc: bool, ver: i32) -> Result<String, AppError> {
    let exp = (chrono::Utc::now() + chrono::Duration::hours(state.cfg.jwt_ttl_hours)).timestamp();
    encode(
        &Header::default(),
        &Claims {
            sub: id,
            role,
            exp,
            pwc,
            ver,
            sid,
        },
        &EncodingKey::from_secret(state.cfg.jwt_secret.as_bytes()),
    )
    .map_err(|e| AppError::Other(e.into()))
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Other(anyhow::anyhow!("hash: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_hierarchy() {
        assert!(Role::Owner.can_create(Role::Admin));
        assert!(!Role::Owner.can_create(Role::Owner));
        assert!(!Role::Owner.can_create(Role::Manager), "menejerni faqat admin yaratadi");
        assert!(Role::Admin.can_create(Role::Manager));
        assert!(Role::Admin.can_create(Role::Teacher));
        assert!(!Role::Admin.can_create(Role::Admin));
        assert!(Role::Manager.can_create(Role::Student));
        assert!(!Role::Manager.can_create(Role::Teacher), "o'qituvchini faqat admin qo'shadi");
        assert!(!Role::Manager.can_create(Role::Manager));
        assert!(!Role::Teacher.can_create(Role::Student));
    }

    #[test]
    fn manage_matrix() {
        use Role::*;
        let all = [Owner, Admin, Manager, Teacher, Student];
        let expect = |actor: Role| -> Vec<Role> {
            match actor {
                Owner => vec![Admin, Manager, Teacher, Student],
                Admin => vec![Manager, Teacher, Student],
                Manager => vec![Student],
                Teacher | Student => vec![],
            }
        };
        for actor in all {
            for target in all {
                assert_eq!(
                    actor.can_manage(target),
                    expect(actor).contains(&target),
                    "{actor:?} -> {target:?}"
                );
            }
        }
        // Hech kim owner'ni boshqara olmaydi, hech kim o'z darajasidagini boshqara olmaydi (owner'dan tashqari: u yagona)
        assert!(all.iter().all(|a| !a.can_manage(Owner)));
        assert!(all.iter().all(|a| !a.can_manage(*a)));
    }

    #[test]
    fn password_roundtrip() {
        let h = hash_password("secret123").unwrap();
        assert!(verify_password("secret123", &h));
        assert!(!verify_password("wrong", &h));
    }
}
