"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState, type FormEvent } from "react";
import styles from "./quill.module.css";

type ProjectSummary = {
  id: string;
  name: string;
  description: string;
  chapterCount: number;
  updatedAt: string;
};
type CreatedProject = {
  id: string;
  chapters: Array<{ id: string; drafts: Array<{ id: string }> }>;
};

export function QuillProjects({ worldSlug, projects }: { worldSlug: string; projects: ProjectSummary[] }) {
  const router = useRouter();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [chapterTitle, setChapterTitle] = useState("Chapter 1");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function createProject(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const response = await fetch(
        "/api/v1/worlds/" + encodeURIComponent(worldSlug) + "/quill/projects",
        {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ name, description, firstChapterTitle: chapterTitle })
        }
      );
      const result = await response.json().catch(() => ({})) as CreatedProject & { error?: string };
      const chapter = result.chapters?.[0];
      const draft = chapter?.drafts?.[0];
      if (!response.ok || !chapter || !draft) {
        throw new Error(result.error || "The story could not be created.");
      }
      router.push(
        "/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(result.id) +
        "?chapter=" + encodeURIComponent(chapter.id) + "&draft=" + encodeURIComponent(draft.id)
      );
      router.refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The story could not be created.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="archive-content">
      <span className="eyebrow">THE WRITING ROOM</span>
      <h1>Quill</h1>
      <p>Stories live alongside the world they belong to. Each chapter can hold its own drafts without splitting the underlying world records.</p>

      <form className={styles.createForm} onSubmit={createProject}>
        <div className={styles.formHeading}>
          <div><span className="eyebrow">NEW STORY</span><h2>Begin with a title.</h2></div>
          <span className={styles.formMark}>Q</span>
        </div>
        <label>Story title
          <input value={name} onChange={(event) => setName(event.target.value)} maxLength={120} required placeholder="A name for this story" />
        </label>
        <label>First chapter
          <input value={chapterTitle} onChange={(event) => setChapterTitle(event.target.value)} maxLength={120} required />
        </label>
        <label>Notes
          <textarea value={description} onChange={(event) => setDescription(event.target.value)} maxLength={2000} rows={2} placeholder="Optional context for this story" />
        </label>
        {error && <p className="auth-error" role="alert">{error}</p>}
        <button className="auth-submit" type="submit" disabled={busy || !name.trim()}>
          {busy ? "Creating…" : "Create story"} <span aria-hidden="true">↗</span>
        </button>
      </form>

      <div className={styles.projectHeading}>
        <div><span className="eyebrow">YOUR STORIES</span><h2>In progress <span>{projects.length.toString().padStart(2, "0")}</span></h2></div>
      </div>
      {projects.length === 0
        ? <div className="archive-empty"><h2>No stories yet.</h2><p>Create a story above to open the writing workspace.</p></div>
        : <div className={styles.projectList}>
            {projects.map((project) => (
              <Link className={styles.projectRow} href={"/worlds/" + encodeURIComponent(worldSlug) + "/quill/" + encodeURIComponent(project.id)} key={project.id}>
                <span className={styles.projectIndex}>Q</span>
                <span className={styles.projectCopy}>
                  <strong>{project.name}</strong>
                  <span>{project.description || "A story in this world"}</span>
                </span>
                <span className={styles.projectMeta}>{project.chapterCount} {project.chapterCount === 1 ? "chapter" : "chapters"}</span>
                <span className={styles.projectArrow} aria-hidden="true">↗</span>
              </Link>
            ))}
          </div>}
      <Link className="text-link archive-back-link" href={"/worlds/" + encodeURIComponent(worldSlug)}>← Return to the world</Link>
    </section>
  );
}
