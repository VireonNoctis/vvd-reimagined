CREATE TABLE quill_projects (
    world_id UUID NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id UUID NOT NULL,
    name TEXT NOT NULL CHECK (LENGTH(BTRIM(name)) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (CHAR_LENGTH(description) <= 2000),
    created_by UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (world_id, id)
);

CREATE UNIQUE INDEX quill_projects_world_name_unique
    ON quill_projects (world_id, LOWER(name));

CREATE TABLE quill_chapters (
    world_id UUID NOT NULL,
    id UUID NOT NULL,
    project_id UUID NOT NULL,
    title TEXT NOT NULL CHECK (LENGTH(BTRIM(title)) BETWEEN 1 AND 120),
    position INTEGER NOT NULL CHECK (position >= 0),
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_by UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (world_id, id),
    UNIQUE (world_id, project_id, position),
    FOREIGN KEY (world_id, project_id)
        REFERENCES quill_projects(world_id, id) ON DELETE CASCADE
);

CREATE INDEX quill_chapters_project_order_idx
    ON quill_chapters (world_id, project_id, position);

CREATE TABLE quill_drafts (
    world_id UUID NOT NULL,
    id UUID NOT NULL,
    chapter_id UUID NOT NULL,
    name TEXT NOT NULL CHECK (LENGTH(BTRIM(name)) BETWEEN 1 AND 80),
    body TEXT NOT NULL DEFAULT '' CHECK (CHAR_LENGTH(body) <= 500000),
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_by UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    updated_by UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (world_id, id),
    FOREIGN KEY (world_id, chapter_id)
        REFERENCES quill_chapters(world_id, id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX quill_drafts_chapter_name_unique
    ON quill_drafts (world_id, chapter_id, LOWER(name));

CREATE INDEX quill_drafts_chapter_updated_idx
    ON quill_drafts (world_id, chapter_id, updated_at DESC);

CREATE TABLE quill_draft_revisions (
    world_id UUID NOT NULL,
    draft_id UUID NOT NULL,
    version BIGINT NOT NULL CHECK (version > 0),
    snapshot JSONB NOT NULL CHECK (jsonb_typeof(snapshot) = 'object'),
    created_by UUID NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (world_id, draft_id, version),
    FOREIGN KEY (world_id, draft_id)
        REFERENCES quill_drafts(world_id, id) ON DELETE CASCADE
);

CREATE INDEX quill_draft_revisions_history_idx
    ON quill_draft_revisions (world_id, draft_id, version DESC);
