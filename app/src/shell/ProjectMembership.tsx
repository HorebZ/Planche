import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import type { DispatchResult } from "@/board/useActions";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import {
  AddExistingItemContent,
  RemoveFromProjectContent,
} from "@/components/ui/project-membership";
import { type Board, commands, type Field, type Intent } from "@/ipc/bindings.types";
import { errorMessage } from "@/ipc/queries";

export function AddExistingItem({
  account,
  board,
  statusField,
  onRun,
}: {
  account: string;
  board: Board;
  statusField?: Field;
  onRun: (intent: Intent) => Promise<DispatchResult>;
}) {
  const [open, setOpen] = useState(false);
  const [source, setSource] = useState("");
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState("");
  const [selection, setSelection] = useState<string | null>(null);
  const lookup = useMutation({
    mutationFn: ({ source, query }: { source: string; query: string }) =>
      source.includes("://")
        ? commands.findProjectItems(account, null, source)
        : commands.findProjectItems(account, source, query),
    networkMode: "always",
  });
  const selected =
    lookup.data?.find((item) => item.id === selection) ??
    (lookup.data?.length === 1 ? lookup.data[0] : undefined);
  const present = Boolean(
    selected &&
      board.columns.some((column) =>
        column.cards.some((card) => "id" in card && card.id === selected.id),
      ),
  );
  const submit = useMutation({
    mutationFn: async (content: string) => {
      if (status && !statusField) {
        throw new Error("That Project status no longer exists. Sync and choose another status.");
      }
      const result = await onRun({
        type: "add_existing",
        project_id: board.project.id,
        item_id: `existing:${content}`,
        content_id: content,
        status: status && statusField ? { field_id: statusField.id, option_id: status } : null,
      });
      if (result.type !== "accepted") {
        throw new Error(result.type === "rejected" ? result.error.message : result.message);
      }
    },
    networkMode: "always",
    onSuccess: () => {
      setOpen(false);
      setSource("");
      setQuery("");
      setStatus("");
      setSelection(null);
      lookup.reset();
    },
  });
  const resetSearch = () => {
    setSelection(null);
    lookup.reset();
    submit.reset();
  };

  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
    >
      <DialogTrigger asChild>
        <Button
          variant="secondary"
          size="sm"
        >
          Add existing item
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <AddExistingItemContent
          source={source}
          query={query}
          onSource={(value) => {
            setSource(value);
            resetSearch();
          }}
          onQuery={(value) => {
            setQuery(value);
            resetSearch();
          }}
          lookup={() => {
            setSelection(null);
            submit.reset();
            lookup.mutate({ source: source.trim(), query: query.trim() });
          }}
          results={lookup.data}
          selected={selected?.id ?? null}
          onSelect={setSelection}
          present={present}
          options={statusField?.options ?? undefined}
          status={status}
          onStatus={setStatus}
          searching={lookup.isPending}
          submitting={submit.isPending}
          error={
            submit.error
              ? errorMessage(submit.error)
              : lookup.error
                ? errorMessage(lookup.error)
                : undefined
          }
          onAdd={() => selected && submit.mutate(selected.id)}
        />
      </DialogContent>
    </Dialog>
  );
}

export function RemoveFromProject({
  reference,
  project,
  item,
  onRun,
}: {
  reference: string;
  project: Board["project"];
  item: string;
  onRun: (intent: Intent) => Promise<DispatchResult>;
}) {
  const [open, setOpen] = useState(false);
  const remove = useMutation({
    mutationFn: () =>
      onRun({
        type: "remove_from_project",
        project_id: project.id,
        item_id: item,
      }),
    networkMode: "always",
    onSuccess: (result) => {
      if (result.type === "accepted") {
        setOpen(false);
      }
    },
  });

  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
    >
      <DialogTrigger asChild>
        <Button
          variant="danger"
          size="sm"
        >
          Remove from Project
        </Button>
      </DialogTrigger>
      <DialogContent>
        <RemoveFromProjectContent
          reference={reference}
          project={project.title}
          removing={remove.isPending}
          onRemove={() => remove.mutate()}
        />
      </DialogContent>
    </Dialog>
  );
}
