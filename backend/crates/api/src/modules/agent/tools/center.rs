//! Umumiy ko'rsatkichlar, o'quvchilar va guruhlar (faqat o'qish).

use axum::extract::{Query, State};
use axum::Json;
use serde_json::{Value, json};

use crate::modules::{dashboard, groups, students};

use super::*;

pub(super) struct GetDashboard;

impl Tool for GetDashboard {
    fn name(&self) -> &'static str {
        "get_dashboard"
    }
    fn description(&self) -> &'static str {
        "Summary numbers for the admin's dashboard (students, groups, lessons today, payments, new leads, at-risk students)."
    }
    fn parameters(&self) -> Value {
        object(json!({}), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, _: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move { val(dashboard::build(&cx.st, &cx.user, cx.st.today(), cx.st.now_time()).await.map(Json)) })
    }
}

pub(super) struct FindStudents;

impl Tool for FindStudents {
    fn name(&self) -> &'static str {
        "find_students"
    }
    fn description(&self) -> &'static str {
        "List students, optionally filtered by a name/phone search text and/or a group id. Returns ids, names, phone, status, groups."
    }
    fn parameters(&self) -> Value {
        object(json!({ "q": { "type": "string" }, "group_id": text_field("group uuid") }), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let query = students::ListQuery { q: str_arg(args, "q"), group_id: optional_uuid(args, "group_id")? };
            let (st, user) = owned(cx);
            val(students::list(user, State(st), Query(query)).await)
        })
    }
}

pub(super) struct ListGroups;

impl Tool for ListGroups {
    fn name(&self) -> &'static str {
        "list_groups"
    }
    fn description(&self) -> &'static str {
        "List groups with course, teacher, schedule, status, seats."
    }
    fn parameters(&self) -> Value {
        object(json!({ "teacher_id": text_field("only this teacher's groups (uuid)") }), &[])
    }
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let query = groups::ListQuery { teacher_id: optional_uuid(args, "teacher_id")? };
            let (st, user) = owned(cx);
            val(groups::list(user, State(st), Query(query)).await)
        })
    }
}
