import Link from "next/link";
import { redirect } from "next/navigation";
import { QuillProjects } from "@/components/quill/quill-projects";
import { apiConfigured, apiRequest, requireAccount } from "@/server/api";

type Props = { params: Promise<{ worldSlug: string }> };
type QuillProjectSummary = {
  id: string;
  name: string;
  description: string;
  chapterCount: number;
  updatedAt: string;
};

export default async function QuillProjectsPage({ params }: Props) {
  if (!apiConfigured) redirect("/");
  await requireAccount();
  const { worldSlug } = await params;
  const projects = await apiRequest<QuillProjectSummary[]>(
    "/v1/worlds/" + encodeURIComponent(worldSlug) + "/quill/projects"
  );

  return (
    <main className="archive-page">
      <header className="archive-topbar">
        <Link className="brand-mark light-brand" href="/" aria-label="vvd Reimagined home">v</Link>
        <Link className="text-link" href={"/worlds/" + encodeURIComponent(worldSlug)}>Back to world</Link>
      </header>
      <QuillProjects worldSlug={worldSlug} projects={projects} />
      <footer className="auth-footer"><span>QUILL · WRITING</span><span>AN INDEPENDENT RECONSTRUCTION · 2026</span></footer>
    </main>
  );
}
