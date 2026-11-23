import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, Link2Off } from "lucide-react";
import { type ReactNode, useId } from "react";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Field, Input } from "@/components/ui/input";
import type { RelatedIssue, SubIssueCandidate, SubIssues } from "@/ipc/bindings.types";

function issueLabel(issue: RelatedIssue) {
  return `${issue.repository} #${issue.number}`;
}

function IssueLink({ issue, onOpen }: { issue: RelatedIssue; onOpen: (url: string) => void }) {
  return (
    <a
      href={issue.url}
      className="min-w-0 break-words text-sm hover:underline"
      onClick={(event) => {
        event.preventDefault();
        onOpen(issue.url);
      }}
    >
      <span className="text-fg-3">{issueLabel(issue)}</span> {issue.title}
    </a>
  );
}

export function SubIssuesSection({
  expanded,
  onToggle,
  summary,
  children,
}: {
  expanded: boolean;
  onToggle: () => void;
  summary?: SubIssues | null;
  children: ReactNode;
}) {
  const id = useId();
  const Chevron = expanded ? ChevronDown : ChevronRight;

  return (
    <section
      aria-label="Sub-issues"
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
          Sub-issues
          {summary && summary.total > 0 && (
            <span className="text-fg-3 tabular-nums">
              {summary.completed}/{summary.total}
            </span>
          )}
        </Button>
      </h2>
      <div
        id={id}
        hidden={!expanded}
        className="space-y-3"
      >
        {children}
      </div>
    </section>
  );
}

export function SubIssueList({
  parent,
  issues,
  total,
  hasMore,
  loadingMore,
  editable,
  busy,
  onMore,
  onOpen,
  onMove,
  onDetach,
  actions,
}: {
  parent: RelatedIssue | null;
  issues: RelatedIssue[];
  total: number;
  hasMore: boolean;
  loadingMore?: boolean;
  editable: boolean;
  busy: boolean;
  onMore: () => void;
  onOpen: (url: string) => void;
  onMove: (issue: RelatedIssue, anchor: RelatedIssue, before: boolean) => void;
  onDetach: (issue: RelatedIssue) => void;
  actions?: ReactNode;
}) {
  return (
    <>
      <p className="flex flex-wrap items-baseline gap-2 text-sm">
        <span className="text-fg-3">Parent</span>
        {parent ? (
          <IssueLink
            issue={parent}
            onOpen={onOpen}
          />
        ) : (
          <span>No visible parent</span>
        )}
      </p>
      {issues.length ? (
        <ol
          aria-label="Child issues"
          className="divide-y divide-line"
        >
          {issues.map((issue, index) => (
            <li
              key={issue.id}
              className="flex min-w-0 items-center justify-between gap-2 py-1.5"
            >
              <IssueLink
                issue={issue}
                onOpen={onOpen}
              />
              {editable && (
                <div className="flex shrink-0 gap-0.5">
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Move ${issueLabel(issue)} up`}
                    disabled={busy || index === 0}
                    onClick={() => onMove(issue, issues[index - 1], true)}
                  >
                    <ArrowUp />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Move ${issueLabel(issue)} down`}
                    disabled={busy || index === issues.length - 1}
                    onClick={() => onMove(issue, issues[index + 1], false)}
                  >
                    <ArrowDown />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`Detach ${issueLabel(issue)}`}
                    disabled={busy}
                    onClick={() => onDetach(issue)}
                  >
                    <Link2Off />
                  </Button>
                </div>
              )}
            </li>
          ))}
        </ol>
      ) : !total && !hasMore ? (
        <p className="text-fg-3 text-sm">No visible sub-issues</p>
      ) : null}
      {!hasMore && total > issues.length && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Some sub-issues are unavailable with your GitHub access.
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {hasMore && (
          <Button
            variant="ghost"
            size="sm"
            disabled={loadingMore || busy}
            onClick={onMore}
          >
            {loadingMore ? "Loading sub-issues…" : "Load more sub-issues"}
          </Button>
        )}
        {editable ? actions : null}
      </div>
      {busy && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Waiting for GitHub…
        </p>
      )}
    </>
  );
}

export function SubIssuePickerForm({
  url,
  onUrlChange,
  candidate,
  parent,
  pending,
  error,
  onLookup,
  onAttach,
}: {
  url: string;
  onUrlChange: (url: string) => void;
  candidate?: SubIssueCandidate;
  parent: string;
  pending: boolean;
  error?: string;
  onLookup: () => void;
  onAttach: () => void;
}) {
  const id = useId();
  const replacement = candidate?.parent && candidate.parent.id !== parent ? candidate.parent : null;
  const conflict =
    candidate?.issue.id === parent
      ? "An issue cannot be its own sub-issue."
      : candidate?.parent?.id === parent
        ? "This issue is already attached to this parent."
        : null;

  return (
    <>
      <DialogHeader>
        <DialogTitle>Add existing sub-issue</DialogTitle>
        <DialogDescription>Use the GitHub issue URL to review the relationship.</DialogDescription>
      </DialogHeader>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (!pending && url.trim()) {
            onLookup();
          }
        }}
      >
        <Field>
          <label
            htmlFor={id}
            className="text-fg-2 text-sm"
          >
            Issue URL
          </label>
          <Input
            id={id}
            className="w-full"
            value={url}
            onChange={(event) => onUrlChange(event.target.value)}
            required
            disabled={pending}
            spellCheck={false}
          />
        </Field>
        {candidate && (
          <p className="break-words text-sm">
            {issueLabel(candidate.issue)} {candidate.issue.title}
          </p>
        )}
        {replacement && (
          <p className="break-words text-fg-2 text-sm">
            This issue is currently attached to {issueLabel(replacement)} {replacement.title}.
            Replacing the parent removes that relationship.
          </p>
        )}
        {(error || conflict) && (
          <p
            role="alert"
            className="text-danger text-sm"
          >
            {error || conflict}
          </p>
        )}
        <DialogFooter>
          <Button
            type="submit"
            variant="secondary"
            disabled={pending || !url.trim()}
          >
            {pending && !candidate ? "Looking up…" : "Find issue"}
          </Button>
          {candidate && !conflict && (
            <Button
              type="button"
              variant={replacement ? "danger" : "primary"}
              disabled={pending}
              onClick={onAttach}
            >
              {replacement ? "Replace parent" : "Attach sub-issue"}
            </Button>
          )}
        </DialogFooter>
      </form>
    </>
  );
}
