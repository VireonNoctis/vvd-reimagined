"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState, type FormEvent, type KeyboardEvent, type MouseEvent } from "react";
import styles from "./quill.module.css";

type DraftSummary = {
  id: string;
  name: string;
  version: number;
  wordCount: number;
  updatedAt: string;
};
type Chapter = {
  id: string;
  title: string;
  position: number;
  version: number;
  drafts: DraftSummary[];
};
type Project = { id: string; name: string; description: string; chapters: Chapter[] };
type Draft = {
  id: string;
  chapterId: string;
  name: string;
  body: string;
  version: number;
  wordCount: number;
  updatedAt: string;
};
type Revision = { version: number; name: string; wordCount: number; createdAt: string };

function words(value: string) {
  return value.trim() ? value.trim().split(/\s+/).length : 0;
}

function formatDate(value: string) {
  return new Date(value).toLocaleString(undefined, {
    day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit"
  });
}

export function QuillEditor({
  worldSlug,
  project,
  activeChapterId,
  initialDraft,
  initialRevisions
}: {
  worldSlug: string;
  project: Project;
  activeChapterId: string;
  initialDraft: Draft;
  initialRevisions: Revision[];
}) {
  const router = useRouter();
  const [draft, setDraft] = useState(initialDraft);
  const [name, setName] = useState(initialDraft.name);
  const [body, setBody] = useState(initialDraft.body);
  const [revisions, setRevisions] = useState(initialRevisions);
  const [chapterTitle, setChapterTitle] = useState("");
  const [newDraftName, setNewDraftName] = useState("");
  const [busy, setBusy] = useState(false);
  const [focusMode, setFocusMode] = useState(false);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");

  const chapter = project.chapters.find((item) => item.id === activeChapterId);
  const dirty = name !== draft.name || body !== draft.body;
  const wordCount = useMemo(() => words(body), [body]);
  const readingMinutes = Math.max(1, Math.ceil(wordCount / 220));
  const base = "/api/v1/worlds/" + encodeURIComponent(worldSlug) + "/quill";

  useEffect(() => {
    if (!dirty) return;
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);


  function guardNavigation(event: MouseEvent<HTMLAnchorElement>) {
    if (!dirty || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
    event.preventDefault();
    const destination = event.currentTarget.href;
    if (window.confirm("Leave this draft without saving? Your unsaved text will be discarded.")) {
      router.push(destination);
    }
  }

  async function saveDraft(event?: FormEvent<HTMLFormElement>): Promise<boolean> {
    event?.preventDefault();
    if (!dirty) return true;
    if (busy) return false;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const response = await fetch(base + "/drafts/" + encodeURIComponent(draft.id), {
        method: "PATCH",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ expectedVersion: draft.version, name, body })
      });
      const result = await response.json().catch(() => ({})) as Draft & { error?: string };
      if (!response.ok) throw Object.assign(new Error(result.error || "The draft could not be saved."), { status: response.status });
      setDraft(result);
      setName(result.name);
      setBody(result.body);
      setNotice("Saved · version " + result.version);
      await loadRevisions(draft.id);
      router.refresh();
      return true;
    } catch (reason) {
      const status = (reason as { status?: number }).status;
      setError(status === 409
        ? "This draft changed on the server. Your text is still here; copy it before reloading the latest version."
        : reason instanceof Error ? reason.message : "The draft could not be saved.");
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function loadRevisions(draftId: string) {
    try {
      const response = await fetch(base + "/drafts/" + encodeURIComponent(draftId) + "/revisions", { cache: "no-store" });
      if (response.ok) setRevisions(await response.json() as Revision[]);
    } catch {
      // The saved draft remains authoritative if refreshing history is unavailable.
    }
  }

  async function addChapter(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!chapterTitle.trim() || busy) return;
    if (dirty && !(await saveDraft())) return;
    setBusy(true);
    setError("");
    try {
      const response = await fetch(base + "/projects/" + encodeURIComponent(project.id) + "/chapters", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ title: chapterTitle })
      });
      const result = await response.json().catch(() => ({})) as Chapter & { error?: string };
      const firstDraft = result.drafts?.[0];
      if (!response.ok || !firstDraft) throw new Error(result.error || "The chapter could not be created.");
      router.push(
        "/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(project.id) +
        "?chapter=" + encodeURIComponent(result.id) + "&draft=" + encodeURIComponent(firstDraft.id)
      );
      router.refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The chapter could not be created.");
    } finally {
      setBusy(false);
    }
  }

  async function addDraft(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!chapter || !newDraftName.trim() || busy) return;
    if (dirty && !(await saveDraft())) return;
    setBusy(true);
    setError("");
    try {
      const response = await fetch(
        base + "/projects/" + encodeURIComponent(project.id) + "/chapters/" + encodeURIComponent(chapter.id) + "/drafts",
        {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ name: newDraftName, sourceDraftId: draft.id })
        }
      );
      const result = await response.json().catch(() => ({})) as Draft & { error?: string };
      if (!response.ok || !result.id) throw new Error(result.error || "The draft could not be created.");
      router.push(
        "/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(project.id) +
        "?chapter=" + encodeURIComponent(chapter.id) + "&draft=" + encodeURIComponent(result.id)
      );
      router.refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The draft could not be created.");
    } finally {
      setBusy(false);
    }
  }

  async function restoreRevision(revision: Revision) {
    if (busy || !window.confirm(
      "Restore version " + revision.version + (dirty
        ? "? Unsaved text will be discarded; the current saved draft will remain in history."
        : "? The current draft will remain in history.")
    )) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const response = await fetch(
        base + "/drafts/" + encodeURIComponent(draft.id) + "/revisions/" + revision.version + "/restore",
        {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ expectedVersion: draft.version })
        }
      );
      const result = await response.json().catch(() => ({})) as Draft & { error?: string };
      if (!response.ok) throw new Error(result.error || "The revision could not be restored.");
      setDraft(result);
      setName(result.name);
      setBody(result.body);
      setNotice("Restored as version " + result.version);
      await loadRevisions(draft.id);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The revision could not be restored.");
    } finally {
      setBusy(false);
    }
  }

  async function copyDraft() {
    try {
      await navigator.clipboard.writeText(body);
      setNotice("Draft text copied.");
    } catch {
      setError("Clipboard access is unavailable in this browser.");
    }
  }

  function editorKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      void saveDraft();
    }
  }

  if (!chapter) return null;

  return (
    <main className={styles.page + (focusMode ? " " + styles.focused : "")}>
      {!focusMode && (
        <header className={styles.topbar}>
          <Link className={styles.brand} href="/" onClick={guardNavigation} aria-label="Back to worlds">v</Link>
          <nav className={styles.breadcrumbs} aria-label="Breadcrumb">
            <Link href={"/worlds/" + encodeURIComponent(worldSlug)} onClick={guardNavigation}>World</Link>
            <span>/</span>
            <Link href={"/worlds/" + encodeURIComponent(worldSlug) + "/quill"} onClick={guardNavigation}>Quill</Link>
            <span>/</span>
            <strong>{project.name}</strong>
          </nav>
          <div className={styles.topActions}>
            <span className={styles.connection}><i /> Private draft</span>
            <button type="button" className={styles.quietButton} onClick={() => setFocusMode(true)}>Focus mode</button>
            <button type="button" className={styles.saveButton} onClick={() => void saveDraft()} disabled={!dirty || busy}>
              {busy ? "Working…" : "Save draft"}
            </button>
          </div>
        </header>
      )}

      <div className={styles.layout}>
        {!focusMode && (
          <aside className={styles.chapterRail} aria-label="Chapters and drafts">
            <div className={styles.railHeading}>
              <span className="eyebrow">STORY</span>
              <h1>{project.name}</h1>
              {project.description && <p>{project.description}</p>}
            </div>
            <div className={styles.chapterListHeading}>
              <span>Chapters <b>{project.chapters.length.toString().padStart(2, "0")}</b></span>
            </div>
            <nav className={styles.chapterList}>
              {project.chapters.map((item, index) => (
                <section key={item.id} className={styles.chapterItem}>
                  <Link
                    className={item.id === chapter.id ? styles.chapterActive : styles.chapterLink}
                    href={"/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(project.id) + "?chapter=" + item.id}
                    onClick={guardNavigation}
                  >
                    <span>{String(index + 1).padStart(2, "0")}</span>{item.title}
                  </Link>
                  <div className={styles.draftList}>
                    {item.drafts.map((itemDraft) => (
                      <Link
                        className={itemDraft.id === draft.id ? styles.draftActive : styles.draftLink}
                        href={"/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(project.id) + "?chapter=" + item.id + "&draft=" + itemDraft.id}
                        onClick={guardNavigation}
                        key={itemDraft.id}
                      >
                        <span className={styles.draftMark} />{itemDraft.name}
                        <small>{itemDraft.wordCount.toLocaleString()} words</small>
                      </Link>
                    ))}
                  </div>
                </section>
              ))}
            </nav>
            <form className={styles.inlineCreate} onSubmit={addChapter}>
              <label htmlFor="quill-chapter-title">New chapter</label>
              <input id="quill-chapter-title" value={chapterTitle} onChange={(event) => setChapterTitle(event.target.value)} maxLength={120} placeholder="Chapter title" />
              <button type="submit" disabled={busy || !chapterTitle.trim()}>Add chapter <span aria-hidden="true">+</span></button>
            </form>
            <Link className={styles.backToWorld} href={"/worlds/" + encodeURIComponent(worldSlug)} onClick={guardNavigation}>← Back to world</Link>
          </aside>
        )}

        <section className={styles.writingColumn} aria-label="Writing editor">
          <div className={styles.editorBar}>
            <div className={styles.editorLocation}>
              <span className="eyebrow">CHAPTER {String(chapter.position + 1).padStart(2, "0")}</span>
              <strong>{chapter.title}</strong>
              {focusMode && <button type="button" className={styles.exitFocus} onClick={() => setFocusMode(false)}>Exit focus</button>}
            </div>
            <div className={styles.editorStatus} aria-live="polite">
              {dirty ? <span className={styles.unsaved}>Unsaved changes</span> : <span>{notice || "Saved · version " + draft.version}</span>}
            </div>
          </div>

          <form className={styles.editorForm} onSubmit={saveDraft}>
            <label className={styles.draftNameLabel} htmlFor="quill-draft-name">DRAFT TITLE</label>
            <input id="quill-draft-name" className={styles.draftName} value={name} onChange={(event) => setName(event.target.value)} maxLength={80} disabled={busy} />
            <label className={styles.bodyLabel} htmlFor="quill-draft-body">Your story</label>
            <textarea
              id="quill-draft-body"
              className={styles.prose}
              value={body}
              onChange={(event) => setBody(event.target.value)}
              onKeyDown={editorKeyDown}
              maxLength={500000}
              placeholder="The first line can begin anywhere…"
              spellCheck
              disabled={busy}
            />
            <div className={styles.editorFooter}>
              <span>Plain text · Rich-text formatting is not wired yet</span>
              <button type="submit" className={styles.saveButton} disabled={!dirty || busy}>{busy ? "Saving…" : "Save changes"}</button>
            </div>
          </form>
          {(error || notice) && <p className={error ? styles.error : styles.notice} role={error ? "alert" : "status"}>{error || notice}</p>}
          {error.includes("copy it before reloading") && (
            <div className={styles.conflictActions}>
              <button type="button" onClick={() => void copyDraft()}>Copy my text</button>
              <button type="button" onClick={() => window.location.reload()}>Reload server version</button>
            </div>
          )}
        </section>

        {!focusMode && (
          <aside className={styles.inspector} aria-label="Draft details and history">
            <div className={styles.inspectorHeading}><span className="eyebrow">MANUSCRIPT</span><h2>Draft details</h2></div>
            <dl className={styles.stats}>
              <div><dt>Words</dt><dd>{wordCount.toLocaleString()}</dd></div>
              <div><dt>Characters</dt><dd>{body.length.toLocaleString()}</dd></div>
              <div><dt>Reading time</dt><dd>{readingMinutes} min</dd></div>
              <div><dt>Version</dt><dd>{draft.version}</dd></div>
            </dl>
            <form className={styles.newDraftForm} onSubmit={addDraft}>
              <label htmlFor="quill-new-draft">Create another draft</label>
              <input id="quill-new-draft" value={newDraftName} onChange={(event) => setNewDraftName(event.target.value)} maxLength={80} placeholder="e.g. Alternate opening" />
              <button type="submit" disabled={busy || !newDraftName.trim()}>Branch current draft</button>
            </form>
            <section className={styles.history}>
              <div className={styles.historyHeading}><h3>Revision history</h3><span>{revisions.length.toString().padStart(2, "0")}</span></div>
              {revisions.length === 0
                ? <p className={styles.historyEmpty}>Saved changes will appear here. The first save creates a recoverable starting point.</p>
                : revisions.map((revision) => (
                  <article className={styles.revision} key={revision.version}>
                    <div><strong>Version {revision.version}</strong><span>{revision.name} · {revision.wordCount.toLocaleString()} words</span><small>{formatDate(revision.createdAt)}</small></div>
                    <button type="button" onClick={() => void restoreRevision(revision)} disabled={busy}>Restore</button>
                  </article>
                ))}
            </section>
            <p className={styles.historyNote}>Each successful save preserves the previous state. The server keeps the latest 100 revisions for this draft.</p>
          </aside>
        )}
      </div>
    </main>
  );
}
