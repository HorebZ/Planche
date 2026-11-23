import { DependencyKanban, type DependencyKanbanCard } from "@/components/ui/dependency-kanban";
import { Section } from "../kit";

const sample: DependencyKanbanCard[] = [
  {
    id: "closed",
    card: { kind: "issue", state: "closed", title: "Publish the API", labels: [], assignees: [] },
    classification: { status: "closed" },
  },
  {
    id: "unknown",
    card: {
      kind: "issue",
      state: "open",
      title: "Review rollout access",
      labels: [],
      assignees: [],
    },
    classification: { status: "unverified" },
  },
  {
    id: "blocked",
    card: { kind: "issue", state: "open", title: "Deploy the web app", labels: [], assignees: [] },
    classification: { status: "blocked", open_blockers: 2 },
  },
  {
    id: "assigned",
    card: {
      kind: "issue",
      state: "open",
      title: "Update the changelog",
      labels: [],
      assignees: [],
    },
    classification: { status: "assigned", assignees: 1 },
  },
  {
    id: "available",
    card: {
      kind: "issue",
      state: "open",
      title: "Write the upgrade guide",
      labels: [],
      assignees: [],
    },
    classification: { status: "available" },
  },
  {
    id: "draft",
    card: { kind: "issue", state: "draft", title: "Next release", labels: [], assignees: [] },
    classification: { status: "not_applicable" },
  },
];

export function DependencyKanbanPreview() {
  return (
    <Section
      id="dependency-kanban"
      title="Dependency kanban"
    >
      {() => (
        <div className="h-72">
          <DependencyKanban
            cards={sample}
            checking={false}
            selected={null}
            onSelect={() => {}}
            onOpen={() => {}}
          />
        </div>
      )}
    </Section>
  );
}
