import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import {
  type IssuePublicationFields,
  IssuePublicationForm,
} from "@/components/ui/issue-publication";
import { notify } from "@/components/ui/toast";
import { commands, type PublicationChange } from "@/ipc/bindings.types";
import { authQuery, boardAccountEpoch, currentProjectQuery, errorMessage } from "@/ipc/queries";

export function IssuePublication({
  account,
  context,
  repository = "",
  project,
  conversion,
  parent,
  disabled = false,
  showTrigger = true,
}: {
  account: string;
  context: string;
  repository?: string;
  project?: string;
  conversion?: { projectId: string; itemId: string };
  parent?: string;
  disabled?: boolean;
  showTrigger?: boolean;
}) {
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<IssuePublicationFields | null>(null);
  const [error, setError] = useState<string>();
  const refreshed = useRef<string | undefined>(undefined);
  const key = ["issue-publication", account, context];
  const receipt = useQuery({
    queryKey: key,
    queryFn: async ({ signal }) => {
      const result = await commands.issuePublication(account, context, null);
      signal.throwIfAborted();

      return result;
    },
    enabled: open,
    networkMode: "always",
    staleTime: 0,
    refetchOnMount: "always",
    refetchInterval: (query) => (query.state.data && !query.state.data.outcome ? 750 : false),
  });
  const action = receipt.data?.action;
  const outcome = receipt.data?.outcome;
  const displayOutcome =
    outcome ??
    (action?.type === "add_to_project"
      ? { status: "published" as const, added: false, issue: action.issue }
      : null);
  const fields = draft ?? {
    repository: action && "repository" in action ? action.repository : repository,
    title: action?.type === "create" ? action.title : "",
    body: action?.type === "create" ? action.body : "",
  };
  const mutate = useMutation({
    mutationFn: (change: PublicationChange) => commands.issuePublication(account, context, change),
    networkMode: "always",
    onMutate: async () => {
      const epoch = boardAccountEpoch(client);
      setError(undefined);
      await client.cancelQueries({ queryKey: key, exact: true });

      return epoch;
    },
    onSuccess: (result, change, epoch) => {
      if (
        boardAccountEpoch(client) !== epoch ||
        client.getQueryData(authQuery.queryKey)?.id !== account
      ) {
        return;
      }
      client.setQueryData(key, result);

      if (change.type === "clear" && !result) {
        refreshed.current = undefined;

        if (outcome?.status !== "uncertain") {
          setDraft(null);
          setOpen(false);
        }
      }
    },
    onError: (error, _change, epoch) => {
      if (boardAccountEpoch(client) !== epoch) {
        return;
      }
      setError(errorMessage(error));
      void client.invalidateQueries({ queryKey: key, exact: true });
    },
  });

  useEffect(() => {
    if (
      outcome?.status !== "published" ||
      client.getQueryData(authQuery.queryKey)?.id !== account
    ) {
      return;
    }
    const refreshKey = JSON.stringify([outcome.issue.id, outcome.added]);
    if (refreshed.current === refreshKey) {
      return;
    }
    refreshed.current = refreshKey;

    void client.invalidateQueries({ queryKey: ["repository-issues", account] });
    if (parent) {
      void client.invalidateQueries({ queryKey: ["sub-issues", account, parent] });
    }
    const projectId =
      action?.type === "convert" || action?.type === "add_to_project" ? action.project_id : null;

    if (projectId && client.getQueryData(currentProjectQuery.queryKey) === projectId) {
      void commands
        .refreshProject(projectId)
        .catch((error) => notify(errorMessage(error), "error"));
    }
  }, [account, action, client, outcome, parent]);

  const busy = receipt.isPending || mutate.isPending || Boolean(receipt.data && !outcome);

  return (
    <Dialog
      open={open}
      onOpenChange={setOpen}
    >
      {showTrigger && (
        <DialogTrigger asChild>
          <Button
            variant="secondary"
            size="sm"
            disabled={disabled}
          >
            {conversion ? "Convert draft" : parent ? "Create sub-issue" : "New issue"}
          </Button>
        </DialogTrigger>
      )}
      <DialogContent>
        <IssuePublicationForm
          converting={Boolean(conversion)}
          subIssue={Boolean(parent)}
          fields={fields}
          onFieldsChange={setDraft}
          busy={busy}
          outcome={displayOutcome}
          error={error ?? (receipt.error ? errorMessage(receipt.error) : undefined)}
          canAdd={Boolean(project)}
          onSubmit={() =>
            mutate.mutate({
              type: "submit",
              action: conversion
                ? {
                    type: "convert",
                    repository: fields.repository,
                    item_id: conversion.itemId,
                    project_id: conversion.projectId,
                  }
                : { type: "create", ...fields, parent_id: parent ?? null },
            })
          }
          onAdd={() => project && mutate.mutate({ type: "add", project_id: project })}
          onClear={() => {
            setDraft(fields);
            mutate.mutate({ type: "clear" });
          }}
          onOpenGitHub={(url) =>
            void openUrl(url).catch((error) => notify(errorMessage(error), "error"))
          }
        />
      </DialogContent>
    </Dialog>
  );
}
