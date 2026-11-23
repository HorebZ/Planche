import { Button } from "@/components/ui/button";
import {
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { Field, IssueState, IssueStateTarget, IssueStatusMapping } from "@/ipc/bindings.types";

const targets = {
  open: "Open",
  completed: "Closed as completed",
  not_planned: "Closed as not planned",
} satisfies Record<IssueStateTarget, string>;

function StateError({ error }: { error?: string }) {
  return error ? (
    <p
      role="alert"
      className="text-danger text-sm"
    >
      {error}
    </p>
  ) : null;
}

export function IssueStateContent({
  state,
  submitting,
  error,
  onChange,
}: {
  state: IssueState;
  submitting: boolean;
  error?: string;
  onChange: (target: IssueStateTarget) => void;
}) {
  return (
    <>
      <DialogHeader>
        <DialogTitle>{state === "open" ? "Close GitHub issue" : "Reopen GitHub issue"}</DialogTitle>
        <DialogDescription>
          This changes the issue’s state on GitHub. Project workflows may respond to the change.
        </DialogDescription>
      </DialogHeader>
      <StateError error={error} />
      <DialogFooter>
        <DialogClose asChild>
          <Button variant="secondary">Cancel</Button>
        </DialogClose>
        {state === "open" ? (
          <>
            <Button
              variant="secondary"
              disabled={submitting}
              onClick={() => onChange("not_planned")}
            >
              Close as not planned
            </Button>
            <Button
              disabled={submitting}
              onClick={() => onChange("completed")}
            >
              Close as completed
            </Button>
          </>
        ) : (
          <Button
            disabled={submitting}
            onClick={() => onChange("open")}
          >
            Reopen issue
          </Button>
        )}
      </DialogFooter>
    </>
  );
}

export function IssueStatusMappingContent({
  fields,
  entries,
  loading,
  saving,
  error,
  onChange,
  onSave,
}: {
  fields: Field[];
  entries: IssueStatusMapping[];
  loading: boolean;
  saving: boolean;
  error?: string;
  onChange: (entries: IssueStatusMapping[]) => void;
  onSave: () => void;
}) {
  return (
    <>
      <DialogHeader>
        <DialogTitle>Issue state mapping</DialogTitle>
        <DialogDescription>
          Choose when moving a card into a Project option also opens or closes its GitHub issue.
        </DialogDescription>
      </DialogHeader>
      <StateError error={error} />
      {loading ? (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Loading mappings…
        </p>
      ) : (
        <div className="max-h-[50vh] space-y-4 overflow-y-auto">
          {fields
            .filter((field) => field.options?.length)
            .map((field) => (
              <fieldset
                key={field.id}
                className="space-y-2"
              >
                <legend className="font-medium text-fg-2 text-sm">{field.name}</legend>
                {field.options?.map((option) => {
                  const existing = entries.find(
                    (entry) => entry.field_id === field.id && entry.option_id === option.id,
                  );
                  return (
                    <label
                      key={option.id}
                      className="flex flex-wrap items-center justify-between gap-2 text-sm"
                    >
                      <span>{option.name}</span>
                      <select
                        aria-label={`${field.name}: ${option.name}`}
                        className="rounded-md border border-line bg-surface px-2 py-1 text-fg-1 focus-visible:outline-ring"
                        value={existing?.target ?? ""}
                        onChange={(event) => {
                          const target = event.currentTarget.value as IssueStateTarget | "";
                          const next = entries.filter((entry) => entry !== existing);
                          if (target) {
                            next.push({ field_id: field.id, option_id: option.id, target });
                          }
                          onChange(next);
                        }}
                      >
                        <option value="">Keep issue state</option>
                        {Object.entries(targets).map(([target, label]) => (
                          <option
                            key={target}
                            value={target}
                          >
                            {label}
                          </option>
                        ))}
                      </select>
                    </label>
                  );
                })}
              </fieldset>
            ))}
        </div>
      )}
      <DialogFooter>
        <DialogClose asChild>
          <Button variant="secondary">Cancel</Button>
        </DialogClose>
        <Button
          disabled={loading || saving}
          onClick={onSave}
        >
          Save mappings
        </Button>
      </DialogFooter>
    </>
  );
}
