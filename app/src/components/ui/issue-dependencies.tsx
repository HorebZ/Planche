import { ChevronDown, ChevronRight } from "lucide-react";
import { type ReactNode, useId } from "react";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { StatusChip } from "@/components/ui/status";
import type { DependencyIssue } from "@/ipc/bindings.types";

export function DependenciesSection({
  expanded,
  onToggle,
  children,
}: {
  expanded: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const id = useId();
  const Chevron = expanded ? ChevronDown : ChevronRight;
  return (
    <section
      aria-label="Dependencies"
      className="mt-7 space-y-3 border-line border-t pt-4"
    >
      <h2>
        <Button
          variant="ghost"
          aria-expanded={expanded}
          aria-controls={id}
          onClick={onToggle}
        >
          <Chevron />
          Dependencies
        </Button>
      </h2>
      <div
        id={id}
        hidden={!expanded}
        className="space-y-5"
      >
        {children}
      </div>
    </section>
  );
}

function IssueReference({
  entry,
  onOpen,
}: {
  entry: DependencyIssue;
  onOpen?: (url: string) => void;
}) {
  const { issue, state } = entry;
  return (
    <div className="min-w-0 flex-1 space-y-1">
      <div className="flex flex-wrap items-center gap-x-2 text-fg-3 text-xs">
        <span>
          {issue.repository} #{issue.number}
        </span>
        <StatusChip
          status={state === "open" ? "todo" : "done"}
          label={state === "open" ? "Open" : "Closed"}
        />
      </div>
      {onOpen ? (
        <a
          href={issue.url}
          className="block break-words text-sm hover:underline"
          onClick={(event) => {
            event.preventDefault();
            onOpen(issue.url);
          }}
        >
          {issue.title}
        </a>
      ) : (
        <p className="break-words text-sm">{issue.title}</p>
      )}
    </div>
  );
}

export function DependencyList({
  title,
  entries,
  unavailable,
  loading,
  hasMore,
  loadingMore,
  error,
  onMore,
  onOpen,
  onRemove,
  canRemove,
  busy,
  actions,
}: {
  title: string;
  entries: DependencyIssue[];
  unavailable: boolean;
  loading: boolean;
  hasMore: boolean;
  loadingMore: boolean;
  error?: string;
  onMore: () => void;
  onOpen: (url: string) => void;
  onRemove: (entry: DependencyIssue) => void;
  canRemove: (entry: DependencyIssue) => boolean;
  busy: boolean;
  actions?: ReactNode;
}) {
  return (
    <section
      aria-label={title}
      className="space-y-2"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="font-medium text-sm">{title}</h3>
        {actions}
      </div>
      {error && (
        <p
          role="alert"
          className="text-danger text-sm"
        >
          {error}
        </p>
      )}
      {loading && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Loading dependencies…
        </p>
      )}
      {unavailable && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Some dependencies are unavailable with your GitHub access.
        </p>
      )}
      {!entries.length && !unavailable && !loading && !error && !hasMore && (
        <p className="text-fg-3 text-sm">No dependencies in this direction.</p>
      )}
      {entries.length > 0 && (
        <ul
          aria-label={`${title} issues`}
          className="divide-y divide-line"
        >
          {entries.map((entry) => (
            <li
              key={entry.issue.id}
              className="flex items-center gap-3 py-2"
            >
              <IssueReference
                entry={entry}
                onOpen={onOpen}
              />
              {canRemove(entry) && (
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={`Remove dependency with ${entry.issue.repository} #${entry.issue.number}`}
                  disabled={busy}
                  onClick={() => onRemove(entry)}
                >
                  Remove link
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      {hasMore && (
        <Button
          size="sm"
          variant="secondary"
          disabled={loadingMore}
          onClick={onMore}
        >
          {loadingMore ? "Loading…" : `Load more ${title.toLowerCase()}`}
        </Button>
      )}
    </section>
  );
}

export function DependencyPicker({
  title,
  repository,
  query,
  results,
  pending,
  error,
  onRepository,
  onQuery,
  onSearch,
  onAdd,
  canAdd,
}: {
  title: string;
  repository: string;
  query: string;
  results?: DependencyIssue[];
  pending: boolean;
  error?: string;
  onRepository: (value: string) => void;
  onQuery: (value: string) => void;
  onSearch: () => void;
  onAdd: (entry: DependencyIssue) => void;
  canAdd: (entry: DependencyIssue) => boolean;
}) {
  const useUrl = /^https?:/i.test(query.trim());
  return (
    <>
      <DialogHeader>
        <DialogTitle>{title}</DialogTitle>
        <DialogDescription>Search a GitHub repository or paste an issue URL.</DialogDescription>
      </DialogHeader>
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (!pending && query.trim() && (useUrl || repository.trim())) {
            onSearch();
          }
        }}
      >
        <Input
          aria-label="GitHub repository"
          placeholder="owner/repository"
          value={repository}
          disabled={useUrl}
          onChange={(event) => onRepository(event.currentTarget.value)}
        />
        <Input
          aria-label="Issue URL, number or title"
          placeholder="Issue URL, number or title"
          value={query}
          onChange={(event) => onQuery(event.currentTarget.value)}
        />
        <Button
          type="submit"
          size="sm"
          variant="secondary"
          disabled={pending || !query.trim() || (!useUrl && !repository.trim())}
        >
          Find issues
        </Button>
      </form>
      {error && (
        <p
          role="alert"
          className="text-danger text-sm"
        >
          {error}
        </p>
      )}
      {results?.length === 0 && <p className="text-fg-3 text-sm">No accessible issues found.</p>}
      {results && results.length > 0 && (
        <ul
          aria-label="Matching issues"
          className="max-h-[40vh] divide-y divide-line overflow-y-auto"
        >
          {results.map((entry) => (
            <li
              key={entry.issue.id}
              className="flex items-center gap-3 py-2"
            >
              <IssueReference entry={entry} />
              {canAdd(entry) ? (
                <Button
                  size="sm"
                  disabled={pending}
                  aria-label={`Add ${entry.issue.repository} #${entry.issue.number}`}
                  onClick={() => onAdd(entry)}
                >
                  Add
                </Button>
              ) : (
                <span className="text-fg-3 text-xs">Unavailable</span>
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
