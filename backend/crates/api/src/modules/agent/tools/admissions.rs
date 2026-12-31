//! Qabul: arizalar va o'quvchini guruhga qo'shish.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::modules::{groups, leads};

use super::*;

const LEAD_STATUSES: [&str; 4] = ["new", "contacted", "trial", "rejected"];

pub(super) async fn student_label(cx: &Cx, id: Uuid) -> Result<String, String> {
    sqlx::query_scalar(
        "SELECT full_name FROM persons WHERE id = $1 AND role = 'student' AND deleted_at IS NULL
           AND ($2::uuid IS NULL OR tenant_id = $2)",
    )
    .bind(id)
    .bind(cx.user.scope())
    .fetch_optional(&cx.st.db)
    .await
    .map_err(db_err)?
    .ok_or_else(|| format!("student {id} not found"))
}

async fn lead_label(cx: &Cx, id: Uuid) -> Result<String, String> {
    sqlx::query_scalar("SELECT full_name FROM leads WHERE id = $1")
        .bind(id)
        .fetch_optional(&cx.st.db)
        .await
        .map_err(db_err)?
        .ok_or_else(|| format!("lead {id} not found"))
}

pub(super) struct ListLeads;

impl Tool for ListLeads {
    fn name(&self) -> &'static str {
        "list_leads"
    }
    fn description(&self) -> &'static str {
        "Applications (leads) from the landing page and chatbot. Optional status filter (new, contacted, trial, enrolled, rejected)."
    }
    fn parameters(&self) -> Value {
        object(json!({ "status": { "type": "string" } }), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let query = leads::ListQuery { status: str_arg(args, "status"), source: None };
            let (st, user) = owned(cx);
            val(leads::list(user, State(st), Query(query)).await)
        })
    }
}

pub(super) struct EnrollStudents;

impl EnrollStudents {
    const MAX_STUDENTS: usize = 20;
}

impl Tool for EnrollStudents {
    fn name(&self) -> &'static str {
        "enroll_students"
    }
    fn description(&self) -> &'static str {
        "Add existing students to a group (the admin confirms first). Needs the group id and student ids from the lookup tools."
    }
    fn parameters(&self) -> Value {
        object(
            json!({ "group_id": text_field("group uuid"), "student_ids": { "type": "array", "items": { "type": "string" }, "description": "student uuids (max 20)" } }),
            &["group_id", "student_ids"],
        )
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let group = uuid_arg(args, "group_id")?;
            let students = uuids_arg(args, "student_ids", Self::MAX_STUDENTS)?;
            let group_name: String = sqlx::query_scalar("SELECT name FROM groups WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)")
                .bind(group)
                .bind(cx.user.scope())
                .fetch_optional(&cx.st.db)
                .await
                .map_err(db_err)?
                .ok_or_else(|| format!("group {group} not found"))?;
            let mut names = vec![];
            for s in students {
                names.push(student_label(cx, s).await?);
            }
            Ok(json!({ "group": group_name, "students": names }))
        })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let group = uuid_arg(args, "group_id")?;
            let student_ids = uuids_arg(args, "student_ids", Self::MAX_STUDENTS)?;
            let (st, user) = owned(cx);
            val(groups::enroll(user, State(st), Path(group), Json(groups::EnrollReq { student_ids })).await)
        })
    }
}

pub(super) struct UpdateLead;

impl Tool for UpdateLead {
    fn name(&self) -> &'static str {
        "update_lead"
    }
    fn description(&self) -> &'static str {
        "Change an application's status and/or note (the user confirms first)."
    }
    fn parameters(&self) -> Value {
        object(
            json!({
                "lead_id": text_field("lead uuid from list_leads"),
                "status": { "type": "string", "enum": LEAD_STATUSES },
                "note": { "type": "string" },
            }),
            &["lead_id"],
        )
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let lead = uuid_arg(args, "lead_id")?;
            let status = str_arg(args, "status");
            if status.is_none() && str_arg(args, "note").is_none() {
                return Err("status or note is required".into());
            }
            if status.as_deref().is_some_and(|s| !LEAD_STATUSES.contains(&s)) {
                return Err("status must be new, contacted, trial or rejected".into());
            }
            Ok(json!({ "lead": lead_label(cx, lead).await?, "status": status, "note": str_arg(args, "note") }))
        })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let id = uuid_arg(args, "lead_id")?;
            let req = leads::UpdateLead {
                status: str_arg(args, "status"),
                note: str_arg(args, "note"),
                assigned_manager_id: None,
                group_id: None,
            };
            let (st, user) = owned(cx);
            val(leads::update(user, State(st), Path(id), Json(req)).await)
        })
    }
}

pub(super) struct ConvertLead;

impl Tool for ConvertLead {
    fn name(&self) -> &'static str {
        "convert_lead"
    }
    fn description(&self) -> &'static str {
        "Turn an application into a student (the user confirms first). A login and password are created and shown to the user on screen; you never see them."
    }
    fn parameters(&self) -> Value {
        object(json!({ "lead_id": text_field("lead uuid from list_leads") }), &["lead_id"])
    }
    fn kind(&self) -> Kind {
        Kind::Write
    }
    fn preview<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move { Ok(json!({ "lead": lead_label(cx, uuid_arg(args, "lead_id")?).await? })) })
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let id = uuid_arg(args, "lead_id")?;
            let (st, user) = owned(cx);
            val(leads::convert(user, State(st), Path(id)).await)
        })
    }
}
