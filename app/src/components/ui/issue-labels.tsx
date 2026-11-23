import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { LabelChip } from "@/components/ui/label-chip";
import type { Label } from "@/ipc/bindings.types";

export function IssueLabelsContent({
  current,
  catalog,
  loading,
  saving,
  error,
  onSave,
}: {
  current: Label[];
  catalog: Label[] | null;
  loading: boolean;
  saving: boolean;
  error?: string;
  onSave: (add: Label[], remove: string[]) => void;
}) {
  const [search, setSearch] = useState("");
  const [edits, setEdits] = useState<Record<string, boolean>>({});
  const labels = new Map<string, Label>();
  const assigned = new Set(current.map((label) => label.id));
  for (const label of [...current, ...(catalog ?? [])]) {
    if (label.id) {
      labels.set(label.id, label);
    }
  }
  const options = [...labels.entries()].sort(([, a], [, b]) => a.name.localeCompare(b.name));
  const matching = options.filter(([, label]) =>
    label.name.toLowerCase().includes(search.trim().toLowerCase()),
  );
  const add = options.flatMap(([id, label]) =>
    edits[id] === true && !assigned.has(id) && catalog?.some((candidate) => candidate.id === id)
      ? [label]
      : [],
  );
  const remove = options.flatMap(([id]) => (edits[id] === false && assigned.has(id) ? [id] : []));

  return (
    <>
      <DialogHeader>
        <DialogTitle>Edit GitHub labels</DialogTitle>
        <DialogDescription>Select existing labels from this issue’s repository.</DialogDescription>
      </DialogHeader>
      <Input
        aria-label="Search labels"
        placeholder="Search labels…"
        value={search}
        onChange={(event) => setSearch(event.currentTarget.value)}
      />
      {loading && (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Loading repository labels…
        </p>
      )}
      {error && (
        <p
          role="alert"
          className="text-danger text-sm"
        >
          {error}
        </p>
      )}
      {!loading && !error && !catalog && (
        <p className="text-fg-3 text-sm">Connect to GitHub to load repository labels.</p>
      )}
      {!loading && catalog && matching.length === 0 && (
        <p className="text-fg-3 text-sm">No matching labels.</p>
      )}
      <fieldset className="max-h-[45vh] space-y-1 overflow-y-auto">
        <legend className="sr-only">Repository labels</legend>
        {matching.map(([id, label]) => (
          <label
            key={id}
            className="flex min-h-8 items-center gap-2 rounded-sm px-2 hover:bg-hover"
          >
            <input
              type="checkbox"
              className="size-4 accent-[var(--pl-accent)]"
              checked={edits[id] ?? assigned.has(id)}
              disabled={saving}
              onChange={(event) => {
                const checked = event.currentTarget.checked;
                setEdits((previous) => ({ ...previous, [id]: checked }));
              }}
            />
            <LabelChip
              name={label.name}
              color={label.color}
            />
          </label>
        ))}
      </fieldset>
      <DialogFooter>
        <DialogClose asChild>
          <Button variant="secondary">Cancel</Button>
        </DialogClose>
        <Button
          disabled={saving || (add.length === 0 && remove.length === 0)}
          onClick={() => onSave(add, remove)}
        >
          Save labels
        </Button>
      </DialogFooter>
    </>
  );
}
