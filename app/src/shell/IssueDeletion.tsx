import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { IssueDeletionContent } from "@/components/ui/issue-deletion";
import { commands, type IssueDeletionConfirmation } from "@/ipc/bindings.types";
import { boardAccountEpoch, cachedIssueQuery, errorMessage, issueDeletionKey } from "@/ipc/queries";

export function IssueDeletionAction({
  account,
  content,
  offline,
}: {
  account: string;
  content: string;
  offline: boolean;
}) {
  const client = useQueryClient();
  const [confirmation, setConfirmation] = useState<IssueDeletionConfirmation | null>(null);
  const record = useQuery(cachedIssueQuery(account, content)).data;
  const issue =
    record?.content.kind === "issue" && record.permissions?.delete ? record.content : null;
  const key = issueDeletionKey(account, content);
  const pending = useQuery({
    queryKey: key,
    enabled: Boolean(issue),
    networkMode: "always",
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.issueDeletionPending(account, content);
      signal.throwIfAborted();

      return result;
    },
  });
  const deletion = useMutation({
    networkMode: "always",
    mutationFn: async (confirmation: IssueDeletionConfirmation) => {
      const result = await commands.dispatchIssueIntent(account, {
        type: "delete_issue",
        content_id: content,
        confirmation,
      });
      if (result.type === "rejected") {
        throw result.error;
      }
    },
    onMutate: () => boardAccountEpoch(client),
    onSettled: (_result, _error, _confirmation, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        void client.invalidateQueries({ queryKey: key });
      }
    },
    onSuccess: (_result, _confirmation, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        setConfirmation(null);
      }
    },
  });

  if (!issue) {
    return null;
  }

  return pending.data ? (
    <p
      role="status"
      className="text-fg-3 text-sm"
    >
      Waiting for GitHub to confirm deletion…
    </p>
  ) : (
    <Dialog
      open={Boolean(confirmation)}
      onOpenChange={(open) => {
        deletion.reset();
        setConfirmation(
          open ? { repository: issue.repo, number: issue.number, title: issue.title } : null,
        );
      }}
    >
      <DialogTrigger asChild>
        <Button
          variant="danger"
          size="sm"
          disabled={offline || !pending.isSuccess}
        >
          Delete GitHub issue
        </Button>
      </DialogTrigger>
      <DialogContent>
        {confirmation && (
          <IssueDeletionContent
            issue={confirmation}
            submitting={deletion.isPending}
            error={deletion.error ? errorMessage(deletion.error) : undefined}
            onDelete={() => deletion.mutate(confirmation)}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
