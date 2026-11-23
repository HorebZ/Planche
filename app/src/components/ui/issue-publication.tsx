import { ArrowUpRight } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Field, Input, Textarea } from "@/components/ui/input";
import type { PublicationOutcome } from "@/ipc/bindings.types";

export type IssuePublicationFields = { repository: string; title: string; body: string };

export function IssuePublicationForm({
  converting = false,
  subIssue = false,
  fields,
  onFieldsChange,
  busy = false,
  outcome,
  error,
  canAdd = false,
  onSubmit,
  onAdd,
  onClear,
  onOpenGitHub,
}: {
  converting?: boolean;
  subIssue?: boolean;
  fields: IssuePublicationFields;
  onFieldsChange: (fields: IssuePublicationFields) => void;
  busy?: boolean;
  outcome?: PublicationOutcome | null;
  error?: string;
  canAdd?: boolean;
  onSubmit: () => void;
  onAdd: () => void;
  onClear: () => void;
  onOpenGitHub: (url: string) => void;
}) {
  const id = useId();
  const published =
    outcome?.status === "published" || outcome?.status === "add_failed" ? outcome.issue : null;
  const problem = outcome && outcome.status !== "published" ? outcome.message : null;
  const formUrl = outcome?.status === "refused" ? outcome.github_url : null;
  const submitLabel = converting ? "Convert draft" : subIssue ? "Create sub-issue" : "Create issue";
  const action = converting || subIssue ? submitLabel : "New GitHub issue";

  return (
    <>
      <DialogHeader>
        <DialogTitle>{action}</DialogTitle>
        <DialogDescription>
          {converting
            ? "Create an issue from this draft and keep its Project fields."
            : "Choose a repository for the issue."}
        </DialogDescription>
      </DialogHeader>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy && !published && outcome?.status !== "uncertain") {
            onSubmit();
          }
        }}
      >
        {!published && (
          <>
            <Field>
              <label
                className="text-fg-2 text-sm"
                htmlFor={`${id}-repository`}
              >
                Repository
              </label>
              <Input
                id={`${id}-repository`}
                className="w-full"
                placeholder="owner/repository"
                value={fields.repository}
                onChange={(event) => onFieldsChange({ ...fields, repository: event.target.value })}
                required
                disabled={busy || outcome?.status === "uncertain"}
                spellCheck={false}
                autoComplete="off"
              />
            </Field>
            {!converting && (
              <>
                <Field>
                  <label
                    className="text-fg-2 text-sm"
                    htmlFor={`${id}-title`}
                  >
                    Title
                  </label>
                  <Input
                    id={`${id}-title`}
                    className="w-full"
                    value={fields.title}
                    onChange={(event) => onFieldsChange({ ...fields, title: event.target.value })}
                    required
                    disabled={busy || outcome?.status === "uncertain"}
                  />
                </Field>
                <Field>
                  <label
                    className="text-fg-2 text-sm"
                    htmlFor={`${id}-body`}
                  >
                    Description
                  </label>
                  <Textarea
                    id={`${id}-body`}
                    value={fields.body}
                    onChange={(event) => onFieldsChange({ ...fields, body: event.target.value })}
                    disabled={busy || outcome?.status === "uncertain"}
                  />
                </Field>
              </>
            )}
          </>
        )}
        {published && (
          <div
            role="status"
            className="flex flex-col items-start gap-2"
          >
            <p className="text-sm">
              {outcome?.status === "published" && outcome.added
                ? "Issue added to the Project."
                : "GitHub issue confirmed."}
            </p>
            <Button
              asChild
              variant="secondary"
            >
              <a
                href={published.url}
                onClick={(event) => {
                  event.preventDefault();
                  onOpenGitHub(published.url);
                }}
              >
                Open issue on GitHub <ArrowUpRight />
              </a>
            </Button>
          </div>
        )}
        {busy && (
          <p
            role="status"
            className="text-fg-3 text-sm"
          >
            Waiting for GitHub…
          </p>
        )}
        {(error || problem) && (
          <p
            role="alert"
            className="break-words text-danger text-sm"
          >
            {error || problem}
          </p>
        )}
        {formUrl && (
          <Button
            asChild
            variant="secondary"
          >
            <a
              href={formUrl}
              onClick={(event) => {
                event.preventDefault();
                onOpenGitHub(formUrl);
              }}
            >
              Open issue form on GitHub <ArrowUpRight />
            </a>
          </Button>
        )}
        <DialogFooter>
          {published ? (
            <>
              <Button
                type="button"
                variant="secondary"
                disabled={busy}
                onClick={onClear}
              >
                Done
              </Button>
              {canAdd &&
                (outcome?.status === "add_failed" ||
                  (outcome?.status === "published" && !outcome.added)) && (
                  <Button
                    type="button"
                    disabled={busy}
                    onClick={onAdd}
                  >
                    {outcome?.status === "add_failed"
                      ? "Retry adding to Project"
                      : "Add to Project"}
                  </Button>
                )}
            </>
          ) : outcome?.status === "uncertain" ? (
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              onClick={onClear}
            >
              I checked GitHub
            </Button>
          ) : (
            <Button
              type="submit"
              disabled={busy || !fields.repository.trim() || (!converting && !fields.title.trim())}
            >
              {submitLabel}
            </Button>
          )}
        </DialogFooter>
      </form>
    </>
  );
}
