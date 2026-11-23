import { ChevronDown } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import {
  DialogClose,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Field, Input } from "@/components/ui/input";
import type { ProjectItemChoice, SelectOption } from "@/ipc/bindings.types";

export function AddExistingItemContent({
  source,
  query,
  onSource,
  onQuery,
  lookup,
  results,
  selected,
  onSelect,
  present,
  options,
  status,
  onStatus,
  searching,
  submitting,
  error,
  onAdd,
}: {
  source: string;
  query: string;
  onSource: (value: string) => void;
  onQuery: (value: string) => void;
  lookup: () => void;
  results?: ProjectItemChoice[];
  selected: string | null;
  onSelect: (id: string) => void;
  present: boolean;
  options?: SelectOption[];
  status: string;
  onStatus: (id: string) => void;
  searching: boolean;
  submitting: boolean;
  error?: string;
  onAdd: () => void;
}) {
  const id = useId();
  const isUrl = source.includes("://");

  return (
    <>
      <DialogHeader>
        <DialogTitle>Add existing item</DialogTitle>
        <DialogDescription>Find a GitHub issue or pull request.</DialogDescription>
      </DialogHeader>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (source.trim() && !searching && !submitting) {
            lookup();
          }
        }}
      >
        <Field>
          <label
            htmlFor={`${id}-source`}
            className="text-fg-2 text-sm"
          >
            Repository or GitHub URL
          </label>
          <Input
            id={`${id}-source`}
            className="w-full"
            placeholder="owner/repository or https://github.com/…"
            value={source}
            onChange={(event) => onSource(event.target.value)}
            disabled={submitting}
            required
            spellCheck={false}
          />
        </Field>
        {!isUrl && (
          <Field>
            <label
              htmlFor={`${id}-query`}
              className="text-fg-2 text-sm"
            >
              Title or number
            </label>
            <Input
              id={`${id}-query`}
              className="w-full"
              value={query}
              onChange={(event) => onQuery(event.target.value)}
              disabled={submitting}
            />
          </Field>
        )}
        <Button
          type="submit"
          variant="secondary"
          className="self-start"
          disabled={!source.trim() || searching || submitting}
        >
          {searching ? "Searching…" : "Find items"}
        </Button>
      </form>
      {results?.length ? (
        <ul
          aria-label="Matching GitHub items"
          className="max-h-52 min-h-0 space-y-1 overflow-y-auto"
        >
          {results.map((item) => (
            <li key={item.id}>
              <Button
                variant={selected === item.id ? "secondary" : "ghost"}
                aria-pressed={selected === item.id}
                className="h-auto w-full justify-start whitespace-normal py-2 text-left"
                onClick={() => onSelect(item.id)}
                disabled={submitting}
              >
                <span className="min-w-0 break-words">
                  <span className="text-fg-3">
                    {item.kind === "pull_request" ? "PR" : "Issue"} {item.repository} #{item.number}
                  </span>
                  <span className="block">{item.title}</span>
                </span>
              </Button>
            </li>
          ))}
        </ul>
      ) : results && !searching ? (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          No accessible issues or pull requests found.
        </p>
      ) : null}
      {error && (
        <p
          role="alert"
          className="break-words text-danger text-sm"
        >
          {error}
        </p>
      )}
      {selected && (
        <>
          {present && (
            <p
              role="status"
              className="text-fg-3 text-sm"
            >
              This item already has a card in this Project.
            </p>
          )}
          <DialogFooter>
            {options?.length ? (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button
                    aria-label="Project status"
                    variant="secondary"
                    disabled={submitting}
                  >
                    {options.find((option) => option.id === status)?.name ?? "Keep status"}{" "}
                    <ChevronDown />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuRadioGroup
                    value={status}
                    onValueChange={onStatus}
                  >
                    <DropdownMenuRadioItem value="">Keep status</DropdownMenuRadioItem>
                    {options.map((option) => (
                      <DropdownMenuRadioItem
                        key={option.id}
                        value={option.id}
                      >
                        {option.name}
                      </DropdownMenuRadioItem>
                    ))}
                  </DropdownMenuRadioGroup>
                </DropdownMenuContent>
              </DropdownMenu>
            ) : null}
            <Button
              variant="primary"
              onClick={onAdd}
              disabled={submitting || searching}
            >
              {present ? "Use existing card" : "Add to Project"}
            </Button>
          </DialogFooter>
        </>
      )}
    </>
  );
}

export function RemoveFromProjectContent({
  reference,
  project,
  removing,
  onRemove,
}: {
  reference: string;
  project: string;
  removing: boolean;
  onRemove: () => void;
}) {
  return (
    <>
      <DialogHeader>
        <DialogTitle>Remove from Project</DialogTitle>
        <DialogDescription>
          Removing {reference} from {project} permanently removes this card’s Project fields and
          position. The issue or pull request stays on GitHub and in any other Projects.
        </DialogDescription>
      </DialogHeader>
      <DialogFooter>
        <DialogClose asChild>
          <Button variant="secondary">Cancel</Button>
        </DialogClose>
        <Button
          variant="danger"
          onClick={onRemove}
          disabled={removing}
        >
          Remove from Project
        </Button>
      </DialogFooter>
    </>
  );
}
