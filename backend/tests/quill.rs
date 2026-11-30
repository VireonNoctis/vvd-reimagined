use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;
use vvd_api::quill::{
    self, CreateDraftInput, CreateProjectInput, RestoreDraftInput, UpdateDraftInput,
};

#[tokio::test]
async fn quill_projects_keep_drafts_isolated_and_restore_revisions_safely() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        return;
    };

    let pool = PgPoolOptions::new()
        .max_connections(3)
        .connect(&database_url)
        .await
        .expect("connect to the PostgreSQL test service");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("apply backend migrations");

    let account_id = Uuid::new_v4();
    let outsider_id = Uuid::new_v4();
    let world_id = Uuid::new_v4();
    let unique = Uuid::new_v4().simple().to_string();
    let slug = format!("quill-{unique}");

    for (id, email) in [
        (account_id, format!("writer-{unique}@example.test")),
        (outsider_id, format!("outsider-{unique}@example.test")),
    ] {
        sqlx::query(
            "INSERT INTO accounts (id, email, display_name, password_hash)
             VALUES ($1, $2, 'Quill Test', 'test-only')",
        )
        .bind(id)
        .bind(email)
        .execute(&pool)
        .await
        .expect("create isolated test account");
    }

    sqlx::query(
        "INSERT INTO worlds (id, slug, name, created_by)
         VALUES ($1, $2, 'Quill test world', $3)",
    )
    .bind(world_id)
    .bind(&slug)
    .bind(account_id)
    .execute(&pool)
    .await
    .expect("create test world");

    sqlx::query(
        "INSERT INTO world_memberships (world_id, account_id, role)
         VALUES ($1, $2, 'owner')",
    )
    .bind(world_id)
    .bind(account_id)
    .execute(&pool)
    .await
    .expect("grant world ownership");

    let project = quill::create_project(
        &pool,
        account_id,
        &slug,
        CreateProjectInput {
            name: "The Meridian".to_owned(),
            description: "A story about a changing world.".to_owned(),
            first_chapter_title: Some("An opening".to_owned()),
        },
    )
    .await
    .expect("create story, first chapter and first draft atomically");

    assert_eq!(project.chapters.len(), 1);
    let chapter = &project.chapters[0];
    assert_eq!(chapter.position, 0);
    assert_eq!(chapter.drafts.len(), 1);
    let draft_id = chapter.drafts[0].id;

    let saved = quill::update_draft(
        &pool,
        account_id,
        &slug,
        draft_id,
        UpdateDraftInput {
            expected_version: 1,
            name: "First pass".to_owned(),
            body: "The city woke beneath a silver sky.".to_owned(),
        },
    )
    .await
    .expect("save the first draft version");
    assert_eq!(saved.version, 2);
    assert_eq!(saved.word_count, 7);

    assert!(
        quill::update_draft(
            &pool,
            account_id,
            &slug,
            draft_id,
            UpdateDraftInput {
                expected_version: 1,
                name: "Stale edit".to_owned(),
                body: "This must not overwrite the newer draft.".to_owned(),
            },
        )
        .await
        .is_err(),
        "a stale writer must not overwrite a newer draft"
    );

    let revisions = quill::list_revisions(&pool, account_id, &slug, draft_id)
        .await
        .expect("list recoverable draft revisions");
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].version, 1);
    assert_eq!(revisions[0].word_count, 0);

    let second_draft = quill::create_draft(
        &pool,
        account_id,
        &slug,
        project.id,
        chapter.id,
        CreateDraftInput {
            name: "Alternative".to_owned(),
            source_draft_id: Some(draft_id),
        },
    )
    .await
    .expect("branch a second draft from the source");
    assert_eq!(second_draft.body, saved.body);
    assert_eq!(second_draft.version, 1);

    let next_chapter = quill::create_chapter(
        &pool,
        account_id,
        &slug,
        project.id,
        quill::CreateChapterInput {
            title: "The crossing".to_owned(),
        },
    )
    .await
    .expect("append a chapter with its own initial draft");
    assert_eq!(next_chapter.position, 1);
    assert_eq!(next_chapter.drafts.len(), 1);
    assert_ne!(next_chapter.drafts[0].id, draft_id);

    let restored = quill::restore_revision(
        &pool,
        account_id,
        &slug,
        draft_id,
        1,
        RestoreDraftInput {
            expected_version: 2,
        },
    )
    .await
    .expect("restore an old revision as a new version");
    assert_eq!(restored.version, 3);
    assert!(restored.body.is_empty());
    assert_eq!(restored.name, "Draft 1");

    assert!(
        quill::list_projects(&pool, outsider_id, &slug)
            .await
            .is_err(),
        "accounts without world membership must not list private stories"
    );

    let remaining_revisions = quill::list_revisions(&pool, account_id, &slug, draft_id)
        .await
        .expect("the pre-restore state remains recoverable");
    assert_eq!(remaining_revisions.len(), 2);
    assert!(
        remaining_revisions
            .iter()
            .any(|revision| revision.version == 2)
    );

    sqlx::query("DELETE FROM worlds WHERE id = $1")
        .bind(world_id)
        .execute(&pool)
        .await
        .expect("clean up test world");
    sqlx::query("DELETE FROM accounts WHERE id IN ($1, $2)")
        .bind(account_id)
        .bind(outsider_id)
        .execute(&pool)
        .await
        .expect("clean up test accounts");
}
