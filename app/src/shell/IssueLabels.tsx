import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueLabelsContent } from "@/components/ui/issue-labels";
import { commands, type Label } from "@/ipc/bindings.types";
import { boardAccountEpoch, cachedIssueQuery, errorMessage, issueLabelsKey } from "@/ipc/queries";

export function IssueLabelsAction({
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
  const permission = record?.permissions?.label;
  const key = issueLabelsKey(account, content);
  const cached = useQuery({
    queryKey: [...key, "cached"],
    enabled: permission === true,
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.cachedIssueLabels(account, content);
      signal.throwIfAborted();
      return result;
    },
  });
  const fresh = useQuery({
    queryKey: [...key, "fresh"],
    enabled: open && !offline && permission === true,
    networkMode: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.refreshIssueLabelCatalog(account, content);
      signal.throwIfAborted();
      void client.invalidateQueries({ queryKey: [...key, "cached"] });
      return result;
    },
  });
  const edit = useMutation({
    networkMode: "always",
    mutationFn: async ({ add, remove }: { add: Label[]; remove: string[] }) => {
      const result = await commands.dispatchIssueIntent(account, {
        type: "edit_labels",
        content_id: content,
        add,
        remove,
      });
      if (result.type === "rejected") {
        throw result.error;
      }
    },
    onMutate: () => boardAccountEpoch(client),
    onSettled: (_data, _error, _edit, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        void client.invalidateQueries({ queryKey: [...key, "cached"] });
      }
    },
    onSuccess: (_data, _edit, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        setOpen(false);
      }
    },
  });

  if (!issue || permission === undefined) {
    return null;
  }
  if (permission === false) {
    return (
      <Button
        size="sm"
        variant="secondary"
        disabled
        aria-label="Edit labels unavailable"
        title="You don’t have permission to edit this issue’s labels."
      >
        Edit labels
      </Button>
    );
  }
  if (cached.data?.pending) {
    return (
      <span
        role="status"
        className="text-fg-3 text-sm"
      >
        Label changes pending…
      </span>
    );
  }

  const catalog =
    fresh.data?.status === "ready" ? fresh.data.labels : (cached.data?.catalog ?? null);
  const error = edit.error ?? fresh.error ?? cached.error;
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        edit.reset();
        setOpen(next);
      }}
    >
      <DialogTrigger asChild>
        <Button
          size="sm"
          variant="secondary"
        >
          Edit labels
        </Button>
      </DialogTrigger>
      <DialogContent>
        {open && (
          <IssueLabelsContent
            current={issue.labels}
            catalog={catalog}
            loading={!catalog && fresh.isFetching}
            saving={edit.isPending}
            error={error ? errorMessage(error) : undefined}
            onSave={(add, remove) => edit.mutate({ add, remove })}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
