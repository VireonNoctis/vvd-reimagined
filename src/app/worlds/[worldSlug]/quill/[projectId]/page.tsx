import { notFound, redirect } from "next/navigation";
import { QuillEditor } from "@/components/quill/quill-editor";
import { apiConfigured, apiRequest, requireAccount } from "@/server/api";

type Props = {
  params: Promise<{ worldSlug: string; projectId: string }>;
  searchParams: Promise<{ chapter?: string | string[]; draft?: string | string[] }>;
};

type QuillProject = {
  id: string;
  name: string;
  description: string;
  chapters: Array<{
    id: string;
    title: string;
    position: number;
    version: number;
    drafts: Array<{ id: string; name: string; version: number; wordCount: number; updatedAt: string }>;
  }>;
};
type QuillDraft = {
  id: string;
  chapterId: string;
  name: string;
  body: string;
  version: number;
  wordCount: number;
  updatedAt: string;
};
type Revision = { version: number; name: string; wordCount: number; createdAt: string };

function first(value?: string | string[]) {
  return Array.isArray(value) ? value[0] : value;
}

export default async function QuillEditorPage({ params, searchParams }: Props) {
  if (!apiConfigured) redirect("/");
  await requireAccount();
  const [{ worldSlug, projectId }, query] = await Promise.all([params, searchParams]);
  const base = "/v1/worlds/" + encodeURIComponent(worldSlug) + "/quill";
  const project = await apiRequest<QuillProject>(base + "/projects/" + encodeURIComponent(projectId));
  const chapterId = first(query.chapter);
  const chapter = project.chapters.find((item) => item.id === chapterId) ?? project.chapters[0];
  if (!chapter) notFound();

  const requestedDraftId = first(query.draft);
  const selectedDraft = chapter.drafts.find((item) => item.id === requestedDraftId) ?? chapter.drafts[0];
  if (!selectedDraft) notFound();

  const [draft, revisions] = await Promise.all([
    apiRequest<QuillDraft>(base + "/drafts/" + encodeURIComponent(selectedDraft.id)),
    apiRequest<Revision[]>(base + "/drafts/" + encodeURIComponent(selectedDraft.id) + "/revisions")
  ]);

  return (
    <QuillEditor
      key={draft.id}
      worldSlug={worldSlug}
      project={project}
      activeChapterId={chapter.id}
      initialDraft={draft}
      initialRevisions={revisions}
    />
  );
}
