use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use crate::{error::ApiError, store};

const MAX_PROJECT_NAME: usize = 120;
const MAX_DESCRIPTION: usize = 2_000;
const MAX_CHAPTER_TITLE: usize = 120;
const MAX_DRAFT_NAME: usize = 80;
const MAX_DRAFT_BODY: usize = 500_000;
const MAX_REVISIONS: i64 = 100;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillProjectSummary {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub chapter_count: i64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillProject {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub chapters: Vec<QuillChapter>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillChapter {
    pub id: Uuid,
    pub title: String,
    pub position: i32,
    pub version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub drafts: Vec<QuillDraftSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillDraftSummary {
    pub id: Uuid,
    pub name: String,
    pub version: i64,
    pub word_count: usize,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillDraft {
    pub id: Uuid,
    pub chapter_id: Uuid,
    pub name: String,
    pub body: String,
    pub version: i64,
    pub word_count: usize,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuillDraftRevision {
    pub version: i64,
    pub name: String,
    pub word_count: usize,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub first_chapter_title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChapterInput {
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDraftInput {
    pub name: String,
    #[serde(default)]
    pub source_draft_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDraftInput {
    pub expected_version: i64,
    pub name: String,
    pub body: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreDraftInput {
    pub expected_version: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct ProjectRow {
    id: Uuid,
    name: String,
    description: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct ChapterRow {
    id: Uuid,
    title: String,
    position: i32,
    version: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct DraftSummaryRow {
    id: Uuid,
    chapter_id: Uuid,
    name: String,
    version: i64,
    body: String,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct DraftRow {
    id: Uuid,
    chapter_id: Uuid,
    name: String,
    body: String,
    version: i64,
    updated_at: DateTime<Utc>,
}

fn normalized_name(
    value: &str,
    max_chars: usize,
    message: &'static str,
) -> Result<String, ApiError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max_chars {
        return Err(ApiError::bad_request(message));
    }
    Ok(value.to_owned())
}

fn validate_project(input: &CreateProjectInput) -> Result<(String, String, String), ApiError> {
    let name = normalized_name(
        input.name.as_str(),
        MAX_PROJECT_NAME,
        "Story titles must contain 1–120 characters.",
    )?;
    if input.description.chars().count() > MAX_DESCRIPTION {
        return Err(ApiError::bad_request(
            "Story descriptions are limited to 2,000 characters.",
        ));
    }
    let chapter_title = normalized_name(
        input.first_chapter_title.as_deref().unwrap_or("Chapter 1"),
        MAX_CHAPTER_TITLE,
        "Chapter titles must contain 1–120 characters.",
    )?;
    Ok((name, input.description.trim().to_owned(), chapter_title))
}

fn validate_draft(name: &str, body: &str) -> Result<String, ApiError> {
    let name = normalized_name(
        name,
        MAX_DRAFT_NAME,
        "Draft names must contain 1–80 characters.",
    )?;
    if body.chars().count() > MAX_DRAFT_BODY {
        return Err(ApiError::bad_request(
            "Drafts are limited to 500,000 characters.",
        ));
    }
    Ok(name)
}

fn word_count(body: &str) -> usize {
    body.split_whitespace().count()
}

async fn world_id(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    write: bool,
) -> Result<Uuid, ApiError> {
    store::require_world(pool, account_id, slug, write).await
}

pub async fn list_projects(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
) -> Result<Vec<QuillProjectSummary>, ApiError> {
    let world_id = world_id(pool, account_id, slug, false).await?;
    let rows = sqlx::query_as::<_, (Uuid, String, String, i64, DateTime<Utc>)>(
        "SELECT p.id, p.name, p.description, COUNT(c.id)::BIGINT, p.updated_at
         FROM quill_projects p
         LEFT JOIN quill_chapters c ON c.world_id = p.world_id AND c.project_id = p.id
         WHERE p.world_id = $1
         GROUP BY p.world_id, p.id, p.name, p.description, p.updated_at
         ORDER BY p.updated_at DESC, p.id",
    )
    .bind(world_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(id, name, description, chapter_count, updated_at)| QuillProjectSummary {
                id,
                name,
                description,
                chapter_count,
                updated_at,
            },
        )
        .collect())
}

pub async fn create_project(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    input: CreateProjectInput,
) -> Result<QuillProject, ApiError> {
    let world_id = world_id(pool, account_id, slug, true).await?;
    let (name, description, chapter_title) = validate_project(&input)?;
    let project_id = Uuid::new_v4();
    let chapter_id = Uuid::new_v4();
    let draft_id = Uuid::new_v4();
    let mut tx = pool.begin().await?;

    sqlx::query(
        "INSERT INTO quill_projects (world_id, id, name, description, created_by)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(world_id)
    .bind(project_id)
    .bind(name)
    .bind(description)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO quill_chapters (world_id, id, project_id, title, position, created_by)
         VALUES ($1, $2, $3, $4, 0, $5)",
    )
    .bind(world_id)
    .bind(chapter_id)
    .bind(project_id)
    .bind(chapter_title)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO quill_drafts (world_id, id, chapter_id, name, body, created_by, updated_by)
         VALUES ($1, $2, $3, 'Draft 1', '', $4, $4)",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(chapter_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    get_project(pool, account_id, slug, project_id).await
}

pub async fn get_project(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    project_id: Uuid,
) -> Result<QuillProject, ApiError> {
    let world_id = world_id(pool, account_id, slug, false).await?;
    let project = sqlx::query_as::<_, ProjectRow>(
        "SELECT id, name, description, created_at, updated_at
         FROM quill_projects WHERE world_id = $1 AND id = $2",
    )
    .bind(world_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;

    let chapter_rows = sqlx::query_as::<_, ChapterRow>(
        "SELECT id, title, position, version, created_at, updated_at
         FROM quill_chapters
         WHERE world_id = $1 AND project_id = $2
         ORDER BY position, id",
    )
    .bind(world_id)
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    let chapter_ids = chapter_rows
        .iter()
        .map(|chapter| chapter.id)
        .collect::<Vec<_>>();
    let draft_rows = sqlx::query_as::<_, DraftSummaryRow>(
        "SELECT id, chapter_id, name, version, body, updated_at
         FROM quill_drafts
         WHERE world_id = $1 AND chapter_id = ANY($2)
         ORDER BY created_at, id",
    )
    .bind(world_id)
    .bind(&chapter_ids)
    .fetch_all(pool)
    .await?;

    let mut drafts_by_chapter: HashMap<Uuid, Vec<QuillDraftSummary>> = HashMap::new();
    for draft in draft_rows {
        drafts_by_chapter
            .entry(draft.chapter_id)
            .or_default()
            .push(QuillDraftSummary {
                id: draft.id,
                name: draft.name,
                version: draft.version,
                word_count: word_count(&draft.body),
                updated_at: draft.updated_at,
            });
    }

    let chapters = chapter_rows
        .into_iter()
        .map(|chapter| QuillChapter {
            id: chapter.id,
            title: chapter.title,
            position: chapter.position,
            version: chapter.version,
            created_at: chapter.created_at,
            updated_at: chapter.updated_at,
            drafts: drafts_by_chapter.remove(&chapter.id).unwrap_or_default(),
        })
        .collect();

    Ok(QuillProject {
        id: project.id,
        name: project.name,
        description: project.description,
        created_at: project.created_at,
        updated_at: project.updated_at,
        chapters,
    })
}

pub async fn create_chapter(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    project_id: Uuid,
    input: CreateChapterInput,
) -> Result<QuillChapter, ApiError> {
    let world_id = world_id(pool, account_id, slug, true).await?;
    let title = normalized_name(
        &input.title,
        MAX_CHAPTER_TITLE,
        "Chapter titles must contain 1–120 characters.",
    )?;
    let chapter_id = Uuid::new_v4();
    let draft_id = Uuid::new_v4();
    let mut tx = pool.begin().await?;

    sqlx::query("SELECT id FROM quill_projects WHERE world_id = $1 AND id = $2 FOR UPDATE")
        .bind(world_id)
        .bind(project_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?;

    let position = sqlx::query_scalar::<_, i32>(
        "SELECT COALESCE(MAX(position) + 1, 0)
         FROM quill_chapters WHERE world_id = $1 AND project_id = $2",
    )
    .bind(world_id)
    .bind(project_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO quill_chapters (world_id, id, project_id, title, position, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(world_id)
    .bind(chapter_id)
    .bind(project_id)
    .bind(title)
    .bind(position)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO quill_drafts (world_id, id, chapter_id, name, body, created_by, updated_by)
         VALUES ($1, $2, $3, 'Draft 1', '', $4, $4)",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(chapter_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE quill_projects SET updated_at = NOW() WHERE world_id = $1 AND id = $2")
        .bind(world_id)
        .bind(project_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    let project = get_project(pool, account_id, slug, project_id).await?;
    project
        .chapters
        .into_iter()
        .find(|chapter| chapter.id == chapter_id)
        .ok_or_else(ApiError::not_found)
}

pub async fn create_draft(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    project_id: Uuid,
    chapter_id: Uuid,
    input: CreateDraftInput,
) -> Result<QuillDraft, ApiError> {
    let world_id = world_id(pool, account_id, slug, true).await?;
    let name = normalized_name(
        &input.name,
        MAX_DRAFT_NAME,
        "Draft names must contain 1–80 characters.",
    )?;
    let mut tx = pool.begin().await?;

    sqlx::query(
        "SELECT id FROM quill_chapters
         WHERE world_id = $1 AND id = $2 AND project_id = $3 FOR UPDATE",
    )
    .bind(world_id)
    .bind(chapter_id)
    .bind(project_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;

    let body = if let Some(source_id) = input.source_draft_id {
        sqlx::query_scalar::<_, String>(
            "SELECT body FROM quill_drafts
             WHERE world_id = $1 AND chapter_id = $2 AND id = $3",
        )
        .bind(world_id)
        .bind(chapter_id)
        .bind(source_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?
    } else {
        String::new()
    };

    let draft_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO quill_drafts (world_id, id, chapter_id, name, body, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(chapter_id)
    .bind(name)
    .bind(body)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE quill_projects SET updated_at = NOW()
         WHERE world_id = $1 AND id = $2",
    )
    .bind(world_id)
    .bind(project_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    get_draft(pool, account_id, slug, draft_id).await
}

pub async fn get_draft(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    draft_id: Uuid,
) -> Result<QuillDraft, ApiError> {
    let world_id = world_id(pool, account_id, slug, false).await?;
    let draft = sqlx::query_as::<_, DraftRow>(
        "SELECT d.id, d.chapter_id, d.name, d.body, d.version, d.updated_at
         FROM quill_drafts d
         INNER JOIN quill_chapters c
            ON c.world_id = d.world_id AND c.id = d.chapter_id
         WHERE d.world_id = $1 AND d.id = $2",
    )
    .bind(world_id)
    .bind(draft_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(ApiError::not_found)?;

    Ok(QuillDraft {
        id: draft.id,
        chapter_id: draft.chapter_id,
        name: draft.name,
        word_count: word_count(&draft.body),
        body: draft.body,
        version: draft.version,
        updated_at: draft.updated_at,
    })
}

async fn save_revision(
    tx: &mut Transaction<'_, Postgres>,
    world_id: Uuid,
    draft_id: Uuid,
    version: i64,
    name: &str,
    body: &str,
    account_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO quill_draft_revisions (world_id, draft_id, version, snapshot, created_by)
         VALUES ($1, $2, $3, jsonb_build_object('name', $4::TEXT, 'body', $5::TEXT), $6)
         ON CONFLICT (world_id, draft_id, version) DO NOTHING",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(version)
    .bind(name)
    .bind(body)
    .bind(account_id)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        "DELETE FROM quill_draft_revisions
         WHERE world_id = $1 AND draft_id = $2
           AND version NOT IN (
             SELECT version FROM quill_draft_revisions
             WHERE world_id = $1 AND draft_id = $2
             ORDER BY version DESC LIMIT $3
           )",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(MAX_REVISIONS)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn update_draft(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    draft_id: Uuid,
    input: UpdateDraftInput,
) -> Result<QuillDraft, ApiError> {
    let world_id = world_id(pool, account_id, slug, true).await?;
    let name = validate_draft(&input.name, &input.body)?;
    if input.expected_version < 1 {
        return Err(ApiError::bad_request(
            "The expected draft version is invalid.",
        ));
    }

    let mut tx = pool.begin().await?;
    let current = sqlx::query_as::<_, (Uuid, String, String, i64)>(
        "SELECT chapter_id, name, body, version
         FROM quill_drafts WHERE world_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(world_id)
    .bind(draft_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;

    if current.3 != input.expected_version {
        return Err(ApiError::conflict(
            "This draft changed after it was opened. Reload it before saving.",
        ));
    }

    if current.1 != name || current.2 != input.body {
        save_revision(
            &mut tx, world_id, draft_id, current.3, &current.1, &current.2, account_id,
        )
        .await?;
        sqlx::query(
            "UPDATE quill_drafts
             SET name = $3, body = $4, version = version + 1, updated_by = $5, updated_at = NOW()
             WHERE world_id = $1 AND id = $2",
        )
        .bind(world_id)
        .bind(draft_id)
        .bind(name)
        .bind(&input.body)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE quill_projects p SET updated_at = NOW()
             FROM quill_chapters c, quill_drafts d
             WHERE d.world_id = $1 AND d.id = $2
               AND c.world_id = d.world_id AND c.id = d.chapter_id
               AND p.world_id = c.world_id AND p.id = c.project_id",
        )
        .bind(world_id)
        .bind(draft_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    get_draft(pool, account_id, slug, draft_id).await
}

pub async fn list_revisions(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    draft_id: Uuid,
) -> Result<Vec<QuillDraftRevision>, ApiError> {
    let world_id = world_id(pool, account_id, slug, false).await?;
    sqlx::query("SELECT id FROM quill_drafts WHERE world_id = $1 AND id = $2")
        .bind(world_id)
        .bind(draft_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(ApiError::not_found)?;

    let rows = sqlx::query(
        "SELECT version, snapshot, created_at
         FROM quill_draft_revisions
         WHERE world_id = $1 AND draft_id = $2
         ORDER BY version DESC",
    )
    .bind(world_id)
    .bind(draft_id)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            let version: i64 = row.try_get("version")?;
            let snapshot: serde_json::Value = row.try_get("snapshot")?;
            let created_at: DateTime<Utc> = row.try_get("created_at")?;
            let name = snapshot
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Untitled draft")
                .to_owned();
            let body = snapshot
                .get("body")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            Ok(QuillDraftRevision {
                version,
                name,
                word_count: word_count(body),
                created_at,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(ApiError::from)
}

pub async fn restore_revision(
    pool: &PgPool,
    account_id: Uuid,
    slug: &str,
    draft_id: Uuid,
    revision_version: i64,
    input: RestoreDraftInput,
) -> Result<QuillDraft, ApiError> {
    let world_id = world_id(pool, account_id, slug, true).await?;
    if input.expected_version < 1 || revision_version < 1 {
        return Err(ApiError::bad_request("The requested revision is invalid."));
    }

    let mut tx = pool.begin().await?;
    let current = sqlx::query_as::<_, (Uuid, String, String, i64)>(
        "SELECT chapter_id, name, body, version
         FROM quill_drafts WHERE world_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(world_id)
    .bind(draft_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;

    if current.3 != input.expected_version {
        return Err(ApiError::conflict(
            "This draft changed after the revision list was opened. Reload it before restoring.",
        ));
    }

    let snapshot = sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT snapshot FROM quill_draft_revisions
         WHERE world_id = $1 AND draft_id = $2 AND version = $3",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(revision_version)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::not_found)?;

    let name = snapshot
        .get("name")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(ApiError::internal)?;
    let body = snapshot
        .get("body")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(ApiError::internal)?;
    let name = validate_draft(name, body)?;

    save_revision(
        &mut tx, world_id, draft_id, current.3, &current.1, &current.2, account_id,
    )
    .await?;
    sqlx::query(
        "UPDATE quill_drafts
         SET name = $3, body = $4, version = version + 1, updated_by = $5, updated_at = NOW()
         WHERE world_id = $1 AND id = $2",
    )
    .bind(world_id)
    .bind(draft_id)
    .bind(name)
    .bind(body)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    get_draft(pool, account_id, slug, draft_id).await
}

#[cfg(test)]
mod tests {
    use super::{normalized_name, word_count};

    #[test]
    fn text_validation_trims_names_and_counts_words() {
        assert_eq!(
            normalized_name("  Chapter One ", 120, "invalid").unwrap(),
            "Chapter One"
        );
        assert!(normalized_name(" ", 120, "invalid").is_err());
        assert_eq!(word_count("  Two\nwords   and one\tmore "), 5);
    }
}
