import { BannerSection } from "./sections/banner";
import { BoardSection } from "./sections/board";
import { ButtonsSection } from "./sections/buttons";
import { ControlsSection } from "./sections/controls";
import { DependencyKanbanPreview } from "./sections/dependency-kanban";
import { IssueDeletionPreview } from "./sections/issue-deletion";
import { IssueDependenciesPreview } from "./sections/issue-dependencies";
import { IssueLabelsPreview } from "./sections/issue-labels";
import { IssuePriorityPreview } from "./sections/issue-priority";
import { IssuePublicationSection } from "./sections/issue-publication";
import { IssueStatePreview } from "./sections/issue-state";
import { MarkdownEditorSection } from "./sections/markdown-editor";
import { OverlaysSection } from "./sections/overlays";
import { ProjectMembershipPreview } from "./sections/project-membership";
import { PullRequestsPreview } from "./sections/pull-requests";
import { ShellSection } from "./sections/shell";
import { SubIssuesPreview } from "./sections/sub-issues";
import { TokensSection } from "./sections/tokens";
import { UpdatesSection } from "./sections/updates";

const sections = [
  { id: "tokens", Component: TokensSection },
  { id: "buttons", Component: ButtonsSection },
  { id: "controls", Component: ControlsSection },
  { id: "banner", Component: BannerSection },
  { id: "overlays", Component: OverlaysSection },
  { id: "issue-publication", Component: IssuePublicationSection },
  { id: "sub-issues", Component: SubIssuesPreview },
  { id: "project-membership", Component: ProjectMembershipPreview },
  { id: "issue-deletion", Component: IssueDeletionPreview },
  { id: "issue-dependencies", Component: IssueDependenciesPreview },
  { id: "dependency-kanban", Component: DependencyKanbanPreview },
  { id: "issue-labels", Component: IssueLabelsPreview },
  { id: "issue-priority", Component: IssuePriorityPreview },
  { id: "issue-state", Component: IssueStatePreview },
  { id: "markdown-editor", Component: MarkdownEditorSection },
  { id: "board", Component: BoardSection },
  { id: "shell", Component: ShellSection },
  { id: "pull-requests", Component: PullRequestsPreview },
  { id: "updates", Component: UpdatesSection },
];

export default function Playground() {
  return (
    <main className="mx-auto flex max-w-[1680px] flex-col gap-10 px-8 py-10">
      <header className="flex items-baseline gap-4">
        <h1 className="font-bold text-2xl">Planche playground</h1>
        <nav className="flex gap-3 font-mono text-fg-3 text-xs">
          {sections.map(({ id }) => (
            <a
              key={id}
              href={`#${id}`}
              className="hover:text-fg"
            >
              {id}
            </a>
          ))}
        </nav>
      </header>
      {sections.map(({ id, Component }) => (
        <Component key={id} />
      ))}
    </main>
  );
}
