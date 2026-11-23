import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueStateContent, IssueStatusMappingContent } from "@/components/ui/issue-state";
import {
  commands,
  type Field,
  type IssueStateTarget,
  type IssueStatusMapping,
} from "@/ipc/bindings.types";
import { boardAccountEpoch, cachedIssueQuery, errorMessage, issueStateKey } from "@/ipc/queries";

export function IssueStateAction({
  account,
  content,
  offline,
}: {
  account: string;
  content: string;
  offline: boolean;
}) {
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const record = useQuery(cachedIssueQuery(account, content)).data;
  const issue = record?.content.kind === "issue" ? record.content : null;
  const canChange =
    issue?.state === "open" ? record?.permissions?.close : record?.permissions?.reopen;
  const key = issueStateKey(account, content);
  const pending = useQuery({
    queryKey: key,
    enabled: Boolean(issue),
    networkMode: "always",
    refetchOnMount: "always",
    refetchInterval: (query) => (query.state.data === true ? 1000 : false),
    queryFn: async ({ signal }) => {
      const queued = await commands.issueStatePending(account, content);
      signal.throwIfAborted();

      if (!queued && client.getQueryData(key) === true) {
        void client.invalidateQueries({ queryKey: ["issue", "github.com", account, content] });
        void client.invalidateQueries({ queryKey: ["issue-dependencies", account] });
      }
      return queued;
    },
  });
  const change = useMutation({
    networkMode: "always",
    mutationFn: async (target: IssueStateTarget) => {
      const result = await commands.dispatchIssueIntent(account, {
        type: "set_state",
        content_id: content,
        target,
      });
      if (result.type === "rejected") {
        throw result.error;
      }
    },
    onMutate: () => boardAccountEpoch(client),
    onSettled: (_data, _error, _target, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        void client.invalidateQueries({ queryKey: key });
      }
    },
    onSuccess: (_data, _target, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        setOpen(false);
      }
    },
  });

  if (pending.data) {
    return (
      <p
        role="status"
        className="text-fg-3 text-sm"
      >
        Waiting for GitHub to confirm the issue state…
      </p>
    );
  }
  if (!issue || !canChange) {
    return null;
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(open) => {
        change.reset();
        setOpen(open);
      }}
    >
      <DialogTrigger asChild>
        <Button
          size="sm"
          variant="secondary"
          disabled={offline || !pending.isSuccess}
        >
          {issue.state === "open" ? "Close GitHub issue" : "Reopen GitHub issue"}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <IssueStateContent
          state={issue.state}
          submitting={change.isPending}
          error={change.error ? errorMessage(change.error) : undefined}
          onChange={change.mutate}
        />
      </DialogContent>
    </Dialog>
  );
}

export function ProjectIssueStatusMapping({
  account,
  project,
  fields,
}: {
  account: string;
  project: string;
  fields: Field[];
}) {
  const [open, setOpen] = useState(false);
  const [edits, setEdits] = useState<IssueStatusMapping[]>();
  const query = useQuery({
    queryKey: ["issue-status-mapping", account, project],
    enabled: open,
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: () => commands.issueStatusMappings(account, project, null),
  });
  const save = useMutation({
    networkMode: "always",
    mutationFn: (entries: IssueStatusMapping[]) =>
      commands.issueStatusMappings(account, project, entries),
    onSuccess: () => {
      void query.refetch();
      setOpen(false);
    },
  });
  const error = save.error ?? query.error;

  return (
    <Dialog
      open={open}
      onOpenChange={(open) => {
        setEdits(undefined);
        save.reset();
        setOpen(open);
      }}
    >
      <DialogTrigger asChild>
        <Button
          size="sm"
          variant="ghost"
        >
          Issue state mapping
        </Button>
      </DialogTrigger>
      <DialogContent>
        <IssueStatusMappingContent
          fields={fields}
          entries={edits ?? query.data ?? []}
          loading={query.isPending}
          saving={save.isPending || !query.isSuccess}
          error={error ? errorMessage(error) : undefined}
          onChange={setEdits}
          onSave={() => save.mutate(edits ?? query.data ?? [])}
        />
      </DialogContent>
    </Dialog>
  );
}
