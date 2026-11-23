import { Circle, CircleCheck, CircleHelp, Lock, Minus, UserRound } from "lucide-react";
import { BoardColumn, BoardColumnScroll } from "@/components/ui/board-column";
import { Button } from "@/components/ui/button";
import type { DisplayProperty } from "@/components/ui/display-menu";
import { IssueCard, type IssueCardData } from "@/components/ui/issue-card";
import type { DependencyStatus } from "@/ipc/bindings.types";

type Classification = DependencyStatus | { status: "not_applicable" };
export type DependencyKanbanCard = {
  id: string;
  card: IssueCardData;
  classification: Classification;
};

const columns = [
  {
    id: "closed",
    name: "Closed",
    icon: CircleCheck,
    description: "GitHub marks the issue closed.",
  },
  {
    id: "unverified",
    name: "To verify",
    icon: CircleHelp,
    description: "The issue or its blockers could not be fully verified.",
  },
  { id: "blocked", name: "Blocked", icon: Lock, description: "At least one blocker is open." },
  {
    id: "assigned",
    name: "Assigned",
    icon: UserRound,
    description: "Open and unblocked, with an assignee.",
  },
  {
    id: "available",
    name: "Available",
    icon: Circle,
    description: "Open and unblocked, with no assignee.",
  },
  {
    id: "not_applicable",
    name: "Not applicable",
    icon: Minus,
    description: "Drafts and pull requests.",
  },
] as const;

function reason(classification: Classification, description: string) {
  if (classification.status === "blocked") {
    const count = classification.open_blockers;
    return `${count} open blocker${count === 1 ? "" : "s"}`;
  }

  if (classification.status === "assigned") {
    const count = classification.assignees;
    return `${count} assignee${count === 1 ? "" : "s"} · No open blockers`;
  }

  return description;
}

export function DependencyKanban({
  cards,
  selected,
  hiddenProperties,
  checking,
  warning,
  onRetry,
  onSelect,
  onOpen,
}: {
  cards: DependencyKanbanCard[];
  selected: string | null;
  hiddenProperties?: DisplayProperty[];
  checking: boolean;
  warning?: string;
  onRetry?: () => void;
  onSelect: (id: string) => void;
  onOpen: (id: string) => void;
}) {
  return (
    <section
      aria-label="Dependency kanban"
      className="flex h-full min-h-0 flex-col gap-2"
    >
      <div className="flex shrink-0 flex-wrap items-start gap-x-4 gap-y-1 px-4 pt-2 text-xs">
        <details>
          <summary className="cursor-pointer text-fg-3">Dependency legend</summary>
          <dl className="space-y-1 py-2">
            {columns.map(({ id, name, description }) => (
              <div
                key={id}
                className="flex flex-wrap gap-x-2"
              >
                <dt className="font-medium">{name}</dt>
                <dd className="text-fg-3">{description}</dd>
              </div>
            ))}
          </dl>
        </details>
        {checking && (
          <p
            role="status"
            className="text-fg-3"
          >
            Checking dependencies…
          </p>
        )}
        {warning && (
          <div className="flex flex-wrap items-center gap-1 text-fg-3">
            <p role="status">{warning}</p>
            {onRetry && (
              <Button
                variant="ghost"
                size="sm"
                disabled={checking}
                onClick={onRetry}
              >
                Retry verification
              </Button>
            )}
          </div>
        )}
      </div>
      <div
        data-slot="dependency-kanban"
        className="flex min-h-0 flex-1 gap-2.5 overflow-x-auto px-3 pb-3"
      >
        {columns.map(({ id, name, icon: Icon, description }) => {
          const entries = cards.filter((entry) => entry.classification.status === id);
          return (
            <BoardColumn
              key={id}
              status="todo"
              marker={
                <Icon
                  className="size-4 text-fg-3"
                  aria-hidden
                />
              }
              name={name}
              count={entries.length}
              aria-label={name}
              className="h-full"
            >
              <BoardColumnScroll>
                <ul
                  aria-label={`${name} cards`}
                  className="flex flex-col gap-3"
                >
                  {entries.map((entry) => (
                    <li
                      key={entry.id}
                      className="space-y-1"
                    >
                      <IssueCard
                        {...entry.card}
                        blockedBy={0}
                        blocking={0}
                        hiddenProperties={hiddenProperties}
                        selected={entry.id === selected}
                        data-item-id={entry.id}
                        role="button"
                        aria-label={`Open ${entry.card.title}`}
                        aria-describedby={`dependency-reason-${entry.id}`}
                        onClick={() => onOpen(entry.id)}
                        onFocus={() => onSelect(entry.id)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            event.stopPropagation();
                            onOpen(entry.id);
                          }
                        }}
                      />
                      <p
                        id={`dependency-reason-${entry.id}`}
                        className="px-1 text-fg-3 text-xs"
                      >
                        {reason(entry.classification, description)}
                      </p>
                    </li>
                  ))}
                </ul>
                {entries.length === 0 && <p className="p-3 text-fg-3 text-xs">No cards</p>}
              </BoardColumnScroll>
            </BoardColumn>
          );
        })}
      </div>
    </section>
  );
}
